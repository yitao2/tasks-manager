from pathlib import Path
import sqlite3
import unittest


ROOT = Path(__file__).parents[1]
MIGRATIONS = ROOT.parent / "task-worker" / "migrations"
DELEGATION_LIST_QUERY = (ROOT / "queries" / "delegations_for_user.sql").read_text(encoding="utf-8")


class DelegationAuditAndEffectiveListTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        for migration in sorted(MIGRATIONS.glob("*.sql")):
            self.db.executescript(migration.read_text(encoding="utf-8"))

        self.db.executemany(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, auth_version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, 'test-only-hash', 'active', 0, 0, 100, 100)
            """,
            [
                (1, "admin", "admin", "管理员"),
                (2, "team-leader", "team-leader", "团队负责人"),
                (3, "project-leader", "project-leader", "项目负责人"),
                (4, "delegatee", "delegatee", "代理人"),
            ],
        )
        self.db.execute(
            "INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at) "
            "VALUES (10, 'engineering', '研发团队', 1, 100, 100)"
        )
        self.db.executemany(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (10, ?, 100)",
            [(2,), (3,), (4,)],
        )
        self.db.execute(
            "INSERT INTO projects (id, team_id, project_key, name, created_by, created_at, updated_at) "
            "VALUES (100, 10, 'alpha', '项目 Alpha', 1, 100, 100)"
        )
        self.db.executemany(
            "INSERT INTO project_members (project_id, user_id, joined_at) VALUES (100, ?, 100)",
            [(3,), (4,)],
        )
        self.db.execute(
            "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) "
            "VALUES (2, 3, 'team', 10, 1, 100)"
        )
        self.db.execute(
            "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) "
            "VALUES (3, 5, 'project', 100, 1, 100)"
        )

    def tearDown(self):
        self.db.close()

    def create_delegation(self, delegator, delegatee, scope_type, scope_id, permission_id):
        return self.db.execute(
            """
            INSERT INTO permission_delegations (
                delegator_id, delegatee_id, scope_type, scope_id, permission_id,
                starts_at, expires_at, created_by, created_at
            ) VALUES (?, ?, ?, ?, ?, 200, 500, ?, 200)
            """,
            (delegator, delegatee, scope_type, scope_id, permission_id, delegator),
        ).lastrowid

    def list_statuses(self, user_id, now):
        return {
            row[0]: row[10]
            for row in self.db.execute(DELEGATION_LIST_QUERY, (now, user_id)).fetchall()
        }

    def test_create_and_revoke_triggers_append_exactly_one_event(self):
        delegation_id = self.create_delegation(2, 4, "team", 10, 22)
        created = self.db.execute(
            "SELECT actor_id, event_type, created_at FROM permission_delegation_events "
            "WHERE delegation_id=?",
            (delegation_id,),
        ).fetchall()
        self.assertEqual(created, [(2, "delegation.created", 200)])

        self.db.execute(
            "UPDATE permission_delegations SET revoked_at=300, revoked_by=2 "
            "WHERE id=? AND revoked_at IS NULL",
            (delegation_id,),
        )
        revoked = self.db.execute(
            "SELECT actor_id, event_type, created_at FROM permission_delegation_events "
            "WHERE delegation_id=? ORDER BY id",
            (delegation_id,),
        ).fetchall()
        self.assertEqual(
            revoked,
            [(2, "delegation.created", 200), (2, "delegation.revoked", 300)],
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "UPDATE permission_delegations SET revoked_at=300, revoked_by=2 WHERE id=?",
                (delegation_id,),
            )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM permission_delegation_events "
                "WHERE delegation_id=? AND event_type='delegation.revoked'",
                (delegation_id,),
            ).fetchone()[0],
            1,
        )

    def test_event_trigger_failure_rolls_back_create_and_revoke_mutations(self):
        self.db.executescript(
            """
            CREATE TEMP TRIGGER reject_delegation_created_event
            BEFORE INSERT ON permission_delegation_events
            WHEN NEW.event_type='delegation.created'
            BEGIN SELECT RAISE(ABORT, 'injected create event failure'); END;
            """
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.create_delegation(2, 4, "team", 10, 22)
        self.assertEqual(
            self.db.execute("SELECT count(*) FROM permission_delegations").fetchone()[0],
            0,
        )
        self.db.execute("DROP TRIGGER reject_delegation_created_event")

        delegation_id = self.create_delegation(2, 4, "team", 10, 22)
        self.db.executescript(
            """
            CREATE TEMP TRIGGER reject_delegation_revoked_event
            BEFORE INSERT ON permission_delegation_events
            WHEN NEW.event_type='delegation.revoked'
            BEGIN SELECT RAISE(ABORT, 'injected revoke event failure'); END;
            """
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "UPDATE permission_delegations SET revoked_at=300, revoked_by=2 "
                "WHERE id=? AND revoked_at IS NULL",
                (delegation_id,),
            )
        self.assertIsNone(
            self.db.execute(
                "SELECT revoked_at FROM permission_delegations WHERE id=?",
                (delegation_id,),
            ).fetchone()[0]
        )

    def test_membership_trigger_event_is_not_duplicated_by_revoke_audit_trigger(self):
        delegation_id = self.create_delegation(3, 4, "project", 100, 23)
        self.db.execute(
            "UPDATE project_members SET status='inactive', left_at=300, left_by=1 "
            "WHERE project_id=100 AND user_id=3"
        )
        events = self.db.execute(
            "SELECT actor_id, event_type, created_at FROM permission_delegation_events "
            "WHERE delegation_id=? AND event_type='delegation.revoked'",
            (delegation_id,),
        ).fetchall()
        self.assertEqual(events, [(1, "delegation.revoked", 300)])

    def test_effective_list_status_tracks_live_scope_and_account_authorization(self):
        team_id = self.create_delegation(2, 4, "team", 10, 22)
        project_id = self.create_delegation(3, 4, "project", 100, 23)
        self.assertEqual(self.list_statuses(4, 250), {project_id: 1, team_id: 1})
        self.assertEqual(self.list_statuses(4, 500), {project_id: 0, team_id: 0})

        self.db.execute(
            "UPDATE user_roles SET revoked_at=300, revoked_by=1 "
            "WHERE user_id=2 AND role_id=3 AND scope_type='team' AND scope_id=10"
        )
        self.assertEqual(self.list_statuses(4, 300), {project_id: 1, team_id: 0})

        self.db.execute("UPDATE users SET status='disabled' WHERE id=3")
        self.assertEqual(self.list_statuses(4, 300), {project_id: 0, team_id: 0})

        self.db.execute("UPDATE users SET status='active' WHERE id=3")
        self.db.execute("UPDATE users SET status='disabled' WHERE id=4")
        self.assertEqual(self.list_statuses(4, 300), {project_id: 0, team_id: 0})


if __name__ == "__main__":
    unittest.main()
