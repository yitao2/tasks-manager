from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"
QUERIES = Path(__file__).parents[1] / "queries"


def read_query(name):
    return (QUERIES / name).read_text(encoding="utf-8")


class AdminAccountProfileUpdateQueryTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        for migration in sorted(MIGRATIONS.glob("*.sql")):
            self.db.executescript(migration.read_text(encoding="utf-8"))

        self._insert_user(1, "root-admin", "active", "admin@example.test")
        self._insert_user(2, "target-user", "active", "target@example.test")
        self._insert_user(3, "disabled-user", "disabled", None)
        self._insert_user(4, "archived-user", "archived", None)
        self._insert_user(5, "plain-user", "active", None)
        self.db.execute(
            """
            INSERT INTO user_roles (
                id, user_id, role_id, scope_type, scope_id, granted_by, created_at
            )
            SELECT 1, 1, roles.id, 'global', NULL, 1, 100
            FROM roles WHERE role_key='system_admin'
            """
        )
        self.db.commit()

    def tearDown(self):
        self.db.close()

    def _insert_user(self, user_id, username, status, email):
        self.db.execute(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, email, password_hash,
                status, force_password_reset, auth_version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, 'test-hash', ?, 0, 0, 100, 100)
            """,
            (user_id, username, username, username, email, status),
        )

    def _update(
        self,
        actor_id,
        target_id,
        display_name=None,
        email=None,
        update_email=False,
        now=200,
    ):
        update_display_name = display_name is not None
        updated = self.db.execute(
            read_query("auth_admin_account_profile_update.sql"),
            (
                "1" if update_display_name else "0",
                display_name or "",
                "1" if update_email else "0",
                email if update_email and email is None else (email or ""),
                now,
                target_id,
                actor_id,
            ),
        ).rowcount
        audited = self.db.execute(
            read_query("auth_admin_account_profile_update_audit.sql"),
            (
                actor_id,
                target_id,
                now,
                "1" if update_display_name else "0",
                "1" if update_email else "0",
            ),
        ).rowcount
        return updated, audited

    def test_system_admin_can_update_profile_and_append_audit_without_pii(self):
        with self.db:
            self.assertEqual(
                self._update(1, 2, display_name="目标用户已更新", email="new-target@example.test", update_email=True),
                (1, 1),
            )
        self.assertEqual(
            self.db.execute(
                "SELECT display_name, email, status, auth_version FROM users WHERE id=2"
            ).fetchone(),
            ("目标用户已更新", "new-target@example.test", "active", 0),
        )
        audit = self.db.execute(
            """
            SELECT actor_id, action, target_type, target_id, metadata_json
            FROM audit_logs WHERE action='account.updated'
            """
        ).fetchone()
        self.assertEqual(
            audit,
            (
                1,
                "account.updated",
                "user",
                2,
                '{"requested_fields":{"display_name":1,"email":1}}',
            ),
        )

    def test_disabled_target_can_be_updated_but_archived_target_cannot(self):
        with self.db:
            self.assertEqual(
                self._update(1, 3, display_name="已禁用用户更新"),
                (1, 1),
            )
            self.assertEqual(
                self._update(1, 4, display_name="不应修改归档账号"),
                (0, 0),
            )
        self.assertEqual(
            self.db.execute(
                "SELECT display_name, status FROM users WHERE id=3"
            ).fetchone(),
            ("已禁用用户更新", "disabled"),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT display_name, status FROM users WHERE id=4"
            ).fetchone(),
            ("archived-user", "archived"),
        )

    def test_non_admin_without_explicit_global_permission_is_denied(self):
        with self.db:
            self.assertEqual(
                self._update(5, 2, display_name="越权更新", email="attacker@example.test", update_email=True),
                (0, 0),
            )
        self.assertEqual(
            self.db.execute(
                "SELECT display_name, email FROM users WHERE id=2"
            ).fetchone(),
            ("target-user", "target@example.test"),
        )

    def test_invalid_profile_values_and_no_op_do_not_write_audit(self):
        with self.db:
            self.assertEqual(self._update(1, 2, display_name="   ", email="bad@example.test", update_email=True), (0, 0))
            self.assertEqual(
                self._update(1, 2, display_name="target-user"),
                (0, 0),
            )
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action='account.updated'"
            ).fetchone()[0],
            0,
        )

    def test_missing_email_preserves_value_and_explicit_null_or_empty_email_clears_it(self):
        with self.db:
            self.assertEqual(
                self._update(1, 2, display_name="只修改名称"),
                (1, 1),
            )
        self.assertEqual(
            self.db.execute("SELECT email FROM users WHERE id=2").fetchone()[0],
            "target@example.test",
        )

        # Worker 的 clear-email 表单将显式清除值绑定为 SQL NULL，而不是空字符串。
        with self.db:
            self.assertEqual(
                self._update(1, 2, email=None, update_email=True),
                (1, 1),
            )
        self.assertIsNone(
            self.db.execute("SELECT email FROM users WHERE id=2").fetchone()[0]
        )

        # 空字符串也是被支持的显式清除表示，不应被当成缺省字段。
        self.db.execute("UPDATE users SET email='target@example.test' WHERE id=2")
        self.db.commit()
        with self.db:
            self.assertEqual(
                self._update(1, 2, email="", update_email=True),
                (1, 1),
            )
        self.assertIsNone(
            self.db.execute("SELECT email FROM users WHERE id=2").fetchone()[0]
        )

    def test_duplicate_email_conflict_is_atomic(self):
        with self.assertRaises(sqlite3.IntegrityError):
            with self.db:
                self._update(1, 2, display_name="冲突更新", email="admin@example.test", update_email=True)
        self.assertEqual(
            self.db.execute(
                "SELECT display_name, email FROM users WHERE id=2"
            ).fetchone(),
            ("target-user", "target@example.test"),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action='account.updated'"
            ).fetchone()[0],
            0,
        )

    def test_audit_failure_rolls_back_profile_update(self):
        self.db.execute(
            """
            CREATE TRIGGER reject_account_update_audit
            BEFORE INSERT ON audit_logs
            WHEN NEW.action='account.updated'
            BEGIN
                SELECT RAISE(ABORT, 'account update audit unavailable');
            END
            """
        )
        self.db.commit()
        with self.assertRaises(sqlite3.IntegrityError):
            with self.db:
                self._update(1, 2, display_name="审计失败不应保存", email="new@example.test", update_email=True)
        self.assertEqual(
            self.db.execute(
                "SELECT display_name, email FROM users WHERE id=2"
            ).fetchone(),
            ("target-user", "target@example.test"),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action='account.updated'"
            ).fetchone()[0],
            0,
        )


if __name__ == "__main__":
    unittest.main()
