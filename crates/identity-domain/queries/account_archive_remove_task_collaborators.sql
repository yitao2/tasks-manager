DELETE FROM task_collaborators
WHERE user_id = ?1
  AND EXISTS (
      SELECT 1 FROM audit_logs a
      WHERE a.actor_id = ?2
        AND a.action = 'account.archived'
        AND a.target_type = 'user'
        AND a.target_id = ?1
        AND a.created_at = ?3
        AND CAST(json_extract(a.metadata_json, '$.new_auth_version') AS INTEGER) = CAST(?4 AS INTEGER)
  );
