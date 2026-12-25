-- Archive is a terminal account state. The permission is system-admin-only.
INSERT INTO permissions (id, permission_key, scope_type, description, created_at, delegable)
VALUES (37, 'user:archive:all', 'global', '终态归档已禁用的公司账号', 0, 0);

INSERT INTO role_permissions (role_id, permission_id, created_at)
SELECT r.id, p.id, 0
FROM roles r
JOIN permissions p ON p.permission_key = 'user:archive:all'
WHERE r.role_key = 'system_admin';

-- Account archival events are immutable audit facts.
CREATE TRIGGER account_archived_audit_no_update
BEFORE UPDATE ON audit_logs
WHEN OLD.action = 'account.archived' OR NEW.action = 'account.archived'
BEGIN
    SELECT RAISE(ABORT, 'account archival audit events are append-only');
END;

CREATE TRIGGER account_archived_audit_no_delete
BEFORE DELETE ON audit_logs
WHEN OLD.action = 'account.archived'
BEGIN
    SELECT RAISE(ABORT, 'account archival audit events are append-only');
END;

-- Account-archival cleanup of task collaborators is separately auditable and immutable.
CREATE TRIGGER task_collaborator_archival_audit_no_update
BEFORE UPDATE ON audit_logs
WHEN OLD.action = 'task.updated'
 AND json_extract(OLD.metadata_json, '$.operation') = 'collaborator.revoked_by_account_archival'
BEGIN
    SELECT RAISE(ABORT, 'task collaborator archival audit is append-only');
END;

CREATE TRIGGER task_collaborator_archival_audit_no_delete
BEFORE DELETE ON audit_logs
WHEN OLD.action = 'task.updated'
 AND json_extract(OLD.metadata_json, '$.operation') = 'collaborator.revoked_by_account_archival'
BEGIN
    SELECT RAISE(ABORT, 'task collaborator archival audit is append-only');
END;
