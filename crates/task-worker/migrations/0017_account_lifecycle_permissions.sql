-- Explicit account lifecycle permissions.
-- Team-scoped permissions are catalog entries only until their role policy is approved.
INSERT INTO permissions (
    id, permission_key, scope_type, description, created_at, delegable
)
VALUES
    (31, 'user:disable:all', 'global', '禁用或启用全公司账号', 0, 0),
    (32, 'user:reset_password:all', 'global', '重置全公司账号密码', 0, 0),
    (33, 'user:update:team', 'team', '修改授权管理范围内的普通账号资料', 0, 0),
    (34, 'user:disable:team', 'team', '禁用或启用授权管理范围内的下级账号', 0, 0),
    (35, 'user:reset_password:team', 'team', '重置授权管理范围内的下级账号密码', 0, 0);

-- Global lifecycle permissions are explicitly associated with system_admin.
-- No team-scoped lifecycle permission is granted to manager/supervisor/leader roles here.
INSERT INTO role_permissions (role_id, permission_id, created_at)
SELECT roles.id, permissions.id, 0
FROM roles
JOIN permissions
    ON permissions.permission_key IN (
        'user:disable:all',
        'user:reset_password:all'
    )
WHERE roles.role_key = 'system_admin';
