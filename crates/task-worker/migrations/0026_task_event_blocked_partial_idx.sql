-- Blocked interval reports need only blocked/unblocked events.
-- Keep a time-range index for window extraction and a per-task index for the latest prior state.
CREATE INDEX idx_task_events_blocked_range
    ON task_events(created_at, task_id, event_type)
    WHERE event_type IN ('task.blocked', 'task.unblocked');

CREATE INDEX idx_task_events_blocked_task_latest
    ON task_events(task_id, created_at, id)
    WHERE event_type IN ('task.blocked', 'task.unblocked');
