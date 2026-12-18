-- Personal workbench tasks visible to the authenticated user as assignee or collaborator.
-- user_id must come from the authenticated server context, never from an untrusted request body.
-- UNION removes duplicates when the same user is both assignee and collaborator.
-- Cursor order is fixed; use a separate reviewed SQL file for another sort order.
WITH visible_task_ids AS (
    SELECT id
    FROM tasks
    WHERE assignee_id = ?

    UNION

    SELECT task_id AS id
    FROM task_collaborators
    WHERE user_id = ?
)
SELECT
    t.id,
    t.task_no,
    t.title,
    t.team_id,
    t.project_id,
    t.status,
    t.priority,
    t.progress,
    t.due_date,
    t.version,
    t.updated_at
FROM visible_task_ids AS visible
INNER JOIN tasks AS t ON t.id = visible.id
WHERE t.archived_at IS NULL
  AND (? IS NULL OR t.status = ?)
  AND (
      ? IS NULL
      OR t.updated_at < ?
      OR (t.updated_at = ? AND t.id < ?)
  )
ORDER BY t.updated_at DESC, t.id DESC
LIMIT ?;
