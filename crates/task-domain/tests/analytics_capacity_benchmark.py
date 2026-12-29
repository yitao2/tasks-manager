#!/usr/bin/env python3
"""Run reproducible SQLite baselines for analytics query scaling.

This is a local SQLite benchmark, not a substitute for Cloudflare D1 rows_read,
duration, CPU, or remote concurrency measurements.
"""

import argparse
import json
import statistics
import time

from test_analytics_queries import AnalyticsQueryTests, QUERIES


DAY_MS = 24 * 60 * 60 * 1000
NOW_MS = 1_798_214_400_000
START_MS = NOW_MS - 30 * DAY_MS
TODAY = "2026-12-25"

PROFILES = {
    "small": {"tasks": 2_000, "events": 50_000, "updates": 20_000},
    "target": {"tasks": 10_000, "events": 500_000, "updates": 100_000},
    "stress": {"tasks": 25_000, "events": 1_500_000, "updates": 300_000},
    # Target-scale event history across a full year while reports still query 30 days.
    "history": {
        "tasks": 10_000,
        "events": 500_000,
        "updates": 100_000,
        "history_days": 365,
    },
}


def insert_in_batches(db, sql, rows, batch_size=10_000):
    """Insert a generated row stream without materializing the full dataset."""
    batch = []
    for row in rows:
        batch.append(row)
        if len(batch) >= batch_size:
            db.executemany(sql, batch)
            batch.clear()
    if batch:
        db.executemany(sql, batch)


