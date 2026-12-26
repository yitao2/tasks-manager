-- Personal blocked intervals are read from the transactionally maintained interval projection.
-- Bind: ?1 actor_id, ?2 window_start_utc_ms, ?3 window_end_exclusive_utc_ms.
WITH visible_tasks AS (
    SELECT t.id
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
 )
SELECT
    (
        SELECT COALESCE(SUM(
            MIN(interval.ended_at, ?3) - MAX(interval.started_at, ?2)
        ), 0)
        FROM visible_tasks visible
        CROSS JOIN task_blocked_intervals interval
            INDEXED BY idx_task_blocked_intervals_closed_overlap
        WHERE interval.task_id = visible.id
          AND interval.ended_at IS NOT NULL
          AND interval.ended_at > ?2
          AND interval.started_at < ?3
    )
    +
    (
        SELECT COALESCE(SUM(?3 - MAX(interval.started_at, ?2)), 0)
        -- clip open intervals to the report window start
        FROM visible_tasks visible
        CROSS JOIN task_blocked_intervals interval
            INDEXED BY idx_task_blocked_intervals_open_task
        WHERE interval.task_id = visible.id
          AND interval.ended_at IS NULL
          AND interval.started_at < ?3
    ) AS blocked_duration_ms,
    0 AS invalid_event_sequence_count;
