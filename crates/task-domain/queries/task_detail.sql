-- Authorization-scoped task detail query.
-- Bind: ?1 actor_id, ?2 task_id.
SELECT
    task.id,
    task.task_no,
    task.title,
    task.description,
    task.team_id,
    team.name AS team_name,
    task.project_id,
    project.name AS project_name,
    task.creator_id,
    creator.display_name AS creator_name,
    task.assignee_id,
    assignee.display_name AS assignee_name,
    task.source,
    task.status,
    task.priority,
    task.progress,
    task.start_date,
    task.due_date,
    task.original_due_date,
    task.estimate_minutes,
    task.requires_review,
    task.started_at,
    task.completed_at,
    task.version,
    task.created_at,
    task.updated_at,
    CASE
        WHEN EXISTS (
            SELECT 1
            FROM task_collaborators collaborator
            JOIN team_members tm ON tm.team_id = task.team_id
              AND tm.user_id = ?1 AND tm.status = 'active'
            JOIN teams team_scope ON team_scope.id = tm.team_id AND team_scope.status = 'active'
            WHERE collaborator.task_id = task.id
              AND collaborator.user_id = ?1
              AND collaborator.role = 'collaborator'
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
        ) THEN 'collaborator'
        WHEN EXISTS (
            SELECT 1
            FROM task_collaborators observer
            JOIN team_members tm ON tm.team_id = task.team_id
              AND tm.user_id = ?1 AND tm.status = 'active'
            JOIN teams team_scope ON team_scope.id = tm.team_id AND team_scope.status = 'active'
            WHERE observer.task_id = task.id
              AND observer.user_id = ?1
              AND observer.role = 'observer'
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
        ) THEN 'observer'
        ELSE NULL
    END AS collaboration_role
FROM tasks task
JOIN teams team ON team.id = task.team_id AND team.status = 'active'
JOIN users creator ON creator.id = task.creator_id
JOIN users assignee ON assignee.id = task.assignee_id
LEFT JOIN projects project ON project.id = task.project_id AND project.team_id = task.team_id
WHERE task.id = ?2
  AND task.archived_at IS NULL
  AND EXISTS (
      SELECT 1 FROM users actor
      WHERE actor.id = ?1 AND actor.status = 'active'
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
              SELECT 1 FROM team_members tm
              JOIN teams team_scope ON team_scope.id = tm.team_id AND team_scope.status = 'active'
              WHERE tm.team_id = task.team_id AND tm.user_id = ?1 AND tm.status = 'active'
          )
          AND EXISTS (
              SELECT 1 FROM project_members pm
              JOIN projects project_scope ON project_scope.id = pm.project_id
                AND project_scope.team_id = task.team_id
                AND project_scope.status = 'active'
              WHERE pm.project_id = task.project_id
                AND pm.user_id = ?1 AND pm.status = 'active'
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
LIMIT 1;
