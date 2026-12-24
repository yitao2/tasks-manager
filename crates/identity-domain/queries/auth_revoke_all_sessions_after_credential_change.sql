-- Execute after the corresponding password audit statement in the same D1 batch.
-- changes() is 1 only when the immediately preceding audit insert succeeded.
UPDATE sessions
SET revoked_at = ?1
WHERE user_id = ?2
  AND revoked_at IS NULL
  AND changes() = 1;
