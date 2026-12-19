from pathlib import Path
import sqlite3
import unittest


ROOT = Path(__file__).parents[2]
MIGRATIONS = ROOT / "task-worker" / "migrations"
QUERIES = ROOT / "task-domain" / "queries"


class AuditExportMigrationTests(unittest.TestCase):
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

        self.db.executescript(
            (MIGRATIONS / "0010_organization_membership_management.sql").read_text(encoding="utf-8")
        )
        self.db.executescript(
            (MIGRATIONS / "0011_audit_export.sql").read_text(encoding="utf-8")
        )

    def tearDown(self):
        self.db.close()

    def test_audit_permissions_are_explicitly_mapped_only_to_system_admin(self):
        mappings = self.db.execute(
            """
            SELECT p.permission_key, r.role_key
            FROM role_permissions rp
            JOIN permissions p ON p.id = rp.permission_id
            JOIN roles r ON r.id = rp.role_id
            WHERE p.permission_key IN ('audit:read', 'audit:export')
            ORDER BY p.permission_key, r.role_key
            """
        ).fetchall()
        self.assertEqual(
            mappings,
            [
                ("audit:export", "system_admin"),
                ("audit:read", "system_admin"),
            ],
        )

    def test_migration_preserves_history_and_accepts_export_events(self):
        self.assertEqual(
            self.db.execute(
                "SELECT id, actor_id, action, summary, created_at FROM audit_logs"
            ).fetchall(),
            [(1, 1, "account.created", "创建账号", 150)],
        )
        self.db.execute(
            """
            INSERT INTO audit_logs (
                actor_id, action, target_type, target_id, summary, metadata_json, created_at
            ) VALUES (1, 'audit.exported', 'user', 1, '导出审计记录', '{"record_count":1}', 200)
            """
        )
        self.assertEqual(
            self.db.execute("SELECT action FROM audit_logs ORDER BY id").fetchall(),
            [("account.created",), ("audit.exported",)],
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, created_at) "
                "VALUES (1, 'unknown.action', 'user', 1, '非法动作', 300)"
            )

    def test_export_events_are_append_only(self):
        self.db.execute(
            """
            INSERT INTO audit_logs (
                actor_id, action, target_type, target_id, summary, metadata_json, created_at
            ) VALUES (1, 'audit.exported', 'user', 1, '导出审计记录', '{}', 200)
            """
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "UPDATE audit_logs SET summary='篡改' WHERE action='audit.exported'"
            )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("DELETE FROM audit_logs WHERE action='audit.exported'")

    def test_existing_membership_audit_triggers_still_write_after_table_rebuild(self):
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

    def test_audit_query_uses_time_exclusive_to_and_compound_stable_cursor(self):
        self.db.executemany(
            """
            INSERT INTO audit_logs (
                actor_id, action, target_type, target_id, summary, metadata_json, created_at
            ) VALUES (?, ?, ?, ?, ?, '{}', ?)
            """,
            [
                (2, "session.revoked", "session", 21, "撤销会话", 180),
                (1, "team.created", "team", 10, "创建团队", 170),
                (2, "task.updated", "task", 99, "更新任务", 160),
                (2, "task.updated", "task", 100, "更新另一个任务", 160),
            ],
        )
        query = (QUERIES / "audit_log_list.sql").read_text(encoding="utf-8")
        rows = self.db.execute(
            query,
            (150, 181, 2, "task", None, "task.updated", None, None, 100),
        ).fetchall()
        self.assertEqual(
            [(row[0], row[1], row[2], row[4], row[6]) for row in rows],
            [(5, 160, 2, "task.updated", 100), (4, 160, 2, "task.updated", 99)],
        )

        second_page = self.db.execute(
            query,
            (150, 181, 2, "task", None, "task.updated", 160, 5, 100),
        ).fetchall()
        self.assertEqual([row[0] for row in second_page], [4])

        exclusive_to = self.db.execute(
            query,
            (150, 160, None, None, None, None, None, None, 100),
        ).fetchall()
        self.assertEqual([row[0] for row in exclusive_to], [1])


if __name__ == "__main__":
    unittest.main()
