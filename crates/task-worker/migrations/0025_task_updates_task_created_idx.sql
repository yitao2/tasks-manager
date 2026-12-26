-- Latest progress update lookup per task, used by blocked-reason analytics.
CREATE INDEX idx_task_updates_task_created_id
    ON task_updates(task_id, created_at DESC, id DESC);
