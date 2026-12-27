#!/usr/bin/env python3
"""迁移 0013 的 SQLite 资源生命周期回归；不连接远程 D1。"""

from __future__ import annotations

import sqlite3
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
MIGRATIONS = ROOT / "migrations"
REQUIRED_MIGRATION_FILES = frozenset(
    {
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
        "0011_audit_export.sql",
        "0012_account_status_audit.sql",
        "0013_organization_resource_lifecycle.sql",
        "0014_pending_account_team_membership.sql",
        "0015_auth_login_rate_limits.sql",
        "0016_password_changed_audit.sql",
        "0017_account_lifecycle_permissions.sql",
        "0018_global_account_update_permission.sql",
        "0019_session_created_audit.sql",
        "0020_account_updated_audit.sql",
        "0021_task_updates_author_idx.sql",
        "0029_delegation_audit_triggers.sql",
    }
)


def assert_equal(actual: object, expected: object, message: str) -> None:
    if actual != expected:
        raise AssertionError(f"{message}: expected={expected!r}, actual={actual!r}")


def must_fail(connection: sqlite3.Connection, sql: str, params: tuple = ()) -> None:
    try:
        connection.execute(sql, params)
    except sqlite3.IntegrityError:
        return
    raise AssertionError(f"Expected SQLite constraint failure: {sql}")


def scalar(connection: sqlite3.Connection, sql: str, params: tuple = ()) -> object:
    row = connection.execute(sql, params).fetchone()
    return None if row is None else row[0]


def seed_user(connection: sqlite3.Connection, user_id: int, username: str) -> None:
    connection.execute(
        """
        INSERT INTO users (
            id, username, username_normalized, display_name, password_hash,
            status, force_password_reset, created_at, updated_at
        )
        VALUES (?, ?, ?, ?, 'test-only-hash', 'active', 0, 100, 100)
        """,
        (user_id, username, username, username),
    )


def seed_team(connection: sqlite3.Connection, team_id: int, key: str) -> None:
    connection.execute(
        """
        INSERT INTO teams (id, team_key, name, description, status, created_by, created_at, updated_at)
        VALUES (?, ?, ?, NULL, 'active', 1, 100, 100)
        """,
        (team_id, key, key),
    )


def seed_project(connection: sqlite3.Connection, project_id: int, team_id: int, key: str) -> None:
    connection.execute(
        """
        INSERT INTO projects (id, team_id, project_key, name, description, status, created_by, created_at, updated_at)
        VALUES (?, ?, ?, ?, NULL, 'active', 1, 100, 100)
        """,
        (project_id, team_id, key, key),
    )


def seed_membership(connection: sqlite3.Connection, table: str, scope_id: int, user_id: int) -> None:
    if table == "team_members":
        connection.execute(
            """
            INSERT INTO team_members (team_id, user_id, status, joined_at, joined_by)
            VALUES (?, ?, 'active', 100, 1)
            """,
            (scope_id, user_id),
        )
    elif table == "project_members":
        connection.execute(
            """
            INSERT INTO project_members (project_id, user_id, status, joined_at, joined_by)
            VALUES (?, ?, 'active', 100, 1)
            """,
            (scope_id, user_id),
        )
    else:
        raise AssertionError(f"Unexpected membership table: {table}")


def seed_role(
    connection: sqlite3.Connection,
    user_id: int,
    role_id: int,
    scope_type: str,
    scope_id: int | None,
) -> None:
    connection.execute(
        """
        INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at)
        VALUES (?, ?, ?, ?, 1, 100)
        """,
        (user_id, role_id, scope_type, scope_id),
    )


def seed_delegation(
    connection: sqlite3.Connection,
    scope_type: str,
    scope_id: int,
    permission_key: str,
) -> int:
    permission_id = scalar(
        connection,
        "SELECT id FROM permissions WHERE permission_key = ?",
        (permission_key,),
    )
    if permission_id is None:
        raise AssertionError(f"Missing permission seed: {permission_key}")
    cursor = connection.execute(
        """
        INSERT INTO permission_delegations (
            delegator_id, delegatee_id, scope_type, scope_id, permission_id,
            starts_at, expires_at, created_by, created_at
        )
        VALUES (2, 3, ?, ?, ?, 100, 10000, 2, 100)
        """,
        (scope_type, scope_id, permission_id),
    )
    return int(cursor.lastrowid)


