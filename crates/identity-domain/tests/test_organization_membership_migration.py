from pathlib import Path
import sqlite3
import unittest


MIGRATIONS = Path(__file__).parents[2] / "task-worker" / "migrations"
QUERIES = Path(__file__).parents[2] / "task-domain" / "queries"
MIGRATION_ORDER = (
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
    "0010_organization_membership_management.sql",
    "0022_task_collaborator_membership_revocation.sql",
)


class OrganizationMembershipMigrationTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys = ON")
        for migration in MIGRATION_ORDER:
            self.db.executescript((MIGRATIONS / migration).read_text(encoding="utf-8"))

        self.db.executemany(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, manager_id, auth_version, created_at, updated_at
            ) VALUES (?, ?, ?, ?, 'test-only-hash', 'active', 0, ?, 0, 100, 100)
            """,
            [
                (1, "admin", "admin", "管理员", None),
                (2, "manager", "manager", "团队经理", 1),
                (3, "target", "target", "直属下级", 2),
                (4, "peer", "peer", "同事", 2),
                (5, "outsider", "outsider", "其他团队成员", None),
                (6, "new-member", "new-member", "新成员", 2),
            ],
        )
        self.db.executemany(
            """
            INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at)
            VALUES (?, ?, ?, 1, 100, 100)
            """,
            [
                (10, "engineering", "研发团队"),
                (20, "operations", "运营团队"),
            ],
        )
        self.db.executemany(
            "INSERT INTO projects (id, team_id, project_key, name, created_by, created_at, updated_at) "
            "VALUES (?, ?, ?, ?, 1, 100, 100)",
            [
                (100, 10, "alpha", "项目 Alpha"),
                (101, 10, "beta", "项目 Beta"),
                (200, 20, "ops", "运营项目"),
            ],
        )
        self.db.executemany(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (?, ?, 100)",
            [
                (10, 2), (10, 3), (10, 4), (20, 3), (20, 5),
            ],
        )
        self.db.executemany(
            "INSERT INTO project_members (project_id, user_id, joined_at) VALUES (?, ?, 100)",
            [
                (100, 2), (100, 3), (100, 4),
                (101, 2), (101, 3), (101, 4),
                (200, 3), (200, 5),
            ],
        )
        self.grant(1, 1, "global", None)
        self.grant(2, 7, "team", 10)
        self.grant(3, 3, "team", 10)
        self.grant(3, 4, "team", 20)
        self.grant(4, 4, "team", 10)
        self.grant(5, 4, "team", 20)
        for project_id in (100, 101):
            self.grant(2, 5, "project", project_id)
            self.grant(3, 5, "project", project_id)
            self.grant(4, 6, "project", project_id)
        self.grant(3, 6, "project", 200)
        self.grant(5, 6, "project", 200)

        # 两个团队 Scope 代理分别覆盖目标用户作为 delegatee 和 delegator。
        self.create_delegation(2, 3, "team", 10, 22)
        self.create_delegation(3, 4, "team", 10, 22)
        # 每个项目 Scope 同样验证代理双方；团队移除时需同时级联。
        for project_id in (100, 101):
            self.create_delegation(2, 3, "project", project_id, 23)
            self.create_delegation(3, 4, "project", project_id, 23)

    def tearDown(self):
        self.db.close()

    def grant(self, user_id, role_id, scope_type, scope_id, granted_by=1):
        return self.db.execute(
            """
            INSERT INTO user_roles (
                user_id, role_id, scope_type, scope_id, granted_by, created_at
            ) VALUES (?, ?, ?, ?, ?, 200)
            """,
            (user_id, role_id, scope_type, scope_id, granted_by),
        )

    def create_delegation(
        self, delegator, delegatee, scope_type, scope_id, permission_id,
        starts_at=200, expires_at=900, created_at=200
    ):
        return self.db.execute(
            """
            INSERT INTO permission_delegations (
                delegator_id, delegatee_id, scope_type, scope_id, permission_id,
                starts_at, expires_at, created_by, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            """,
            (
                delegator, delegatee, scope_type, scope_id, permission_id,
                starts_at, expires_at, delegator, created_at,
            ),
        )

    def membership(self, table, scope_column, scope_id, user_id):
        return self.db.execute(
            f"SELECT status, joined_at, left_at, joined_by, left_by FROM {table} "
            f"WHERE {scope_column}=? AND user_id=?",
            (scope_id, user_id),
        ).fetchone()

    def test_team_membership_permission_is_assigned_to_all_management_levels(self):
        def permission_keys(role_key):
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

        for role in ("team_manager", "team_supervisor", "team_leader"):
            self.assertIn("team:manage_members", permission_keys(role))
        self.assertNotIn("team:manage_members", permission_keys("team_member"))
        self.assertEqual(
            self.db.execute(
                "SELECT scope_type, delegable FROM permissions WHERE permission_key='team:manage_members'"
            ).fetchone(),
            ("team", 0),
        )

    def test_project_removal_revokes_both_delegation_directions_and_only_its_scope(self):
        self.db.execute(
            """
            UPDATE project_members
            SET status='inactive', left_at=300, left_by=2
            WHERE project_id=100 AND user_id=3 AND status='active'
            """
        )

        self.assertEqual(self.membership("project_members", "project_id", 100, 3)[:3],
                         ("inactive", 100, 300))
        self.assertEqual(self.membership("project_members", "project_id", 101, 3)[:3],
                         ("active", 100, None))
        self.assertEqual(self.membership("team_members", "team_id", 10, 3)[:3],
                         ("active", 100, None))

        revoked_roles = self.db.execute(
            """
            SELECT scope_type, scope_id, revoked_by
            FROM user_roles
            WHERE user_id=3 AND scope_type='project' AND scope_id=100
              AND revoked_at=300
            ORDER BY role_id
            """
        ).fetchall()
        self.assertEqual(revoked_roles, [("project", 100, 2)])
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM user_roles WHERE user_id=3 AND scope_type='project' "
                "AND scope_id=101 AND revoked_at IS NULL"
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM permission_delegations WHERE scope_type='project' "
                "AND scope_id=100 AND (delegator_id=3 OR delegatee_id=3) AND revoked_by=2"
            ).fetchone()[0],
            2,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM permission_delegations WHERE scope_type='project' "
                "AND scope_id=101 AND (delegator_id=3 OR delegatee_id=3) AND revoked_at IS NULL"
            ).fetchone()[0],
            2,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM permission_delegations WHERE scope_type='team' "
                "AND scope_id=10 AND (delegator_id=3 OR delegatee_id=3) AND revoked_at IS NULL"
            ).fetchone()[0],
            2,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM permission_delegation_events "
                "WHERE event_type='delegation.revoked' AND actor_id=2"
            ).fetchone()[0],
            2,
        )

        audit = self.db.execute(
            """
            SELECT json_extract(metadata_json, '$.revoked_role_count'),
                   json_extract(metadata_json, '$.revoked_delegation_count')
            FROM audit_logs
            WHERE action='project.member_removed' AND target_id=100
            """
        ).fetchone()
        self.assertEqual(audit, (1, 2))

    def test_project_rejoin_does_not_restore_old_roles_or_delegations(self):
        self.db.execute(
            """
            UPDATE project_members
            SET status='inactive', left_at=300, left_by=2
            WHERE project_id=100 AND user_id=3 AND status='active'
            """
        )
        self.db.execute(
            """
            UPDATE project_members
            SET status='active', joined_at=400, joined_by=2, left_at=NULL, left_by=NULL
            WHERE project_id=100 AND user_id=3 AND status='inactive'
            """
        )

        self.assertEqual(
            self.membership("project_members", "project_id", 100, 3),
            ("active", 400, None, 2, None),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM user_roles WHERE user_id=3 AND scope_type='project' "
                "AND scope_id=100 AND revoked_at IS NULL"
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM permission_delegations WHERE scope_type='project' "
                "AND scope_id=100 AND (delegator_id=3 OR delegatee_id=3) AND revoked_at IS NULL"
            ).fetchone()[0],
            0,
        )

    def test_team_removal_cascades_all_project_scopes_and_preserves_other_teams(self):
        self.db.execute(
            """
            UPDATE team_members
            SET status='inactive', left_at=300, left_by=2
            WHERE team_id=10 AND user_id=3 AND status='active'
            """
        )

        self.assertEqual(self.membership("team_members", "team_id", 10, 3)[:3],
                         ("inactive", 100, 300))
        for project_id in (100, 101):
            self.assertEqual(
                self.membership("project_members", "project_id", project_id, 3)[:3],
                ("inactive", 100, 300),
            )
        self.assertEqual(
            self.membership("team_members", "team_id", 20, 3)[:3],
            ("active", 100, None),
        )
        self.assertEqual(
            self.membership("project_members", "project_id", 200, 3)[:3],
            ("active", 100, None),
        )

        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM user_roles WHERE user_id=3 AND revoked_at=300 AND revoked_by=2"
            ).fetchone()[0],
            3,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM user_roles WHERE user_id=3 AND scope_type='team' "
                "AND scope_id=20 AND revoked_at IS NULL"
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM user_roles WHERE user_id=3 AND scope_type='project' "
                "AND scope_id=200 AND revoked_at IS NULL"
            ).fetchone()[0],
            1,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM permission_delegations WHERE (delegator_id=3 OR delegatee_id=3) "
                "AND revoked_at=300 AND revoked_by=2"
            ).fetchone()[0],
            6,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM permission_delegation_events "
                "WHERE event_type='delegation.revoked' AND actor_id=2"
            ).fetchone()[0],
            6,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM audit_logs WHERE action='project.member_removed'"
            ).fetchone()[0],
            2,
        )
        team_audit = self.db.execute(
            """
            SELECT json_extract(metadata_json, '$.revoked_role_count'),
                   json_extract(metadata_json, '$.revoked_delegation_count'),
                   json_extract(metadata_json, '$.project_membership_count')
            FROM audit_logs WHERE action='team.member_removed' AND target_id=10
            """
        ).fetchone()
        self.assertEqual(team_audit, (3, 6, 2))

        # 同团队其他成员与其他团队/项目的授权不受影响。
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM user_roles WHERE user_id=4 AND revoked_at IS NULL"
            ).fetchone()[0],
            3,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM user_roles WHERE user_id=3 AND scope_type='team' "
                "AND scope_id=20 AND revoked_at IS NULL"
            ).fetchone()[0],
            1,
        )

    def test_team_rejoin_does_not_restore_child_project_memberships_or_roles(self):
        self.db.execute(
            """
            UPDATE team_members
            SET status='inactive', left_at=300, left_by=2
            WHERE team_id=10 AND user_id=3 AND status='active'
            """
        )
        self.db.execute(
            """
            UPDATE team_members
            SET status='active', joined_at=400, joined_by=2, left_at=NULL, left_by=NULL
            WHERE team_id=10 AND user_id=3 AND status='inactive'
            """
        )

        self.assertEqual(
            self.membership("team_members", "team_id", 10, 3),
            ("active", 400, None, 2, None),
        )
        for project_id in (100, 101):
            self.assertEqual(
                self.membership("project_members", "project_id", project_id, 3)[:3],
                ("inactive", 100, 300),
            )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM user_roles WHERE user_id=3 AND revoked_at IS NULL "
                "AND ((scope_type='team' AND scope_id=10) OR "
                "(scope_type='project' AND scope_id IN (100, 101)))"
            ).fetchone()[0],
            0,
        )

    def test_join_audit_is_idempotent_and_rejoin_creates_one_new_event(self):
        insert_or_rejoin = """
            INSERT INTO team_members (
                team_id, user_id, status, joined_at, joined_by, left_at, left_by
            ) VALUES (10, 6, 'active', 200, 2, NULL, NULL)
            ON CONFLICT(team_id, user_id) DO UPDATE SET
                status='active', joined_at=excluded.joined_at,
                joined_by=excluded.joined_by, left_at=NULL, left_by=NULL
            WHERE team_members.status='inactive'
        """
        self.db.execute(insert_or_rejoin)
        self.db.execute(insert_or_rejoin)
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM audit_logs WHERE action='team.member_added' AND target_id=10 "
                "AND json_extract(metadata_json, '$.user_id')=6"
            ).fetchone()[0],
            1,
        )
        self.db.execute(
            "UPDATE team_members SET status='inactive', left_at=300, left_by=2 "
            "WHERE team_id=10 AND user_id=6 AND status='active'"
        )
        self.db.execute(insert_or_rejoin.replace("200, 2", "400, 2"))
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM audit_logs WHERE action='team.member_added' AND target_id=10 "
                "AND json_extract(metadata_json, '$.user_id')=6"
            ).fetchone()[0],
            2,
        )

    def test_removal_and_every_cascade_roll_back_when_one_audit_insert_fails(self):
        self.db.execute(
            """
            CREATE TRIGGER reject_project_membership_audit
            BEFORE INSERT ON audit_logs
            WHEN NEW.action = 'project.member_removed'
            BEGIN
                SELECT RAISE(ABORT, 'forced project membership audit failure');
            END
            """
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                """
                UPDATE team_members
                SET status='inactive', left_at=300, left_by=2
                WHERE team_id=10 AND user_id=3 AND status='active'
                """
            )

        self.assertEqual(
            self.membership("team_members", "team_id", 10, 3)[:3],
            ("active", 100, None),
        )
        self.assertEqual(
            self.membership("project_members", "project_id", 100, 3)[:3],
            ("active", 100, None),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM user_roles WHERE user_id=3 AND revoked_at IS NOT NULL"
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM permission_delegations WHERE (delegator_id=3 OR delegatee_id=3) "
                "AND revoked_at IS NOT NULL"
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM permission_delegation_events WHERE event_type='delegation.revoked'"
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM audit_logs WHERE action IN ('team.member_removed','project.member_removed')"
            ).fetchone()[0],
            0,
        )


    def execute_query(self, name, parameters):
        sql = (QUERIES / name).read_text(encoding="utf-8")
        return self.db.execute(sql, parameters)

    def test_team_member_add_requires_scope_permission_and_direct_reporting(self):
        # A team manager can add an active direct report into their active team.
        result = self.execute_query("team_member_add.sql", (2, 10, 6, 200))
        self.assertEqual(result.rowcount, 1)
        snapshot = self.execute_query(
            "team_membership_snapshot.sql", (2, 10, 6)
        ).fetchone()
        self.assertEqual(tuple(snapshot), ("team", 10, 6, "active", 200, None))
        self.assertEqual(
            self.membership("team_members", "team_id", 10, 6),
            ("active", 200, None, 2, None),
        )

        # The same manager cannot add a user who is not their direct report.
        blocked = self.execute_query("team_member_add.sql", (2, 10, 5, 250))
        self.assertEqual(blocked.rowcount, 0)
        self.assertIsNone(self.membership("team_members", "team_id", 10, 5))

        # A system administrator can add a user without a reporting-line relationship.
        allowed = self.execute_query("team_member_add.sql", (1, 10, 5, 300))
        self.assertEqual(allowed.rowcount, 1)
        self.assertEqual(
            self.membership("team_members", "team_id", 10, 5)[:3],
            ("active", 300, None),
        )

    def test_team_member_add_is_idempotent_and_rejoin_does_not_restore_roles(self):
        first = self.execute_query("team_member_add.sql", (2, 10, 6, 200))
        second = self.execute_query("team_member_add.sql", (2, 10, 6, 250))
        self.assertEqual((first.rowcount, second.rowcount), (1, 1))
        self.assertEqual(
            self.membership("team_members", "team_id", 10, 6)[:3],
            ("active", 200, None),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM audit_logs WHERE action='team.member_added' "
                "AND target_id=10 AND json_extract(metadata_json, '$.user_id')=6"
            ).fetchone()[0],
            1,
        )

        # The role is granted while membership is active; removal must revoke it.
        self.grant(6, 4, "team", 10)
        self.execute_query("team_member_remove.sql", (2, 10, 6, 300))
        self.execute_query("team_member_remove.sql", (2, 10, 6, 350))
        rejoined = self.execute_query("team_member_add.sql", (2, 10, 6, 400))
        self.assertEqual(rejoined.rowcount, 1)
        self.assertEqual(
            self.membership("team_members", "team_id", 10, 6),
            ("active", 400, None, 2, None),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT revoked_at, revoked_by FROM user_roles "
                "WHERE user_id=6 AND scope_type='team' AND scope_id=10"
            ).fetchone(),
            (300, 2),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM user_roles WHERE user_id=6 AND scope_type='team' "
                "AND scope_id=10 AND revoked_at IS NULL"
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM audit_logs WHERE action='team.member_added' "
                "AND target_id=10 AND json_extract(metadata_json, '$.user_id')=6"
            ).fetchone()[0],
            2,
        )

    def test_team_leader_can_add_only_their_direct_report(self):
        self.db.execute(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, manager_id, auth_version, created_at, updated_at
            ) VALUES (7, 'report-of-leader', 'report-of-leader', '组长直属下级',
                      'test-only-hash', 'active', 0, 3, 0, 100, 100)
            """
        )
        result = self.execute_query("team_member_add.sql", (3, 10, 7, 200))
        self.assertEqual(result.rowcount, 1)
        wrong_scope = self.execute_query("team_member_add.sql", (3, 20, 7, 250))
        self.assertEqual(wrong_scope.rowcount, 0)

    def test_project_member_add_requires_project_management_and_team_membership(self):
        # A project leader must be an active team and project member with the permission.
        not_team_member = self.execute_query("project_member_add.sql", (2, 100, 6, 200))
        self.assertEqual(not_team_member.rowcount, 0)

        self.execute_query("team_member_add.sql", (2, 10, 6, 210))
        added = self.execute_query("project_member_add.sql", (2, 100, 6, 220))
        repeated = self.execute_query("project_member_add.sql", (2, 100, 6, 230))
        self.assertEqual((added.rowcount, repeated.rowcount), (1, 1))
        self.assertEqual(
            self.membership("project_members", "project_id", 100, 6),
            ("active", 220, None, 2, None),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM audit_logs WHERE action='project.member_added' "
                "AND target_id=100 AND json_extract(metadata_json, '$.user_id')=6"
            ).fetchone()[0],
            1,
        )
        snapshot = self.execute_query("project_membership_snapshot.sql", (2, 100, 6)).fetchone()
        self.assertEqual(tuple(snapshot), ("project", 100, 6, "active", 220, None))

    def test_project_member_remove_ends_project_scope_and_is_idempotent(self):
        self.execute_query("team_member_add.sql", (2, 10, 6, 200))
        self.execute_query("project_member_add.sql", (2, 100, 6, 210))

        first = self.execute_query("project_member_remove.sql", (2, 100, 6, 300))
        second = self.execute_query("project_member_remove.sql", (2, 100, 6, 350))
        self.assertEqual((first.rowcount, second.rowcount), (1, 0))
        self.assertEqual(
            self.membership("project_members", "project_id", 100, 6)[:3],
            ("inactive", 210, 300),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM audit_logs WHERE action='project.member_removed' "
                "AND target_id=100 AND json_extract(metadata_json, '$.user_id')=6"
            ).fetchone()[0],
            1,
        )

    def test_team_supervisor_can_add_their_direct_report(self):
        self.grant(4, 8, "team", 10)
        self.db.execute(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, manager_id, auth_version, created_at, updated_at
            ) VALUES (7, 'report-of-supervisor', 'report-of-supervisor', '主管直属下级',
                      'test-only-hash', 'active', 0, 4, 0, 100, 100)
            """
        )
        added = self.execute_query("team_member_add.sql", (4, 10, 7, 200))
        self.assertEqual(added.rowcount, 1)

    def test_project_admin_can_add_active_team_member_without_project_role(self):
        self.db.execute(
            """
            INSERT INTO users (
                id, username, username_normalized, display_name, password_hash,
                status, force_password_reset, manager_id, auth_version, created_at, updated_at
            ) VALUES (7, 'ops-member', 'ops-member', '运营成员',
                      'test-only-hash', 'active', 0, NULL, 0, 100, 100)
            """
        )
        self.db.execute(
            "INSERT INTO team_members (team_id, user_id, joined_at) VALUES (20, 7, 100)"
        )
        added = self.execute_query("project_member_add.sql", (1, 200, 7, 200))
        self.assertEqual(added.rowcount, 1)
        self.assertEqual(
            self.membership("project_members", "project_id", 200, 7)[:3],
            ("active", 200, None),
        )

    def test_inactive_user_cannot_rejoin_an_existing_team_membership(self):
        self.execute_query("team_member_add.sql", (2, 10, 6, 200))
        self.execute_query("team_member_remove.sql", (2, 10, 6, 300))
        self.db.execute("UPDATE users SET status='disabled' WHERE id=6")

        rejected = self.execute_query("team_member_add.sql", (2, 10, 6, 400))
        self.assertEqual(rejected.rowcount, 0)
        self.assertEqual(
            self.membership("team_members", "team_id", 10, 6)[:3],
            ("inactive", 200, 300),
        )

    def test_membership_lifecycle_transitions_require_actor_and_timestamp(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "UPDATE team_members SET status='inactive', left_at=300 "
                "WHERE team_id=10 AND user_id=3"
            )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "UPDATE project_members SET status='inactive', left_at=300 "
                "WHERE project_id=200 AND user_id=3"
            )

        self.db.execute(
            "UPDATE team_members SET status='inactive', left_at=300, left_by=2 "
            "WHERE team_id=10 AND user_id=3"
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "UPDATE team_members SET status='active', joined_at=400 "
                "WHERE team_id=10 AND user_id=3"
            )

        self.db.execute(
            "UPDATE project_members SET status='inactive', left_at=350, left_by=1 "
            "WHERE project_id=200 AND user_id=3"
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "UPDATE project_members SET status='active', joined_at=400 "
                "WHERE project_id=200 AND user_id=3"
            )

    def test_membership_audit_events_are_append_only(self):
        self.db.execute(
            """
            INSERT INTO team_members (
                team_id, user_id, status, joined_at, joined_by
            ) VALUES (10, 6, 'active', 200, 2)
            """
        )
        audit_id = self.db.execute(
            "SELECT id FROM audit_logs WHERE action='team.member_added' AND target_id=10"
        ).fetchone()[0]
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("UPDATE audit_logs SET summary='篡改' WHERE id=?", (audit_id,))
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("DELETE FROM audit_logs WHERE id=?", (audit_id,))

        self.db.execute(
            """
            INSERT INTO audit_logs (
                actor_id, action, target_type, target_id, summary, metadata_json, created_at
            ) VALUES (2, 'task.created', 'task', 1, '测试历史事件', '{}', 200)
            """
        )
        existing_id = self.db.execute(
            "SELECT id FROM audit_logs WHERE action='task.created'"
        ).fetchone()[0]
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "UPDATE audit_logs SET action='team.member_added' WHERE id=?",
                (existing_id,),
            )

    def test_user_role_revocation_requires_actor_and_is_irreversible(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "UPDATE user_roles SET revoked_at=300 WHERE user_id=3 "
                "AND scope_type='team' AND scope_id=10"
            )
        self.db.execute(
            "UPDATE user_roles SET revoked_at=300, revoked_by=2 "
            "WHERE user_id=3 AND scope_type='team' AND scope_id=10"
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "UPDATE user_roles SET revoked_at=NULL, revoked_by=NULL "
                "WHERE user_id=3 AND scope_type='team' AND scope_id=10"
            )

    def test_project_membership_removal_revokes_task_collaborators_and_audits(self):
        self.db.executemany(
            """
            INSERT INTO tasks (
                task_no, title, team_id, project_id, creator_id, assignee_id,
                source, status, priority, progress, requires_review, version,
                created_at, updated_at
            ) VALUES (?, ?, 10, ?, 2, 2, 'manager_assigned', 'todo', 'normal', 0, 1, 1, 100, 100)
            """,
            [
                ("COLLAB-PROJECT-A", "项目 A 协作任务", 100),
                ("COLLAB-PROJECT-B", "项目 B 协作任务", 101),
                ("COLLAB-TEAM", "团队任务", None),
            ],
        )
        task_ids = dict(
            self.db.execute(
                "SELECT task_no, id FROM tasks WHERE task_no LIKE 'COLLAB-%'"
            )
        )
        self.db.executemany(
            "INSERT INTO task_collaborators(task_id, user_id, role, created_at) VALUES (?, ?, ?, 200)",
            [
                (task_ids["COLLAB-PROJECT-A"], 3, "collaborator"),
                (task_ids["COLLAB-PROJECT-A"], 4, "observer"),
                (task_ids["COLLAB-PROJECT-B"], 3, "collaborator"),
                (task_ids["COLLAB-TEAM"], 3, "observer"),
            ],
        )

        removed = self.execute_query("project_member_remove.sql", (2, 100, 3, 300))
        self.assertEqual(removed.rowcount, 1)
        remaining = self.db.execute(
            "SELECT t.task_no, c.user_id, c.role FROM task_collaborators c "
            "JOIN tasks t ON t.id=c.task_id ORDER BY t.task_no, c.user_id"
        ).fetchall()
        self.assertEqual(
            remaining,
            [
                ("COLLAB-PROJECT-A", 4, "observer"),
                ("COLLAB-PROJECT-B", 3, "collaborator"),
                ("COLLAB-TEAM", 3, "observer"),
            ],
        )
        audit = self.db.execute(
            "SELECT actor_id, action, target_type, target_id, "
            "json_extract(metadata_json, '$.operation'), "
            "json_extract(metadata_json, '$.collaborator_id'), "
            "json_extract(metadata_json, '$.scope_type'), "
            "json_extract(metadata_json, '$.scope_id') "
            "FROM audit_logs WHERE action='task.updated' "
            "AND json_extract(metadata_json, '$.operation')='collaborator.revoked_by_membership'"
        ).fetchall()
        self.assertEqual(
            audit,
            [(2, "task.updated", "task", str(task_ids["COLLAB-PROJECT-A"]),
              "collaborator.revoked_by_membership", 3, "project", 100)],
        )

        audit_id = self.db.execute(
            "SELECT id FROM audit_logs WHERE json_extract(metadata_json, '$.operation')="
            "'collaborator.revoked_by_membership'"
        ).fetchone()[0]
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("UPDATE audit_logs SET summary='篡改' WHERE id=?", (audit_id,))
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("DELETE FROM audit_logs WHERE id=?", (audit_id,))

    def test_task_collaborator_audit_failure_rolls_back_team_and_project_removal(self):
        cursor = self.db.execute(
            """
            INSERT INTO tasks (
                task_no, title, team_id, project_id, creator_id, assignee_id,
                source, status, priority, progress, requires_review, version,
                created_at, updated_at
            ) VALUES ('COLLAB-ROLLBACK', '协作者审计回滚任务', 10, 100, 2, 2,
                      'manager_assigned', 'todo', 'normal', 0, 1, 1, 100, 100)
            """
        )
        task_id = cursor.lastrowid
        self.db.execute(
            """
            INSERT INTO task_collaborators(task_id, user_id, role, created_at)
            VALUES (?, 3, 'collaborator', 200)
            """,
            (task_id,),
        )
        self.db.execute(
            """
            CREATE TRIGGER fail_task_collaborator_revocation_audit
            BEFORE INSERT ON audit_logs
            WHEN NEW.action = 'task.updated'
             AND json_extract(NEW.metadata_json, '$.operation') =
                 'collaborator.revoked_by_membership'
            BEGIN
                SELECT RAISE(ABORT, 'forced task collaborator audit failure');
            END
            """
        )

        with self.assertRaises(sqlite3.IntegrityError):
            self.execute_query("team_member_remove.sql", (2, 10, 3, 300))

        # 团队移除、项目成员级联、RBAC/代理撤销与任务协作者撤销必须全部回滚。
        self.assertEqual(
            self.membership("team_members", "team_id", 10, 3)[:3],
            ("active", 100, None),
        )
        self.assertEqual(
            self.membership("project_members", "project_id", 100, 3)[:3],
            ("active", 100, None),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT role FROM task_collaborators WHERE task_id=? AND user_id=3",
                (task_id,),
            ).fetchone(),
            ("collaborator",),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM user_roles WHERE user_id=3 AND revoked_at IS NOT NULL"
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM permission_delegations "
                "WHERE (delegator_id=3 OR delegatee_id=3) AND revoked_at IS NOT NULL"
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM audit_logs WHERE action='task.updated' "
                "AND json_extract(metadata_json, '$.operation') = "
                "'collaborator.revoked_by_membership'"
            ).fetchone()[0],
            0,
        )

    def test_task_collaborator_audit_failure_rolls_back_team_and_project_removal(self):
        cursor = self.db.execute(
            """
            INSERT INTO tasks (
                task_no, title, team_id, project_id, creator_id, assignee_id,
                source, status, priority, progress, requires_review, version,
                created_at, updated_at
            ) VALUES ('COLLAB-ROLLBACK', '协作者审计回滚任务', 10, 100, 2, 2,
                      'manager_assigned', 'todo', 'normal', 0, 1, 1, 100, 100)
            """
        )
        task_id = cursor.lastrowid
        self.db.execute(
            """
            INSERT INTO task_collaborators(task_id, user_id, role, created_at)
            VALUES (?, 3, 'collaborator', 200)
            """,
            (task_id,),
        )
        self.db.execute(
            """
            CREATE TRIGGER fail_task_collaborator_revocation_audit
            BEFORE INSERT ON audit_logs
            WHEN NEW.action = 'task.updated'
             AND json_extract(NEW.metadata_json, '$.operation') =
                 'collaborator.revoked_by_membership'
            BEGIN
                SELECT RAISE(ABORT, 'forced task collaborator audit failure');
            END
            """
        )

        with self.assertRaises(sqlite3.IntegrityError):
            self.execute_query("team_member_remove.sql", (2, 10, 3, 300))

        # 团队移除、项目成员级联、RBAC/代理撤销与任务协作者撤销必须全部回滚。
        self.assertEqual(
            self.membership("team_members", "team_id", 10, 3)[:3],
            ("active", 100, None),
        )
        self.assertEqual(
            self.membership("project_members", "project_id", 100, 3)[:3],
            ("active", 100, None),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT role FROM task_collaborators WHERE task_id=? AND user_id=3",
                (task_id,),
            ).fetchone(),
            ("collaborator",),
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM user_roles WHERE user_id=3 AND revoked_at IS NOT NULL"
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM permission_delegations "
                "WHERE (delegator_id=3 OR delegatee_id=3) AND revoked_at IS NOT NULL"
            ).fetchone()[0],
            0,
        )
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM audit_logs WHERE action='task.updated' "
                "AND json_extract(metadata_json, '$.operation') = "
                "'collaborator.revoked_by_membership'"
            ).fetchone()[0],
            0,
        )

    def test_team_membership_removal_revokes_all_task_collaborators_without_rejoin_resurrection(self):
        self.db.executemany(
            """
            INSERT INTO tasks (
                task_no, title, team_id, project_id, creator_id, assignee_id,
                source, status, priority, progress, requires_review, version,
                created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, 'manager_assigned', 'todo', 'normal', 0, 1, 1, 100, 100)
            """,
            [
                ("COLLAB-TEAM-PROJECT-A", "项目 A 协作任务", 10, 100, 2, 2),
                ("COLLAB-TEAM-PROJECT-B", "项目 B 协作任务", 10, 101, 2, 2),
                ("COLLAB-TEAM-ONLY", "团队协作任务", 10, None, 2, 2),
                ("COLLAB-OTHER-TEAM", "其他团队任务", 20, 200, 5, 5),
            ],
        )
        task_ids = dict(
            self.db.execute(
                "SELECT task_no, id FROM tasks WHERE task_no LIKE 'COLLAB-%'"
            )
        )
        self.db.executemany(
            "INSERT INTO task_collaborators(task_id, user_id, role, created_at) "
            "VALUES (?, ?, 'collaborator', 200)",
            [
                (task_ids["COLLAB-TEAM-PROJECT-A"], 3),
                (task_ids["COLLAB-TEAM-PROJECT-B"], 3),
                (task_ids["COLLAB-TEAM-ONLY"], 3),
                (task_ids["COLLAB-OTHER-TEAM"], 3),
            ],
        )

        removed = self.execute_query("team_member_remove.sql", (2, 10, 3, 300))
        self.assertEqual(removed.rowcount, 1)
        remaining = self.db.execute(
            "SELECT t.task_no, c.user_id FROM task_collaborators c "
            "JOIN tasks t ON t.id=c.task_id ORDER BY t.task_no"
        ).fetchall()
        self.assertEqual(remaining, [("COLLAB-OTHER-TEAM", 3)])
        audit = self.db.execute(
            "SELECT target_id, json_extract(metadata_json, '$.scope_type') "
            "FROM audit_logs WHERE action='task.updated' "
            "AND json_extract(metadata_json, '$.operation')='collaborator.revoked_by_membership' "
            "ORDER BY target_id"
        ).fetchall()
        self.assertEqual(
            sorted(audit, key=lambda row: int(row[0])),
            [
                (str(task_ids["COLLAB-TEAM-PROJECT-A"]), "team"),
                (str(task_ids["COLLAB-TEAM-PROJECT-B"]), "team"),
                (str(task_ids["COLLAB-TEAM-ONLY"]), "team"),
            ],
        )

        self.execute_query("team_member_add.sql", (2, 10, 3, 400))
        self.assertEqual(
            self.db.execute(
                "SELECT count(*) FROM task_collaborators c "
                "JOIN tasks t ON t.id=c.task_id WHERE t.team_id=10 AND c.user_id=3"
            ).fetchone()[0],
            0,
            "重新加入团队不得恢复此前已撤销的任务协作授权",
        )

    def test_user_role_revocation_can_record_the_responsible_actor(self):
        self.db.execute(
            "UPDATE user_roles SET revoked_at=300, revoked_by=2 "
            "WHERE user_id=3 AND scope_type='team' AND scope_id=10"
        )
        self.assertEqual(
            self.db.execute(
                "SELECT revoked_at, revoked_by FROM user_roles "
                "WHERE user_id=3 AND scope_type='team' AND scope_id=10"
            ).fetchone(),
            (300, 2),
        )


if __name__ == "__main__":
    unittest.main()
