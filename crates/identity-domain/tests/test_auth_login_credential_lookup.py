from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"
QUERY = Path(__file__).parents[1] / "queries" / "auth_login_credential_lookup.sql"


class AuthLoginCredentialLookupTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        for migration in sorted(MIGRATIONS.glob("*.sql")):
            self.db.executescript(migration.read_text(encoding="utf-8"))

        self.db.executemany(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, auth_version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 100, 100)
            """,
            [
                (1, "staff-1", "staff-1", "Active", "active-hash", "active", 0, 7),
                (2, "staff-2", "staff-2", "Pending", "pending-hash", "pending", 1, 3),
                (3, "staff-3", "staff-3", "Disabled", "disabled-hash", "disabled", 0, 8),
                (4, "staff-4", "staff-4", "Archived", "archived-hash", "archived", 0, 9),
            ],
        )
        self.db.commit()
        self.query = QUERY.read_text(encoding="utf-8")

    def tearDown(self):
        self.db.close()

    def lookup(self, normalized_username):
        return self.db.execute(self.query, (normalized_username,)).fetchone()

    def test_active_and_pending_return_only_internal_credential_snapshot(self):
        self.assertEqual(
            self.lookup("staff-1"),
            (1, "staff-1", "active-hash", "active", 0, 7),
        )
        self.assertEqual(
            self.lookup("staff-2"),
            (2, "staff-2", "pending-hash", "pending", 1, 3),
        )

    def test_disabled_archived_and_unknown_accounts_have_identical_empty_result(self):
        self.assertIsNone(self.lookup("staff-3"))
        self.assertIsNone(self.lookup("staff-4"))
        self.assertIsNone(self.lookup("missing-user"))

    def test_query_requires_an_already_normalized_exact_username(self):
        self.assertIsNone(self.lookup(" STAFF-1 "))
        self.assertIsNone(self.lookup("STAFF-1"))
        self.assertIsNotNone(self.lookup("staff-1"))


if __name__ == "__main__":
    unittest.main()
