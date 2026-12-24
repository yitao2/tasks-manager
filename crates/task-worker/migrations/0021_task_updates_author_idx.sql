-- Efficient stable paging for the authenticated user's own progress records.
CREATE INDEX idx_task_updates_author_id
    ON task_updates(author_id, id DESC);
