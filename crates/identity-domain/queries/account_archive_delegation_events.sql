INSERT INTO permission_delegation_events (
    delegation_id, actor_id, delegator_id, delegatee_id, event_type, created_at, metadata_json
)
SELECT
    d.id,
    ?1,
    d.delegator_id,
    d.delegatee_id,
    'delegation.revoked',
    ?2,
    json_object(
        'reason', 'account_archived',
        'archived_user_id', ?3,
        'scope_type', d.scope_type,
        'scope_id', d.scope_id,
        'permission_id', d.permission_id
    )
FROM permission_delegations d
WHERE d.revoked_at IS NULL
  AND d.scope_type IN ('team', 'project')
  AND (d.delegator_id = ?3 OR d.delegatee_id = ?3)
  AND EXISTS (
      SELECT 1 FROM audit_logs a
      WHERE a.actor_id = ?1
        AND a.action = 'account.archived'
        AND a.target_type = 'user'
        AND a.target_id = ?3
        AND a.created_at = ?2
        AND CAST(json_extract(a.metadata_json, '$.new_auth_version') AS INTEGER) = CAST(?4 AS INTEGER)
  );
