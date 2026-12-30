-- Scope-level time-sensitive metrics for all non-archived tasks in an authorized team or project.
-- Bind: ?1 actor_id, ?2 scope_type ('team'|'project'), ?3 scope_id,
-- ?4 current Shanghai business date, ?5 window_start_utc_ms, ?6 window_end_exclusive_utc_ms, ?7 now_utc_ms.
WITH authorized_scope AS (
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
visible_tasks AS MATERIALIZED (
    SELECT task.id, task.status, task.due_date, task.original_due_date, task.updated_at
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
period_events AS MATERIALIZED (
    SELECT event.task_id, event.event_type, event.created_at
    FROM task_events event INDEXED BY idx_task_events_analytics_event_range
    JOIN visible_tasks visible ON visible.id = event.task_id
    WHERE event.created_at >= ?5
      AND event.created_at < ?6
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
          AND candidate.created_at <= ?7
        ORDER BY candidate.created_at DESC, candidate.id DESC
        LIMIT 1
    )
),
current_blocked AS MATERIALIZED (
    SELECT
        latest.task_id,
        CAST(?7 AS INTEGER) - latest.created_at AS blocked_age_ms
    FROM latest_block_events latest
    JOIN visible_tasks visible ON visible.id = latest.task_id
    WHERE latest.event_type = 'task.blocked'
      AND visible.status = 'blocked'
)

SELECT
    (SELECT COUNT(*) FROM authorized_scope) AS scope_access_count,
    COALESCE(SUM(CASE
        WHEN due_date IS NOT NULL
         AND due_date < ?4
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
         AND due_date >= ?4
         AND due_date <= date(?4, '+2 days')
         AND status NOT IN ('done', 'cancelled')
        THEN 1 ELSE 0 END), 0) AS due_soon_task_count,
    COALESCE(SUM(CASE
        WHEN due_date IS NOT NULL
         AND status NOT IN ('done', 'cancelled')
         AND CAST(julianday(?4) - julianday(due_date) AS INTEGER) BETWEEN 1 AND 3
        THEN 1 ELSE 0 END), 0) AS overdue_1_3_days_count,
    COALESCE(SUM(CASE
        WHEN due_date IS NOT NULL
         AND status NOT IN ('done', 'cancelled')
         AND CAST(julianday(?4) - julianday(due_date) AS INTEGER) BETWEEN 4 AND 7
        THEN 1 ELSE 0 END), 0) AS overdue_4_7_days_count,
    COALESCE(SUM(CASE
        WHEN due_date IS NOT NULL
         AND status NOT IN ('done', 'cancelled')
         AND CAST(julianday(?4) - julianday(due_date) AS INTEGER) BETWEEN 8 AND 14
        THEN 1 ELSE 0 END), 0) AS overdue_8_14_days_count,
    COALESCE(SUM(CASE
        WHEN due_date IS NOT NULL
         AND status NOT IN ('done', 'cancelled')
         AND CAST(julianday(?4) - julianday(due_date) AS INTEGER) BETWEEN 15 AND 30
        THEN 1 ELSE 0 END), 0) AS overdue_15_30_days_count,
    COALESCE(SUM(CASE
        WHEN due_date IS NOT NULL
         AND status NOT IN ('done', 'cancelled')
         AND CAST(julianday(?4) - julianday(due_date) AS INTEGER) >= 31
        THEN 1 ELSE 0 END), 0) AS overdue_31_plus_days_count,
    COALESCE(SUM(CASE
        WHEN status NOT IN ('done', 'cancelled')
         AND updated_at < CAST(?7 AS INTEGER) - 604800000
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
