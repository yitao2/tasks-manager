-- Shared, parameterized audit query for JSON pagination and CSV export.
-- Bind order: from, to (exclusive), actor_id, target_type, target_id, action,
-- cursor_created_at, cursor_id, limit.
SELECT
    audit.id,
    audit.created_at,
    audit.actor_id,
    actor.display_name AS actor_name,
    audit.action,
    audit.target_type,
    audit.target_id,
    audit.summary,
    audit.metadata_json
FROM audit_logs AS audit
LEFT JOIN users AS actor ON actor.id = audit.actor_id
WHERE (?1 IS NULL OR audit.created_at >= ?1)
  AND (?2 IS NULL OR audit.created_at < ?2)
  AND (?3 IS NULL OR audit.actor_id = ?3)
  AND (?4 IS NULL OR audit.target_type = ?4)
  AND (?5 IS NULL OR audit.target_id = ?5)
  AND (?6 IS NULL OR audit.action = ?6)
  AND (
      ?7 IS NULL
      OR audit.created_at < ?7
      OR (audit.created_at = ?7 AND audit.id < ?8)
  )
ORDER BY audit.created_at DESC, audit.id DESC
LIMIT ?9;
