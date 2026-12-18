from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"
IDENTITY_MIGRATION = MIGRATIONS / "0001_identity.sql"
ORG_RBAC_MIGRATION = MIGRATIONS / "0002_organization_rbac.sql"


class OrganizationRbacMigrationTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        self.db.executescript(IDENTITY_MIGRATION.read_text(encoding="utf-8"))
        self.db.executescript(ORG_RBAC_MIGRATION.read_text(encoding="utf-8"))
        self.db.executemany(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, auth_version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, 'test-only-hash', 'active', 0, 0, 100, 100)
            """,
            [(1, "admin", "admin", "管理员"), (2, "leader", "leader", "负责人"),
             (3, "member", "member", "成员"), (4, "other", "other", "其他成员")],
        )
        self.db.execute(
            "INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at) "
            "VALUES (10, 'engineering', '研发团队', 1, 100, 100)"
        )
        self.db.execute(
            "INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at) "
            "VALUES (20, 'operations', '运营团队', 1, 100, 100)"
        )
        self.db.executemany(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (?, ?, 100)",
            [(10, 2), (10, 3), (20, 4)],
        )
        self.db.execute(
            "INSERT INTO projects (id, team_id, project_key, name, created_by, created_at, updated_at) "
            "VALUES (100, 10, 'alpha', '项目 Alpha', 1, 100, 100)"
        )
        self.db.execute(
            "INSERT INTO project_members (project_id, user_id, joined_at) VALUES (100, 3, 100)"
        )

    def tearDown(self):
        self.db.close()

    def insert_user(self, user_id, username, normalized, **overrides):
        values = {
            "id": user_id,
            "username": username,
            "username_normalized": normalized,
            "display_name": username,
            "password_hash": "test-only-hash",
            "status": "pending",
            "force_password_reset": 1,
            "auth_version": 0,
            "created_at": 200,
            "updated_at": 200,
        }
        values.update(overrides)
        columns = ", ".join(values)
        placeholders = ", ".join("?" for _ in values)
        self.db.execute(
            f"INSERT INTO users ({columns}) VALUES ({placeholders})",
            tuple(values.values()),
        )

    def grant(self, user_id, role_id, scope_type, scope_id, granted_by=1):
        return self.db.execute(
            """
            INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at)
            VALUES (?, ?, ?, ?, ?, 200)
            """,
            (user_id, role_id, scope_type, scope_id, granted_by),
        )

    def test_normalized_roles_are_the_only_role_source(self):
        for table in ("users", "team_members", "project_members"):
            columns = {
                row[1] for row in self.db.execute(f"PRAGMA table_info({table})")
            }
            self.assertNotIn("global_role", columns)
            self.assertNotIn("role", columns)
        self.assertEqual(
            self.db.execute("SELECT count(*) FROM roles").fetchone()[0], 6
        )
        self.assertGreater(
            self.db.execute("SELECT count(*) FROM permissions").fetchone()[0], 0
        )

    def test_team_leader_role_requires_active_team_membership_and_matching_scope(self):
        self.grant(2, 3, "team", 10)
        with self.assertRaises(sqlite3.IntegrityError):
            self.grant(4, 3, "team", 10)
        with self.assertRaises(sqlite3.IntegrityError):
            self.grant(2, 3, "team", 20)
        with self.assertRaises(sqlite3.IntegrityError):
            self.grant(2, 3, "project", 100)

    def test_project_role_requires_active_project_membership(self):
        self.grant(3, 5, "project", 100)
        with self.assertRaises(sqlite3.IntegrityError):
            self.grant(2, 5, "project", 100)
        with self.assertRaises(sqlite3.IntegrityError):
            self.grant(3, 5, "team", 10)

    def test_global_role_requires_null_scope(self):
        self.grant(1, 1, "global", None)
        with self.assertRaises(sqlite3.IntegrityError):
            self.grant(1, 1, "team", 10)
        with self.assertRaises(sqlite3.IntegrityError):
            self.grant(1, 1, "global", 10)

    def test_active_role_assignment_is_unique_but_can_be_regranted_after_revocation(self):
        self.grant(2, 3, "team", 10)
        with self.assertRaises(sqlite3.IntegrityError):
            self.grant(2, 3, "team", 10)
        self.db.execute(
            "UPDATE user_roles SET revoked_at = 250 WHERE user_id = 2 AND role_id = 3"
        )
        self.grant(2, 3, "team", 10)
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM user_roles WHERE user_id=2 AND role_id=3"
            ).fetchone()[0],
            2,
        )

    def test_role_permission_scope_must_match_role_scope(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO role_permissions (role_id, permission_id, created_at) VALUES (3, 15, 100)"
            )

    def test_membership_is_separate_from_role_assignment(self):
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM user_roles WHERE user_id=2 AND scope_id=10"
            ).fetchone()[0],
            0,
        )
        self.grant(2, 3, "team", 10)
        self.db.execute(
            "UPDATE team_members SET status='inactive', left_at=300 "
            "WHERE team_id=10 AND user_id=2"
        )
        # 角色授予保留审计历史；有效授权查询必须同时要求成员关系 active。
        active_grant = self.db.execute(
            """
            SELECT count(*)
            FROM user_roles ur
            JOIN team_members tm
              ON tm.team_id=ur.scope_id AND tm.user_id=ur.user_id AND tm.status='active'
            WHERE ur.user_id=2 AND ur.role_id=3 AND ur.revoked_at IS NULL
            """
        ).fetchone()[0]
        self.assertEqual(active_grant, 0)

    def test_one_user_can_belong_to_multiple_teams_without_role_duplication(self):
        self.db.execute(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (20, 2, 300)"
        )
        self.grant(2, 3, "team", 10)
        self.grant(2, 4, "team", 20)
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM team_members WHERE user_id=2 AND status='active'"
            ).fetchone()[0],
            2,
        )

    def test_role_assignment_rejects_mutating_its_authority_identity(self):
        self.grant(2, 3, "team", 10)
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "UPDATE user_roles SET role_id=4 WHERE user_id=2 AND role_id=3"
            )

    def test_team_and_project_memberships_are_unique(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (10, 2, 300)"
            )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO project_members (project_id, user_id, joined_at) VALUES (100, 3, 300)"
            )


    def test_account_membership_role_and_audit_are_one_atomic_unit(self):
        self.grant(2, 3, "team", 10)
        self.db.commit()
        self.db.execute("BEGIN")
        self.insert_user(
            5, "new.member", "new.member", manager_id=2, created_by=2,
            status="pending", force_password_reset=1
        )
        self.db.execute(
            "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) "
            "VALUES (5, 2, 'global', NULL, 2, 200)"
        )
        self.db.execute(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (10, 5, 200)"
        )
        self.db.execute(
            "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) "
            "VALUES (5, 4, 'team', 10, 2, 200)"
        )
        self.db.execute(
            """
            INSERT INTO audit_logs (
                actor_id, action, target_type, target_id, summary, metadata_json, created_at
            ) VALUES (2, 'account.created', 'user', 5, '创建成员账号',
                json_object('team_id', 10, 'role_key', 'team_member'), 200)
            """
        )
        self.db.commit()
        self.assertEqual(
            self.db.execute(
                "SELECT manager_id, created_by, status FROM users WHERE id=5"
            ).fetchone(),
            (2, 2, "pending"),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT role_id, scope_type, scope_id FROM user_roles WHERE user_id=5 ORDER BY role_id"
            ).fetchall(),
            [(2, "global", None), (4, "team", 10)],
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM audit_logs WHERE action='account.created' AND target_id=5"
            ).fetchone()[0],
            1,
        )

    def test_account_creation_rolls_back_if_audit_write_fails(self):
        self.grant(2, 3, "team", 10)
        self.db.execute(
            """
            CREATE TRIGGER reject_account_audit
            BEFORE INSERT ON audit_logs
            WHEN NEW.action = 'account.created'
            BEGIN
                SELECT RAISE(ABORT, 'forced account audit failure');
            END
            """
        )
        self.db.commit()
        self.db.execute("BEGIN")
        self.insert_user(
            5, "new.member", "new.member", manager_id=2, created_by=2,
            status="pending", force_password_reset=1
        )
        self.db.execute(
            "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) "
            "VALUES (5, 2, 'global', NULL, 2, 200)"
        )
        self.db.execute(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (10, 5, 200)"
        )
        self.db.execute(
            "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) "
            "VALUES (5, 4, 'team', 10, 2, 200)"
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                """
                INSERT INTO audit_logs (
                    actor_id, action, target_type, target_id, summary, metadata_json, created_at
                ) VALUES (2, 'account.created', 'user', 5, '创建成员账号', '{}', 200)
                """
            )
        self.db.rollback()
        for table in ("users", "user_roles", "team_members"):
            self.assertEqual(
                self.db.execute(f"SELECT count(*) FROM {table} WHERE id=5" if table == "users" else
                                f"SELECT count(*) FROM {table} WHERE user_id=5").fetchone()[0],
                0,
            )



    def test_task_reopen_permission_has_no_role_grant_until_policy_is_frozen(self):
        grants = self.db.execute(
            """
            SELECT COUNT(*)
            FROM role_permissions rp
            JOIN permissions p ON p.id = rp.permission_id
            WHERE p.permission_key = 'task:reopen'
            """
        ).fetchone()[0]
        self.assertEqual(grants, 0)

if __name__ == "__main__":
    unittest.main()
