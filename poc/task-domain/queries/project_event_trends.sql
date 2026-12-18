-- Count project creation and completion events in a UTC half-open time window.
-- The caller must pass a team_id already authorized for the current actor.
-- Keep both team_id and project_id predicates in SQL; never filter scope in application memory.
SELECT
    e.event_type,
    COUNT(*) AS event_count
FROM task_events AS e
INNER JOIN tasks AS t ON t.id = e.task_id
WHERE t.team_id = ?
  AND t.project_id = ?
  AND t.archived_at IS NULL
  AND e.created_at >= ?
  AND e.created_at < ?
  AND e.event_type IN (
      'task.created',
      'task.completed_first',
      'task.completed_again'
  )
GROUP BY e.event_type
ORDER BY e.event_type ASC;
