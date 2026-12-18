-- Authorization-scoped task list query.
-- The caller must validate paired cursor values and bind every parameter.
SELECT t.id, t.task_no, t.title, t.team_id, t.project_id, t.creator_id,
       t.assignee_id, t.status, t.priority, t.progress, t.due_date,
       t.updated_at, t.version
FROM tasks AS t
WHERE t.archived_at IS NULL
  AND EXISTS (
      SELECT 1 FROM users AS actor
      WHERE actor.id = :actor_id AND actor.status = 'active'
  )
  AND (:team_id IS NULL OR t.team_id = :team_id)
  AND (:project_id IS NULL OR t.project_id = :project_id)
  AND (:assignee_id IS NULL OR t.assignee_id = :assignee_id)
  AND (:status IS NULL OR t.status = :status)
  AND (
      EXISTS (
          SELECT 1
          FROM user_roles ur
          JOIN roles r ON r.id = ur.role_id
          JOIN role_permissions rp ON rp.role_id = r.id
          JOIN permissions p ON p.id = rp.permission_id
          WHERE ur.user_id = :actor_id
            AND ur.scope_type = 'global' AND ur.scope_id IS NULL
            AND ur.revoked_at IS NULL
            AND p.permission_key = 'system:admin'
      )
      OR (
          EXISTS (
              SELECT 1 FROM team_members tm
              JOIN teams team_scope ON team_scope.id = tm.team_id AND team_scope.status = 'active'
              WHERE tm.team_id = t.team_id
                AND tm.user_id = :actor_id AND tm.status = 'active'
          )
          AND EXISTS (
              SELECT 1
              FROM user_roles ur
              JOIN roles r ON r.id = ur.role_id
              JOIN role_permissions rp ON rp.role_id = r.id
              JOIN permissions p ON p.id = rp.permission_id
              WHERE ur.user_id = :actor_id
                AND ur.scope_type = 'team' AND ur.scope_id = t.team_id
                AND ur.revoked_at IS NULL
                AND p.permission_key = 'task:read'
          )
      )
      OR (
          t.project_id IS NOT NULL
          AND EXISTS (
              SELECT 1 FROM team_members tm
              JOIN teams team_scope ON team_scope.id = tm.team_id AND team_scope.status = 'active'
              WHERE tm.team_id = t.team_id
                AND tm.user_id = :actor_id AND tm.status = 'active'
          )
          AND EXISTS (
              SELECT 1 FROM project_members pm
              JOIN projects project_scope ON project_scope.id = pm.project_id
                AND project_scope.team_id = t.team_id
                AND project_scope.status = 'active'
              WHERE pm.project_id = t.project_id
                AND pm.user_id = :actor_id AND pm.status = 'active'
          )
          AND EXISTS (
              SELECT 1
              FROM user_roles ur
              JOIN roles r ON r.id = ur.role_id
              JOIN role_permissions rp ON rp.role_id = r.id
              JOIN permissions p ON p.id = rp.permission_id
              WHERE ur.user_id = :actor_id
                AND ur.scope_type = 'project' AND ur.scope_id = t.project_id
                AND ur.revoked_at IS NULL
                AND p.permission_key = 'task:read:project'
          )
      )
  )
  AND (
      :cursor_updated_at IS NULL
      OR t.updated_at < :cursor_updated_at
      OR (t.updated_at = :cursor_updated_at AND t.id < :cursor_id)
  )
ORDER BY t.updated_at DESC, t.id DESC
LIMIT CASE
    WHEN :limit IS NULL OR :limit < 1 THEN 50
    WHEN :limit > 100 THEN 100
    ELSE :limit
END;
