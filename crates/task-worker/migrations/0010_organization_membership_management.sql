-- Atomic team/project membership lifecycle with irreversible Scope authorization revocation.

ALTER TABLE team_members ADD COLUMN joined_by INTEGER REFERENCES users(id);
ALTER TABLE team_members ADD COLUMN left_by INTEGER REFERENCES users(id);
ALTER TABLE project_members ADD COLUMN joined_by INTEGER REFERENCES users(id);
ALTER TABLE project_members ADD COLUMN left_by INTEGER REFERENCES users(id);
ALTER TABLE user_roles ADD COLUMN revoked_by INTEGER REFERENCES users(id);

INSERT INTO permissions (id, permission_key, scope_type, description, created_at, delegable)
VALUES (29, 'team:manage_members', 'team', '管理授权团队的成员加入与移除', 0, 0);

INSERT INTO role_permissions (role_id, permission_id, created_at)
SELECT id, 29, 0
FROM roles
WHERE role_key IN ('team_manager', 'team_supervisor', 'team_leader');

CREATE INDEX idx_team_members_actor_status
    ON team_members(team_id, user_id, status, joined_at);
CREATE INDEX idx_project_members_actor_status
    ON project_members(project_id, user_id, status, joined_at);
CREATE INDEX idx_user_roles_revoked_by
    ON user_roles(revoked_by, revoked_at)
    WHERE revoked_by IS NOT NULL;

-- A real join is audited once. Repeating an active join does not update status and
-- therefore cannot create another event.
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
CREATE TRIGGER user_roles_revocation_requires_actor
BEFORE UPDATE OF revoked_at ON user_roles
WHEN OLD.revoked_at IS NULL
 AND NEW.revoked_at IS NOT NULL
 AND NEW.revoked_by IS NULL
BEGIN
    SELECT RAISE(ABORT, 'user role revocation requires actor');
END;

CREATE TRIGGER user_roles_revocation_is_irreversible
BEFORE UPDATE OF revoked_at, revoked_by ON user_roles
WHEN OLD.revoked_at IS NOT NULL
 OR NEW.revoked_at IS NULL
 OR NEW.revoked_by IS NULL
 OR NEW.revoked_at < OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'user role revocation is irreversible');
END;

CREATE TRIGGER membership_audit_logs_no_update
BEFORE UPDATE ON audit_logs
WHEN OLD.action IN (
    'team.member_added', 'team.member_removed',
    'project.member_added', 'project.member_removed'
) OR NEW.action IN (
    'team.member_added', 'team.member_removed',
    'project.member_added', 'project.member_removed'
)
BEGIN
    SELECT RAISE(ABORT, 'membership audit events are append-only');
END;

CREATE TRIGGER membership_audit_logs_no_delete
BEFORE DELETE ON audit_logs
WHEN OLD.action IN (
    'team.member_added', 'team.member_removed',
    'project.member_added', 'project.member_removed'
)
BEGIN
    SELECT RAISE(ABORT, 'membership audit events are append-only');
END;


-- Status transitions must carry their server-side actor and timestamps. This prevents a
-- direct inactive update from bypassing the authorization-revocation triggers above.
CREATE TRIGGER team_members_validate_lifecycle_transition
BEFORE UPDATE OF status ON team_members
WHEN NEW.status != OLD.status
BEGIN
    SELECT CASE
        WHEN NEW.status = 'inactive'
         AND (NEW.left_by IS NULL OR NEW.left_at IS NULL)
        THEN RAISE(ABORT, 'team membership removal requires actor and timestamp')
    END;
    SELECT CASE
        WHEN NEW.status = 'active'
         AND (NEW.joined_by IS NULL OR NEW.joined_at IS NULL)
        THEN RAISE(ABORT, 'team membership rejoin requires actor and timestamp')
    END;
END;

CREATE TRIGGER project_members_validate_lifecycle_transition
BEFORE UPDATE OF status ON project_members
WHEN NEW.status != OLD.status
BEGIN
    SELECT CASE
        WHEN NEW.status = 'inactive'
         AND (NEW.left_by IS NULL OR NEW.left_at IS NULL)
        THEN RAISE(ABORT, 'project membership removal requires actor and timestamp')
    END;
    SELECT CASE
        WHEN NEW.status = 'active'
         AND (NEW.joined_by IS NULL OR NEW.joined_at IS NULL)
        THEN RAISE(ABORT, 'project membership rejoin requires actor and timestamp')
    END;
END;
