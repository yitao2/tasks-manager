from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"


class TaskPermissionMigrationTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        for migration in (
            "0001_identity.sql",
            "0002_organization_rbac.sql",
            "0003_task_domain.sql",
            "0004_task_management_permissions.sql",
        ):
            self.db.executescript((MIGRATIONS / migration).read_text(encoding="utf-8"))

    def tearDown(self):
        self.db.close()

    def permissions_for(self, role_key):
        return {
            row[0]
            for row in self.db.execute(
                """
                SELECT p.permission_key
                FROM roles r
                JOIN role_permissions rp ON rp.role_id = r.id
                JOIN permissions p ON p.id = rp.permission_id
                WHERE r.role_key = ?
                """,
                (role_key,),
            )
        }

    def test_team_leader_can_manage_tasks_in_its_team_scope(self):
        self.assertIn("task:manage", self.permissions_for("team_leader"))
        self.assertIn("task:reopen", self.permissions_for("team_leader"))

    def test_project_leader_can_review_tasks_in_its_project_scope(self):
        self.assertIn("task:review", self.permissions_for("project_leader"))
        self.assertIn("task:reopen:project", self.permissions_for("project_leader"))
        self.assertIn("task:read:project", self.permissions_for("project_leader"))

    def test_regular_members_do_not_receive_management_or_review_permissions(self):
        self.assertNotIn("task:manage", self.permissions_for("team_member"))
        self.assertNotIn("task:review", self.permissions_for("project_member"))
        self.assertNotIn("task:reopen:project", self.permissions_for("project_member"))

    def test_new_permissions_match_their_resource_scope(self):
        scopes = dict(
            self.db.execute(
                "SELECT permission_key, scope_type FROM permissions WHERE permission_key IN ('task:manage', 'task:review', 'task:reopen:project')"
            )
        )
        self.assertEqual(scopes, {"task:manage": "team", "task:review": "project", "task:reopen:project": "project"})


if __name__ == "__main__":
    unittest.main()
