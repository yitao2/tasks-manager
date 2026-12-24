-- Append a profile-change audit only when the guarded update changed one row.
-- Record only which fields were supplied; never copy PII into audit metadata.
INSERT INTO audit_logs (
    actor_id, action, target_type, target_id, summary, metadata_json, created_at
)
SELECT
    ?1,
    'account.updated',
    'user',
    ?2,
    '管理员更新用户资料',
    json_object(
        'requested_fields',
        json_object(
            'display_name', CAST(?4 AS INTEGER),
            'email', CAST(?5 AS INTEGER)
        )
    ),
    ?3
WHERE changes() = 1;