def build_tasks(profile, db):
    task_count = profile["tasks"]
    event_count = profile["events"]
    update_count = profile["updates"]
    history_days = profile.get("history_days", 30)
    history_start_ms = NOW_MS - history_days * DAY_MS
    if event_count % task_count or update_count % task_count:
        raise ValueError("events and updates must divide evenly across tasks")

    events_per_task = event_count // task_count
    updates_per_task = update_count // task_count

    # Add a second team manager so selective personal/team Scope reads are benchmarked too.
    db.execute(
        """
        INSERT INTO users (
            id, username, username_normalized, display_name, password_hash,
            status, force_password_reset, auth_version, created_at, updated_at
        ) VALUES (5, 'capacity-manager-b', 'capacity-manager-b', '容量团队经理 B',
                  'test-hash', 'active', 0, 0, 100, 100)
        """
    )
    db.execute("INSERT INTO team_members (team_id, user_id, joined_at) VALUES (20, 5, 100)")
    db.execute(
        """
        INSERT INTO users (
            id, username, username_normalized, display_name, password_hash,
            status, force_password_reset, auth_version, created_at, updated_at
        ) VALUES (6, 'capacity-sparse-user', 'capacity-sparse-user', '稀疏任务用户',
                  'test-hash', 'active', 0, 0, 100, 100)
        """
    )
    db.execute(
        "INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at) "
        "VALUES (30, 'capacity-sparse-team', '稀疏任务团队', 1, 100, 100)"
    )
    db.execute("INSERT INTO team_members (team_id, user_id, joined_at) VALUES (30, 6, 100)")
    db.execute(
        "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) "
        "VALUES (6, 4, 'team', 30, 1, 100)"
    )
    db.execute(
        """
        INSERT INTO user_roles (
            user_id, role_id, scope_type, scope_id, granted_by, created_at
        ) VALUES (5, 7, 'team', 20, 1, 100)
        """
    )

    task_rows = []
    for index in range(task_count):
        task_id = 10_000 + index
        is_team_b = index % 5 == 0
        team_id = 20 if is_team_b else 10
        project_id = None if is_team_b else 100
        creator_id = 5 if is_team_b else 2
        assignee_id = 4 if is_team_b else 3
        is_blocked = index % 10 in (0, 2)
        is_done = index % 10 in (1, 3)
        status = "blocked" if is_blocked else ("done" if is_done else "in_progress")
        progress = 100 if is_done else 40
        created_at = history_start_ms + (index % history_days) * DAY_MS
        updated_at = created_at + events_per_task * 1_000
        completed_at = updated_at if is_done else None
        due_date = "2026-12-25"
        task_rows.append((
            task_id,
            f"CAP-{task_id}",
            f"容量基准任务 {task_id}",
            team_id,
            project_id,
            creator_id,
            assignee_id,
            "manager_assigned",
            status,
            "normal",
            progress,
            30,
            0,
            1,
            created_at,
            updated_at,
            due_date,
            due_date,
            completed_at,
        ))

    db.executemany(
        """
        INSERT INTO tasks (
            id, task_no, title, team_id, project_id, creator_id, assignee_id,
            source, status, priority, progress, estimate_minutes,
            requires_review, version, created_at, updated_at,
            due_date, original_due_date, completed_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        """,
        task_rows,
    )

    # Sparse-user fixture is intentionally the oldest visible task, forcing an ordered
    # first-page query to walk past the rest of the task index before finding one row.
    sparse_task_id = 10_000 + task_count + 10_000
    db.execute(
        """
        INSERT INTO tasks (
            id, task_no, title, team_id, project_id, creator_id, assignee_id,
            source, status, priority, progress, estimate_minutes,
            requires_review, version, created_at, updated_at
        ) VALUES (?, 'CAP-SPARSE', '稀疏用户唯一任务', 30, NULL, 6, 6,
                  'self_created', 'in_progress', 'normal', 40, 30, 0, 1, ?, ?)
        """,
        (sparse_task_id, history_start_ms, history_start_ms),
    )

    def event_rows():
        for index in range(task_count):
            task_id = 10_000 + index
            is_blocked = index % 10 in (0, 2)
            is_done = index % 10 in (1, 3)
            created_at = history_start_ms + (index % history_days) * DAY_MS
            for event_index in range(events_per_task):
                if event_index == 0:
                    event_type = "task.created"
                elif is_done and event_index == events_per_task - 1:
                    event_type = "task.completed_first"
                elif is_blocked and event_index == events_per_task - 1:
                    event_type = "task.blocked"
                elif event_index % 10 == 2:
                    event_type = "task.blocked"
                elif event_index % 10 == 3:
                    event_type = "task.unblocked"
                else:
                    event_type = "task.progress_updated"
                yield (
                    task_id,
                    5 if index % 5 == 0 else 2,
                    event_type,
                    None,
                    None,
                    None,
                    None,
                    created_at + event_index * 1_000,
                )

    insert_in_batches(
        db,
        """
        INSERT INTO task_events (
            task_id, actor_id, event_type, field_name, old_value,
            new_value, reason, created_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
        """,
        event_rows(),
    )

    def update_rows():
        for index in range(task_count):
            task_id = 10_000 + index
            is_blocked = index % 10 == 0
            created_at = history_start_ms + (index % history_days) * DAY_MS
            for update_index in range(updates_per_task):
                progress_before = min(99, update_index * 5)
                progress_after = min(100, progress_before + 1)
                yield (
                    task_id,
                    5 if index % 10 == 0 else 2,
                    progress_before,
                    progress_after,
                    f"容量基准进展 {update_index + 1}",
                    "等待外部依赖" if is_blocked else None,
                    "继续跟进" if is_blocked else None,
                    created_at + update_index * 2_000,
                )

    insert_in_batches(
        db,
        """
        INSERT INTO task_updates (
            task_id, author_id, progress_before, progress_after,
            content, blocker, next_step, created_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
        """,
        update_rows(),
    )
    db.commit()
    return {
        "synthetic_tasks": task_count,
        "synthetic_task_events": event_count,
        "synthetic_task_updates": update_count,
        "events_per_task": events_per_task,
        "updates_per_task": updates_per_task,
    }


def percentile(samples, ratio):
    ordered = sorted(samples)
    index = min(len(ordered) - 1, max(0, int((len(ordered) * ratio + 0.999999)) - 1))
    return ordered[index]


