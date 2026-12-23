#!/usr/bin/env python3
"""Complete the command-based project repository port inside a Rust-enabled runner."""

from __future__ import annotations

from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
APP_SOURCE = ROOT / "crates/identity-application/src/organization_resource_lifecycle.rs"


def replace_once(value: str, old: str, new: str, label: str) -> str:
    count = value.count(old)
    if count != 1:
        raise SystemExit(f"{label}: expected one source marker, found {count}")
    return value.replace(old, new, 1)


def replace_or_already(value: str, old: str, new: str, label: str) -> str:
    if old in value:
        return replace_once(value, old, new, label)
    if new in value:
        return value
    raise SystemExit(f"{label}: source matches neither pre-patch nor post-patch form")


app_source = APP_SOURCE.read_text(encoding='utf-8')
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
app_source = replace_or_already(app_source, old_trait, new_trait, 'create project repository port signature')
old_call = """            .create_project_atomic(
                actor_id,
                command.team_id,
                command.project_key,
                command.name.trim(),
                normalize_description(command.description),
                command.initial_project_leader_id,
                now,
            )
"""
new_call = """            .create_project_atomic(actor_id, command, now)
"""
app_source = replace_or_already(app_source, old_call, new_call, 'create project repository invocation')
APP_SOURCE.write_text(app_source, encoding='utf-8')
print("Aligned the application port with the already-updated D1 repository command API.")
