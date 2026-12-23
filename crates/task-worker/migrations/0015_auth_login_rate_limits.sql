-- Shared, privacy-preserving login attempt quotas.
-- Values are HMAC-SHA-256 digests; raw usernames and source IPs are never stored.

CREATE TABLE auth_login_rate_limits (
    dimension TEXT NOT NULL CHECK (dimension IN ('account', 'source')),
    key_digest BLOB NOT NULL CHECK (length(key_digest) = 32),
    window_started_at INTEGER NOT NULL CHECK (window_started_at >= 0),
    attempt_count INTEGER NOT NULL CHECK (attempt_count > 0),
    updated_at INTEGER NOT NULL CHECK (updated_at >= 0),
    PRIMARY KEY (dimension, key_digest)
) WITHOUT ROWID;

CREATE INDEX idx_auth_login_rate_limits_updated_at
    ON auth_login_rate_limits(updated_at);
