-- Prevent overlapping active delegation windows for the same delegatee,
-- permission and resource scope, regardless of which manager issued them.
-- This keeps a single unambiguous delegator provenance for every effective grant.

DROP INDEX IF EXISTS idx_permission_delegations_active_unique;

CREATE TRIGGER permission_delegations_no_overlapping_active
BEFORE INSERT ON permission_delegations
WHEN NEW.revoked_at IS NULL
BEGIN
    SELECT CASE WHEN EXISTS (
        SELECT 1
        FROM permission_delegations existing
        WHERE existing.delegatee_id = NEW.delegatee_id
          AND existing.permission_id = NEW.permission_id
          AND existing.scope_type = NEW.scope_type
          AND existing.scope_id = NEW.scope_id
          AND existing.revoked_at IS NULL
          AND NEW.starts_at < existing.expires_at
          AND existing.starts_at < NEW.expires_at
    ) THEN RAISE(ABORT, 'delegation time window overlaps an existing grant') END;
END;
