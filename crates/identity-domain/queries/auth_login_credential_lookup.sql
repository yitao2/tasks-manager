-- Internal credential lookup after shared account/source rate-limit reservation.
-- The caller must normalize the username before binding it here.
-- Disabled, archived and unknown accounts intentionally produce the same empty result.
SELECT
    id,
    username_normalized,
    password_hash,
    status,
    force_password_reset,
    auth_version
FROM users
WHERE username_normalized = ?1
  AND status IN ('pending', 'active')
LIMIT 1;
