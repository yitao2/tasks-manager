-- Current blocked-task reason distribution for the authenticated user's visible tasks.
-- Bind: ?1 actor_id.
WITH visible_tasks AS (
    SELECT DISTINCT t.id, t.status, t.due_date, t.original_due_date, t.updated_at
    FROM tasks t
    WHERE t.archived_at IS NULL
      AND (t.assignee_id = ?1 OR EXISTS (
          SELECT 1 FROM task_collaborators tc
          WHERE tc.task_id = t.id AND tc.user_id = ?1
      ))
      AND EXISTS (SELECT 1 FROM users u WHERE u.id = ?1 AND u.status = 'active')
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
                  JOIN teams team_scope ON team_scope.id = tm.team_id AND team_scope.status = 'active'
                  WHERE tm.team_id = t.team_id AND tm.user_id = ?1 AND tm.status = 'active'
              )
              AND EXISTS (
                  SELECT 1 FROM user_roles ur
                  JOIN role_permissions rp ON rp.role_id = ur.role_id
                  JOIN permissions p ON p.id = rp.permission_id
                  WHERE ur.user_id = ?1 AND ur.scope_type = 'team'
                    AND ur.scope_id = t.team_id AND ur.revoked_at IS NULL
                    AND p.permission_key = 'task:read'
              )
          )
          OR (
              t.project_id IS NOT NULL
              AND EXISTS (
                  SELECT 1 FROM team_members tm
                  JOIN teams team_scope ON team_scope.id = tm.team_id AND team_scope.status = 'active'
                  WHERE tm.team_id = t.team_id AND tm.user_id = ?1 AND tm.status = 'active'
              )
              AND EXISTS (
                  SELECT 1 FROM project_members pm
                  JOIN projects project_scope ON project_scope.id = pm.project_id
                    AND project_scope.team_id = t.team_id AND project_scope.status = 'active'
                  WHERE pm.project_id = t.project_id AND pm.user_id = ?1 AND pm.status = 'active'
              )
              AND EXISTS (
                  SELECT 1 FROM user_roles ur
                  JOIN role_permissions rp ON rp.role_id = ur.role_id
                  JOIN permissions p ON p.id = rp.permission_id
                  WHERE ur.user_id = ?1 AND ur.scope_type = 'project'
                    AND ur.scope_id = t.project_id AND ur.revoked_at IS NULL
                    AND p.permission_key = 'task:read:project'
              )
          )
      )
),
SELECT
    COALESCE(NULLIF(TRIM(latest.blocker), ''), '未填写') AS reason,
    COUNT(*) AS task_count
FROM visible_tasks task
LEFT JOIN task_updates latest ON latest.id = (
    SELECT candidate.id
    FROM task_updates candidate INDEXED BY idx_task_updates_task_created_id
    WHERE candidate.task_id = task.id
    ORDER BY candidate.created_at DESC, candidate.id DESC
    LIMIT 1
)
WHERE task.status = 'blocked'
GROUP BY reason
ORDER BY task_count DESC, reason COLLATE NOCASE
LIMIT 10;
