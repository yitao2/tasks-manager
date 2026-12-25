from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import json
import re
import sqlite3
import tempfile
import threading
import unittest


CRATES_DIR = Path(__file__).parents[2]
MIGRATIONS_DIR = CRATES_DIR / "task-worker" / "migrations"
BOOTSTRAP_REPOSITORY = CRATES_DIR / "task-worker" / "src" / "admin_bootstrap_repository.rs"


def prepared_sql(source: str) -> list[str]:
    """从正式 Rust 仓储提取实际传给 D1 prepare 的 SQL。"""
    pattern = re.compile(r'\\.prepare\\(\\s*"((?:\\\\.|[^"\\\\])*)"', re.DOTALL)
    return [match.group(1) for match in pattern.finditer(source)]


def apply_migrations(db: sqlite3.Connection) -> None:
    """在 SQLite 内应用正式 Worker 使用的全部 D1 migrations。"""
    db.execute("PRAGMA foreign_keys = ON")
    for migration in sorted(MIGRATIONS_DIR.glob("*.sql")):
        db.executescript(migration.read_text(encoding="utf-8"))


def execute_bootstrap_batch(
    db: sqlite3.Connection,
    statements: tuple[str, str, str],
    *,
    username: str = "First.Admin",
    normalized: str = "first.admin",
    display_name: str = "首位管理员",
    email: str | None = None,
    password_hash: str = "test-only-versioned-hash",
    now: int = 1_000,
) -> tuple[int, int, int]:
    """使用正式 SQL 模拟 D1.batch 的顺序执行和整体回滚语义。"""
    create_user, grant_admin, audit = statements
    db.execute("BEGIN IMMEDIATE")
    try:
        created = db.execute(
            create_user,
            (username, normalized, email, display_name, password_hash, now),
        )
        role = db.execute(
            grant_admin,
            ("global", None, now, normalized),
        )
        audited = db.execute(audit, (now, normalized))
        counts = (created.rowcount, role.rowcount, audited.rowcount)
        db.commit()
        return counts
    except sqlite3.DatabaseError:
        db.rollback()
        raise


