-- Add a dedicated, immutable password-change audit action.
-- Preserve all existing audit rows, indexes and membership audit triggers.

DROP TRIGGER IF EXISTS membership_audit_logs_no_update;
DROP TRIGGER IF EXISTS membership_audit_logs_no_delete;
DROP TRIGGER IF EXISTS team_members_audit_insert;
DROP TRIGGER IF EXISTS team_members_audit_rejoin;
DROP TRIGGER IF EXISTS project_members_audit_insert;
DROP TRIGGER IF EXISTS project_members_audit_rejoin;
DROP TRIGGER IF EXISTS project_members_revoke_scope_authorizations;
DROP TRIGGER IF EXISTS team_members_revoke_scope_authorizations;
DROP TRIGGER IF EXISTS projects_archive_cascades_memberships;
DROP TRIGGER IF EXISTS teams_archive_cascades_resources;

CREATE TABLE audit_logs_rebuilt (
    id INTEGER PRIMARY KEY,
    actor_id INTEGER NOT NULL REFERENCES users(id),
    action TEXT NOT NULL CHECK (
        action IN (
            'account.created',
            'account.updated',
            'account.disabled',
            'account.enabled',
            'account.archived',
            'password.reset',
            'password.changed',
            'session.created',
            'session.revoked',
            'role.granted',
            'role.revoked',
            'team.updated',
            'team.archived',
            'team.restored',
            'team.created',
            'team.member_added',
            'team.member_removed',
            'project.updated',
            'project.archived',
            'project.restored',
            'project.created',
            'project.member_added',
            'project.member_removed',
            'task.created',
            'task.updated',
            'task.status_changed',
            'task.progress_updated',
            'audit.exported'
        )
    ),
    target_type TEXT NOT NULL
        CHECK (target_type IN ('user', 'session', 'team', 'project', 'task')),
    target_id INTEGER NOT NULL CHECK (target_id > 0),
    summary TEXT NOT NULL CHECK (length(trim(summary)) > 0),
    metadata_json TEXT NOT NULL DEFAULT '{}'
        CHECK (json_valid(metadata_json)),
    created_at INTEGER NOT NULL
);

INSERT INTO audit_logs_rebuilt (
    id, actor_id, action, target_type, target_id, summary, metadata_json, created_at
)
SELECT
    id, actor_id, action, target_type, target_id, summary, metadata_json, created_at
FROM audit_logs
ORDER BY id;

DROP TABLE audit_logs;
ALTER TABLE audit_logs_rebuilt RENAME TO audit_logs;

CREATE INDEX idx_audit_logs_actor_created
    ON audit_logs(actor_id, created_at DESC, id DESC);
CREATE INDEX idx_audit_logs_target_created
    ON audit_logs(target_type, target_id, created_at DESC, id DESC);
CREATE INDEX idx_audit_logs_action_created
    ON audit_logs(action, created_at DESC, id DESC);
CREATE INDEX idx_audit_logs_created
    ON audit_logs(created_at DESC, id DESC);

CREATE TRIGGER membership_audit_logs_no_update
BEFORE UPDATE ON audit_logs
WHEN OLD.action IN (
    'team.member_added', 'team.member_removed',
    'project.member_added', 'project.member_removed',
    'audit.exported', 'account.disabled', 'account.enabled',
    'team.created', 'team.updated', 'team.archived', 'team.restored',
    'project.created', 'project.updated', 'project.archived', 'project.restored',
    'account.updated', 'password.reset', 'password.changed', 'session.created'
) OR NEW.action IN (
    'team.member_added', 'team.member_removed',
    'project.member_added', 'project.member_removed',
    'audit.exported', 'account.disabled', 'account.enabled',
    'team.created', 'team.updated', 'team.archived', 'team.restored',
    'project.created', 'project.updated', 'project.archived', 'project.restored',
    'account.updated', 'password.reset', 'password.changed', 'session.created'
)
BEGIN
    SELECT RAISE(ABORT, 'protected audit events are append-only');
END;

CREATE TRIGGER team_members_audit_insert
AFTER INSERT ON team_members
WHEN NEW.status = 'active' AND NEW.joined_by IS NOT NULL
BEGIN
    INSERT INTO audit_logs (
        actor_id, action, target_type, target_id, summary, metadata_json, created_at
    ) VALUES (
        NEW.joined_by, 'team.member_added', 'team', NEW.team_id, '加入团队成员',
        json_object('user_id', NEW.user_id), NEW.joined_at
    );
END;

CREATE TRIGGER team_members_audit_rejoin
AFTER UPDATE OF status ON team_members
WHEN OLD.status = 'inactive' AND NEW.status = 'active' AND NEW.joined_by IS NOT NULL
BEGIN
    INSERT INTO audit_logs (
        actor_id, action, target_type, target_id, summary, metadata_json, created_at
    ) VALUES (
        NEW.joined_by, 'team.member_added', 'team', NEW.team_id, '重新加入团队成员',
        json_object('user_id', NEW.user_id), NEW.joined_at
    );
