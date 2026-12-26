-- Personal blocked intervals clipped to a Shanghai business window.
-- A synthetic task.blocked row at window start is returned when the latest prior event
-- says that a currently visible task was already blocked at the start boundary.
-- Bind: ?1 actor_id, ?2 window_start_utc_ms, ?3 window_end_exclusive_utc_ms.
WITH visible_tasks AS (
    SELECT DISTINCT t.id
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
prior_events AS (
    SELECT event.id, event.task_id, event.event_type, event.created_at
    FROM visible_tasks visible
    JOIN task_events event ON event.id = (
        SELECT candidate.id
        FROM task_events candidate INDEXED BY idx_task_events_blocked_task_latest
        WHERE candidate.task_id = visible.id
          AND candidate.event_type IN ('task.blocked', 'task.unblocked')
          AND candidate.created_at < ?2
        ORDER BY candidate.created_at DESC, candidate.id DESC
        LIMIT 1
    )
),
selected_events AS (
    SELECT id, task_id, 'task.blocked' AS event_type, ?2 AS created_at
    FROM prior_events
    WHERE event_type = 'task.blocked'

    UNION ALL

    SELECT event.id, event.task_id, event.event_type, event.created_at
    FROM task_events event INDEXED BY idx_task_events_blocked_range
    JOIN visible_tasks visible ON visible.id = event.task_id
    WHERE event.event_type IN ('task.blocked', 'task.unblocked')
      AND event.created_at >= ?2
      AND event.created_at < ?3
)
-- D1 按任务索引顺序读取窗口事件，避免 UNION ALL 后对全部历史事件做临时排序。
-- prior_events 表示窗口开始前每个任务的最后阻塞状态；窗口内第一条事件用它校验配对。
, window_events AS (
    SELECT
        event.id,
        event.task_id,
        event.event_type,
        event.created_at,
        prior.event_type AS prior_event_type
    FROM task_events event INDEXED BY idx_task_events_blocked_task_latest
    JOIN visible_tasks visible ON visible.id = event.task_id
    LEFT JOIN prior_events prior ON prior.task_id = event.task_id
    WHERE event.event_type IN ('task.blocked', 'task.unblocked')
      AND event.created_at >= ?2
      AND event.created_at < ?3
),
ordered_events AS (
    SELECT
        task_id,
        event_type,
        created_at,
        prior_event_type,
        LAG(event_type) OVER (
            PARTITION BY task_id ORDER BY created_at, id
        ) AS previous_event_type,
        LEAD(created_at) OVER (
            PARTITION BY task_id ORDER BY created_at, id
        ) AS next_event_at
    FROM window_events
),
window_totals AS (
    SELECT
        COALESCE(SUM(CASE
            WHEN event_type = 'task.blocked'
            THEN COALESCE(next_event_at, ?3) - created_at
            ELSE 0
        END), 0) AS blocked_duration_ms,
        COALESCE(SUM(CASE
            WHEN (COALESCE(previous_event_type, prior_event_type) IS NULL
                  AND event_type <> 'task.blocked')
              OR COALESCE(previous_event_type, prior_event_type) = event_type
            THEN 1 ELSE 0
        END), 0) AS invalid_event_sequence_count
    FROM ordered_events
),
prior_open_totals AS (
    SELECT COALESCE(SUM(COALESCE(first_event.first_event_at, ?3) - ?2), 0)
        AS blocked_duration_ms
    FROM prior_events prior
    LEFT JOIN (
        SELECT task_id, MIN(created_at) AS first_event_at
        FROM window_events
        GROUP BY task_id
    ) first_event ON first_event.task_id = prior.task_id
    WHERE prior.event_type = 'task.blocked'
)
SELECT
    window_totals.blocked_duration_ms + prior_open_totals.blocked_duration_ms
        AS blocked_duration_ms,
    window_totals.invalid_event_sequence_count
        AS invalid_event_sequence_count
FROM window_totals
CROSS JOIN prior_open_totals;