def benchmark_queries(test_case, repeats):
    db = test_case.db
    now = str(NOW_MS)
    start = str(START_MS)
    end = str(NOW_MS)
    granularity = "day"

    specs = {
        # Match the production task-list smoke: no explicit Scope filter, mine_only=true,
        # keyset cursor absent on the first page, and one look-ahead row.
        "task_list.mine_only": (
            "task_list.sql",
            (3, None, None, None, 1, None, None, None, None, 51, None, None),
        ),
        "task_list.mine_only_sparse": (
            "task_list.sql",
            (6, None, None, None, 1, None, None, None, None, 51, None, None),
        ),
        "personal.metrics": ("personal_task_time_metrics.sql", (3, TODAY, start, end, now)),
        "personal.trends": ("personal_task_time_trends.sql", (3, start, end, granularity)),
        "personal.blocked_reasons": ("personal_task_blocked_reasons.sql", (3,)),
        "personal.blocked_events": ("personal_task_blocked_events.sql", (3, start, end)),
        "personal_selective.metrics": ("personal_task_time_metrics.sql", (4, TODAY, start, end, now)),
        "personal_selective.trends": ("personal_task_time_trends.sql", (4, start, end, granularity)),
        "personal_selective.blocked_reasons": ("personal_task_blocked_reasons.sql", (4,)),
        "personal_selective.blocked_events": ("personal_task_blocked_events.sql", (4, start, end)),
    }
    for scope_type, scope_id, actor_id in (
        ("team", 10, 2),
        ("team_selective", 20, 5),
        ("project", 100, 2),
    ):
        prefix = scope_type
        query_scope_type = "team" if scope_type.startswith("team") else "project"
        specs[f"{prefix}.metrics"] = (
            "scope_task_time_metrics.sql",
            (actor_id, query_scope_type, scope_id, TODAY, start, end, now),
        )
        specs[f"{prefix}.trends"] = (
            "scope_task_time_trends.sql",
            (actor_id, query_scope_type, scope_id, start, end, granularity),
        )
        specs[f"{prefix}.blocked_reasons"] = (
            "scope_task_blocked_reasons.sql",
            (actor_id, query_scope_type, scope_id),
        )
        specs[f"{prefix}.blocked_events"] = (
            "scope_task_blocked_events.sql",
            (actor_id, query_scope_type, scope_id, start, end),
        )

    results = {}
    for key, (query_name, params) in specs.items():
        query_sql = (QUERIES / query_name).read_text(encoding="utf-8")

        plan = [row[3] for row in db.execute("EXPLAIN QUERY PLAN " + query_sql, params).fetchall()]
        if not plan:
            raise RuntimeError(f"{key}: EXPLAIN QUERY PLAN returned no steps")
        if query_name == "scope_task_time_metrics.sql":
            task_index_scans = sum(
                "SCAN task USING INDEX idx_tasks_active_updated_id" in item
                for item in plan
            )
            if not any("MATERIALIZE visible_tasks" in item for item in plan):
                raise RuntimeError(f"{key}: production Scope metrics must materialize visible_tasks")
            if task_index_scans != 1:
                raise RuntimeError(
                    f"{key}: production Scope metrics must scan the active task index once; "
                    f"found {task_index_scans}"
                )

        db.execute(query_sql, params).fetchall()  # warm cache once
        samples = []
        row_counts = []
        for _ in range(repeats):
            started = time.perf_counter()
            rows = db.execute(query_sql, params).fetchall()
            row_counts.append(len(rows))
            samples.append((time.perf_counter() - started) * 1_000)

        if len(set(row_counts)) != 1:
            raise RuntimeError(
                f"{key}: result row count changed across repeats: {row_counts}"
            )

        p50_ms = round(statistics.median(samples), 2)
        p95_ms = round(percentile(samples, 0.95), 2)
        p99_ms = round(percentile(samples, 0.99), 2)
        max_ms = round(max(samples), 2)
        if not 0 <= p50_ms <= p95_ms <= p99_ms <= max_ms:
            raise RuntimeError(
                f"{key}: invalid latency percentile order: "
                f"p50={p50_ms}, p95={p95_ms}, p99={p99_ms}, max={max_ms}"
            )

        results[key] = {
            "query": query_name,
            "sample_count": len(samples),
            "rows_returned": row_counts[0],
            "p50_ms": p50_ms,
            "p95_ms": p95_ms,
            "p99_ms": p99_ms,
            "max_ms": max_ms,
            "explain": plan,
        }

    # 对照实验：生产查询显式物化 visible_tasks；inline 变体模拟优化前的重复 CTE 展开。
    # 只有结果逐列完全相同才报告延迟；该探针不参与生产请求。
    for prefix in ("team", "team_selective", "project"):
        key = f"{prefix}.metrics"
        query_name, params = specs[key]
        production_sql = (QUERIES / query_name).read_text(encoding="utf-8")
        cte_anchor = "visible_tasks AS MATERIALIZED ("
        if production_sql.count(cte_anchor) != 1:
            raise RuntimeError(
                f"{key}: expected exactly one production MATERIALIZED visible_tasks CTE"
            )
        inline_sql = production_sql.replace(
            cte_anchor, "visible_tasks AS (", 1
        )

        production_rows = [
            tuple(row) for row in db.execute(production_sql, params).fetchall()
        ]
        inline_rows = [
            tuple(row) for row in db.execute(inline_sql, params).fetchall()
        ]
        if production_rows != inline_rows:
            raise RuntimeError(
                f"{key}: inline variant changed production query result"
            )

        plan = [
            row[3]
            for row in db.execute("EXPLAIN QUERY PLAN " + inline_sql, params).fetchall()
        ]
        if not plan:
            raise RuntimeError(f"{key}: inline EXPLAIN QUERY PLAN returned no steps")

        db.execute(inline_sql, params).fetchall()  # warm cache once
        samples = []
        row_counts = []
        for _ in range(repeats):
            started = time.perf_counter()
            rows = db.execute(inline_sql, params).fetchall()
            row_counts.append(len(rows))
            samples.append((time.perf_counter() - started) * 1_000)

        if len(set(row_counts)) != 1 or row_counts[0] != len(production_rows):
            raise RuntimeError(
                f"{key}.inline_probe: result row count changed: {row_counts}"
            )

        p50_ms = round(statistics.median(samples), 2)
        p95_ms = round(percentile(samples, 0.95), 2)
        p99_ms = round(percentile(samples, 0.99), 2)
        max_ms = round(max(samples), 2)
        if not 0 <= p50_ms <= p95_ms <= p99_ms <= max_ms:
            raise RuntimeError(
                f"{key}.inline_probe: invalid latency percentile order: "
                f"p50={p50_ms}, p95={p95_ms}, p99={p99_ms}, max={max_ms}"
            )

        production_p95_ms = results[key]["p95_ms"]
        results[f"{key}.inline_probe"] = {
            "query": query_name,
            "variant": "visible_tasks AS (inline planner)",
            "sample_count": len(samples),
            "rows_returned": row_counts[0],
            "result_matches_production": True,
            "production_p95_ms": production_p95_ms,
            "p50_ms": p50_ms,
            "p95_ms": p95_ms,
            "p99_ms": p99_ms,
            "max_ms": max_ms,
            "task_index_scan_count": sum(
                "SCAN task USING INDEX idx_tasks_active_updated_id" in item
                for item in plan
            ),
            "p95_change_pct_vs_production": round(
                ((p95_ms / production_p95_ms) - 1) * 100, 2
            ) if production_p95_ms > 0 else None,
            "explain": plan,
        }

    return results


