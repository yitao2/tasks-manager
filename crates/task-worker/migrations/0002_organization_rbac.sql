-- Organization and normalized RBAC schema.
-- Depends on 0001_identity.sql. Apply locally/CI first; remote D1 remains separately gated.

CREATE TABLE teams (
    id INTEGER PRIMARY KEY,
    team_key TEXT NOT NULL UNIQUE CHECK (length(trim(team_key)) > 0),
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    description TEXT,
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'archived')),
    created_by INTEGER NOT NULL REFERENCES users(id),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX idx_teams_status_name ON teams(status, name, id);

CREATE TABLE team_members (
    id INTEGER PRIMARY KEY,
    team_id INTEGER NOT NULL REFERENCES teams(id),
    user_id INTEGER NOT NULL REFERENCES users(id),
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'inactive')),
    joined_at INTEGER NOT NULL,
    left_at INTEGER,
    UNIQUE(team_id, user_id),
    CHECK ((status = 'active' AND left_at IS NULL) OR status = 'inactive')
);

CREATE INDEX idx_team_members_user_status ON team_members(user_id, status, team_id);
CREATE INDEX idx_team_members_team_status ON team_members(team_id, status, user_id);

CREATE TABLE projects (
    id INTEGER PRIMARY KEY,
    team_id INTEGER NOT NULL REFERENCES teams(id),
    project_key TEXT NOT NULL CHECK (length(trim(project_key)) > 0),
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    description TEXT,
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'archived')),
    created_by INTEGER NOT NULL REFERENCES users(id),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE(team_id, project_key)
);

CREATE INDEX idx_projects_team_status ON projects(team_id, status, name, id);

CREATE TABLE project_members (
    id INTEGER PRIMARY KEY,
    project_id INTEGER NOT NULL REFERENCES projects(id),
    user_id INTEGER NOT NULL REFERENCES users(id),
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'inactive')),
    joined_at INTEGER NOT NULL,
    left_at INTEGER,
    UNIQUE(project_id, user_id),
    CHECK ((status = 'active' AND left_at IS NULL) OR status = 'inactive')
);

CREATE INDEX idx_project_members_user_status
    ON project_members(user_id, status, project_id);
CREATE INDEX idx_project_members_project_status
    ON project_members(project_id, status, user_id);

-- roles/permissions are the only authorization definition source.
-- team_members/project_members deliberately contain membership status only.
CREATE TABLE roles (
    id INTEGER PRIMARY KEY,
    role_key TEXT NOT NULL UNIQUE CHECK (length(trim(role_key)) > 0),
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    scope_type TEXT NOT NULL CHECK (scope_type IN ('global', 'team', 'project')),
    is_system INTEGER NOT NULL DEFAULT 1 CHECK (is_system IN (0, 1)),
    created_at INTEGER NOT NULL
);

CREATE TABLE permissions (
    id INTEGER PRIMARY KEY,
    permission_key TEXT NOT NULL UNIQUE CHECK (length(trim(permission_key)) > 0),
    scope_type TEXT NOT NULL CHECK (scope_type IN ('global', 'team', 'project')),
    description TEXT NOT NULL CHECK (length(trim(description)) > 0),
    created_at INTEGER NOT NULL
);

CREATE TABLE role_permissions (
    role_id INTEGER NOT NULL REFERENCES roles(id),
    permission_id INTEGER NOT NULL REFERENCES permissions(id),
    created_at INTEGER NOT NULL,
    PRIMARY KEY(role_id, permission_id)
);

CREATE INDEX idx_role_permissions_permission
    ON role_permissions(permission_id, role_id);

CREATE TABLE user_roles (
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id),
    role_id INTEGER NOT NULL REFERENCES roles(id),
    scope_type TEXT NOT NULL CHECK (scope_type IN ('global', 'team', 'project')),
    scope_id INTEGER,
    granted_by INTEGER NOT NULL REFERENCES users(id),
    created_at INTEGER NOT NULL,
    revoked_at INTEGER,
    CHECK (
        (scope_type = 'global' AND scope_id IS NULL)
        OR (scope_type IN ('team', 'project') AND scope_id IS NOT NULL AND scope_id > 0)
    )
);

CREATE UNIQUE INDEX idx_user_roles_active_global
    ON user_roles(user_id, role_id)
    WHERE scope_type = 'global' AND revoked_at IS NULL;
CREATE UNIQUE INDEX idx_user_roles_active_scoped
    ON user_roles(user_id, role_id, scope_type, scope_id)
    WHERE scope_type IN ('team', 'project') AND revoked_at IS NULL;
CREATE INDEX idx_user_roles_user_active
    ON user_roles(user_id, scope_type, scope_id, role_id)
    WHERE revoked_at IS NULL;
CREATE INDEX idx_user_roles_scope_active
    ON user_roles(scope_type, scope_id, role_id, user_id)
    WHERE revoked_at IS NULL;

