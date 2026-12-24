-- Load the status-management actor/target snapshot.
-- The actor must be an active system administrator with the explicit global
-- user:disable:all permission; legacy system:admin alone is not sufficient.
SELECT
    actor.id AS actor_id,
    actor.status AS actor_status,
    EXISTS (
        SELECT 1
        FROM user_roles ur
        JOIN roles r ON r.id = ur.role_id
        JOIN role_permissions rp ON rp.role_id = r.id
        JOIN permissions p ON p.id = rp.permission_id
        WHERE ur.user_id = actor.id
          AND ur.scope_type = 'global'
          AND ur.scope_id IS NULL
          AND ur.revoked_at IS NULL
          AND r.role_key = 'system_admin'
          AND p.permission_key = 'user:disable:all'
    ) AS actor_is_system_admin,
    target.id AS target_id,
    target.status AS target_status,
    target.auth_version AS target_auth_version,
    EXISTS (
        SELECT 1
        FROM user_roles ur
        JOIN roles r ON r.id = ur.role_id
        WHERE ur.user_id = target.id
          AND ur.scope_type = 'global'
          AND ur.scope_id IS NULL
          AND ur.revoked_at IS NULL
          AND r.role_key = 'system_admin'
    ) AS target_is_system_admin,
    target.force_password_reset AS target_force_password_reset,
    (
        SELECT COUNT(DISTINCT active_user.id)
        FROM users active_user
        JOIN user_roles admin_role ON admin_role.user_id = active_user.id
        JOIN roles admin_role_definition ON admin_role_definition.id = admin_role.role_id
        WHERE active_user.status = 'active'
          AND admin_role.scope_type = 'global'
          AND admin_role.scope_id IS NULL
          AND admin_role.revoked_at IS NULL
          AND admin_role_definition.role_key = 'system_admin'
    ) AS active_system_admin_count
FROM users actor
LEFT JOIN users target ON target.id = ?1
WHERE actor.id = ?2
LIMIT 1;