class AdminBootstrapRepositorySqlTests(unittest.TestCase):
    """验证正式 D1AdminBootstrapRepository 的首位管理员原子写入 SQL。"""

    @classmethod
    def setUpClass(cls):
        statements = prepared_sql(
            BOOTSTRAP_REPOSITORY.read_text(encoding="utf-8")
        )
        cls.bootstrap_statements = (
            next(
                sql for sql in statements
                if sql.lstrip().startswith("INSERT INTO users (username,")
            ),
            next(
                sql for sql in statements
                if sql.lstrip().startswith("INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) SELECT id, 1,")
            ),
            next(
                sql for sql in statements
                if sql.lstrip().startswith("INSERT INTO audit_logs (actor_id, action, target_type")
            ),
        )

    def setUp(self):
        self.db = sqlite3.connect(":memory:", timeout=10)
        self.db.row_factory = sqlite3.Row
        apply_migrations(self.db)

    def tearDown(self):
        self.db.close()

    def test_empty_database_creates_pending_admin_role_and_audit_atomically(self):
        counts = execute_bootstrap_batch(self.db, self.bootstrap_statements)

        self.assertEqual(counts, (1, 1, 1))
        user = self.db.execute(
            "SELECT id, username, username_normalized, status, force_password_reset, password_hash "
            "FROM users"
        ).fetchone()
        self.assertIsNotNone(user)
        self.assertEqual(user["username"], "First.Admin")
        self.assertEqual(user["username_normalized"], "first.admin")
        self.assertEqual(user["status"], "pending")
        self.assertEqual(user["force_password_reset"], 1)
        self.assertEqual(user["password_hash"], "test-only-versioned-hash")

        role = self.db.execute(
            """
            SELECT r.role_key, ur.scope_type, ur.scope_id, ur.granted_by
            FROM user_roles ur
            JOIN roles r ON r.id = ur.role_id
            WHERE ur.user_id = ?
            """,
            (user["id"],),
        ).fetchone()
        self.assertIsNotNone(role)
        self.assertEqual(role["role_key"], "system_admin")
        self.assertEqual(role["scope_type"], "global")
        self.assertIsNone(role["scope_id"])
        self.assertEqual(role["granted_by"], user["id"])

        audit = self.db.execute(
            "SELECT actor_id, action, target_type, target_id, metadata_json "
            "FROM audit_logs WHERE target_id = ?",
            (user["id"],),
        ).fetchone()
        self.assertIsNotNone(audit)
        self.assertEqual(audit["actor_id"], user["id"])
        self.assertEqual(audit["action"], "account.created")
        self.assertEqual(audit["target_type"], "user")
        self.assertEqual(audit["target_id"], user["id"])
        metadata = json.loads(audit["metadata_json"])
        self.assertEqual(metadata, {"role_key": "system_admin", "bootstrap": 1})
        self.assertNotIn("password", audit["metadata_json"])
        self.assertNotIn("hash", audit["metadata_json"])

    def test_existing_regular_user_prevents_bootstrap_takeover(self):
        self.db.execute(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, auth_version, created_at, updated_at
            ) VALUES (99, 'existing.member', 'existing.member', '既有成员',
                      'test-only-hash', 'active', 0, 0, 100, 100)
            """
        )
        self.db.commit()

        counts = execute_bootstrap_batch(
            self.db,
            self.bootstrap_statements,
            username="replacement.admin",
            normalized="replacement.admin",
        )

        self.assertEqual(counts, (0, 0, 0))
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM users").fetchone()[0], 1)
        self.assertEqual(
            self.db.execute(
                """
                SELECT COUNT(*) FROM user_roles ur
                JOIN roles r ON r.id = ur.role_id
                WHERE r.role_key = 'system_admin'
                """
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action = 'account.created'"
            ).fetchone()[0],
            0,
        )

    def test_repeated_bootstrap_has_no_second_user_role_or_audit(self):
        first = execute_bootstrap_batch(self.db, self.bootstrap_statements)
        second = execute_bootstrap_batch(self.db, self.bootstrap_statements)

        self.assertEqual(first, (1, 1, 1))
        self.assertEqual(second, (0, 0, 0))
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM users").fetchone()[0], 1)
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM user_roles").fetchone()[0], 1)
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action = 'account.created'"
            ).fetchone()[0],
            1,
        )

    def test_role_grant_failure_rolls_back_user_insert(self):
        self.db.executescript(
            """
            CREATE TRIGGER fail_bootstrap_role
            BEFORE INSERT ON user_roles
            WHEN NEW.role_id = 1
            BEGIN
                SELECT RAISE(ABORT, 'injected bootstrap role failure');
            END;
            """
        )

        with self.assertRaises(sqlite3.DatabaseError):
            execute_bootstrap_batch(self.db, self.bootstrap_statements)

        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM users").fetchone()[0], 0)
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM user_roles").fetchone()[0], 0)
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM audit_logs").fetchone()[0], 0)

    def test_audit_failure_rolls_back_user_and_admin_role(self):
        self.db.executescript(
            """
            CREATE TRIGGER fail_bootstrap_audit
            BEFORE INSERT ON audit_logs
            WHEN NEW.action = 'account.created'
            BEGIN
                SELECT RAISE(ABORT, 'injected bootstrap audit failure');
            END;
            """
        )

        with self.assertRaises(sqlite3.DatabaseError):
            execute_bootstrap_batch(self.db, self.bootstrap_statements)

        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM users").fetchone()[0], 0)
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM user_roles").fetchone()[0], 0)
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM audit_logs").fetchone()[0], 0)

    def test_concurrent_bootstrap_requests_have_exactly_one_winner(self):
        with tempfile.TemporaryDirectory() as directory:
            database_path = str(Path(directory) / "bootstrap-race.sqlite")
            schema = sqlite3.connect(database_path)
            apply_migrations(schema)
            schema.close()

            barrier = threading.Barrier(2)

            def initialize():
                connection = sqlite3.connect(database_path, timeout=10)
                connection.row_factory = sqlite3.Row
                connection.execute("PRAGMA foreign_keys = ON")
                try:
                    barrier.wait(timeout=5)
                    return execute_bootstrap_batch(
                        connection,
                        self.bootstrap_statements,
                        username="race.admin",
                        normalized="race.admin",
                    )
                finally:
                    connection.close()

            with ThreadPoolExecutor(max_workers=2) as executor:
                results = list(executor.map(lambda _: initialize(), range(2)))

            self.assertCountEqual(results, [(1, 1, 1), (0, 0, 0)])
            verification = sqlite3.connect(database_path)
            try:
                self.assertEqual(
                    verification.execute("SELECT COUNT(*) FROM users").fetchone()[0],
                    1,
                )
                self.assertEqual(
                    verification.execute("SELECT COUNT(*) FROM user_roles").fetchone()[0],
                    1,
                )
                self.assertEqual(
                    verification.execute(
                        "SELECT COUNT(*) FROM audit_logs WHERE action = 'account.created'"
                    ).fetchone()[0],
                    1,
                )
            finally:
                verification.close()


if __name__ == "__main__":
    unittest.main()
