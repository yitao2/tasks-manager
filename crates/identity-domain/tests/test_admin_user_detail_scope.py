from pathlib import Path
import re
import sqlite3
import unittest


CRATES_DIR = Path(__file__).parents[2]
MIGRATIONS_DIR = CRATES_DIR / "task-worker" / "migrations"
AUDIT_API = CRATES_DIR / "task-worker" / "src" / "audit_api.rs"


def extract_global_permission_query(source: str) -> str:
    """提取 Worker has_global_audit_permission 实际执行的 SQL。"""
    pattern = re.compile(r'\.prepare\(\s*"((?:\\.|[^"\\])*)"', re.DOTALL)
    for match in pattern.finditer(source):
        statement = re.sub(r"\\\s*\n\s*", " ", match.group(1))
        if statement.lstrip().startswith(
            "SELECT 1 AS allowed FROM user_roles ur"
        ):
            return statement
    raise AssertionError("未能从正式 Worker audit_api.rs 提取全局权限 SQL")


class AdminUserDetailPermissionRecheckTests(unittest.TestCase):
    """验证管理员详情多查询结束后的权限复核会拒绝已撤销权限。"""

    @classmethod
    def setUpClass(cls):
        cls.permission_sql = extract_global_permission_query(
            AUDIT_API.read_text(encoding="utf-8")
        )

    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.row_factory = sqlite3.Row
        self.db.execute("PRAGMA foreign_keys = ON")
        for migration in sorted(MIGRATIONS_DIR.glob("*.sql")):
            self.db.executescript(migration.read_text(encoding="utf-8"))

        self.db.executemany(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, auth_version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, 'test-only-hash', 'active', 0, 0, 100, 100)
            """,
            [
                (1, "admin", "admin", "系统管理员"),
                (2, "target", "target", "目标成员"),
            ],
        )
        self.db.execute(
            """
            INSERT INTO user_roles (
                user_id, role_id, scope_type, scope_id, granted_by, created_at
            ) VALUES (1, 1, 'global', NULL, 1, 100)
            """
        )
        self.db.commit()

    def tearDown(self):
        self.db.close()

    def has_permission(self, actor_id: int, permission_key: str) -> bool:
        row = self.db.execute(
            self.permission_sql,
            (actor_id, permission_key),
        ).fetchone()
        return row is not None and row["allowed"] == 1

    def has_team_permission(self, actor_id: int, team_id: int, permission_key: str) -> bool:
        row = self.db.execute(
            """
            SELECT EXISTS (
                SELECT 1
                FROM user_roles ur
                JOIN roles r ON r.id = ur.role_id AND r.scope_type = 'team'
                JOIN role_permissions rp ON rp.role_id = r.id
                JOIN permissions p ON p.id = rp.permission_id
                    AND p.scope_type = 'team'
                JOIN team_members tm ON tm.team_id = ur.scope_id
                    AND tm.user_id = ur.user_id AND tm.status = 'active'
                WHERE ur.user_id = ?
                  AND ur.scope_type = 'team'
                  AND ur.scope_id = ?
                  AND ur.revoked_at IS NULL
                  AND p.permission_key = ?
            ) AS allowed
            """,
            (actor_id, team_id, permission_key),
        ).fetchone()
        return row is not None and row["allowed"] == 1

    def read_account_associations(self):
        """模拟管理员详情在首个权限检查后分多次读取的关联资料。"""
        teams = self.db.execute(
            "SELECT team_id FROM team_members WHERE user_id = 2"
        ).fetchall()
        projects = self.db.execute(
            "SELECT project_id FROM project_members WHERE user_id = 2"
        ).fetchall()
        roles = self.db.execute(
            "SELECT role_id, scope_type, scope_id FROM user_roles WHERE user_id = 2"
        ).fetchall()
        return teams, projects, roles

    def test_revoked_global_permission_is_denied_at_final_response_check(self):
        # 首次读取权限通过，目标资料与关联资料可以开始读取。
        self.assertTrue(self.has_permission(1, "user:read:all"))
        self.db.execute(
            "INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at) "
            "VALUES (10, 'detail-team', '详情团队', 1, 100, 100)"
        )
        self.db.execute(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (10, 2, 100)"
        )
        self.db.commit()
        associations = self.read_account_associations()
        self.assertEqual(len(associations[0]), 1)

        # 模拟在关联查询期间由另一请求撤销管理员读取授权。
        self.db.execute(
            """
            UPDATE user_roles
            SET revoked_at = 200, revoked_by = 1
            WHERE user_id = 1
              AND role_id = 1
              AND scope_type = 'global'
              AND scope_id IS NULL
              AND revoked_at IS NULL
            """
        )
        self.db.commit()

        # Worker 在序列化/返回详情前调用同一个权限查询；撤销后必须拒绝。
        self.assertFalse(self.has_permission(1, "user:read:all"))

    def test_disabled_actor_is_denied_at_final_response_check(self):
        self.assertTrue(self.has_permission(1, "user:read:all"))
        self.db.execute("UPDATE users SET status = 'disabled' WHERE id = 1")
        self.db.commit()
        self.assertFalse(self.has_permission(1, "user:read:all"))

    def test_team_manager_scope_does_not_grant_global_account_detail(self):
        # 使用独立的团队经理，避免继承 setUp 中系统管理员账号的全局权限。
        self.db.execute(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, auth_version, created_at, updated_at
            ) VALUES (3, 'team-manager', 'team-manager', '团队经理',
                      'test-only-hash', 'active', 0, 0, 100, 100)
            """
        )
        self.db.execute(
            """
            INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at)
            VALUES (10, 'manager-team', '经理团队', 1, 100, 100)
            """
        )
        self.db.execute(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (10, 3, 100)"
        )
        manager_role = self.db.execute(
            "SELECT id FROM roles WHERE role_key = 'team_manager'"
        ).fetchone()
        self.db.execute(
            """
            INSERT INTO user_roles (
                user_id, role_id, scope_type, scope_id, granted_by, created_at
            ) VALUES (3, ?, 'team', 10, 1, 100)
            """,
            (manager_role["id"],),
        )
        self.db.commit()
        self.assertTrue(
            self.has_team_permission(3, 10, "user:read:team"),
            "团队经理在有效 Team Scope 内应拥有 user:read:team",
        )
        # Worker 管理员详情的全局权限查询必须拒绝仅持有 Team Scope 的操作者。
        self.assertFalse(self.has_permission(3, "user:read:all"))


if __name__ == "__main__":
    unittest.main()
