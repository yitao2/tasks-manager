-- Immutable audit trail and database-level guard for manager relationship changes.

CREATE TABLE manager_change_events (
    id INTEGER PRIMARY KEY,
    actor_id INTEGER NOT NULL REFERENCES users(id),
    user_id INTEGER NOT NULL REFERENCES users(id),
    old_manager_id INTEGER REFERENCES users(id),
    new_manager_id INTEGER REFERENCES users(id),
    reason TEXT,
    created_at INTEGER NOT NULL,
    CHECK (old_manager_id IS NULL OR old_manager_id != user_id),
    CHECK (new_manager_id IS NULL OR new_manager_id != user_id),
    CHECK (old_manager_id IS NOT new_manager_id)
);

CREATE INDEX idx_manager_change_events_user_created
    ON manager_change_events(user_id, created_at DESC, id DESC);

CREATE TRIGGER manager_change_events_no_update
BEFORE UPDATE ON manager_change_events
BEGIN
    SELECT RAISE(ABORT, 'manager_change_events are append-only');
END;

CREATE TRIGGER manager_change_events_no_delete
BEFORE DELETE ON manager_change_events
BEGIN
    SELECT RAISE(ABORT, 'manager_change_events are append-only');
END;

CREATE TRIGGER users_validate_manager_insert
BEFORE INSERT ON users
WHEN NEW.manager_id IS NOT NULL
BEGIN
    SELECT CASE
        WHEN NOT EXISTS (
            SELECT 1 FROM users
            WHERE id = NEW.manager_id AND status = 'active'
        ) THEN RAISE(ABORT, 'manager must be an active user')
    END;
END;

CREATE TRIGGER users_validate_manager_update
BEFORE UPDATE OF manager_id ON users
WHEN NEW.manager_id IS NOT OLD.manager_id
BEGIN
    SELECT CASE
        WHEN NEW.manager_id IS NOT NULL
         AND NOT EXISTS (
            SELECT 1 FROM users
            WHERE id = NEW.manager_id AND status = 'active'
         ) THEN RAISE(ABORT, 'manager must be an active user')
    END;
    SELECT CASE
        WHEN NEW.manager_id IS NOT NULL
         AND EXISTS (
            WITH RECURSIVE reports(user_id) AS (
                SELECT id FROM users WHERE manager_id = OLD.id
                UNION ALL
                SELECT u.id
                FROM users u
                JOIN reports r ON u.manager_id = r.user_id
            )
            SELECT 1 FROM reports WHERE user_id = NEW.manager_id
         ) THEN RAISE(ABORT, 'manager relationship cannot create a cycle')
    END;
END;
