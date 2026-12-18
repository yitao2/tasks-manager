-- Task detail read model. The caller must authorize both task_id and team_id first.
-- Archived tasks remain readable by authorized actors for historical inspection.
SELECT
    id,
    task_no,
    title,
    description,
    team_id,
    project_id,
    creator_id,
    assignee_id,
    source,
    status,
    priority,
    progress,
    start_date,
    due_date,
    original_due_date,
    estimate_minutes,
    requires_review,
    started_at,
    completed_at,
    version,
    created_at,
    updated_at,
    archived_at
FROM tasks
WHERE id = ?
  AND team_id = ?;
