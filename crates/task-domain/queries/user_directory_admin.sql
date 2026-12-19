-- Global account directory; authorization is applied before filters and pagination.
-- Bind: ?1 actor_id, ?2 status, ?3 search_term, ?4 cursor_id, ?5 limit.
SELECT
    u.id,
    u.username,
    u.display_name,
    u.status,
    u.manager_id,
    u.created_at
FROM users AS u
WHERE EXISTS (
    SELECT 1
    FROM users AS actor
    JOIN user_roles AS ur ON ur.user_id = actor.id
    JOIN roles AS role_definition ON role_definition.id = ur.role_id
    JOIN role_permissions AS role_mapping ON role_mapping.role_id = role_definition.id
    JOIN permissions AS permission ON permission.id = role_mapping.permission_id
    WHERE actor.id = ?1
      AND actor.status = 'active'
      AND ur.scope_type = 'global'
      AND ur.scope_id IS NULL
      AND ur.revoked_at IS NULL
      AND permission.permission_key = 'user:read:all'
)
  AND (?2 IS NULL OR u.status = ?2)
  AND (
      ?3 IS NULL
      OR instr(lower(u.username), lower(?3)) > 0
      OR instr(lower(u.display_name), lower(?3)) > 0
  )
  AND (?4 IS NULL OR u.id < ?4)
ORDER BY u.id DESC
LIMIT ?5;
