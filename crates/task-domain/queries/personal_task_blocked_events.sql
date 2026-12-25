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
    SELECT
        event.id,
        event.task_id,
        event.event_type,
        event.created_at,
        ROW_NUMBER() OVER (
            PARTITION BY event.task_id
            ORDER BY event.created_at DESC, event.id DESC
        ) AS event_rank
    FROM task_events event
    JOIN visible_tasks visible ON visible.id = event.task_id
    WHERE event.event_type IN ('task.blocked', 'task.unblocked')
      AND event.created_at < ?2
),
selected_events AS (
    SELECT id, task_id, 'task.blocked' AS event_type, ?2 AS created_at
    FROM prior_events
    WHERE event_rank = 1 AND event_type = 'task.blocked'

    UNION ALL

    SELECT event.id, event.task_id, event.event_type, event.created_at
    FROM task_events event
    JOIN visible_tasks visible ON visible.id = event.task_id
    WHERE event.event_type IN ('task.blocked', 'task.unblocked')
      AND event.created_at >= ?2
      AND event.created_at < ?3
)
SELECT id, task_id, event_type, created_at
FROM selected_events
ORDER BY task_id, created_at, id;
