-- Idempotent ownership-checked read transition.
-- Zero changed rows means already read or not owned; do not reveal which.
UPDATE notifications
SET read_at = ?
WHERE id = ?
  AND recipient_id = ?
  AND read_at IS NULL;
