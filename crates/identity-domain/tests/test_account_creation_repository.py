from pathlib import Path
import re
import sqlite3
import unittest


CRATES_DIR = Path(__file__).parents[2]
MIGRATIONS_DIR = CRATES_DIR / "task-worker" / "migrations"
ACCOUNT_REPOSITORY = CRATES_DIR / "task-worker" / "src" / "account_repository.rs"


class BatchRejected(RuntimeError):
    """模拟 D1 仓储在 Batch 结果 changes != 1 时返回 Conflict。"""


def prepared_sql(source: str) -> list[str]:
    """从 Rust 源码提取实际传给 D1 prepare 的 SQL 字面量。"""
    pattern = re.compile(r'\.prepare\(\s*"((?:\\.|[^"\\])*)"', re.DOTALL)
    return [match.group(1) for match in pattern.finditer(source)]


class AccountCreationRepositorySqlTests(unittest.TestCase):
    """对照真实 D1AccountCreationRepository SQL 验证 SQLite Batch 语义。"""

    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.row_factory = sqlite3.Row
        self.db.execute("PRAGMA foreign_keys = ON")

        for migration in sorted(MIGRATIONS_DIR.glob("*.sql")):
            self.db.executescript(migration.read_text(encoding="utf-8"))

        self.sql = prepared_sql(ACCOUNT_REPOSITORY.read_text(encoding="utf-8"))
        self.create_user_sql = self._sql("INSERT INTO users (username,")
        self.grant_employee_sql = self._sql(
            "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) "
            "SELECT id, 2,"
        )
        self.membership_sql = self._sql("INSERT INTO team_members (team_id,")
        self.grant_team_role_sql = self._sql(
            "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) "
            "SELECT id, ?,"
        )
        self.audit_sql = self._sql("INSERT INTO audit_logs (actor_id, action, target_type")
        self._seed_users_and_team()
        # 每个用例从已提交的基线状态开始，避免隐式事务与 _create_account 的 BEGIN 嵌套。
        self.db.commit()

    def tearDown(self):
        self.db.close()

    def _sql(self, prefix: str) -> str:
        matches = [statement for statement in self.sql if statement.lstrip().startswith(prefix)]
        self.assertEqual(len(matches), 1, f"expected exactly one prepared SQL statement: {prefix}")
        return matches[0]

    def _seed_users_and_team(self):
        users = [
            (1, "admin", "系统管理员", None, None),
            (2, "manager", "团队经理", 1, 1),
            (3, "supervisor", "团队主管", 2, 1),
            (4, "leader", "团队组长", 3, 1),
        ]
        for user_id, username, display_name, manager_id, created_by in users:
            self.db.execute(
                """
                INSERT INTO users (
                    id, username, username_normalized, display_name, password_hash,
                    status, force_password_reset, manager_id, created_by, auth_version,
                    created_at, updated_at
                ) VALUES (?, ?, ?, ?, 'test-only-hash', 'active', 0, ?, ?, 0, 100, 100)
                """,
                (user_id, username, username, display_name, manager_id, created_by),
            )

        self.db.execute(
            """
            INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at)
            VALUES (10, 'engineering', '研发团队', 1, 100, 100)
            """
        )
        self.db.executemany(
            "INSERT INTO team_members (team_id, user_id, status, joined_at) VALUES (10, ?, 'active', 100)",
            [(2,), (3,), (4,)],
        )

        self.role_ids = {
            row["role_key"]: row["id"]
            for row in self.db.execute("SELECT id, role_key FROM roles")
        }
        grants = [
            (1, self.role_ids["system_admin"], "global", None),
            (2, self.role_ids["team_manager"], "team", 10),
            (3, self.role_ids["team_supervisor"], "team", 10),
            (4, self.role_ids["team_leader"], "team", 10),
        ]
        self.db.executemany(
            """
            INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at)
            VALUES (?, ?, ?, ?, 1, 100)
            """,
            grants,
        )

    def _create_account(
        self,
        *,
        actor_id: int,
        username: str,
        role_key: str,
        scope_role_key: str,
        audit_role_key: str,
        team_id: int | None,
        manager_id: int | None,
        parent_role: str,
        assign_permission: str,
    ) -> int:
        normalized = username.strip().lower()
        display_name = f"测试账号 {username}"
        email = f"{normalized}@example.test"
        password_hash = "test-only-placeholder-hash"
        now = 200
        team = team_id
        manager = manager_id

        self.db.execute("BEGIN")
        try:
            result = self.db.execute(
                self.create_user_sql,
                (
                    username,
                    normalized,
                    email,
                    display_name,
                    password_hash,
                    manager,
                    actor_id,
                    now,
                    now,
                    actor_id,
                    actor_id,
                    team,
                    manager,
                    actor_id,
                    actor_id,
                    team,
                    parent_role,
                    assign_permission,
                    team,
                    team,
                    manager,
                    manager,
                    role_key,
                    team,
                    actor_id,
                ),
            )
            if result.rowcount != 1:
                raise BatchRejected("create user SQL returned changes != 1")

            result = self.db.execute(
                self.grant_employee_sql,
                ("global", None, actor_id, now, normalized, actor_id, now),
            )
            if result.rowcount != 1:
                raise BatchRejected("employee role SQL returned changes != 1")

            if team_id is not None:
                result = self.db.execute(
                    self.membership_sql,
                    (team_id, now, normalized, actor_id, now),
                )
                if result.rowcount != 1:
                    raise BatchRejected("team membership SQL returned changes != 1")

                result = self.db.execute(
                    self.grant_team_role_sql,
                    (
                        self.role_ids[scope_role_key],
                        "team",
                        team_id,
                        actor_id,
                        now,
                        normalized,
                        actor_id,
                        now,
                    ),
                )
                if result.rowcount != 1:
                    raise BatchRejected("scoped role SQL returned changes != 1")

            result = self.db.execute(
                self.audit_sql,
                (
                    actor_id,
                    team_id,
                    audit_role_key,
                    manager_id,
                    now,
                    normalized,
                    actor_id,
                    now,
                ),
            )
            if result.rowcount != 1:
                raise BatchRejected("account.created audit SQL returned changes != 1")

            self.db.commit()
        except Exception:
            self.db.rollback()
            raise

        created = self.db.execute(
            "SELECT id FROM users WHERE username_normalized = ?",
            (normalized,),
        ).fetchone()
        self.assertIsNotNone(created)
        return int(created["id"])

    def _activate_test_account(self, user_id: int):
        # 仅为验证下一个层级的 D1 授权 SQL；不代表生产凭据签发或激活流程。
        self.db.execute(
            "UPDATE users SET status = 'active', force_password_reset = 0 WHERE id = ?",
            (user_id,),
        )
        # 激活步骤是独立的测试前置状态变更；提交后，下一级创建可安全开启自己的事务。
        self.db.commit()

    def test_system_admin_can_create_top_level_team_manager(self):
        created_id = self._create_account(
            actor_id=1,
            username="root-manager",
            role_key="team_manager",
            scope_role_key="team_manager",
            audit_role_key="team_manager",
            team_id=10,
            manager_id=None,
            parent_role="__system_admin_only__",
            assign_permission="__system_admin_only__",
        )

        created = self.db.execute(
            "SELECT status, manager_id, force_password_reset FROM users WHERE id = ?",
            (created_id,),
        ).fetchone()
        self.assertEqual(created["status"], "pending")
        self.assertIsNone(created["manager_id"])
        self.assertEqual(created["force_password_reset"], 1)
        # Pending accounts may hold a preassigned membership, but Session auth restricts them to ChangePassword.
        membership = self.db.execute(
            "SELECT status FROM team_members WHERE team_id = 10 AND user_id = ?",
            (created_id,),
        ).fetchone()
        self.assertEqual(membership[0], "active")
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM user_roles WHERE user_id = ? AND role_id = ? AND scope_type = 'team' AND scope_id = 10 AND revoked_at IS NULL",
                (created_id, self.role_ids["team_manager"]),
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action = 'account.created' AND target_id = ?",
                (created_id,),
            ).fetchone()[0],
            1,
        )

    def test_manager_supervisor_leader_can_create_only_the_next_level(self):
        supervisor_id = self._create_account(
            actor_id=2,
            username="new-supervisor",
            role_key="team_supervisor",
            scope_role_key="team_supervisor",
            audit_role_key="team_supervisor",
            team_id=10,
            manager_id=2,
            parent_role="team_manager",
            assign_permission="role:assign:team_supervisor",
        )
        self._activate_test_account(supervisor_id)

        leader_id = self._create_account(
            actor_id=supervisor_id,
            username="new-leader",
            role_key="team_leader",
            scope_role_key="team_leader",
            audit_role_key="team_leader",
            team_id=10,
            manager_id=supervisor_id,
            parent_role="team_supervisor",
            assign_permission="role:assign:team_leader",
        )
        self._activate_test_account(leader_id)

        member_id = self._create_account(
            actor_id=leader_id,
            username="new-member",
            role_key="member",
            scope_role_key="team_member",
            audit_role_key="team_member",
            team_id=10,
            manager_id=leader_id,
            parent_role="team_leader",
            assign_permission="role:assign:team_member",
        )

        self.assertEqual(
            self.db.execute("SELECT manager_id FROM users WHERE id = ?", (supervisor_id,)).fetchone()[0],
            2,
        )
        self.assertEqual(
            self.db.execute("SELECT manager_id FROM users WHERE id = ?", (leader_id,)).fetchone()[0],
            supervisor_id,
        )
        self.assertEqual(
            self.db.execute("SELECT manager_id FROM users WHERE id = ?", (member_id,)).fetchone()[0],
            leader_id,
        )

    def test_team_leader_cannot_create_a_supervisor(self):
        with self.assertRaises(BatchRejected):
            self._create_account(
                actor_id=4,
                username="forbidden-supervisor",
                role_key="team_supervisor",
                scope_role_key="team_supervisor",
                audit_role_key="team_supervisor",
                team_id=10,
                manager_id=4,
                parent_role="team_manager",
                assign_permission="role:assign:team_supervisor",
            )
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM users WHERE username_normalized = 'forbidden-supervisor'"
            ).fetchone()[0],
            0,
        )

    def test_actor_cannot_override_the_creator_as_new_users_manager(self):
        with self.assertRaises(BatchRejected):
            self._create_account(
                actor_id=2,
                username="wrong-manager",
                role_key="team_supervisor",
                scope_role_key="team_supervisor",
                audit_role_key="team_supervisor",
                team_id=10,
                manager_id=3,
                parent_role="team_manager",
                assign_permission="role:assign:team_supervisor",
            )
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM users WHERE username_normalized = 'wrong-manager'"
            ).fetchone()[0],
            0,
        )

    def test_audit_failure_rolls_back_user_membership_and_role_batch(self):
        self.db.executescript(
            """
            CREATE TRIGGER fail_account_creation_audit
            BEFORE INSERT ON audit_logs
            WHEN NEW.action = 'account.created'
            BEGIN
                SELECT RAISE(ABORT, 'simulated account audit failure');
            END;
            """
        )

        with self.assertRaises(sqlite3.IntegrityError):
            self._create_account(
                actor_id=1,
                username="audit-failure",
                role_key="team_manager",
                scope_role_key="team_manager",
                audit_role_key="team_manager",
                team_id=10,
                manager_id=None,
                parent_role="__system_admin_only__",
                assign_permission="__system_admin_only__",
            )

        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM users WHERE username_normalized = 'audit-failure'"
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute(
                """
                SELECT COUNT(*) FROM team_members tm
                JOIN users u ON u.id = tm.user_id
                WHERE u.username_normalized = 'audit-failure'
                """
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute(
                """
                SELECT COUNT(*) FROM user_roles ur
                JOIN users u ON u.id = ur.user_id
                WHERE u.username_normalized = 'audit-failure'
                """
            ).fetchone()[0],
            0,
        )

    def test_pending_account_membership_cannot_be_reactivated_before_account_activation(self):
        created_id = self._create_account(
            actor_id=1,
            username="pending-manager-rejoin",
            role_key="team_manager",
            scope_role_key="team_manager",
            audit_role_key="team_manager",
            team_id=10,
            manager_id=None,
            parent_role="__system_admin_only__",
            assign_permission="__system_admin_only__",
        )
        self.db.execute(
            "UPDATE team_members SET status='inactive', left_at=300, left_by=1 "
            "WHERE team_id=10 AND user_id=? AND status='active'",
            (created_id,),
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "UPDATE team_members SET status='active', joined_at=400, joined_by=1, "
                "left_at=NULL, left_by=NULL WHERE team_id=10 AND user_id=? AND status='inactive'",
                (created_id,),
            )
        self.assertEqual(
            self.db.execute("SELECT status FROM users WHERE id=?", (created_id,)).fetchone()[0],
            "pending",
        )

    def test_manager_cannot_create_a_subordinate_in_an_unassigned_team_scope(self):
        self.db.execute(
            """
            INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at)
            VALUES (20, 'unassigned', '未授权团队', 1, 100, 100)
            """
        )
        self.db.commit()

        with self.assertRaises(BatchRejected):
            self._create_account(
                actor_id=2,
                username="cross-team-supervisor",
                role_key="team_supervisor",
                scope_role_key="team_supervisor",
                audit_role_key="team_supervisor",
                team_id=20,
                manager_id=2,
                parent_role="team_manager",
                assign_permission="role:assign:team_supervisor",
            )

        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM users WHERE username_normalized = 'cross-team-supervisor'"
            ).fetchone()[0],
            0,
        )

    def test_disabled_manager_cannot_create_a_subordinate(self):
        self.db.execute(
            "UPDATE users SET status = 'disabled', auth_version = auth_version + 1, updated_at = 200 "
            "WHERE id = 2"
        )
        self.db.commit()

        with self.assertRaises(BatchRejected):
            self._create_account(
                actor_id=2,
                username="disabled-manager-child",
                role_key="team_supervisor",
                scope_role_key="team_supervisor",
                audit_role_key="team_supervisor",
                team_id=10,
                manager_id=2,
                parent_role="team_manager",
                assign_permission="role:assign:team_supervisor",
            )

        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM users WHERE username_normalized = 'disabled-manager-child'"
            ).fetchone()[0],
            0,
        )

    def test_system_admin_cannot_create_a_team_manager_in_an_archived_team(self):
        self.db.execute(
            """
            UPDATE teams
            SET status = 'archived', archived_by = 1, updated_at = 200, version = version + 1
            WHERE id = 10
            """
        )
        self.db.commit()

        audit_count_before = self.db.execute(
            "SELECT COUNT(*) FROM audit_logs WHERE action = 'account.created'"
        ).fetchone()[0]

        with self.assertRaises(sqlite3.IntegrityError):
            self._create_account(
                actor_id=1,
                username="archived-team-manager",
                role_key="team_manager",
                scope_role_key="team_manager",
                audit_role_key="team_manager",
                team_id=10,
                manager_id=None,
                parent_role="__system_admin_only__",
                assign_permission="__system_admin_only__",
            )

        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM users WHERE username_normalized = 'archived-team-manager'"
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute(
                """
                SELECT COUNT(*) FROM team_members tm
                JOIN users u ON u.id = tm.user_id
                WHERE u.username_normalized = 'archived-team-manager'
                """
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute(
                """
                SELECT COUNT(*) FROM user_roles ur
                JOIN users u ON u.id = ur.user_id
                WHERE u.username_normalized = 'archived-team-manager'
                """
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action = 'account.created'"
            ).fetchone()[0],
            audit_count_before,
        )

if __name__ == "__main__":
    unittest.main()
