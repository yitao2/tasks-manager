-- Materialize blocked periods so analytics can read only intervals overlapping the requested window.
-- Fail the migration rather than silently backfilling malformed historical event sequences.
CREATE TABLE task_blocked_interval_migration_guard (
    invalid_event_sequence_count INTEGER NOT NULL
        CHECK (invalid_event_sequence_count = 0)
);

WITH ordered_events AS (
    SELECT
        event_type,
        LAG(event_type) OVER (
            PARTITION BY task_id ORDER BY created_at, id
        ) AS previous_event_type
    FROM task_events
    WHERE event_type IN ('task.blocked', 'task.unblocked')
)
INSERT INTO task_blocked_interval_migration_guard (invalid_event_sequence_count)
SELECT COALESCE(SUM(CASE
    WHEN (previous_event_type IS NULL AND event_type = 'task.unblocked')
      OR previous_event_type = event_type
    THEN 1 ELSE 0
END), 0)
FROM ordered_events;

DROP TABLE task_blocked_interval_migration_guard;

CREATE TABLE task_blocked_intervals (
    id INTEGER PRIMARY KEY,
    task_id INTEGER NOT NULL REFERENCES tasks(id),
    blocked_event_id INTEGER NOT NULL UNIQUE REFERENCES task_events(id),
    unblocked_event_id INTEGER UNIQUE REFERENCES task_events(id),
    started_at INTEGER NOT NULL,
    ended_at INTEGER,
    CHECK (ended_at IS NULL OR ended_at >= started_at),
    CHECK ((unblocked_event_id IS NULL) = (ended_at IS NULL))
);

-- Backfill one row per blocked interval. A still-open interval keeps both end fields NULL.
WITH ordered_events AS (
    SELECT
        id,
        task_id,
        event_type,
        created_at,
        LEAD(event_type) OVER (
            PARTITION BY task_id ORDER BY created_at, id
        ) AS next_event_type,
        LEAD(id) OVER (
            PARTITION BY task_id ORDER BY created_at, id
        ) AS next_event_id,
        LEAD(created_at) OVER (
            PARTITION BY task_id ORDER BY created_at, id
        ) AS next_event_at
    FROM task_events
    WHERE event_type IN ('task.blocked', 'task.unblocked')
)
INSERT INTO task_blocked_intervals (
    task_id, blocked_event_id, unblocked_event_id, started_at, ended_at
)
SELECT
    task_id,
    id,
    CASE WHEN next_event_type = 'task.unblocked' THEN next_event_id END,
    created_at,
    CASE WHEN next_event_type = 'task.unblocked' THEN next_event_at END
FROM ordered_events
WHERE event_type = 'task.blocked';

-- Closed intervals are range-searched by task and end time; open intervals are unique per task.
CREATE INDEX idx_task_blocked_intervals_closed_overlap
    ON task_blocked_intervals(task_id, ended_at, started_at)
    WHERE ended_at IS NOT NULL;

CREATE UNIQUE INDEX idx_task_blocked_intervals_open_task
    ON task_blocked_intervals(task_id)
    WHERE ended_at IS NULL;

-- Enforce valid event transitions at the database boundary, including writes outside one application path.
CREATE TRIGGER task_events_blocked_transition_guard
BEFORE INSERT ON task_events
WHEN NEW.event_type IN ('task.blocked', 'task.unblocked')
BEGIN
    SELECT CASE
        WHEN EXISTS (
            SELECT 1
            FROM task_events previous
            WHERE previous.task_id = NEW.task_id
              AND previous.event_type IN ('task.blocked', 'task.unblocked')
              AND previous.created_at > NEW.created_at
        )
        THEN RAISE(ABORT, 'blocked event timestamps must be monotonic')
        WHEN NEW.event_type = 'task.blocked'
          AND EXISTS (
            SELECT 1
            FROM task_blocked_intervals interval
            WHERE interval.task_id = NEW.task_id
              AND interval.ended_at IS NULL
          )
        THEN RAISE(ABORT, 'task already has an open blocked interval')
        WHEN NEW.event_type = 'task.unblocked'
          AND NOT EXISTS (
            SELECT 1
            FROM task_blocked_intervals interval
            WHERE interval.task_id = NEW.task_id
              AND interval.ended_at IS NULL
          )
        THEN RAISE(ABORT, 'task has no open blocked interval')
    END;
END;

CREATE TRIGGER task_events_open_blocked_interval
AFTER INSERT ON task_events
WHEN NEW.event_type = 'task.blocked'
BEGIN
    INSERT INTO task_blocked_intervals (task_id, blocked_event_id, started_at)
    VALUES (NEW.task_id, NEW.id, NEW.created_at);
END;

CREATE TRIGGER task_events_close_blocked_interval
AFTER INSERT ON task_events
WHEN NEW.event_type = 'task.unblocked'
BEGIN
    UPDATE task_blocked_intervals
    SET unblocked_event_id = NEW.id,
        ended_at = NEW.created_at
    WHERE task_id = NEW.task_id
      AND ended_at IS NULL;
END;
