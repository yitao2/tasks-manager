from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"
QUERIES = Path(__file__).parents[1] / "queries"


class TaskDetailAndHistoryQueryTests(unittest.TestCase):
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
            "0010_organization_membership_management.sql",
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
                (1, "admin", "admin", "管理员"),
                (2, "manager", "manager", "团队经理"),
                (3, "member", "member", "团队成员"),
                (4, "outsider", "outsider", "外部成员"),
                (5, "collaborator", "collaborator", "任务协作者"),
                (6, "observer", "observer", "任务观察者"),
            ],
        )
        self.db.executemany(
            "INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at) VALUES (?, ?, ?, 1, 100, 100)",
            [(10, "team-a", "团队 A"), (20, "team-b", "团队 B")],
        )
        self.db.executemany(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (?, ?, 100)",
            [(10, 1), (10, 2), (10, 3), (20, 4), (10, 5), (10, 6)],
        )
        self.db.executemany(
            "INSERT INTO projects (id, team_id, project_key, name, created_by, created_at, updated_at) VALUES (?, 10, ?, ?, 1, 100, 100)",
            [(100, "project-a", "项目 A"), (101, "project-b", "项目 B")],
        )
        self.db.executemany(
            "INSERT INTO project_members (project_id, user_id, joined_at) VALUES (?, ?, 100)",
            [(100, 1), (100, 3), (101, 2), (101, 3), (100, 5), (100, 6)],
        )
        self.db.executemany(
            "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) VALUES (?, ?, ?, ?, 1, 100)",
            [
                (1, 1, "global", None),
                (2, 7, "team", 10),
                (3, 6, "project", 100),
                (4, 4, "team", 20),
            ],
        )
        self.db.execute(
            """
            INSERT INTO tasks (
                id, task_no, title, description, team_id, project_id, creator_id, assignee_id,
                source, status, priority, progress, estimate_minutes,
                requires_review, version, created_at, updated_at
            ) VALUES (1, 'A-1', '任务详情', '任务描述', 10, 100, 2, 3,
                      'manager_assigned', 'in_progress', 'high', 25, 120, 1, 2, 100, 200)
            """
        )
        self.db.execute(
            """
            INSERT INTO tasks (
                id, task_no, title, team_id, project_id, creator_id, assignee_id,
                source, status, priority, progress, requires_review, version, created_at, updated_at
            ) VALUES (2, 'B-1', '项目 B 任务', 10, 101, 2, 3,
                      'manager_assigned', 'todo', 'normal', 0, 0, 1, 100, 100)
            """
        )
        self.db.executemany(
            """
            INSERT INTO task_events (
                id, task_id, actor_id, event_type, field_name, old_value, new_value,
                reason, created_at, delegator_id
            ) VALUES (?, 1, ?, ?, ?, ?, ?, ?, ?, ?)
            """,
            [
                (1, 2, "task.created", None, None, None, None, 100, None),
                (2, 3, "task.progress_updated", "progress", "0", "25", None, 200, 2),
            ],
        )
        self.db.executemany(
            """
            INSERT INTO task_updates (
                id, task_id, author_id, progress_before, progress_after,
                content, blocker, next_step, created_at
            ) VALUES (?, 1, ?, ?, ?, ?, NULL, ?, ?)
            """,
            [
                (1, 3, 0, 25, "完成第一阶段", "继续第二阶段", 200),
                (2, 2, 0, 10, "完成团队协调", "跟进项目 B", 210),
                (3, 3, 25, 40, "完成第二阶段", "提交验收", 220),
                (4, 3, 40, 55, "补齐测试用例", "整理验收材料", 230),
            ],
        )
        self.db.executemany(
            "INSERT INTO task_collaborators(task_id, user_id, role, created_at) VALUES (1, ?, ?, 240)",
            [(5, "collaborator"), (6, "observer")],
        )

    def tearDown(self):
        self.db.close()

    def query(self, name, params):
        return self.db.execute((QUERIES / name).read_text(encoding="utf-8"), params)

    def test_task_detail_is_visible_to_team_manager_and_project_member(self):
        manager = self.query("task_detail.sql", (2, 1)).fetchone()
        member = self.query("task_detail.sql", (3, 1)).fetchone()
        self.assertEqual(manager[0:3], (1, "A-1", "任务详情"))
        self.assertEqual(manager[7], "项目 A")
        self.assertIsNone(manager[-1])
        self.assertEqual(member[0:3], (1, "A-1", "任务详情"))
        self.assertEqual(member[11], "团队成员")
        self.assertIsNone(member[-1])

    def test_collaborator_and_observer_can_read_task_detail_and_history_without_broad_rbac(self):
        for actor_id, expected_role in ((5, "collaborator"), (6, "observer")):
            detail = self.query("task_detail.sql", (actor_id, 1)).fetchone()
            self.assertEqual(detail[0:3], (1, "A-1", "任务详情"))
            self.assertEqual(detail[-1], expected_role)
            self.assertEqual(
                [row[0] for row in self.query("task_events.sql", (actor_id, 1, None, 50)).fetchall()],
                [2, 1],
            )
            self.assertEqual(
                len(self.query("task_updates.sql", (actor_id, 1, None, 50)).fetchall()),
                4,
            )
        self.assertIsNone(self.query("task_detail.sql", (5, 2)).fetchone())
        self.assertEqual(self.query("task_events.sql", (5, 2, None, 50)).fetchall(), [])
        self.assertEqual(self.query("task_updates.sql", (5, 2, None, 50)).fetchall(), [])

    def test_collaborator_scope_is_revoked_immediately_when_project_membership_ends(self):
        self.db.execute(
            """
            UPDATE project_members
            SET status='inactive', left_at=300, left_by=1
            WHERE project_id=100 AND user_id=5 AND status='active'
            """
        )
        self.assertIsNone(self.query("task_detail.sql", (5, 1)).fetchone())
        self.assertEqual(self.query("task_events.sql", (5, 1, None, 50)).fetchall(), [])
        self.assertEqual(self.query("task_updates.sql", (5, 1, None, 50)).fetchall(), [])

    def test_project_member_cannot_read_another_project_even_when_assigned(self):
        self.assertIsNone(self.query("task_detail.sql", (3, 2)).fetchone())
        manager = self.query("task_detail.sql", (2, 2)).fetchone()
        self.assertEqual(manager[0:3], (2, "B-1", "项目 B 任务"))

    def test_task_detail_hides_tasks_outside_authorized_scope(self):
        self.assertIsNone(self.query("task_detail.sql", (4, 1)).fetchone())

    def test_event_history_preserves_actor_and_delegator_provenance(self):
        rows = self.query("task_events.sql", (2, 1, None, 50)).fetchall()
        self.assertEqual([row[0] for row in rows], [2, 1])
        self.assertEqual(rows[0][9:], (2, "团队经理"))

    def test_event_history_cursor_and_scope_are_enforced(self):
        rows = self.query("task_events.sql", (3, 1, 2, 50)).fetchall()
        self.assertEqual([row[0] for row in rows], [1])
        self.assertEqual(self.query("task_events.sql", (4, 1, None, 50)).fetchall(), [])

    def test_progress_history_returns_content_and_rejects_outsiders(self):
        rows = self.query("task_updates.sql", (3, 1, None, 50)).fetchall()
        self.assertEqual(rows[0][5:8], ("补齐测试用例", None, "整理验收材料"))
        self.assertEqual(self.query("task_updates.sql", (4, 1, None, 50)).fetchall(), [])

    def test_my_work_logs_are_authored_by_actor_and_scope_filtered(self):
        rows = self.query("my_work_logs.sql", (3, None, 51)).fetchall()
        self.assertEqual([row[0] for row in rows], [4, 3, 1])
        self.assertEqual(rows[0][2:4], ("A-1", "任务详情"))
        self.assertEqual(rows[0][6:9], ("补齐测试用例", None, "整理验收材料"))

        manager_rows = self.query("my_work_logs.sql", (2, None, 51)).fetchall()
        self.assertEqual([row[0] for row in manager_rows], [2])
        self.assertEqual(
            self.query("my_work_logs.sql", (4, None, 51)).fetchall(),
            [],
        )

    def test_my_work_logs_use_stable_id_cursor_pagination(self):
        first_page = self.query("my_work_logs.sql", (3, None, 2)).fetchall()
        second_page = self.query("my_work_logs.sql", (3, 3, 2)).fetchall()
        self.assertEqual([row[0] for row in first_page], [4, 3])
        self.assertEqual([row[0] for row in second_page], [1])

    def test_my_work_logs_are_hidden_after_membership_or_scope_revocation(self):
        self.assertEqual(
            len(self.query("my_work_logs.sql", (3, None, 51)).fetchall()),
            3,
        )
        self.db.execute(
            """
            UPDATE project_members
            SET status = 'inactive', left_at = 300, left_by = 1
            WHERE project_id = 100 AND user_id = 3 AND status = 'active'
            """
        )
        self.assertEqual(
            self.query("my_work_logs.sql", (3, None, 51)).fetchall(),
            [],
            "移出项目后不能继续读取该项目的历史进展记录",
        )

        self.db.execute(
            """
            UPDATE project_members
            SET status = 'active', joined_at = 400, joined_by = 1,
                left_at = NULL, left_by = NULL
            WHERE project_id = 100 AND user_id = 3
            """
        )
        self.db.execute(
            """
            UPDATE user_roles
            SET revoked_at = 500, revoked_by = 1
            WHERE user_id = 3 AND scope_type = 'project'
              AND scope_id = 100 AND revoked_at IS NULL
            """
        )
        self.assertEqual(
            self.query("my_work_logs.sql", (3, None, 51)).fetchall(),
            [],
            "撤销 Project Scope 后不能继续读取历史进展记录",
        )


if __name__ == "__main__":
    unittest.main()
