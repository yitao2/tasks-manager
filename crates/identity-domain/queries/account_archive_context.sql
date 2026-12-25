SELECT
    actor.id AS actor_id,
    actor.status AS actor_status,
    CASE WHEN EXISTS (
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
          AND p.permission_key = 'user:archive:all'
    ) THEN 1 ELSE 0 END AS actor_can_archive,
    target.id AS target_id,
    target.status AS target_status,
    target.auth_version AS target_auth_version,
    (
        SELECT COUNT(*)
        FROM users direct_report
        WHERE direct_report.manager_id = target.id
          AND direct_report.status = 'active'
    ) AS active_direct_report_count,
    (
        SELECT COUNT(DISTINCT active_admin.id)
        FROM users active_admin
        JOIN user_roles admin_role
          ON admin_role.user_id = active_admin.id
         AND admin_role.scope_type = 'global'
         AND admin_role.scope_id IS NULL
         AND admin_role.revoked_at IS NULL
        JOIN roles admin_role_definition
          ON admin_role_definition.id = admin_role.role_id
         AND admin_role_definition.role_key = 'system_admin'
        WHERE active_admin.status = 'active'
    ) AS active_system_admin_count
FROM users actor
LEFT JOIN users target ON target.id = ?1
WHERE actor.id = ?2
LIMIT 1;
