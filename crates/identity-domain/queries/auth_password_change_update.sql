-- Change the authenticated user's password and activate a pending account.
-- The exact authenticated Session must still be active when this guarded update executes.
UPDATE users
SET
    status = 'active',
    password_hash = ?1,
    force_password_reset = 0,
    auth_version = auth_version + 1,
    updated_at = ?2
WHERE id = ?3
  AND status IN ('pending', 'active')
  AND auth_version = ?4
  AND EXISTS (
      SELECT 1
      FROM sessions authenticated_session
      WHERE authenticated_session.id = ?5
        AND authenticated_session.user_id = users.id
        AND authenticated_session.auth_version = users.auth_version
        AND authenticated_session.revoked_at IS NULL
        AND authenticated_session.expires_at > ?2
  );
