-- Archived projects are visible only to a current system administrator.
SELECT p.id, p.team_id, p.project_key, p.name, p.description, p.version, p.status
FROM projects p
WHERE p.status = 'archived'
  AND EXISTS (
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
ORDER BY p.name, p.id;
