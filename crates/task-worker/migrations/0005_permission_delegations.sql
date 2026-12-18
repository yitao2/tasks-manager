-- Scoped, time-bounded permission delegation.
-- Delegations are additive grants; they never change permanent roles or reporting lines.

ALTER TABLE permissions ADD COLUMN delegable INTEGER NOT NULL DEFAULT 0 CHECK (delegable IN (0, 1));

UPDATE permissions SET delegable = 1 WHERE permission_key IN (
    'task:manage', 'task:assign', 'task:assign:project', 'task:reopen', 'task:review', 'task:reopen:project'
);

INSERT INTO permissions (id, permission_key, scope_type, description, created_at, delegable) VALUES
    (25, 'permission:delegate', 'team', '在授权团队范围内委派可代理权限', 0, 0),
    (26, 'permission:delegate:project', 'project', '在授权项目范围内委派可代理权限', 0, 0);
INSERT INTO role_permissions (role_id, permission_id, created_at) VALUES (3, 25, 0);
INSERT INTO role_permissions (role_id, permission_id, created_at) VALUES (5, 26, 0);

CREATE TABLE permission_delegations (
    id INTEGER PRIMARY KEY,
    delegator_id INTEGER NOT NULL REFERENCES users(id),
    delegatee_id INTEGER NOT NULL REFERENCES users(id),
    scope_type TEXT NOT NULL CHECK (scope_type IN ('team', 'project')),
    scope_id INTEGER NOT NULL CHECK (scope_id > 0),
    permission_id INTEGER NOT NULL REFERENCES permissions(id),
    starts_at INTEGER NOT NULL CHECK (starts_at >= 0),
    expires_at INTEGER NOT NULL CHECK (expires_at > starts_at),
    revoked_at INTEGER,
    revoked_by INTEGER REFERENCES users(id),
    created_by INTEGER NOT NULL REFERENCES users(id),
    created_at INTEGER NOT NULL CHECK (created_at >= 0),
    CHECK (starts_at >= created_at),
    CHECK (delegator_id != delegatee_id),
    CHECK ((revoked_at IS NULL AND revoked_by IS NULL) OR
           (revoked_at IS NOT NULL AND revoked_by IS NOT NULL AND revoked_at >= created_at))
);
CREATE UNIQUE INDEX idx_permission_delegations_active_unique
    ON permission_delegations(delegator_id, delegatee_id, permission_id, scope_type, scope_id)
    WHERE revoked_at IS NULL;
CREATE INDEX idx_permission_delegations_delegatee_active
    ON permission_delegations(delegatee_id, scope_type, scope_id, expires_at)
    WHERE revoked_at IS NULL;
CREATE INDEX idx_permission_delegations_delegator_active
    ON permission_delegations(delegator_id, scope_type, scope_id, expires_at)
    WHERE revoked_at IS NULL;

CREATE TRIGGER permission_delegations_validate_insert
BEFORE INSERT ON permission_delegations
BEGIN
    SELECT CASE WHEN NOT EXISTS (SELECT 1 FROM permissions WHERE id = NEW.permission_id AND scope_type = NEW.scope_type AND delegable = 1)
        THEN RAISE(ABORT, 'permission is not delegable in this scope') END;
    SELECT CASE WHEN NOT EXISTS (SELECT 1 FROM users WHERE id = NEW.delegator_id AND status = 'active')
        OR NOT EXISTS (SELECT 1 FROM users WHERE id = NEW.delegatee_id AND status = 'active')
        THEN RAISE(ABORT, 'delegation users must be active') END;
    SELECT CASE WHEN NEW.scope_type = 'team' AND NOT EXISTS (
        SELECT 1 FROM teams t JOIN team_members tm ON tm.team_id=t.id AND tm.status='active'
        WHERE t.id=NEW.scope_id AND t.status='active' AND tm.user_id=NEW.delegator_id)
        THEN RAISE(ABORT, 'delegator must be an active team member') END;
    SELECT CASE WHEN NEW.scope_type = 'team' AND NOT EXISTS (
        SELECT 1 FROM teams t JOIN team_members tm ON tm.team_id=t.id AND tm.status='active'
        WHERE t.id=NEW.scope_id AND t.status='active' AND tm.user_id=NEW.delegatee_id)
        THEN RAISE(ABORT, 'delegatee must be an active team member') END;
    SELECT CASE WHEN NEW.scope_type = 'project' AND NOT EXISTS (
        SELECT 1 FROM projects p JOIN project_members pm ON pm.project_id=p.id AND pm.status='active'
        WHERE p.id=NEW.scope_id AND p.status='active' AND pm.user_id=NEW.delegator_id)
        THEN RAISE(ABORT, 'delegator must be an active project member') END;
    SELECT CASE WHEN NEW.scope_type = 'project' AND NOT EXISTS (
        SELECT 1 FROM projects p JOIN project_members pm ON pm.project_id=p.id AND pm.status='active'
        WHERE p.id=NEW.scope_id AND p.status='active' AND pm.user_id=NEW.delegatee_id)
        THEN RAISE(ABORT, 'delegatee must be an active project member') END;
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id=ur.role_id
        WHERE ur.user_id=NEW.delegator_id AND ur.scope_type=NEW.scope_type AND ur.scope_id=NEW.scope_id
          AND ur.revoked_at IS NULL AND rp.permission_id=NEW.permission_id)
        THEN RAISE(ABORT, 'delegator must hold the permission directly in the same scope') END;
