-- Add lifecycle versioning and immutable audit events for teams and projects.
-- Resource archive/restore writes must be part of the same D1 Batch as member removal,
-- permanent Scope authorization revocation, delegation events and audit records.

ALTER TABLE teams ADD COLUMN version INTEGER NOT NULL DEFAULT 1 CHECK (version > 0);
ALTER TABLE teams ADD COLUMN archived_by INTEGER REFERENCES users(id);
ALTER TABLE projects ADD COLUMN version INTEGER NOT NULL DEFAULT 1 CHECK (version > 0);
ALTER TABLE projects ADD COLUMN archived_by INTEGER REFERENCES users(id);


DROP TRIGGER IF EXISTS membership_audit_logs_no_update;
DROP TRIGGER IF EXISTS membership_audit_logs_no_delete;
DROP TRIGGER IF EXISTS team_members_audit_insert;
DROP TRIGGER IF EXISTS team_members_audit_rejoin;
DROP TRIGGER IF EXISTS project_members_audit_insert;
DROP TRIGGER IF EXISTS project_members_audit_rejoin;
DROP TRIGGER IF EXISTS project_members_revoke_scope_authorizations;
DROP TRIGGER IF EXISTS team_members_revoke_scope_authorizations;


CREATE TABLE audit_logs_rebuilt (
    id INTEGER PRIMARY KEY,
    actor_id INTEGER NOT NULL REFERENCES users(id),
    action TEXT NOT NULL CHECK (
        action IN (
            'account.created',
            'account.disabled',
            'account.enabled',
            'account.archived',
            'password.reset',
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
    'project.member_added', 'project.member_removed', 'audit.exported',
    'account.disabled', 'account.enabled',
    'team.created', 'team.updated', 'team.archived', 'team.restored',
    'project.created', 'project.updated', 'project.archived', 'project.restored',
    'team.updated',
    'team.archived',
    'team.restored',
    'project.updated',
    'project.archived',
    'project.restored'
) OR NEW.action IN (
    'team.member_added', 'team.member_removed',
    'project.member_added', 'project.member_removed', 'audit.exported',
    'account.disabled', 'account.enabled',
    'team.updated',
    'team.archived',
    'team.restored',
    'project.updated',
    'project.archived',
    'project.restored'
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

-- Membership audit entries are append-only even though the general audit table
-- remains compatible with other administrative event policies.
-- A permanent role revocation must retain the actor that caused it.

CREATE TRIGGER membership_audit_logs_no_delete
BEFORE DELETE ON audit_logs
WHEN OLD.action IN (
    'team.member_added', 'team.member_removed',
    'project.member_added', 'project.member_removed', 'audit.exported',
    'account.disabled', 'account.enabled',
    'team.created', 'team.updated', 'team.archived', 'team.restored',
    'project.created', 'project.updated', 'project.archived', 'project.restored',
)
BEGIN
    SELECT RAISE(ABORT, 'protected audit events are append-only');
END;


-- Resource identity is immutable: keys and project-to-team ownership never change.
CREATE TRIGGER teams_resource_identity_immutable
BEFORE UPDATE OF team_key, created_by, created_at ON teams
BEGIN
    SELECT RAISE(ABORT, 'team identity is immutable');
END;

CREATE TRIGGER projects_resource_identity_immutable
BEFORE UPDATE OF team_id, project_key, created_by, created_at ON projects
BEGIN
    SELECT RAISE(ABORT, 'project identity is immutable');
END;

-- Every resource mutation advances exactly one version. Archived resources cannot be edited.
CREATE TRIGGER teams_validate_resource_lifecycle
BEFORE UPDATE OF status, archived_by, version ON teams
WHEN NEW.status IS NOT OLD.status
  OR NEW.archived_by IS NOT OLD.archived_by
  OR NEW.version IS NOT OLD.version
BEGIN
    SELECT CASE
        WHEN NEW.version != OLD.version + 1
        THEN RAISE(ABORT, 'team version must increase by one')
    END;
    SELECT CASE
        WHEN NEW.status = 'archived' AND NEW.archived_by IS NULL
        THEN RAISE(ABORT, 'team archive requires actor')
    END;
    SELECT CASE
        WHEN NEW.status = 'active' AND NEW.archived_by IS NOT NULL
        THEN RAISE(ABORT, 'active team cannot retain archived actor')
    END;
END;

CREATE TRIGGER projects_validate_resource_lifecycle
BEFORE UPDATE OF status, archived_by, version ON projects
WHEN NEW.status IS NOT OLD.status
  OR NEW.archived_by IS NOT OLD.archived_by
  OR NEW.version IS NOT OLD.version
BEGIN
    SELECT CASE
        WHEN NEW.version != OLD.version + 1
        THEN RAISE(ABORT, 'project version must increase by one')
    END;
    SELECT CASE
        WHEN NEW.status = 'archived' AND NEW.archived_by IS NULL
        THEN RAISE(ABORT, 'project archive requires actor')
    END;
    SELECT CASE
        WHEN NEW.status = 'active' AND NEW.archived_by IS NOT NULL
        THEN RAISE(ABORT, 'active project cannot retain archived actor')
    END;
END;

CREATE TRIGGER teams_archived_metadata_is_immutable
BEFORE UPDATE OF name, description ON teams
WHEN OLD.status = 'archived'
BEGIN
    SELECT RAISE(ABORT, 'archived team metadata is immutable');
END;

CREATE TRIGGER projects_archived_metadata_is_immutable
BEFORE UPDATE OF name, description ON projects
WHEN OLD.status = 'archived'
BEGIN
    SELECT RAISE(ABORT, 'archived project metadata is immutable');
END;

CREATE INDEX idx_teams_status_version
    ON teams(status, version, id);
CREATE INDEX idx_projects_team_status_version
    ON projects(team_id, status, version, id);


-- An archived project is a closed authorization scope. Reuse the existing member
-- lifecycle trigger so every role/delegation is irreversibly revoked with provenance.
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

-- Team archive cascades to every currently active project, then removes any remaining
-- team memberships. The existing project/team membership triggers revoke all related
-- roles and delegations and append member/delegation audit events in this same statement.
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

-- New active memberships must never be created for archived scopes or inactive users.
CREATE TRIGGER team_members_require_active_resource_and_user
BEFORE INSERT ON team_members
WHEN NEW.status = 'active'
BEGIN
    SELECT CASE
        WHEN NOT EXISTS (SELECT 1 FROM users WHERE id = NEW.user_id AND status = 'active')
        THEN RAISE(ABORT, 'active team membership requires active user')
    END;
    SELECT CASE
        WHEN NOT EXISTS (SELECT 1 FROM teams WHERE id = NEW.team_id AND status = 'active')
        THEN RAISE(ABORT, 'active team membership requires active team')
    END;
END;

CREATE TRIGGER project_members_require_active_resources_and_user
BEFORE INSERT ON project_members
WHEN NEW.status = 'active'
BEGIN
    SELECT CASE
        WHEN NOT EXISTS (
            SELECT 1 FROM users WHERE id = NEW.user_id AND status = 'active'
        )
        THEN RAISE(ABORT, 'active project membership requires active user')
    END;
    SELECT CASE
        WHEN NOT EXISTS (
            SELECT 1
            FROM projects p
            JOIN teams t ON t.id = p.team_id AND t.status = 'active'
            JOIN team_members tm
              ON tm.team_id = t.id
             AND tm.user_id = NEW.user_id
             AND tm.status = 'active'
            WHERE p.id = NEW.project_id AND p.status = 'active'
        )
        THEN RAISE(ABORT, 'active project membership requires active team member and project')
    END;
END;


CREATE TRIGGER team_members_require_active_resource_and_user_rejoin
BEFORE UPDATE OF status ON team_members
WHEN OLD.status = 'inactive' AND NEW.status = 'active'
BEGIN
    SELECT CASE
        WHEN NOT EXISTS (SELECT 1 FROM users WHERE id = NEW.user_id AND status = 'active')
        THEN RAISE(ABORT, 'team rejoin requires active user')
    END;
    SELECT CASE
        WHEN NOT EXISTS (SELECT 1 FROM teams WHERE id = NEW.team_id AND status = 'active')
        THEN RAISE(ABORT, 'team rejoin requires active team')
    END;
END;

CREATE TRIGGER project_members_require_active_resources_and_user_rejoin
BEFORE UPDATE OF status ON project_members
WHEN OLD.status = 'inactive' AND NEW.status = 'active'
BEGIN
    SELECT CASE
        WHEN NOT EXISTS (SELECT 1 FROM users WHERE id = NEW.user_id AND status = 'active')
        THEN RAISE(ABORT, 'project rejoin requires active user')
    END;
    SELECT CASE
        WHEN NOT EXISTS (
            SELECT 1
            FROM projects p
            JOIN teams t ON t.id = p.team_id AND t.status = 'active'
            JOIN team_members tm
              ON tm.team_id = t.id
             AND tm.user_id = NEW.user_id
             AND tm.status = 'active'
            WHERE p.id = NEW.project_id AND p.status = 'active'
        )
        THEN RAISE(ABORT, 'project rejoin requires active team member and project')
    END;
END;
