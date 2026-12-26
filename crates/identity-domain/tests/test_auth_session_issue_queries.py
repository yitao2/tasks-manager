from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"
QUERIES = Path(__file__).parents[1] / "queries"


def read_query(name):
    return (QUERIES / name).read_text(encoding="utf-8")


class AuthSessionIssueQueryTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        for migration in sorted(MIGRATIONS.glob("*.sql")):
            self.db.executescript(migration.read_text(encoding="utf-8"))

        self._insert_user(1, "active-user", "active", auth_version=4)
        self._insert_user(2, "pending-user", "pending", auth_version=2)
        self._insert_user(3, "disabled-user", "disabled", auth_version=1)
        self._insert_user(4, "archived-user", "archived", auth_version=1)
        self.db.commit()

    def tearDown(self):
        self.db.close()

    def _insert_user(self, user_id, username, status, auth_version):
        self.db.execute(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, auth_version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, 'test-encoded-hash', ?, ?, ?, 100, 100)
            """,
            (
                user_id,
                username,
                username,
                username,
                status,
                1 if status == "pending" else 0,
                auth_version,
            ),
        )

    def _issue_session(
        self,
        user_id,
        token_hash,
        expected_auth_version,
        created_at=200,
        expires_at=800,
        max_lifetime_ms=600,
    ):
        inserted = self.db.execute(
            read_query("auth_session_issue_insert.sql"),
            (
                token_hash,
                expires_at,
                created_at,
                user_id,
                expected_auth_version,
                max_lifetime_ms,
            ),
        ).rowcount
        audited = self.db.execute(
            read_query("auth_session_issue_audit.sql"),
            (
                user_id,
                token_hash,
                expected_auth_version,
                created_at,
                expires_at,
            ),
        ).rowcount
        return inserted, audited

    def test_active_and_pending_users_receive_hash_only_sessions_and_audit(self):
        cases = (
            (1, bytes([1]) * 32, 4, "active"),
            (2, bytes([2]) * 32, 2, "pending"),
        )
        for user_id, token_hash, version, status in cases:
            with self.db:
                self.assertEqual(
                    self._issue_session(user_id, token_hash, version),
                    (1, 1),
                )

            row = self.db.execute(
                """
                SELECT sessions.user_id, sessions.token_hash, sessions.auth_version,
                       sessions.expires_at, users.status
                FROM sessions
                JOIN users ON users.id = sessions.user_id
                WHERE sessions.token_hash = ?
                """,
                (token_hash,),
            ).fetchone()
            self.assertEqual(row, (user_id, token_hash, version, 800, status))

        audit_rows = self.db.execute(
            """
            SELECT actor_id, action, target_type
            FROM audit_logs
            WHERE action = 'session.created'
            ORDER BY target_id
            """
        ).fetchall()
        self.assertEqual(
            audit_rows,
            [
                (1, "session.created", "session"),
                (2, "session.created", "session"),
            ],
        )

    def test_disabled_archived_and_stale_version_users_cannot_receive_sessions(self):
        attempts = (
            (3, bytes([3]) * 32, 1),
            (4, bytes([4]) * 32, 1),
            (1, bytes([5]) * 32, 3),
        )
        for user_id, token_hash, version in attempts:
            with self.db:
                self.assertEqual(
                    self._issue_session(user_id, token_hash, version),
                    (0, 0),
                )
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM sessions").fetchone()[0], 0)
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action='session.created'"
            ).fetchone()[0],
            0,
        )

    def test_account_status_or_auth_version_change_after_credential_read_blocks_session_issue(self):
        # 模拟密码校验期间账号被禁用，或凭据被重置导致 auth_version 递增。
        # Session INSERT 必须重新检查当前账号状态和凭据读取时的版本快照。
        cases = (
            (1, 4, "disabled", 5, bytes([16]) * 32),
            (2, 2, "active", 3, bytes([17]) * 32),
        )

        for user_id, snapshot_version, current_status, current_version, token_hash in cases:
            with self.db:
                self.db.execute(
                    "UPDATE users SET status = ?, auth_version = ? WHERE id = ?",
                    (current_status, current_version, user_id),
                )
                self.assertEqual(
                    self._issue_session(user_id, token_hash, snapshot_version),
                    (0, 0),
                )

        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM sessions").fetchone()[0], 0)
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action='session.created'"
            ).fetchone()[0],
            0,
        )

    def test_invalid_hash_and_unbounded_expiry_are_rejected(self):
        invalid_inputs = (
            (bytes([6]) * 31, 800, 200, 600),
            (bytes([7]) * 32, 200, 200, 600),
            (bytes([8]) * 32, 801, 200, 600),
            (bytes([9]) * 32, 800, 200, 0),
            (bytes([10]) * 32, 900, 200, 600),
        )
        for token_hash, expires_at, created_at, max_lifetime in invalid_inputs:
            with self.db:
                self.assertEqual(
                    self._issue_session(
                        1,
                        token_hash,
                        4,
                        created_at=created_at,
                        expires_at=expires_at,
                        max_lifetime_ms=max_lifetime,
                    ),
                    (0, 0),
                )
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM sessions").fetchone()[0], 0)

    def test_fixed_thirty_day_lifetime_accepts_boundary_and_rejects_one_millisecond_over(self):
        thirty_days_ms = 30 * 24 * 60 * 60 * 1_000
        created_at = 1_700_000_000_000

        with self.db:
            self.assertEqual(
                self._issue_session(
                    1,
                    bytes([14]) * 32,
                    4,
                    created_at=created_at,
                    expires_at=created_at + thirty_days_ms,
                    max_lifetime_ms=thirty_days_ms,
                ),
                (1, 1),
            )

        stored_expiry = self.db.execute(
            "SELECT expires_at FROM sessions WHERE token_hash = ?",
            (bytes([14]) * 32,),
        ).fetchone()[0]
        self.assertEqual(stored_expiry, created_at + thirty_days_ms)

        with self.db:
            self.assertEqual(
                self._issue_session(
                    1,
                    bytes([15]) * 32,
                    4,
                    created_at=created_at,
                    expires_at=created_at + thirty_days_ms + 1,
                    max_lifetime_ms=thirty_days_ms,
                ),
                (0, 0),
            )

        self.assertEqual(
            self.db.execute("SELECT COUNT(*) FROM sessions").fetchone()[0],
            1,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action = 'session.created'"
            ).fetchone()[0],
            1,
        )

    def test_duplicate_token_hash_cannot_create_a_second_session_or_audit(self):
        token_hash = bytes([11]) * 32
        with self.db:
            self.assertEqual(self._issue_session(1, token_hash, 4), (1, 1))

        with self.assertRaises(sqlite3.IntegrityError):
            with self.db:
                self._issue_session(2, token_hash, 2)

        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM sessions WHERE token_hash=?",
                (token_hash,),
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action='session.created'"
            ).fetchone()[0],
            1,
        )

    def test_audit_failure_rolls_back_session_insertion(self):
        self.db.execute(
            """
            CREATE TRIGGER reject_session_created_audit
            BEFORE INSERT ON audit_logs
            WHEN NEW.action = 'session.created'
            BEGIN
                SELECT RAISE(ABORT, 'session audit temporarily unavailable');
            END
            """
        )
        self.db.commit()

        with self.assertRaises(sqlite3.IntegrityError):
            with self.db:
                self._issue_session(1, bytes([12]) * 32, 4)

        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM sessions").fetchone()[0], 0)
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action='session.created'"
            ).fetchone()[0],
            0,
        )

    def test_session_created_audit_is_append_only(self):
        with self.db:
            self._issue_session(1, bytes([13]) * 32, 4)

        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "UPDATE audit_logs SET summary='篡改' WHERE action='session.created'"
            )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("DELETE FROM audit_logs WHERE action='session.created'")


if __name__ == "__main__":
    unittest.main()
