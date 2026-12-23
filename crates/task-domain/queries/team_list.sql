-- Active teams in which the current user has an active membership.
SELECT t.id, t.team_key, t.name, t.description, t.version, t.status
FROM teams t
WHERE t.status = 'active'
  AND (
      EXISTS (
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
      OR EXISTS (
          SELECT 1
          FROM team_members tm
          WHERE tm.team_id = t.id
            AND tm.user_id = ?1
            AND tm.status = 'active'
      )
  )
ORDER BY t.name, t.id;
