-- Authorization-scoped task list query.
-- Bind order: 1 actor_id, 2 team_id, 3 project_id, 4 assignee_id,
-- 5 mine_only, 6 status, 7 priority, 8 cursor_updated_at, 9 cursor_id, 10 limit,
-- 11 due_date_from, 12 due_date_to.
-- The caller must validate paired cursor values, due-date boundaries and the mine_only integer flag.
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
  AND (?5 = 0 OR t.assignee_id = ?1 OR t.creator_id = ?1
       OR EXISTS (SELECT 1 FROM task_collaborators mine WHERE mine.task_id = t.id AND mine.user_id = ?1))
  AND (?6 IS NULL OR t.status = ?6)
  AND (?7 IS NULL OR t.priority = ?7)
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
      OR EXISTS (
          SELECT 1
          FROM task_collaborators collaborator
          JOIN team_members tm ON tm.team_id = t.team_id AND tm.user_id = ?1 AND tm.status = 'active'
          JOIN teams team_scope ON team_scope.id = tm.team_id AND team_scope.status = 'active'
          WHERE collaborator.task_id = t.id
            AND collaborator.user_id = ?1
            AND collaborator.role IN ('collaborator', 'observer')
            AND (
                t.project_id IS NULL
                OR EXISTS (
                    SELECT 1 FROM project_members pm
                    JOIN projects project_scope ON project_scope.id = pm.project_id
                      AND project_scope.team_id = t.team_id AND project_scope.status = 'active'
                    WHERE pm.project_id = t.project_id
                      AND pm.user_id = ?1 AND pm.status = 'active'
                )
            )
      )
  )
  AND (
      ?8 IS NULL
      OR t.updated_at < ?8
      OR (t.updated_at = ?8 AND t.id < ?9)
  )
  AND (?11 IS NULL OR t.due_date >= ?11)
  AND (?12 IS NULL OR t.due_date <= ?12)
ORDER BY t.updated_at DESC, t.id DESC
LIMIT CASE
    WHEN ?10 IS NULL OR ?10 < 1 THEN 50
    WHEN ?10 > 100 THEN 100
    ELSE ?10
END;