def run_profile(name, repeats):
    profile = PROFILES[name]
    test_case = AnalyticsQueryTests("test_personal_summary_returns_zero_counts_when_no_tasks_are_visible")
    test_case.setUp()
    try:
        db = test_case.db
        db.execute("PRAGMA synchronous = OFF")
        db.execute("PRAGMA temp_store = MEMORY")
        db.execute("PRAGMA cache_size = -100000")
        counts = build_tasks(profile, db)
        page_count = db.execute("PRAGMA page_count").fetchone()[0]
        page_size = db.execute("PRAGMA page_size").fetchone()[0]
        results = benchmark_queries(test_case, repeats)
        return {
            "profile": name,
            "history_days": profile.get("history_days", 30),
            **counts,
            "database_size_bytes": page_count * page_size,
            "queries": results,
            "note": "SQLite local baseline only; not Cloudflare D1 rows_read/duration/CPU evidence.",
        }
    finally:
        test_case.tearDown()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", choices=[*PROFILES, "all"], default="small")
    parser.add_argument("--repeats", type=int, default=3)
    args = parser.parse_args()
    if args.repeats < 1 or args.repeats > 10:
        parser.error("--repeats must be between 1 and 10")
    selected = list(PROFILES) if args.profile == "all" else [args.profile]
    reports = [run_profile(name, args.repeats) for name in selected]
    print(json.dumps(reports, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
