-- Personal workbench status summary for the authenticated user.
-- user_id comes from the authenticated server context.
-- The business_today parameter is the current date in the company's configured timezone.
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
    COUNT(*) AS total_count,
    COALESCE(SUM(CASE WHEN t.status = 'todo' THEN 1 ELSE 0 END), 0) AS todo_count,
    COALESCE(SUM(CASE WHEN t.status = 'in_progress' THEN 1 ELSE 0 END), 0) AS in_progress_count,
    COALESCE(SUM(CASE WHEN t.status = 'blocked' THEN 1 ELSE 0 END), 0) AS blocked_count,
    COALESCE(SUM(CASE WHEN t.status = 'review' THEN 1 ELSE 0 END), 0) AS review_count,
    COALESCE(SUM(CASE WHEN t.status = 'done' THEN 1 ELSE 0 END), 0) AS done_count,
    COALESCE(SUM(CASE WHEN t.status = 'cancelled' THEN 1 ELSE 0 END), 0) AS cancelled_count,
    COALESCE(
        SUM(
            CASE
                WHEN t.due_date IS NOT NULL
                 AND t.due_date < ?
                 AND t.status NOT IN ('done', 'cancelled')
                THEN 1
                ELSE 0
            END
        ),
        0
    ) AS overdue_count
FROM visible_task_ids AS visible
INNER JOIN tasks AS t ON t.id = visible.id
WHERE t.archived_at IS NULL;