CREATE TRIGGER user_roles_validate_scope_insert
BEFORE INSERT ON user_roles
BEGIN
    SELECT CASE
        WHEN NOT EXISTS (
            SELECT 1 FROM roles
            WHERE id = NEW.role_id AND scope_type = NEW.scope_type
        ) THEN RAISE(ABORT, 'user role scope does not match role definition')
    END;
    SELECT CASE
        WHEN NEW.scope_type = 'team'
         AND NOT EXISTS (
            SELECT 1 FROM teams WHERE id = NEW.scope_id AND status = 'active'
         ) THEN RAISE(ABORT, 'team role requires an active team')
    END;
    SELECT CASE
        WHEN NEW.scope_type = 'project'
         AND NOT EXISTS (
            SELECT 1 FROM projects WHERE id = NEW.scope_id AND status = 'active'
         ) THEN RAISE(ABORT, 'project role requires an active project')
    END;
    SELECT CASE
        WHEN NEW.scope_type = 'team'
         AND NOT EXISTS (
            SELECT 1 FROM team_members
            WHERE team_id = NEW.scope_id AND user_id = NEW.user_id AND status = 'active'
         ) THEN RAISE(ABORT, 'team role requires active team membership')
    END;
    SELECT CASE
        WHEN NEW.scope_type = 'project'
         AND NOT EXISTS (
            SELECT 1 FROM project_members
            WHERE project_id = NEW.scope_id AND user_id = NEW.user_id AND status = 'active'
         ) THEN RAISE(ABORT, 'project role requires active project membership')
    END;
END;

CREATE TRIGGER user_roles_validate_scope_update
BEFORE UPDATE OF user_id, role_id, scope_type, scope_id, granted_by, created_at ON user_roles
BEGIN
    SELECT RAISE(ABORT, 'user role assignment identity is immutable');
END;

CREATE TRIGGER role_permissions_validate_scope_insert
BEFORE INSERT ON role_permissions
BEGIN
    SELECT CASE
        WHEN NOT EXISTS (
            SELECT 1
            FROM roles r
            INNER JOIN permissions p ON p.id = NEW.permission_id
            WHERE r.id = NEW.role_id AND r.scope_type = p.scope_type
        ) THEN RAISE(ABORT, 'permission scope does not match role scope')
    END;
END;

CREATE TRIGGER role_permissions_validate_scope_update
BEFORE UPDATE ON role_permissions
BEGIN
    SELECT RAISE(ABORT, 'role permission definitions are immutable');
END;

-- Stable system role catalog. Role grants are created only by audited application use cases.
INSERT INTO roles (id, role_key, name, scope_type, is_system, created_at) VALUES
    (1, 'system_admin', '系统管理员', 'global', 1, 0),
    (2, 'employee', '公司成员', 'global', 1, 0),
    (3, 'team_leader', '团队负责人', 'team', 1, 0),
    (4, 'team_member', '团队成员', 'team', 1, 0),
    (5, 'project_leader', '项目负责人', 'project', 1, 0),
    (6, 'project_member', '项目成员', 'project', 1, 0);

INSERT INTO permissions (id, permission_key, scope_type, description, created_at) VALUES
    (1, 'system:admin', 'global', '系统级管理与跨资源授权', 0),
    (2, 'user:read:all', 'global', '读取全公司账号', 0),
    (3, 'user:create', 'global', '创建公司账号', 0),
    (4, 'user:change_manager', 'global', '修改直属上级', 0),
    (5, 'audit:read', 'global', '读取管理审计记录', 0),
    (6, 'user:read:team', 'team', '读取授权团队账号', 0),
    (7, 'user:create:direct_report', 'team', '在授权团队创建直属普通成员', 0),
    (8, 'team:manage', 'team', '管理授权团队', 0),
    (9, 'role:assign:team_member', 'team', '管理授权团队普通成员角色', 0),
    (10, 'task:read', 'team', '读取授权团队任务', 0),
    (11, 'task:create', 'team', '在授权团队创建任务', 0),
    (12, 'task:assign', 'team', '在授权团队分配任务', 0),
    (13, 'task:update:own', 'team', '更新本人负责的任务', 0),
    (14, 'task:reopen', 'team', '重新打开授权团队任务', 0),
    (15, 'project:read', 'project', '读取授权项目', 0),
    (16, 'project:manage', 'project', '管理授权项目', 0),
    (17, 'project:manage_members', 'project', '管理授权项目成员', 0),
    (18, 'task:read:project', 'project', '读取授权项目任务', 0),
    (19, 'task:create:project', 'project', '在授权项目创建任务', 0),
    (20, 'task:assign:project', 'project', '在授权项目分配任务', 0),
    (21, 'user:read:self', 'global', '读取本人账号资料', 0);

INSERT INTO role_permissions (role_id, permission_id, created_at)
SELECT 1, id, 0 FROM permissions WHERE scope_type = 'global';

INSERT INTO role_permissions (role_id, permission_id, created_at)
SELECT 2, id, 0 FROM permissions
WHERE permission_key = 'user:read:self';

INSERT INTO role_permissions (role_id, permission_id, created_at)
SELECT 3, id, 0 FROM permissions
WHERE permission_key IN (
    'user:read:team', 'user:create:direct_report', 'team:manage',
    'role:assign:team_member', 'task:read', 'task:create', 'task:assign',
    'task:reopen'
);

INSERT INTO role_permissions (role_id, permission_id, created_at)
SELECT 4, id, 0 FROM permissions
WHERE permission_key IN ('task:read', 'task:create', 'task:update:own');

INSERT INTO role_permissions (role_id, permission_id, created_at)
SELECT 5, id, 0 FROM permissions
WHERE permission_key IN (
    'project:read', 'project:manage', 'project:manage_members',
    'task:read:project', 'task:create:project', 'task:assign:project'
);

INSERT INTO role_permissions (role_id, permission_id, created_at)
SELECT 6, id, 0 FROM permissions
WHERE permission_key IN ('project:read', 'task:read:project', 'task:create:project');
