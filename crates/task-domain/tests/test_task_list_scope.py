from pathlib import Path
import sqlite3
import unittest


ROOT = Path(__file__).parents[2]
MIGRATIONS = ROOT / "task-worker" / "migrations"
QUERY = ROOT / "task-domain" / "queries" / "task_list.sql"


class TaskListScopeTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.row_factory = sqlite3.Row
        self.db.execute("PRAGMA foreign_keys = ON")
        self.db.executescript((MIGRATIONS / "0001_identity.sql").read_text(encoding="utf-8"))
        self.db.executemany(
            "INSERT INTO users(id, username, username_normalized, display_name, password_hash, status, force_password_reset, created_at, updated_at) "
            "VALUES (?, ?, ?, ?, 'test-hash', 'active', 0, 100, 100)",
            [
                (1, "team_reader", "team_reader", "团队成员"),
                (2, "project_reader", "project_reader", "项目成员"),
                (3, "other_team", "other_team", "其他团队成员"),
                (4, "admin", "admin", "系统管理员"),
                (5, "no_access", "no_access", "无任务权限用户"),
                (6, "project_only", "project_only", "仅项目成员"),
            ],
        )
        self.db.executescript((MIGRATIONS / "0002_organization_rbac.sql").read_text(encoding="utf-8"))
        self.db.executescript((MIGRATIONS / "0003_task_domain.sql").read_text(encoding="utf-8"))
        self.db.executemany(
            "INSERT INTO teams(id, team_key, name, created_by, created_at, updated_at) VALUES (?, ?, ?, 1, 100, 100)",
            [(10, "engineering", "研发团队"), (11, "operations", "运营团队")],
        )
        self.db.executemany(
            "INSERT INTO projects(id, team_id, project_key, name, created_by, created_at, updated_at) VALUES (?, ?, ?, ?, 1, 100, 100)",
            [(20, 10, "alpha", "项目 Alpha"), (21, 11, "beta", "项目 Beta")],
        )
        self.db.executemany(
            "INSERT INTO team_members(team_id, user_id, joined_at) VALUES (?, ?, 100)",
            [(10, 1), (10, 2), (11, 3)],
        )
        self.db.executemany(
            "INSERT INTO project_members(project_id, user_id, joined_at) VALUES (?, ?, 100)",
            [(20, 1), (20, 2), (21, 3), (20, 6)],
        )
        self.db.executemany(
            "INSERT INTO user_roles(user_id, role_id, scope_type, scope_id, granted_by, created_at) VALUES (?, ?, ?, ?, 4, 100)",
            [
                (1, 4, "team", 10),
                (2, 6, "project", 20),
                (3, 4, "team", 11),
                (4, 1, "global", None),
                (6, 6, "project", 20),
            ],
        )
        self.db.executemany(
            """
            INSERT INTO tasks(
                task_no, title, team_id, project_id, creator_id, assignee_id,
                source, status, priority, progress, version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, 'self_created', 'todo', 'normal', 0, 1, 100, ?)
            """,
            [
                ("TW-1", "项目任务", 10, 20, 1, 1, 300),
                ("TW-2", "团队任务", 10, None, 1, 1, 200),
                ("TW-3", "其他团队任务", 11, 21, 3, 3, 100),
            ],
        )
        self.query = QUERY.read_text(encoding="utf-8")

    def tearDown(self):
        self.db.close()

    def list_tasks(self, actor_id, **overrides):
        params = {
            "actor_id": actor_id,
            "team_id": None,
            "project_id": None,
            "assignee_id": None,
            "status": None,
            "cursor_updated_at": None,
            "cursor_id": None,
            "limit": 50,
        }
        params.update(overrides)
        return self.db.execute(
            self.query,
            (
                params["actor_id"],
                params["team_id"],
                params["project_id"],
                params["assignee_id"],
                params["status"],
                params["cursor_updated_at"],
                params["cursor_id"],
                params["limit"],
            ),
        ).fetchall()

    def test_team_scope_reads_all_tasks_in_the_authorized_team(self):
        rows = self.list_tasks(1)
        self.assertEqual([row["task_no"] for row in rows], ["TW-1", "TW-2"])

    def test_project_scope_reads_only_project_tasks_and_requires_team_membership(self):
        rows = self.list_tasks(2)
        self.assertEqual([row["task_no"] for row in rows], ["TW-1"])
        self.assertEqual(self.list_tasks(6), [])

    def test_team_scope_does_not_leak_tasks_from_another_team(self):
        rows = self.list_tasks(3)
        self.assertEqual([row["task_no"] for row in rows], ["TW-3"])

    def test_global_system_admin_reads_all_active_unarchived_tasks(self):
        rows = self.list_tasks(4)
        self.assertEqual([row["task_no"] for row in rows], ["TW-1", "TW-2", "TW-3"])

    def test_user_without_task_read_grant_sees_no_tasks(self):
        self.assertEqual(self.list_tasks(5), [])

    def test_inactive_user_sees_no_tasks_even_if_grant_remains(self):
        self.db.execute("UPDATE users SET status='disabled' WHERE id=1")
        self.assertEqual(self.list_tasks(1), [])

    def test_revoked_project_membership_removes_project_scope_access(self):
        self.db.execute(
            "UPDATE project_members SET status='inactive', left_at=200 WHERE project_id=20 AND user_id=2"
        )
        self.assertEqual(self.list_tasks(2), [])

    def test_filters_and_stable_cursor_pagination(self):
        first_page = self.list_tasks(1, team_id=10, limit=1)
        self.assertEqual([row["task_no"] for row in first_page], ["TW-1"])
        second_page = self.list_tasks(
            1,
            team_id=10,
            cursor_updated_at=first_page[0]["updated_at"],
            cursor_id=first_page[0]["id"],
            limit=1,
        )
        self.assertEqual([row["task_no"] for row in second_page], ["TW-2"])
        project_rows = self.list_tasks(1, project_id=20, status="todo")
        self.assertEqual([row["task_no"] for row in project_rows], ["TW-1"])



    def test_archived_team_is_not_visible_to_team_member(self):
        self.db.execute("UPDATE teams SET status='archived' WHERE id=10")
        self.assertEqual(self.list_tasks(1), [])

    def test_archived_project_is_not_visible_through_project_scope(self):
        self.db.execute("UPDATE projects SET status='archived' WHERE id=20")
        self.assertEqual(self.list_tasks(2), [])

if __name__ == "__main__":
    unittest.main()
