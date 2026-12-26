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
 )
SELECT
    (
        SELECT COALESCE(SUM(
            MIN(interval.ended_at, ?5) - MAX(interval.started_at, ?4)
        ), 0)
        FROM visible_tasks visible
        CROSS JOIN task_blocked_intervals interval
            INDEXED BY idx_task_blocked_intervals_closed_overlap
        WHERE interval.task_id = visible.id
          AND interval.ended_at IS NOT NULL
          AND interval.ended_at > ?4
          AND interval.started_at < ?5
    )
    +
    (
        SELECT COALESCE(SUM(?5 - MAX(interval.started_at, ?4)), 0)
        -- clip open intervals to the report window start
        FROM visible_tasks visible
        CROSS JOIN task_blocked_intervals interval
            INDEXED BY idx_task_blocked_intervals_open_task
        WHERE interval.task_id = visible.id
          AND interval.ended_at IS NULL
          AND interval.started_at < ?5
    ) AS blocked_duration_ms,
    0 AS invalid_event_sequence_count;
