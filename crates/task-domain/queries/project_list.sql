-- Projects visible through global admin, team-level task read, or project-level task read.
SELECT p.id, p.team_id, p.project_key, p.name, p.description
FROM projects p
JOIN teams t ON t.id = p.team_id AND t.status = 'active'
WHERE p.status = 'active'
  AND (
      EXISTS (
          SELECT 1
          FROM user_roles ur
          JOIN roles r ON r.id = ur.role_id
          JOIN role_permissions rp ON rp.role_id = r.id
          JOIN permissions permission ON permission.id = rp.permission_id
          WHERE ur.user_id = ?1
            AND ur.scope_type = 'global'
            AND ur.scope_id IS NULL
            AND ur.revoked_at IS NULL
            AND permission.permission_key = 'system:admin'
      )
      OR (
          EXISTS (
              SELECT 1
              FROM team_members tm
              WHERE tm.team_id = p.team_id
                AND tm.user_id = ?1
                AND tm.status = 'active'
          )
          AND EXISTS (
              SELECT 1
              FROM user_roles ur
              JOIN roles r ON r.id = ur.role_id
              JOIN role_permissions rp ON rp.role_id = r.id
              JOIN permissions permission ON permission.id = rp.permission_id
              WHERE ur.user_id = ?1
                AND ur.scope_type = 'team'
                AND ur.scope_id = p.team_id
                AND ur.revoked_at IS NULL
                AND permission.permission_key = 'task:read'
          )
      )
      OR (
          EXISTS (
              SELECT 1
              FROM team_members tm
              WHERE tm.team_id = p.team_id
                AND tm.user_id = ?1
                AND tm.status = 'active'
          )
          AND EXISTS (
              SELECT 1
              FROM project_members pm
              WHERE pm.project_id = p.id
                AND pm.user_id = ?1
                AND pm.status = 'active'
          )
          AND EXISTS (
              SELECT 1
              FROM user_roles ur
              JOIN roles r ON r.id = ur.role_id
              JOIN role_permissions rp ON rp.role_id = r.id
              JOIN permissions permission ON permission.id = rp.permission_id
              WHERE ur.user_id = ?1
                AND ur.scope_type = 'project'
                AND ur.scope_id = p.id
                AND ur.revoked_at IS NULL
                AND permission.permission_key = 'task:read:project'
          )
      )
  )
ORDER BY p.name, p.id;
