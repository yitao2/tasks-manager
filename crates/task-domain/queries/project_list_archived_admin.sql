-- Archived projects are visible to a current system administrator or an
-- active team manager in the owning active team. Project-level roles were
-- permanently revoked when the project was archived, so they cannot restore it.
SELECT p.id, p.team_id, p.project_key, p.name, p.description, p.version, p.status
FROM projects p
JOIN teams t ON t.id = p.team_id AND t.status = 'active'
WHERE p.status = 'archived'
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
      OR EXISTS (
          SELECT 1
          FROM user_roles ur
          JOIN role_permissions rp ON rp.role_id = ur.role_id
          JOIN permissions permission ON permission.id = rp.permission_id
          JOIN team_members tm
            ON tm.team_id = p.team_id
           AND tm.user_id = ur.user_id
           AND tm.status = 'active'
          WHERE ur.user_id = ?1
            AND ur.scope_type = 'team'
            AND ur.scope_id = p.team_id
            AND ur.revoked_at IS NULL
            AND permission.permission_key = 'team:manage'
      )
  )
ORDER BY p.name, p.id;
