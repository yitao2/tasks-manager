-- 未读数量始终按服务端认证得到的 recipient_id 过滤。
SELECT COUNT(*) AS unread_count
FROM notifications
WHERE recipient_id = ?1
  AND read_at IS NULL;