END;

CREATE TRIGGER project_members_audit_insert
AFTER INSERT ON project_members
WHEN NEW.status = 'active' AND NEW.joined_by IS NOT NULL
BEGIN
    INSERT INTO audit_logs (
        actor_id, action, target_type, target_id, summary, metadata_json, created_at
    ) VALUES (
        NEW.joined_by, 'project.member_added', 'project', NEW.project_id, '加入项目成员',
        json_object('user_id', NEW.user_id), NEW.joined_at
    );
END;

CREATE TRIGGER project_members_audit_rejoin
AFTER UPDATE OF status ON project_members
WHEN OLD.status = 'inactive' AND NEW.status = 'active' AND NEW.joined_by IS NOT NULL
BEGIN
    INSERT INTO audit_logs (
        actor_id, action, target_type, target_id, summary, metadata_json, created_at
    ) VALUES (
        NEW.joined_by, 'project.member_added', 'project', NEW.project_id, '重新加入项目成员',
        json_object('user_id', NEW.user_id), NEW.joined_at
    );
END;

-- Project removal ends every direct role and every delegation involving the member,
-- regardless of whether the member was delegator or delegatee.

CREATE TRIGGER project_members_revoke_scope_authorizations
AFTER UPDATE OF status ON project_members
WHEN OLD.status = 'active' AND NEW.status = 'inactive'
 AND NEW.left_by IS NOT NULL AND NEW.left_at IS NOT NULL
BEGIN
    INSERT INTO permission_delegation_events (
        delegation_id, actor_id, delegator_id, delegatee_id, event_type, created_at, metadata_json
    )
    SELECT
        d.id, NEW.left_by, d.delegator_id, d.delegatee_id, 'delegation.revoked',
        NEW.left_at,
        json_object('reason', 'project_member_removed', 'scope_type', d.scope_type,
                    'scope_id', d.scope_id, 'permission_id', d.permission_id)
    FROM permission_delegations d
    WHERE d.scope_type = 'project'
      AND d.scope_id = NEW.project_id
      AND d.revoked_at IS NULL
      AND (d.delegator_id = NEW.user_id OR d.delegatee_id = NEW.user_id);

    UPDATE permission_delegations
    SET revoked_at = NEW.left_at, revoked_by = NEW.left_by
    WHERE scope_type = 'project'
      AND scope_id = NEW.project_id
      AND revoked_at IS NULL
      AND (delegator_id = NEW.user_id OR delegatee_id = NEW.user_id);

    UPDATE user_roles
    SET revoked_at = NEW.left_at, revoked_by = NEW.left_by
    WHERE user_id = NEW.user_id
      AND scope_type = 'project'
      AND scope_id = NEW.project_id
      AND revoked_at IS NULL;

    INSERT INTO audit_logs (
        actor_id, action, target_type, target_id, summary, metadata_json, created_at
    )
    VALUES (
        NEW.left_by, 'project.member_removed', 'project', NEW.project_id, '移出项目成员',
        json_object(
            'user_id', NEW.user_id,
            'revoked_role_count', (
                SELECT COUNT(*) FROM user_roles
                WHERE user_id = NEW.user_id AND scope_type = 'project'
                  AND scope_id = NEW.project_id
                  AND revoked_at = NEW.left_at AND revoked_by = NEW.left_by
            ),
            'revoked_delegation_count', (
                SELECT COUNT(*) FROM permission_delegations
                WHERE scope_type = 'project' AND scope_id = NEW.project_id
                  AND (delegator_id = NEW.user_id OR delegatee_id = NEW.user_id)
                  AND revoked_at = NEW.left_at AND revoked_by = NEW.left_by
            )
        ),
        NEW.left_at
    );
END;

-- Team removal first ends every child project membership. The project trigger above
-- revokes and audits each project Scope, then this trigger revokes the team Scope.

CREATE TRIGGER team_members_revoke_scope_authorizations
AFTER UPDATE OF status ON team_members
WHEN OLD.status = 'active' AND NEW.status = 'inactive'
 AND NEW.left_by IS NOT NULL AND NEW.left_at IS NOT NULL
