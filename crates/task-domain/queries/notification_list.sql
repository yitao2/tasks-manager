-- 当前用户只能读取自己的通知；游标为 created_at/id 复合倒序游标。
SELECT
    id,
    actor_id,
    task_id,
    event_id,
    notification_type,
    read_at,
    created_at
FROM notifications
WHERE recipient_id = ?1
  AND (
      ?2 IS NULL
      OR created_at < ?3
      OR (created_at = ?4 AND id < ?5)
  )
ORDER BY created_at DESC, id DESC
LIMIT ?6;
