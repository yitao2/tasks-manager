-- Scope-level blocked intervals for an authorized team or project.
-- Bind: ?1 actor_id, ?2 scope_type ('team'|'project'), ?3 scope_id,
-- ?4 window_start_utc_ms, ?5 window_end_exclusive_utc_ms.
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
visible_tasks AS (
    SELECT task.id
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
prior_events AS (
    SELECT event.id, event.task_id, event.event_type, event.created_at
    FROM visible_tasks visible
    JOIN task_events event ON event.id = (
        SELECT candidate.id
        FROM task_events candidate INDEXED BY idx_task_events_blocked_task_latest
        WHERE candidate.task_id = visible.id
          AND candidate.event_type IN ('task.blocked', 'task.unblocked')
          AND candidate.created_at < ?4
        ORDER BY candidate.created_at DESC, candidate.id DESC
        LIMIT 1
    )
),
selected_events AS (
    SELECT id, task_id, 'task.blocked' AS event_type, ?4 AS created_at
    FROM prior_events
    WHERE event_type = 'task.blocked'

    UNION ALL

    SELECT event.id, event.task_id, event.event_type, event.created_at
    FROM task_events event INDEXED BY idx_task_events_blocked_range
    JOIN visible_tasks visible ON visible.id = event.task_id
    WHERE event.event_type IN ('task.blocked', 'task.unblocked')
      AND event.created_at >= ?4
      AND event.created_at < ?5
)
-- 在 D1 内完成区间配对与求和，只向 Worker 返回一行聚合结果。
-- 同一任务的阻塞/解除阻塞事件必须严格交替；首事件必须是 blocked。
, ordered_events AS (
    SELECT
        task_id,
        event_type,
        created_at,
        LAG(event_type) OVER (
            PARTITION BY task_id ORDER BY created_at, id
        ) AS previous_event_type,
        LEAD(created_at) OVER (
            PARTITION BY task_id ORDER BY created_at, id
        ) AS next_event_at
    FROM selected_events
)
SELECT
    COALESCE(SUM(CASE
        WHEN event_type = 'task.blocked'
        THEN COALESCE(next_event_at, ?5) - created_at
        ELSE 0
    END), 0) AS blocked_duration_ms,
    COALESCE(SUM(CASE
        WHEN (previous_event_type IS NULL AND event_type <> 'task.blocked')
          OR previous_event_type = event_type
        THEN 1 ELSE 0
    END), 0) AS invalid_event_sequence_count
FROM ordered_events;
