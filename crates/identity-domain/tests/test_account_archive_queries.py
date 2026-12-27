import pathlib
import sqlite3
import unittest


ROOT = pathlib.Path(__file__).resolve().parents[2]
MIGRATIONS = ROOT / "task-worker" / "migrations"
QUERIES = ROOT / "identity-domain" / "queries"


class AccountArchiveQueryTests(unittest.TestCase):
    def setUp(self):
        self.connection = sqlite3.connect(":memory:")
        self.connection.row_factory = sqlite3.Row
        self.connection.execute("PRAGMA foreign_keys = ON")
        for migration in sorted(MIGRATIONS.glob("*.sql")):
            self.connection.executescript(migration.read_text(encoding="utf-8"))
        self._seed_base()

    def tearDown(self):
        self.connection.close()

    def _seed_user(self, user_id, username, status, manager_id=None):
        self.connection.execute(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, auth_version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, 'local-test-only-not-a-password-hash', ?, 0, 0, 100, 100)
            """,
            (user_id, username, username, username, status),
        )
        if manager_id is not None:
            self.connection.execute(
                "UPDATE users SET manager_id = ? WHERE id = ?",
                (manager_id, user_id),
            )

    def _seed_base(self):
        self._seed_user(1, "archive-admin", "active")
        self._seed_user(2, "archive-target", "active", manager_id=1)
        self._seed_user(3, "archive-peer", "active")

        system_admin_role = self.connection.execute(
            "SELECT id FROM roles WHERE role_key = 'system_admin'"
        ).fetchone()["id"]
        self.connection.execute(
            """
            INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at)
            VALUES (1, ?, 'global', NULL, 1, 100)
            """,
            (system_admin_role,),
        )

        self.connection.execute(
            """
            INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at)
            VALUES (10, 'archive-team', '归档测试团队', 1, 100, 100)
            """
        )
        self.connection.execute(
            """
            INSERT INTO projects (id, team_id, project_key, name, created_by, created_at, updated_at)
            VALUES (20, 10, 'archive-project', '归档测试项目', 1, 100, 100)
            """
        )
        for user_id in (2, 3):
            self.connection.execute(
                """
                INSERT INTO team_members (team_id, user_id, status, joined_at, joined_by)
                VALUES (10, ?, 'active', 100, 1)
                """,
                (user_id,),
            )
            self.connection.execute(
                """
                INSERT INTO project_members (project_id, user_id, status, joined_at, joined_by)
                VALUES (20, ?, 'active', 100, 1)
                """,
                (user_id,),
            )

        team_manager_role = self.connection.execute(
            "SELECT id FROM roles WHERE role_key = 'team_manager'"
        ).fetchone()["id"]
        project_leader_role = self.connection.execute(
            "SELECT id FROM roles WHERE role_key = 'project_leader'"
        ).fetchone()["id"]
        for user_id in (2, 3):
            self.connection.execute(
                """
                INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at)
                VALUES (?, ?, 'team', 10, 1, 100)
                """,
                (user_id, team_manager_role),
            )
            self.connection.execute(
                """
                INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at)
                VALUES (?, ?, 'project', 20, 1, 100)
                """,
                (user_id, project_leader_role),
            )

        team_permission = self.connection.execute(
            "SELECT id FROM permissions WHERE permission_key = 'task:manage'"
        ).fetchone()["id"]
        project_permission = self.connection.execute(
            "SELECT id FROM permissions WHERE permission_key = 'task:assign:project'"
        ).fetchone()["id"]
        delegations = (
            (100, 2, 3, "team", 10, team_permission),
            (101, 3, 2, "team", 10, team_permission),
            (102, 2, 3, "project", 20, project_permission),
            (103, 3, 2, "project", 20, project_permission),
        )
        for delegation in delegations:
            self.connection.execute(
                """
                INSERT INTO permission_delegations (
                    id, delegator_id, delegatee_id, scope_type, scope_id, permission_id,
                    starts_at, expires_at, created_by, created_at
                ) VALUES (?, ?, ?, ?, ?, ?, 200, 10000, 1, 100)
                """,
                delegation,
            )

        self.connection.execute(
            """
            INSERT INTO tasks (
                id, task_no, title, team_id, project_id, creator_id, assignee_id,
                source, status, priority, progress, version, created_at, updated_at
            ) VALUES (
                500, 'ARCHIVE-500', '归档历史保留任务', 10, 20, 1, 3,
                'manager_assigned', 'todo', 'normal', 0, 1, 100, 100
            )
            """
        )
        self.connection.execute(
            """
            INSERT INTO task_collaborators (task_id, user_id, role, created_at)
            VALUES (500, 2, 'collaborator', 100)
            """
        )
        self.connection.execute(
            """
            INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at)
            VALUES (2, ?, 0, 10000, 100)
            """,
            (bytes([2]) * 32,),
        )
        # 先创建合法的历史成员关系和授权，再模拟账号已被管理员禁用。
        self.connection.execute(
            "UPDATE users SET status = 'disabled' WHERE id = 2"
        )
        self.connection.commit()

    def _run_archive_batch(self, actor_id=1, target_id=2, now=500, expected_auth_version=0):
        new_version = expected_auth_version + 1
        ordered = (
            ("account_archive_update.sql", (new_version, now, target_id, expected_auth_version, actor_id)),
            ("account_archive_audit.sql", (actor_id, target_id, expected_auth_version, new_version, now)),
            ("account_archive_revoke_sessions.sql", (now, target_id, actor_id, now, new_version)),
            # 成员关系撤销可能级联删除任务协作者；必须先写入对应审计，再做级联清理。
            ("account_archive_task_collaborator_audit.sql", (actor_id, now, target_id, new_version)),
            ("account_archive_remove_task_collaborators.sql", (target_id, actor_id, now, new_version)),
            ("account_archive_remove_team_members.sql", (now, actor_id, target_id, new_version)),
            ("account_archive_remove_project_members.sql", (now, actor_id, target_id, new_version)),
            ("account_archive_delegation_events.sql", (actor_id, now, target_id, new_version)),
            ("account_archive_revoke_delegations.sql", (now, actor_id, target_id, new_version)),
            ("account_archive_revoke_roles.sql", (now, actor_id, target_id, new_version)),
        )
        # 将测试准备数据提交后，再模拟一个独立的原子 D1 Batch。
        self.connection.commit()
        self.connection.execute("BEGIN")
        cursors = []
        try:
            for filename, parameters in ordered:
                # 与 Worker D1 Adapter 一致：数值参数以文本绑定，SQL 必须显式处理类型。
                text_parameters = tuple(str(value) for value in parameters)
                cursors.append(
                    self.connection.execute(
                        (QUERIES / filename).read_text(encoding="utf-8"),
                        text_parameters,
                    )
                )
            self.connection.commit()
        except Exception:
            self.connection.rollback()
            raise
        return cursors

    def test_context_query_reports_authorization_and_archive_preconditions(self):
        row = self.connection.execute(
            (QUERIES / "account_archive_context.sql").read_text(encoding="utf-8"),
            (2, 1),
        ).fetchone()
        self.assertEqual(row["actor_id"], 1)
        self.assertEqual(row["actor_status"], "active")
        self.assertEqual(row["actor_can_archive"], 1)
        self.assertEqual(row["target_id"], 2)
        self.assertEqual(row["target_status"], "disabled")
        self.assertEqual(row["target_auth_version"], 0)
        self.assertEqual(row["active_direct_report_count"], 0)
        self.assertEqual(row["active_system_admin_count"], 1)

    def test_archive_revokes_identity_and_scoped_authorizations_but_preserves_history(self):
        self._run_archive_batch()
        user = self.connection.execute(
            "SELECT status, auth_version, manager_id FROM users WHERE id = 2"
        ).fetchone()
        self.assertEqual(tuple(user), ("archived", 1, 1))

        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM sessions WHERE user_id = 2 AND revoked_at = 500"
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM team_members WHERE user_id = 2 AND status = 'inactive' AND left_by = 1 AND left_at = 500"
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM project_members WHERE user_id = 2 AND status = 'inactive' AND left_by = 1 AND left_at = 500"
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM user_roles WHERE user_id = 2 AND scope_type IN ('team', 'project') AND revoked_by = 1 AND revoked_at = 500"
            ).fetchone()[0],
            2,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM permission_delegations WHERE (delegator_id = 2 OR delegatee_id = 2) AND revoked_at = 500 AND revoked_by = 1"
            ).fetchone()[0],
            4,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM permission_delegation_events WHERE (delegator_id = 2 OR delegatee_id = 2) AND event_type = 'delegation.revoked' AND actor_id = 1"
            ).fetchone()[0],
            4,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM task_collaborators WHERE user_id = 2"
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.connection.execute(
                """
                SELECT COUNT(*) FROM audit_logs
                WHERE action = 'task.updated'
                  AND target_id = 500
                  AND json_extract(metadata_json, '$.operation') =
                      'collaborator.revoked_by_account_archival'
                  AND CAST(json_extract(metadata_json, '$.collaborator_id') AS INTEGER) = 2
                """
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action = 'account.archived' AND target_type = 'user' AND target_id = 2"
            ).fetchone()[0],
            1,
        )
        archive_metadata = self.connection.execute(
            "SELECT metadata_json FROM audit_logs WHERE action = 'account.archived' AND target_id = 2"
        ).fetchone()[0]
        self.assertEqual(
            self.connection.execute(
                "SELECT json_type(?, '$.new_auth_version')",
                (archive_metadata,),
            ).fetchone()[0],
            "integer",
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT json_extract(?, '$.new_auth_version')",
                (archive_metadata,),
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM tasks WHERE id = 500 AND creator_id = 1 AND assignee_id = 3"
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE target_type = 'task'"
            ).fetchone()[0],
            1,
        )

    def test_active_account_cannot_be_archived_directly(self):
        self.connection.execute("UPDATE users SET status = 'active' WHERE id = 2")
        cursors = self._run_archive_batch()
        self.assertEqual(cursors[0].rowcount, 0)
        self.assertEqual(
            self.connection.execute("SELECT status FROM users WHERE id = 2").fetchone()[0],
            "active",
        )
        self.assertEqual(
            self.connection.execute("SELECT COUNT(*) FROM audit_logs WHERE action = 'account.archived'").fetchone()[0],
            0,
        )

    def test_active_direct_reports_block_archival_without_partial_changes(self):
        # 先建立合法汇报链，再禁用经理；禁用不会改写历史 manager_id。
        self.connection.execute("UPDATE users SET status = 'active' WHERE id = 2")
        self._seed_user(4, "active-report", "active", manager_id=2)
        self.connection.execute("UPDATE users SET status = 'disabled' WHERE id = 2")
        cursors = self._run_archive_batch()
        self.assertEqual(cursors[0].rowcount, 0)
        self.assertEqual(
            self.connection.execute("SELECT status FROM users WHERE id = 2").fetchone()[0],
            "disabled",
        )
        self.assertEqual(
            self.connection.execute("SELECT COUNT(*) FROM sessions WHERE user_id = 2 AND revoked_at IS NULL").fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute("SELECT COUNT(*) FROM team_members WHERE user_id = 2 AND status = 'active'").fetchone()[0],
            1,
        )

    def test_archive_permission_is_required_and_cannot_be_inherited_from_disable_permission(self):
        permission_id = self.connection.execute(
            "SELECT id FROM permissions WHERE permission_key = 'user:archive:all'"
        ).fetchone()[0]
        self.connection.execute(
            "DELETE FROM role_permissions WHERE role_id = 1 AND permission_id = ?",
            (permission_id,),
        )
        row = self.connection.execute(
            (QUERIES / "account_archive_context.sql").read_text(encoding="utf-8"),
            (2, 1),
        ).fetchone()
        self.assertEqual(row["actor_can_archive"], 0)
        cursors = self._run_archive_batch()
        self.assertEqual(cursors[0].rowcount, 0)
        self.assertEqual(
            self.connection.execute("SELECT status FROM users WHERE id = 2").fetchone()[0],
            "disabled",
        )

    def test_account_archive_audit_failure_rolls_back_all_cascades(self):
        self.connection.execute(
            """
            CREATE TRIGGER reject_account_archive_audit
            BEFORE INSERT ON audit_logs
            WHEN NEW.action = 'account.archived'
            BEGIN
                SELECT RAISE(ABORT, 'forced account archive audit failure');
            END
            """
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self._run_archive_batch()
        self.assertEqual(
            tuple(
                self.connection.execute(
                    "SELECT status, auth_version FROM users WHERE id = 2"
                ).fetchone()
            ),
            ("disabled", 0),
        )
        self.assertEqual(
            self.connection.execute("SELECT COUNT(*) FROM sessions WHERE user_id = 2 AND revoked_at IS NULL").fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute("SELECT COUNT(*) FROM team_members WHERE user_id = 2 AND status = 'active'").fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute("SELECT COUNT(*) FROM permission_delegations WHERE (delegator_id = 2 OR delegatee_id = 2) AND revoked_at IS NULL").fetchone()[0],
            4,
        )


    def test_task_collaborator_audit_failure_rolls_back_entire_archive_batch(self):
        self.connection.execute(
            """
            CREATE TRIGGER reject_task_collaborator_archive_audit
            BEFORE INSERT ON audit_logs
            WHEN NEW.action = 'task.updated'
             AND json_extract(NEW.metadata_json, '$.operation') =
                 'collaborator.revoked_by_account_archival'
            BEGIN
                SELECT RAISE(ABORT, 'forced collaborator archival audit failure');
            END
            """
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self._run_archive_batch()

        self.assertEqual(
            tuple(
                self.connection.execute(
                    "SELECT status, auth_version FROM users WHERE id = 2"
                ).fetchone()
            ),
            ("disabled", 0),
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM sessions WHERE user_id = 2 AND revoked_at IS NULL"
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM team_members WHERE user_id = 2 AND status = 'active'"
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM project_members WHERE user_id = 2 AND status = 'active'"
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM permission_delegations WHERE (delegator_id = 2 OR delegatee_id = 2) AND revoked_at IS NULL"
            ).fetchone()[0],
            4,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM task_collaborators WHERE user_id = 2"
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action = 'account.archived' AND target_id = 2"
            ).fetchone()[0],
            0,
        )

    def test_account_archive_audit_is_append_only(self):
        self._run_archive_batch()
        with self.assertRaises(sqlite3.IntegrityError):
            self.connection.execute(
                "UPDATE audit_logs SET summary = 'tampered' WHERE action = 'account.archived'"
            )
        with self.assertRaises(sqlite3.IntegrityError):
            self.connection.execute(
                "DELETE FROM audit_logs WHERE action = 'account.archived'"
            )

    def test_duplicate_archive_is_conflict_and_does_not_append_a_second_event(self):
        self._run_archive_batch()
        cursors = self._run_archive_batch(expected_auth_version=1)
        self.assertEqual(cursors[0].rowcount, 0)
        self.assertEqual(
            self.connection.execute("SELECT COUNT(*) FROM audit_logs WHERE action = 'account.archived' AND target_id = 2").fetchone()[0],
            1,
        )



    def _assert_archive_batch_rolled_back(self):
        self.assertEqual(
            tuple(self.connection.execute(
                "SELECT status, auth_version FROM users WHERE id = 2"
            ).fetchone()),
            ("disabled", 0),
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM sessions WHERE user_id = 2 AND revoked_at IS NULL"
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM team_members WHERE user_id = 2 AND status = 'active'"
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM project_members WHERE user_id = 2 AND status = 'active'"
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM user_roles WHERE user_id = 2 AND scope_type IN ('team', 'project') AND revoked_at IS NULL"
            ).fetchone()[0],
            2,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM permission_delegations WHERE (delegator_id = 2 OR delegatee_id = 2) AND revoked_at IS NULL"
            ).fetchone()[0],
            4,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM permission_delegation_events WHERE (delegator_id = 2 OR delegatee_id = 2) AND event_type = 'delegation.revoked'"
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM task_collaborators WHERE user_id = 2"
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.connection.execute(
                "SELECT COUNT(*) FROM audit_logs WHERE action = 'account.archived' AND target_id = 2"
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.connection.execute("SELECT COUNT(*) FROM tasks WHERE id = 500").fetchone()[0],
            1,
        )

    def test_delegation_event_failure_rolls_back_entire_archive_batch(self):
        self.connection.execute(
            """
            CREATE TRIGGER reject_account_archive_delegation_event
            BEFORE INSERT ON permission_delegation_events
            WHEN NEW.event_type = 'delegation.revoked'
            BEGIN
                SELECT RAISE(ABORT, 'forced delegation event failure');
            END
            """
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self._run_archive_batch()
        self._assert_archive_batch_rolled_back()

    def test_membership_cleanup_failure_rolls_back_entire_archive_batch(self):
        self.connection.execute(
            """
            CREATE TRIGGER reject_account_archive_membership_cleanup
            BEFORE UPDATE ON team_members
            WHEN OLD.user_id = 2 AND NEW.status = 'inactive'
            BEGIN
                SELECT RAISE(ABORT, 'forced membership cleanup failure');
            END
            """
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self._run_archive_batch()
        self._assert_archive_batch_rolled_back()

    def test_scope_role_revoke_failure_rolls_back_entire_archive_batch(self):
        self.connection.execute(
            """
            CREATE TRIGGER reject_account_archive_scope_role_revoke
            BEFORE UPDATE ON user_roles
            WHEN OLD.user_id = 2
             AND OLD.scope_type IN ('team', 'project')
             AND NEW.revoked_at IS NOT NULL
            BEGIN
                SELECT RAISE(ABORT, 'forced scope role revoke failure');
            END
            """
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self._run_archive_batch()
        self._assert_archive_batch_rolled_back()


if __name__ == "__main__":
    unittest.main()
