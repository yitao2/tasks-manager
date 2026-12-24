SELECT 1 AS allowed
FROM users actor
JOIN teams target_team
  ON target_team.id = ?3
 AND target_team.status = 'active'
JOIN team_members actor_membership
  ON actor_membership.team_id = target_team.id
 AND actor_membership.user_id = actor.id
 AND actor_membership.status = 'active'
JOIN users target
  ON target.id = ?2
 AND target.manager_id = actor.id
 AND target.status = 'active'
JOIN team_members target_membership
  ON target_membership.team_id = target_team.id
 AND target_membership.user_id = target.id
 AND target_membership.status = 'active'
WHERE actor.id = ?1
  AND actor.status = 'active'
  AND EXISTS (
      SELECT 1
      FROM user_roles actor_role
      JOIN role_permissions role_mapping
        ON role_mapping.role_id = actor_role.role_id
      JOIN permissions permission
        ON permission.id = role_mapping.permission_id
      WHERE actor_role.user_id = actor.id
        AND actor_role.scope_type = 'team'
        AND actor_role.scope_id = target_team.id
        AND actor_role.revoked_at IS NULL
        AND permission.scope_type = 'team'
        AND permission.permission_key = 'user:read:team'
  )
LIMIT 1;