def apply_migrations(connection: sqlite3.Connection) -> None:
    migration_files = sorted(MIGRATIONS.glob("*.sql"))
    present_migrations = {migration.name for migration in migration_files}
    missing_migrations = sorted(REQUIRED_MIGRATION_FILES - present_migrations)
    if missing_migrations:
        raise AssertionError(
            f"Missing required D1 migration files: {', '.join(missing_migrations)}"
        )
    for migration in migration_files:
        connection.executescript(migration.read_text(encoding="utf-8"))
 

def seed_fixture(connection: sqlite3.Connection) -> dict[str, int]:
    for user_id, username in [
        (1, "resource-admin"),
        (2, "resource-manager"),
        (3, "resource-member"),
        (4, "replacement-manager"),
    ]:
        seed_user(connection, user_id, username)

    seed_team(connection, 100, "archive-main")
    seed_team(connection, 101, "archive-rollback")
    for project_id, team_id, key in [
        (200, 100, "archive-main-one"),
        (201, 100, "archive-main-two"),
        (210, 101, "archive-rollback-one"),
    ]:
        seed_project(connection, project_id, team_id, key)

    for team_id in (100, 101):
        for user_id in (2, 3):
            seed_membership(connection, "team_members", team_id, user_id)
    for project_id in (200, 201, 210):
        for user_id in (2, 3):
            seed_membership(connection, "project_members", project_id, user_id)

    seed_role(connection, 1, 1, "global", None)
    for team_id in (100, 101):
        seed_role(connection, 2, 7, "team", team_id)
        seed_role(connection, 3, 4, "team", team_id)
    for project_id in (200, 201, 210):
        seed_role(connection, 2, 5, "project", project_id)
        seed_role(connection, 3, 6, "project", project_id)

    delegation_ids = {
        "team_main": seed_delegation(connection, "team", 100, "task:manage"),
        "project_main": seed_delegation(connection, "project", 200, "task:assign:project"),
        "team_rollback": seed_delegation(connection, "team", 101, "task:manage"),
        "project_rollback": seed_delegation(connection, "project", 210, "task:assign:project"),
    }

    connection.execute(
        """
        INSERT INTO tasks (
            id, task_no, title, team_id, project_id, creator_id, assignee_id,
            source, status, priority, progress, requires_review, version, created_at, updated_at
        )
        VALUES (900, 'ARCHIVE-KEEP', '归档后仍保留历史任务', 100, 200, 2, 3,
                'manager_assigned', 'todo', 'normal', 0, 0, 1, 100, 100)
        """
    )
    return delegation_ids


def assert_no_active_scoped_roles(
    connection: sqlite3.Connection,
    scope_type: str,
    scope_ids: tuple[int, ...],
) -> None:
    placeholders = ",".join("?" for _ in scope_ids)
    count = scalar(
        connection,
        f"""
        SELECT COUNT(*) FROM user_roles
        WHERE scope_type = ? AND scope_id IN ({placeholders}) AND revoked_at IS NULL
        """,
        (scope_type, *scope_ids),
    )
    assert_equal(count, 0, f"No active {scope_type} roles should survive archive")


