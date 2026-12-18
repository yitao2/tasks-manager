-- Team task list with deterministic cursor pagination.
-- The caller must pass a team_id already authorized for the current actor.
-- status_filter is NULL for all statuses or a validated status key.
-- Cursor order is fixed; choose a different reviewed static query for another sort order.
SELECT
    id,
    task_no,
    title,
    status,
    priority,
    progress,
    due_date,
    assignee_id,
    version,
    updated_at
FROM tasks
WHERE team_id = ?
  AND archived_at IS NULL
  AND (? IS NULL OR status = ?)
  AND (
      ? IS NULL
      OR updated_at < ?
      OR (updated_at = ? AND id < ?)
  )
ORDER BY updated_at DESC, id DESC
LIMIT ?;
