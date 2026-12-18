-- Load the task samples required by calculate_project_progress.
-- The caller must pass a team_id already authorized for the current actor.
-- project_id and team_id are both mandatory scope predicates; never query by project_id alone.
SELECT
    status,
    progress,
    estimate_minutes,
    CASE WHEN archived_at IS NULL THEN 0 ELSE 1 END AS is_archived
FROM tasks
WHERE team_id = ?
  AND project_id = ?
ORDER BY id ASC;
