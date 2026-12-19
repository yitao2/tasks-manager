-- Preserve delegation provenance on task lifecycle events.
ALTER TABLE task_events
ADD COLUMN delegator_id INTEGER REFERENCES users(id);

CREATE INDEX IF NOT EXISTS task_events_delegator_created_idx
ON task_events (delegator_id, created_at DESC)
WHERE delegator_id IS NOT NULL;
