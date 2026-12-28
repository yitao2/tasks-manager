#!/usr/bin/env python3
"""Validate a minimized, pseudonymized analytics recalculation sample."""

from __future__ import annotations

import argparse
import csv
import re
import sys
from datetime import date, datetime, timedelta, timezone
from pathlib import Path

REQUIRED_COLUMNS = {
    "users.csv": {"user_key", "account_status"},
    "tasks.csv": {
        "task_key", "team_key", "project_key", "creator_key", "assignee_key",
        "status", "progress", "due_date_shanghai", "original_due_date_shanghai",
        "created_at_utc", "updated_at_utc", "archived_at_utc", "requires_review",
        "source",
    },
    "task_events.csv": {
        "event_key", "task_key", "actor_key", "event_type", "created_at_utc",
        "event_order", "old_value", "new_value",
    },
    "task_updates.csv": {
        "update_key", "task_key", "author_key", "progress_before", "progress_after",
        "blocker_present", "created_at_utc",
    },
    "scope_memberships.csv": {
        "user_key", "scope_type", "scope_key", "membership_status",
        "grant_status", "permission_key",
    },
    "scopes.csv": {"scope_type", "scope_key", "parent_team_key", "status"},
    "task_collaborators.csv": {
        "task_key", "user_key", "participant_role", "created_at_utc",
    },
}
OPTIONAL_COLUMNS = {
    "notifications.csv": {
        "notification_key", "event_key", "recipient_key", "created_at_utc",
        "read_at_utc",
    },
    "audit_logs.csv": {
        "audit_key", "actor_key", "action_key", "target_type", "target_key",
        "created_at_utc",
    },
}
ID_PREFIXES = {
    "user": "usr",
    "team": "team",
    "project": "proj",
    "task": "task",
    "event": "event",
    "update": "update",
    "notification": "notif",
    "audit": "audit",
}
ID_PATTERN = re.compile(r"^[a-z]+_[0-9a-f]{12}$")


class ValidationError(Exception):
    """Raised when a sample is incomplete or internally inconsistent."""


def _read_csv(root: Path, name: str, expected: set[str], optional: bool, errors: list[str]):
    path = root / name
    if not path.is_file():
        if not optional:
            errors.append(f"{name}: required file missing")
        return []

    try:
        with path.open("r", encoding="utf-8-sig", newline="") as stream:
            reader = csv.DictReader(stream)
            headers = reader.fieldnames or []
            if len(headers) != len(set(headers)):
                errors.append(f"{name}: duplicate column names")
                return []
            missing = expected - set(headers)
            extra = set(headers) - expected
            if missing or extra:
                errors.append(
                    f"{name}: header mismatch (missing={sorted(missing)}, extra={sorted(extra)})"
                )
                return []
            result = []
            for line_number, row in enumerate(reader, start=2):
                if None in row:
                    errors.append(f"{name}:{line_number}: unheaded extra columns are not allowed")
                    continue
                if any(value not in (None, "") for value in row.values()):
                    result.append((line_number, row))
            return result
    except (OSError, UnicodeError, csv.Error):
        errors.append(f"{name}: cannot read UTF-8 CSV")
        return []


def _id(value: str | None, kind: str, file_name: str, line: int, errors: list[str], optional=False):
    prefix = ID_PREFIXES[kind]
    if optional and not value:
        return
    if not value or not ID_PATTERN.fullmatch(value) or not value.startswith(prefix + "_"):
        errors.append(f"{file_name}:{line}: invalid pseudonymous {kind} key")


def _timestamp(value: str | None, file_name: str, line: int, field: str, errors: list[str], optional=False):
    if optional and not value:
        return None
    try:
        # 协议要求规范化 UTC 时间戳以大写 Z 结尾；不接受 +00:00 等等价但非规范格式。
        if not value or not value.endswith("Z"):
            raise ValueError
        parsed = datetime.fromisoformat(value[:-1] + "+00:00")
        if parsed.tzinfo is None or parsed.utcoffset() != timedelta(0):
            raise ValueError
        return parsed.astimezone(timezone.utc)
    except (TypeError, ValueError):
        errors.append(f"{file_name}:{line}: {field} must be an ISO-8601 UTC timestamp ending in Z")
        return None


def _date(value: str | None, file_name: str, line: int, field: str, errors: list[str], optional=False):
    if optional and not value:
        return
    try:
        # Python 的 fromisoformat 也接受 ISO 周日期；样本协议只允许 YYYY-MM-DD。
        if not value or not re.fullmatch(r"\d{4}-\d{2}-\d{2}", value):
            raise ValueError
        date.fromisoformat(value)
    except ValueError:
        errors.append(f"{file_name}:{line}: {field} must be YYYY-MM-DD")


