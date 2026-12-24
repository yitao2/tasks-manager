-- Reset a target user's credential only for a globally authorized active system admin.
-- Never reset an archived account or make the last active system admin require reactivation.
UPDATE users AS target
SET
    password_hash = ?1,
    force_password_reset = 1,
    auth_version = auth_version + 1,
    updated_at = ?2
WHERE target.id = ?3
  AND target.auth_version = ?4
  AND target.status IN ('pending', 'active', 'disabled')
  AND EXISTS (
      SELECT 1
      FROM users actor
      WHERE actor.id = ?5
        AND actor.status = 'active'
        AND EXISTS (
            SELECT 1
            FROM user_roles actor_role
            JOIN roles actor_role_definition
                ON actor_role_definition.id = actor_role.role_id
            JOIN role_permissions actor_permission
                ON actor_permission.role_id = actor_role_definition.id
            JOIN permissions permission_definition
                ON permission_definition.id = actor_permission.permission_id
            WHERE actor_role.user_id = actor.id
              AND actor_role.scope_type = 'global'
              AND actor_role.scope_id IS NULL
              AND actor_role.revoked_at IS NULL
              AND actor_role_definition.role_key = 'system_admin'
              AND permission_definition.permission_key = 'user:reset_password:all'
        )
  )
  AND NOT (
      target.status = 'active'
      AND EXISTS (
          SELECT 1
          FROM user_roles target_role
          JOIN roles target_role_definition
              ON target_role_definition.id = target_role.role_id
          WHERE target_role.user_id = target.id
            AND target_role.scope_type = 'global'
            AND target_role.scope_id IS NULL
            AND target_role.revoked_at IS NULL
            AND target_role_definition.role_key = 'system_admin'
      )
      AND (
          SELECT COUNT(DISTINCT active_user.id)
          FROM users active_user
          JOIN user_roles active_admin_role
              ON active_admin_role.user_id = active_user.id
          JOIN roles active_admin_role_definition
              ON active_admin_role_definition.id = active_admin_role.role_id
          WHERE active_user.status = 'active'
            AND active_admin_role.scope_type = 'global'
            AND active_admin_role.scope_id IS NULL
            AND active_admin_role.revoked_at IS NULL
            AND active_admin_role_definition.role_key = 'system_admin'
      ) <= 1
  );