def test_project_archive_restore(connection: sqlite3.Connection, delegation_ids: dict[str, int]) -> None:
    connection.execute(
        """
        CREATE TRIGGER abort_project_archive_audit
        BEFORE INSERT ON audit_logs
        WHEN NEW.action = 'project.archived'
        BEGIN
            SELECT RAISE(ABORT, 'injected project archive audit failure');
        END
        """
    )
    connection.commit()
    connection.execute("BEGIN")
    try:
        connection.execute(
            """
            UPDATE projects
            SET status = 'archived', archived_by = 1, updated_at = 400, version = version + 1
            WHERE id = 200 AND status = 'active' AND version = 1
            """
        )
    except sqlite3.IntegrityError:
        connection.rollback()
    else:
        raise AssertionError("Injected project archive audit failure was not raised")
    connection.execute("DROP TRIGGER abort_project_archive_audit")
    connection.commit()

    assert_equal(scalar(connection, "SELECT status FROM projects WHERE id = 200"), "active",
                 "Failed project archive must roll back the resource status")
    assert_equal(scalar(connection, "SELECT status FROM project_members WHERE project_id = 200 AND user_id = 3"),
                 "active", "Failed project archive must roll back membership removal")
    assert_equal(scalar(connection, "SELECT revoked_at FROM permission_delegations WHERE id = ?",
                        (delegation_ids["project_main"],)),
                 None, "Failed project archive must roll back delegation revocation")
    assert_equal(scalar(connection, """
        SELECT revoked_at FROM user_roles
        WHERE user_id = 3 AND role_id = 6 AND scope_type = 'project' AND scope_id = 200
        """), None, "Failed project archive must roll back role revocation")

    connection.execute(
        """
        UPDATE projects
        SET status = 'archived', archived_by = 1, updated_at = 500, version = version + 1
        WHERE id = 200 AND status = 'active' AND version = 1
        """
    )
    assert_equal(scalar(connection, "SELECT status FROM project_members WHERE project_id = 200 AND user_id = 3"),
                 "inactive", "Project archive must terminate project membership")
    assert_equal(scalar(connection, """
        SELECT revoked_by FROM user_roles
        WHERE user_id = 3 AND role_id = 6 AND scope_type = 'project' AND scope_id = 200
        """), 1, "Project archive must permanently revoke Project Scope roles")
    assert_equal(scalar(connection, "SELECT revoked_by FROM permission_delegations WHERE id = ?",
                        (delegation_ids["project_main"],)),
                 1, "Project archive must revoke delegations with actor provenance")
    assert_equal(scalar(connection, """
        SELECT COUNT(*) FROM permission_delegation_events
        WHERE delegation_id = ? AND event_type = 'delegation.revoked' AND actor_id = 1
        """, (delegation_ids["project_main"],)), 1, "Project archive must append delegation revocation event")
    assert_equal(scalar(connection, """
        SELECT COUNT(*) FROM audit_logs
        WHERE action = 'project.archived' AND target_type = 'project' AND target_id = 200
        """), 1, "Project archive must append resource audit")

    must_fail(
        connection,
        """
        UPDATE project_members
        SET status = 'active', joined_by = 1, joined_at = 550, left_by = NULL, left_at = NULL
        WHERE project_id = 200 AND user_id = 3
        """,
    )

    connection.execute(
        """
        UPDATE projects
        SET status = 'active', archived_by = NULL, updated_at = 600, version = version + 1
        WHERE id = 200 AND status = 'archived' AND version = 2
        """
    )
    assert_equal(scalar(connection, "SELECT status FROM project_members WHERE project_id = 200 AND user_id = 3"),
                 "inactive", "Project restore must not restore old memberships")
    assert_equal(scalar(connection, """
        SELECT revoked_at IS NOT NULL FROM user_roles
        WHERE user_id = 3 AND role_id = 6 AND scope_type = 'project' AND scope_id = 200
        """), 1, "Project restore must not restore old roles")
    assert_equal(scalar(connection, "SELECT revoked_at IS NOT NULL FROM permission_delegations WHERE id = ?",
                        (delegation_ids["project_main"],)),
                 1, "Project restore must not restore old delegations")

    connection.execute(
        """
        UPDATE project_members
        SET status = 'active', joined_by = 1, joined_at = 601, left_by = NULL, left_at = NULL
        WHERE project_id = 200 AND user_id = 3 AND status = 'inactive'
        """
    )
    assert_equal(scalar(connection, """
        SELECT COUNT(*) FROM user_roles
        WHERE user_id = 3 AND scope_type = 'project' AND scope_id = 200
          AND role_id = 6 AND revoked_at IS NULL
        """), 0, "Rejoining a restored project must not revive historical roles")
    assert_equal(scalar(connection, "SELECT COUNT(*) FROM tasks WHERE id = 900"), 1,
                 "Project archive must preserve task history")

    for action in ("UPDATE", "DELETE"):
        if action == "UPDATE":
            must_fail(connection, "UPDATE audit_logs SET summary = 'tampered' WHERE action = 'project.archived' AND target_id = 200")
        else:
            must_fail(connection, "DELETE FROM audit_logs WHERE action = 'project.archived' AND target_id = 200")
    connection.commit()


