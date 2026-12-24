-- Update only the non-authentication profile fields of a non-archived account.
-- A missing field is preserved; an empty email string explicitly clears the email.
-- The actor must be an active system administrator with the explicit global permission.
UPDATE users AS target
SET
    display_name = CASE WHEN ?1 = 1 THEN ?2 ELSE target.display_name END,
    email = CASE WHEN ?3 = 1 THEN NULLIF(trim(?4), '') ELSE target.email END,
    updated_at = ?5
WHERE target.id = ?6
  AND target.status IN ('pending', 'active', 'disabled')
  AND (?1 = 0 OR (length(trim(?2)) > 0 AND length(?2) <= 120))
  AND (?3 = 0 OR length(?4) <= 320)
  AND (?1 = 1 OR ?3 = 1)
  AND (
      (?1 = 1 AND target.display_name IS NOT ?2)
      OR (?3 = 1 AND target.email IS NOT NULLIF(trim(?4), ''))
  )
  AND EXISTS (
      SELECT 1
      FROM users actor
      JOIN user_roles actor_role
          ON actor_role.user_id = actor.id
      JOIN roles actor_role_definition
          ON actor_role_definition.id = actor_role.role_id
      JOIN role_permissions actor_permission
          ON actor_permission.role_id = actor_role_definition.id
      JOIN permissions permission_definition
          ON permission_definition.id = actor_permission.permission_id
      WHERE actor.id = ?7
        AND actor.status = 'active'
        AND actor_role.scope_type = 'global'
        AND actor_role.scope_id IS NULL
        AND actor_role.revoked_at IS NULL
        AND actor_role_definition.role_key = 'system_admin'
        AND permission_definition.permission_key = 'user:update:all'
  );
