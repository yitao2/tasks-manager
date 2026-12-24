-- Authorization-scoped progress update history.
-- Bind: ?1 actor_id, ?2 task_id, ?3 before_update_id, ?4 limit.
SELECT
    update_row.id,
    update_row.author_id,
    author.display_name AS author_name,
    update_row.progress_before,
    update_row.progress_after,
    update_row.content,
    update_row.blocker,
    update_row.next_step,
    update_row.created_at
FROM task_updates update_row
JOIN tasks task ON task.id = update_row.task_id AND task.archived_at IS NULL
JOIN teams team_scope ON team_scope.id = task.team_id AND team_scope.status = 'active'
JOIN users author ON author.id = update_row.author_id
WHERE update_row.task_id = ?2
  AND (?3 IS NULL OR update_row.id < ?3)
  AND EXISTS (
      SELECT 1 FROM users requester
      WHERE requester.id = ?1 AND requester.status = 'active'
  )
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
              WHERE tm.team_id = task.team_id AND tm.user_id = ?1 AND tm.status = 'active'
          )
          AND EXISTS (
              SELECT 1 FROM user_roles ur
              JOIN role_permissions rp ON rp.role_id = ur.role_id
              JOIN permissions p ON p.id = rp.permission_id
              WHERE ur.user_id = ?1 AND ur.scope_type = 'team'
                AND ur.scope_id = task.team_id AND ur.revoked_at IS NULL
                AND p.permission_key = 'task:read'
          )
      )
      OR (
          task.project_id IS NOT NULL
          AND EXISTS (
              SELECT 1 FROM projects project_scope
              WHERE project_scope.id = task.project_id
                AND project_scope.team_id = task.team_id
                AND project_scope.status = 'active'
          )
          AND EXISTS (
              SELECT 1 FROM team_members tm
              WHERE tm.team_id = task.team_id AND tm.user_id = ?1 AND tm.status = 'active'
          )
          AND EXISTS (
              SELECT 1 FROM project_members pm
              WHERE pm.project_id = task.project_id AND pm.user_id = ?1 AND pm.status = 'active'
          )
          AND EXISTS (
              SELECT 1 FROM user_roles ur
              JOIN role_permissions rp ON rp.role_id = ur.role_id
              JOIN permissions p ON p.id = rp.permission_id
              WHERE ur.user_id = ?1 AND ur.scope_type = 'project'
                AND ur.scope_id = task.project_id AND ur.revoked_at IS NULL
                AND p.permission_key = 'task:read:project'
          )
      )
      OR EXISTS (
          SELECT 1
          FROM task_collaborators collaborator
          JOIN team_members tm ON tm.team_id = task.team_id AND tm.user_id = ?1 AND tm.status = 'active'
          JOIN teams team_scope ON team_scope.id = tm.team_id AND team_scope.status = 'active'
          WHERE collaborator.task_id = task.id
            AND collaborator.user_id = ?1
            AND collaborator.role IN ('collaborator', 'observer')
            AND (
                task.project_id IS NULL
                OR EXISTS (
                    SELECT 1 FROM project_members pm
                    JOIN projects project_scope ON project_scope.id = pm.project_id
                      AND project_scope.team_id = task.team_id AND project_scope.status = 'active'
                    WHERE pm.project_id = task.project_id
                      AND pm.user_id = ?1 AND pm.status = 'active'
                )
            )
      )
  )
ORDER BY update_row.id DESC
LIMIT ?4;
