-- TeamWork identity and session schema.
-- This migration is local/CI only until the account schema and release gates are approved.

CREATE TABLE users (
    id INTEGER PRIMARY KEY,
    username TEXT NOT NULL CHECK (length(trim(username)) > 0),
    username_normalized TEXT NOT NULL UNIQUE CHECK (length(trim(username_normalized)) > 0),
    email TEXT,
    display_name TEXT NOT NULL CHECK (length(trim(display_name)) > 0),
    password_hash TEXT NOT NULL CHECK (length(trim(password_hash)) > 0),
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'active', 'disabled', 'archived')),
    force_password_reset INTEGER NOT NULL DEFAULT 1
        CHECK (force_password_reset IN (0, 1)),
    manager_id INTEGER REFERENCES users(id),
    created_by INTEGER REFERENCES users(id),
    auth_version INTEGER NOT NULL DEFAULT 0 CHECK (auth_version >= 0),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK (manager_id IS NULL OR manager_id != id)
);

CREATE UNIQUE INDEX idx_users_email_unique
    ON users(email)
    WHERE email IS NOT NULL;

CREATE INDEX idx_users_manager_status
    ON users(manager_id, status);

CREATE INDEX idx_users_status_created
    ON users(status, created_at DESC, id DESC);

CREATE TABLE sessions (
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id),
    token_hash BLOB NOT NULL UNIQUE CHECK (length(token_hash) = 32),
    auth_version INTEGER NOT NULL CHECK (auth_version >= 0),
    expires_at INTEGER NOT NULL,
    revoked_at INTEGER,
    created_at INTEGER NOT NULL,
    last_seen_at INTEGER
);

CREATE INDEX idx_sessions_user_created
    ON sessions(user_id, created_at DESC);

CREATE INDEX idx_sessions_expiry
    ON sessions(expires_at);

CREATE INDEX idx_sessions_active_user
    ON sessions(user_id, expires_at)
    WHERE revoked_at IS NULL;

CREATE TABLE audit_logs (
    id INTEGER PRIMARY KEY,
    actor_id INTEGER NOT NULL REFERENCES users(id),
    action TEXT NOT NULL CHECK (
        action IN (
            'account.created',
            'account.disabled',
            'account.archived',
            'password.reset',
            'session.revoked',
            'role.granted',
            'role.revoked',
            'team.created',
            'team.member_added',
            'team.member_removed',
            'project.created',
            'project.member_added',
            'project.member_removed',
            'task.created',
            'task.updated',
            'task.status_changed',
            'task.progress_updated'
        )
    ),
    target_type TEXT NOT NULL
        CHECK (target_type IN ('user', 'session', 'team', 'project', 'task')),
    target_id INTEGER NOT NULL CHECK (target_id > 0),
    summary TEXT NOT NULL CHECK (length(trim(summary)) > 0),
    metadata_json TEXT NOT NULL DEFAULT '{}'
        CHECK (json_valid(metadata_json)),
    created_at INTEGER NOT NULL
);

CREATE INDEX idx_audit_logs_actor_created
    ON audit_logs(actor_id, created_at DESC, id DESC);

CREATE INDEX idx_audit_logs_target_created
    ON audit_logs(target_type, target_id, created_at DESC, id DESC);

CREATE INDEX idx_audit_logs_action_created
    ON audit_logs(action, created_at DESC, id DESC);
