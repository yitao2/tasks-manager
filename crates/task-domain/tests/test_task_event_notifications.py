from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"


class TaskEventNotificationTests(unittest.TestCase):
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
            "0007_permission_delegation_overlap.sql",
            "0008_task_event_notifications.sql",
            "0009_manager_change_events.sql",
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
                (1, "creator", "creator", "创建者"),
                (2, "assignee", "assignee", "负责人"),
                (3, "operator", "operator", "操作者"),
            ],
        )
        self.db.execute(
            "INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at) "
            "VALUES (10, 'engineering', '研发团队', 1, 100, 100)"
        )
        self.db.executemany(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (10, ?, 100)",
            [(1,), (2,), (3,)],
        )
        self.db.execute(
            """
            INSERT INTO tasks (
                id, task_no, title, team_id, creator_id, assignee_id, source,
                status, priority, progress, requires_review, version, created_at, updated_at
            ) VALUES (100, 'TW-100', '通知测试任务', 10, 1, 2, 'manager_assigned',
                     'in_progress', 'normal', 30, 1, 1, 100, 100)
            """
        )

        self.db.commit()

    def tearDown(self):
        self.db.close()

    def add_event(self, event_type, actor_id, old_value=None, new_value=None, task_id=100):
        self.db.execute(
            """
            INSERT INTO task_events (
                task_id, actor_id, delegator_id, event_type, field_name,
                old_value, new_value, reason, created_at
            ) VALUES (?, ?, NULL, ?, NULL, ?, ?, NULL, 200)
            """,
            (task_id, actor_id, event_type, old_value, new_value),
        )

    def notifications(self):
        return self.db.execute(
            """
            SELECT recipient_id, actor_id, notification_type
            FROM notifications
            ORDER BY id
            """
        ).fetchall()

    def test_assignment_notifies_new_assignee_only(self):
        self.add_event("task.assigned", 1)
        self.assertEqual(self.notifications(), [(2, 1, "task_assigned")])

    def test_unblocked_event_does_not_create_a_notification(self):
        self.add_event("task.unblocked", 2)
        self.assertEqual(self.notifications(), [])

    def test_progress_blocked_and_completion_notify_creator_only(self):
        self.add_event("task.progress_updated", 2)
        self.add_event("task.blocked", 2)
        self.add_event("task.completed_first", 2)
        self.add_event("task.completed_again", 2)
        self.assertEqual(
            self.notifications(),
            [
                (1, 2, "task_progress_updated"),
                (1, 2, "task_blocked"),
                (1, 2, "task_completed"),
                (1, 2, "task_completed"),
            ],
        )

    def test_review_request_notifies_creator_and_review_return_notifies_assignee(self):
        self.add_event("task.status_changed", 2, "in_progress", "review")
        self.add_event("task.status_changed", 1, "review", "in_progress")
        self.assertEqual(
            self.notifications(),
            [
                (1, 2, "task_review_requested"),
                (2, 1, "task_review_returned"),
            ],
        )

    def test_reopen_and_due_date_change_notify_creator_and_assignee(self):
        self.add_event("task.reopened", 3)
        self.add_event("task.due_date_changed", 3, "2026-12-20", "2026-12-25")
        self.assertEqual(
            self.notifications(),
            [
                (1, 3, "task_reopened"),
                (2, 3, "task_reopened"),
                (1, 3, "task_due_date_changed"),
                (2, 3, "task_due_date_changed"),
            ],
        )

    def test_creator_assignee_duplicate_and_actor_are_excluded(self):
        self.db.execute(
            """
            INSERT INTO tasks (
                id, task_no, title, team_id, creator_id, assignee_id, source,
                status, priority, progress, requires_review, version, created_at, updated_at
            ) VALUES (101, 'TW-101', '自主任务', 10, 2, 2, 'self_created',
                     'in_progress', 'normal', 30, 0, 1, 100, 100)
            """
        )
        self.add_event("task.reopened", 3, task_id=101)
        self.assertEqual(self.notifications(), [(2, 3, "task_reopened")])

        self.add_event("task.reopened", 1, task_id=100)
        self.assertEqual(
            self.notifications(),
            [
                (2, 3, "task_reopened"),
                (2, 1, "task_reopened"),
            ],
        )

    def test_disabled_recipient_does_not_receive_new_notifications(self):
        self.db.execute("UPDATE users SET status='disabled' WHERE id=1")
        self.add_event("task.progress_updated", 2)
        self.assertEqual(self.notifications(), [])

    def test_manager_and_collaborators_are_not_implicit_recipients(self):
        self.db.execute(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, auth_version, created_at, updated_at
            ) VALUES (4, 'manager', 'manager', '上级', 'test-only-hash',
                      'active', 0, 0, 100, 100)
            """
        )
        self.db.execute("UPDATE users SET manager_id = 4 WHERE id = 1")
        self.db.execute(
            """
            INSERT INTO task_collaborators (task_id, user_id, role, created_at)
            VALUES (100, 3, 'collaborator', 100)
            """
        )

        self.add_event("task.progress_updated", 2)

        self.assertEqual(self.notifications(), [(1, 2, "task_progress_updated")])

    def test_archived_recipient_does_not_receive_new_notifications(self):
        self.db.execute("UPDATE users SET status='archived' WHERE id=1")
        self.add_event("task.progress_updated", 2)
        self.assertEqual(self.notifications(), [])

    def test_notification_failure_rolls_back_task_event_and_task_update(self):
        self.db.execute(
            """
            CREATE TRIGGER reject_notification
            BEFORE INSERT ON notifications
            BEGIN
                SELECT RAISE(ABORT, 'notification write rejected');
            END
            """
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("BEGIN")
            self.db.execute("UPDATE tasks SET progress=40, version=version+1 WHERE id=100")
            self.db.execute(
                """
                INSERT INTO task_events (
                    task_id, actor_id, event_type, old_value, new_value, created_at
                ) VALUES (100, 2, 'task.progress_updated', '30', '40', 200)
                """
            )
        self.db.rollback()
        self.assertEqual(
            self.db.execute("SELECT progress, version FROM tasks WHERE id=100").fetchone(),
            (30, 1),
        )
        self.assertEqual(self.db.execute("SELECT count(*) FROM task_events").fetchone()[0], 0)
        self.assertEqual(self.db.execute("SELECT count(*) FROM notifications").fetchone()[0], 0)


if __name__ == "__main__":
    unittest.main()
