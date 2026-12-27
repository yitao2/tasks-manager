from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"


class PermissionDelegationMigrationTests(unittest.TestCase):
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
                (1, "admin", "admin", "管理员"),
                (2, "team-leader", "team-leader", "团队负责人"),
                (3, "project-leader", "project-leader", "项目负责人"),
                (4, "delegatee", "delegatee", "代理人"),
                (5, "unprivileged", "unprivileged", "无权限成员"),
                (6, "second-manager", "second-manager", "第二位经理"),
            ],
        )
        self.db.execute(
            "INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at) "
            "VALUES (10, 'engineering', '研发团队', 1, 100, 100)"
        )
        self.db.executemany(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (10, ?, 100)",
            [(2,), (4,), (5,), (6,)],
        )
        self.db.execute(
            "INSERT INTO projects (id, team_id, project_key, name, created_by, created_at, updated_at) "
            "VALUES (100, 10, 'alpha', '项目 Alpha', 1, 100, 100)"
        )
        self.db.executemany(
            "INSERT INTO project_members (project_id, user_id, joined_at) VALUES (100, ?, 100)",
            [(3,), (4,), (5,)],
        )
        self.db.execute(
            "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) "
            "VALUES (2, 3, 'team', 10, 1, 100)"
        )
        self.db.execute(
            "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) "
            "VALUES (3, 5, 'project', 100, 1, 100)"
        )
        self.db.execute(
            "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) "
            "VALUES (6, 7, 'team', 10, 1, 100)"
        )

    def tearDown(self):
        self.db.close()

    def create_delegation(self, delegator, delegatee, scope_type, scope_id, permission_id,
                          starts_at=200, expires_at=500, created_at=200):
        return self.db.execute(
            """
            INSERT INTO permission_delegations (
                delegator_id, delegatee_id, scope_type, scope_id, permission_id,
                starts_at, expires_at, created_by, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            """,
            (delegator, delegatee, scope_type, scope_id, permission_id,
             starts_at, expires_at, delegator, created_at),
        )

    def test_team_leader_can_delegate_a_delegable_permission_in_exact_team_scope(self):
        self.create_delegation(2, 4, "team", 10, 22)
        row = self.db.execute(
            "SELECT delegator_id, delegatee_id, scope_type, scope_id, permission_id "
            "FROM permission_delegations"
        ).fetchone()
        self.assertEqual(row, (2, 4, "team", 10, 22))

    def test_project_leader_can_delegate_a_delegable_permission_in_exact_project_scope(self):
        self.create_delegation(3, 4, "project", 100, 23)
        self.assertEqual(
            self.db.execute("SELECT count(*) FROM permission_delegations").fetchone()[0],
            1,
        )

    def test_non_delegable_permissions_and_global_scope_are_rejected(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.create_delegation(2, 4, "team", 10, 25)
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                """
                INSERT INTO permission_delegations (
                    delegator_id, delegatee_id, scope_type, scope_id, permission_id,
                    starts_at, expires_at, created_by, created_at
                ) VALUES (1, 4, 'team', 10, 22, 200, 500, 1, 200)
                """
            )

    def test_delegator_must_hold_permission_directly_and_in_same_scope(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.create_delegation(5, 4, "team", 10, 22)
        with self.assertRaises(sqlite3.IntegrityError):
            self.create_delegation(2, 4, "team", 20, 22)

    def test_delegatee_must_be_an_active_member_of_exact_scope(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.create_delegation(2, 3, "team", 10, 22)
        with self.assertRaises(sqlite3.IntegrityError):
            self.create_delegation(3, 2, "project", 100, 23)

    def test_delegation_cannot_be_transferred_or_self_delegated(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.create_delegation(4, 5, "team", 10, 22)
        with self.assertRaises(sqlite3.IntegrityError):
            self.create_delegation(2, 2, "team", 10, 22)

    def test_delegation_window_and_overlapping_time_windows_are_enforced(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.create_delegation(2, 4, "team", 10, 22, starts_at=500, expires_at=500)
        self.create_delegation(2, 4, "team", 10, 22)
        with self.assertRaises(sqlite3.IntegrityError):
            self.create_delegation(2, 4, "team", 10, 22)
        self.db.execute(
            "UPDATE permission_delegations SET revoked_at=300, revoked_by=2 WHERE id=1"
        )
        self.create_delegation(2, 4, "team", 10, 22, starts_at=400, expires_at=700)

    def test_overlapping_grants_from_different_delegators_are_rejected(self):
        self.create_delegation(2, 4, "team", 10, 22)
        with self.assertRaises(sqlite3.IntegrityError):
            self.create_delegation(6, 4, "team", 10, 22)

    def test_expired_delegation_can_be_reissued_without_deleting_history(self):
        self.create_delegation(2, 4, "team", 10, 22, starts_at=200, expires_at=500)
        with self.assertRaises(sqlite3.IntegrityError):
            self.create_delegation(2, 4, "team", 10, 22, starts_at=400, expires_at=700)

        self.create_delegation(2, 4, "team", 10, 22, starts_at=500, expires_at=700)
        rows = self.db.execute(
            "SELECT starts_at, expires_at FROM permission_delegations ORDER BY id"
        ).fetchall()
        self.assertEqual(rows, [(200, 500), (500, 700)])

    def test_delegation_identity_is_immutable_and_revocation_is_one_way(self):
        self.create_delegation(2, 4, "team", 10, 22)
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("UPDATE permission_delegations SET expires_at=900 WHERE id=1")
        self.db.execute(
            "UPDATE permission_delegations SET revoked_at=300, revoked_by=2 WHERE id=1"
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "UPDATE permission_delegations SET revoked_at=NULL, revoked_by=NULL WHERE id=1"
            )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("DELETE FROM permission_delegations WHERE id=1")

    def test_delegation_event_log_is_append_only(self):
        self.create_delegation(2, 4, "team", 10, 22)
        self.db.execute(
            """
            INSERT INTO permission_delegation_events (
                delegation_id, actor_id, delegator_id, delegatee_id,
                event_type, created_at, metadata_json
            ) VALUES (1, 2, 2, 4, 'delegation.created', 200, '{}')
            """
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "UPDATE permission_delegation_events SET event_type='delegation.revoked' WHERE id=1"
            )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("DELETE FROM permission_delegation_events WHERE id=1")



    def permissions_for(self, role_key):
        return {
            row[0]
            for row in self.db.execute(
                """
                SELECT p.permission_key
                FROM roles r
                JOIN role_permissions rp ON rp.role_id = r.id
                JOIN permissions p ON p.id = rp.permission_id
                WHERE r.role_key = ?
                """,
                (role_key,),
            )
        }

    def test_team_management_roles_form_a_strict_next_level_ladder(self):
        self.assertIn("role:assign:team_supervisor", self.permissions_for("team_manager"))
        self.assertIn("role:assign:team_leader", self.permissions_for("team_supervisor"))
        self.assertIn("role:assign:team_member", self.permissions_for("team_leader"))
        self.assertNotIn("role:assign:team_leader", self.permissions_for("team_manager"))
        self.assertNotIn("role:assign:team_supervisor", self.permissions_for("team_supervisor"))
        self.assertNotIn("team:manage", self.permissions_for("team_leader"))



    def effective_team_permissions(self, delegatee_id, team_id, now):
        return {
            row[0]
            for row in self.db.execute(
                """
                SELECT p.permission_key
                FROM permission_delegations d
                JOIN permissions p ON p.id = d.permission_id
                JOIN users delegatee ON delegatee.id = ? AND delegatee.status = 'active'
                JOIN users delegator ON delegator.id = d.delegator_id AND delegator.status = 'active'
                JOIN user_roles ur
                  ON ur.user_id = d.delegator_id
                 AND ur.scope_type = d.scope_type
                 AND ur.scope_id = d.scope_id
                 AND ur.revoked_at IS NULL
                JOIN role_permissions rp
                  ON rp.role_id = ur.role_id AND rp.permission_id = d.permission_id
                JOIN teams t ON t.id = d.scope_id AND t.status = 'active'
                JOIN team_members dm
                  ON dm.team_id = t.id AND dm.user_id = d.delegator_id AND dm.status = 'active'
                JOIN team_members em
                  ON em.team_id = t.id AND em.user_id = d.delegatee_id AND em.status = 'active'
                WHERE d.delegatee_id = ?
                  AND d.scope_type = 'team'
                  AND d.scope_id = ?
                  AND d.revoked_at IS NULL
                  AND d.starts_at <= ?
                  AND d.expires_at > ?
                  AND p.delegable = 1
                """,
                (delegatee_id, delegatee_id, team_id, now, now),
            )
        }

    def effective_project_permissions(self, delegatee_id, project_id, now):
        return {
            row[0]
            for row in self.db.execute(
                """
                SELECT p.permission_key
                FROM permission_delegations d
                JOIN permissions p ON p.id = d.permission_id
                JOIN users delegatee ON delegatee.id = ? AND delegatee.status = 'active'
                JOIN users delegator ON delegator.id = d.delegator_id AND delegator.status = 'active'
                JOIN user_roles ur
                  ON ur.user_id = d.delegator_id
                 AND ur.scope_type = d.scope_type
                 AND ur.scope_id = d.scope_id
                 AND ur.revoked_at IS NULL
                JOIN role_permissions rp
                  ON rp.role_id = ur.role_id AND rp.permission_id = d.permission_id
                JOIN projects pr ON pr.id = d.scope_id AND pr.status = 'active'
                JOIN project_members dm
                  ON dm.project_id = pr.id AND dm.user_id = d.delegator_id AND dm.status = 'active'
                JOIN project_members em
                  ON em.project_id = pr.id AND em.user_id = d.delegatee_id AND em.status = 'active'
                WHERE d.delegatee_id = ?
                  AND d.scope_type = 'project'
                  AND d.scope_id = ?
                  AND d.revoked_at IS NULL
                  AND d.starts_at <= ?
                  AND d.expires_at > ?
                  AND p.delegable = 1
                """,
                (delegatee_id, delegatee_id, project_id, now, now),
            )
        }

    def test_project_delegation_uses_project_membership_and_time_window(self):
        self.create_delegation(3, 4, "project", 100, 23)
        self.assertEqual(self.effective_project_permissions(4, 100, 200), {"task:review"})
        self.assertEqual(self.effective_project_permissions(4, 100, 500), set())
        self.assertEqual(self.effective_project_permissions(4, 200, 300), set())

    def test_team_delegation_uses_team_membership_and_time_window(self):
        self.create_delegation(2, 4, "team", 10, 22)
        self.assertEqual(self.effective_team_permissions(4, 10, 200), {"task:manage"})
        self.assertEqual(self.effective_team_permissions(4, 10, 500), set())
        self.assertEqual(self.effective_team_permissions(4, 20, 300), set())

    def test_team_delegation_stops_when_delegator_loses_direct_permission(self):
        self.create_delegation(2, 4, "team", 10, 22)
        self.assertEqual(self.effective_team_permissions(4, 10, 250), {"task:manage"})
        self.db.execute(
            "UPDATE user_roles SET revoked_at=300 WHERE user_id=2 AND role_id=3 AND scope_type='team' AND scope_id=10"
        )
        self.assertEqual(self.effective_team_permissions(4, 10, 300), set())

    def test_team_delegation_stops_when_either_membership_becomes_inactive(self):
        self.create_delegation(2, 4, "team", 10, 22)
        self.db.execute(
            "UPDATE team_members SET status='inactive' WHERE team_id=10 AND user_id=4"
        )
        self.assertEqual(self.effective_team_permissions(4, 10, 250), set())

    def test_team_delegation_stops_when_either_account_is_disabled(self):
        self.create_delegation(2, 4, "team", 10, 22)
        self.db.execute("UPDATE users SET status='disabled' WHERE id=2")
        self.assertEqual(self.effective_team_permissions(4, 10, 250), set())

        self.db.execute("UPDATE users SET status='active' WHERE id=2")
        self.db.execute("UPDATE users SET status='disabled' WHERE id=4")
        self.assertEqual(self.effective_team_permissions(4, 10, 250), set())



    def test_task_events_can_record_the_delegated_manager(self):
        columns = {
            row[1]
            for row in self.db.execute("PRAGMA table_info(task_events)")
        }
        self.assertIn("delegator_id", columns)
        self.assertTrue(
            any(
                row[2] == "users" and row[3] == "delegator_id"
                for row in self.db.execute("PRAGMA foreign_key_list(task_events)")
            )
        )




    def test_delegation_events_are_written_only_after_a_real_create_or_revoke(self):
        delegation_id = self.create_delegation(
            2, 4, "team", 10, 22, starts_at=200, expires_at=500, created_at=200
        ).lastrowid

        # A conditional INSERT that affects zero rows must not append a duplicate create event,
        # even if an earlier row has the same timestamp and immutable delegation identity.
        self.db.execute(
            """
            INSERT INTO permission_delegations (
                delegator_id, delegatee_id, scope_type, scope_id, permission_id,
                starts_at, expires_at, created_by, created_at
            )
            SELECT 2, 4, 'team', 10, 22, 200, 500, 2, 200 WHERE 0
            """
        )
        self.db.execute(
            """
            INSERT INTO permission_delegation_events (
                delegation_id, actor_id, delegator_id, delegatee_id,
                event_type, created_at, metadata_json
            )
            SELECT id, 2, delegator_id, delegatee_id,
                   'delegation.created', 200, '{}'
            FROM permission_delegations
            WHERE changes() = 1 AND id = ?
            """,
            (delegation_id,),
        )
        self.assertEqual(
            self.db.execute("SELECT count(*) FROM permission_delegation_events").fetchone()[0],
            0,
        )

        # The first revoke changes one row and appends one event.
        self.db.execute(
            "UPDATE permission_delegations SET revoked_at=300, revoked_by=2 "
            "WHERE id=? AND revoked_at IS NULL",
            (delegation_id,),
        )
        self.db.execute(
            """
            INSERT INTO permission_delegation_events (
                delegation_id, actor_id, delegator_id, delegatee_id,
                event_type, created_at, metadata_json
            )
            SELECT id, 2, delegator_id, delegatee_id,
                   'delegation.revoked', 300, '{}'
            FROM permission_delegations
            WHERE changes() = 1 AND id = ? AND revoked_by = 2 AND revoked_at = 300
            """,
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

        # Repeating the revoke with the same actor/time affects zero rows and must not
        # append another immutable event for the already-revoked grant.
        self.db.execute(
            "UPDATE permission_delegations SET revoked_at=300, revoked_by=2 "
            "WHERE id=? AND revoked_at IS NULL",
            (delegation_id,),
        )
        self.db.execute(
            """
            INSERT INTO permission_delegation_events (
                delegation_id, actor_id, delegator_id, delegatee_id,
                event_type, created_at, metadata_json
            )
            SELECT id, 2, delegator_id, delegatee_id,
                   'delegation.revoked', 300, '{}'
            FROM permission_delegations
            WHERE changes() = 1 AND id = ? AND revoked_by = 2 AND revoked_at = 300
            """,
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

        repository_source = (
            Path(__file__).parents[2] / "task-worker" / "src" / "delegation_repository.rs"
        ).read_text(encoding="utf-8")
        self.assertEqual(repository_source.count("WHERE changes() = 1 AND"), 2)

    def test_expired_delegation_can_be_reissued_but_overlapping_window_is_rejected(self):
        self.create_delegation(2, 4, "team", 10, 22, starts_at=200, expires_at=500, created_at=200)
        with self.assertRaises(sqlite3.IntegrityError):
            self.create_delegation(2, 4, "team", 10, 22, starts_at=400, expires_at=600, created_at=300)
        self.create_delegation(2, 4, "team", 10, 22, starts_at=500, expires_at=800, created_at=500)
        count = self.db.execute(
            "SELECT count(*) FROM permission_delegations WHERE delegatee_id=4 AND permission_id=22"
        ).fetchone()[0]
        self.assertEqual(count, 2)


if __name__ == "__main__":
    unittest.main()
