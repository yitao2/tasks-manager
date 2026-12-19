INSERT INTO team_members (
    team_id, user_id, status, joined_at, joined_by, left_at, left_by
)
SELECT ?2, ?3, 'active', ?4, ?1, NULL, NULL
WHERE EXISTS (SELECT 1 FROM users WHERE id = ?1 AND status = 'active')
  AND EXISTS (SELECT 1 FROM users WHERE id = ?3 AND status = 'active')
  AND EXISTS (SELECT 1 FROM teams WHERE id = ?2 AND status = 'active')
  AND (
      EXISTS (
          SELECT 1 FROM user_roles ur
          JOIN role_permissions rp ON rp.role_id = ur.role_id
          JOIN permissions p ON p.id = rp.permission_id
          WHERE ur.user_id = ?1 AND ur.scope_type = 'global'
            AND ur.scope_id IS NULL AND ur.revoked_at IS NULL
            AND p.permission_key = 'system:admin'
      )
      OR (
          EXISTS (
              SELECT 1 FROM team_members actor_tm
              JOIN teams actor_team ON actor_team.id = actor_tm.team_id
                AND actor_team.status = 'active'
              JOIN user_roles actor_ur ON actor_ur.user_id = actor_tm.user_id
                AND actor_ur.scope_type = 'team'
                AND actor_ur.scope_id = actor_tm.team_id
                AND actor_ur.revoked_at IS NULL
              JOIN role_permissions rp ON rp.role_id = actor_ur.role_id
              JOIN permissions p ON p.id = rp.permission_id
              WHERE actor_tm.team_id = ?2 AND actor_tm.user_id = ?1
                AND actor_tm.status = 'active'
                AND p.permission_key = 'team:manage_members'
          )
          AND EXISTS (
              SELECT 1 FROM users target_user
              WHERE target_user.id = ?3 AND target_user.manager_id = ?1
                AND target_user.status = 'active'
          )
      )
  )
ON CONFLICT(team_id, user_id) DO UPDATE SET
    status = 'active',
    joined_at = CASE
        WHEN team_members.status = 'inactive' THEN excluded.joined_at
        ELSE team_members.joined_at
    END,
    joined_by = CASE
        WHEN team_members.status = 'inactive' THEN excluded.joined_by
        ELSE team_members.joined_by
    END,
    left_at = NULL,
    left_by = NULL
WHERE team_members.status IN ('active', 'inactive')
