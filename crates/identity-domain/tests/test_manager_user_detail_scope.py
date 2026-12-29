from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"
QUERIES = Path(__file__).parents[1] / "queries"


class ManagerUserDetailScopeTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        for migration in sorted(MIGRATIONS.glob("*.sql")):
            self.db.executescript(migration.read_text(encoding="utf-8"))

        self.db.executemany(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, manager_id, auth_version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, 'test-only-hash', 'active', 0, ?, 0, 100, 100)
            """,
            [
                (1, "team-manager", "team-manager", "团队经理", None),
                (2, "direct-report", "direct-report", "直属下级", 1),
                (3, "other-manager", "other-manager", "其他上级", None),
            ],
        )
        self.db.execute(
            """
            INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at)
            VALUES (10, 'team-a', '团队 A', 1, 100, 100)
            """
        )
        self.db.executemany(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (10, ?, 100)",
            [(1,), (2,)],
        )
        self.db.execute(
            """
            INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at)
            SELECT 1, id, 'team', 10, 1, 100
            FROM roles WHERE role_key = 'team_manager'
            """
        )
        self.db.commit()

    def tearDown(self):
        self.db.close()

    def is_authorized(self, actor_id=1, target_id=2, team_id=10):
        query = (QUERIES / "manager_user_detail_scope.sql").read_text(encoding="utf-8")
        return self.db.execute(query, (actor_id, target_id, team_id)).fetchone() is not None

    def test_active_direct_report_in_active_team_is_authorized(self):
        self.assertTrue(self.is_authorized())

    def test_non_direct_report_is_not_authorized(self):
        self.db.execute("UPDATE users SET manager_id = 3 WHERE id = 2")
        self.assertFalse(self.is_authorized())

    def test_disabled_target_is_not_authorized(self):
        self.db.execute("UPDATE users SET status = 'disabled' WHERE id = 2")
        self.assertFalse(self.is_authorized())

    def test_target_membership_removal_is_not_authorized(self):
        self.db.execute(
            """
            UPDATE team_members
            SET status = 'inactive', left_at = 200, left_by = 1
            WHERE team_id = 10 AND user_id = 2
            """
        )
        self.assertFalse(self.is_authorized())

    def test_actor_membership_removal_is_not_authorized(self):
        self.db.execute(
            """
            UPDATE team_members
            SET status = 'inactive', left_at = 200, left_by = 1
            WHERE team_id = 10 AND user_id = 1
            """
        )
        self.assertFalse(self.is_authorized())

    def test_actor_account_disable_is_not_authorized(self):
        self.db.execute("UPDATE users SET status = 'disabled' WHERE id = 1")
        self.assertFalse(self.is_authorized())

    def test_revoked_team_read_permission_is_not_authorized(self):
        self.db.execute(
            """
            UPDATE user_roles
            SET revoked_at = 200, revoked_by = 1
            WHERE user_id = 1
              AND scope_type = 'team'
              AND scope_id = 10
            """
        )
        self.assertFalse(self.is_authorized())

    def test_archived_team_is_not_authorized(self):
        self.db.execute(
            """
            UPDATE teams
            SET status = 'archived', archived_by = 1, updated_at = 200, version = version + 1
            WHERE id = 10
            """
        )
        self.assertFalse(self.is_authorized())

    def test_direct_report_relationship_does_not_cross_team_scope(self):
        self.db.execute(
            """
            INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at)
            VALUES (20, 'team-b', '团队 B', 1, 100, 100)
            """
        )
        self.db.executemany(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (20, ?, 100)",
            [(1,), (2,)],
        )

        self.assertTrue(self.is_authorized(team_id=10))
        self.assertFalse(
            self.is_authorized(team_id=20),
            "manager_id and membership alone must not replace an explicit Team Scope role",
        )

if __name__ == "__main__":
    unittest.main()
