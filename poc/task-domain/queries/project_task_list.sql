-- Project task list; both team_id and project_id are mandatory authorization scope.
-- The caller must verify project membership/permission before supplying these IDs.
-- Never query by project_id alone: a project may be shared across team scopes.
-- Cursor order is fixed and deterministic.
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
  AND project_id = ?
  AND archived_at IS NULL
  AND (? IS NULL OR status = ?)
  AND (
      ? IS NULL
      OR updated_at < ?
      OR (updated_at = ? AND id < ?)
  )
ORDER BY updated_at DESC, id DESC
LIMIT ?;
