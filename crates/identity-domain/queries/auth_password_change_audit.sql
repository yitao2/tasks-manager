-- Append the self-service password-change audit only if the guarded update succeeded.
INSERT INTO audit_logs (
    actor_id, action, target_type, target_id, summary, metadata_json, created_at
)
SELECT
    ?1,
    'password.changed',
    'user',
    ?2,
    '用户修改密码',
    json_object(
        'previous_auth_version', ?3,
        'new_auth_version', ?3 + 1
    ),
    ?4
WHERE changes() = 1;
