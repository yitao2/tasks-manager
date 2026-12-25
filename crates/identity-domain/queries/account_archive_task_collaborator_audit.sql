INSERT INTO audit_logs (
    actor_id, action, target_type, target_id, summary, metadata_json, created_at
)
SELECT
    ?1,
    'task.updated',
    'task',
    t.id,
    '账号归档导致撤销任务协作者关系',
    json_object(
        'operation', 'collaborator.revoked_by_account_archival',
        'collaborator_id', ?3
    ),
    ?2
FROM task_collaborators c
JOIN tasks t ON t.id = c.task_id
WHERE c.user_id = ?3
  AND EXISTS (
      SELECT 1 FROM audit_logs a
      WHERE a.actor_id = ?1
        AND a.action = 'account.archived'
        AND a.target_type = 'user'
        AND a.target_id = ?3
        AND a.created_at = ?2
        AND CAST(json_extract(a.metadata_json, '$.new_auth_version') AS INTEGER) = CAST(?4 AS INTEGER)
  );
