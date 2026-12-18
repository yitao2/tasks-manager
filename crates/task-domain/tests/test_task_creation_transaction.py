from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"
IDENTITY_MIGRATION = MIGRATIONS / "0001_identity.sql"
ORG_RBAC_MIGRATION = MIGRATIONS / "0002_organization_rbac.sql"
MIGRATION = MIGRATIONS / "0003_task_domain.sql"


class TaskCreationTransactionTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        self.db.executescript(IDENTITY_MIGRATION.read_text(encoding="utf-8"))
        self.db.executescript(
            """
            INSERT INTO users(id, username, username_normalized, display_name, password_hash, status, force_password_reset, created_at, updated_at)
            VALUES (1, 'manager', 'manager', '主管', 'test-hash', 'active', 0, 100, 100),
                   (2, 'member', 'member', '成员', 'test-hash', 'active', 0, 100, 100);
            """
        )
        self.db.executescript(ORG_RBAC_MIGRATION.read_text(encoding="utf-8"))
        self.db.execute(
            "INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at) "
            "VALUES (10, 'engineering', '研发团队', 1, 100, 100)"
        )
        self.db.execute(
            "INSERT INTO projects (id, team_id, project_key, name, created_by, created_at, updated_at) "
            "VALUES (20, 10, 'alpha', '项目 Alpha', 1, 100, 100)"
        )
        self.db.executemany(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (10, ?, 100)",
            [(1,), (2,)],
        )
        self.db.executemany(
            "INSERT INTO project_members (project_id, user_id, joined_at) VALUES (20, ?, 100)",
            [(1,), (2,)],
        )
        self.db.execute(
            "INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at) "
            "VALUES (11, 'operations', '运营团队', 1, 100, 100)"
        )
        self.db.execute(
            "INSERT INTO projects (id, team_id, project_key, name, created_by, created_at, updated_at) "
            "VALUES (21, 11, 'beta', '项目 Beta', 1, 100, 100)"
        )
        self.db.executescript(MIGRATION.read_text(encoding="utf-8"))

    def tearDown(self):
        self.db.close()

    def create_task(self, source, creator_id, assignee_id, notify):
        self.db.execute("BEGIN")
        self.db.execute(
            """
            INSERT INTO tasks (
                task_no, title, description, team_id, project_id, creator_id,
                assignee_id, source, status, priority, progress, start_date,
                due_date, original_due_date, estimate_minutes, requires_review,
                version, created_at, updated_at
            ) VALUES (
                'pending-' || lower(hex(randomblob(16))), ?, NULL, ?, ?, ?, ?,
                ?, 'todo', 'normal', 0, NULL, NULL, NULL, NULL, ?, 1, ?, ?
            )
            """,
            (
                "集成测试任务",
                10,
                20,
                creator_id,
                assignee_id,
                source,
                1 if notify else 0,
                1000,
                1000,
            ),
        )
        inserted_id = self.db.execute("SELECT last_insert_rowid()").fetchone()[0]
        self.db.execute(
            """
            UPDATE tasks SET task_no = 'TW-' || id
            WHERE id = last_insert_rowid() AND task_no LIKE 'pending-%'
            """
        )
        self.assertEqual(self.db.execute("SELECT changes()").fetchone()[0], 1)
        self.db.execute(
            """
            INSERT INTO task_events (
                task_id, actor_id, event_type, field_name, old_value,
                new_value, reason, created_at
            )
            SELECT last_insert_rowid(), ?, 'task.created', NULL, NULL, NULL, NULL, ?
            WHERE changes() = 1
            """,
            (creator_id, 1000),
        )
        self.assertEqual(self.db.execute("SELECT changes()").fetchone()[0], 1)
        if notify:
            self.db.execute(
                """
                INSERT INTO notifications (
                    recipient_id, actor_id, task_id, event_id,
                    notification_type, read_at, created_at
                )
                SELECT ?, ?, task_id, id, 'task_assigned', NULL, ?
                FROM task_events
                WHERE id = last_insert_rowid() AND changes() = 1
                """,
                (assignee_id, creator_id, 1000),
            )
            self.assertEqual(self.db.execute("SELECT changes()").fetchone()[0], 1)
            self.db.execute(
                """
                INSERT INTO audit_logs (
                    actor_id, action, target_type, target_id, summary, metadata_json, created_at
                )
                SELECT ?, 'task.created', 'task', task_id, '创建任务',
                    json_object('source', 'manager_assigned', 'task_no',
                        (SELECT task_no FROM tasks WHERE id = task_id)), ?
                FROM notifications WHERE id = last_insert_rowid() AND changes() = 1
                """,
                (creator_id, 1000),
            )
        else:
            self.db.execute(
                """
                INSERT INTO audit_logs (
                    actor_id, action, target_type, target_id, summary, metadata_json, created_at
                )
                SELECT ?, 'task.created', 'task', task_id, '创建任务',
                    json_object('source', 'self_created', 'task_no',
                        (SELECT task_no FROM tasks WHERE id = task_id)), ?
                FROM task_events WHERE id = last_insert_rowid() AND changes() = 1
                """,
                (creator_id, 1000),
            )
        self.assertEqual(self.db.execute("SELECT changes()").fetchone()[0], 1)
        self.db.commit()
        return inserted_id


    def test_system_admin_can_create_for_a_team_without_personal_membership(self):
        self.db.execute(
            "INSERT INTO users(id, username, username_normalized, display_name, password_hash, status, force_password_reset, created_at, updated_at) "
            "VALUES (3, 'admin', 'admin', '系统管理员', 'test-hash', 'active', 0, 100, 100)"
        )
        self.db.execute(
            "INSERT INTO user_roles(user_id, role_id, scope_type, scope_id, granted_by, created_at) "
            "VALUES (3, 1, 'global', NULL, 3, 100)"
        )
        admin = self.db.execute(
            """
            SELECT
                EXISTS(
                    SELECT 1 FROM users u
                    JOIN user_roles ur ON ur.user_id=u.id
                    JOIN roles r ON r.id=ur.role_id
                    WHERE u.id=? AND u.status='active'
                      AND ur.scope_type='global' AND ur.scope_id IS NULL
                      AND ur.revoked_at IS NULL AND r.role_key='system_admin'
                ) AS is_system_admin,
                EXISTS(
                    SELECT 1 FROM team_members tm
                    JOIN teams t ON t.id=tm.team_id AND t.status='active'
                    WHERE tm.team_id=? AND tm.user_id=? AND tm.status='active'
                ) AS actor_is_active_member
            """,
            (3, 10, 3),
        ).fetchone()
        self.assertEqual(admin, (1, 0))
        # 管理员不要求个人团队/项目成员关系；被分配者仍须是有效团队成员。
        assignee = self.db.execute(
            "SELECT count(*) FROM team_members WHERE team_id=10 AND user_id=2 AND status='active'"
        ).fetchone()[0]
        self.assertEqual(assignee, 1)

    def test_manager_assignment_creates_task_event_and_notification_atomically(self):
        task_id = self.create_task("manager_assigned", 1, 2, True)
        task = self.db.execute(
            "SELECT task_no, creator_id, assignee_id, requires_review FROM tasks WHERE id=?",
            (task_id,),
        ).fetchone()
        self.assertEqual(task, (f"TW-{task_id}", 1, 2, 1))
        event = self.db.execute(
            "SELECT task_id, actor_id, event_type FROM task_events WHERE task_id=?",
            (task_id,),
        ).fetchone()
        self.assertEqual(event, (task_id, 1, "task.created"))
        notification = self.db.execute(
            """
            SELECT recipient_id, actor_id, task_id, event_id, notification_type
            FROM notifications WHERE task_id=?
            """,
            (task_id,),
        ).fetchone()
        self.assertEqual(
            notification,
            (2, 1, task_id, 1, "task_assigned"),
        )
        audit = self.db.execute(
            """
            SELECT actor_id, action, target_type, target_id
            FROM audit_logs WHERE target_type='task' AND target_id=?
            """,
            (task_id,),
        ).fetchone()
        self.assertEqual(audit, (1, "task.created", "task", task_id))

    def test_self_created_task_is_assigned_to_creator_without_assignment_notice(self):
        task_id = self.create_task("self_created", 1, 1, False)
        task = self.db.execute(
            "SELECT creator_id, assignee_id, source, requires_review FROM tasks WHERE id=?",
            (task_id,),
        ).fetchone()
        self.assertEqual(task, (1, 1, "self_created", 0))
        self.assertEqual(
            self.db.execute("SELECT count(*) FROM task_events WHERE task_id=?", (task_id,)).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.db.execute("SELECT count(*) FROM notifications WHERE task_id=?", (task_id,)).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute("SELECT count(*) FROM audit_logs WHERE target_id=?", (task_id,)).fetchone()[0],
            1,
        )

    def test_audit_failure_rolls_back_task_event_notification_and_task(self):
        self.db.execute(
            """
            CREATE TRIGGER reject_task_audit
            BEFORE INSERT ON audit_logs
            WHEN NEW.action = 'task.created'
            BEGIN
                SELECT RAISE(ABORT, 'forced audit failure');
            END;
            """
        )
        self.db.commit()
        with self.assertRaises(sqlite3.IntegrityError):
            self.create_task("manager_assigned", 1, 2, True)
        self.db.rollback()
        self.assertEqual(self.db.execute("SELECT count(*) FROM tasks").fetchone()[0], 0)
        self.assertEqual(self.db.execute("SELECT count(*) FROM task_events").fetchone()[0], 0)
        self.assertEqual(self.db.execute("SELECT count(*) FROM notifications").fetchone()[0], 0)
        self.assertEqual(self.db.execute("SELECT count(*) FROM audit_logs").fetchone()[0], 0)

    def test_failed_initial_event_rolls_back_task_insert_and_task_number(self):
        self.db.execute(
            """
            CREATE TRIGGER reject_task_created_event
            BEFORE INSERT ON task_events
            WHEN NEW.event_type = 'task.created'
            BEGIN
                SELECT RAISE(ABORT, 'forced event failure');
            END;
            """
        )
        self.db.commit()
        with self.assertRaises(sqlite3.IntegrityError):
            self.create_task("manager_assigned", 1, 2, True)
        self.db.rollback()
        self.assertEqual(self.db.execute("SELECT count(*) FROM tasks").fetchone()[0], 0)
        self.assertEqual(self.db.execute("SELECT count(*) FROM task_events").fetchone()[0], 0)
        self.assertEqual(self.db.execute("SELECT count(*) FROM notifications").fetchone()[0], 0)



    def insert_minimal_task(self, team_id=10, project_id=None, assignee_id=2):
        self.db.execute(
            """
            INSERT INTO tasks (
                task_no, title, team_id, project_id, creator_id, assignee_id,
                source, status, priority, progress, version, created_at, updated_at
            ) VALUES ('TW-SCOPE', '范围约束测试', ?, ?, 1, ?, 'manager_assigned',
                      'todo', 'normal', 0, 1, 1000, 1000)
            """,
            (team_id, project_id, assignee_id),
        )

    def test_task_insert_rejects_project_from_another_team(self):
        with self.assertRaisesRegex(sqlite3.IntegrityError, "project must belong"):
            self.insert_minimal_task(team_id=10, project_id=21)

    def test_task_insert_rejects_assignee_without_active_team_membership(self):
        self.db.execute(
            "UPDATE team_members SET status='inactive', left_at=200 "
            "WHERE team_id=10 AND user_id=2"
        )
        with self.assertRaisesRegex(sqlite3.IntegrityError, "active team member"):
            self.insert_minimal_task(team_id=10, project_id=None, assignee_id=2)

    def test_task_insert_rejects_assignee_without_active_project_membership(self):
        self.db.execute(
            "UPDATE project_members SET status='inactive', left_at=200 "
            "WHERE project_id=20 AND user_id=2"
        )
        with self.assertRaisesRegex(sqlite3.IntegrityError, "active project member"):
            self.insert_minimal_task(team_id=10, project_id=20, assignee_id=2)

    def test_task_update_rejects_inactive_assignee_membership(self):
        task_id = self.create_task("manager_assigned", 1, 2, True)
        self.db.execute(
            "UPDATE team_members SET status='inactive', left_at=200 WHERE team_id=10 AND user_id=2"
        )
        with self.assertRaisesRegex(sqlite3.IntegrityError, "active team member"):
            self.db.execute(
                "UPDATE tasks SET assignee_id=2, version=version+1 WHERE id=?",
                (task_id,),
            )

    def test_task_update_rejects_project_from_another_team(self):
        task_id = self.create_task("manager_assigned", 1, 2, True)
        with self.assertRaisesRegex(sqlite3.IntegrityError, "project must belong"):
            self.db.execute(
                "UPDATE tasks SET project_id=21, version=version+1 WHERE id=?",
                (task_id,),
            )

if __name__ == "__main__":
    unittest.main()
