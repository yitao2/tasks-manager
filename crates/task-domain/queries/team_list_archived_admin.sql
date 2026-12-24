-- Archived teams are visible only to a current system administrator.
SELECT t.id, t.team_key, t.name, t.description, t.version, t.status
FROM teams t
WHERE t.status = 'archived'
  AND EXISTS (
      SELECT 1
      FROM user_roles ur
      JOIN roles r ON r.id = ur.role_id
      JOIN role_permissions rp ON rp.role_id = r.id
      JOIN permissions p ON p.id = rp.permission_id
      WHERE ur.user_id = ?1
        AND ur.scope_type = 'global'
        AND ur.scope_id IS NULL
        AND ur.revoked_at IS NULL
        AND p.permission_key = 'system:admin'
  )
ORDER BY t.name, t.id;
