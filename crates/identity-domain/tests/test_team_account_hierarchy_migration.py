from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"


class TeamAccountHierarchyMigrationTests(unittest.TestCase):
    """验证团队经理、主管、组长的逐级账号创建 RBAC 种子数据。"""

    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        for migration in (
            "0001_identity.sql",
            "0002_organization_rbac.sql",
            "0005_permission_delegations.sql",
        ):
            self.db.executescript((MIGRATIONS / migration).read_text(encoding="utf-8"))

    def tearDown(self):
        self.db.close()

    def role_permissions(self, role_id):
        return {
            row[0]
            for row in self.db.execute(
                """
                SELECT p.permission_key
                FROM role_permissions rp
                JOIN permissions p ON p.id = rp.permission_id
                WHERE rp.role_id = ?
                """,
                (role_id,),
            )
        }

    def role(self, role_id):
        return self.db.execute(
            "SELECT role_key, scope_type FROM roles WHERE id = ?",
            (role_id,),
        ).fetchone()

    def test_team_management_roles_have_stable_team_scope(self):
        self.assertEqual(self.role(7), ("team_manager", "team"))
        self.assertEqual(self.role(8), ("team_supervisor", "team"))
        self.assertEqual(self.role(3), ("team_leader", "team"))
        self.assertEqual(self.role(4), ("team_member", "team"))

    def test_team_manager_can_create_only_the_next_hierarchy_level(self):
        permissions = self.role_permissions(7)
        self.assertTrue(
            {
                "user:read:team",
                "user:create:direct_report",
                "team:manage",
                "role:assign:team_supervisor",
            }.issubset(permissions)
        )
        self.assertNotIn("role:assign:team_leader", permissions)
        self.assertNotIn("role:assign:team_member", permissions)

    def test_team_supervisor_can_create_team_leader_but_not_manager_or_member(self):
        permissions = self.role_permissions(8)
        self.assertTrue(
            {
                "user:read:team",
                "user:create:direct_report",
                "role:assign:team_leader",
            }.issubset(permissions)
        )
        self.assertNotIn("team:manage", permissions)
        self.assertNotIn("role:assign:team_supervisor", permissions)
        self.assertNotIn("role:assign:team_member", permissions)

    def test_team_leader_can_create_member_without_team_admin_permission(self):
        permissions = self.role_permissions(3)
        self.assertTrue(
            {
                "user:read:team",
                "user:create:direct_report",
                "role:assign:team_member",
            }.issubset(permissions)
        )
        self.assertNotIn("team:manage", permissions)
        self.assertNotIn("role:assign:team_leader", permissions)
        self.assertNotIn("role:assign:team_supervisor", permissions)

    def test_hierarchy_assignment_permissions_are_not_delegable(self):
        rows = self.db.execute(
            """
            SELECT permission_key, scope_type, delegable
            FROM permissions
            WHERE permission_key IN (
                'role:assign:team_member',
                'role:assign:team_leader',
                'role:assign:team_supervisor'
            )
            ORDER BY permission_key
            """
        ).fetchall()
        self.assertEqual(
            rows,
            [
                ("role:assign:team_leader", "team", 0),
                ("role:assign:team_member", "team", 0),
                ("role:assign:team_supervisor", "team", 0),
            ],
        )

    def test_every_seeded_team_role_permission_has_matching_scope(self):
        invalid = self.db.execute(
            """
            SELECT r.role_key, p.permission_key, r.scope_type, p.scope_type
            FROM role_permissions rp
            JOIN roles r ON r.id = rp.role_id
            JOIN permissions p ON p.id = rp.permission_id
            WHERE r.id IN (3, 4, 7, 8)
              AND r.scope_type != p.scope_type
            ORDER BY r.id, p.id
            """
        ).fetchall()
        self.assertEqual(invalid, [])


if __name__ == "__main__":
    unittest.main()
