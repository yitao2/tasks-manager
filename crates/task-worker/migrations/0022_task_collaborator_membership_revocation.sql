-- Explicit task collaboration is a task-scoped authorization and must not survive
-- the removal of the user's team/project membership.

CREATE TRIGGER project_members_revoke_task_collaborators
AFTER UPDATE OF status ON project_members
WHEN OLD.status = 'active' AND NEW.status = 'inactive'
 AND NEW.left_by IS NOT NULL AND NEW.left_at IS NOT NULL
BEGIN
    INSERT INTO audit_logs (
        actor_id, action, target_type, target_id, summary, metadata_json, created_at
    )
    SELECT
        NEW.left_by, 'task.updated', 'task', CAST(t.id AS TEXT),
        '移出项目成员导致撤销任务协作者关系',
        json_object(
            'operation', 'collaborator.revoked_by_membership',
            'collaborator_id', NEW.user_id,
            'scope_type', 'project',
            'scope_id', NEW.project_id
        ),
        NEW.left_at
    FROM task_collaborators c
    JOIN tasks t ON t.id = c.task_id
    WHERE c.user_id = NEW.user_id
      AND t.project_id = NEW.project_id;

    DELETE FROM task_collaborators
    WHERE user_id = NEW.user_id
      AND task_id IN (SELECT id FROM tasks WHERE project_id = NEW.project_id);
END;

-- A team removal runs the project-membership cascade first. This second trigger
-- therefore revokes the remaining team-only collaboration links in the same
-- outer transaction and does not duplicate project-scope audit entries.
CREATE TRIGGER team_members_revoke_task_collaborators
AFTER UPDATE OF status ON team_members
WHEN OLD.status = 'active' AND NEW.status = 'inactive'
 AND NEW.left_by IS NOT NULL AND NEW.left_at IS NOT NULL
BEGIN
    INSERT INTO audit_logs (
        actor_id, action, target_type, target_id, summary, metadata_json, created_at
    )
    SELECT
        NEW.left_by, 'task.updated', 'task', CAST(t.id AS TEXT),
        '移出团队成员导致撤销任务协作者关系',
        json_object(
            'operation', 'collaborator.revoked_by_membership',
            'collaborator_id', NEW.user_id,
            'scope_type', 'team',
            'scope_id', NEW.team_id
        ),
        NEW.left_at
    FROM task_collaborators c
    JOIN tasks t ON t.id = c.task_id
    WHERE c.user_id = NEW.user_id
      AND t.team_id = NEW.team_id;

    DELETE FROM task_collaborators
    WHERE user_id = NEW.user_id
      AND task_id IN (SELECT id FROM tasks WHERE team_id = NEW.team_id);
END;

CREATE TRIGGER task_collaborator_membership_audit_no_update
BEFORE UPDATE ON audit_logs
WHEN OLD.action = 'task.updated'
 AND json_extract(OLD.metadata_json, '$.operation') = 'collaborator.revoked_by_membership'
BEGIN
    SELECT RAISE(ABORT, 'task collaborator membership audit is append-only');
END;

CREATE TRIGGER task_collaborator_membership_audit_no_delete
BEFORE DELETE ON audit_logs
WHEN OLD.action = 'task.updated'
 AND json_extract(OLD.metadata_json, '$.operation') = 'collaborator.revoked_by_membership'
BEGIN
    SELECT RAISE(ABORT, 'task collaborator membership audit is append-only');
END;
