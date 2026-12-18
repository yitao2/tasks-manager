from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"
QUERIES = Path(__file__).parents[1] / "queries"


class NotificationQueryTests(unittest.TestCase):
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
                (1, "recipient-one", "recipient-one", "用户一"),
                (2, "recipient-two", "recipient-two", "用户二"),
                (3, "actor", "actor", "操作者"),
            ],
        )
        self.db.execute(
            "INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at) "
            "VALUES (10, 'engineering', '研发团队', 3, 100, 100)"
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
            ) VALUES (100, 'TW-100', '通知查询测试', 10, 1, 2, 'manager_assigned',
                     'in_progress', 'normal', 30, 1, 1, 100, 100)
            """
        )
        self.db.executemany(
            """
            INSERT INTO task_events (id, task_id, actor_id, event_type, created_at)
            VALUES (?, 100, 3, 'task.created', ?)
            """,
            [(1, 100), (2, 200), (3, 300), (4, 400)],
        )
        self.db.executemany(
            """
            INSERT INTO notifications (
                id, recipient_id, actor_id, task_id, event_id,
                notification_type, read_at, created_at
            ) VALUES (?, ?, 3, 100, ?, 'task_progress_updated', ?, ?)
            """,
            [
                (1, 1, 1, None, 100),
                (2, 1, 2, None, 200),
                (3, 2, 3, None, 300),
                (4, 1, 4, 150, 400),
            ],
        )

        self.db.commit()

    def tearDown(self):
        self.db.close()

    def query(self, path, params):
        return self.db.execute(
            (QUERIES / path).read_text(encoding="utf-8"),
            params,
        )

    def test_notification_list_is_recipient_scoped_and_cursor_stable(self):
        first_page = self.query(
            "notification_list.sql",
            (1, None, None, None, None, 2),
        ).fetchall()
        self.assertEqual([row[0] for row in first_page], [4, 2])
        second_page = self.query(
            "notification_list.sql",
            (1, 200, 200, 200, 2, 2),
        ).fetchall()
        self.assertEqual([row[0] for row in second_page], [1])
        other_user = self.query(
            "notification_list.sql",
            (2, None, None, None, None, 10),
        ).fetchall()
        self.assertEqual([row[0] for row in other_user], [3])

    def test_unread_count_and_mark_read_are_idempotent_and_isolated(self):
        unread_one = self.query("notification_unread_count.sql", (1,)).fetchone()[0]
        unread_two = self.query("notification_unread_count.sql", (2,)).fetchone()[0]
        self.assertEqual((unread_one, unread_two), (2, 1))

        mark_read = (QUERIES / "notification_mark_read.sql").read_text(encoding="utf-8")
        first = self.db.execute(mark_read, (500, 2, 1))
        self.assertEqual(first.rowcount, 1)
        second = self.db.execute(mark_read, (501, 2, 1))
        self.assertEqual(second.rowcount, 0)
        foreign = self.db.execute(mark_read, (502, 1, 2))
        self.assertEqual(foreign.rowcount, 0)

        unread_one = self.query("notification_unread_count.sql", (1,)).fetchone()[0]
        self.assertEqual(unread_one, 1)

    def test_read_all_only_updates_the_current_recipient_and_is_idempotent(self):
        read_all = (QUERIES / "notification_read_all.sql").read_text(encoding="utf-8")
        first = self.db.execute(read_all, (600, 1))
        self.assertEqual(first.rowcount, 2)
        second = self.db.execute(read_all, (700, 1))
        self.assertEqual(second.rowcount, 0)
        self.assertEqual(
            self.query("notification_unread_count.sql", (1,)).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.query("notification_unread_count.sql", (2,)).fetchone()[0],
            1,
        )


if __name__ == "__main__":
    unittest.main()
