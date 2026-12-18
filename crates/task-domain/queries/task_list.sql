-- Authorization-scoped task list query.
-- Bind order: 1 actor_id, 2 team_id, 3 project_id, 4 assignee_id,
-- 5 status, 6 cursor_updated_at, 7 cursor_id, 8 limit.
-- The caller must validate paired cursor values.
SELECT t.id, t.task_no, t.title, t.team_id, t.project_id, t.creator_id,
       t.assignee_id, t.status, t.priority, t.progress, t.due_date,
       t.updated_at, t.version
FROM tasks AS t
WHERE t.archived_at IS NULL
  AND EXISTS (
      SELECT 1 FROM users AS actor
      WHERE actor.id = ?1 AND actor.status = 'active'
  )
  AND (?2 IS NULL OR t.team_id = ?2)
  AND (?3 IS NULL OR t.project_id = ?3)
  AND (?4 IS NULL OR t.assignee_id = ?4)
  AND (?5 IS NULL OR t.status = ?5)
  AND (
      EXISTS (
          SELECT 1
          FROM user_roles ur
          JOIN roles r ON r.id = ur.role_id
          JOIN role_permissions rp ON rp.role_id = r.id
          JOIN permissions p ON p.id = rp.permission_id
          WHERE ur.user_id = ?1
            AND ur.scope_type = 'global' AND ur.scope_id IS NULL
            AND ur.revoked_at IS NULL
            AND p.permission_key = 'system:admin'
      )
      OR (
          EXISTS (
              SELECT 1 FROM team_members tm
              JOIN teams team_scope ON team_scope.id = tm.team_id AND team_scope.status = 'active'
              WHERE tm.team_id = t.team_id
                AND tm.user_id = ?1 AND tm.status = 'active'
          )
          AND EXISTS (
              SELECT 1
              FROM user_roles ur
              JOIN roles r ON r.id = ur.role_id
              JOIN role_permissions rp ON rp.role_id = r.id
              JOIN permissions p ON p.id = rp.permission_id
              WHERE ur.user_id = ?1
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
                AND tm.user_id = ?1 AND tm.status = 'active'
          )
          AND EXISTS (
              SELECT 1 FROM project_members pm
              JOIN projects project_scope ON project_scope.id = pm.project_id
                AND project_scope.team_id = t.team_id
                AND project_scope.status = 'active'
              WHERE pm.project_id = t.project_id
                AND pm.user_id = ?1 AND pm.status = 'active'
          )
          AND EXISTS (
              SELECT 1
              FROM user_roles ur
              JOIN roles r ON r.id = ur.role_id
              JOIN role_permissions rp ON rp.role_id = r.id
              JOIN permissions p ON p.id = rp.permission_id
              WHERE ur.user_id = ?1
                AND ur.scope_type = 'project' AND ur.scope_id = t.project_id
                AND ur.revoked_at IS NULL
                AND p.permission_key = 'task:read:project'
          )
      )
  )
  AND (
      ?6 IS NULL
      OR t.updated_at < ?6
      OR (t.updated_at = ?6 AND t.id < ?7)
  )
ORDER BY t.updated_at DESC, t.id DESC
LIMIT CASE
    WHEN ?8 IS NULL OR ?8 < 1 THEN 50
    WHEN ?8 > 100 THEN 100
    ELSE ?8
END;
