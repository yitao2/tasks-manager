-- Unread count is always scoped to the authenticated recipient.
SELECT COUNT(*) AS unread_count
FROM notifications
WHERE recipient_id = ?
  AND read_at IS NULL;
