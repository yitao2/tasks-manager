-- Keep delegation audit events in the same SQLite statement transaction as the grant mutation.
-- Membership-removal and account-archive flows may write the audit event before revoking the row;
-- the revocation trigger therefore avoids duplicating an event with the same actor and timestamp.

CREATE TRIGGER permission_delegations_audit_created
AFTER INSERT ON permission_delegations
BEGIN
    INSERT INTO permission_delegation_events (
        delegation_id, actor_id, delegator_id, delegatee_id,
        event_type, created_at, metadata_json
    )
    VALUES (
        NEW.id,
        NEW.created_by,
        NEW.delegator_id,
        NEW.delegatee_id,
        'delegation.created',
        NEW.created_at,
        json_object(
            'permission_key', (SELECT permission_key FROM permissions WHERE id = NEW.permission_id),
            'scope_type', NEW.scope_type,
            'scope_id', NEW.scope_id
        )
    );
END;

CREATE TRIGGER permission_delegations_audit_revoked
AFTER UPDATE OF revoked_at, revoked_by ON permission_delegations
WHEN OLD.revoked_at IS NULL AND NEW.revoked_at IS NOT NULL
BEGIN
    INSERT INTO permission_delegation_events (
        delegation_id, actor_id, delegator_id, delegatee_id,
        event_type, created_at, metadata_json
    )
    SELECT
        NEW.id,
        NEW.revoked_by,
        NEW.delegator_id,
        NEW.delegatee_id,
        'delegation.revoked',
        NEW.revoked_at,
        json_object(
            'permission_id', NEW.permission_id,
            'scope_type', NEW.scope_type,
            'scope_id', NEW.scope_id
        )
    WHERE NOT EXISTS (
        SELECT 1
        FROM permission_delegation_events existing
        WHERE existing.delegation_id = NEW.id
          AND existing.event_type = 'delegation.revoked'
          AND existing.actor_id = NEW.revoked_by
          AND existing.created_at = NEW.revoked_at
    );
END;
