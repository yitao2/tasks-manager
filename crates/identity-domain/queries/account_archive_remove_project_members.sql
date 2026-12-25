UPDATE project_members
SET status = 'inactive',
    left_at = ?1,
    left_by = ?2
WHERE user_id = ?3
  AND status = 'active'
  AND EXISTS (
      SELECT 1 FROM audit_logs a
      WHERE a.actor_id = ?2
        AND a.action = 'account.archived'
        AND a.target_type = 'user'
        AND a.target_id = ?3
        AND a.created_at = ?1
        AND CAST(json_extract(a.metadata_json, '$.new_auth_version') AS INTEGER) = CAST(?4 AS INTEGER)
  );
