from pathlib import Path
import sqlite3
import unittest

MIGRATION = Path(__file__).parents[1] / "migrations" / "0001_task_domain.sql"
PROJECT_PROGRESS_QUERY = Path(__file__).parents[1] / "queries" / "project_progress.sql"


class TaskDomainMigrationTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        self.db.executescript(
            """
            CREATE TABLE users (id INTEGER PRIMARY KEY);
            CREATE TABLE teams (id INTEGER PRIMARY KEY);
            CREATE TABLE projects (id INTEGER PRIMARY KEY);
            INSERT INTO users(id) VALUES (1), (2);
            INSERT INTO teams(id) VALUES (10);
            INSERT INTO projects(id) VALUES (20);
            """
        )
        self.db.executescript(MIGRATION.read_text(encoding="utf-8"))

    def tearDown(self):
        self.db.close()

    def insert_task(self, **overrides):
        values = {
            "task_no": "T-001",
            "title": "任务标题",
            "team_id": 10,
            "project_id": 20,
            "creator_id": 1,
            "assignee_id": 2,
            "source": "manager_assigned",
            "status": "todo",
            "priority": "normal",
            "progress": 0,
            "created_at": 1,
            "updated_at": 1,
        }
        values.update(overrides)
        columns = ", ".join(values)
        placeholders = ", ".join("?" for _ in values)
        self.db.execute(
            f"INSERT INTO tasks ({columns}) VALUES ({placeholders})",
            tuple(values.values()),
        )

    def test_accepts_valid_task(self):
        self.insert_task()
        self.assertEqual(self.db.execute("SELECT count(*) FROM tasks").fetchone()[0], 1)

    def test_rejects_empty_title_and_invalid_enum(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.insert_task(title="  ")
        with self.assertRaises(sqlite3.IntegrityError):
            self.insert_task(task_no="T-002", source="client_supplied_admin")

    def test_self_created_task_must_be_assigned_to_creator(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.insert_task(source="self_created", creator_id=1, assignee_id=2)
        self.insert_task(source="self_created", creator_id=1, assignee_id=1)

    def test_enforces_progress_and_terminal_status_invariants(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.insert_task(progress=101)
        with self.assertRaises(sqlite3.IntegrityError):
            self.insert_task(status="done", progress=99)
        with self.assertRaises(sqlite3.IntegrityError):
            self.insert_task(status="todo", progress=10)

    def test_enforces_positive_estimate_and_unique_task_number(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.insert_task(estimate_minutes=0)
        self.insert_task()
        with self.assertRaises(sqlite3.IntegrityError):
            self.insert_task()

    def test_task_schedule_start_date_must_not_follow_due_date(self):
        self.insert_task(start_date="2026-12-18", due_date="2026-12-18")
        with self.assertRaises(sqlite3.IntegrityError):
            self.insert_task(
                task_no="T-002",
                start_date="2026-12-20",
                due_date="2026-12-19",
            )
        self.insert_task(
            task_no="T-003",
            start_date=None,
            due_date="2026-12-19",
        )

    def test_task_status_version_guard_controls_event_batch(self):
        self.insert_task()
        self.db.commit()

        self.db.execute("BEGIN")
        self.db.execute(
            "UPDATE tasks SET status='blocked', updated_at=2, version=version+1 "
            "WHERE id=1 AND version=1 AND archived_at IS NULL"
        )
        self.db.execute(
            "INSERT INTO task_events "
            "(task_id, actor_id, event_type, field_name, old_value, new_value, reason, created_at) "
            "SELECT 1, 1, 'task.status_changed', 'status', 'in_progress', 'blocked', NULL, 2 "
            "WHERE changes() = 1"
        )
        self.db.commit()
        self.assertEqual(
            self.db.execute("SELECT status, version FROM tasks WHERE id=1").fetchone(),
            ("blocked", 2),
        )
        self.assertEqual(
            self.db.execute("SELECT count(*) FROM task_events").fetchone()[0],
            1,
        )

        # 旧版本条件不匹配时，任务更新和事件插入都必须为零行。
        self.db.execute("BEGIN")
        self.db.execute(
            "UPDATE tasks SET status='done', progress=100, version=version+1 "
            "WHERE id=1 AND version=1 AND archived_at IS NULL"
        )
        self.db.execute(
            "INSERT INTO task_events "
            "(task_id, actor_id, event_type, created_at) "
            "SELECT 1, 1, 'task.completed_first', 3 "
            "WHERE changes() = 1"
        )
        self.db.commit()
        self.assertEqual(
            self.db.execute("SELECT status, version FROM tasks WHERE id=1").fetchone(),
            ("blocked", 2),
        )
        self.assertEqual(
            self.db.execute("SELECT count(*) FROM task_events").fetchone()[0],
            1,
        )

        # 事件约束失败时，前序任务更新必须随事务一起回滚。
        self.db.execute("BEGIN")
        self.db.execute(
            "UPDATE tasks SET status='in_progress', version=version+1 "
            "WHERE id=1 AND version=2 AND archived_at IS NULL"
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO task_events "
                "(task_id, actor_id, event_type, created_at) "
                "SELECT 1, 1, 'task.invalid', 4 "
                "WHERE changes() = 1"
            )
        self.db.rollback()
        self.assertEqual(
            self.db.execute("SELECT status, version FROM tasks WHERE id=1").fetchone(),
            ("blocked", 2),
        )
        self.assertEqual(
            self.db.execute("SELECT count(*) FROM task_events").fetchone()[0],
            1,
        )

    def test_progress_update_version_guard_controls_task_update_and_event_batch(self):
        self.insert_task(status="in_progress", progress=20)
        self.db.commit()

        self.db.execute("BEGIN")
        self.db.execute(
            "UPDATE tasks SET progress=40, version=version+1 "
            "WHERE id=1 AND version=1 AND archived_at IS NULL"
        )
        self.db.execute(
            "INSERT INTO task_updates(task_id, author_id, progress_before, progress_after, content, created_at) "
            "SELECT 1, 2, 20, 40, '完成核心逻辑', 2 WHERE changes()=1"
        )
        self.db.execute(
            "INSERT INTO task_events(task_id, actor_id, event_type, field_name, old_value, new_value, created_at) "
            "SELECT 1, 2, 'task.progress_updated', 'progress', '20', '40', 2 WHERE changes()=1"
        )
        self.db.commit()
        self.assertEqual(
            self.db.execute("SELECT progress, version FROM tasks WHERE id=1").fetchone(),
            (40, 2),
        )
        self.assertEqual(self.db.execute("SELECT count(*) FROM task_updates").fetchone()[0], 1)
        self.assertEqual(self.db.execute("SELECT count(*) FROM task_events").fetchone()[0], 1)

        # 旧版本更新不得追加进展记录或事件。
        self.db.execute("BEGIN")
        self.db.execute(
            "UPDATE tasks SET progress=60, version=version+1 "
            "WHERE id=1 AND version=1 AND archived_at IS NULL"
        )
        self.db.execute(
            "INSERT INTO task_updates(task_id, author_id, progress_before, progress_after, content, created_at) "
            "SELECT 1, 2, 40, 60, '过期提交', 3 WHERE changes()=1"
        )
        self.db.execute(
            "INSERT INTO task_events(task_id, actor_id, event_type, created_at) "
            "SELECT 1, 2, 'task.progress_updated', 3 WHERE changes()=1"
        )
        self.db.commit()
        self.assertEqual(
            self.db.execute("SELECT progress, version FROM tasks WHERE id=1").fetchone(),
            (40, 2),
        )
        self.assertEqual(self.db.execute("SELECT count(*) FROM task_updates").fetchone()[0], 1)
        self.assertEqual(self.db.execute("SELECT count(*) FROM task_events").fetchone()[0], 1)

    def test_task_and_history_writes_rollback_together(self):
        self.insert_task()
        self.db.commit()
        try:
            self.db.execute("BEGIN")
            self.db.execute(
                "UPDATE tasks SET status='in_progress', progress=10, version=version+1 WHERE id=1"
            )
            self.db.execute(
                "INSERT INTO task_updates(task_id, author_id, progress_before, progress_after, content, created_at) "
                "VALUES (1, 1, 0, 10, '开始执行', 2)"
            )
            self.db.execute(
                "INSERT INTO task_events(task_id, actor_id, event_type, created_at) "
                "VALUES (1, 1, 'task.progress_updated', 2)"
            )
            self.db.execute(
                "INSERT INTO notifications(recipient_id, actor_id, task_id, event_id, notification_type, created_at) "
                "VALUES (999, 1, 1, 1, 'task_progress_updated', 2)"
            )
            self.db.commit()
        except sqlite3.IntegrityError:
            self.db.rollback()

        task = self.db.execute(
            "SELECT status, progress, version FROM tasks WHERE id=1"
        ).fetchone()
        self.assertEqual(task, ("todo", 0, 1))
        self.assertEqual(
            self.db.execute("SELECT count(*) FROM task_updates").fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute("SELECT count(*) FROM task_events").fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute("SELECT count(*) FROM notifications").fetchone()[0],
            0,
        )

    def test_project_progress_query_enforces_team_and_project_scope(self):
        self.db.execute("INSERT INTO teams(id) VALUES (11)")
        self.insert_task(task_no="T-001", estimate_minutes=60)
        self.insert_task(
            task_no="T-002",
            status="done",
            progress=100,
            estimate_minutes=30,
        )
        self.insert_task(
            task_no="T-003",
            team_id=11,
            status="blocked",
            progress=20,
            estimate_minutes=90,
        )
        self.insert_task(
            task_no="T-004",
            status="in_progress",
            progress=10,
            archived_at=5,
        )

        query = PROJECT_PROGRESS_QUERY.read_text(encoding="utf-8")
        rows = self.db.execute(query, (10, 20)).fetchall()
        self.assertEqual(
            rows,
            [
                ("todo", 0, 60, 0),
                ("done", 100, 30, 0),
                ("in_progress", 10, None, 1),
            ],
        )

        other_team_rows = self.db.execute(query, (11, 20)).fetchall()
        self.assertEqual(other_team_rows, [("blocked", 20, 90, 0)])

    def test_project_event_trend_query_uses_team_scope_and_half_open_window(self):
        self.db.execute("INSERT INTO teams(id) VALUES (11)")
        self.insert_task(task_no="T-001")
        self.insert_task(task_no="T-002", team_id=11)
        self.insert_task(task_no="T-003", archived_at=5)

        self.db.executemany(
            "INSERT INTO task_events(task_id, actor_id, event_type, created_at) VALUES (?, 1, ?, ?)",
            [
                (1, "task.created", 100),
                (1, "task.completed_first", 200),
                (1, "task.completed_again", 250),
                (1, "task.completed_again", 300),
                (2, "task.created", 150),
                (3, "task.created", 175),
            ],
        )

        query = (
            Path(__file__).parents[1]
            / "queries"
            / "project_event_trends.sql"
        ).read_text(encoding="utf-8")
        rows = self.db.execute(query, (10, 20, 100, 300)).fetchall()
        self.assertEqual(
            rows,
            [
                ("task.completed_again", 1),
                ("task.completed_first", 1),
                ("task.created", 1),
            ],
        )

    def test_notification_queries_enforce_recipient_scope_and_idempotent_read(self):
        self.insert_task(task_no="T-001")
        event_ids = []
        for created_at in (100, 200, 150):
            cursor = self.db.execute(
                "INSERT INTO task_events(task_id, actor_id, event_type, created_at) "
                "VALUES (1, 1, 'task.created', ?)",
                (created_at,),
            )
            event_ids.append(cursor.lastrowid)

        self.db.executemany(
            "INSERT INTO notifications "
            "(recipient_id, actor_id, task_id, event_id, notification_type, created_at) "
            "VALUES (?, 1, 1, ?, 'task_progress_updated', ?)",
            [
                (1, event_ids[0], 100),
                (1, event_ids[1], 200),
                (2, event_ids[2], 150),
            ],
        )

        query_dir = Path(__file__).parents[1] / "queries"
        list_query = (query_dir / "notification_list.sql").read_text(
            encoding="utf-8"
        )
        first_page = self.db.execute(
            list_query,
            (1, None, None, None, None, 1),
        ).fetchall()
        self.assertEqual(len(first_page), 1)
        self.assertEqual(first_page[0][6], 200)

        second_page = self.db.execute(
            list_query,
            (
                1,
                first_page[0][6],
                first_page[0][6],
                first_page[0][6],
                first_page[0][0],
                10,
            ),
        ).fetchall()
        self.assertEqual([row[6] for row in second_page], [100])

        other_user = self.db.execute(
            list_query,
            (2, None, None, None, None, 10),
        ).fetchall()
        self.assertEqual([row[6] for row in other_user], [150])

        unread_query = (query_dir / "notification_unread_count.sql").read_text(
            encoding="utf-8"
        )
        self.assertEqual(
            self.db.execute(unread_query, (1,)).fetchone()[0],
            2,
        )
        self.assertEqual(
            self.db.execute(unread_query, (2,)).fetchone()[0],
            1,
        )

        mark_read = (query_dir / "notification_mark_read.sql").read_text(
            encoding="utf-8"
        )
        self.assertEqual(
            self.db.execute(mark_read, (300, first_page[0][0], 2)).rowcount,
            0,
        )
        self.assertIsNone(
            self.db.execute(
                "SELECT read_at FROM notifications WHERE id=?",
                (first_page[0][0],),
            ).fetchone()[0]
        )
        self.assertEqual(
            self.db.execute(mark_read, (300, first_page[0][0], 1)).rowcount,
            1,
        )
        self.assertEqual(
            self.db.execute(mark_read, (400, first_page[0][0], 1)).rowcount,
            0,
        )
        self.assertEqual(
            self.db.execute(unread_query, (1,)).fetchone()[0],
            1,
        )

    def test_team_member_workload_excludes_completed_cancelled_and_other_teams(self):
        self.db.execute("INSERT INTO teams(id) VALUES (11)")
        self.insert_task(task_no="T-001", assignee_id=1, estimate_minutes=60)
        self.insert_task(
            task_no="T-002",
            assignee_id=1,
            status="in_progress",
            progress=20,
            estimate_minutes=30,
        )
        self.insert_task(
            task_no="T-003",
            assignee_id=2,
            status="blocked",
            progress=40,
        )
        self.insert_task(
            task_no="T-004",
            assignee_id=2,
            status="done",
            progress=100,
            estimate_minutes=50,
        )
        self.insert_task(
            task_no="T-005",
            assignee_id=2,
            status="cancelled",
            estimate_minutes=10,
        )
        self.insert_task(
            task_no="T-006",
            team_id=11,
            assignee_id=2,
            status="in_progress",
            progress=10,
            estimate_minutes=90,
        )

        query = (
            Path(__file__).parents[1]
            / "queries"
            / "team_member_workload.sql"
        ).read_text(encoding="utf-8")
        rows = self.db.execute(query, (10,)).fetchall()
        self.assertEqual(
            rows,
            [
                (1, 2, 90, 2, 1, 1, 0, 0),
                (2, 1, 0, 0, 0, 0, 1, 0),
            ],
        )

    def test_personal_task_summary_counts_visible_statuses_and_overdue_tasks(self):
        self.insert_task(
            task_no="T-001",
            assignee_id=1,
            due_date="2026-12-17",
        )
        self.insert_task(
            task_no="T-002",
            assignee_id=1,
            status="in_progress",
            progress=20,
            due_date="2026-12-19",
        )
        self.insert_task(
            task_no="T-003",
            status="blocked",
            progress=30,
            due_date="2026-12-15",
        )
        self.insert_task(
            task_no="T-004",
            assignee_id=1,
            status="done",
            progress=100,
            due_date="2026-12-10",
        )
        self.insert_task(
            task_no="T-005",
            assignee_id=1,
            status="cancelled",
            due_date="2026-12-10",
        )
        self.insert_task(
            task_no="T-006",
            assignee_id=1,
            status="in_progress",
            progress=40,
            due_date="2026-12-10",
            archived_at=5,
        )
        self.insert_task(task_no="T-007")
        self.insert_task(
            task_no="T-008",
            assignee_id=1,
            status="review",
            progress=80,
        )
        self.db.executemany(
            "INSERT INTO task_collaborators(task_id, user_id, created_at) VALUES (?, 1, 1)",
            [(3,), (8,)],
        )

        query = (
            Path(__file__).parents[1]
            / "queries"
            / "personal_task_summary.sql"
        ).read_text(encoding="utf-8")
        summary = self.db.execute(query, (1, 1, "2026-12-18")).fetchone()
        self.assertEqual(summary, (6, 1, 1, 1, 1, 1, 1, 2))

    def test_personal_task_list_includes_assignee_and_collaborator_without_duplicates(self):
        self.insert_task(task_no="T-001", updated_at=100)
        self.insert_task(
            task_no="T-002",
            assignee_id=1,
            status="in_progress",
            progress=20,
            updated_at=200,
        )
        self.insert_task(task_no="T-003", updated_at=300)
        self.insert_task(
            task_no="T-004",
            assignee_id=1,
            updated_at=400,
        )
        self.insert_task(task_no="T-005", updated_at=500)
        self.insert_task(
            task_no="T-006",
            archived_at=5,
            updated_at=600,
        )
        self.db.executemany(
            "INSERT INTO task_collaborators(task_id, user_id, created_at) VALUES (?, 1, 1)",
            [(3,), (4,), (6,)],
        )

        query = (
            Path(__file__).parents[1]
            / "queries"
            / "personal_task_list.sql"
        ).read_text(encoding="utf-8")
        first_page = self.db.execute(
            query,
            (1, 1, None, None, None, None, None, None, 2),
        ).fetchall()
        self.assertEqual([row[1] for row in first_page], ["T-004", "T-003"])

        second_page = self.db.execute(
            query,
            (
                1,
                1,
                None,
                None,
                first_page[-1][10],
                first_page[-1][10],
                first_page[-1][10],
                first_page[-1][0],
                2,
            ),
        ).fetchall()
        self.assertEqual([row[1] for row in second_page], ["T-002"])
        self.assertEqual(
            len({row[0] for row in first_page + second_page}),
            3,
        )

        filtered = self.db.execute(
            query,
            (1, 1, "in_progress", "in_progress", None, None, None, None, 10),
        ).fetchall()
        self.assertEqual([row[1] for row in filtered], ["T-002"])

    def test_project_task_list_requires_team_and_project_scope(self):
        self.db.execute("INSERT INTO teams(id) VALUES (11)")
        self.insert_task(task_no="T-001", updated_at=100)
        self.insert_task(
            task_no="T-002",
            status="in_progress",
            progress=10,
            updated_at=200,
        )
        self.insert_task(task_no="T-003", team_id=11, updated_at=300)
        self.insert_task(task_no="T-004", archived_at=5, updated_at=400)

        query = (
            Path(__file__).parents[1]
            / "queries"
            / "project_task_list.sql"
        ).read_text(encoding="utf-8")
        first_page = self.db.execute(
            query,
            (10, 20, None, None, None, None, None, None, 1),
        ).fetchall()
        self.assertEqual([row[1] for row in first_page], ["T-002"])

        second_page = self.db.execute(
            query,
            (
                10,
                20,
                None,
                None,
                first_page[-1][9],
                first_page[-1][9],
                first_page[-1][9],
                first_page[-1][0],
                10,
            ),
        ).fetchall()
        self.assertEqual([row[1] for row in second_page], ["T-001"])

        other_team_rows = self.db.execute(
            query,
            (11, 20, None, None, None, None, None, None, 10),
        ).fetchall()
        self.assertEqual([row[1] for row in other_team_rows], ["T-003"])

    def test_task_queries_use_expected_scope_indexes(self):
        query_dir = Path(__file__).parents[1] / "queries"
        project_progress = (query_dir / "project_progress.sql").read_text(
            encoding="utf-8"
        )
        project_events = (query_dir / "project_event_trends.sql").read_text(
            encoding="utf-8"
        )
        team_task_list = (query_dir / "team_task_list.sql").read_text(
            encoding="utf-8"
        )

        project_plan = self.db.execute(
            "EXPLAIN QUERY PLAN " + project_progress,
            (10, 20),
        ).fetchall()
        project_details = " ".join(row[3] for row in project_plan)
        self.assertIn("idx_tasks_team_project", project_details)

        project_task_list = (query_dir / "project_task_list.sql").read_text(
            encoding="utf-8"
        )
        project_list_plan = self.db.execute(
            "EXPLAIN QUERY PLAN " + project_task_list,
            (10, 20, None, None, None, None, None, None, 20),
        ).fetchall()
        project_list_details = " ".join(row[3] for row in project_list_plan)
        self.assertIn("idx_tasks_team_project", project_list_details)

        event_plan = self.db.execute(
            "EXPLAIN QUERY PLAN " + project_events,
            (10, 20, 100, 300),
        ).fetchall()
        event_details = " ".join(row[3] for row in event_plan)
        self.assertIn("idx_tasks_team_project", event_details)
        self.assertIn("idx_task_events_task_created", event_details)

        task_list_plan = self.db.execute(
            "EXPLAIN QUERY PLAN " + team_task_list,
            (10, None, None, None, None, None, None, 20),
        ).fetchall()
        task_list_details = " ".join(row[3] for row in task_list_plan)
        self.assertIn("idx_tasks_team_updated_id", task_list_details)

        personal_task_list = (query_dir / "personal_task_list.sql").read_text(
            encoding="utf-8"
        )
        personal_plan = self.db.execute(
            "EXPLAIN QUERY PLAN " + personal_task_list,
            (1, 1, None, None, None, None, None, None, 20),
        ).fetchall()
        personal_details = " ".join(row[3] for row in personal_plan)
        self.assertIn("idx_tasks_assignee_status_due", personal_details)
        self.assertIn("idx_task_collaborators_user", personal_details)

        personal_summary = (query_dir / "personal_task_summary.sql").read_text(
            encoding="utf-8"
        )
        summary_plan = self.db.execute(
            "EXPLAIN QUERY PLAN " + personal_summary,
            (1, 1, "2026-12-18"),
        ).fetchall()
        summary_details = " ".join(row[3] for row in summary_plan)
        self.assertIn("idx_tasks_assignee_status_due", summary_details)
        self.assertIn("idx_task_collaborators_user", summary_details)

        workload_query = (query_dir / "team_member_workload.sql").read_text(
            encoding="utf-8"
        )
        workload_plan = self.db.execute(
            "EXPLAIN QUERY PLAN " + workload_query,
            (10,),
        ).fetchall()
        workload_details = " ".join(row[3] for row in workload_plan)
        self.assertIn("idx_tasks_team_assignee_status", workload_details)

        notification_list = (query_dir / "notification_list.sql").read_text(
            encoding="utf-8"
        )
        notification_list_plan = self.db.execute(
            "EXPLAIN QUERY PLAN " + notification_list,
            (1, None, None, None, None, 20),
        ).fetchall()
        notification_list_details = " ".join(
            row[3] for row in notification_list_plan
        )
        self.assertIn("idx_notifications_recipient_created", notification_list_details)

        notification_unread = (
            query_dir / "notification_unread_count.sql"
        ).read_text(encoding="utf-8")
        notification_unread_plan = self.db.execute(
            "EXPLAIN QUERY PLAN " + notification_unread,
            (1,),
        ).fetchall()
        notification_unread_details = " ".join(
            row[3] for row in notification_unread_plan
        )
        self.assertIn(
            "idx_notifications_recipient_read_created",
            notification_unread_details,
        )

    def test_team_task_list_uses_authorized_scope_and_stable_cursor_pagination(self):
        self.db.execute("INSERT INTO teams(id) VALUES (11)")
        self.insert_task(task_no="T-001", updated_at=100)
        self.insert_task(
            task_no="T-002",
            status="in_progress",
            progress=10,
            updated_at=200,
        )
        self.insert_task(task_no="T-003", updated_at=200)
        self.insert_task(task_no="T-004", updated_at=300)
        self.insert_task(task_no="T-005", team_id=11, updated_at=400)
        self.insert_task(task_no="T-006", archived_at=5, updated_at=500)

        query = (
            Path(__file__).parents[1]
            / "queries"
            / "team_task_list.sql"
        ).read_text(encoding="utf-8")

        first_page = self.db.execute(
            query,
            (10, None, None, None, None, None, None, 2),
        ).fetchall()
        self.assertEqual([row[1] for row in first_page], ["T-004", "T-003"])

        last_updated_at = first_page[-1][9]
        last_id = first_page[-1][0]
        second_page = self.db.execute(
            query,
            (
                10,
                None,
                None,
                last_updated_at,
                last_updated_at,
                last_updated_at,
                last_id,
                2,
            ),
        ).fetchall()
        self.assertEqual([row[1] for row in second_page], ["T-002", "T-001"])

        filtered = self.db.execute(
            query,
            (10, "in_progress", "in_progress", None, None, None, None, 10),
        ).fetchall()
        self.assertEqual([row[1] for row in filtered], ["T-002"])

    def test_task_detail_uses_both_task_and_team_scope_and_keeps_archived_history(self):
        self.db.execute("INSERT INTO teams(id) VALUES (11)")
        self.insert_task(task_no="T-001", archived_at=5)
        self.insert_task(task_no="T-002", team_id=11)

        query_dir = Path(__file__).parents[1] / "queries"
        detail_query = (query_dir / "task_detail.sql").read_text(encoding="utf-8")

        archived_detail = self.db.execute(detail_query, (1, 10)).fetchone()
        self.assertEqual(archived_detail[1], "T-001")
        self.assertEqual(archived_detail[-1], 5)
        self.assertIsNone(self.db.execute(detail_query, (1, 11)).fetchone())
        self.assertIsNone(self.db.execute(detail_query, (2, 10)).fetchone())
        self.assertEqual(
            self.db.execute(detail_query, (2, 11)).fetchone()[1],
            "T-002",
        )

    def test_task_event_history_has_team_scope_stable_cursor_and_keeps_archived_events(self):
        self.db.execute("INSERT INTO teams(id) VALUES (11)")
        self.insert_task(task_no="T-001", archived_at=5)
        self.insert_task(task_no="T-002", team_id=11)
        self.db.executemany(
            "INSERT INTO task_events(task_id, actor_id, event_type, created_at) VALUES (?, 1, ?, ?)",
            [
                (1, "task.created", 100),
                (1, "task.status_changed", 200),
                (1, "task.progress_updated", 200),
                (2, "task.created", 300),
            ],
        )

        query_dir = Path(__file__).parents[1] / "queries"
        history_query = (query_dir / "task_event_history.sql").read_text(
            encoding="utf-8"
        )
        first_page = self.db.execute(
            history_query,
            (1, 10, None, None, None, None, 2),
        ).fetchall()
        self.assertEqual(
            [row[3] for row in first_page],
            ["task.progress_updated", "task.status_changed"],
        )

        second_page = self.db.execute(
            history_query,
            (
                1,
                10,
                first_page[-1][8],
                first_page[-1][8],
                first_page[-1][8],
                first_page[-1][0],
                2,
            ),
        ).fetchall()
        self.assertEqual([row[3] for row in second_page], ["task.created"])
        self.assertEqual(
            self.db.execute(
                history_query,
                (1, 11, None, None, None, None, 10),
            ).fetchall(),
            [],
        )
        self.assertEqual(
            self.db.execute(
                history_query,
                (2, 11, None, None, None, None, 10),
            ).fetchall()[0][3],
            "task.created",
        )

    def test_task_detail_and_event_history_use_expected_indexes(self):
        query_dir = Path(__file__).parents[1] / "queries"
        detail_query = (query_dir / "task_detail.sql").read_text(encoding="utf-8")
        detail_plan = self.db.execute(
            "EXPLAIN QUERY PLAN " + detail_query,
            (1, 10),
        ).fetchall()
        self.assertIn(
            "INTEGER PRIMARY KEY",
            " ".join(row[3] for row in detail_plan),
        )

        history_query = (query_dir / "task_event_history.sql").read_text(
            encoding="utf-8"
        )
        history_plan = self.db.execute(
            "EXPLAIN QUERY PLAN " + history_query,
            (1, 10, None, None, None, None, 20),
        ).fetchall()
        self.assertIn(
            "idx_task_events_task_created_id",
            " ".join(row[3] for row in history_plan),
        )

    def test_task_update_history_has_team_scope_stable_cursor_and_archived_visibility(self):
        self.db.execute("INSERT INTO teams(id) VALUES (11)")
        self.insert_task(task_no="T-001", archived_at=5)
        self.insert_task(task_no="T-002", team_id=11)
        self.db.executemany(
            "INSERT INTO task_updates(task_id, author_id, progress_before, progress_after, content, created_at) VALUES (1, 1, 0, 10, ?, ?)",
            [("第一次进展", 100), ("第二次进展", 200), ("第三次进展", 200)],
        )
        self.db.execute(
            "INSERT INTO task_updates(task_id, author_id, progress_before, progress_after, content, created_at) VALUES (2, 1, 0, 20, '其他团队', 300)"
        )

        query_dir = Path(__file__).parents[1] / "queries"
        query = (query_dir / "task_update_history.sql").read_text(encoding="utf-8")
        first_page = self.db.execute(
            query,
            (1, 10, None, None, None, None, 2),
        ).fetchall()
        self.assertEqual(
            [row[5] for row in first_page],
            ["第三次进展", "第二次进展"],
        )
        second_page = self.db.execute(
            query,
            (
                1,
                10,
                first_page[-1][8],
                first_page[-1][8],
                first_page[-1][8],
                first_page[-1][0],
                2,
            ),
        ).fetchall()
        self.assertEqual([row[5] for row in second_page], ["第一次进展"])
        self.assertEqual(
            self.db.execute(
                query,
                (1, 11, None, None, None, None, 10),
            ).fetchall(),
            [],
        )
        self.assertEqual(
            self.db.execute(
                query,
                (2, 11, None, None, None, None, 10),
            ).fetchall()[0][5],
            "其他团队",
        )

    def test_task_update_history_uses_expected_index(self):
        query_dir = Path(__file__).parents[1] / "queries"
        query = (query_dir / "task_update_history.sql").read_text(encoding="utf-8")
        plan = self.db.execute(
            "EXPLAIN QUERY PLAN " + query,
            (1, 10, None, None, None, None, 20),
        ).fetchall()
        self.assertIn(
            "idx_task_updates_task_created_id",
            " ".join(row[3] for row in plan),
        )

    def test_task_events_are_append_only(self):
        self.insert_task()
        self.db.execute(
            "INSERT INTO task_events(task_id, actor_id, event_type, created_at) "
            "VALUES (1, 1, 'task.created', 1)"
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("UPDATE task_events SET event_type='tampered' WHERE id=1")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("DELETE FROM task_events WHERE id=1")

    def test_notifications_are_scoped_to_recipient_and_event(self):
        self.insert_task()
        self.db.execute(
            "INSERT INTO task_events(task_id, actor_id, event_type, created_at) "
            "VALUES (1, 1, 'task.assigned', 1)"
        )
        self.db.execute(
            "INSERT INTO notifications(recipient_id, actor_id, task_id, event_id, notification_type, created_at) "
            "VALUES (2, 1, 1, 1, 'task_assigned', 1)"
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO notifications(recipient_id, actor_id, task_id, event_id, notification_type, created_at) "
                "VALUES (2, 1, 1, 1, 'task_assigned', 2)"
            )
        self.db.execute(
            "INSERT INTO notifications(recipient_id, actor_id, task_id, event_id, notification_type, created_at) "
            "VALUES (1, 1, 1, 1, 'task_assigned', 1)"
        )
        self.db.execute("UPDATE notifications SET read_at=2 WHERE recipient_id=2")
        self.assertEqual(
            self.db.execute(
                "SELECT read_at FROM notifications WHERE recipient_id=2"
            ).fetchone()[0],
            2,
        )

    def test_notification_type_uses_domain_allowlist(self):
        self.insert_task()
        self.db.execute(
            "INSERT INTO task_events(task_id, actor_id, event_type, created_at) "
            "VALUES (1, 1, 'task.assigned', 1)"
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO notifications(recipient_id, actor_id, task_id, event_id, notification_type, created_at) "
                "VALUES (2, 1, 1, 1, 'notification.injected', 1)"
            )
        self.db.execute(
            "INSERT INTO notifications(recipient_id, actor_id, task_id, event_id, notification_type, created_at) "
            "VALUES (2, 1, 1, 1, 'task_reopened', 2)"
        )

    def test_task_event_type_uses_domain_allowlist(self):
        self.insert_task()
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO task_events(task_id, actor_id, event_type, created_at) "
                "VALUES (1, 1, 'task.injected_event', 1)"
            )

    def test_first_completion_event_is_unique_per_task(self):
        self.insert_task()
        self.db.execute(
            "INSERT INTO task_events(task_id, actor_id, event_type, created_at) "
            "VALUES (1, 1, 'task.completed_first', 10)"
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO task_events(task_id, actor_id, event_type, created_at) "
                "VALUES (1, 1, 'task.completed_first', 20)"
            )
        self.db.execute(
            "INSERT INTO task_events(task_id, actor_id, event_type, created_at) "
            "VALUES (1, 1, 'task.completed_again', 30)"
        )

    def test_task_updates_are_append_only(self):
        self.insert_task()
        self.db.execute(
            "INSERT INTO task_updates(task_id, author_id, progress_before, progress_after, content, created_at) "
            "VALUES (1, 1, 0, 10, '完成初步工作', 1)"
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("UPDATE task_updates SET content='tampered' WHERE id=1")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("DELETE FROM task_updates WHERE id=1")

    def test_collaborator_membership_is_unique(self):
        self.insert_task()
        self.db.execute(
            "INSERT INTO task_collaborators(task_id, user_id, created_at) VALUES (1, 2, 1)"
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO task_collaborators(task_id, user_id, created_at) VALUES (1, 2, 2)"
            )


if __name__ == "__main__":
    unittest.main()
