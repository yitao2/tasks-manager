-- Pending accounts may receive their preassigned team membership in the same
-- atomic account-creation batch. Session authentication still restricts pending
-- users to ChangePassword purpose until the initial password is changed.
-- Rejoining an existing inactive membership continues to require an active user.

DROP TRIGGER IF EXISTS team_members_require_active_resource_and_user;

CREATE TRIGGER team_members_require_active_resource_and_user
BEFORE INSERT ON team_members
WHEN NEW.status = 'active'
BEGIN
    SELECT CASE
        WHEN NOT EXISTS (
            SELECT 1 FROM users
            WHERE id = NEW.user_id AND status IN ('active', 'pending')
        )
        THEN RAISE(ABORT, 'active team membership requires active or pending user')
    END;
    SELECT CASE
        WHEN NOT EXISTS (
            SELECT 1 FROM teams WHERE id = NEW.team_id AND status = 'active'
        )
        THEN RAISE(ABORT, 'active team membership requires active team')
    END;
END;
