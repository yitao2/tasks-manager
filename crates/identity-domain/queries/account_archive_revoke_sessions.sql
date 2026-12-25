UPDATE sessions
SET revoked_at = ?1
WHERE user_id = ?2
  AND revoked_at IS NULL
  AND EXISTS (
      SELECT 1 FROM audit_logs a
      WHERE a.actor_id = ?3
        AND a.action = 'account.archived'
        AND a.target_type = 'user'
        AND a.target_id = ?2
        AND a.created_at = ?4
        AND CAST(json_extract(a.metadata_json, '$.new_auth_version') AS INTEGER) = CAST(?5 AS INTEGER)
  );
