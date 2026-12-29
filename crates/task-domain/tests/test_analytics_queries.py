from datetime import date, datetime, time, timedelta
from pathlib import Path
import sqlite3
import unittest
from zoneinfo import ZoneInfo


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"
QUERIES = Path(__file__).parents[1] / "queries"


class AnalyticsQueryTests(unittest.TestCase):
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
            "0021_task_updates_author_idx.sql",
            "0024_task_event_analytics_range_idx.sql",
            "0025_task_event_analytics_event_type_idx.sql",
            "0026_task_event_blocked_partial_idx.sql",
            "0027_task_blocked_intervals.sql",
            "0028_task_list_active_order_idx.sql",
        ):
            self.db.executescript((MIGRATIONS / migration).read_text(encoding="utf-8"))
        self.db.executemany(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, auth_version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, 'test-hash', 'active', 0, 0, 100, 100)
            """,
            [
                (1, "admin", "admin", "管理员"),
                (2, "manager", "manager", "团队经理"),
                (3, "member", "member", "团队成员"),
                (4, "outsider", "outsider", "外部成员"),
            ],
        )
        self.db.executemany(
            "INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at) VALUES (?, ?, ?, 1, 100, 100)",
            [(10, "team-a", "团队 A"), (20, "team-b", "团队 B")],
        )
        self.db.executemany(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (?, ?, 100)",
            [(10, 1), (10, 2), (10, 3), (20, 4)],
        )
        self.db.execute(
            "INSERT INTO projects (id, team_id, project_key, name, created_by, created_at, updated_at) VALUES (100, 10, 'project-a', '项目 A', 1, 100, 100)"
        )
        self.db.executemany(
            "INSERT INTO project_members (project_id, user_id, joined_at) VALUES (100, ?, 100)",
            [(1,), (2,), (3,)],
        )
        self.db.executemany(
            "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) VALUES (?, ?, ?, ?, 1, 100)",
            [
                (1, 1, "global", None),
                (2, 7, "team", 10),
                (3, 4, "team", 10),
                (4, 4, "team", 20),
                (2, 5, "project", 100),
            ],
        )
        self.db.executemany(
            """
            INSERT INTO tasks (
                id, task_no, title, team_id, project_id, creator_id, assignee_id,
                source, status, priority, progress, estimate_minutes,
                requires_review, version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, 'manager_assigned', ?, 'normal', ?, ?, 0, 1, 100, 100)
            """,
            [
                (1, "A-1", "待办", 10, 100, 2, 3, "todo", 0, 60),
                (2, "A-2", "进行中", 10, 100, 2, 3, "in_progress", 50, 120),
                (3, "A-3", "已完成", 10, 100, 2, 3, "done", 100, 60),
                (4, "B-1", "团队 B", 20, None, 4, 4, "in_progress", 20, 30),
            ],
        )
        self.db.execute(
            "UPDATE tasks SET due_date = '2026-12-24', original_due_date = '2026-12-24', status = 'blocked' WHERE id = 1"
        )
        self.db.execute(
            "UPDATE tasks SET due_date = '2026-12-25', original_due_date = '2026-12-23' WHERE id = 2"
        )
        self.db.execute(
            "UPDATE tasks SET due_date = '2026-12-24', original_due_date = '2026-12-24' WHERE id = 3"
        )
        self.db.execute(
            """
            INSERT INTO tasks (
                id, task_no, title, team_id, project_id, creator_id, assignee_id,
                source, status, priority, progress, estimate_minutes,
                requires_review, version, created_at, updated_at,
                due_date, original_due_date
            ) VALUES (5, 'A-5', '按时边界任务', 10, 100, 2, 3,
                'manager_assigned', 'done', 'normal', 100, 30, 0, 1, 100, 100,
                '2026-12-24', '2026-12-24')
            """
        )
        self.db.commit()

    def tearDown(self):
        self.db.close()

    def query(self, name, params):
        return self.db.execute((QUERIES / name).read_text(encoding="utf-8"), params)

    def explain_query(self, name, params):
        sql = (QUERIES / name).read_text(encoding="utf-8")
        rows = self.db.execute("EXPLAIN QUERY PLAN " + sql, params).fetchall()
        return "\\n".join(str(row[3]) for row in rows)

    def reference_time_metrics(
        self, scope_type, scope_id, business_date, start, end, now
    ):
        """用原始任务/事件事实独立复算统计，不复用产品统计 SQL。"""
        if scope_type == "personal":
            task_rows = self.db.execute(
                """
                SELECT DISTINCT task.id, task.status, task.due_date,
                       task.original_due_date, task.updated_at
                FROM tasks task
                WHERE task.archived_at IS NULL
                  AND (
                      task.assignee_id = ?
                      OR EXISTS (
                          SELECT 1 FROM task_collaborators collaborator
                          WHERE collaborator.task_id = task.id
                            AND collaborator.user_id = ?
                      )
                  )
                """,
                (scope_id, scope_id),
            ).fetchall()
        else:
            scope_column = {"team": "team_id", "project": "project_id"}[scope_type]
            task_rows = self.db.execute(
                f"""
                SELECT id, status, due_date, original_due_date, updated_at
                FROM tasks
                WHERE {scope_column} = ? AND archived_at IS NULL
                """,
                (scope_id,),
            ).fetchall()
        tasks = {
            row[0]: {
                "status": row[1],
                "due_date": date.fromisoformat(row[2]) if row[2] else None,
                "original_due_date": (
                    date.fromisoformat(row[3]) if row[3] else None
                ),
                "updated_at": row[4],
            }
            for row in task_rows
        }
        visible_ids = set(tasks)
        current_date = date.fromisoformat(business_date)
        period_events = [
            row
            for row in self.db.execute(
                """
                SELECT task_id, event_type, created_at
                FROM task_events
                WHERE created_at >= ? AND created_at < ?
                """,
                (start, end),
            ).fetchall()
            if row[0] in visible_ids
        ]

        overdue = 0
        due_soon = 0
        overdue_buckets = [0, 0, 0, 0, 0]
        stale = 0
        for task in tasks.values():
            if task["status"] in ("done", "cancelled"):
                continue
            due_date = task["due_date"]
            if due_date is not None:
                days_overdue = (current_date - due_date).days
                if days_overdue > 0:
                    overdue += 1
                    if days_overdue <= 3:
                        overdue_buckets[0] += 1
                    elif days_overdue <= 7:
                        overdue_buckets[1] += 1
                    elif days_overdue <= 14:
                        overdue_buckets[2] += 1
                    elif days_overdue <= 30:
                        overdue_buckets[3] += 1
                    else:
                        overdue_buckets[4] += 1
                elif 0 <= (due_date - current_date).days <= 2:
                    due_soon += 1
            if task["updated_at"] < now - 7 * 24 * 60 * 60 * 1_000:
                stale += 1

        created = [event for event in period_events if event[1] == "task.created"]
        first_completed = [
            event for event in period_events if event[1] == "task.completed_first"
        ]
        repeated_completed = [
            event for event in period_events if event[1] == "task.completed_again"
        ]
        eligible = [
            event
            for event in first_completed
            if tasks[event[0]]["original_due_date"] is not None
        ]
        on_time = 0
        for event in eligible:
            original_due_date = tasks[event[0]]["original_due_date"]
            deadline = datetime.combine(
                original_due_date + timedelta(days=1),
                time.min,
                tzinfo=ZoneInfo("Asia/Shanghai"),
            )
            if event[2] < int(deadline.timestamp() * 1_000):
                on_time += 1

        latest_block_events = {}
        for task_id, event_type, created_at in self.db.execute(
            """
            SELECT task_id, event_type, created_at
            FROM task_events
            WHERE event_type IN ('task.blocked', 'task.unblocked')
              AND created_at <= ?
            ORDER BY created_at, id
            """,
            (now,),
        ).fetchall():
            if task_id in visible_ids:
                latest_block_events[task_id] = (event_type, created_at)

        blocked_buckets = [0, 0, 0, 0, 0]
        mismatches = 0
        for task_id, task in tasks.items():
            latest = latest_block_events.get(task_id)
            is_blocked = task["status"] == "blocked"
            if is_blocked and (latest is None or latest[0] != "task.blocked"):
                mismatches += 1
            elif not is_blocked and latest is not None and latest[0] == "task.blocked":
                mismatches += 1
            if is_blocked and latest is not None and latest[0] == "task.blocked":
                age = now - latest[1]
                if 0 <= age < 86_400_000:
                    blocked_buckets[0] += 1
                elif age < 345_600_000:
                    blocked_buckets[1] += 1
                elif age < 691_200_000:
                    blocked_buckets[2] += 1
                elif age < 1_296_000_000:
                    blocked_buckets[3] += 1
                else:
                    blocked_buckets[4] += 1

        return (
            overdue,
            len(created),
            len(first_completed),
            len(repeated_completed),
            len(eligible),
            on_time,
            due_soon,
            *overdue_buckets,
            stale,
            *blocked_buckets,
            mismatches,
        )


    def test_personal_summary_only_counts_assigned_or_collaborative_visible_tasks(self):
        self.db.execute(
            "INSERT INTO task_collaborators (task_id, user_id, role, created_at) VALUES (1, 2, 'observer', 100)"
        )
        row = self.query("personal_task_summary.sql", (3,)).fetchone()
        self.assertEqual(row, (4, 0, 1, 1, 0, 2))
        manager_row = self.query("personal_task_summary.sql", (2,)).fetchone()
        self.assertEqual(manager_row, (1, 0, 0, 1, 0, 0))

    def test_personal_summary_returns_zero_counts_when_no_tasks_are_visible(self):
        self.assertEqual(
            self.query("personal_task_summary.sql", (1,)).fetchone(),
            (0, 0, 0, 0, 0, 0),
        )

    def test_team_workload_is_scope_filtered_and_includes_zero_task_members(self):
        rows = self.query("team_member_workload.sql", (2, 10, None)).fetchall()
        self.assertEqual(
            rows,
            [
                (10, "团队 A", 1, "管理员", 0, 0, 0, 0, 0, 0, 0),
                (10, "团队 A", 2, "团队经理", 0, 0, 0, 0, 0, 0, 0),
                (10, "团队 A", 3, "团队成员", 2, 180, 2, 0, 1, 1, 0),
            ],
        )
        self.assertEqual(self.query("team_member_workload.sql", (4, 10, None)).fetchall(), [])

    def _insert_risk_tasks(self):
        rows = [
            (6, "A-6", "临近截止", "2026-12-27"),
            (7, "A-7", "逾期四天", "2026-12-21"),
            (8, "A-8", "逾期七天", "2026-12-18"),
            (9, "A-9", "逾期八天", "2026-12-17"),
            (10, "A-10", "逾期十五天", "2026-12-10"),
            (11, "A-11", "逾期三十一天", "2026-11-24"),
            (12, "A-12", "超过临近截止窗口", "2026-12-28"),
        ]
        self.db.executemany(
            """
            INSERT INTO tasks (
                id, task_no, title, team_id, project_id, creator_id, assignee_id,
                source, status, priority, progress, estimate_minutes,
                requires_review, version, created_at, updated_at, due_date, original_due_date
            ) VALUES (?, ?, ?, 10, 100, 2, 3, 'manager_assigned', 'in_progress',
                'normal', 20, 30, 0, 1, 100, 100, ?, ?)
            """,
            [(task_id, task_no, title, due_date, due_date) for task_id, task_no, title, due_date in rows],
        )
        now = 1_798_214_400_000
        cutoff = now - 7 * 24 * 60 * 60 * 1_000
        self.db.executemany(
            "UPDATE tasks SET updated_at = ? WHERE id = ?",
            [
                (cutoff, 6),
                (cutoff - 1, 8),
                (cutoff + 1, 10),
                (cutoff + 1, 12),
            ],
        )

    def test_personal_time_metrics_use_business_date_and_visible_task_scope(self):
        self._insert_risk_tasks()
        self.db.execute(
            """
            INSERT INTO tasks (
                id, task_no, title, team_id, project_id, creator_id, assignee_id,
                source, status, priority, progress, estimate_minutes,
                requires_review, version, created_at, updated_at,
                due_date, original_due_date
            ) VALUES (
                13, 'A-13', '仅协作可见', 10, 100, 2, 2,
                'manager_assigned', 'todo', 'normal', 0, 30,
                0, 1, 100, 100, '2026-12-26', '2026-12-26'
            )
            """
        )
        self.db.execute(
            "INSERT INTO task_collaborators (task_id, user_id, role, created_at) VALUES (13, 3, 'observer', 100)"
        )
        start = 1_795_622_400_000
        end = 1_798_214_400_000
        deadline_exclusive = 1_798_128_000_000
        self.db.executemany(
            """
            INSERT INTO task_events (
                task_id, actor_id, event_type, created_at
            ) VALUES (?, 2, ?, ?)
            """,
            [
                (1, "task.created", start + 10),
                (2, "task.created", start + 20),
                (4, "task.created", start + 30),
                (13, "task.created", start + 40),
                (3, "task.completed_first", deadline_exclusive - 1),
                (5, "task.completed_first", deadline_exclusive),
                (3, "task.completed_again", deadline_exclusive + 10),
            ],
        )
        row = self.query(
            "personal_task_time_metrics.sql",
            (3, "2026-12-25", start, end, end),
        ).fetchone()
        expected = self.reference_time_metrics(
            "personal", 3, "2026-12-25", start, end, end
        )
        self.assertEqual(
            expected,
            (6, 3, 2, 1, 2, 1, 3, 1, 2, 1, 1, 1, 7, 0, 0, 0, 0, 0, 1),
        )
        self.assertEqual(row, expected)

    def test_personal_blocked_events_are_aggregated_inside_sql_and_clipped(self):
        start = 1_795_622_400_000
        end = 1_798_214_400_000
        self.db.executemany(
            """
            INSERT INTO task_events (task_id, actor_id, event_type, created_at)
            VALUES (?, 2, ?, ?)
            """,
            [
                (1, "task.blocked", start - 100),
                (2, "task.blocked", start + 1_000),
                (2, "task.unblocked", start + 1_500),
            ],
        )
        row = self.query(
            "personal_task_blocked_events.sql",
            (3, start, end),
        ).fetchone()
        self.assertEqual(row, (end - start + 500, 0))

    def test_personal_blocked_events_reject_unpaired_transitions(self):
        start = 1_795_622_400_000
        end = 1_798_214_400_000
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                """
                INSERT INTO task_events (task_id, actor_id, event_type, created_at)
                VALUES (2, 2, 'task.unblocked', ?)
                """,
                (start + 1_000,),
            )
        self.db.execute(
            """
            INSERT INTO task_events (task_id, actor_id, event_type, created_at)
            VALUES (3, 2, 'task.blocked', ?)
            """,
            (start + 1_000,),
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                """
                INSERT INTO task_events (task_id, actor_id, event_type, created_at)
                VALUES (3, 2, 'task.unblocked', ?)
                """,
                (start + 500,),
            )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                """
                INSERT INTO task_events (task_id, actor_id, event_type, created_at)
                VALUES (3, 2, 'task.blocked', ?)
                """,
                (start + 2_000,),
            )
        row = self.query(
            "personal_task_blocked_events.sql",
            (3, start, end),
        ).fetchone()
        self.assertEqual(row, (end - start - 1_000, 0))

    def test_blocked_interval_migration_backfills_and_guards_event_history(self):
        migration_sql = (MIGRATIONS / "0027_task_blocked_intervals.sql").read_text(
            encoding="utf-8"
        )
        db = sqlite3.connect(":memory:")
        db.execute("PRAGMA foreign_keys = ON")
        db.executescript(
            """
            CREATE TABLE tasks (id INTEGER PRIMARY KEY);
            CREATE TABLE task_events (
                id INTEGER PRIMARY KEY,
                task_id INTEGER NOT NULL,
                event_type TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );
            INSERT INTO tasks (id) VALUES (1);
            INSERT INTO task_events (id, task_id, event_type, created_at) VALUES
                (1, 1, 'task.blocked', 100),
                (2, 1, 'task.unblocked', 200),
                (3, 1, 'task.blocked', 300);
            """
        )
        db.executescript(migration_sql)
        intervals = db.execute(
            """
            SELECT task_id, blocked_event_id, unblocked_event_id, started_at, ended_at
            FROM task_blocked_intervals ORDER BY started_at
            """
        ).fetchall()
        self.assertEqual(intervals, [(1, 1, 2, 100, 200), (1, 3, None, 300, None)])
        with self.assertRaises(sqlite3.IntegrityError):
            db.execute(
                "INSERT INTO task_events (task_id, event_type, created_at) VALUES (1, 'task.blocked', 400)"
            )
        db.execute(
            "INSERT INTO task_events (task_id, event_type, created_at) VALUES (1, 'task.unblocked', 400)"
        )
        self.assertEqual(
            db.execute(
                "SELECT unblocked_event_id, ended_at FROM task_blocked_intervals WHERE blocked_event_id=3"
            ).fetchone(),
            (4, 400),
        )
        db.close()

        for invalid_events in (
            [(1, "task.unblocked", 100)],
            [(1, "task.blocked", 100), (1, "task.blocked", 200)],
            [
                (1, "task.blocked", 100),
                (1, "task.unblocked", 200),
                (1, "task.unblocked", 300),
            ],
            [
                (1, "task.blocked", 200),
                (1, "task.unblocked", 100),
            ],
        ):
            invalid_db = sqlite3.connect(":memory:")
            invalid_db.execute("PRAGMA foreign_keys = ON")
            invalid_db.executescript(
                """
                CREATE TABLE tasks (id INTEGER PRIMARY KEY);
                CREATE TABLE task_events (
                    id INTEGER PRIMARY KEY,
                    task_id INTEGER NOT NULL,
                    event_type TEXT NOT NULL,
                    created_at INTEGER NOT NULL
                );
                INSERT INTO tasks (id) VALUES (1);
                """
            )
            invalid_db.executemany(
                "INSERT INTO task_events (task_id, event_type, created_at) VALUES (?, ?, ?)",
                invalid_events,
            )
            with self.assertRaises(sqlite3.IntegrityError):
                invalid_db.executescript(migration_sql)
            invalid_db.close()

    def _insert_time_events(self, start, deadline_exclusive):
        self.db.executemany(
            """
            INSERT INTO task_events (
                task_id, actor_id, event_type, created_at
            ) VALUES (?, 2, ?, ?)
            """,
            [
                (1, "task.created", start + 10),
                (2, "task.created", start + 20),
                (4, "task.created", start + 30),
                (3, "task.completed_first", deadline_exclusive - 1),
                (5, "task.completed_first", deadline_exclusive),
                (3, "task.completed_again", deadline_exclusive + 10),
            ],
        )

    def test_team_time_metrics_include_all_team_tasks_and_enforce_team_scope(self):
        self._insert_risk_tasks()
        start = 1_795_622_400_000
        end = 1_798_214_400_000
        deadline_exclusive = 1_798_128_000_000
        self._insert_time_events(start, deadline_exclusive)

        row = self.query(
            "scope_task_time_metrics.sql",
            (2, "team", 10, "2026-12-25", start, end, end),
        ).fetchone()
        self.assertEqual(row, (1, 6, 2, 2, 1, 2, 1, 2, 1, 2, 1, 1, 1, 6, 0, 0, 0, 0, 0, 1))
        self.assertEqual(
            row[1:],
            self.reference_time_metrics("project", 100, "2026-12-25", start, end, end),
        )
        self.assertEqual(
            row[1:],
            self.reference_time_metrics("team", 10, "2026-12-25", start, end, end),
        )

        denied = self.query(
            "scope_task_time_metrics.sql",
            (4, "team", 10, "2026-12-25", start, end, end),
        ).fetchone()
        self.assertEqual(denied, (0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0))

    def test_project_time_metrics_require_project_membership_or_team_scope_grant(self):
        self._insert_risk_tasks()
        start = 1_795_622_400_000
        end = 1_798_214_400_000
        deadline_exclusive = 1_798_128_000_000
        self._insert_time_events(start, deadline_exclusive)

        row = self.query(
            "scope_task_time_metrics.sql",
            (2, "project", 100, "2026-12-25", start, end, end),
        ).fetchone()
        self.assertEqual(row, (1, 6, 2, 2, 1, 2, 1, 2, 1, 2, 1, 1, 1, 6, 0, 0, 0, 0, 0, 1))

        denied = self.query(
            "scope_task_time_metrics.sql",
            (4, "project", 100, "2026-12-25", start, end, end),
        ).fetchone()
        self.assertEqual(denied, (0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0))

    def test_current_blocked_age_buckets_and_state_event_mismatches(self):
        self._insert_risk_tasks()
        now = 1_798_214_400_000
        day = 24 * 60 * 60 * 1_000
        self.db.execute(
            "UPDATE tasks SET status = 'blocked' WHERE id IN (2, 3, 5, 6, 7, 9)"
        )
        self.db.execute(
            "UPDATE tasks SET status = 'in_progress' WHERE id = 8"
        )
        self.db.executemany(
            """
            INSERT INTO task_events (task_id, actor_id, event_type, created_at)
            VALUES (?, 2, ?, ?)
            """,
            [
                (1, "task.blocked", now - day // 2),
                (2, "task.blocked", now - day),
                (3, "task.blocked", now - 4 * day),
                (5, "task.blocked", now - 8 * day),
                (6, "task.blocked", now - 15 * day),
                (8, "task.blocked", now - 2 * day),
                (9, "task.blocked", now - 20 * day),
                (9, "task.unblocked", now - 19 * day),
            ],
        )

        row = self.query(
            "personal_task_time_metrics.sql",
            (3, "2026-12-25", now - 30 * day, now, now),
        ).fetchone()
        self.assertEqual(row[13:19], (1, 1, 1, 1, 1, 3))
        self.assertEqual(
            row,
            self.reference_time_metrics("personal", 3, "2026-12-25", now - 30 * day, now, now),
        )

        team = self.query(
            "scope_task_time_metrics.sql",
            (2, "team", 10, "2026-12-25", now - 30 * day, now, now),
        ).fetchone()
        self.assertEqual(team[-6:], (1, 1, 1, 1, 1, 3))
        self.assertEqual(
            team[1:],
            self.reference_time_metrics("team", 10, "2026-12-25", now - 30 * day, now, now),
        )

        project = self.query(
            "scope_task_time_metrics.sql",
            (2, "project", 100, "2026-12-25", now - 30 * day, now, now),
        ).fetchone()
        self.assertEqual(project[-6:], (1, 1, 1, 1, 1, 3))
        self.assertEqual(
            project[1:],
            self.reference_time_metrics("project", 100, "2026-12-25", now - 30 * day, now, now),
        )

        denied = self.query(
            "scope_task_time_metrics.sql",
            (4, "team", 10, "2026-12-25", now - 30 * day, now, now),
        ).fetchone()
        self.assertEqual(denied[-6:], (0, 0, 0, 0, 0, 0))

    def test_blocked_reason_distribution_uses_latest_update_and_enforces_scope(self):
        self.db.execute("UPDATE tasks SET status = 'blocked' WHERE id = 2")
        self.db.executemany(
            """
            INSERT INTO task_updates (
                task_id, author_id, progress_before, progress_after,
                content, blocker, next_step, created_at
            ) VALUES (?, 2, 0, 10, '进展记录', ?, '继续处理', ?)
            """,
            [
                (1, "外部依赖", 100),
                (1, None, 200),
                (2, "需求待确认", 150),
                (4, "跨团队阻塞原因", 160),
            ],
        )

        personal = self.query(
            "personal_task_blocked_reasons.sql",
            (3,),
        ).fetchall()
        self.assertEqual(personal, [("未填写", 1), ("需求待确认", 1)])

        team = self.query(
            "scope_task_blocked_reasons.sql",
            (2, "team", 10),
        ).fetchall()
        self.assertEqual(team, [("未填写", 1), ("需求待确认", 1)])

        project = self.query(
            "scope_task_blocked_reasons.sql",
            (2, "project", 100),
        ).fetchall()
        self.assertEqual(project, [("未填写", 1), ("需求待确认", 1)])

        denied = self.query(
            "scope_task_blocked_reasons.sql",
            (4, "team", 10),
        ).fetchall()
        self.assertEqual(denied, [])

    def test_scope_blocked_events_are_aggregated_and_isolated(self):
        start = 1_795_622_400_000
        end = 1_798_214_400_000
        self.db.executemany(
            """
            INSERT INTO task_events (task_id, actor_id, event_type, created_at)
            VALUES (?, 2, ?, ?)
            """,
            [
                (1, "task.blocked", start - 100),
                (2, "task.blocked", start + 1_000),
                (2, "task.unblocked", start + 1_500),
                (4, "task.blocked", start + 1_200),
            ],
        )
        row = self.query(
            "scope_task_blocked_events.sql",
            (2, "team", 10, start, end),
        ).fetchone()
        self.assertEqual(row, (end - start + 500, 0))

        denied = self.query(
            "scope_task_blocked_events.sql",
            (4, "team", 10, start, end),
        ).fetchone()
        self.assertEqual(denied, (0, 0))
        project = self.query(
            "scope_task_blocked_events.sql",
            (2, "project", 100, start, end),
        ).fetchone()
        self.assertEqual(project, (end - start + 500, 0))

    def test_personal_blocked_events_clip_open_interval_to_window_start(self):
        start = 1_795_622_400_000
        end = 1_798_214_400_000
        self.db.execute(
            """
            INSERT INTO task_events (task_id, actor_id, event_type, created_at)
            VALUES (1, 2, 'task.blocked', ?)
            """,
            (start - 1_000,),
        )
        row = self.query(
            "personal_task_blocked_events.sql",
            (3, start, end),
        ).fetchone()
        self.assertEqual(row, (end - start, 0))

    def test_personal_blocked_events_return_aggregate_dto_shape(self):
        start = 1_795_622_400_000
        end = 1_798_214_400_000
        row = self.query(
            "personal_task_blocked_events.sql",
            (3, start, end),
        ).fetchone()
        self.assertEqual(row, (0, 0))


    def _insert_trend_events(self, start):
        day = 86_400_000
        self.db.executemany(
            """
            INSERT INTO task_events (
                task_id, actor_id, event_type, created_at
            ) VALUES (?, 2, ?, ?)
            """,
            [
                (1, "task.created", start + 10),
                (2, "task.created", start + 4 * day + 10),
                (4, "task.created", start + day + 10),
                (3, "task.completed_first", start + 5 * day + 10),
                (3, "task.completed_again", start + 6 * day + 10),
            ],
        )

    def test_personal_trends_fill_empty_buckets_and_follow_shanghai_calendar(self):
        start = 1_795_622_400_000
        end = 1_798_214_400_000
        self._insert_trend_events(start)

        daily = self.query(
            "personal_task_time_trends.sql",
            (3, start, end, "day"),
        ).fetchall()
        self.assertEqual(len(daily), 30)
        self.assertEqual(daily[0], ("day", "2026-11-26", 1, 0, 0))
        self.assertEqual(daily[4], ("day", "2026-11-30", 1, 0, 0))
        self.assertEqual(daily[5], ("day", "2026-12-01", 0, 1, 0))
        self.assertEqual(daily[6], ("day", "2026-12-02", 0, 0, 1))
        self.assertEqual(daily[1], ("day", "2026-11-27", 0, 0, 0))

        weekly = self.query(
            "personal_task_time_trends.sql",
            (3, start, end, "week"),
        ).fetchall()
        self.assertEqual(
            weekly,
            [
                ("week", "2026-11-23", 1, 0, 0),
                ("week", "2026-11-30", 1, 1, 1),
                ("week", "2026-12-07", 0, 0, 0),
                ("week", "2026-12-14", 0, 0, 0),
                ("week", "2026-12-21", 0, 0, 0),
            ],
        )

        monthly = self.query(
            "personal_task_time_trends.sql",
            (3, start, end, "month"),
        ).fetchall()
        self.assertEqual(
            monthly,
            [
                ("month", "2026-11-01", 2, 0, 0),
                ("month", "2026-12-01", 0, 1, 1),
            ],
        )

    def test_scope_trends_apply_authorized_team_and_project_filters(self):
        start = 1_795_622_400_000
        end = 1_798_214_400_000
        self._insert_trend_events(start)

        team = self.query(
            "scope_task_time_trends.sql",
            (2, "team", 10, start, end, "week"),
        ).fetchall()
        self.assertEqual(team[0], ("week", "2026-11-23", 1, 0, 0))
        self.assertEqual(team[1], ("week", "2026-11-30", 1, 1, 1))
        self.assertEqual(len(team), 5)

        project = self.query(
            "scope_task_time_trends.sql",
            (2, "project", 100, start, end, "month"),
        ).fetchall()
        self.assertEqual(project[0], ("month", "2026-11-01", 2, 0, 0))
        self.assertEqual(project[1], ("month", "2026-12-01", 0, 1, 1))

        self.assertEqual(
            self.query(
                "scope_task_time_trends.sql",
                (4, "team", 10, start, end, "day"),
            ).fetchall(),
            [],
        )

    def test_time_analytics_queries_use_task_event_lookup_indexes(self):
        start = 1_795_622_400_000
        end = 1_798_214_400_000
        cases = [
            ("personal_task_time_metrics.sql", (3, "2026-12-25", start, end, end),
             "idx_task_events_analytics_event_range"),
            ("scope_task_time_metrics.sql", (2, "team", 10, "2026-12-25", start, end, end),
             "idx_task_events_analytics_event_range"),
            ("personal_task_time_trends.sql", (3, start, end, "day"),
             "idx_task_events_analytics_event_range"),
            ("scope_task_time_trends.sql", (2, "team", 10, start, end, "day"),
             "idx_task_events_analytics_event_range"),
            ("personal_task_blocked_reasons.sql", (3,),
             "idx_task_updates_task_created_id"),
            ("scope_task_blocked_reasons.sql", (2, "team", 10),
             "idx_task_updates_task_created_id"),
        ]

        for query_name, params, expected_index in cases:
            with self.subTest(query=query_name):
                plan = self.explain_query(query_name, params)
                self.assertIn(
                    expected_index,
                    plan,
                    f"{query_name} must use {expected_index}; query plan:\\n{plan}",
                )

    def test_scope_time_metrics_materializes_visible_tasks_once(self):
        start = 1_795_622_400_000
        end = 1_798_214_400_000
        cases = [
            ("team", 10, 2),
            ("team", 20, 5),
            ("project", 100, 2),
        ]

        for scope_type, scope_id, actor_id in cases:
            with self.subTest(scope=scope_type, scope_id=scope_id):
                plan = self.explain_query(
                    "scope_task_time_metrics.sql",
                    (actor_id, scope_type, scope_id, "2026-12-25", start, end, end),
                )
                self.assertIn("MATERIALIZE visible_tasks", plan)
                self.assertEqual(
                    plan.count("SCAN task USING INDEX idx_tasks_active_updated_id"),
                    1,
                    "Scope metrics must scan the active task index once per request",
                )

    def test_blocked_reason_queries_seek_latest_update_per_task(self):
        cases = [
            ("personal_task_blocked_reasons.sql", (3,)),
            ("scope_task_blocked_reasons.sql", (2, "team", 10)),
        ]
        for query_name, params in cases:
            with self.subTest(query=query_name):
                plan = self.explain_query(query_name, params)
                self.assertIn(
                    "SEARCH candidate USING COVERING INDEX idx_task_updates_task_created_id",
                    plan,
                    f"{query_name} must seek the latest update per task: {plan}",
                )
                self.assertNotIn(
                    "SCAN task_update USING INDEX idx_task_updates_task_created_id",
                    plan,
                    f"{query_name} must not rank-scan all historical updates: {plan}",
                )

    def test_current_blocked_age_queries_use_latest_event_index(self):
        now = 1_798_214_400_000
        cases = [
            ("personal_task_time_metrics.sql", (3, "2026-12-25", now - 30 * 86_400_000, now, now)),
            ("scope_task_time_metrics.sql", (2, "team", 10, "2026-12-25",
             now - 30 * 86_400_000, now, now)),
        ]
        for query_name, params in cases:
            with self.subTest(query=query_name):
                plan = self.explain_query(query_name, params)
                self.assertIn(
                    "idx_task_events_blocked_task_latest",
                    plan,
                    f"{query_name} must use the latest task event index: {plan}",
                )

    def test_blocked_interval_queries_use_overlap_indexes(self):
        now = 1_798_214_400_000
        cases = [
            ("personal_task_blocked_events.sql", (3, now - 30 * 86_400_000, now)),
            ("scope_task_blocked_events.sql", (2, "team", 10, now - 30 * 86_400_000, now)),
        ]
        for query_name, params in cases:
            with self.subTest(query=query_name):
                plan = self.explain_query(query_name, params)
                self.assertIn(
                    "idx_task_blocked_intervals_closed_overlap",
                    plan,
                    f"{query_name} must range-seek closed intervals by task/end time: {plan}",
                )
                self.assertIn(
                    "idx_task_blocked_intervals_open_task",
                    plan,
                    f"{query_name} must seek the single open interval per visible task: {plan}",
                )
                self.assertNotIn(
                    "SCAN task_blocked_intervals",
                    plan,
                    f"{query_name} must not scan the global interval projection: {plan}",
                )

    def test_project_progress_excludes_cancelled_from_active_count_and_isolates_scope(self):
        row = self.query("project_progress.sql", (2, 100)).fetchone()
        self.assertEqual(row, (100, "项目 A", 10, "团队 A", 4, 2, 0, 4, 270, 15000))
        self.assertIsNone(self.query("project_progress.sql", (4, 100)).fetchone())


if __name__ == "__main__":
    unittest.main()
