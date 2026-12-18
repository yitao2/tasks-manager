INSERT INTO notifications (
    recipient_id,
    actor_id,
    task_id,
    event_id,
    notification_type,
    read_at,
    created_at
)
SELECT
    recipient_id,
    actor_id,
    task_id,
    event_id,
    notification_type,
    NULL,
    created_at
FROM (
    SELECT
        t.creator_id AS recipient_id,
        e.actor_id,
        e.task_id,
        e.id AS event_id,
        CASE
            WHEN e.event_type = 'task.progress_updated' THEN 'task_progress_updated'
            WHEN e.event_type = 'task.blocked' THEN 'task_blocked'
            WHEN e.event_type = 'task.status_changed' THEN 'task_review_requested'
            WHEN e.event_type IN ('task.completed_first', 'task.completed_again') THEN 'task_completed'
            WHEN e.event_type = 'task.due_date_changed' THEN 'task_due_date_changed'
            WHEN e.event_type = 'task.reopened' THEN 'task_reopened'
        END AS notification_type,
        e.created_at
    FROM task_events e
    INNER JOIN tasks t ON t.id = e.task_id
    WHERE e.id = last_insert_rowid()
      AND changes() = 1
      AND (
          e.event_type IN (
              'task.progress_updated',
              'task.blocked',
              'task.completed_first',
              'task.completed_again',
              'task.due_date_changed',
              'task.reopened'
          )
          OR (
              e.event_type = 'task.status_changed'
              AND e.new_value = 'review'
              AND t.requires_review = 1
          )
      )

    UNION

    SELECT
        t.assignee_id AS recipient_id,
        e.actor_id,
        e.task_id,
        e.id AS event_id,
        CASE
            WHEN e.event_type = 'task.status_changed' THEN 'task_review_returned'
            WHEN e.event_type = 'task.due_date_changed' THEN 'task_due_date_changed'
            WHEN e.event_type = 'task.reopened' THEN 'task_reopened'
        END AS notification_type,
        e.created_at
    FROM task_events e
    INNER JOIN tasks t ON t.id = e.task_id
    WHERE e.id = last_insert_rowid()
      AND changes() = 1
      AND (
          (
              e.event_type = 'task.status_changed'
              AND e.old_value = 'review'
              AND e.new_value = 'in_progress'
          )
          OR e.event_type IN ('task.due_date_changed', 'task.reopened')
      )
) AS notification_recipients
INNER JOIN users recipient
    ON recipient.id = notification_recipients.recipient_id
   AND recipient.status = 'active'
WHERE notification_recipients.recipient_id != notification_recipients.actor_id;
