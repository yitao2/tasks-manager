-- Team-scoped account directory; only direct reports in the selected active team are visible.
-- Bind: ?1 actor_id, ?2 team_id, ?3 status, ?4 search_term, ?5 cursor_id, ?6 limit.
SELECT
    target.id,
    target.username,
    target.display_name,
    target.status,
    target.manager_id,
    target.created_at
FROM users AS actor
JOIN teams AS target_team
  ON target_team.id = ?2
 AND target_team.status = 'active'
JOIN team_members AS actor_membership
  ON actor_membership.team_id = target_team.id
 AND actor_membership.user_id = actor.id
 AND actor_membership.status = 'active'
JOIN team_members AS target_membership
  ON target_membership.team_id = target_team.id
 AND target_membership.status = 'active'
JOIN users AS target
  ON target.id = target_membership.user_id
 AND target.manager_id = actor.id
WHERE actor.id = ?1
  AND actor.status = 'active'
  AND EXISTS (
      SELECT 1
      FROM user_roles AS actor_role
      JOIN role_permissions AS role_mapping ON role_mapping.role_id = actor_role.role_id
      JOIN permissions AS permission ON permission.id = role_mapping.permission_id
      WHERE actor_role.user_id = actor.id
        AND actor_role.scope_type = 'team'
        AND actor_role.scope_id = target_team.id
        AND actor_role.revoked_at IS NULL
        AND permission.permission_key = 'user:read:team'
  )
  AND (?3 IS NULL OR target.status = ?3)
  AND (
      ?4 IS NULL
      OR instr(lower(target.username), lower(?4)) > 0
      OR instr(lower(target.display_name), lower(?4)) > 0
  )
  AND (?5 IS NULL OR target.id < ?5)
ORDER BY target.id DESC
LIMIT ?6;
