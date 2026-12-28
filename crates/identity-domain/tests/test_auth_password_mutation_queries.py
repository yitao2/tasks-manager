from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import sqlite3
import tempfile
import threading
import unittest


ROOT = Path(__file__).parents[1]
MIGRATIONS = ROOT.parent / "task-worker" / "migrations"
QUERIES = ROOT / "queries"


def read_query(name):
    return (QUERIES / name).read_text(encoding="utf-8")


class PasswordMutationQueryTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        for migration in sorted(MIGRATIONS.glob("*.sql")):
            self.db.executescript(migration.read_text(encoding="utf-8"))

        self._insert_user(1, "root-admin", "active", force_reset=0)
        self._insert_user(2, "pending-user", "pending", force_reset=1)
        self._insert_user(3, "active-user", "active", force_reset=0)
        self.db.execute(
            """
            INSERT INTO user_roles (
                id, user_id, role_id, scope_type, scope_id, granted_by, created_at
            ) VALUES (1, 1, 1, 'global', NULL, 1, 100)
            """
        )
        self.db.commit()

    def tearDown(self):
        self.db.close()

    def _insert_user(self, user_id, username, status, force_reset):
        self.db.execute(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, auth_version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, 'old-encoded-hash', ?, ?, 0, 100, 100)
            """,
            (
                user_id,
                username,
                username,
                username,
                status,
                force_reset,
            ),
        )

    def _add_sessions(self, user_id, first_id, count):
        for offset in range(count):
            self.db.execute(
                """
                INSERT INTO sessions (
                    id, user_id, token_hash, auth_version, expires_at, revoked_at, created_at
                ) VALUES (?, ?, ?, 0, 999999, NULL, 100)
                """,
                (first_id + offset, user_id, bytes([first_id + offset]) * 32),
            )

    def _run_self_service_password_change(
        self, user_id, expected_version, session_id, now=200
    ):
        update = self.db.execute(
            read_query("auth_password_change_update.sql"),
            ("new-encoded-hash", now, user_id, expected_version, session_id),
        )
        changed = update.rowcount
        audit = self.db.execute(
            read_query("auth_password_change_audit.sql"),
            (user_id, user_id, expected_version, now),
        )
        audited = audit.rowcount
        revoked = self.db.execute(
            read_query("auth_revoke_all_sessions_after_credential_change.sql"),
            (now, user_id),
        ).rowcount
        return changed, audited, revoked

    def _run_admin_password_reset(
        self, actor_id, target_id, expected_version, now=300
    ):
        update = self.db.execute(
            read_query("auth_admin_password_reset_update.sql"),
            ("admin-reset-encoded-hash", now, target_id, expected_version, actor_id),
        )
        changed = update.rowcount
        audit = self.db.execute(
            read_query("auth_admin_password_reset_audit.sql"),
            (actor_id, target_id, expected_version, now),
        )
        audited = audit.rowcount
        revoked = self.db.execute(
            read_query("auth_revoke_all_sessions_after_credential_change.sql"),
            (now, target_id),
        ).rowcount
        return changed, audited, revoked

    def test_first_password_change_activates_pending_user_and_revokes_all_sessions(self):
        self._add_sessions(2, 20, 2)
        with self.db:
            changed, audited, revoked = self._run_self_service_password_change(
                user_id=2, expected_version=0, session_id=20
            )

        self.assertEqual((changed, audited, revoked), (1, 1, 2))
        user = self.db.execute(
            """
            SELECT status, password_hash, force_password_reset, auth_version
            FROM users WHERE id = 2
            """
        ).fetchone()
        self.assertEqual(user, ("active", "new-encoded-hash", 0, 1))
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM sessions WHERE user_id=2 AND revoked_at=200"
            ).fetchone()[0],
            2,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT actor_id, action, target_type, target_id FROM audit_logs "
                "WHERE action='password.changed'"
            ).fetchall(),
            [(2, "password.changed", "user", 2)],
        )

    def test_stale_auth_version_does_not_change_password_audit_or_sessions(self):
        self._add_sessions(3, 30, 2)
        with self.db:
            changed, audited, revoked = self._run_self_service_password_change(
                user_id=3, expected_version=99, session_id=30
            )

        self.assertEqual((changed, audited, revoked), (0, 0, 0))
        self.assertEqual(
            self.db.execute(
                "SELECT status, password_hash, force_password_reset, auth_version "
                "FROM users WHERE id=3"
            ).fetchone(),
            ("active", "old-encoded-hash", 0, 0),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM sessions WHERE user_id=3 AND revoked_at IS NULL"
            ).fetchone()[0],
            2,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action='password.changed'"
            ).fetchone()[0],
            0,
        )

    def test_revoked_expired_foreign_and_stale_sessions_cannot_change_password(self):
        self._add_sessions(2, 82, 1)
        self._add_sessions(3, 80, 2)
        self._add_sessions(3, 83, 1)
        self.db.execute("UPDATE sessions SET revoked_at=190 WHERE id=80")
        self.db.execute("UPDATE sessions SET expires_at=199 WHERE id=81")
        self.db.execute("UPDATE sessions SET auth_version=99 WHERE id=83")
        self.db.commit()

        invalid_sessions = (80, 81, 82, 83, 999)
        for session_id in invalid_sessions:
            with self.db:
                changed, audited, revoked = self._run_self_service_password_change(
                    user_id=3, expected_version=0, session_id=session_id
                )
            self.assertEqual(
                (changed, audited, revoked),
                (0, 0, 0),
                f"无效、过期、他人或旧 auth_version Session {session_id} 不得改密",
            )

        self.assertEqual(
            self.db.execute(
                "SELECT password_hash, auth_version FROM users WHERE id=3"
            ).fetchone(),
            ("old-encoded-hash", 0),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT revoked_at FROM sessions WHERE user_id=3 ORDER BY id"
            ).fetchall(),
            [(190,), (None,), (None,)],
        )
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action='password.changed'"
            ).fetchone()[0],
            0,
        )

    def test_disabled_and_archived_accounts_cannot_use_self_service_password_change(self):
        self._insert_user(4, "disabled-user", "disabled", force_reset=1)
        self._insert_user(5, "archived-user", "archived", force_reset=1)
        for user_id in (4, 5):
            with self.db:
                changed, audited, revoked = self._run_self_service_password_change(
                    user_id=user_id, expected_version=0, session_id=999
                )
            self.assertEqual((changed, audited, revoked), (0, 0, 0))
            self.assertEqual(
                self.db.execute(
                    "SELECT password_hash, status FROM users WHERE id=?",
                    (user_id,),
                ).fetchone(),
                ("old-encoded-hash", "disabled" if user_id == 4 else "archived"),
            )

    def test_concurrent_password_change_same_auth_version_has_exactly_one_winner(self):
        """并发请求使用相同 auth_version 时，CAS 只能允许一个凭据更新成功。"""
        with tempfile.TemporaryDirectory() as directory:
            database_path = Path(directory) / "password-change-concurrency.sqlite"
            setup = sqlite3.connect(database_path, timeout=15)
            setup.execute("PRAGMA foreign_keys = ON")
            for migration in sorted(MIGRATIONS.glob("*.sql")):
                setup.executescript(migration.read_text(encoding="utf-8"))

            setup.execute(
                """
                INSERT INTO users (
                    id, username, username_normalized, display_name, password_hash,
                    status, force_password_reset, auth_version, created_at, updated_at
                ) VALUES (9001, 'concurrent-pending', 'concurrent-pending',
                          '并发改密验收账号', 'old-encoded-hash',
                          'pending', 1, 0, 100, 100)
                """
            )
            setup.executemany(
                """
                INSERT INTO sessions (
                    id, user_id, token_hash, auth_version, expires_at, revoked_at, created_at
                ) VALUES (?, 9001, ?, 0, 999999, NULL, 100)
                """,
                [
                    (9011, bytes([0x11]) * 32),
                    (9012, bytes([0x12]) * 32),
                ],
            )
            setup.commit()
            setup.close()

            start_together = threading.Barrier(2)

            def commit_change(session_id):
                connection = sqlite3.connect(
                    database_path,
                    timeout=15,
                    isolation_level=None,
                )
                connection.execute("PRAGMA foreign_keys = ON")
                try:
                    start_together.wait(timeout=10)
                    # BEGIN IMMEDIATE matches SQLite/D1's serialized write transaction:
                    # both callers hold the same stale auth_version snapshot.
                    connection.execute("BEGIN IMMEDIATE")
                    now = 200
                    changed = connection.execute(
                        read_query("auth_password_change_update.sql"),
                        ("new-encoded-hash", now, 9001, 0, session_id),
                    ).rowcount
                    audited = connection.execute(
                        read_query("auth_password_change_audit.sql"),
                        (9001, 9001, 0, now),
                    ).rowcount
                    revoked = connection.execute(
                        read_query("auth_revoke_all_sessions_after_credential_change.sql"),
                        (now, 9001),
                    ).rowcount
                    connection.commit()
                    return changed, audited, revoked
                except BaseException:
                    connection.rollback()
                    raise
                finally:
                    connection.close()

            with ThreadPoolExecutor(max_workers=2) as executor:
                results = list(executor.map(commit_change, (9011, 9012)))

            self.assertEqual(
                sorted(results),
                [(0, 0, 0), (1, 1, 2)],
                "same auth_version concurrent updates must have exactly one atomic winner",
            )

            final = sqlite3.connect(database_path)
            try:
                self.assertEqual(
                    final.execute(
                        "SELECT status, password_hash, force_password_reset, auth_version "
                        "FROM users WHERE id=9001"
                    ).fetchone(),
                    ("active", "new-encoded-hash", 0, 1),
                )
                self.assertEqual(
                    final.execute(
                        "SELECT COUNT(*) FROM audit_logs "
                        "WHERE action='password.changed' AND target_id=9001"
                    ).fetchone()[0],
                    1,
                )
                self.assertEqual(
                    final.execute(
                        "SELECT COUNT(*) FROM sessions "
                        "WHERE user_id=9001 AND revoked_at IS NOT NULL"
                    ).fetchone()[0],
                    2,
                    "both old Sessions must be revoked by the winning transaction",
                )
            finally:
                final.close()

    def test_admin_password_reset_requires_explicit_global_permission_and_revokes_sessions(self):
        self._add_sessions(3, 40, 2)
        with self.db:
            changed, audited, revoked = self._run_admin_password_reset(
                actor_id=1, target_id=3, expected_version=0
            )

        self.assertEqual((changed, audited, revoked), (1, 1, 2))
        self.assertEqual(
            self.db.execute(
                "SELECT status, password_hash, force_password_reset, auth_version "
                "FROM users WHERE id=3"
            ).fetchone(),
            ("active", "admin-reset-encoded-hash", 1, 1),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT actor_id, action, target_type, target_id FROM audit_logs "
                "WHERE action='password.reset'"
            ).fetchall(),
            [(1, "password.reset", "user", 3)],
        )

    def test_admin_password_reset_denies_non_admin_and_protects_last_active_admin(self):
        self._insert_user(6, "plain-actor", "active", force_reset=0)
        with self.db:
            denied = self._run_admin_password_reset(
                actor_id=6, target_id=3, expected_version=0
            )
        self.assertEqual(denied, (0, 0, 0))

        self._add_sessions(1, 60, 1)
        with self.db:
            last_admin = self._run_admin_password_reset(
                actor_id=1, target_id=1, expected_version=0
            )
        self.assertEqual(last_admin, (0, 0, 0))
        self.assertEqual(
            self.db.execute(
                "SELECT password_hash, force_password_reset, auth_version "
                "FROM users WHERE id=1"
            ).fetchone(),
            ("old-encoded-hash", 0, 0),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT revoked_at FROM sessions WHERE user_id=1"
            ).fetchone()[0],
            None,
        )

    def test_audit_failure_rolls_back_password_reset_and_session_revocation(self):
        self._add_sessions(3, 70, 1)
        self.db.execute(
            """
            CREATE TRIGGER reject_password_reset_audit
            BEFORE INSERT ON audit_logs
            WHEN NEW.action = 'password.reset'
            BEGIN
                SELECT RAISE(ABORT, 'audit temporarily unavailable');
            END
            """
        )
        self.db.commit()
        with self.assertRaises(sqlite3.IntegrityError):
            with self.db:
                self._run_admin_password_reset(
                    actor_id=1, target_id=3, expected_version=0
                )

        self.assertEqual(
            self.db.execute(
                "SELECT password_hash, force_password_reset, auth_version "
                "FROM users WHERE id=3"
            ).fetchone(),
            ("old-encoded-hash", 0, 0),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT revoked_at FROM sessions WHERE user_id=3 AND id=70"
            ).fetchone(),
            (None,),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action='password.reset'"
            ).fetchone()[0],
            0,
        )


if __name__ == "__main__":
    unittest.main()
