from pathlib import Path
import sqlite3
import unittest


ROOT = Path(__file__).parents[2]
MIGRATIONS = ROOT / "task-worker" / "migrations"
PASSWORD_AUDIT_MIGRATION = MIGRATIONS / "0016_password_changed_audit.sql"


class PasswordChangedAuditMigrationTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        for migration in sorted(MIGRATIONS.glob("*.sql")):
            if migration.name >= PASSWORD_AUDIT_MIGRATION.name:
                continue
            self.db.executescript(migration.read_text(encoding="utf-8"))
        self.db.executemany(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, created_at, updated_at
            ) VALUES (?, ?, ?, ?, 'test-only-hash', 'active', 0, 100, 100)
            """,
            [
                (1, "audit-admin", "audit-admin", "审计管理员"),
                (2, "audit-member", "audit-member", "审计成员"),
            ],
        )
        self.db.execute(
            """
            INSERT INTO audit_logs (
                id, actor_id, action, target_type, target_id, summary, metadata_json, created_at
            ) VALUES (7, 1, 'account.created', 'user', 2, '创建账号', '{"user_id":2}', 150)
            """
        )
        self.db.commit()
        self.db.executescript(PASSWORD_AUDIT_MIGRATION.read_text(encoding="utf-8"))

    def tearDown(self):
        self.db.close()

    def test_migration_preserves_history_and_existing_indexes(self):
        self.assertEqual(
            self.db.execute(
                "SELECT id, actor_id, action, target_type, target_id, summary, metadata_json, created_at "
                "FROM audit_logs"
            ).fetchall(),
            [(7, 1, "account.created", "user", 2, "创建账号", '{"user_id":2}', 150)],
        )
        indexes = {
            row[0]
            for row in self.db.execute(
                "SELECT name FROM sqlite_master WHERE type='index' AND tbl_name='audit_logs'"
            )
        }
        self.assertTrue(
            {
                "idx_audit_logs_actor_created",
                "idx_audit_logs_target_created",
                "idx_audit_logs_action_created",
                "idx_audit_logs_created",
            }.issubset(indexes)
        )

    def test_password_changed_and_reset_actions_are_accepted_and_append_only(self):
        for action in ("password.changed", "password.reset"):
            self.db.execute(
                """
                INSERT INTO audit_logs (
                    actor_id, action, target_type, target_id, summary, metadata_json, created_at
                ) VALUES (2, ?, 'user', 2, '更新密码凭据', '{}', 200)
                """,
                (action,),
            )
        for action in ("password.changed", "password.reset"):
            with self.assertRaises(sqlite3.IntegrityError):
                self.db.execute("UPDATE audit_logs SET summary='篡改' WHERE action=?", (action,))
            with self.assertRaises(sqlite3.IntegrityError):
                self.db.execute("DELETE FROM audit_logs WHERE action=?", (action,))
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                """
                INSERT INTO audit_logs (
                    actor_id, action, target_type, target_id, summary, metadata_json, created_at
                ) VALUES (2, 'password.changed_typo', 'user', 2, 'invalid', '{}', 201)
                """
            )

    def test_membership_audit_triggers_survive_audit_table_rebuild(self):
        self.db.execute(
            """
            INSERT INTO teams (
                id, team_key, name, description, status, created_by, created_at, updated_at
            ) VALUES (10, 'audit-team', '审计测试团队', NULL, 'active', 1, 100, 100)
            """
        )
        self.db.execute(
            """
            INSERT INTO team_members (team_id, user_id, status, joined_at, joined_by)
            VALUES (10, 2, 'active', 250, 1)
            """
        )
        self.assertEqual(
            self.db.execute(
                "SELECT action, target_type, target_id FROM audit_logs WHERE action='team.member_added'"
            ).fetchall(),
            [("team.member_added", "team", 10)],
        )

        trigger_names = {
            row[0]
            for row in self.db.execute(
                "SELECT name FROM sqlite_master WHERE type='trigger'"
            )
        }
        self.assertTrue(
            {
                "projects_archive_cascades_memberships",
                "teams_archive_cascades_resources",
            }.issubset(trigger_names)
        )


if __name__ == "__main__":
    unittest.main()
