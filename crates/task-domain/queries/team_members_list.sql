-- Team members are visible only to team readers or global administrators.
SELECT u.id, u.username, u.display_name, u.manager_id
FROM team_members tm
JOIN teams t ON t.id = tm.team_id AND t.status = 'active'
JOIN users u ON u.id = tm.user_id AND u.status = 'active'
WHERE tm.team_id = ?1
  AND tm.status = 'active'
  AND (
      EXISTS (
          SELECT 1
          FROM user_roles ur
          JOIN roles r ON r.id = ur.role_id
          JOIN role_permissions rp ON rp.role_id = r.id
          JOIN permissions permission ON permission.id = rp.permission_id
          WHERE ur.user_id = ?2
            AND ur.scope_type = 'global'
            AND ur.scope_id IS NULL
            AND ur.revoked_at IS NULL
            AND permission.permission_key = 'system:admin'
      )
      OR (
          EXISTS (
              SELECT 1
              FROM team_members actor_membership
              WHERE actor_membership.team_id = tm.team_id
                AND actor_membership.user_id = ?2
                AND actor_membership.status = 'active'
          )
          AND EXISTS (
              SELECT 1
              FROM user_roles ur
              JOIN roles r ON r.id = ur.role_id
              JOIN role_permissions rp ON rp.role_id = r.id
              JOIN permissions permission ON permission.id = rp.permission_id
              WHERE ur.user_id = ?2
                AND ur.scope_type = 'team'
                AND ur.scope_id = tm.team_id
                AND ur.revoked_at IS NULL
                AND permission.permission_key = 'task:read'
          )
      )
  )
ORDER BY u.display_name, u.id;
