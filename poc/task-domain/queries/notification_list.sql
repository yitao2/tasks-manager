-- Notifications visible only to the authenticated recipient.
-- recipient_id must come from the authenticated server context.
SELECT
    id,
    actor_id,
    task_id,
    event_id,
    notification_type,
    read_at,
    created_at
FROM notifications
WHERE recipient_id = ?
  AND (
      ? IS NULL
      OR created_at < ?
      OR (created_at = ? AND id < ?)
  )
ORDER BY created_at DESC, id DESC
LIMIT ?;
