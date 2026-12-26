-- Support the default authorization-scoped task list's global newest-first order.
-- The partial predicate keeps archived task rows out of the index.
CREATE INDEX idx_tasks_active_updated_id
    ON tasks(updated_at DESC, id DESC)
    WHERE archived_at IS NULL;
