-- Append the session-created audit only if the immediately preceding Session insert succeeded.
-- The TokenHash identifies the newly inserted Session without exposing the raw token.
INSERT INTO audit_logs (
    actor_id, action, target_type, target_id, summary, metadata_json, created_at
)
SELECT
    session.user_id,
    'session.created',
    'session',
    session.id,
    '创建登录会话',
    json_object(
        'auth_version', session.auth_version,
        'expires_at', session.expires_at
    ),
    session.created_at
FROM sessions AS session
WHERE session.user_id = ?1
  AND session.token_hash = ?2
  AND session.auth_version = ?3
  AND session.created_at = ?4
  AND session.expires_at = ?5
  AND session.revoked_at IS NULL
  AND changes() = 1;
