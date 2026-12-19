-- Project progress summary. Bind: ?1 actor_id, ?2 project_id.
-- The authorization predicate is applied before task aggregation.
SELECT
    project.id AS project_id,
    project.name AS project_name,
    project.team_id,
    team_scope.name AS team_name,
    COUNT(CASE WHEN task.status != 'cancelled' THEN task.id END) AS active_task_count,
    COUNT(CASE WHEN task.status = 'done' THEN task.id END) AS completed_task_count,
    COUNT(CASE WHEN task.status = 'cancelled' THEN task.id END) AS cancelled_task_count,
    COUNT(CASE WHEN task.status != 'cancelled' AND task.estimate_minutes IS NOT NULL THEN task.id END)
        AS estimated_task_count,
    COALESCE(SUM(CASE WHEN task.status != 'cancelled' THEN task.estimate_minutes ELSE 0 END), 0)
        AS estimated_minutes_total,
    COALESCE(SUM(CASE WHEN task.status != 'cancelled' AND task.estimate_minutes IS NOT NULL
        THEN task.estimate_minutes * task.progress ELSE 0 END), 0)
        AS weighted_progress_numerator
FROM projects project
JOIN teams team_scope ON team_scope.id = project.team_id AND team_scope.status = 'active'
LEFT JOIN tasks task ON task.project_id = project.id AND task.archived_at IS NULL
WHERE project.id = ?2
  AND project.status = 'active'
  AND EXISTS (SELECT 1 FROM users actor WHERE actor.id = ?1 AND actor.status = 'active')
  AND (
      EXISTS (
          SELECT 1 FROM user_roles ur
          JOIN roles r ON r.id = ur.role_id
          JOIN role_permissions rp ON rp.role_id = r.id
          JOIN permissions p ON p.id = rp.permission_id
          WHERE ur.user_id = ?1 AND ur.scope_type = 'global'
            AND ur.scope_id IS NULL AND ur.revoked_at IS NULL
            AND p.permission_key = 'system:admin'
      )
      OR (
          EXISTS (
              SELECT 1 FROM team_members tm
              WHERE tm.team_id = project.team_id AND tm.user_id = ?1 AND tm.status = 'active'
          )
          AND EXISTS (
              SELECT 1 FROM user_roles ur
              JOIN role_permissions rp ON rp.role_id = ur.role_id
              JOIN permissions p ON p.id = rp.permission_id
              WHERE ur.user_id = ?1 AND ur.scope_type = 'team'
                AND ur.scope_id = project.team_id AND ur.revoked_at IS NULL
                AND p.permission_key = 'task:read'
          )
      )
      OR (
          EXISTS (
              SELECT 1 FROM team_members tm
              WHERE tm.team_id = project.team_id AND tm.user_id = ?1 AND tm.status = 'active'
          )
          AND EXISTS (
              SELECT 1 FROM project_members pm
              WHERE pm.project_id = project.id AND pm.user_id = ?1 AND pm.status = 'active'
          )
          AND EXISTS (
              SELECT 1 FROM user_roles ur
              JOIN role_permissions rp ON rp.role_id = ur.role_id
              JOIN permissions p ON p.id = rp.permission_id
              WHERE ur.user_id = ?1 AND ur.scope_type = 'project'
                AND ur.scope_id = project.id AND ur.revoked_at IS NULL
                AND p.permission_key = 'task:read:project'
          )
      )
)
GROUP BY project.id, project.name, project.team_id, team_scope.name;
