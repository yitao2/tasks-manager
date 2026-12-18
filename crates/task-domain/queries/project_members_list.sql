-- Project members are visible to project readers, team readers, or global administrators.
SELECT u.id, u.username, u.display_name, u.manager_id
FROM project_members pm
JOIN projects p ON p.id = pm.project_id AND p.status = 'active'
JOIN teams t ON t.id = p.team_id AND t.status = 'active'
JOIN team_members tm ON tm.team_id = p.team_id AND tm.user_id = pm.user_id AND tm.status = 'active'
JOIN users u ON u.id = pm.user_id AND u.status = 'active'
WHERE pm.project_id = ?1
  AND pm.status = 'active'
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
              WHERE actor_membership.team_id = p.team_id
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
                AND ur.scope_id = p.team_id
                AND ur.revoked_at IS NULL
                AND permission.permission_key = 'task:read'
          )
      )
      OR (
          EXISTS (
              SELECT 1
              FROM team_members actor_team_membership
              WHERE actor_team_membership.team_id = p.team_id
                AND actor_team_membership.user_id = ?2
                AND actor_team_membership.status = 'active'
          )
          AND EXISTS (
              SELECT 1
              FROM project_members actor_membership
              WHERE actor_membership.project_id = pm.project_id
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
                AND ur.scope_type = 'project'
                AND ur.scope_id = pm.project_id
                AND ur.revoked_at IS NULL
                AND permission.permission_key = 'task:read:project'
          )
      )
  )
ORDER BY u.display_name, u.id;
