from pathlib import Path
import sqlite3
import unittest


ROOT = Path(__file__).parents[2]
MIGRATIONS = ROOT / "task-worker" / "migrations"
QUERIES = ROOT / "queries"


class AccountStatusPermissionQueryTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.row_factory = sqlite3.Row
        self.db.execute("PRAGMA foreign_keys = ON")
        for migration in sorted(MIGRATIONS.glob("*.sql")):
            self.db.executescript(migration.read_text(encoding="utf-8"))

        self.db.executemany(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, auth_version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, 'test-hash', 'active', 0, 0, 100, 100)
            """,
            [
                (1, "admin", "admin", "系统管理员"),
                (2, "member", "member", "普通成员"),
            ],
        )
        self.system_admin_role_id = self.db.execute(
            "SELECT id FROM roles WHERE role_key = 'system_admin'"
        ).fetchone()[0]
        self.user_disable_permission_id = self.db.execute(
            "SELECT id FROM permissions WHERE permission_key = 'user:disable:all'"
        ).fetchone()[0]
        self.db.execute(
            """
            INSERT INTO user_roles (
                user_id, role_id, scope_type, scope_id, granted_by, created_at
            ) VALUES (1, ?, 'global', NULL, 1, 100)
            """,
            (self.system_admin_role_id,),
        )
        self.db.commit()
        self.context_sql = (QUERIES / "account_status_context.sql").read_text(encoding="utf-8")
        self.update_sql = (QUERIES / "account_status_change_update.sql").read_text(encoding="utf-8")

    def tearDown(self):
        self.db.close()

    def revoke_disable_permission(self):
        self.db.execute(
            "DELETE FROM role_permissions WHERE role_id = ? AND permission_id = ?",
            (self.system_admin_role_id, self.user_disable_permission_id),
        )

    def grant_disable_permission(self):
        self.db.execute(
            "INSERT OR IGNORE INTO role_permissions (role_id, permission_id, created_at) VALUES (?, ?, 0)",
            (self.system_admin_role_id, self.user_disable_permission_id),
        )

    def test_status_context_requires_explicit_disable_permission(self):
        self.revoke_disable_permission()
        row = self.db.execute(self.context_sql, ("2", "1")).fetchone()
        self.assertEqual(row["actor_is_system_admin"], 0,
                         "Legacy system:admin alone must not authorize account disabling.")

        self.grant_disable_permission()
        row = self.db.execute(self.context_sql, ("2", "1")).fetchone()
        self.assertEqual(row["actor_is_system_admin"], 1)

    def test_atomic_status_update_requires_explicit_disable_permission(self):
        self.revoke_disable_permission()
        parameters = (
            "disabled", "1", "200", "2", "active", "0", "1", "disabled", "active",
        )
        result = self.db.execute(self.update_sql, parameters)
        self.assertEqual(result.rowcount, 0)
        self.assertEqual(
            tuple(self.db.execute("SELECT status, auth_version FROM users WHERE id = 2").fetchone()),
            ("active", 0),
        )

        self.grant_disable_permission()
        result = self.db.execute(self.update_sql, parameters)
        self.assertEqual(result.rowcount, 1)
        self.assertEqual(
            tuple(self.db.execute("SELECT status, auth_version FROM users WHERE id = 2").fetchone()),
            ("disabled", 1),
        )

    def test_atomic_status_update_rechecks_actor_active(self):
        self.db.execute("UPDATE users SET status = 'disabled' WHERE id = 1")
        parameters = (
            "disabled", "1", "200", "2", "active", "0", "1", "disabled", "active",
        )
        result = self.db.execute(self.update_sql, parameters)
        self.assertEqual(result.rowcount, 0)
        self.assertEqual(
            tuple(self.db.execute("SELECT status, auth_version FROM users WHERE id = 2").fetchone()),
            ("active", 0),
        )

    def test_last_active_system_admin_protection_remains_enforced(self):
        self.db.execute(
            "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) "
            "VALUES (2, ?, 'global', NULL, 1, 100)",
            (self.system_admin_role_id,),
        )
        self.db.execute("UPDATE users SET status = 'active' WHERE id = 1")
        parameters = (
            "disabled", "1", "200", "2", "active", "0", "1", "disabled", "active",
        )
        result = self.db.execute(self.update_sql, parameters)
        self.assertEqual(result.rowcount, 0)
        self.assertEqual(
            tuple(self.db.execute("SELECT status, auth_version FROM users WHERE id = 2").fetchone()),
            ("active", 0),
        )


if __name__ == "__main__":
    unittest.main()