def test_team_archive_restore(connection: sqlite3.Connection, delegation_ids: dict[str, int]) -> None:
    connection.execute(
        """
        CREATE TRIGGER abort_team_archive_audit
        BEFORE INSERT ON audit_logs
        WHEN NEW.action = 'team.archived'
        BEGIN
            SELECT RAISE(ABORT, 'injected team archive audit failure');
        END
        """
    )
    connection.commit()
    connection.execute("BEGIN")
    try:
        connection.execute(
            """
            UPDATE teams
            SET status = 'archived', archived_by = 1, updated_at = 650, version = version + 1
            WHERE id = 100 AND status = 'active'
            """
        )
    except sqlite3.IntegrityError:
        connection.rollback()
    else:
        raise AssertionError("Injected team archive audit failure was not raised")
    connection.execute("DROP TRIGGER abort_team_archive_audit")
    connection.commit()

    assert_equal(scalar(connection, "SELECT status FROM teams WHERE id = 100"), "active",
                 "Failed team archive must roll back team status")
    assert_equal(scalar(connection, "SELECT status FROM projects WHERE id = 201"), "active",
                 "Failed team archive must roll back child project status")
    assert_equal(scalar(connection, "SELECT status FROM team_members WHERE team_id = 100 AND user_id = 2"),
                 "active", "Failed team archive must roll back team membership")
    assert_equal(scalar(connection, "SELECT revoked_at FROM permission_delegations WHERE id = ?",
                        (delegation_ids["team_main"],)),
                 None, "Failed team archive must roll back team delegation revocation")

    connection.execute(
        """
        UPDATE teams
        SET status = 'archived', archived_by = 1, updated_at = 700, version = version + 1
        WHERE id = 100 AND status = 'active' AND version = 1
        """
    )
    assert_equal(scalar(connection, "SELECT status FROM projects WHERE id = 200"), "archived",
                 "Team archive must cascade to project 200")
    assert_equal(scalar(connection, "SELECT status FROM projects WHERE id = 201"), "archived",
                 "Team archive must cascade to project 201")
    assert_equal(scalar(connection, "SELECT status FROM team_members WHERE team_id = 100 AND user_id = 2"),
                 "inactive", "Team archive must terminate team membership")
    assert_equal(scalar(connection, "SELECT status FROM project_members WHERE project_id = 201 AND user_id = 3"),
                 "inactive", "Team archive must terminate child project memberships")
    assert_no_active_scoped_roles(connection, "team", (100,))
    assert_no_active_scoped_roles(connection, "project", (200, 201))
    assert_equal(scalar(connection, "SELECT revoked_by FROM permission_delegations WHERE id = ?",
                        (delegation_ids["team_main"],)),
                 1, "Team archive must revoke team delegations")
    assert_equal(scalar(connection, """
        SELECT COUNT(*) FROM audit_logs
        WHERE action = 'team.archived' AND target_type = 'team' AND target_id = 100
        """), 1, "Team archive must append resource audit")
    assert_equal(scalar(connection, """
        SELECT COUNT(*) FROM audit_logs
        WHERE action = 'project.archived' AND target_type = 'project'
          AND target_id IN (200, 201) AND created_at = 700
        """), 2, "Team archive must append project archive audits")
    assert_equal(scalar(connection, "SELECT COUNT(*) FROM tasks WHERE id = 900"), 1,
                 "Team archive must preserve task history")

    must_fail(
        connection,
        """
        UPDATE team_members
        SET status = 'active', joined_by = 1, joined_at = 710, left_by = NULL, left_at = NULL
        WHERE team_id = 100 AND user_id = 2
        """,
    )

    # Team restore only reactivates the resource; the new manager is a new explicit grant.
    connection.execute(
        """
        UPDATE teams
        SET status = 'active', archived_by = NULL, updated_at = 800, version = version + 1
        WHERE id = 100 AND status = 'archived' AND version = 2
        """
    )
    connection.execute(
        """
        INSERT INTO team_members (team_id, user_id, status, joined_at, joined_by)
        VALUES (100, 2, 'active', 801, 1)
        ON CONFLICT(team_id, user_id) DO UPDATE
        SET status = 'active', joined_at = excluded.joined_at, joined_by = excluded.joined_by,
            left_at = NULL, left_by = NULL
        WHERE team_members.status = 'inactive'
        """
    )
    connection.execute(
        """
        INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at)
        VALUES (2, 7, 'team', 100, 1, 801)
        """
    )
    connection.execute(
        """
        INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at)
        VALUES (1, 'role.granted', 'user', 2, '重新指定团队经理',
                json_object('role_key', 'team_manager', 'scope_type', 'team', 'scope_id', 100), 801)
        """
    )
    assert_equal(scalar(connection, "SELECT status FROM team_members WHERE team_id = 100 AND user_id = 2"),
                 "active", "Team restore must explicitly rejoin the designated new manager")
    assert_equal(scalar(connection, """
        SELECT revoked_at IS NOT NULL FROM user_roles
        WHERE user_id = 2 AND role_id = 7 AND scope_type = 'team' AND scope_id = 100 AND created_at = 100
        """), 1, "Team restore must keep the historical team manager grant revoked")
    assert_equal(scalar(connection, """
        SELECT COUNT(*) FROM user_roles
        WHERE user_id = 2 AND role_id = 7 AND scope_type = 'team' AND scope_id = 100
          AND created_at = 801 AND revoked_at IS NULL
        """), 1, "Team restore must create a new explicit manager role grant")
    assert_equal(scalar(connection, "SELECT status FROM projects WHERE id = 200"), "archived",
                 "Team restore must not automatically restore child projects")

    # Existing users may be re-added only after explicit rejoin and explicit role grant.
    connection.execute(
        """
        UPDATE team_members
        SET status = 'active', joined_by = 1, joined_at = 802, left_by = NULL, left_at = NULL
        WHERE team_id = 100 AND user_id = 3
        """
    )
    assert_equal(scalar(connection, """
        SELECT COUNT(*) FROM user_roles
        WHERE user_id = 3 AND role_id = 4 AND scope_type = 'team' AND scope_id = 100
          AND revoked_at IS NULL
        """), 0, "Team rejoin must not revive old team role")
    connection.commit()


