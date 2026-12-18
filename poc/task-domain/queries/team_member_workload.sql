-- Current workload by assignee within an already-authorized team.
-- Completed, cancelled and archived tasks are excluded from active workload.
-- The caller must authorize team_id before executing this query.
SELECT
    assignee_id,
    COUNT(*) AS active_task_count,
    COALESCE(SUM(estimate_minutes), 0) AS estimated_minutes,
    COALESCE(SUM(CASE WHEN estimate_minutes IS NOT NULL THEN 1 ELSE 0 END), 0)
        AS estimated_task_count,
    COALESCE(SUM(CASE WHEN status = 'todo' THEN 1 ELSE 0 END), 0) AS todo_count,
    COALESCE(SUM(CASE WHEN status = 'in_progress' THEN 1 ELSE 0 END), 0)
        AS in_progress_count,
    COALESCE(SUM(CASE WHEN status = 'blocked' THEN 1 ELSE 0 END), 0) AS blocked_count,
    COALESCE(SUM(CASE WHEN status = 'review' THEN 1 ELSE 0 END), 0) AS review_count
FROM tasks
WHERE team_id = ?
  AND archived_at IS NULL
  AND status NOT IN ('done', 'cancelled')
GROUP BY assignee_id
ORDER BY assignee_id ASC;
