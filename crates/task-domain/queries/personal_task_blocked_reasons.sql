-- Current blocked-task reason distribution for the authenticated user's visible tasks.
-- Personal time-sensitive analytics for the authenticated user's currently visible tasks.
-- Bind: ?1 actor_id, ?2 Shanghai business date (YYYY-MM-DD),
-- ?3 window_start_utc_ms, ?4 window_end_exclusive_utc_ms, ?5 now_utc_ms.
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
latest_updates AS (
    SELECT
        task_update.task_id,
        task_update.blocker,
        ROW_NUMBER() OVER (
            PARTITION BY task_update.task_id
            ORDER BY task_update.created_at DESC, task_update.id DESC
        ) AS update_rank
    FROM task_updates task_update INDEXED BY idx_task_updates_task_created_id
    JOIN visible_tasks visible ON visible.id = task_update.task_id
)
SELECT
    COALESCE(NULLIF(TRIM(latest.blocker), ''), '未填写') AS reason,
    COUNT(*) AS task_count
FROM visible_tasks task
LEFT JOIN latest_updates latest
  ON latest.task_id = task.id
 AND latest.update_rank = 1
WHERE task.status = 'blocked'
GROUP BY reason
ORDER BY task_count DESC, reason COLLATE NOCASE
LIMIT 10;