def execute_team_restore_batch(
    connection: sqlite3.Connection,
    actor_id: int,
    team_id: int,
    expected_version: int,
    new_manager_id: int,
    now: int,
) -> None:
    """逐条执行与 D1 restore_team_atomic 相同的语句顺序。"""
    connection.execute(
        """
        UPDATE teams
        SET status = 'active', archived_by = NULL, updated_at = ?, version = version + 1
        WHERE id = ? AND status = 'archived' AND version = ?
          AND EXISTS (
              SELECT 1 FROM users actor
              WHERE actor.id = ? AND actor.status = 'active'
                AND EXISTS (
                    SELECT 1 FROM user_roles ur
                    JOIN roles r ON r.id = ur.role_id
                    JOIN role_permissions rp ON rp.role_id = r.id
                    JOIN permissions p ON p.id = rp.permission_id
                    WHERE ur.user_id = actor.id
                      AND ur.scope_type = 'global' AND ur.scope_id IS NULL
                      AND ur.revoked_at IS NULL AND p.permission_key = 'system:admin'
                )
          )
          AND EXISTS (
              SELECT 1 FROM users new_manager
              WHERE new_manager.id = ? AND new_manager.status = 'active'
          )
          AND NOT EXISTS (
              SELECT 1 FROM team_members existing_member
              WHERE existing_member.team_id = teams.id
                AND existing_member.user_id = ? AND existing_member.status = 'active'
          )
        """,
        (now, team_id, expected_version, actor_id, new_manager_id, new_manager_id),
    )
    connection.execute(
        """
        INSERT INTO team_members (team_id, user_id, status, joined_at, joined_by)
        SELECT ?, ?, 'active', ?, ? WHERE changes() = 1
        ON CONFLICT(team_id, user_id) DO UPDATE
        SET status = 'active', joined_at = excluded.joined_at,
            joined_by = excluded.joined_by, left_at = NULL, left_by = NULL
        WHERE team_members.status = 'inactive'
        """,
        (team_id, new_manager_id, now, actor_id),
    )
    connection.execute(
        """
        INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at)
        SELECT ?, 7, 'team', ?, ?, ?
        WHERE changes() = 1
          AND EXISTS (
              SELECT 1 FROM team_members
              WHERE team_id = ? AND user_id = ? AND status = 'active'
          )
        """,
        (new_manager_id, team_id, actor_id, now, team_id, new_manager_id),
    )
    connection.execute(
        """
        INSERT INTO audit_logs (
            actor_id, action, target_type, target_id, summary, metadata_json, created_at
        )
        SELECT ?, 'role.granted', 'user', ?, '重新指定团队经理',
               json_object('role_key', 'team_manager', 'scope_type', 'team', 'scope_id', ?), ?
        WHERE changes() = 1
        """,
        (actor_id, new_manager_id, team_id, now),
    )
    connection.execute(
        """
        INSERT INTO audit_logs (
            actor_id, action, target_type, target_id, summary, metadata_json, created_at
        )
        SELECT ?, 'team.restored', 'team', ?, '恢复团队',
               json_object(
                   'new_manager_id', ?,
                   'previous_version', ?,
                   'new_version', ?
               ), ?
        WHERE changes() = 1
        """,
        (actor_id, team_id, new_manager_id, expected_version, expected_version + 1, now),
    )


