//! 团队与项目资源生命周期 D1 原子仓储。

use serde::Deserialize;
use topcoat::context::Cx;
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use teamwork_identity_application::organization_resource_lifecycle::{
    CreateProjectCommand, OrganizationResourceRepository, OrganizationResourceRepositoryError,
};

/// 当前团队或项目资源版本快照。
#[derive(Deserialize)]
struct ResourceVersionRow {
    version: i64,
    status: String,
}

/// D1 团队/项目资源生命周期仓储。
pub struct D1OrganizationResourceRepository<'a> {
    cx: &'a Cx,
}

impl<'a> D1OrganizationResourceRepository<'a> {
    /// 使用当前 Worker 请求上下文构造资源生命周期仓储。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }

    async fn verify_team_state(
        &self,
        team_id: i64,
        expected_version: i64,
        expected_status: &str,
    ) -> Result<(), OrganizationResourceRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?,
        );
        let id_value = team_id.to_string();
        let id = D1Type::Text(id_value.as_str());
        let row = db
            .prepare("SELECT version, status FROM teams WHERE id = ? LIMIT 1")
            .bind_refs([&id])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?
            .first::<ResourceVersionRow>(None)
            .into_send()
            .await
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?
            .ok_or(OrganizationResourceRepositoryError::NotFound)?;
        if row.version == expected_version && row.status == expected_status {
            Ok(())
        } else {
            Err(OrganizationResourceRepositoryError::Conflict)
        }
    }

    async fn verify_project_state(
        &self,
        project_id: i64,
        expected_version: i64,
        expected_status: &str,
    ) -> Result<(), OrganizationResourceRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?,
        );
        let id_value = project_id.to_string();
        let id = D1Type::Text(id_value.as_str());
        let row = db
            .prepare("SELECT version, status FROM projects WHERE id = ? LIMIT 1")
            .bind_refs([&id])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?
            .first::<ResourceVersionRow>(None)
            .into_send()
            .await
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?
            .ok_or(OrganizationResourceRepositoryError::NotFound)?;
        if row.version == expected_version && row.status == expected_status {
            Ok(())
        } else {
            Err(OrganizationResourceRepositoryError::Conflict)
        }
    }
}

fn optional_text(value: Option<&str>) -> D1Type<'_> {
    match value {
        Some(value) => D1Type::Text(value),
        None => D1Type::Null,
    }
}

