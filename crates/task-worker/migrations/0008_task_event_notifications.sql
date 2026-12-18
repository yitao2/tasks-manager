-- TaskEvent and its in-app notifications are one atomic database operation.
-- A notification failure aborts the TaskEvent insert and the enclosing D1 batch.

CREATE TRIGGER task_events_create_notifications
AFTER INSERT ON task_events
BEGIN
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
        notification_recipients.created_at
    FROM (
        SELECT
            t.creator_id AS recipient_id,
            NEW.actor_id AS actor_id,
            NEW.task_id AS task_id,
            NEW.id AS event_id,
            CASE
                WHEN NEW.event_type = 'task.progress_updated' THEN 'task_progress_updated'
                WHEN NEW.event_type = 'task.blocked' THEN 'task_blocked'
                WHEN NEW.event_type = 'task.status_changed' THEN 'task_review_requested'
                WHEN NEW.event_type IN ('task.completed_first', 'task.completed_again') THEN 'task_completed'
                WHEN NEW.event_type = 'task.due_date_changed' THEN 'task_due_date_changed'
                WHEN NEW.event_type = 'task.reopened' THEN 'task_reopened'
            END AS notification_type,
            NEW.created_at AS created_at
        FROM tasks t
        WHERE t.id = NEW.task_id
          AND (
              NEW.event_type IN (
                  'task.progress_updated',
                  'task.blocked',
                  'task.completed_first',
                  'task.completed_again',
                  'task.due_date_changed',
                  'task.reopened'
              )
              OR (
                  NEW.event_type = 'task.status_changed'
                  AND NEW.new_value = 'review'
                  AND t.requires_review = 1
              )
          )

        UNION

        SELECT
            t.assignee_id AS recipient_id,
            NEW.actor_id AS actor_id,
            NEW.task_id AS task_id,
            NEW.id AS event_id,
            CASE
                WHEN NEW.event_type = 'task.assigned' THEN 'task_assigned'
                WHEN NEW.event_type = 'task.status_changed' THEN 'task_review_returned'
                WHEN NEW.event_type = 'task.due_date_changed' THEN 'task_due_date_changed'
                WHEN NEW.event_type = 'task.reopened' THEN 'task_reopened'
            END AS notification_type,
            NEW.created_at AS created_at
        FROM tasks t
        WHERE t.id = NEW.task_id
          AND (
              NEW.event_type = 'task.assigned'
              OR (
                  NEW.event_type = 'task.status_changed'
                  AND NEW.old_value = 'review'
                  AND NEW.new_value = 'in_progress'
              )
              OR NEW.event_type IN ('task.due_date_changed', 'task.reopened')
          )
    ) AS notification_recipients
    INNER JOIN users recipient
        ON recipient.id = notification_recipients.recipient_id
       AND recipient.status = 'active'
    WHERE notification_recipients.recipient_id != notification_recipients.actor_id;
END;
