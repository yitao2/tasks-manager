#!/usr/bin/env python3
"""Apply the organization resource repository fix inside a Rust-enabled GitHub runner."""
# Formatting and validation follow the repository's Worker-targeted Wasm Clippy gate.

from __future__ import annotations

from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "crates/task-worker/src/organization_resource_repository.rs"
APP_SOURCE = ROOT / "crates/identity-application/src/organization_resource_lifecycle.rs"


def replace_once(value: str, old: str, new: str, label: str) -> str:
    count = value.count(old)
    if count != 1:
        raise SystemExit(f"{label}: expected one source marker, found {count}")
    return value.replace(old, new, 1)


def patch_method(source: str, name: str, transform) -> str:
    marker = f"    async fn {name}("
    start = source.find(marker)
    if start < 0:
        raise SystemExit(f"Missing Rust repository method: {name}")
    end = source.find("\n    async fn ", start + len(marker))
    if end < 0:
        end = source.find("\n}", start + len(marker))
    if end < 0:
        raise SystemExit(f"Could not locate method boundary: {name}")
    method = source[start:end]
    patched = transform(method)
    if patched == method:
        raise SystemExit(f"Patch made no change to {name}")
    return source[:start] + patched + source[end:]


def add_changes_guard(method: str, result_count: int) -> str:
    marker = (
        f"        if results.len() != {result_count} "
        "|| results.iter().any(|result| !result.success()) {\n"
        "            return Err(OrganizationResourceRepositoryError::Unavailable);\n"
        "        }\n"
    )
    guard = (
        "        let changed = results[0]\n"
        "            .meta()\n"
        "            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?\n"
        "            .and_then(|meta| meta.changes)\n"
        "            .unwrap_or_default();\n"
        "        if changed != 1 {\n"
        "            return Err(OrganizationResourceRepositoryError::Conflict);\n"
        "        }\n"
    )
    return replace_once(method, marker, marker + guard, f"changes guard ({result_count})")


source = SOURCE.read_text(encoding="utf-8")

source = replace_once(
    source,
    """use teamwork_identity_application::organization_resource_lifecycle::{
    OrganizationResourceRepository, OrganizationResourceRepositoryError,
};""",
    """use teamwork_identity_application::organization_resource_lifecycle::{
    CreateProjectCommand, OrganizationResourceRepository, OrganizationResourceRepositoryError,
};""",
    "project creation command import",
)

for method_name, result_count in (
    ("update_team_atomic", 2),
    ("archive_team_atomic", 1),
    ("update_project_atomic", 2),
    ("archive_project_atomic", 1),
    ("restore_project_atomic", 2),
    ("restore_team_atomic", 5),
):
    source = patch_method(
        source,
        method_name,
        lambda method, count=result_count: add_changes_guard(method, count),
    )


def patch_team_restore(method: str) -> str:
    old_admin_suffix = "p.permission_key = 'system:admin'))\","
    new_admin_suffix = (
        "p.permission_key = 'system:admin')) "
        "AND EXISTS (SELECT 1 FROM users new_manager "
        "WHERE new_manager.id = ? AND new_manager.status = 'active') "
        "AND NOT EXISTS (SELECT 1 FROM team_members existing_member "
        "WHERE existing_member.team_id = teams.id "
        "AND existing_member.user_id = ? AND existing_member.status = 'active')\","
    )
    method = replace_once(
        method, old_admin_suffix, new_admin_suffix, "restore team manager preconditions"
    )
    method = replace_once(
        method,
        ".bind_refs([&now, &team, &version, &actor])",
        ".bind_refs([&now, &team, &version, &actor, &manager, &manager])",
        "restore team precondition bindings",
    )
    old_membership = (
        '''"INSERT INTO team_members (team_id, user_id, status, joined_at, joined_by) VALUES (?, ?, 'active', ?, ?)",'''
    )
    new_membership = (
        '''// 方案 A 恢复时只重建当前指定经理的成员关系；历史角色和代理保持永久撤销。
                "INSERT INTO team_members (team_id, user_id, status, joined_at, joined_by) SELECT ?, ?, 'active', ?, ? WHERE changes() = 1 ON CONFLICT(team_id, user_id) DO UPDATE SET status = 'active', joined_at = excluded.joined_at, joined_by = excluded.joined_by, left_at = NULL, left_by = NULL WHERE team_members.status = 'inactive'",'''
    )
    method = replace_once(method, old_membership, new_membership, "restore team membership UPSERT")
    old_role = (
        '"INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) '
        "VALUES (?, 7, 'team', ?, ?, ?)\","
    )
    new_role = (
        '"INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) '
        "SELECT ?, 7, 'team', ?, ?, ? WHERE changes() = 1 "
        "AND EXISTS (SELECT 1 FROM team_members WHERE team_id = ? AND user_id = ? AND status = 'active')\","
    )
    method = replace_once(method, old_role, new_role, "restore team role change guard")
    method = replace_once(
        method,
        ".bind_refs([&manager, &team, &actor, &now])",
        ".bind_refs([&manager, &team, &actor, &now, &team, &manager])",
        "restore team role bindings",
    )
    return method


source = patch_method(source, "restore_team_atomic", patch_team_restore)

def refactor_create_project(method: str) -> str:
    old_signature = """    async fn create_project_atomic(
        &mut self,
        actor_id: i64,
        team_id: i64,
        project_key: &str,
        name: &str,
        description: Option<&str>,
        initial_project_leader_id: Option<i64>,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError> {
"""
    new_signature = """    async fn create_project_atomic(
        &mut self,
        actor_id: i64,
        command: CreateProjectCommand<'_>,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError> {
        let CreateProjectCommand {
            team_id,
            project_key,
            name,
            description,
            initial_project_leader_id,
        } = command;
"""
    return replace_once(method, old_signature, new_signature, "create project command object")


source = patch_method(source, "create_project_atomic", refactor_create_project)

app_source = APP_SOURCE.read_text(encoding="utf-8")
old_trait = """    async fn create_project_atomic(
        &mut self,
        actor_id: i64,
        team_id: i64,
        project_key: &str,
        name: &str,
        description: Option<&str>,
        initial_project_leader_id: Option<i64>,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError>;
"""
new_trait = """    async fn create_project_atomic(
        &mut self,
        actor_id: i64,
        command: CreateProjectCommand<'_>,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError>;
"""
app_source = replace_once(app_source, old_trait, new_trait, "create project repository port signature")
old_call = """            .create_project_atomic(
                actor_id,
                command.team_id,
                command.project_key,
                command.name.trim(),
                normalize_description(command.description),
                command.initial_project_leader_id,
                now,
            )"""
new_call = """            .create_project_atomic(actor_id, command, now)"""
app_source = replace_once(app_source, old_call, new_call, "create project repository invocation")
APP_SOURCE.write_text(app_source, encoding="utf-8")

SOURCE.write_text(source, encoding="utf-8")
print("Applied guarded resource lifecycle fixes and command-based project repository API.")
