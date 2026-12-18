-- 幂等已读；不区分“已读”与“不属于当前用户”，避免泄露通知存在性。
UPDATE notifications
SET read_at = ?1
WHERE id = ?2
  AND recipient_id = ?3
  AND read_at IS NULL;
