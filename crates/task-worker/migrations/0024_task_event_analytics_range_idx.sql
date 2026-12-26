-- Time-window analytics scans filter by created_at and then join visible task IDs.
-- Keep task_id and event_type in the index to make the range scan covering for these queries.
CREATE INDEX idx_task_events_created_task_type
    ON task_events(created_at, task_id, event_type);