def test_team_restore_batch_guards(connection: sqlite3.Connection) -> None:
    # Team 101 gives this test a dedicated resource with a historical inactive
    # membership for the manager selected during restore.
    connection.execute(
        """
        UPDATE teams
        SET status = 'archived', archived_by = 1, updated_at = 900, version = version + 1
        WHERE id = 101 AND status = 'active' AND version = 1
        """
    )
    connection.commit()
    assert_equal(
        scalar(connection, "SELECT status FROM team_members WHERE team_id = 101 AND user_id = 2"),
        "inactive",
        "Team archive must leave the historical manager membership inactive",
    )

    # An error in the final audit statement must roll back the earlier resource,
    # membership and role statements in the same logical D1 Batch.
    connection.execute(
        """
        CREATE TRIGGER abort_team_restore_audit
        BEFORE INSERT ON audit_logs
        WHEN NEW.action = 'team.restored'
        BEGIN
            SELECT RAISE(ABORT, 'injected team restore audit failure');
        END
        """
    )
    connection.commit()
    connection.execute("BEGIN")
    try:
        execute_team_restore_batch(connection, 1, 101, 2, 2, 901)
    except sqlite3.IntegrityError:
        connection.rollback()
    else:
        raise AssertionError("Injected team restore audit failure was not raised")
    connection.execute("DROP TRIGGER abort_team_restore_audit")
    connection.commit()

    assert_equal(
        scalar(connection, "SELECT status FROM teams WHERE id = 101"),
        "archived",
        "Failed team restore must roll back resource activation",
    )
    assert_equal(
        scalar(connection, "SELECT status FROM team_members WHERE team_id = 101 AND user_id = 2"),
        "inactive",
        "Failed team restore must roll back historical manager rejoin",
    )
    assert_equal(
        scalar(connection, """
            SELECT COUNT(*) FROM user_roles
            WHERE user_id = 2 AND role_id = 7 AND scope_type = 'team'
              AND scope_id = 101 AND revoked_at IS NULL
        """),
        0,
        "Failed team restore must not leave an active manager role",
    )
    assert_equal(
        scalar(connection, """
            SELECT COUNT(*) FROM audit_logs
            WHERE action = 'team.restored' AND target_id = 101
        """),
        0,
        "Failed team restore must not leave a partial restore audit",
    )

    # Successful restore must UPSERT the existing inactive membership and create
    # a fresh role grant; it must not revive the historical role row.
    connection.execute("BEGIN")
    execute_team_restore_batch(connection, 1, 101, 2, 2, 902)
    connection.commit()
    assert_equal(
        scalar(connection, "SELECT status FROM teams WHERE id = 101"),
        "active",
        "Successful team restore must activate the resource",
    )
    assert_equal(
        scalar(connection, "SELECT status FROM team_members WHERE team_id = 101 AND user_id = 2"),
        "active",
        "Successful restore must rejoin an existing historical manager membership",
    )
    assert_equal(
        scalar(connection, """
            SELECT revoked_at IS NOT NULL FROM user_roles
            WHERE user_id = 2 AND role_id = 7 AND scope_type = 'team'
              AND scope_id = 101 AND created_at = 100
        """),
        1,
        "Successful restore must keep the historical manager role revoked",
    )
    assert_equal(
        scalar(connection, """
            SELECT COUNT(*) FROM user_roles
            WHERE user_id = 2 AND role_id = 7 AND scope_type = 'team'
              AND scope_id = 101 AND created_at = 902 AND revoked_at IS NULL
        """),
        1,
        "Successful restore must create one new manager role grant",
    )
    assert_equal(
        scalar(connection, """
            SELECT COUNT(*) FROM audit_logs
            WHERE action = 'team.restored' AND target_id = 101
        """),
        1,
        "Successful restore must append one team restore audit",
    )

    # A stale replay must change no membership, role or audit rows. The first
    # UPDATE changes zero rows, and every following statement is guarded by
    # changes() = 1.
    connection.execute("BEGIN")
    execute_team_restore_batch(connection, 1, 101, 2, 3, 903)
    connection.commit()
    assert_equal(
        scalar(connection, "SELECT status FROM team_members WHERE team_id = 101 AND user_id = 3"),
        "inactive",
        "Stale restore must not rejoin a different historical member",
    )
    assert_equal(
        scalar(connection, """
            SELECT COUNT(*) FROM user_roles
            WHERE scope_type = 'team' AND scope_id = 101 AND revoked_at IS NULL
        """),
        1,
        "Stale restore must not create another active team role",
    )
    assert_equal(
        scalar(connection, """
            SELECT COUNT(*) FROM audit_logs
            WHERE action = 'team.restored' AND target_id = 101
        """),
        1,
        "Stale restore must not append another team restore audit",
    )



