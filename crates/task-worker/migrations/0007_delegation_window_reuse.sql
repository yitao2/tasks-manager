-- Allow renewal after expiry while preventing overlapping grants to the same delegatee.
DROP INDEX IF EXISTS idx_permission_delegations_active_unique;

CREATE TRIGGER permission_delegations_no_overlapping_window
BEFORE INSERT ON permission_delegations
WHEN EXISTS (
    SELECT 1
    FROM permission_delegations d
    WHERE d.delegatee_id = NEW.delegatee_id
      AND d.permission_id = NEW.permission_id
      AND d.scope_type = NEW.scope_type
      AND d.scope_id = NEW.scope_id
      AND d.revoked_at IS NULL
      AND NEW.starts_at < d.expires_at
      AND d.starts_at < NEW.expires_at
)
BEGIN
    SELECT RAISE(ABORT, 'overlapping active delegation window');
END;
