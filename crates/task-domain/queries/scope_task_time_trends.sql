-- Shanghai-calendar event trends for an authorized team or project scope.
-- Bind: ?1 actor_id, ?2 scope_type, ?3 scope_id,
-- ?4 window_start_utc_ms, ?5 window_end_exclusive_utc_ms, ?6 granularity.
WITH RECURSIVE authorized_scope AS (
    SELECT team_scope.id AS team_id, NULL AS project_id
    FROM teams team_scope
    WHERE ?2 = 'team'
      AND team_scope.id = ?3
      AND team_scope.status = 'active'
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
                  WHERE tm.team_id = team_scope.id
                    AND tm.user_id = ?1 AND tm.status = 'active'
              )
              AND EXISTS (
                  SELECT 1 FROM user_roles ur
                  JOIN role_permissions rp ON rp.role_id = ur.role_id
                  JOIN permissions p ON p.id = rp.permission_id
                  WHERE ur.user_id = ?1 AND ur.scope_type = 'team'
                    AND ur.scope_id = team_scope.id AND ur.revoked_at IS NULL
                    AND p.permission_key = 'task:read'
              )
          )
      )

    UNION ALL

    SELECT project.team_id, project.id
    FROM projects project
    JOIN teams team_scope
      ON team_scope.id = project.team_id
     AND team_scope.status = 'active'
    WHERE ?2 = 'project'
      AND project.id = ?3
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
                  WHERE tm.team_id = project.team_id
                    AND tm.user_id = ?1 AND tm.status = 'active'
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
                  WHERE tm.team_id = project.team_id
                    AND tm.user_id = ?1 AND tm.status = 'active'
              )
              AND EXISTS (
                  SELECT 1 FROM project_members pm
                  WHERE pm.project_id = project.id
                    AND pm.user_id = ?1 AND pm.status = 'active'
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
),
visible_tasks AS (
    SELECT task.id, task.status, task.due_date, task.original_due_date
    FROM tasks task
    WHERE task.archived_at IS NULL
      AND EXISTS (
          SELECT 1
          FROM authorized_scope scope
          WHERE scope.team_id = task.team_id
            AND (
                (?2 = 'team' AND scope.project_id IS NULL)
                OR (?2 = 'project' AND scope.project_id = task.project_id)
            )
      )
),
calendar_days(day) AS (
    SELECT date(CAST(?4 AS INTEGER) / 1000, 'unixepoch', '+8 hours')
    UNION ALL
    SELECT date(day, '+1 day')
    FROM calendar_days
    WHERE day < date((CAST(?5 AS INTEGER) - 1) / 1000, 'unixepoch', '+8 hours')
),
calendar_buckets AS (
    SELECT DISTINCT
        CASE ?6
            WHEN 'day' THEN day
            WHEN 'week' THEN date(
                day,
                '-' || ((CAST(strftime('%w', day) AS INTEGER) + 6) % 7) || ' days'
            )
            ELSE strftime('%Y-%m-01', day)
        END AS bucket_start
    FROM calendar_days
    WHERE EXISTS (SELECT 1 FROM authorized_scope)
),
event_local_days AS (
    SELECT
        event.event_type,
        date(event.created_at / 1000, 'unixepoch', '+8 hours') AS local_day
    FROM task_events event INDEXED BY idx_task_events_analytics_event_range
    JOIN visible_tasks visible ON visible.id = event.task_id
    WHERE event.created_at >= ?4
      AND event.created_at < ?5
      AND event.event_type IN (
          'task.created',
          'task.completed_first',
          'task.completed_again'
      )
),
event_buckets AS (
    SELECT
        event_type,
        CASE ?6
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
    ?6 AS granularity,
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