def _integer(value: str | None, file_name: str, line: int, field: str, errors: list[str], minimum=0, maximum=None):
    try:
        parsed = int(value or "")
        if parsed < minimum or (maximum is not None and parsed > maximum):
            raise ValueError
        return parsed
    except ValueError:
        errors.append(f"{file_name}:{line}: {field} must be an integer in the allowed range")
        return None


def _boolean(value: str | None, file_name: str, line: int, field: str, errors: list[str]):
    if value not in ("true", "false"):
        errors.append(f"{file_name}:{line}: {field} must be true or false")


def validate_dataset(root: Path) -> dict[str, int]:
    """Validate strict headers, pseudonymous keys, UTC timestamps and references."""
    root = root.resolve()
    errors: list[str] = []
    rows: dict[str, list[tuple[int, dict[str, str]]]] = {}

    for name, columns in REQUIRED_COLUMNS.items():
        rows[name] = _read_csv(root, name, columns, False, errors)
    for name, columns in OPTIONAL_COLUMNS.items():
        rows[name] = _read_csv(root, name, columns, True, errors)

    users: dict[str, str] = {}
    for line, row in rows["users.csv"]:
        key = row["user_key"]
        _id(key, "user", "users.csv", line, errors)
        if key in users:
            errors.append(f"users.csv:{line}: duplicate user_key")
        if row["account_status"] not in ("active", "disabled", "archived"):
            errors.append(f"users.csv:{line}: invalid account_status")
        users[key] = row["account_status"]

    scopes: dict[tuple[str, str], dict[str, str]] = {}
    for line, row in rows["scopes.csv"]:
        scope_type, key = row["scope_type"], row["scope_key"]
        if scope_type not in ("team", "project"):
            errors.append(f"scopes.csv:{line}: scope_type must be team or project")
            continue
        _id(key, scope_type, "scopes.csv", line, errors)
        if row["status"] not in ("active", "archived"):
            errors.append(f"scopes.csv:{line}: invalid scope status")
        if scope_type == "team" and row["parent_team_key"]:
            errors.append(f"scopes.csv:{line}: Team cannot have parent_team_key")
        if scope_type == "project":
            _id(row["parent_team_key"], "team", "scopes.csv", line, errors)
        scope_id = (scope_type, key)
        if scope_id in scopes:
            errors.append(f"scopes.csv:{line}: duplicate scope key")
        scopes[scope_id] = row

    for (scope_type, key), row in scopes.items():
        if scope_type == "project" and ("team", row["parent_team_key"]) not in scopes:
            errors.append("scopes.csv: project references an unknown parent Team")

    tasks: dict[str, dict[str, str]] = {}
    for line, row in rows["tasks.csv"]:
        key = row["task_key"]
        _id(key, "task", "tasks.csv", line, errors)
        if key in tasks:
            errors.append(f"tasks.csv:{line}: duplicate task_key")
        _id(row["team_key"], "team", "tasks.csv", line, errors)
        _id(row["project_key"], "project", "tasks.csv", line, errors, optional=True)
        _id(row["creator_key"], "user", "tasks.csv", line, errors)
        _id(row["assignee_key"], "user", "tasks.csv", line, errors, optional=True)
        if row["status"] not in ("todo", "in_progress", "blocked", "review", "done", "cancelled"):
            errors.append(f"tasks.csv:{line}: invalid task status")
        _integer(row["progress"], "tasks.csv", line, "progress", errors, 0, 100)
        _date(row["due_date_shanghai"], "tasks.csv", line, "due_date_shanghai", errors, True)
        _date(row["original_due_date_shanghai"], "tasks.csv", line, "original_due_date_shanghai", errors, True)
        created = _timestamp(row["created_at_utc"], "tasks.csv", line, "created_at_utc", errors)
        updated = _timestamp(row["updated_at_utc"], "tasks.csv", line, "updated_at_utc", errors)
        archived = _timestamp(row["archived_at_utc"], "tasks.csv", line, "archived_at_utc", errors, True)
        if created and updated and updated < created:
            errors.append(f"tasks.csv:{line}: updated_at_utc precedes created_at_utc")
        if created and archived and archived < created:
            errors.append(f"tasks.csv:{line}: archived_at_utc precedes created_at_utc")
        _boolean(row["requires_review"], "tasks.csv", line, "requires_review", errors)
        if row["source"] not in ("manager_assigned", "self_created"):
            errors.append(f"tasks.csv:{line}: invalid task source")
        if row["creator_key"] not in users or (row["assignee_key"] and row["assignee_key"] not in users):
            errors.append(f"tasks.csv:{line}: unknown creator or assignee")
        if ("team", row["team_key"]) not in scopes:
            errors.append(f"tasks.csv:{line}: unknown Team scope")
        if row["project_key"]:
            project = scopes.get(("project", row["project_key"]))
            if project is None or project["parent_team_key"] != row["team_key"]:
                errors.append(f"tasks.csv:{line}: Project scope does not belong to task Team")
        tasks[key] = row

    event_keys: set[str] = set()
    event_orders: set[tuple[str, int]] = set()
    for line, row in rows["task_events.csv"]:
        key = row["event_key"]
        _id(key, "event", "task_events.csv", line, errors)
        if key in event_keys:
            errors.append(f"task_events.csv:{line}: duplicate event_key")
        event_keys.add(key)
        if row["task_key"] not in tasks:
            errors.append(f"task_events.csv:{line}: unknown task_key")
        _id(row["actor_key"], "user", "task_events.csv", line, errors)
        if row["actor_key"] not in users:
            errors.append(f"task_events.csv:{line}: unknown actor_key")
        if not row["event_type"].startswith("task."):
            errors.append(f"task_events.csv:{line}: event_type must start with task.")
        _timestamp(row["created_at_utc"], "task_events.csv", line, "created_at_utc", errors)
        order = _integer(row["event_order"], "task_events.csv", line, "event_order", errors)
        if order is not None:
            identity = (row["task_key"], order)
            if identity in event_orders:
                errors.append(f"task_events.csv:{line}: duplicate event_order for task")
            event_orders.add(identity)

    update_keys: set[str] = set()
    for line, row in rows["task_updates.csv"]:
        key = row["update_key"]
        _id(key, "update", "task_updates.csv", line, errors)
        if key in update_keys:
            errors.append(f"task_updates.csv:{line}: duplicate update_key")
        update_keys.add(key)
        if row["task_key"] not in tasks:
            errors.append(f"task_updates.csv:{line}: unknown task_key")
        _id(row["author_key"], "user", "task_updates.csv", line, errors)
        if row["author_key"] not in users:
            errors.append(f"task_updates.csv:{line}: unknown author_key")
        _integer(row["progress_before"], "task_updates.csv", line, "progress_before", errors, 0, 100)
        _integer(row["progress_after"], "task_updates.csv", line, "progress_after", errors, 0, 100)
        _boolean(row["blocker_present"], "task_updates.csv", line, "blocker_present", errors)
        _timestamp(row["created_at_utc"], "task_updates.csv", line, "created_at_utc", errors)

    membership_keys: set[tuple[str, str, str, str]] = set()
    membership_statuses: dict[tuple[str, str, str], str] = {}
    for line, row in rows["scope_memberships.csv"]:
        user_key, scope_type, scope_key = row["user_key"], row["scope_type"], row["scope_key"]
        _id(user_key, "user", "scope_memberships.csv", line, errors)
        if user_key not in users:
            errors.append(f"scope_memberships.csv:{line}: unknown user_key")
        if scope_type not in ("global", "team", "project"):
            errors.append(f"scope_memberships.csv:{line}: invalid scope_type")
            continue
        if scope_type == "global":
            if scope_key or row["membership_status"]:
                errors.append(f"scope_memberships.csv:{line}: global scope must not have scope_key or membership_status")
        else:
            _id(scope_key, scope_type, "scope_memberships.csv", line, errors)
            if (scope_type, scope_key) not in scopes:
                errors.append(f"scope_memberships.csv:{line}: unknown scope_key")
            if row["membership_status"] not in ("active", "inactive"):
                errors.append(f"scope_memberships.csv:{line}: invalid membership_status")
            membership_id = (user_key, scope_type, scope_key)
            previous_status = membership_statuses.get(membership_id)
            if previous_status is not None and previous_status != row["membership_status"]:
                errors.append(f"scope_memberships.csv:{line}: inconsistent membership_status")
            membership_statuses[membership_id] = row["membership_status"]
            scope = scopes.get((scope_type, scope_key))
            if scope and scope["status"] == "archived" and row["membership_status"] == "active":
                errors.append(f"scope_memberships.csv:{line}: archived scope cannot have active membership")
        if row["grant_status"] not in ("", "active", "revoked"):
            errors.append(f"scope_memberships.csv:{line}: invalid grant_status")
        if bool(row["grant_status"]) != bool(row["permission_key"]):
            errors.append(f"scope_memberships.csv:{line}: grant_status and permission_key must be supplied together")
        identity = (user_key, scope_type, scope_key, row["permission_key"])
        if identity in membership_keys:
            errors.append(f"scope_memberships.csv:{line}: duplicate scope permission row")
        membership_keys.add(identity)
        if scope_type in ("team", "project") and row["grant_status"] == "active":
            if row["membership_status"] != "active":
                errors.append(f"scope_memberships.csv:{line}: active permission grant requires active membership")

    for (user_key, scope_type, scope_key), status in membership_statuses.items():
        if scope_type == "project" and status == "active":
            project = scopes.get(("project", scope_key))
            if project is not None:
                team_status = membership_statuses.get((user_key, "team", project["parent_team_key"]))
                if team_status != "active":
                    errors.append("scope_memberships.csv: active Project membership requires active parent Team membership")

    collaborator_keys: set[tuple[str, str]] = set()
    for line, row in rows["task_collaborators.csv"]:
        if row["task_key"] not in tasks:
            errors.append(f"task_collaborators.csv:{line}: unknown task_key")
        _id(row["user_key"], "user", "task_collaborators.csv", line, errors)
        if row["user_key"] not in users:
            errors.append(f"task_collaborators.csv:{line}: unknown user_key")
        if row["participant_role"] not in ("collaborator", "observer"):
            errors.append(f"task_collaborators.csv:{line}: invalid participant_role")
        _timestamp(row["created_at_utc"], "task_collaborators.csv", line, "created_at_utc", errors)
        identity = (row["task_key"], row["user_key"])
        if identity in collaborator_keys:
            errors.append(f"task_collaborators.csv:{line}: duplicate task/user relation")
        collaborator_keys.add(identity)
        task = tasks.get(row["task_key"])
        if task is not None:
            if membership_statuses.get((row["user_key"], "team", task["team_key"])) != "active":
                errors.append(f"task_collaborators.csv:{line}: collaborator requires active Team membership")
            if task["project_key"] and membership_statuses.get(
                (row["user_key"], "project", task["project_key"])
            ) != "active":
                errors.append(f"task_collaborators.csv:{line}: Project task collaborator requires active Project membership")

    notification_keys: set[str] = set()
    for line, row in rows["notifications.csv"]:
        _id(row["notification_key"], "notification", "notifications.csv", line, errors)
        if row["notification_key"] in notification_keys:
            errors.append(f"notifications.csv:{line}: duplicate notification_key")
        notification_keys.add(row["notification_key"])
        if row["event_key"] not in event_keys:
            errors.append(f"notifications.csv:{line}: unknown event_key")
        _id(row["recipient_key"], "user", "notifications.csv", line, errors)
        if row["recipient_key"] not in users:
            errors.append(f"notifications.csv:{line}: unknown recipient_key")
        created = _timestamp(row["created_at_utc"], "notifications.csv", line, "created_at_utc", errors)
        read = _timestamp(row["read_at_utc"], "notifications.csv", line, "read_at_utc", errors, True)
        if created and read and read < created:
            errors.append(f"notifications.csv:{line}: read_at_utc precedes created_at_utc")

    audit_keys: set[str] = set()
    for line, row in rows["audit_logs.csv"]:
        _id(row["audit_key"], "audit", "audit_logs.csv", line, errors)
        if row["audit_key"] in audit_keys:
            errors.append(f"audit_logs.csv:{line}: duplicate audit_key")
        audit_keys.add(row["audit_key"])
        _id(row["actor_key"], "user", "audit_logs.csv", line, errors)
        if row["actor_key"] not in users:
            errors.append(f"audit_logs.csv:{line}: unknown actor_key")
        if not row["action_key"]:
            errors.append(f"audit_logs.csv:{line}: action_key is required")
        targets = {
            "task": row["target_key"] in tasks,
            "task_event": row["target_key"] in event_keys,
            "user": row["target_key"] in users,
            "team": ("team", row["target_key"]) in scopes,
            "project": ("project", row["target_key"]) in scopes,
        }
        if row["target_type"] not in targets or not targets.get(row["target_type"], False):
            errors.append(f"audit_logs.csv:{line}: unknown target reference")
        _timestamp(row["created_at_utc"], "audit_logs.csv", line, "created_at_utc", errors)

    if errors:
        raise ValidationError("\n".join(errors))

    return {
        "users": len(rows["users.csv"]),
        "scopes": len(rows["scopes.csv"]),
        "tasks": len(rows["tasks.csv"]),
        "task_events": len(rows["task_events.csv"]),
        "task_updates": len(rows["task_updates.csv"]),
        "scope_memberships": len(rows["scope_memberships.csv"]),
        "task_collaborators": len(rows["task_collaborators.csv"]),
        "notifications": len(rows["notifications.csv"]),
        "audit_logs": len(rows["audit_logs.csv"]),
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sample_directory", type=Path)
    args = parser.parse_args()
    try:
        counts = validate_dataset(args.sample_directory)
    except ValidationError as error:
        print("Analytics sample validation failed:", file=sys.stderr)
        print(str(error), file=sys.stderr)
        return 1
    print("Analytics sample validation passed:")
    for name, count in counts.items():
        print(f"- {name}: {count}")
    print("No row values or pseudonymous identifiers were printed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
