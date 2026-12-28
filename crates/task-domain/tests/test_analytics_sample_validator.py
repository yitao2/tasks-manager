from __future__ import annotations

import csv
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts"))

from validate_analytics_sample import ValidationError, validate_dataset


class AnalyticsSampleValidatorTests(unittest.TestCase):
    def setUp(self):
        self.temp_dir = tempfile.TemporaryDirectory()
        self.root = Path(self.temp_dir.name)
        self._write("users.csv", ["user_key", "account_status"], [
            ["usr_000000000001", "active"],
            ["usr_000000000002", "active"],
        ])
        self._write("scopes.csv", ["scope_type", "scope_key", "parent_team_key", "status"], [
            ["team", "team_000000000001", "", "active"],
            ["project", "proj_000000000001", "team_000000000001", "active"],
        ])
        self._write("tasks.csv", [
            "task_key", "team_key", "project_key", "creator_key", "assignee_key",
            "status", "progress", "due_date_shanghai", "original_due_date_shanghai",
            "created_at_utc", "updated_at_utc", "archived_at_utc", "requires_review", "source",
        ], [[
            "task_000000000001", "team_000000000001", "proj_000000000001",
            "usr_000000000001", "usr_000000000002", "in_progress", "40",
            "2026-12-28", "2026-12-28", "2026-12-20T00:00:00Z",
            "2026-12-21T00:00:00Z", "", "true", "manager_assigned",
        ]])
        self._write("task_events.csv", [
            "event_key", "task_key", "actor_key", "event_type", "created_at_utc",
            "event_order", "old_value", "new_value",
        ], [
            ["event_000000000001", "task_000000000001", "usr_000000000001", "task.created", "2026-12-20T00:00:00Z", "1", "", ""],
            ["event_000000000002", "task_000000000001", "usr_000000000002", "task.blocked", "2026-12-21T00:00:00Z", "2", "in_progress", "blocked"],
        ])
        self._write("task_updates.csv", [
            "update_key", "task_key", "author_key", "progress_before", "progress_after",
            "blocker_present", "created_at_utc",
        ], [["update_000000000001", "task_000000000001", "usr_000000000002", "20", "40", "true", "2026-12-21T00:00:00Z"]])
        self._write("scope_memberships.csv", [
            "user_key", "scope_type", "scope_key", "membership_status", "grant_status", "permission_key",
        ], [
            ["usr_000000000001", "team", "team_000000000001", "active", "active", "task:read"],
            ["usr_000000000002", "team", "team_000000000001", "active", "", ""],
            ["usr_000000000002", "project", "proj_000000000001", "active", "active", "task:read:project"],
        ])
        self._write("task_collaborators.csv", [
            "task_key", "user_key", "participant_role", "created_at_utc",
        ], [["task_000000000001", "usr_000000000002", "collaborator", "2026-12-20T00:00:00Z"]])

    def tearDown(self):
        self.temp_dir.cleanup()

    def _write(self, name, headers, rows):
        with (self.root / name).open("w", encoding="utf-8", newline="") as stream:
            writer = csv.writer(stream)
            writer.writerow(headers)
            writer.writerows(rows)

    def test_valid_minimized_sample_is_accepted(self):
        counts = validate_dataset(self.root)
        self.assertEqual(counts["users"], 2)
        self.assertEqual(counts["tasks"], 1)
        self.assertEqual(counts["task_events"], 2)

    def test_iso_week_date_is_rejected(self):
        path = self.root / "tasks.csv"
        content = path.read_text(encoding="utf-8")
        path.write_text(
            content.replace("2026-12-28", "2026-W01-1", 1),
            encoding="utf-8",
        )
        with self.assertRaisesRegex(ValidationError, "due_date_shanghai must be YYYY-MM-DD"):
            validate_dataset(self.root)

    def test_unexpected_pii_column_is_rejected(self):
        self._write("users.csv", ["user_key", "account_status", "email"], [
            ["usr_000000000001", "active", "person@example.invalid"],
        ])
        with self.assertRaisesRegex(ValidationError, "header mismatch"):
            validate_dataset(self.root)

    def test_orphan_event_reference_is_rejected(self):
        self._write("task_events.csv", [
            "event_key", "task_key", "actor_key", "event_type", "created_at_utc",
            "event_order", "old_value", "new_value",
        ], [["event_000000000003", "task_ffffffffffff", "usr_000000000001", "task.created", "2026-12-20T00:00:00Z", "1", "", ""]])
        with self.assertRaisesRegex(ValidationError, "unknown task_key"):
            validate_dataset(self.root)

    def test_duplicate_event_order_is_rejected(self):
        self._write("task_events.csv", [
            "event_key", "task_key", "actor_key", "event_type", "created_at_utc",
            "event_order", "old_value", "new_value",
        ], [
            ["event_000000000001", "task_000000000001", "usr_000000000001", "task.created", "2026-12-20T00:00:00Z", "1", "", ""],
            ["event_000000000002", "task_000000000001", "usr_000000000002", "task.blocked", "2026-12-21T00:00:00Z", "1", "", ""],
        ])
        with self.assertRaisesRegex(ValidationError, "duplicate event_order"):
            validate_dataset(self.root)

    def test_non_utc_timestamp_is_rejected(self):
        self._write("task_events.csv", [
            "event_key", "task_key", "actor_key", "event_type", "created_at_utc",
            "event_order", "old_value", "new_value",
        ], [["event_000000000001", "task_000000000001", "usr_000000000001", "task.created", "2026-12-20T08:00:00+08:00", "1", "", ""]])
        with self.assertRaisesRegex(ValidationError, "UTC timestamp"):
            validate_dataset(self.root)

    def test_utc_offset_without_z_suffix_is_rejected(self):
        path = self.root / "task_events.csv"
        content = path.read_text(encoding="utf-8")
        path.write_text(
            content.replace("2026-12-20T00:00:00Z", "2026-12-20T00:00:00+00:00", 1),
            encoding="utf-8",
        )
        with self.assertRaisesRegex(ValidationError, "UTC timestamp"):
            validate_dataset(self.root)

    def test_collaborator_requires_active_team_and_project_membership(self):
        self._write("scope_memberships.csv", [
            "user_key", "scope_type", "scope_key", "membership_status", "grant_status", "permission_key",
        ], [
            ["usr_000000000001", "team", "team_000000000001", "active", "active", "task:read"],
        ])
        with self.assertRaisesRegex(ValidationError, "collaborator requires active Team membership"):
            validate_dataset(self.root)

    def test_active_project_membership_requires_active_parent_team(self):
        self._write("scope_memberships.csv", [
            "user_key", "scope_type", "scope_key", "membership_status", "grant_status", "permission_key",
        ], [
            ["usr_000000000001", "team", "team_000000000001", "active", "active", "task:read"],
            ["usr_000000000002", "project", "proj_000000000001", "active", "active", "task:read:project"],
        ])
        with self.assertRaisesRegex(ValidationError, "active Project membership requires active parent Team"):
            validate_dataset(self.root)

    def test_unheaded_extra_column_is_rejected(self):
        with (self.root / "users.csv").open("a", encoding="utf-8") as stream:
            stream.write("usr_000000000003,active,unheaded-pii-value\\n")
        with self.assertRaisesRegex(ValidationError, "unheaded extra columns"):
            validate_dataset(self.root)

    def test_optional_notification_must_reference_event(self):
        self._write("notifications.csv", [
            "notification_key", "event_key", "recipient_key", "created_at_utc", "read_at_utc",
        ], [["notif_000000000001", "event_ffffffffffff", "usr_000000000001", "2026-12-21T00:00:00Z", ""]])
        with self.assertRaisesRegex(ValidationError, "unknown event_key"):
            validate_dataset(self.root)


if __name__ == "__main__":
    unittest.main()
