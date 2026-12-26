from concurrent.futures import ThreadPoolExecutor
import hashlib
import hmac
from pathlib import Path
import sqlite3
import tempfile
import unittest


CRATES_DIR = Path(__file__).parents[2]
MIGRATIONS_DIR = CRATES_DIR / "task-worker" / "migrations"
QUERIES_DIR = Path(__file__).parents[1] / "queries"
RESERVE_SQL = (QUERIES_DIR / "auth_login_rate_limit_reserve.sql").read_text(encoding="utf-8")
CLEANUP_SQL = (QUERIES_DIR / "auth_login_rate_limit_cleanup.sql").read_text(encoding="utf-8")


def apply_migrations(connection: sqlite3.Connection) -> None:
    """在隔离 SQLite 数据库中应用完整 D1 迁移链。"""
    connection.execute("PRAGMA foreign_keys = ON")
    for migration in sorted(MIGRATIONS_DIR.glob("*.sql")):
        connection.executescript(migration.read_text(encoding="utf-8"))


def digest_key(secret: bytes, dimension: str, value: str) -> bytes:
    """仅为测试构造 HMAC 摘要，不把原始账号/IP 写入数据库。"""
    message = (
        b"teamwork-auth-rate-limit:v1\0"
        + dimension.encode("ascii")
        + b"\0"
        + value.encode("utf-8")
    )
    return hmac.new(secret, message, hashlib.sha256).digest()


def reserve_attempt(
    connection: sqlite3.Connection,
    dimension: str,
    key_digest: bytes,
    now_ms: int,
    window_ms: int,
    maximum_attempts: int,
):
    """执行仓库将使用的同一条原子额度预留 SQL。"""
    if dimension not in {"account", "source"}:
        raise ValueError("invalid rate-limit dimension")
    if len(key_digest) != 32:
        raise ValueError("key digest must be 32 bytes")
    if now_ms < 0 or window_ms <= 0 or maximum_attempts <= 0:
        raise ValueError("invalid rate-limit parameters")

    cursor = connection.execute(
        RESERVE_SQL,
        (dimension, key_digest, now_ms, window_ms, maximum_attempts),
    )
    result = cursor.fetchone()
    cursor.close()
    return result


def connect_database(path: str) -> sqlite3.Connection:
    """打开支持并发写入等待的 SQLite 测试连接。"""
    connection = sqlite3.connect(path, timeout=30, isolation_level=None)
    connection.execute("PRAGMA busy_timeout = 30000")
    return connection


