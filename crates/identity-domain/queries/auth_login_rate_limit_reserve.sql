-- Atomically reserve one login attempt in a fixed window.
-- Returns one row when allowed; returns no rows when the existing quota is exhausted.
-- ?1 = dimension ('source' must be reserved before 'account')
-- ?2 = 32-byte HMAC-SHA-256 key digest
-- ?3 = current UTC Unix milliseconds
-- ?4 = window duration in milliseconds
-- ?5 = maximum attempts permitted in this window
INSERT INTO auth_login_rate_limits (
    dimension, key_digest, window_started_at, attempt_count, updated_at
)
VALUES (?1, ?2, ?3, 1, ?3)
ON CONFLICT (dimension, key_digest) DO UPDATE SET
    window_started_at = CASE
        WHEN ?3 >= auth_login_rate_limits.window_started_at
         AND (?3 - auth_login_rate_limits.window_started_at) >= ?4
        THEN ?3
        ELSE auth_login_rate_limits.window_started_at
    END,
    attempt_count = CASE
        WHEN ?3 >= auth_login_rate_limits.window_started_at
         AND (?3 - auth_login_rate_limits.window_started_at) >= ?4
        THEN 1
        ELSE auth_login_rate_limits.attempt_count + 1
    END,
    updated_at = ?3
WHERE
    CASE
        WHEN ?3 >= auth_login_rate_limits.window_started_at
         AND (?3 - auth_login_rate_limits.window_started_at) >= ?4
        THEN 0
        ELSE auth_login_rate_limits.attempt_count
    END < ?5
RETURNING attempt_count, window_started_at;
