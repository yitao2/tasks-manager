-- Conditional status update. The actor must still hold the explicit
-- global user:disable:all permission at write time.
UPDATE users
SET
    status = ?1,
    auth_version = ?2,
    updated_at = ?3
WHERE id = ?4
  AND status = ?5
  AND auth_version = ?6
  AND EXISTS (
      SELECT 1
      FROM users actor
      WHERE actor.id = ?7
        AND actor.status = 'active'
        AND EXISTS (
            SELECT 1
            FROM user_roles ur
            JOIN roles r ON r.id = ur.role_id
            JOIN role_permissions rp ON rp.role_id = r.id
            JOIN permissions p ON p.id = rp.permission_id
            WHERE ur.user_id = actor.id
              AND ur.scope_type = 'global'
              AND ur.scope_id IS NULL
              AND ur.revoked_at IS NULL
              AND r.role_key = 'system_admin'
              AND p.permission_key = 'user:disable:all'
        )
  )
  AND NOT (
      ?8 = 'disabled'
      AND ?9 = 'active'
      AND EXISTS (
          SELECT 1
          FROM user_roles target_role
          JOIN roles target_role_definition ON target_role_definition.id = target_role.role_id
          WHERE target_role.user_id = users.id
            AND target_role.scope_type = 'global'
            AND target_role.scope_id IS NULL
            AND target_role.revoked_at IS NULL
            AND target_role_definition.role_key = 'system_admin'
      )
      AND (
          SELECT COUNT(DISTINCT active_user.id)
          FROM users active_user
          JOIN user_roles admin_role ON admin_role.user_id = active_user.id
          JOIN roles admin_role_definition ON admin_role_definition.id = admin_role.role_id
          WHERE active_user.status = 'active'
            AND admin_role.scope_type = 'global'
            AND admin_role.scope_id IS NULL
            AND admin_role.revoked_at IS NULL
            AND admin_role_definition.role_key = 'system_admin'
      ) <= 1
  );
