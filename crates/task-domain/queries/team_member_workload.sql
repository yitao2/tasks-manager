-- Current active workload by team member.
-- Bind: ?1 actor_id, ?2 team_id. Empty authorized teams still include their members.
SELECT
    member.team_id,
    team_scope.name AS team_name,
    member.user_id,
    u.display_name,
    COUNT(task.id) AS active_task_count,
    COALESCE(SUM(task.estimate_minutes), 0) AS estimated_minutes,
    COALESCE(SUM(CASE WHEN task.estimate_minutes IS NOT NULL THEN 1 ELSE 0 END), 0)
        AS estimated_task_count,
    COALESCE(SUM(CASE WHEN task.status = 'todo' THEN 1 ELSE 0 END), 0) AS todo_count,
    COALESCE(SUM(CASE WHEN task.status = 'in_progress' THEN 1 ELSE 0 END), 0)
        AS in_progress_count,
    COALESCE(SUM(CASE WHEN task.status = 'blocked' THEN 1 ELSE 0 END), 0) AS blocked_count,
    COALESCE(SUM(CASE WHEN task.status = 'review' THEN 1 ELSE 0 END), 0) AS review_count
FROM team_members member
JOIN users u ON u.id = member.user_id AND u.status = 'active'
JOIN teams team_scope ON team_scope.id = member.team_id AND team_scope.status = 'active'
LEFT JOIN tasks task
    ON task.team_id = member.team_id
   AND task.assignee_id = member.user_id
   AND task.archived_at IS NULL
   AND task.status NOT IN ('done', 'cancelled')
WHERE member.team_id = ?2
  AND member.status = 'active'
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
              SELECT 1 FROM team_members actor_member
              WHERE actor_member.team_id = member.team_id
                AND actor_member.user_id = ?1 AND actor_member.status = 'active'
          )
          AND EXISTS (
              SELECT 1 FROM user_roles ur
              JOIN role_permissions rp ON rp.role_id = ur.role_id
              JOIN permissions p ON p.id = rp.permission_id
              WHERE ur.user_id = ?1 AND ur.scope_type = 'team'
                AND ur.scope_id = member.team_id AND ur.revoked_at IS NULL
                AND p.permission_key = 'task:read'
          )
      )
  )
GROUP BY member.team_id, team_scope.name, member.user_id, u.display_name
ORDER BY member.user_id
LIMIT COALESCE(?3, -1);
