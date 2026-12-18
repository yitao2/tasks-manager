-- 仅将当前认证用户的未读通知标记为已读。
UPDATE notifications
SET read_at = ?1
WHERE recipient_id = ?2
  AND read_at IS NULL;
