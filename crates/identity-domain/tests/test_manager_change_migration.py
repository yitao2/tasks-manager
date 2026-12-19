from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"


class ManagerChangeMigrationTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        for migration in ("0001_identity.sql", "0002_organization_rbac.sql", "0009_manager_change_events.sql"):
            self.db.executescript((MIGRATIONS / migration).read_text(encoding="utf-8"))
        self.db.executemany(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, manager_id, auth_version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, 'test-hash', ?, 0, ?, 0, 100, 100)
            """,
            [
                (1, "root", "root", "总经理", "active", None),
                (2, "manager", "manager", "经理", "active", 1),
                (3, "supervisor", "supervisor", "主管", "active", 2),
                (4, "leader", "leader", "组长", "active", 3),
                (5, "member", "member", "成员", "active", 1),
                (6, "disabled", "disabled", "已禁用", "disabled", None),
            ],
        )
        self.db.commit()

    def tearDown(self):
        self.db.close()

    def test_valid_manager_change_is_accepted(self):
        self.db.execute("UPDATE users SET manager_id=2 WHERE id=5")
        self.assertEqual(
            self.db.execute("SELECT manager_id FROM users WHERE id=5").fetchone(),
            (2,),
        )

    def test_manager_change_rejects_self_and_descendant_cycles(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("UPDATE users SET manager_id=2 WHERE id=2")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("UPDATE users SET manager_id=4 WHERE id=2")

    def test_manager_must_remain_an_active_user(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("UPDATE users SET manager_id=6 WHERE id=4")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                """
                INSERT INTO users (
                    username, username_normalized, display_name, password_hash,
                    status, force_password_reset, manager_id, auth_version, created_at, updated_at
                ) VALUES ('new-user', 'new-user', '新用户', 'test-hash',
                          'pending', 1, 6, 0, 100, 100)
                """
            )

    def test_manager_update_and_audit_insert_are_atomic(self):
        with self.db:
            self.db.execute(
                "UPDATE users SET manager_id=2, updated_at=200 WHERE id=5 AND manager_id=1"
            )
            self.db.execute(
                """
                INSERT INTO manager_change_events (
                    actor_id, user_id, old_manager_id, new_manager_id, reason, created_at
                )
                SELECT 1, 5, 1, 2, '调整汇报关系', 200 WHERE changes() = 1
                """
            )
        self.assertEqual(
            self.db.execute("SELECT manager_id FROM users WHERE id=5").fetchone(),
            (2,),
        )
        self.assertEqual(
            self.db.execute("SELECT COUNT(*) FROM manager_change_events").fetchone(),
            (1,),
        )

    def test_cycle_failure_rolls_back_manager_update_and_audit(self):
        with self.assertRaises(sqlite3.IntegrityError):
            with self.db:
                self.db.execute(
                    "UPDATE users SET manager_id=4, updated_at=200 WHERE id=2 AND manager_id=1"
                )
                self.db.execute(
                    """
                    INSERT INTO manager_change_events (
                        actor_id, user_id, old_manager_id, new_manager_id, created_at
                    )
                    SELECT 1, 2, 1, 4, 200 WHERE changes() = 1
                    """
                )
        self.assertEqual(
            self.db.execute("SELECT manager_id FROM users WHERE id=2").fetchone(),
            (1,),
        )
        self.assertEqual(
            self.db.execute("SELECT COUNT(*) FROM manager_change_events").fetchone(),
            (0,),
        )

    def test_manager_change_audit_is_append_only(self):
        self.db.execute(
            """
            INSERT INTO manager_change_events (
                actor_id, user_id, old_manager_id, new_manager_id, reason, created_at
            ) VALUES (1, 5, 1, 2, '调整汇报关系', 200)
            """
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("UPDATE manager_change_events SET reason='篡改' WHERE id=1")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("DELETE FROM manager_change_events WHERE id=1")


if __name__ == "__main__":
    unittest.main()
