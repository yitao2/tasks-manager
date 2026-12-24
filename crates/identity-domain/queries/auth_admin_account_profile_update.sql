-- Update only the non-authentication profile fields of a non-archived account.
-- The actor must be an active system administrator with the explicit global permission.
UPDATE users AS target
SET
    display_name = ?1,
    email = ?2,
    updated_at = ?3
WHERE target.id = ?4
  AND target.status IN ('pending', 'active', 'disabled')
  AND length(trim(?1)) > 0
  AND (?2 IS NULL OR length(trim(?2)) > 0)
  AND (
      target.display_name <> ?1
      OR target.email IS NOT ?2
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
      WHERE actor.id = ?5
        AND actor.status = 'active'
        AND actor_role.scope_type = 'global'
        AND actor_role.scope_id IS NULL
        AND actor_role.revoked_at IS NULL
        AND actor_role_definition.role_key = 'system_admin'
        AND permission_definition.permission_key = 'user:update:all'
  );
