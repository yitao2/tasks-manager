-- Shanghai-calendar event trends for the authenticated user's visible tasks.
-- Bind: ?1 actor_id, ?2 window_start_utc_ms, ?3 window_end_exclusive_utc_ms, ?4 granularity.
WITH RECURSIVE visible_tasks AS (
    SELECT DISTINCT t.id, t.status, t.due_date, t.original_due_date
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
calendar_days(day) AS (
    SELECT date(CAST(?2 AS INTEGER) / 1000, 'unixepoch', '+8 hours')
    UNION ALL
    SELECT date(day, '+1 day')
    FROM calendar_days
    WHERE day < date((CAST(?3 AS INTEGER) - 1) / 1000, 'unixepoch', '+8 hours')
),
calendar_buckets AS (
    SELECT DISTINCT
        CASE ?4
            WHEN 'day' THEN day
            WHEN 'week' THEN date(
                day,
                '-' || ((CAST(strftime('%w', day) AS INTEGER) + 6) % 7) || ' days'
            )
            ELSE strftime('%Y-%m-01', day)
        END AS bucket_start
    FROM calendar_days
),
event_local_days AS (
    SELECT
        event.event_type,
        date(event.created_at / 1000, 'unixepoch', '+8 hours') AS local_day
    FROM task_events event INDEXED BY idx_task_events_analytics_event_range
    JOIN visible_tasks visible ON visible.id = event.task_id
    WHERE event.created_at >= ?2
      AND event.created_at < ?3
      AND event.event_type IN (
          'task.created',
          'task.completed_first',
          'task.completed_again'
      )
),
event_buckets AS (
    SELECT
        event_type,
        CASE ?4
            WHEN 'day' THEN local_day
            WHEN 'week' THEN date(
                local_day,
                '-' || ((CAST(strftime('%w', local_day) AS INTEGER) + 6) % 7) || ' days'
            )
            ELSE strftime('%Y-%m-01', local_day)
        END AS bucket_start
    FROM event_local_days
)
SELECT
    ?4 AS granularity,
    bucket.bucket_start,
    COALESCE(SUM(CASE WHEN event.event_type = 'task.created' THEN 1 ELSE 0 END), 0)
        AS created_task_count,
    COALESCE(SUM(CASE WHEN event.event_type = 'task.completed_first' THEN 1 ELSE 0 END), 0)
        AS first_completed_task_count,
    COALESCE(SUM(CASE WHEN event.event_type = 'task.completed_again' THEN 1 ELSE 0 END), 0)
        AS repeated_completed_task_count
FROM calendar_buckets bucket
LEFT JOIN event_buckets event ON event.bucket_start = bucket.bucket_start
GROUP BY bucket.bucket_start
ORDER BY bucket.bucket_start;
