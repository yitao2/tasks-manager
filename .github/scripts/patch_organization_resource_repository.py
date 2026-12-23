#!/usr/bin/env python3
"""Complete the command-based project repository port inside a Rust-enabled runner."""

from __future__ import annotations

from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
APP_SOURCE = ROOT / "crates/identity-application/src/organization_resource_lifecycle.rs"
REPOSITORY_SOURCE = ROOT / "crates/task-worker/src/organization_resource_repository.rs"
LIFECYCLE_TEST = ROOT / "crates/task-worker/scripts/test-organization-resource-lifecycle.py"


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

repository_source = REPOSITORY_SOURCE.read_text(encoding='utf-8')
old_team_archive = """        let update = db
            .prepare(
                "UPDATE teams SET status = 'archived', archived_by = ?, updated_at = ?, version = version + 1 WHERE id = ? AND status = 'active' AND version = ? AND EXISTS (SELECT 1 FROM users actor WHERE actor.id = ? AND actor.status = 'active' AND EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = actor.id AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND p.permission_key = 'system:admin'))",
            )
            .bind_refs([&actor, &now, &team, &version, &actor])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let results = db
            .batch(vec![update])
            .into_send()
            .await
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        if results.len() != 1 || results.iter().any(|result| !result.success()) {
            return Err(OrganizationResourceRepositoryError::Unavailable);
        }
        let changed = results[0]
            .meta()
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        if changed != 1 {
            return Err(OrganizationResourceRepositoryError::Conflict);
        }
"""
new_team_archive = """        // D1 meta.changes 包含触发器级联写入；RETURNING 仅验证团队本身是否更新。
        let archived_id = db
            .prepare(
                "UPDATE teams SET status = 'archived', archived_by = ?, updated_at = ?, version = version + 1 WHERE id = ? AND status = 'active' AND version = ? AND EXISTS (SELECT 1 FROM users actor WHERE actor.id = ? AND actor.status = 'active' AND EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = actor.id AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND p.permission_key = 'system:admin')) RETURNING id",
            )
            .bind_refs([&actor, &now, &team, &version, &actor])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?
            .first::<i64>(Some("id"))
            .into_send()
            .await
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        if archived_id != Some(team_id) {
            return Err(OrganizationResourceRepositoryError::Conflict);
        }
"""
repository_source = replace_or_already(
    repository_source,
    old_team_archive,
    new_team_archive,
    'team archive direct-row verification',
)
old_project_archive = """        let archive = db
            .prepare(
                "UPDATE projects SET status = 'archived', archived_by = ?, updated_at = ?, version = version + 1 WHERE id = ? AND status = 'active' AND version = ? AND EXISTS (SELECT 1 FROM teams t WHERE t.id = projects.team_id AND t.status = 'active') AND EXISTS (SELECT 1 FROM users actor WHERE actor.id = ? AND actor.status = 'active' AND (EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = actor.id AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND p.permission_key = 'system:admin') OR EXISTS (SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id = ur.role_id JOIN permissions p ON p.id = rp.permission_id JOIN project_members pm ON pm.project_id = projects.id AND pm.user_id = actor.id AND pm.status = 'active' JOIN team_members tm ON tm.team_id = projects.team_id AND tm.user_id = actor.id AND tm.status = 'active' WHERE ur.user_id = actor.id AND ur.scope_type = 'project' AND ur.scope_id = projects.id AND ur.revoked_at IS NULL AND p.permission_key = 'project:manage') OR EXISTS (SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id = ur.role_id JOIN permissions p ON p.id = rp.permission_id JOIN team_members tm ON tm.team_id = projects.team_id AND tm.user_id = actor.id AND tm.status = 'active' WHERE ur.user_id = actor.id AND ur.scope_type = 'team' AND ur.scope_id = projects.team_id AND ur.revoked_at IS NULL AND p.permission_key = 'team:manage')))",
            )
            .bind_refs([&actor, &now, &project, &version, &actor])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let results = db
            .batch(vec![archive])
            .into_send()
            .await
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        if results.len() != 1 || results.iter().any(|result| !result.success()) {
            return Err(OrganizationResourceRepositoryError::Unavailable);
        }
        let changed = results[0]
            .meta()
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        if changed != 1 {
            return Err(OrganizationResourceRepositoryError::Conflict);
        }
"""
new_project_archive = """        // D1 meta.changes 包含触发器级联写入；RETURNING 仅验证项目本身是否更新。
        let archived_id = db
            .prepare(
                "UPDATE projects SET status = 'archived', archived_by = ?, updated_at = ?, version = version + 1 WHERE id = ? AND status = 'active' AND version = ? AND EXISTS (SELECT 1 FROM teams t WHERE t.id = projects.team_id AND t.status = 'active') AND EXISTS (SELECT 1 FROM users actor WHERE actor.id = ? AND actor.status = 'active' AND (EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = actor.id AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND p.permission_key = 'system:admin') OR EXISTS (SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id = ur.role_id JOIN permissions p ON p.id = rp.permission_id JOIN project_members pm ON pm.project_id = projects.id AND pm.user_id = actor.id AND pm.status = 'active' JOIN team_members tm ON tm.team_id = projects.team_id AND tm.user_id = actor.id AND tm.status = 'active' WHERE ur.user_id = actor.id AND ur.scope_type = 'project' AND ur.scope_id = projects.id AND ur.revoked_at IS NULL AND p.permission_key = 'project:manage') OR EXISTS (SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id = ur.role_id JOIN permissions p ON p.id = rp.permission_id JOIN team_members tm ON tm.team_id = projects.team_id AND tm.user_id = actor.id AND tm.status = 'active' WHERE ur.user_id = actor.id AND ur.scope_type = 'team' AND ur.scope_id = projects.team_id AND ur.revoked_at IS NULL AND p.permission_key = 'team:manage'))) RETURNING id",
            )
            .bind_refs([&actor, &now, &project, &version, &actor])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?
            .first::<i64>(Some("id"))
            .into_send()
            .await
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        if archived_id != Some(project_id) {
            return Err(OrganizationResourceRepositoryError::Conflict);
        }
"""
repository_source = replace_or_already(
    repository_source,
    old_project_archive,
    new_project_archive,
    'project archive direct-row verification',
)
lifecycle_test = LIFECYCLE_TEST.read_text(encoding='utf-8')
old_migration_count = """    if len(migration_files) != 14:
        raise AssertionError(f"Expected 14 D1 migration files, found {len(migration_files)}")
"""
new_migration_count = """    if len(migration_files) != 15:
        raise AssertionError(f"Expected 15 D1 migration files, found {len(migration_files)}")
"""
lifecycle_test = replace_or_already(
    lifecycle_test,
    old_migration_count,
    new_migration_count,
    'organization lifecycle migration count',
)
LIFECYCLE_TEST.write_text(lifecycle_test, encoding='utf-8')
REPOSITORY_SOURCE.write_text(repository_source, encoding='utf-8')
APP_SOURCE.write_text(app_source, encoding='utf-8')

# Keep the static page copy aligned with the implemented read-state API.
UI_SOURCE = ROOT / "crates/task-worker/src/ui.rs"
ui_source = UI_SOURCE.read_text(encoding="utf-8")
ui_source = replace_or_already(
    ui_source,
    "当前提供只读通知列表；已读操作将在写请求安全校验接入后开放。",
    "当前支持查看通知记录、未读数量，以及逐条或全部标记为已读。",
    "notification center page copy",
)
ui_source = replace_or_already(
    ui_source,
    "查看未读数量与通知记录；已读操作将在写请求安全校验接入后开放。",
    "查看未读数量与通知记录；支持逐条或全部标记为已读。",
    "notification page description copy",
)
UI_SOURCE.write_text(ui_source, encoding="utf-8")

print("Patched archive row guards, lifecycle regression, and notification copy.")
