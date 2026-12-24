-- Append a profile-change audit only when the guarded update changed one row.
-- Do not copy email or other profile values into the audit metadata.
INSERT INTO audit_logs (
    actor_id, action, target_type, target_id, summary, metadata_json, created_at
)
SELECT
    ?1,
    'account.updated',
    'user',
    ?2,
    '管理员更新用户资料',
    json_object('changed_fields', json_array('display_name', 'email')),
    ?3
WHERE changes() = 1;
