-- Personal time-sensitive analytics for the authenticated user's currently visible tasks.
-- Bind: ?1 actor_id, ?2 Shanghai business date (YYYY-MM-DD),
-- ?3 window_start_utc_ms, ?4 window_end_exclusive_utc_ms, ?5 now_utc_ms.
WITH visible_tasks AS MATERIALIZED (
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
period_events AS MATERIALIZED (
    SELECT event.task_id, event.event_type, event.created_at
    FROM task_events event INDEXED BY idx_task_events_analytics_event_range
    JOIN visible_tasks visible ON visible.id = event.task_id
    WHERE event.created_at >= ?3
      AND event.created_at < ?4
      AND event.event_type IN ('task.created', 'task.completed_first', 'task.completed_again')
),
latest_block_events AS MATERIALIZED (
    SELECT event.task_id, event.event_type, event.created_at
    FROM visible_tasks visible
    JOIN task_events event ON event.id = (
        SELECT candidate.id
        FROM task_events candidate INDEXED BY idx_task_events_blocked_task_latest
        WHERE candidate.task_id = visible.id
          AND candidate.event_type IN ('task.blocked', 'task.unblocked')
          AND candidate.created_at <= ?5
        ORDER BY candidate.created_at DESC, candidate.id DESC
        LIMIT 1
    )
),
current_blocked AS MATERIALIZED (
    SELECT
        latest.task_id,
        CAST(?5 AS INTEGER) - latest.created_at AS blocked_age_ms
    FROM latest_block_events latest
    JOIN visible_tasks visible ON visible.id = latest.task_id
    WHERE latest.event_type = 'task.blocked'
      AND visible.status = 'blocked'
)

SELECT
    COALESCE(SUM(CASE
        WHEN due_date IS NOT NULL
         AND due_date < ?2
         AND status NOT IN ('done', 'cancelled')
        THEN 1 ELSE 0 END), 0) AS overdue_task_count,
    (SELECT COUNT(*) FROM period_events WHERE event_type = 'task.created')
        AS created_task_count,
    (SELECT COUNT(*) FROM period_events WHERE event_type = 'task.completed_first')
        AS first_completed_task_count,
    (SELECT COUNT(*) FROM period_events WHERE event_type = 'task.completed_again')
        AS repeated_completed_task_count,
    (
        SELECT COUNT(*)
        FROM period_events event
        JOIN visible_tasks visible ON visible.id = event.task_id
        WHERE event.event_type = 'task.completed_first'
          AND visible.original_due_date IS NOT NULL
    ) AS on_time_eligible_count,
    (
        SELECT COUNT(*)
        FROM period_events event
        JOIN visible_tasks visible ON visible.id = event.task_id
        WHERE event.event_type = 'task.completed_first'
          AND visible.original_due_date IS NOT NULL
          AND event.created_at < (
              CAST(
                  strftime(
                      '%s',
                      date(visible.original_due_date, '+1 day') || 'T00:00:00Z',
                      '-8 hours'
                  ) AS INTEGER
              ) * 1000
          )
    ) AS on_time_completed_count,

    COALESCE(SUM(CASE
        WHEN due_date IS NOT NULL
         AND due_date >= ?2
         AND due_date <= date(?2, '+2 days')
         AND status NOT IN ('done', 'cancelled')
        THEN 1 ELSE 0 END), 0) AS due_soon_task_count,
    COALESCE(SUM(CASE
        WHEN due_date IS NOT NULL
         AND status NOT IN ('done', 'cancelled')
         AND CAST(julianday(?2) - julianday(due_date) AS INTEGER) BETWEEN 1 AND 3
        THEN 1 ELSE 0 END), 0) AS overdue_1_3_days_count,
    COALESCE(SUM(CASE
        WHEN due_date IS NOT NULL
         AND status NOT IN ('done', 'cancelled')
         AND CAST(julianday(?2) - julianday(due_date) AS INTEGER) BETWEEN 4 AND 7
        THEN 1 ELSE 0 END), 0) AS overdue_4_7_days_count,
    COALESCE(SUM(CASE
        WHEN due_date IS NOT NULL
         AND status NOT IN ('done', 'cancelled')
         AND CAST(julianday(?2) - julianday(due_date) AS INTEGER) BETWEEN 8 AND 14
        THEN 1 ELSE 0 END), 0) AS overdue_8_14_days_count,
    COALESCE(SUM(CASE
        WHEN due_date IS NOT NULL
         AND status NOT IN ('done', 'cancelled')
         AND CAST(julianday(?2) - julianday(due_date) AS INTEGER) BETWEEN 15 AND 30
        THEN 1 ELSE 0 END), 0) AS overdue_15_30_days_count,
    COALESCE(SUM(CASE
        WHEN due_date IS NOT NULL
         AND status NOT IN ('done', 'cancelled')
         AND CAST(julianday(?2) - julianday(due_date) AS INTEGER) >= 31
        THEN 1 ELSE 0 END), 0) AS overdue_31_plus_days_count,
    COALESCE(SUM(CASE
        WHEN status NOT IN ('done', 'cancelled')
         AND updated_at < CAST(?5 AS INTEGER) - 604800000
        THEN 1 ELSE 0 END), 0) AS stale_task_count,
    COALESCE((SELECT COUNT(*) FROM current_blocked WHERE blocked_age_ms >= 0 AND blocked_age_ms < 86400000), 0) AS blocked_under_1_day_count,
    COALESCE((SELECT COUNT(*) FROM current_blocked WHERE blocked_age_ms >= 86400000 AND blocked_age_ms < 345600000), 0) AS blocked_1_3_days_count,
    COALESCE((SELECT COUNT(*) FROM current_blocked WHERE blocked_age_ms >= 345600000 AND blocked_age_ms < 691200000), 0) AS blocked_4_7_days_count,
    COALESCE((SELECT COUNT(*) FROM current_blocked WHERE blocked_age_ms >= 691200000 AND blocked_age_ms < 1296000000), 0) AS blocked_8_14_days_count,
    COALESCE((SELECT COUNT(*) FROM current_blocked WHERE blocked_age_ms >= 1296000000), 0) AS blocked_15_plus_days_count,
    COALESCE((
        SELECT COUNT(*)
        FROM visible_tasks task
        LEFT JOIN latest_block_events latest
          ON latest.task_id = task.id
        WHERE (task.status = 'blocked'
               AND (latest.task_id IS NULL OR latest.event_type != 'task.blocked'))
           OR (task.status != 'blocked' AND latest.event_type = 'task.blocked')
    ), 0) AS blocked_state_event_mismatch_count
FROM visible_tasks;
