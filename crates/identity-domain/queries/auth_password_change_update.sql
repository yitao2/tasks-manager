-- Change the authenticated user's password and activate a pending account.
-- Execute first in a D1 batch; the expected auth_version prevents stale-session races.
UPDATE users
SET
    status = 'active',
    password_hash = ?1,
    force_password_reset = 0,
    auth_version = auth_version + 1,
    updated_at = ?2
WHERE id = ?3
  AND status IN ('pending', 'active')
  AND auth_version = ?4;
