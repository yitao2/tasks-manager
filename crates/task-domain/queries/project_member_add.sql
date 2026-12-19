INSERT INTO project_members (
    project_id, user_id, status, joined_at, joined_by, left_at, left_by
)
SELECT ?2, ?3, 'active', ?4, ?1, NULL, NULL
WHERE EXISTS (SELECT 1 FROM users WHERE id = ?1 AND status = 'active')
  AND EXISTS (SELECT 1 FROM users WHERE id = ?3 AND status = 'active')
  AND EXISTS (
      SELECT 1 FROM projects pr
      JOIN teams t ON t.id = pr.team_id AND t.status = 'active'
      JOIN team_members target_tm ON target_tm.team_id = pr.team_id
        AND target_tm.user_id = ?3 AND target_tm.status = 'active'
      WHERE pr.id = ?2 AND pr.status = 'active'
  )
  AND (
      EXISTS (
          SELECT 1 FROM user_roles ur
          JOIN role_permissions rp ON rp.role_id = ur.role_id
          JOIN permissions p ON p.id = rp.permission_id
          WHERE ur.user_id = ?1 AND ur.scope_type = 'global'
            AND ur.scope_id IS NULL AND ur.revoked_at IS NULL
            AND p.permission_key = 'system:admin'
      )
      OR EXISTS (
          SELECT 1
          FROM projects pr
          JOIN teams t ON t.id = pr.team_id AND t.status = 'active'
          JOIN team_members actor_tm ON actor_tm.team_id = pr.team_id
            AND actor_tm.user_id = ?1 AND actor_tm.status = 'active'
          JOIN project_members actor_pm ON actor_pm.project_id = pr.id
            AND actor_pm.user_id = ?1 AND actor_pm.status = 'active'
          JOIN user_roles actor_ur ON actor_ur.user_id = ?1
            AND actor_ur.scope_type = 'project' AND actor_ur.scope_id = pr.id
            AND actor_ur.revoked_at IS NULL
          JOIN role_permissions rp ON rp.role_id = actor_ur.role_id
          JOIN permissions p ON p.id = rp.permission_id
          WHERE pr.id = ?2 AND pr.status = 'active'
            AND p.permission_key = 'project:manage_members'
      )
  )
ON CONFLICT(project_id, user_id) DO UPDATE SET
    status = 'active',
    joined_at = CASE
        WHEN project_members.status = 'inactive' THEN excluded.joined_at
        ELSE project_members.joined_at
    END,
    joined_by = CASE
        WHEN project_members.status = 'inactive' THEN excluded.joined_by
        ELSE project_members.joined_by
    END,
    left_at = NULL,
    left_by = NULL
WHERE project_members.status IN ('active', 'inactive')