class AuthLoginRateLimitTests(unittest.TestCase):
    """验证 D1 登录限流表和预留 SQL 的原子窗口语义。"""

    def setUp(self):
        self.connection = sqlite3.connect(":memory:", isolation_level=None)
        apply_migrations(self.connection)
        self.secret = b"test-only-secret-with-at-least-32-bytes"
        self.account_digest = digest_key(self.secret, "account", "Alice.Example")
        self.source_digest = digest_key(self.secret, "source", "203.0.113.7")

    def tearDown(self):
        self.connection.close()

    def test_attempt_limit_is_enforced_without_mutating_blocked_bucket(self):
        results = [
            reserve_attempt(self.connection, "account", self.account_digest, 1_000, 60_000, 3)
            for _ in range(3)
        ]
        self.assertEqual([row[0] for row in results], [1, 2, 3])
        self.assertIsNone(
            reserve_attempt(self.connection, "account", self.account_digest, 1_001, 60_000, 3)
        )
        row = self.connection.execute(
            "SELECT attempt_count, updated_at FROM auth_login_rate_limits "
            "WHERE dimension = 'account' AND key_digest = ?",
            (self.account_digest,),
        ).fetchone()
        self.assertEqual(tuple(row), (3, 1_000))

    def test_window_resets_at_exact_boundary(self):
        reserve_attempt(self.connection, "account", self.account_digest, 1_000, 60_000, 2)
        reserve_attempt(self.connection, "account", self.account_digest, 2_000, 60_000, 2)
        self.assertIsNone(
            reserve_attempt(self.connection, "account", self.account_digest, 3_000, 60_000, 2)
        )
        refreshed = reserve_attempt(
            self.connection, "account", self.account_digest, 61_000, 60_000, 2
        )
        self.assertEqual(tuple(refreshed), (1, 61_000))

    def test_account_and_source_buckets_are_independent(self):
        self.assertIsNotNone(
            reserve_attempt(self.connection, "source", self.source_digest, 1_000, 300_000, 1)
        )
        self.assertIsNone(
            reserve_attempt(self.connection, "source", self.source_digest, 1_001, 300_000, 1)
        )
        self.assertIsNotNone(
            reserve_attempt(self.connection, "account", self.account_digest, 1_001, 900_000, 1)
        )

    def test_clock_rollback_does_not_reset_window(self):
        reserve_attempt(self.connection, "account", self.account_digest, 10_000, 60_000, 1)
        self.assertIsNone(
            reserve_attempt(self.connection, "account", self.account_digest, 9_000, 60_000, 1)
        )
        row = self.connection.execute(
            "SELECT window_started_at, attempt_count FROM auth_login_rate_limits "
            "WHERE dimension = 'account' AND key_digest = ?",
            (self.account_digest,),
        ).fetchone()
        self.assertEqual(tuple(row), (10_000, 1))

    def test_cleanup_removes_only_inactive_expired_buckets(self):
        reserve_attempt(self.connection, "account", self.account_digest, 1_000, 60_000, 5)
        reserve_attempt(self.connection, "source", self.source_digest, 500_000, 300_000, 5)
        # now=1,000,000; retention=800,000 ms, strictly longer than the 300,000 ms
        # maximum window. A bucket that could still be active must never be deleted.
        self.connection.execute(CLEANUP_SQL, (200_000,))
        rows = self.connection.execute(
            "SELECT dimension FROM auth_login_rate_limits ORDER BY dimension"
        ).fetchall()
        self.assertEqual([row[0] for row in rows], ["source"])

    def test_source_cleanup_and_reservation_roll_back_together_when_reservation_fails(self):
        reserve_attempt(self.connection, "account", self.account_digest, 1_000, 60_000, 5)
        source_digest = digest_key(self.secret, "source", "203.0.113.8")
        now_ms = 700_000_000
        cutoff = now_ms - 7 * 24 * 60 * 60 * 1_000
        self.connection.execute(
            """
            CREATE TRIGGER reject_source_bucket_insert
            BEFORE INSERT ON auth_login_rate_limits
            WHEN NEW.dimension = 'source'
            BEGIN
                SELECT RAISE(ABORT, 'source reservation unavailable');
            END
            """
        )

        self.connection.execute("BEGIN IMMEDIATE")
        try:
            self.connection.execute(CLEANUP_SQL, (cutoff,))
            reserve_attempt(self.connection, "source", source_digest, now_ms, 300_000, 5)
            self.connection.commit()
            self.fail("source reservation failure must abort the complete batch")
        except sqlite3.IntegrityError:
            self.connection.rollback()

        # Cleanup happened first, but its deletion must roll back with the failed reservation.
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM auth_login_rate_limits "
                "WHERE dimension = 'account' AND key_digest = ?",
                (self.account_digest,),
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM auth_login_rate_limits "
                "WHERE dimension = 'source' AND key_digest = ?",
                (source_digest,),
            ).fetchone()[0],
            0,
        )

    def test_cleanup_failure_prevents_source_quota_reservation(self):
        source_digest = digest_key(self.secret, "source", "203.0.113.9")
        self.connection.execute(
            "INSERT INTO auth_login_rate_limits "
            "(dimension, key_digest, window_started_at, attempt_count, updated_at) "
            "VALUES ('account', ?, 1_000, 1, 1_000)",
            (self.account_digest,),
        )
        self.connection.execute(
            """
            CREATE TRIGGER reject_expired_bucket_cleanup
            BEFORE DELETE ON auth_login_rate_limits
            WHEN OLD.updated_at < 200_000
            BEGIN
                SELECT RAISE(ABORT, 'rate-limit cleanup unavailable');
            END
            """
        )

        self.connection.execute("BEGIN IMMEDIATE")
        try:
            self.connection.execute(CLEANUP_SQL, (200_000,))
            reserve_attempt(self.connection, "source", source_digest, 1_000_000, 300_000, 5)
            self.connection.commit()
            self.fail("cleanup failure must stop source quota reservation")
        except sqlite3.IntegrityError:
            self.connection.rollback()

        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM auth_login_rate_limits "
                "WHERE dimension = 'account' AND key_digest = ?",
                (self.account_digest,),
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM auth_login_rate_limits "
                "WHERE dimension = 'source' AND key_digest = ?",
                (source_digest,),
            ).fetchone()[0],
            0,
        )

    def test_digest_key_is_domain_separated_by_dimension(self):
        account = digest_key(self.secret, "account", "same-identity")
        source = digest_key(self.secret, "source", "same-identity")
        self.assertNotEqual(account, source)

    def test_storage_contains_only_scoped_digest_not_plain_identity(self):
        columns = {
            row[1]
            for row in self.connection.execute("PRAGMA table_info(auth_login_rate_limits)")
        }
        self.assertEqual(
            columns,
            {"dimension", "key_digest", "window_started_at", "attempt_count", "updated_at"},
        )
        self.assertEqual(len(self.account_digest), 32)
        self.assertEqual(len(self.source_digest), 32)
        self.assertNotEqual(self.account_digest, self.source_digest)

    def test_invalid_parameters_are_rejected_before_database_write(self):
        with self.assertRaises(ValueError):
            reserve_attempt(self.connection, "ip", self.source_digest, 1_000, 60_000, 3)
        with self.assertRaises(ValueError):
            reserve_attempt(self.connection, "account", b"short", 1_000, 60_000, 3)
        with self.assertRaises(ValueError):
            reserve_attempt(self.connection, "account", self.account_digest, 1_000, 0, 3)
        self.assertEqual(
            self.connection.execute("SELECT COUNT(*) FROM auth_login_rate_limits").fetchone()[0],
            0,
        )

    def test_concurrent_reservations_never_exceed_the_limit(self):
        with tempfile.TemporaryDirectory() as directory:
            database_path = str(Path(directory) / "rate-limit.sqlite3")
            bootstrap = connect_database(database_path)
            bootstrap.execute("PRAGMA journal_mode = WAL")
            apply_migrations(bootstrap)
            bootstrap.close()

            def attempt(_index: int):
                connection = connect_database(database_path)
                try:
                    return reserve_attempt(
                        connection, "account", self.account_digest, 50_000, 60_000, 7
                    )
                finally:
                    connection.close()

            with ThreadPoolExecutor(max_workers=12) as executor:
                results = list(executor.map(attempt, range(40)))

            self.assertEqual(sum(result is not None for result in results), 7)
            verification = connect_database(database_path)
            try:
                row = verification.execute(
                    "SELECT attempt_count FROM auth_login_rate_limits "
                    "WHERE dimension = 'account' AND key_digest = ?",
                    (self.account_digest,),
                ).fetchone()
                self.assertEqual(row[0], 7)
            finally:
                verification.close()


if __name__ == "__main__":
    unittest.main()