END;

CREATE TRIGGER permission_delegations_identity_immutable
BEFORE UPDATE OF delegator_id, delegatee_id, scope_type, scope_id, permission_id, starts_at, expires_at, created_by, created_at
ON permission_delegations BEGIN SELECT RAISE(ABORT, 'delegation identity and terms are immutable'); END;
CREATE TRIGGER permission_delegations_revoke_once
BEFORE UPDATE OF revoked_at, revoked_by ON permission_delegations
WHEN OLD.revoked_at IS NOT NULL OR NEW.revoked_at IS NULL OR NEW.revoked_by IS NULL OR NEW.revoked_at < OLD.created_at
BEGIN SELECT RAISE(ABORT, 'delegation can only be revoked once'); END;
CREATE TRIGGER permission_delegations_no_delete
BEFORE DELETE ON permission_delegations BEGIN SELECT RAISE(ABORT, 'delegation records are immutable'); END;

CREATE TABLE permission_delegation_events (
    id INTEGER PRIMARY KEY,
    delegation_id INTEGER NOT NULL REFERENCES permission_delegations(id),
    actor_id INTEGER NOT NULL REFERENCES users(id),
    delegator_id INTEGER NOT NULL REFERENCES users(id),
    delegatee_id INTEGER NOT NULL REFERENCES users(id),
    event_type TEXT NOT NULL CHECK (event_type IN ('delegation.created', 'delegation.revoked')),
    created_at INTEGER NOT NULL CHECK (created_at >= 0),
    metadata_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(metadata_json))
);
CREATE INDEX idx_permission_delegation_events_delegation
    ON permission_delegation_events(delegation_id, created_at DESC, id DESC);
CREATE TRIGGER permission_delegation_events_no_update
BEFORE UPDATE ON permission_delegation_events BEGIN SELECT RAISE(ABORT, 'delegation events are append-only'); END;
CREATE TRIGGER permission_delegation_events_no_delete
BEFORE DELETE ON permission_delegation_events BEGIN SELECT RAISE(ABORT, 'delegation events are append-only'); END;

-- Team management hierarchy: manager -> supervisor -> team leader -> member.
INSERT INTO roles (id, role_key, name, scope_type, is_system, created_at)
VALUES
    (7, 'team_manager', '团队经理', 'team', 1, 0),
    (8, 'team_supervisor', '团队主管', 'team', 1, 0);

INSERT INTO permissions (id, permission_key, scope_type, description, created_at, delegable)
VALUES
    (27, 'role:assign:team_supervisor', 'team', '在授权团队授予直属主管角色', 0, 0),
    (28, 'role:assign:team_leader', 'team', '在授权团队授予直属组长角色', 0, 0);

-- Team manager owns team administration and can create supervisors.
INSERT INTO role_permissions (role_id, permission_id, created_at)
SELECT 7, id, 0 FROM permissions
WHERE permission_key IN (
    'user:read:team',
    'user:create:direct_report',
    'team:manage',
    'role:assign:team_supervisor',
    'task:read',
    'task:create',
    'task:assign',
    'task:manage',
    'task:reopen',
    'permission:delegate'
);

-- Team supervisor can create team leaders and manage task execution in the same team scope.
INSERT INTO role_permissions (role_id, permission_id, created_at)
SELECT 8, id, 0 FROM permissions
WHERE permission_key IN (
    'user:read:team',
    'user:create:direct_report',
    'role:assign:team_leader',
    'task:read',
    'task:create',
    'task:assign',
    'task:manage',
    'task:reopen',
    'permission:delegate'
);

-- Team leaders only create ordinary members; team administration stays with managers.
DELETE FROM role_permissions
WHERE role_id = 3
  AND permission_id = (SELECT id FROM permissions WHERE permission_key = 'team:manage');

