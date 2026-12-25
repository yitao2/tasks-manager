UPDATE users
SET status = 'archived',
    auth_version = ?1,
    updated_at = ?2
WHERE id = ?3
  AND status = 'disabled'
  AND auth_version = ?4
  AND CAST(?1 AS INTEGER) = CAST(?4 AS INTEGER) + 1
  AND EXISTS (
      SELECT 1
      FROM users actor
      JOIN user_roles actor_role
        ON actor_role.user_id = actor.id
       AND actor_role.scope_type = 'global'
       AND actor_role.scope_id IS NULL
       AND actor_role.revoked_at IS NULL
      JOIN roles actor_role_definition
        ON actor_role_definition.id = actor_role.role_id
       AND actor_role_definition.role_key = 'system_admin'
      JOIN role_permissions rp ON rp.role_id = actor_role.role_id
      JOIN permissions p
        ON p.id = rp.permission_id
       AND p.permission_key = 'user:archive:all'
      WHERE actor.id = ?5
        AND actor.status = 'active'
  )
  AND NOT EXISTS (
      SELECT 1
      FROM users direct_report
      WHERE direct_report.manager_id = users.id
        AND direct_report.status = 'active'
  )
  AND (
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
  ) >= 1;
