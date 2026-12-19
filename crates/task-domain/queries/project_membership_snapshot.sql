SELECT 'project' AS scope_type, m.project_id AS scope_id, m.user_id,
       m.status, m.joined_at, m.left_at
FROM project_members m
JOIN projects pr ON pr.id = m.project_id AND pr.status = 'active'
JOIN teams t ON t.id = pr.team_id AND t.status = 'active'
WHERE m.project_id = ?2 AND m.user_id = ?3
  AND EXISTS (SELECT 1 FROM users actor WHERE actor.id = ?1 AND actor.status = 'active')
  AND (
      EXISTS (
          SELECT 1 FROM user_roles ur
          JOIN role_permissions rp ON rp.role_id = ur.role_id
          JOIN permissions p ON p.id = rp.permission_id
          WHERE ur.user_id = ?1 AND ur.scope_type = 'global'
            AND ur.scope_id IS NULL AND ur.revoked_at IS NULL
            AND p.permission_key = 'system:admin'
      )
      OR EXISTS (
          SELECT 1
          FROM team_members actor_tm
          JOIN project_members actor_pm ON actor_pm.project_id = pr.id
            AND actor_pm.user_id = ?1 AND actor_pm.status = 'active'
          JOIN user_roles actor_ur ON actor_ur.user_id = ?1
            AND actor_ur.scope_type = 'project' AND actor_ur.scope_id = pr.id
            AND actor_ur.revoked_at IS NULL
          JOIN role_permissions rp ON rp.role_id = actor_ur.role_id
          JOIN permissions p ON p.id = rp.permission_id
          WHERE actor_tm.team_id = pr.team_id AND actor_tm.user_id = ?1
            AND actor_tm.status = 'active'
            AND p.permission_key = 'project:manage_members'
      )
  )
LIMIT 1
