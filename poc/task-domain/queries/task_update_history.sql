-- Append-only task progress history with deterministic cursor pagination.
-- The caller must authorize task_id within team_id before invoking this query.
-- Archived tasks remain visible for historical inspection.
-- Cursor order is fixed; first page passes NULL, later pages pass (created_at, id).
SELECT
    u.id,
    u.task_id,
    u.author_id,
    u.progress_before,
    u.progress_after,
    u.content,
    u.blocker,
    u.next_step,
    u.created_at
FROM task_updates AS u
INNER JOIN tasks AS t
    ON t.id = u.task_id
WHERE u.task_id = ?
  AND t.team_id = ?
  AND (
      ? IS NULL
      OR u.created_at < ?
      OR (u.created_at = ? AND u.id < ?)
  )
ORDER BY u.created_at DESC, u.id DESC
LIMIT ?;
