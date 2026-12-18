from pathlib import Path
import sqlite3
import unittest


MIGRATION = Path(__file__).parents[2] / "task-worker" / "migrations" / "0001_identity.sql"


class IdentityMigrationTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        self.db.executescript(MIGRATION.read_text(encoding="utf-8"))

    def tearDown(self):
        self.db.close()

    def insert_user(self, user_id, username, normalized, **overrides):
        values = {
            "id": user_id,
            "username": username,
            "username_normalized": normalized,
            "display_name": username,
            "password_hash": "test-only-hash",
            "status": "pending",
            "force_password_reset": 1,
            "auth_version": 0,
            "created_at": 100,
            "updated_at": 100,
        }
        values.update(overrides)
        columns = ", ".join(values)
        placeholders = ", ".join("?" for _ in values)
        self.db.execute(
            f"INSERT INTO users ({columns}) VALUES ({placeholders})",
            tuple(values.values()),
        )

    def test_username_normalization_is_unique(self):
        self.insert_user(1, "Alice", "alice")
        with self.assertRaises(sqlite3.IntegrityError):
            self.insert_user(2, "alice", "alice")

    def test_username_and_password_hash_must_not_be_empty(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.insert_user(1, "  ", "empty-user")
        with self.assertRaises(sqlite3.IntegrityError):
            self.insert_user(2, "No Hash", "no-hash", password_hash="  ")

    def test_email_is_unique_when_present_and_optional(self):
        self.insert_user(1, "Alice", "alice", email="alice@example.test")
        self.insert_user(2, "Bob", "bob")
        with self.assertRaises(sqlite3.IntegrityError):
            self.insert_user(3, "Other Alice", "other-alice", email="alice@example.test")

    def test_user_lifecycle_and_manager_constraints(self):
        self.insert_user(1, "Alice", "alice")
        self.insert_user(2, "Bob", "bob", manager_id=1, created_by=1)
        with self.assertRaises(sqlite3.IntegrityError):
            self.insert_user(3, "Self", "self", manager_id=3)
        with self.assertRaises(sqlite3.IntegrityError):
            self.insert_user(4, "Invalid", "invalid", status="super_admin")

    def test_session_token_hash_is_unique_and_exactly_32_bytes(self):
        self.insert_user(1, "Alice", "alice", status="active", force_password_reset=0)
        self.db.execute(
            """
            INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at)
            VALUES (1, ?, 0, 10000, 100)
            """,
            (bytes([7]) * 32,),
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                """
                INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at)
                VALUES (1, ?, 0, 10000, 101)
                """,
                (bytes([7]) * 32,),
            )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                """
                INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at)
                VALUES (1, ?, 0, 10000, 102)
                """,
                (b"short",),
            )

    def test_single_session_revocation_is_user_scoped_and_idempotent(self):
        self.insert_user(1, "Alice", "alice", status="active", force_password_reset=0)
        self.insert_user(2, "Bob", "bob", status="active", force_password_reset=0)
        self.db.executemany(
            """
            INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at)
            VALUES (?, ?, 0, 10000, 100)
            """,
            [(1, bytes([1]) * 32), (2, bytes([2]) * 32)],
        )
        sql = """
            UPDATE sessions SET revoked_at = ?
            WHERE user_id = ? AND id = ? AND revoked_at IS NULL AND expires_at > ?
        """
        self.assertEqual(self.db.execute(sql, (200, 1, 1, 200)).rowcount, 1)
        self.assertEqual(self.db.execute(sql, (300, 1, 1, 300)).rowcount, 0)
        self.assertEqual(
            self.db.execute("SELECT revoked_at FROM sessions WHERE user_id=1").fetchone()[0],
            200,
        )
        self.assertIsNone(
            self.db.execute("SELECT revoked_at FROM sessions WHERE user_id=2").fetchone()[0]
        )

    def test_revoke_all_active_sessions_preserves_other_users_and_expired_sessions(self):
        self.insert_user(1, "Alice", "alice", status="active", force_password_reset=0)
        self.insert_user(2, "Bob", "bob", status="active", force_password_reset=0)
        self.db.executemany(
            """
            INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at)
            VALUES (?, ?, 0, ?, 100)
            """,
            [
                (1, bytes([1]) * 32, 10000),
                (1, bytes([2]) * 32, 10000),
                (1, bytes([3]) * 32, 100),
                (2, bytes([4]) * 32, 10000),
            ],
        )
        changed = self.db.execute(
            """
            UPDATE sessions SET revoked_at = ?
            WHERE user_id = ? AND revoked_at IS NULL AND expires_at > ?
            """,
            (200, 1, 200),
        ).rowcount
        self.assertEqual(changed, 2)
        rows = self.db.execute(
            "SELECT user_id, expires_at, revoked_at FROM sessions ORDER BY id"
        ).fetchall()
        self.assertEqual(rows, [(1, 10000, 200), (1, 10000, 200), (1, 100, None), (2, 10000, None)])

    def test_session_revocation_and_audit_log_commit_or_rollback_together(self):
        self.insert_user(1, "Alice", "alice", status="active", force_password_reset=0)
        self.db.execute(
            """
            INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at)
            VALUES (1, ?, 0, 10000, 100)
            """,
            (bytes([8]) * 32,),
        )
        self.db.commit()

        self.db.execute("BEGIN")
        self.db.execute(
            """
            UPDATE sessions SET revoked_at = 200
            WHERE user_id = 1 AND id = 1 AND revoked_at IS NULL AND expires_at > 200
            """
        )
        self.db.execute(
            """
            INSERT INTO audit_logs (
                actor_id, action, target_type, target_id, summary, metadata_json, created_at
            )
            SELECT 1, 'session.revoked', 'session', 1, '用户主动登出',
                json_object('session_id', 1), 200
            WHERE changes() = 1
            """
        )
        self.db.commit()
        self.assertEqual(
            self.db.execute("SELECT revoked_at FROM sessions WHERE id=1").fetchone()[0],
            200,
        )
        self.assertEqual(
            self.db.execute("SELECT count(*) FROM audit_logs WHERE action='session.revoked'").fetchone()[0],
            1,
        )

        self.db.execute(
            """
            CREATE TRIGGER reject_session_audit
            BEFORE INSERT ON audit_logs
            WHEN NEW.action = 'session.revoked'
            BEGIN
                SELECT RAISE(ABORT, 'forced audit failure');
            END;
            """
        )
        self.db.execute(
            """
            INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at)
            VALUES (1, ?, 0, 10000, 101)
            """,
            (bytes([9]) * 32,),
        )
        self.db.commit()
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("BEGIN")
            self.db.execute(
                """
                UPDATE sessions SET revoked_at = 300
                WHERE user_id = 1 AND id = 2 AND revoked_at IS NULL AND expires_at > 300
                """
            )
            self.db.execute(
                """
                INSERT INTO audit_logs (
                    actor_id, action, target_type, target_id, summary, metadata_json, created_at
                )
                SELECT 1, 'session.revoked', 'session', 2, '用户主动登出',
                    json_object('session_id', 2), 300
                WHERE changes() = 1
                """
            )
        self.db.rollback()
        self.assertIsNone(
            self.db.execute("SELECT revoked_at FROM sessions WHERE id=2").fetchone()[0]
        )
        self.assertEqual(
            self.db.execute("SELECT count(*) FROM audit_logs WHERE action='session.revoked'").fetchone()[0],
            1,
        )

    def test_audit_log_requires_valid_actor_target_and_json_metadata(self):
        self.insert_user(1, "Alice", "alice", status="active", force_password_reset=0)
        self.db.execute(
            """
            INSERT INTO audit_logs (
                actor_id, action, target_type, target_id, summary, metadata_json, created_at
            ) VALUES (1, 'account.created', 'user', 2, '创建成员账号', '{"team_id":10}', 200)
            """
        )
        row = self.db.execute(
            "SELECT actor_id, action, target_type, target_id, metadata_json FROM audit_logs"
        ).fetchone()
        self.assertEqual(row, (1, "account.created", "user", 2, '{"team_id":10}'))

        invalid_statements = [
            """
            INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, created_at)
            VALUES (999, 'account.created', 'user', 3, 'bad actor', 201)
            """,
            """
            INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, created_at)
            VALUES (1, 'unknown.action', 'user', 3, 'bad action', 201)
            """,
            """
            INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, created_at)
            VALUES (1, 'account.created', 'unknown', 3, 'bad target', 201)
            """,
            """
            INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at)
            VALUES (1, 'account.created', 'user', 3, 'bad json', '{invalid}', 201)
            """,
        ]
        for statement in invalid_statements:
            with self.assertRaises(sqlite3.IntegrityError):
                self.db.execute(statement)

    def test_session_snapshot_query_reads_session_and_user_auth_state_together(self):
        self.insert_user(
            1,
            "Alice",
            "alice",
            status="active",
            force_password_reset=0,
            auth_version=3,
        )
        self.db.execute(
            """
            INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at)
            VALUES (1, ?, 3, 10000, 100)
            """,
            (bytes([9]) * 32,),
        )
        row = self.db.execute(
            """
            SELECT
                s.id, s.user_id, s.token_hash, s.auth_version, s.expires_at,
                s.revoked_at, s.created_at, s.last_seen_at,
                u.status, u.auth_version, u.force_password_reset
            FROM sessions AS s
            INNER JOIN users AS u ON u.id = s.user_id
            WHERE s.token_hash = ?
            LIMIT 1
            """,
            (bytes([9]) * 32,),
        ).fetchone()
        self.assertEqual(row[0:2], (1, 1))
        self.assertEqual(row[3:5], (3, 10000))
        self.assertEqual(row[8:11], ("active", 3, 0))

        self.db.execute("UPDATE users SET auth_version = auth_version + 1 WHERE id = 1")
        changed = self.db.execute(
            """
            SELECT s.auth_version, u.auth_version
            FROM sessions AS s
            INNER JOIN users AS u ON u.id = s.user_id
            WHERE s.token_hash = ?
            """,
            (bytes([9]) * 32,),
        ).fetchone()
        self.assertEqual(changed, (3, 4))


if __name__ == "__main__":
    unittest.main()