impl OrganizationResourceRepository for D1OrganizationResourceRepository<'_> {
    async fn load_project_team_id(
        &self,
        actor_id: i64,
        project_id: i64,
    ) -> Result<i64, OrganizationResourceRepositoryError> {
        #[derive(Deserialize)]
        struct ProjectTeamRow {
            team_id: i64,
        }

        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let project_value = project_id.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let project = D1Type::Text(project_value.as_str());
        let row = db
            .prepare(
                "SELECT p.team_id FROM projects p JOIN teams t ON t.id = p.team_id AND t.status = 'active' WHERE p.id = ? AND EXISTS (SELECT 1 FROM users actor WHERE actor.id = ? AND actor.status = 'active' AND (EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions permission ON permission.id = rp.permission_id WHERE ur.user_id = actor.id AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND permission.permission_key = 'system:admin') OR EXISTS (SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id = ur.role_id JOIN permissions permission ON permission.id = rp.permission_id JOIN team_members tm ON tm.team_id = p.team_id AND tm.user_id = actor.id AND tm.status = 'active' WHERE ur.user_id = actor.id AND ur.scope_type = 'team' AND ur.scope_id = p.team_id AND ur.revoked_at IS NULL AND permission.permission_key = 'team:manage') OR (p.status = 'active' AND EXISTS (SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id = ur.role_id JOIN permissions permission ON permission.id = rp.permission_id JOIN project_members pm ON pm.project_id = p.id AND pm.user_id = actor.id AND pm.status = 'active' JOIN team_members tm ON tm.team_id = p.team_id AND tm.user_id = actor.id AND tm.status = 'active' WHERE ur.user_id = actor.id AND ur.scope_type = 'project' AND ur.scope_id = p.id AND ur.revoked_at IS NULL AND permission.permission_key = 'project:manage')))) LIMIT 1",
            )
            .bind_refs([&project, &actor])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?
            .first::<ProjectTeamRow>(None)
            .into_send()
            .await
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?
            .ok_or(OrganizationResourceRepositoryError::NotFound)?;
        Ok(row.team_id)
    }

    async fn create_team_atomic(
        &mut self,
        actor_id: i64,
        team_key: &str,
        name: &str,
        description: Option<&str>,
        initial_manager_id: i64,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let manager_value = initial_manager_id.to_string();
        let now_value = now.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let manager = D1Type::Text(manager_value.as_str());
        let now = D1Type::Text(now_value.as_str());
        let key = D1Type::Text(team_key);
        let name = D1Type::Text(name);
        let description = optional_text(description);

        let create_team = db
            .prepare(
                "INSERT INTO teams (team_key, name, description, status, created_by, created_at, updated_at, version, archived_by) SELECT ?, ?, ?, 'active', ?, ?, ?, 1, NULL WHERE EXISTS (SELECT 1 FROM users actor WHERE actor.id = ? AND actor.status = 'active' AND EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = actor.id AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND p.permission_key = 'system:admin'))",
            )
            .bind_refs([&key, &name, &description, &actor, &now, &now, &actor])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;

        // 若团队 INSERT 未命中，team_id 子查询将返回 NULL 并触发 NOT NULL 约束，
        // 整个 Batch 会回滚，不会出现“创建成功但没有初始经理”的空壳团队。
        let add_manager = db
            .prepare(
                "INSERT INTO team_members (team_id, user_id, status, joined_at, joined_by) VALUES ((SELECT id FROM teams WHERE team_key = ? AND created_by = ? AND created_at = ?), ?, 'active', ?, ?)",
            )
            .bind_refs([&key, &actor, &now, &manager, &now, &actor])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let grant_manager = db
            .prepare(
                "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) VALUES (?, 7, 'team', (SELECT id FROM teams WHERE team_key = ? AND created_by = ? AND created_at = ?), ?, ?)",
            )
            .bind_refs([&manager, &key, &actor, &now, &actor, &now])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let role_audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'role.granted', 'user', ?, '授予团队经理角色', json_object('role_key', 'team_manager', 'scope_type', 'team', 'scope_id', (SELECT id FROM teams WHERE team_key = ? AND created_by = ? AND created_at = ?)), ? WHERE changes() = 1",
            )
            .bind_refs([&actor, &manager, &key, &actor, &now, &now])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let team_audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'team.created', 'team', id, '创建团队', json_object('team_key', team_key, 'initial_manager_id', ?), ? FROM teams WHERE team_key = ? AND created_by = ? AND created_at = ? AND changes() = 1",
            )
            .bind_refs([&actor, &manager, &now, &key, &actor, &now])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;

        let results = db
            .batch(vec![
                create_team,
                add_manager,
                grant_manager,
                role_audit,
                team_audit,
            ])
            .into_send()
            .await
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        if results.len() != 5 || results.iter().any(|result| !result.success()) {
            return Err(OrganizationResourceRepositoryError::Unavailable);
        }
        let inserted = results[0]
            .meta()
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        if inserted != 1 {
            return Err(OrganizationResourceRepositoryError::Forbidden);
        }
        Ok(())
    }

    async fn update_team_atomic(
        &mut self,
        actor_id: i64,
        team_id: i64,
        expected_version: i64,
        name: &str,
        description: Option<&str>,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let team_value = team_id.to_string();
        let version_value = expected_version.to_string();
        let now_value = now.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let team = D1Type::Text(team_value.as_str());
        let version = D1Type::Text(version_value.as_str());
        let now = D1Type::Text(now_value.as_str());
        let new_version_value = (expected_version + 1).to_string();
        let new_version = D1Type::Text(new_version_value.as_str());
        let name = D1Type::Text(name);
        let description = optional_text(description);
        let update = db
            .prepare(
                "UPDATE teams SET name = ?, description = ?, updated_at = ?, version = version + 1 WHERE id = ? AND status = 'active' AND version = ? AND EXISTS (SELECT 1 FROM users actor WHERE actor.id = ? AND actor.status = 'active' AND (EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = actor.id AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND p.permission_key = 'system:admin') OR EXISTS (SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id = ur.role_id JOIN permissions p ON p.id = rp.permission_id JOIN team_members tm ON tm.team_id = teams.id AND tm.user_id = actor.id AND tm.status = 'active' WHERE ur.user_id = actor.id AND ur.scope_type = 'team' AND ur.scope_id = teams.id AND ur.revoked_at IS NULL AND p.permission_key = 'team:manage')))",
            )
            .bind_refs([&name, &description, &now, &team, &version, &actor])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'team.updated', 'team', ?, '更新团队信息', json_object('previous_version', ?, 'new_version', ?), ? WHERE changes() = 1",
            )
            .bind_refs([
                &actor,
                &team,
                &version,
                &new_version,
                &now,
            ])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let results = db
            .batch(vec![update, audit])
            .into_send()
            .await
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        if results.len() != 2 || results.iter().any(|result| !result.success()) {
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
        self.verify_team_state(team_id, expected_version + 1, "active")
            .await
    }

    async fn archive_team_atomic(
        &mut self,
        actor_id: i64,
        team_id: i64,
        expected_version: i64,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let team_value = team_id.to_string();
        let version_value = expected_version.to_string();
        let now_value = now.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let team = D1Type::Text(team_value.as_str());
        let version = D1Type::Text(version_value.as_str());
        let now = D1Type::Text(now_value.as_str());
        let update = db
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
        self.verify_team_state(team_id, expected_version + 1, "archived")
            .await
    }

    async fn restore_team_atomic(
        &mut self,
        actor_id: i64,
        team_id: i64,
        expected_version: i64,
        new_manager_id: i64,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let team_value = team_id.to_string();
        let version_value = expected_version.to_string();
        let manager_value = new_manager_id.to_string();
        let now_value = now.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let team = D1Type::Text(team_value.as_str());
        let version = D1Type::Text(version_value.as_str());
        let manager = D1Type::Text(manager_value.as_str());
        let now = D1Type::Text(now_value.as_str());
        let new_version_value = (expected_version + 1).to_string();
        let new_version = D1Type::Text(new_version_value.as_str());
        let restore = db
            .prepare(
                "UPDATE teams SET status = 'active', archived_by = NULL, updated_at = ?, version = version + 1 WHERE id = ? AND status = 'archived' AND version = ? AND EXISTS (SELECT 1 FROM users actor WHERE actor.id = ? AND actor.status = 'active' AND EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = actor.id AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND p.permission_key = 'system:admin')) AND EXISTS (SELECT 1 FROM users new_manager WHERE new_manager.id = ? AND new_manager.status = 'active') AND NOT EXISTS (SELECT 1 FROM team_members existing_member WHERE existing_member.team_id = teams.id AND existing_member.user_id = ? AND existing_member.status = 'active')",
            )
            .bind_refs([&now, &team, &version, &actor, &manager, &manager])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let membership = db
            .prepare(
                // 方案 A 恢复时只重建当前指定经理的成员关系；历史角色和代理保持永久撤销。
                "INSERT INTO team_members (team_id, user_id, status, joined_at, joined_by) SELECT ?, ?, 'active', ?, ? WHERE changes() = 1 ON CONFLICT(team_id, user_id) DO UPDATE SET status = 'active', joined_at = excluded.joined_at, joined_by = excluded.joined_by, left_at = NULL, left_by = NULL WHERE team_members.status = 'inactive'",
            )
            .bind_refs([&team, &manager, &now, &actor])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let role = db
            .prepare(
                "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) SELECT ?, 7, 'team', ?, ?, ? WHERE changes() = 1 AND EXISTS (SELECT 1 FROM team_members WHERE team_id = ? AND user_id = ? AND status = 'active')",
            )
            .bind_refs([&manager, &team, &actor, &now, &team, &manager])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let role_audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'role.granted', 'user', ?, '重新指定团队经理', json_object('role_key', 'team_manager', 'scope_type', 'team', 'scope_id', ?), ? WHERE changes() = 1",
            )
            .bind_refs([&actor, &manager, &team, &now])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let team_audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'team.restored', 'team', ?, '恢复团队', json_object('new_manager_id', ?, 'previous_version', ?, 'new_version', ?), ? WHERE changes() = 1",
            )
            .bind_refs([
                &actor,
                &team,
                &manager,
                &version,
                &new_version,
                &now,
            ])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let results = db
            .batch(vec![restore, membership, role, role_audit, team_audit])
            .into_send()
            .await
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        if results.len() != 5 || results.iter().any(|result| !result.success()) {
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
        self.verify_team_state(team_id, expected_version + 1, "active")
            .await
    }

    async fn create_project_atomic(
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
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let team_value = team_id.to_string();
        let now_value = now.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let team = D1Type::Text(team_value.as_str());
        let now = D1Type::Text(now_value.as_str());
        let key = D1Type::Text(project_key);
        let name = D1Type::Text(name);
        let description = optional_text(description);
        let initial_leader_value = initial_project_leader_id.map(|value| value.to_string());
        let initial_leader_audit = initial_leader_value
            .as_deref()
            .map(D1Type::Text)
            .unwrap_or(D1Type::Null);
        let create = db
            .prepare(
                "INSERT INTO projects (team_id, project_key, name, description, status, created_by, created_at, updated_at, version, archived_by) SELECT ?, ?, ?, ?, 'active', ?, ?, ?, 1, NULL WHERE EXISTS (SELECT 1 FROM teams t WHERE t.id = ? AND t.status = 'active') AND EXISTS (SELECT 1 FROM users actor WHERE actor.id = ? AND actor.status = 'active' AND (EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = actor.id AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND p.permission_key = 'system:admin') OR EXISTS (SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id = ur.role_id JOIN permissions p ON p.id = rp.permission_id JOIN team_members tm ON tm.team_id = ? AND tm.user_id = actor.id AND tm.status = 'active' WHERE ur.user_id = actor.id AND ur.scope_type = 'team' AND ur.scope_id = ? AND ur.revoked_at IS NULL AND p.permission_key = 'team:manage')))",
            )
            .bind_refs([
                &team,
                &key,
                &name,
                &description,
                &actor,
                &now,
                &now,
                &team,
                &actor,
                &team,
                &team,
            ])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let mut statements = vec![create];
        if let Some(initial_leader) = initial_leader_value.as_deref() {
            let initial_leader = D1Type::Text(initial_leader);
            let add_member = db
                .prepare(
                    "INSERT INTO project_members (project_id, user_id, status, joined_at, joined_by) VALUES ((SELECT id FROM projects WHERE team_id = ? AND project_key = ? AND created_by = ? AND created_at = ?), ?, 'active', ?, ?)",
                )
                .bind_refs([
                    &team,
                    &key,
                    &actor,
                    &now,
                    &initial_leader,
                    &now,
                    &actor,
                ])
                .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
            let grant_role = db
                .prepare(
                    "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) VALUES (?, 5, 'project', (SELECT id FROM projects WHERE team_id = ? AND project_key = ? AND created_by = ? AND created_at = ?), ?, ?)",
                )
                .bind_refs([
                    &initial_leader,
                    &team,
                    &key,
                    &actor,
                    &now,
                    &actor,
                    &now,
                ])
                .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
            let role_audit = db
                .prepare(
                    "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'role.granted', 'user', ?, '授予项目负责人角色', json_object('role_key', 'project_leader', 'scope_type', 'project', 'scope_id', (SELECT id FROM projects WHERE team_id = ? AND project_key = ? AND created_by = ? AND created_at = ?)), ? WHERE changes() = 1",
                )
                .bind_refs([
                    &actor,
                    &initial_leader,
                    &team,
                    &key,
                    &actor,
                    &now,
                    &now,
                ])
                .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
            statements.push(add_member);
            statements.push(grant_role);
            statements.push(role_audit);
        }
        let audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'project.created', 'project', id, '创建项目', json_object('team_id', team_id, 'project_key', project_key, 'initial_project_leader_id', ?), ? FROM projects WHERE team_id = ? AND project_key = ? AND created_by = ? AND created_at = ?",
            )
            .bind_refs([
                &actor,
                &initial_leader_audit,
                &now,
                &team,
                &key,
                &actor,
                &now,
            ])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        statements.push(audit);
        let results = db
            .batch(statements)
            .into_send()
            .await
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        if results.iter().any(|result| !result.success()) {
            return Err(OrganizationResourceRepositoryError::Unavailable);
        }
        let inserted = results
            .first()
            .ok_or(OrganizationResourceRepositoryError::Unavailable)?
            .meta()
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        if inserted != 1 {
            return Err(OrganizationResourceRepositoryError::Forbidden);
        }
        Ok(())
    }

    async fn update_project_atomic(
        &mut self,
        actor_id: i64,
        project_id: i64,
        expected_version: i64,
        name: &str,
        description: Option<&str>,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let project_value = project_id.to_string();
        let version_value = expected_version.to_string();
        let now_value = now.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let project = D1Type::Text(project_value.as_str());
        let version = D1Type::Text(version_value.as_str());
        let now = D1Type::Text(now_value.as_str());
        let new_version_value = (expected_version + 1).to_string();
        let new_version = D1Type::Text(new_version_value.as_str());
        let name = D1Type::Text(name);
        let description = optional_text(description);
        let update = db
            .prepare(
                "UPDATE projects SET name = ?, description = ?, updated_at = ?, version = version + 1 WHERE id = ? AND status = 'active' AND version = ? AND EXISTS (SELECT 1 FROM teams t WHERE t.id = projects.team_id AND t.status = 'active') AND EXISTS (SELECT 1 FROM users actor WHERE actor.id = ? AND actor.status = 'active' AND (EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = actor.id AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND p.permission_key = 'system:admin') OR EXISTS (SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id = ur.role_id JOIN permissions p ON p.id = rp.permission_id JOIN project_members pm ON pm.project_id = projects.id AND pm.user_id = actor.id AND pm.status = 'active' JOIN team_members tm ON tm.team_id = projects.team_id AND tm.user_id = actor.id AND tm.status = 'active' WHERE ur.user_id = actor.id AND ur.scope_type = 'project' AND ur.scope_id = projects.id AND ur.revoked_at IS NULL AND p.permission_key = 'project:manage') OR EXISTS (SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id = ur.role_id JOIN permissions p ON p.id = rp.permission_id JOIN team_members tm ON tm.team_id = projects.team_id AND tm.user_id = actor.id AND tm.status = 'active' WHERE ur.user_id = actor.id AND ur.scope_type = 'team' AND ur.scope_id = projects.team_id AND ur.revoked_at IS NULL AND p.permission_key = 'team:manage')))",
            )
            .bind_refs([&name, &description, &now, &project, &version, &actor])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'project.updated', 'project', ?, '更新项目信息', json_object('previous_version', ?, 'new_version', ?), ? WHERE changes() = 1",
            )
            .bind_refs([
                &actor,
                &project,
                &version,
                &new_version,
                &now,
            ])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let results = db
            .batch(vec![update, audit])
            .into_send()
            .await
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        if results.len() != 2 || results.iter().any(|result| !result.success()) {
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
        self.verify_project_state(project_id, expected_version + 1, "active")
            .await
    }

    async fn archive_project_atomic(
        &mut self,
        actor_id: i64,
        project_id: i64,
        expected_version: i64,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let project_value = project_id.to_string();
        let version_value = expected_version.to_string();
        let now_value = now.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let project = D1Type::Text(project_value.as_str());
        let version = D1Type::Text(version_value.as_str());
        let now = D1Type::Text(now_value.as_str());
        let archive = db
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
        self.verify_project_state(project_id, expected_version + 1, "archived")
            .await
    }

    async fn restore_project_atomic(
        &mut self,
        actor_id: i64,
        project_id: i64,
        expected_version: i64,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let project_value = project_id.to_string();
        let version_value = expected_version.to_string();
        let now_value = now.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let project = D1Type::Text(project_value.as_str());
        let version = D1Type::Text(version_value.as_str());
        let now = D1Type::Text(now_value.as_str());
        let new_version_value = (expected_version + 1).to_string();
        let new_version = D1Type::Text(new_version_value.as_str());
        let restore = db
            .prepare(
                "UPDATE projects SET status = 'active', archived_by = NULL, updated_at = ?, version = version + 1 WHERE id = ? AND status = 'archived' AND version = ? AND EXISTS (SELECT 1 FROM teams t WHERE t.id = projects.team_id AND t.status = 'active') AND EXISTS (SELECT 1 FROM users actor WHERE actor.id = ? AND actor.status = 'active' AND (EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = actor.id AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND p.permission_key = 'system:admin') OR EXISTS (SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id = ur.role_id JOIN permissions p ON p.id = rp.permission_id JOIN team_members tm ON tm.team_id = projects.team_id AND tm.user_id = actor.id AND tm.status = 'active' WHERE ur.user_id = actor.id AND ur.scope_type = 'team' AND ur.scope_id = projects.team_id AND ur.revoked_at IS NULL AND p.permission_key = 'team:manage')))",
            )
            .bind_refs([&now, &project, &version, &actor])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'project.restored', 'project', ?, '恢复项目', json_object('previous_version', ?, 'new_version', ?), ? WHERE changes() = 1",
            )
            .bind_refs([
                &actor,
                &project,
                &version,
                &new_version,
                &now,
            ])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let results = db
            .batch(vec![restore, audit])
            .into_send()
            .await
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        if results.len() != 2 || results.iter().any(|result| !result.success()) {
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
        self.verify_project_state(project_id, expected_version + 1, "active")
            .await
    }
}
