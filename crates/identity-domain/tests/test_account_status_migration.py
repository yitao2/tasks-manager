from pathlib import Path
import sqlite3
import unittest


ROOT = Path(__file__).parents[2]
MIGRATIONS = ROOT / "task-worker" / "migrations"


class AccountStatusMigrationTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        for migration in (
            "0001_identity.sql",
            "0002_organization_rbac.sql",
            "0003_task_domain.sql",
            "0004_task_management_permissions.sql",
            "0005_permission_delegations.sql",
            "0006_task_event_delegator.sql",
            "0007_delegation_window_reuse.sql",
            "0007_permission_delegation_overlap.sql",
            "0008_task_event_notifications.sql",
            "0009_manager_change_events.sql",
        ):
            self.db.executescript((MIGRATIONS / migration).read_text(encoding="utf-8"))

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
        self.db.execute(
            """
            INSERT INTO audit_logs (
                actor_id, action, target_type, target_id, summary, metadata_json, created_at
            ) VALUES (1, 'account.created', 'user', 2, '创建账号', '{"user_id":2}', 150)
            """
        )
        self.db.commit()

        for migration in (
            "0010_organization_membership_management.sql",
            "0011_audit_export.sql",
            "0012_account_status_audit.sql",
        ):
            self.db.executescript((MIGRATIONS / migration).read_text(encoding="utf-8"))

    def tearDown(self):
        self.db.close()

    def test_migration_preserves_audit_history_and_accepts_both_status_events(self):
        rows = self.db.execute(
            "SELECT id, actor_id, action, target_id, summary, created_at FROM audit_logs"
        ).fetchall()
        self.assertEqual(
            rows,
            [(1, 1, "account.created", 2, "创建账号", 150)],
        )

        for action, summary in (
            ("account.disabled", "禁用用户账号"),
            ("account.enabled", "启用用户账号"),
        ):
            self.db.execute(
                """
                INSERT INTO audit_logs (
                    actor_id, action, target_type, target_id, summary, metadata_json, created_at
                ) VALUES (1, ?, 'user', 2, ?, '{}', 200)
                """,
                (action, summary),
            )

        self.assertEqual(
            self.db.execute("SELECT action FROM audit_logs ORDER BY id").fetchall(),
            [
                ("account.created",),
                ("account.disabled",),
                ("account.enabled",),
            ],
        )

    def test_account_status_audit_events_are_append_only(self):
        for action in ("account.disabled", "account.enabled"):
            self.db.execute(
                """
                INSERT INTO audit_logs (
                    actor_id, action, target_type, target_id, summary, metadata_json, created_at
                ) VALUES (1, ?, 'user', 2, '账号状态变更', '{}', 200)
                """,
                (action,),
            )
        for action in ("account.disabled", "account.enabled"):
            with self.assertRaises(sqlite3.IntegrityError):
                self.db.execute(
                    "UPDATE audit_logs SET summary='篡改' WHERE action=?",
                    (action,),
                )
            with self.assertRaises(sqlite3.IntegrityError):
                self.db.execute("DELETE FROM audit_logs WHERE action=?", (action,))

    def test_existing_membership_audit_triggers_survive_rebuild(self):
        self.db.execute(
            "INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at) "
            "VALUES (10, 'team-a', '团队 A', 1, 100, 100)"
        )
        self.db.execute(
            "INSERT INTO team_members (team_id, user_id, joined_at, joined_by) "
            "VALUES (10, 2, 250, 1)"
        )
        self.assertEqual(
            self.db.execute(
                "SELECT action FROM audit_logs WHERE action='team.member_added'"
            ).fetchall(),
            [("team.member_added",)],
        )


if __name__ == "__main__":
    unittest.main()
