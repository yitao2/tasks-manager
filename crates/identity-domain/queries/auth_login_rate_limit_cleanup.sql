-- Caller must use a retention longer than every configured quota window.
DELETE FROM auth_login_rate_limits
WHERE updated_at < ?1;
