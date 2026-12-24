-- Separate global account profile update permission from read/create/disable/reset.
-- This permission is only assigned to active system administrators.
INSERT INTO permissions (
    id, permission_key, scope_type, description, created_at, delegable
)
VALUES (
    36, 'user:update:all', 'global', '修改全公司账号资料', 0, 0
);

INSERT INTO role_permissions (role_id, permission_id, created_at)
SELECT roles.id, permissions.id, 0
FROM roles
JOIN permissions
    ON permissions.permission_key = 'user:update:all'
WHERE roles.role_key = 'system_admin';
