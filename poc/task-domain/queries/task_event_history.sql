-- Append-only task event history with deterministic cursor pagination.
-- The caller must authorize task_id within team_id before invoking this query.
-- Archived tasks remain visible so their audit history is not lost.
-- Cursor order is fixed; first page passes NULL, later pages pass (created_at, id).
SELECT
    e.id,
    e.task_id,
    e.actor_id,
    e.event_type,
    e.field_name,
    e.old_value,
    e.new_value,
    e.reason,
    e.created_at
FROM task_events AS e
INNER JOIN tasks AS t
    ON t.id = e.task_id
WHERE e.task_id = ?
  AND t.team_id = ?
  AND (
      ? IS NULL
      OR e.created_at < ?
      OR (e.created_at = ? AND e.id < ?)
  )
ORDER BY e.created_at DESC, e.id DESC
LIMIT ?;