BEGIN
    UPDATE project_members
    SET status = 'inactive', left_at = NEW.left_at, left_by = NEW.left_by
    WHERE user_id = NEW.user_id
      AND status = 'active'
      AND project_id IN (SELECT id FROM projects WHERE team_id = NEW.team_id);

    INSERT INTO permission_delegation_events (
        delegation_id, actor_id, delegator_id, delegatee_id, event_type, created_at, metadata_json
    )
    SELECT
        d.id, NEW.left_by, d.delegator_id, d.delegatee_id, 'delegation.revoked',
        NEW.left_at,
        json_object('reason', 'team_member_removed', 'scope_type', d.scope_type,
                    'scope_id', d.scope_id, 'permission_id', d.permission_id)
    FROM permission_delegations d
    WHERE d.scope_type = 'team'
      AND d.scope_id = NEW.team_id
      AND d.revoked_at IS NULL
      AND (d.delegator_id = NEW.user_id OR d.delegatee_id = NEW.user_id);

    UPDATE permission_delegations
    SET revoked_at = NEW.left_at, revoked_by = NEW.left_by
    WHERE scope_type = 'team'
      AND scope_id = NEW.team_id
      AND revoked_at IS NULL
      AND (delegator_id = NEW.user_id OR delegatee_id = NEW.user_id);

    UPDATE user_roles
    SET revoked_at = NEW.left_at, revoked_by = NEW.left_by
    WHERE user_id = NEW.user_id
      AND scope_type = 'team'
      AND scope_id = NEW.team_id
      AND revoked_at IS NULL;

    INSERT INTO audit_logs (
        actor_id, action, target_type, target_id, summary, metadata_json, created_at
    )
    VALUES (
        NEW.left_by, 'team.member_removed', 'team', NEW.team_id, '移出团队成员',
        json_object(
            'user_id', NEW.user_id,
            'revoked_role_count', (
                SELECT COUNT(*) FROM user_roles
                WHERE user_id = NEW.user_id AND revoked_at = NEW.left_at
                  AND revoked_by = NEW.left_by
                  AND (
                      (scope_type = 'team' AND scope_id = NEW.team_id)
                      OR (scope_type = 'project' AND scope_id IN (
                          SELECT id FROM projects WHERE team_id = NEW.team_id
                      ))
                  )
            ),
            'revoked_delegation_count', (
                SELECT COUNT(*) FROM permission_delegations
                WHERE (scope_type = 'team' AND scope_id = NEW.team_id
                       OR scope_type = 'project' AND scope_id IN (
                           SELECT id FROM projects WHERE team_id = NEW.team_id
                       ))
                  AND (delegator_id = NEW.user_id OR delegatee_id = NEW.user_id)
                  AND revoked_at = NEW.left_at AND revoked_by = NEW.left_by
            ),
            'project_membership_count', (
                SELECT COUNT(*) FROM project_members
                WHERE user_id = NEW.user_id AND status = 'inactive'
                  AND left_at = NEW.left_at AND left_by = NEW.left_by
                  AND project_id IN (SELECT id FROM projects WHERE team_id = NEW.team_id)
            )
        ),
        NEW.left_at
    );
END;

CREATE TRIGGER projects_archive_cascades_memberships
AFTER UPDATE OF status ON projects
WHEN OLD.status = 'active' AND NEW.status = 'archived'
BEGIN
    UPDATE project_members
    SET status = 'inactive', left_at = NEW.updated_at, left_by = NEW.archived_by
    WHERE project_id = NEW.id AND status = 'active';

    INSERT INTO audit_logs (
        actor_id, action, target_type, target_id, summary, metadata_json, created_at
    )
    VALUES (
        NEW.archived_by, 'project.archived', 'project', NEW.id, '归档项目',
        json_object('team_id', NEW.team_id, 'version', NEW.version), NEW.updated_at
    );
END;

CREATE TRIGGER teams_archive_cascades_resources
AFTER UPDATE OF status ON teams
WHEN OLD.status = 'active' AND NEW.status = 'archived'
BEGIN
    UPDATE projects
    SET status = 'archived',
        archived_by = NEW.archived_by,
        updated_at = NEW.updated_at,
        version = version + 1
    WHERE team_id = NEW.id AND status = 'active';

    UPDATE team_members
    SET status = 'inactive',
        left_at = NEW.updated_at,
        left_by = NEW.archived_by
    WHERE team_id = NEW.id AND status = 'active';

    INSERT INTO audit_logs (
        actor_id, action, target_type, target_id, summary, metadata_json, created_at
    )
    VALUES (
        NEW.archived_by, 'team.archived', 'team', NEW.id, '归档团队',
        json_object(
            'archived_project_count', (
                SELECT COUNT(*) FROM projects
                WHERE team_id = NEW.id
                  AND status = 'archived'
                  AND archived_by = NEW.archived_by
                  AND updated_at = NEW.updated_at
            ),
            'active_team_members_remaining', (
                SELECT COUNT(*) FROM team_members
                WHERE team_id = NEW.id AND status = 'active'
            )
        ),
        NEW.updated_at
    );
END;

CREATE TRIGGER membership_audit_logs_no_delete
BEFORE DELETE ON audit_logs
WHEN OLD.action IN (
    'team.member_added', 'team.member_removed',
    'project.member_added', 'project.member_removed',
    'audit.exported', 'account.disabled', 'account.enabled',
    'team.created', 'team.updated', 'team.archived', 'team.restored',
    'project.created', 'project.updated', 'project.archived', 'project.restored',
    'account.updated', 'password.reset', 'password.changed', 'session.created'
)
BEGIN
    SELECT RAISE(ABORT, 'protected audit events are append-only');
END;
