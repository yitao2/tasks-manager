from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"

EXPECTED_PERMISSIONS = {
    "user:disable:all": (31, "global"),
    "user:reset_password:all": (32, "global"),
    "user:update:team": (33, "team"),
    "user:disable:team": (34, "team"),
    "user:reset_password:team": (35, "team"),
    "user:update:all": (36, "global"),
}


class AccountLifecyclePermissionMigrationTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        for migration in sorted(MIGRATIONS.glob("*.sql")):
            self.db.executescript(migration.read_text(encoding="utf-8"))

    def tearDown(self):
        self.db.close()

    def test_permission_catalog_has_stable_ids_scope_and_non_delegable_policy(self):
        rows = self.db.execute(
            """
            SELECT id, permission_key, scope_type, delegable
            FROM permissions
            WHERE permission_key IN (
                'user:disable:all',
                'user:reset_password:all',
                'user:update:team',
                'user:disable:team',
                'user:reset_password:team',
                'user:update:all'
            )
            ORDER BY id
            """
        ).fetchall()
        expected = [
            (permission_id, permission_key, scope_type, 0)
            for permission_key, (permission_id, scope_type) in EXPECTED_PERMISSIONS.items()
        ]
        self.assertEqual(rows, expected)
        self.assertEqual(len({row[0] for row in rows}), 6)

    def test_only_system_admin_receives_global_account_lifecycle_permissions(self):
        rows = self.db.execute(
            """
            SELECT roles.role_key, permissions.permission_key
            FROM role_permissions
            JOIN roles ON roles.id = role_permissions.role_id
            JOIN permissions ON permissions.id = role_permissions.permission_id
            WHERE permissions.permission_key IN (
                'user:disable:all',
                'user:reset_password:all',
                'user:update:all'
            )
            ORDER BY roles.role_key, permissions.permission_key
            """
        ).fetchall()
        self.assertEqual(
            rows,
            [
                ("system_admin", "user:disable:all"),
                ("system_admin", "user:reset_password:all"),
                ("system_admin", "user:update:all"),
            ],
        )

    def test_team_scoped_permissions_are_not_granted_to_any_role_by_default(self):
        rows = self.db.execute(
            """
            SELECT roles.role_key, permissions.permission_key
            FROM role_permissions
            JOIN roles ON roles.id = role_permissions.role_id
            JOIN permissions ON permissions.id = role_permissions.permission_id
            WHERE permissions.permission_key IN (
                'user:update:team',
                'user:disable:team',
                'user:reset_password:team'
            )
            ORDER BY roles.role_key, permissions.permission_key
            """
        ).fetchall()
        self.assertEqual(rows, [])

    def test_employee_does_not_inherit_admin_account_lifecycle_permissions(self):
        rows = self.db.execute(
            """
            SELECT permissions.permission_key
            FROM role_permissions
            JOIN roles ON roles.id = role_permissions.role_id
            JOIN permissions ON permissions.id = role_permissions.permission_id
            WHERE roles.role_key = 'employee'
              AND permissions.permission_key IN (
                  'user:disable:all',
                  'user:reset_password:all',
                  'user:update:team',
                  'user:disable:team',
                  'user:reset_password:team',
                  'user:update:all'
              )
            """
        ).fetchall()
        self.assertEqual(rows, [])


if __name__ == "__main__":
    unittest.main()
