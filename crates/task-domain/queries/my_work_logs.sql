-- Only progress updates authored by the authenticated actor and visible in an active task scope.
-- Bind: ?1 actor_id, ?2 before_update_id, ?3 limit.
SELECT
    update_row.id,
    update_row.task_id,
    task.task_no,
    task.title AS task_title,
    update_row.progress_before,
    update_row.progress_after,
    update_row.content,
    update_row.blocker,
    update_row.next_step,
    update_row.created_at
FROM task_updates update_row
JOIN tasks task
  ON task.id = update_row.task_id
 AND task.archived_at IS NULL
JOIN teams team_scope
  ON team_scope.id = task.team_id
 AND team_scope.status = 'active'
WHERE update_row.author_id = ?1
  AND (?2 IS NULL OR update_row.id < ?2)
  AND EXISTS (
      SELECT 1
      FROM users requester
      WHERE requester.id = ?1
        AND requester.status = 'active'
  )
  AND (
      EXISTS (
          SELECT 1
          FROM user_roles ur
          JOIN roles r ON r.id = ur.role_id
          JOIN role_permissions rp ON rp.role_id = r.id
          JOIN permissions p ON p.id = rp.permission_id
          WHERE ur.user_id = ?1
            AND ur.scope_type = 'global'
            AND ur.scope_id IS NULL
            AND ur.revoked_at IS NULL
            AND p.permission_key = 'system:admin'
      )
      OR (
          EXISTS (
              SELECT 1
              FROM team_members tm
              WHERE tm.team_id = task.team_id
                AND tm.user_id = ?1
                AND tm.status = 'active'
          )
          AND EXISTS (
              SELECT 1
              FROM user_roles ur
              JOIN role_permissions rp ON rp.role_id = ur.role_id
              JOIN permissions p ON p.id = rp.permission_id
              WHERE ur.user_id = ?1
                AND ur.scope_type = 'team'
                AND ur.scope_id = task.team_id
                AND ur.revoked_at IS NULL
                AND p.permission_key = 'task:read'
          )
      )
      OR (
          task.project_id IS NOT NULL
          AND EXISTS (
              SELECT 1
              FROM projects project_scope
              WHERE project_scope.id = task.project_id
                AND project_scope.team_id = task.team_id
                AND project_scope.status = 'active'
          )
          AND EXISTS (
              SELECT 1
              FROM team_members tm
              WHERE tm.team_id = task.team_id
                AND tm.user_id = ?1
                AND tm.status = 'active'
          )
          AND EXISTS (
              SELECT 1
              FROM project_members pm
              WHERE pm.project_id = task.project_id
                AND pm.user_id = ?1
                AND pm.status = 'active'
          )
          AND EXISTS (
              SELECT 1
              FROM user_roles ur
              JOIN role_permissions rp ON rp.role_id = ur.role_id
              JOIN permissions p ON p.id = rp.permission_id
              WHERE ur.user_id = ?1
                AND ur.scope_type = 'project'
                AND ur.scope_id = task.project_id
                AND ur.revoked_at IS NULL
                AND p.permission_key = 'task:read:project'
          )
      )
  )
ORDER BY update_row.id DESC
LIMIT ?3;
