-- Insert a Session only for an active or pending account with the expected auth_version.
-- The application supplies a 32-byte TokenHash, not the raw Session Token.
-- max_lifetime_seconds is validated configuration, preventing unbounded Session expiry.
INSERT INTO sessions (
    user_id, token_hash, auth_version, expires_at, created_at
)
SELECT
    id, ?1, auth_version, ?2, ?3
FROM users
WHERE id = ?4
  AND status IN ('pending', 'active')
  AND auth_version = ?5
  AND length(?1) = 32
  AND ?6 > 0
  AND (?2 - ?3) > 0
  AND (?2 - ?3) <= ?6;