def test_delegation_overlap_guard(connection: sqlite3.Connection) -> None:
    """验证同一代理权限窗口不能因不同委派人而产生歧义来源。"""
    seed_team(connection, 102, "delegation-overlap")
    for user_id in (2, 3, 4):
        seed_membership(connection, "team_members", 102, user_id)
    seed_role(connection, 2, 7, "team", 102)
    seed_role(connection, 4, 7, "team", 102)

    permission_id = scalar(
        connection,
        "SELECT id FROM permissions WHERE permission_key = 'task:manage'",
    )
    if permission_id is None:
        raise AssertionError("Missing task:manage permission for delegation overlap test")

    connection.execute(
        """
        INSERT INTO permission_delegations (
            delegator_id, delegatee_id, scope_type, scope_id, permission_id,
            starts_at, expires_at, created_by, created_at
        )
        VALUES (2, 3, 'team', 102, ?, 200, 500, 2, 150)
        """,
        (permission_id,),
    )

    # 即使由另一位管理者委派给同一代理人，只要权限、Scope 和时间窗口重叠也必须拒绝。
    must_fail(
        connection,
        """
        INSERT INTO permission_delegations (
            delegator_id, delegatee_id, scope_type, scope_id, permission_id,
            starts_at, expires_at, created_by, created_at
        )
        VALUES (4, 3, 'team', 102, ?, 400, 600, 4, 150)
        """,
        (permission_id,),
    )
    assert_equal(
        scalar(
            connection,
            """
            SELECT COUNT(*) FROM permission_delegations
            WHERE delegatee_id = 3 AND scope_type = 'team' AND scope_id = 102
              AND permission_id = ? AND revoked_at IS NULL
            """,
            (permission_id,),
        ),
        1,
        "Overlapping delegation from another manager must not create a second source",
    )

    # 时间区间采用 [starts_at, expires_at)：前一授权到期的同一时刻允许新授权开始。
    connection.execute(
        """
        INSERT INTO permission_delegations (
            delegator_id, delegatee_id, scope_type, scope_id, permission_id,
            starts_at, expires_at, created_by, created_at
        )
        VALUES (4, 3, 'team', 102, ?, 500, 600, 4, 150)
        """,
        (permission_id,),
    )
    assert_equal(
        scalar(
            connection,
            """
            SELECT COUNT(*) FROM permission_delegations
            WHERE delegatee_id = 3 AND scope_type = 'team' AND scope_id = 102
              AND permission_id = ? AND revoked_at IS NULL
            """,
            (permission_id,),
        ),
        2,
        "Adjacent non-overlapping delegation windows must remain valid",
    )


def main() -> None:
    connection = sqlite3.connect(":memory:")
    connection.execute("PRAGMA foreign_keys = ON")
    connection.row_factory = sqlite3.Row
    apply_migrations(connection)
    delegation_ids = seed_fixture(connection)
    connection.commit()
    test_project_archive_restore(connection, delegation_ids)
    connection.commit()
    test_team_archive_restore(connection, delegation_ids)
    test_team_restore_batch_guards(connection)
    test_delegation_overlap_guard(connection)
    connection.commit()
    connection.close()
    print("Organization resource lifecycle migration tests: PASS")


if __name__ == "__main__":
    main()
