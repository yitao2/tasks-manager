-- Archived projects are visible to a current system administrator, including
-- projects cascaded by an archived team. A team manager can see archived projects
-- only while the owning team and their team membership remain active.
SELECT p.id, p.team_id, p.project_key, p.name, p.description, p.version, p.status
FROM projects p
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
          FROM teams t
          JOIN team_members tm
            ON tm.team_id = t.id
           AND tm.user_id = ?1
           AND tm.status = 'active'
          JOIN user_roles ur
            ON ur.user_id = ?1
           AND ur.scope_type = 'team'
           AND ur.scope_id = t.id
           AND ur.revoked_at IS NULL
          JOIN role_permissions rp ON rp.role_id = ur.role_id
          JOIN permissions permission ON permission.id = rp.permission_id
          WHERE t.id = p.team_id
            AND t.status = 'active'
            AND permission.permission_key = 'team:manage'
      )
  )
ORDER BY p.name, p.id;
