from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"
QUERIES = Path(__file__).parents[1] / "queries"


class OrganizationDirectoryQueryTests(unittest.TestCase):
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
            "0011_audit_export.sql",
            "0012_account_status_audit.sql",
            "0013_organization_resource_lifecycle.sql",
            "0014_pending_account_team_membership.sql",
        ):
            self.db.executescript((MIGRATIONS / migration).read_text(encoding="utf-8"))
        self.db.executemany(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, auth_version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, 'test-only-hash', 'active', 0, 0, 100, 100)
            """,
            [
                (1, "team-reader", "team-reader", "团队读取者"),
                (2, "member", "member", "普通成员"),
                (3, "admin", "admin", "系统管理员"),
                (4, "project-reader", "project-reader", "项目读取者"),
            ],
        )
        self.db.executemany(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, manager_id, auth_version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, 'test-only-hash', 'active', 0, ?, 0, 100, 100)
            """,
            [
                (5, "team-only", "team-only", "仅团队成员", None),
                (6, "direct-report", "direct-report", "直属下级候选", 1),
            ],
        )
        self.db.executemany(
            """
            INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at)
            VALUES (?, ?, ?, 3, 100, 100)
            """,
            [(10, "team-a", "团队 A"), (20, "team-b", "团队 B")],
        )
        self.db.executemany(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (?, ?, 100)",
            [(10, 1), (10, 2), (10, 4), (10, 5), (20, 3)],
        )
        self.db.executemany(
            """
            INSERT INTO projects (id, team_id, project_key, name, created_by, created_at, updated_at)
            VALUES (?, ?, ?, ?, 3, 100, 100)
            """,
            [(100, 10, "project-a", "项目 A"), (200, 20, "project-b", "项目 B")],
        )
        self.db.executemany(
            "INSERT INTO project_members (project_id, user_id, joined_at) VALUES (?, ?, 100)",
            [(100, 1), (100, 2), (100, 4), (200, 3)],
        )
        self.grant_permission("team_leader", "task:read", "team")
        self.grant_permission("project_leader", "task:read:project", "project")
        self.grant_permission("system_admin", "system:admin", "global")
        self.grant_role(1, "team_leader", "team", 10)
        self.grant_role(3, "system_admin", "global", None)
        self.grant_role(4, "project_leader", "project", 100)
        self.grant_permission("team_manager", "team:manage", "team")
        self.grant_role(5, "team_manager", "team", 10)
        self.db.execute(
            """
            INSERT INTO team_members (
                team_id, user_id, status, joined_at, left_at, joined_by, left_by
            ) VALUES (10, 6, 'inactive', 100, 200, 1, 1)
            """
        )
        self.db.execute(
            """
            INSERT INTO project_members (
                project_id, user_id, status, joined_at, left_at, joined_by, left_by
            ) VALUES (100, 5, 'inactive', 100, 200, 1, 1)
            """
        )
        self.db.commit()

    def tearDown(self):
        self.db.close()

    def grant_permission(self, role_key, permission_key, scope_type):
        self.db.execute(
            """
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id, created_at)
            SELECT r.id, p.id, 100
            FROM roles r CROSS JOIN permissions p
            WHERE r.role_key = ? AND p.permission_key = ? AND p.scope_type = ?
            """,
            (role_key, permission_key, scope_type),
        )

    def grant_role(self, user_id, role_key, scope_type, scope_id):
        self.db.execute(
            """
            INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at)
            SELECT ?, id, ?, ?, 3, 100 FROM roles WHERE role_key = ?
            """,
            (user_id, scope_type, scope_id, role_key),
        )

    def query(self, path, params):
        return self.db.execute(
            (QUERIES / path).read_text(encoding="utf-8"),
            params,
        )

    def add_user_directory_fixtures(self):
        self.db.executemany(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, manager_id, auth_version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, 'test-only-hash', ?, 0, ?, 0, 100, 100)
            """,
            [
                (7, "direct-report-7", "direct-report-7", "直属下级", "active", 1),
                (8, "indirect-report", "indirect-report", "间接下级", "active", 7),
                (9, "cross-team-report", "cross-team-report", "跨团队直属下级", "active", 1),
                (10, "disabled-report", "disabled-report", "已禁用直属下级", "active", 1),
            ],
        )
        self.db.executemany(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (?, ?, 100)",
            [(10, 7), (10, 8), (20, 9), (10, 10)],
        )
        # 先以 active 状态加入团队，再禁用账号；既有成员关系保留供管理目录审查。
        self.db.execute("UPDATE users SET status = 'disabled' WHERE id = 10")
        self.db.commit()

    def test_admin_user_directory_requires_global_read_permission_and_paginates_in_sql(self):
        self.add_user_directory_fixtures()
        first_page = self.query(
            "user_directory_admin.sql",
            (3, None, None, None, 2),
        ).fetchall()
        self.assertEqual([row[0] for row in first_page], [10, 9])

        second_page = self.query(
            "user_directory_admin.sql",
            (3, None, None, first_page[-1][0], 2),
        ).fetchall()
        self.assertEqual([row[0] for row in second_page], [8, 7])

        self.assertEqual(
            [row[0] for row in self.query(
                "user_directory_admin.sql",
                (3, "disabled", None, None, 10),
            ).fetchall()],
            [10],
        )
        self.assertEqual(
            [row[0] for row in self.query(
                "user_directory_admin.sql",
                (3, None, "direct-report", None, 10),
            ).fetchall()],
            [8, 7, 6],
        )
        self.assertEqual(
            self.query("user_directory_admin.sql", (1, None, None, None, 10)).fetchall(),
            [],
        )

    def test_manager_user_directory_is_limited_to_direct_reports_and_authorized_team(self):
        self.add_user_directory_fixtures()
        rows = self.query(
            "user_directory_manager.sql",
            (1, 10, None, None, None, 10),
        ).fetchall()
        self.assertEqual(
            [(row[0], row[4]) for row in rows],
            [(10, 1), (7, 1)],
        )
        self.assertEqual(
            [row[0] for row in self.query(
                "user_directory_manager.sql",
                (1, 10, "disabled", None, None, 10),
            ).fetchall()],
            [10],
        )
        self.assertEqual(
            [row[0] for row in self.query(
                "user_directory_manager.sql",
                (1, 10, None, "direct-report", None, 10),
            ).fetchall()],
            [7],
        )
        self.assertEqual(
            self.query("user_directory_manager.sql", (1, 20, None, None, None, 10)).fetchall(),
            [],
        )
        self.assertEqual(
            self.query("user_directory_manager.sql", (2, 10, None, None, None, 10)).fetchall(),
            [],
        )

    def test_team_directory_is_limited_to_members_or_global_admin(self):
        self.assertEqual(
            [row[0] for row in self.query("team_list.sql", (1,)).fetchall()],
            [10],
        )
        self.assertEqual(
            [row[0] for row in self.query("team_list.sql", (3,)).fetchall()],
            [10, 20],
        )

    def test_project_directory_uses_team_or_project_read_scope(self):
        self.assertEqual(
            [row[0] for row in self.query("project_list.sql", (1,)).fetchall()],
            [100],
        )
        self.assertEqual(
            [row[0] for row in self.query("project_list.sql", (4,)).fetchall()],
            [100],
        )
        self.assertEqual(
            self.query("project_list.sql", (2,)).fetchall(),
            [],
        )
        self.assertEqual(
            [row[0] for row in self.query("project_list.sql", (3,)).fetchall()],
            [100, 200],
        )

    def test_team_members_directory_requires_team_read_scope(self):
        self.assertEqual(
            [row[0] for row in self.query("team_members_list.sql", (10, 1)).fetchall()],
            [5, 1, 2, 4],
        )
        self.assertEqual(
            [row[0] for row in self.query("team_members_list.sql", (10, 3)).fetchall()],
            [5, 1, 2, 4],
        )
        self.assertEqual(
            self.query("team_members_list.sql", (20, 1)).fetchall(),
            [],
        )

    def test_project_members_directory_requires_team_and_project_scope(self):
        self.assertEqual(
            [row[0] for row in self.query("project_members_list.sql", (100, 4)).fetchall()],
            [1, 2, 4],
        )
        self.assertEqual(
            [row[0] for row in self.query("project_members_list.sql", (100, 1)).fetchall()],
            [1, 2, 4],
        )
        self.assertEqual(
            [row[0] for row in self.query("project_members_list.sql", (100, 3)).fetchall()],
            [1, 2, 4],
        )
        self.db.execute(
            "UPDATE team_members SET status='inactive', left_at=200, left_by=3 "
            "WHERE team_id=10 AND user_id=4"
        )
        self.assertEqual(
            self.query("project_members_list.sql", (100, 4)).fetchall(),
            [],
        )


    def test_team_membership_candidates_require_management_scope_and_direct_report(self):
        self.assertEqual(
            [row[0] for row in self.query(
                "team_membership_candidates.sql", (1, 10)
            ).fetchall()],
            [6],
        )
        self.assertEqual(
            self.query("team_membership_candidates.sql", (2, 10)).fetchall(),
            [],
        )
        self.assertEqual(
            self.query("team_membership_candidates.sql", (1, 20)).fetchall(),
            [],
        )
        self.assertEqual(
            [row[0] for row in self.query(
                "team_membership_candidates.sql", (3, 10)
            ).fetchall()],
            [6],
        )
        self.db.execute("UPDATE users SET status='disabled' WHERE id=6")
        self.assertEqual(
            self.query("team_membership_candidates.sql", (1, 10)).fetchall(),
            [],
        )

    def test_project_membership_candidates_require_project_management_and_team_membership(self):
        self.assertEqual(
            [row[0] for row in self.query(
                "project_membership_candidates.sql", (4, 100)
            ).fetchall()],
            [5],
        )
        self.assertEqual(
            self.query("project_membership_candidates.sql", (2, 100)).fetchall(),
            [],
        )
        self.assertEqual(
            [row[0] for row in self.query(
                "project_membership_candidates.sql", (3, 100)
            ).fetchall()],
            [5],
        )
        self.db.execute(
            "UPDATE team_members SET status='inactive', left_at=300, left_by=1 "
            "WHERE team_id=10 AND user_id=5"
        )
        self.assertEqual(
            self.query("project_membership_candidates.sql", (4, 100)).fetchall(),
            [],
        )


    def test_archived_project_visibility_respects_active_team_manager_and_global_admin(self):
        # User 5 is an active Team 10 manager with no project-scoped role or project membership.
        self.db.execute(
            "UPDATE projects SET status='archived', archived_by=3, updated_at=300, version=version + 1 "
            "WHERE id=100 AND status='active'"
        )
        self.assertEqual(
            [row[0] for row in self.query("project_list_archived_admin.sql", (5,)).fetchall()],
            [100],
            "team manager may see a project archived within their still-active team",
        )
        self.assertEqual(
            [row[0] for row in self.query("project_list_archived_admin.sql", (3,)).fetchall()],
            [100],
        )

        # Team archive cascades remaining active projects and revokes the manager's team Scope.
        self.db.execute(
            "INSERT INTO projects (id, team_id, project_key, name, created_by, created_at, updated_at) "
            "VALUES (101, 10, 'project-a-child', '项目 A 子项目', 3, 100, 100)"
        )
        self.db.execute(
            "UPDATE team_members SET status='active', joined_at=100 WHERE team_id=10 AND user_id=4"
        )
        self.db.execute(
            "UPDATE teams SET status='archived', archived_by=3, updated_at=400, version=version + 1 "
            "WHERE id=10 AND status='active'"
        )
        self.assertEqual(
            [row[0] for row in self.query("project_list_archived_admin.sql", (3,)).fetchall()],
            [100, 101],
            "system admin must still see archived child projects after team cascade archive",
        )
        self.assertEqual(
            self.query("project_list_archived_admin.sql", (5,)).fetchall(),
            [],
            "former team manager must lose archived project visibility after team archive revokes Scope",
        )

if __name__ == "__main__":
    unittest.main()
