-- Add a dedicated, immutable password-change audit action.
-- Preserve all existing audit rows, indexes and membership audit triggers.

DROP TRIGGER IF EXISTS membership_audit_logs_no_update;
DROP TRIGGER IF EXISTS membership_audit_logs_no_delete;

CREATE TABLE audit_logs_rebuilt (
    id INTEGER PRIMARY KEY,
    actor_id INTEGER NOT NULL REFERENCES users(id),
    action TEXT NOT NULL CHECK (
        action IN (
            'account.created',
            'account.disabled',
            'account.enabled',
            'account.archived',
            'password.reset',
            'password.changed',
            'session.revoked',
            'role.granted',
            'role.revoked',
            'team.updated',
            'team.archived',
            'team.restored',
            'team.created',
            'team.member_added',
            'team.member_removed',
            'project.updated',
            'project.archived',
            'project.restored',
            'project.created',
            'project.member_added',
            'project.member_removed',
            'task.created',
            'task.updated',
            'task.status_changed',
            'task.progress_updated',
            'audit.exported'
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

INSERT INTO audit_logs_rebuilt (
    id, actor_id, action, target_type, target_id, summary, metadata_json, created_at
)
SELECT
    id, actor_id, action, target_type, target_id, summary, metadata_json, created_at
FROM audit_logs
ORDER BY id;

DROP TABLE audit_logs;
ALTER TABLE audit_logs_rebuilt RENAME TO audit_logs;

CREATE INDEX idx_audit_logs_actor_created
    ON audit_logs(actor_id, created_at DESC, id DESC);
CREATE INDEX idx_audit_logs_target_created
    ON audit_logs(target_type, target_id, created_at DESC, id DESC);
CREATE INDEX idx_audit_logs_action_created
    ON audit_logs(action, created_at DESC, id DESC);
CREATE INDEX idx_audit_logs_created
    ON audit_logs(created_at DESC, id DESC);

CREATE TRIGGER membership_audit_logs_no_update
BEFORE UPDATE ON audit_logs
WHEN OLD.action IN (
    'team.member_added', 'team.member_removed',
    'project.member_added', 'project.member_removed',
    'audit.exported', 'account.disabled', 'account.enabled',
    'team.created', 'team.updated', 'team.archived', 'team.restored',
    'project.created', 'project.updated', 'project.archived', 'project.restored',
    'password.reset', 'password.changed'
) OR NEW.action IN (
    'team.member_added', 'team.member_removed',
    'project.member_added', 'project.member_removed',
    'audit.exported', 'account.disabled', 'account.enabled',
    'team.created', 'team.updated', 'team.archived', 'team.restored',
    'project.created', 'project.updated', 'project.archived', 'project.restored',
    'password.reset', 'password.changed'
)
BEGIN
    SELECT RAISE(ABORT, 'protected audit events are append-only');
END;

CREATE TRIGGER membership_audit_logs_no_delete
BEFORE DELETE ON audit_logs
WHEN OLD.action IN (
    'team.member_added', 'team.member_removed',
    'project.member_added', 'project.member_removed',
    'audit.exported', 'account.disabled', 'account.enabled',
    'team.created', 'team.updated', 'team.archived', 'team.restored',
    'project.created', 'project.updated', 'project.archived', 'project.restored',
    'password.reset', 'password.changed'
)
BEGIN
    SELECT RAISE(ABORT, 'protected audit events are append-only');
END;
