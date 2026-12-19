use topcoat::context::Cx;
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use teamwork_identity_application::role_management::{
    RoleManagementRepository, RoleManagementRepositoryError,
};
use teamwork_identity_domain::authorization::ResourceScope;

/// 使用 D1 原子授予/撤销团队和项目角色，并同步写入审计记录。
pub struct D1RoleManagementRepository<'a> {
    cx: &'a Cx,
}

impl<'a> D1RoleManagementRepository<'a> {
    /// 使用当前 Worker 请求上下文创建角色管理仓储。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }
}

fn role_definition(
    role_key: &str,
    scope: ResourceScope,
) -> Result<(i64, &'static str, String), RoleManagementRepositoryError> {
    let (role_id, scope_type, scope_id) = match (role_key, scope) {
        ("team_member", ResourceScope::Team(id)) => (4, "team", id),
        ("team_leader", ResourceScope::Team(id)) => (3, "team", id),
        ("team_manager", ResourceScope::Team(id)) => (7, "team", id),
        ("team_supervisor", ResourceScope::Team(id)) => (8, "team", id),
        ("project_member", ResourceScope::Project(id)) => (6, "project", id),
        ("project_leader", ResourceScope::Project(id)) => (5, "project", id),
        _ => return Err(RoleManagementRepositoryError::Conflict),
    };
    if scope_id <= 0 {
        return Err(RoleManagementRepositoryError::Conflict);
    }
    Ok((role_id, scope_type, scope_id.to_string()))
}

fn grant_guard(role_key: &str) -> Result<&'static str, RoleManagementRepositoryError> {
    match role_key {
        "team_member" => Ok(
            "AND (EXISTS (SELECT 1 FROM user_roles admin_ur JOIN roles admin_r ON admin_r.id = admin_ur.role_id WHERE admin_ur.user_id = ? AND admin_ur.scope_type = 'global' AND admin_ur.scope_id IS NULL AND admin_ur.revoked_at IS NULL AND admin_r.role_key = 'system_admin') OR EXISTS (SELECT 1 FROM user_roles leader_ur JOIN roles leader_r ON leader_r.id = leader_ur.role_id JOIN role_permissions rp ON rp.role_id = leader_r.id JOIN permissions p ON p.id = rp.permission_id JOIN team_members tm ON tm.team_id = leader_ur.scope_id AND tm.user_id = leader_ur.user_id AND tm.status = 'active' JOIN teams t ON t.id = leader_ur.scope_id AND t.status = 'active' WHERE leader_ur.user_id = ? AND leader_ur.scope_type = 'team' AND leader_ur.scope_id = ? AND leader_ur.revoked_at IS NULL AND leader_r.role_key = 'team_leader' AND p.permission_key = 'role:assign:team_member' AND EXISTS (SELECT 1 FROM users target_user WHERE target_user.id = ? AND target_user.manager_id = ? AND target_user.status = 'active')))",
        ),
        "project_member" => Ok(
            "AND (EXISTS (SELECT 1 FROM user_roles admin_ur JOIN roles admin_r ON admin_r.id = admin_ur.role_id WHERE admin_ur.user_id = ? AND admin_ur.scope_type = 'global' AND admin_ur.scope_id IS NULL AND admin_ur.revoked_at IS NULL AND admin_r.role_key = 'system_admin') OR EXISTS (SELECT 1 FROM user_roles leader_ur JOIN roles leader_r ON leader_r.id = leader_ur.role_id JOIN role_permissions rp ON rp.role_id = leader_r.id JOIN permissions p ON p.id = rp.permission_id JOIN project_members pm ON pm.project_id = leader_ur.scope_id AND pm.user_id = leader_ur.user_id AND pm.status = 'active' JOIN projects pr ON pr.id = leader_ur.scope_id AND pr.status = 'active' WHERE leader_ur.user_id = ? AND leader_ur.scope_type = 'project' AND leader_ur.scope_id = ? AND leader_ur.revoked_at IS NULL AND leader_r.role_key = 'project_leader' AND p.permission_key = 'project:manage_members'))",
        ),
        "team_leader" => Ok(
            "AND (EXISTS (SELECT 1 FROM user_roles admin_ur JOIN roles admin_r ON admin_r.id = admin_ur.role_id WHERE admin_ur.user_id = ? AND admin_ur.scope_type = 'global' AND admin_ur.scope_id IS NULL AND admin_ur.revoked_at IS NULL AND admin_r.role_key = 'system_admin') OR EXISTS (SELECT 1 FROM user_roles supervisor_ur JOIN roles supervisor_r ON supervisor_r.id = supervisor_ur.role_id JOIN role_permissions rp ON rp.role_id = supervisor_r.id JOIN permissions p ON p.id = rp.permission_id JOIN team_members tm ON tm.team_id = supervisor_ur.scope_id AND tm.user_id = supervisor_ur.user_id AND tm.status = 'active' JOIN teams t ON t.id = supervisor_ur.scope_id AND t.status = 'active' WHERE supervisor_ur.user_id = ? AND supervisor_ur.scope_type = 'team' AND supervisor_ur.scope_id = ? AND supervisor_ur.revoked_at IS NULL AND supervisor_r.role_key = 'team_supervisor' AND p.permission_key = 'role:assign:team_leader' AND EXISTS (SELECT 1 FROM users target_user WHERE target_user.id = ? AND target_user.manager_id = ? AND target_user.status = 'active')))",
        ),
        "team_supervisor" => Ok(
            "AND (EXISTS (SELECT 1 FROM user_roles admin_ur JOIN roles admin_r ON admin_r.id = admin_ur.role_id WHERE admin_ur.user_id = ? AND admin_ur.scope_type = 'global' AND admin_ur.scope_id IS NULL AND admin_ur.revoked_at IS NULL AND admin_r.role_key = 'system_admin') OR EXISTS (SELECT 1 FROM user_roles manager_ur JOIN roles manager_r ON manager_r.id = manager_ur.role_id JOIN role_permissions rp ON rp.role_id = manager_r.id JOIN permissions p ON p.id = rp.permission_id JOIN team_members tm ON tm.team_id = manager_ur.scope_id AND tm.user_id = manager_ur.user_id AND tm.status = 'active' JOIN teams t ON t.id = manager_ur.scope_id AND t.status = 'active' WHERE manager_ur.user_id = ? AND manager_ur.scope_type = 'team' AND manager_ur.scope_id = ? AND manager_ur.revoked_at IS NULL AND manager_r.role_key = 'team_manager' AND p.permission_key = 'role:assign:team_supervisor' AND EXISTS (SELECT 1 FROM users target_user WHERE target_user.id = ? AND target_user.manager_id = ? AND target_user.status = 'active')))",
        ),
        "team_manager" | "project_leader" => Ok(
            "AND EXISTS (SELECT 1 FROM user_roles admin_ur JOIN roles admin_r ON admin_r.id = admin_ur.role_id WHERE admin_ur.user_id = ? AND admin_ur.scope_type = 'global' AND admin_ur.scope_id IS NULL AND admin_ur.revoked_at IS NULL AND admin_r.role_key = 'system_admin')",
        ),
        _ => Err(RoleManagementRepositoryError::Conflict),
    }
}

impl RoleManagementRepository for D1RoleManagementRepository<'_> {
    async fn grant_role_atomic(
        &mut self,
        actor_id: i64,
        target_user_id: i64,
        role_key: &str,
        scope: ResourceScope,
        now: i64,
    ) -> Result<(), RoleManagementRepositoryError> {
        let (role_id, scope_type, scope_id_value) = role_definition(role_key, scope)?;
        let guard = grant_guard(role_key)?;
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| RoleManagementRepositoryError::Unavailable)?,
        );
        let target_value = target_user_id.to_string();
        let role_value = role_id.to_string();
        let scope_id = D1Type::Text(scope_id_value.as_str());
        let scope_type = D1Type::Text(scope_type);
        let target = D1Type::Text(target_value.as_str());
        let role = D1Type::Text(role_value.as_str());
        let actor_value = actor_id.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let now_value = now.to_string();
        let now = D1Type::Text(now_value.as_str());

        let mut sql = String::from(
            "INSERT OR IGNORE INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) SELECT ?, ?, ?, ?, ?, ? WHERE EXISTS (SELECT 1 FROM users WHERE id = ? AND status = 'active') AND EXISTS (SELECT 1 FROM users WHERE id = ? AND status = 'active') ",
        );
        sql.push_str(guard);
        let mut statement = db.prepare(&sql);
        statement = match role_key {
            "team_member" | "team_leader" | "team_supervisor" => statement
                .bind_refs([
                    &target,
                    &role,
                    &scope_type,
                    &scope_id,
                    &actor,
                    &now,
                    &actor,
                    &target,
                    &actor,
                    &actor,
                    &scope_id,
                    &target,
                    &actor,
                ])
                .map_err(|_| RoleManagementRepositoryError::Unavailable)?,
            "project_member" => statement
                .bind_refs([
                    &target,
                    &role,
                    &scope_type,
                    &scope_id,
                    &actor,
                    &now,
                    &actor,
                    &target,
                    &actor,
                    &actor,
                    &scope_id,
                ])
                .map_err(|_| RoleManagementRepositoryError::Unavailable)?,
            "team_manager" | "project_leader" => statement
                .bind_refs([
                    &target,
                    &role,
                    &scope_type,
                    &scope_id,
                    &actor,
                    &now,
                    &actor,
                    &target,
                    &actor,
                ])
                .map_err(|_| RoleManagementRepositoryError::Unavailable)?,
            _ => return Err(RoleManagementRepositoryError::Conflict),
        };
        let role_key_param = D1Type::Text(role_key);
        let audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'role.granted', 'user', ?, '授予角色', json_object('role_key', ?, 'scope_type', ?, 'scope_id', ?), ? WHERE changes() = 1",
            )
            .bind_refs([&actor, &target, &role_key_param, &scope_type, &scope_id, &now])
            .map_err(|_| RoleManagementRepositoryError::Unavailable)?;
        let results = db
            .batch(vec![statement, audit])
            .into_send()
            .await
            .map_err(|_| RoleManagementRepositoryError::Unavailable)?;
        if results.len() != 2 || results.iter().any(|result| !result.success()) {
            return Err(RoleManagementRepositoryError::Unavailable);
        }
        for result in &results {
            let changed = result
                .meta()
                .map_err(|_| RoleManagementRepositoryError::Unavailable)?
                .and_then(|meta| meta.changes)
                .unwrap_or_default();
            if changed != 1 {
                return Err(RoleManagementRepositoryError::Conflict);
            }
        }
        Ok(())
    }

    async fn revoke_role_atomic(
        &mut self,
        actor_id: i64,
        target_user_id: i64,
        role_key: &str,
        scope: ResourceScope,
        now: i64,
    ) -> Result<(), RoleManagementRepositoryError> {
        let (role_id, scope_type, scope_id_value) = role_definition(role_key, scope)?;
        let guard = grant_guard(role_key)?;
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| RoleManagementRepositoryError::Unavailable)?,
        );
        let target_value = target_user_id.to_string();
        let role_value = role_id.to_string();
        let scope_id = D1Type::Text(scope_id_value.as_str());
        let scope_type = D1Type::Text(scope_type);
        let target = D1Type::Text(target_value.as_str());
        let role = D1Type::Text(role_value.as_str());
        let actor_value = actor_id.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let now_value = now.to_string();
        let now = D1Type::Text(now_value.as_str());

        let mut sql = String::from(
            "UPDATE user_roles SET revoked_at = ?, revoked_by = ? WHERE user_id = ? AND role_id = ? AND scope_type = ? AND scope_id = ? AND revoked_at IS NULL AND EXISTS (SELECT 1 FROM users WHERE id = ? AND status = 'active') ",
        );
        sql.push_str(guard);
        let mut statement = db.prepare(&sql);
        statement = match role_key {
            "team_member" | "team_leader" | "team_supervisor" => statement
                .bind_refs([
                    &now,
                    &actor,
                    &target,
                    &role,
                    &scope_type,
                    &scope_id,
                    &actor,
                    &actor,
                    &actor,
                    &scope_id,
                    &target,
                    &actor,
                ])
                .map_err(|_| RoleManagementRepositoryError::Unavailable)?,
            "project_member" => statement
                .bind_refs([
                    &now,
                    &actor,
                    &target,
                    &role,
                    &scope_type,
                    &scope_id,
                    &actor,
                    &actor,
                    &actor,
                    &scope_id,
                ])
                .map_err(|_| RoleManagementRepositoryError::Unavailable)?,
            "team_manager" | "project_leader" => statement
                .bind_refs([
                    &now,
                    &actor,
                    &target,
                    &role,
                    &scope_type,
                    &scope_id,
                    &actor,
                    &actor,
                ])
                .map_err(|_| RoleManagementRepositoryError::Unavailable)?,
            _ => return Err(RoleManagementRepositoryError::Conflict),
        };
        let role_key_param = D1Type::Text(role_key);
        let audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'role.revoked', 'user', ?, '撤销角色', json_object('role_key', ?, 'scope_type', ?, 'scope_id', ?), ? WHERE changes() = 1",
            )
            .bind_refs([&actor, &target, &role_key_param, &scope_type, &scope_id, &now])
            .map_err(|_| RoleManagementRepositoryError::Unavailable)?;
        let results = db
            .batch(vec![statement, audit])
            .into_send()
            .await
            .map_err(|_| RoleManagementRepositoryError::Unavailable)?;
        if results.len() != 2 || results.iter().any(|result| !result.success()) {
            return Err(RoleManagementRepositoryError::Unavailable);
        }
        for result in &results {
            let changed = result
                .meta()
                .map_err(|_| RoleManagementRepositoryError::Unavailable)?
                .and_then(|meta| meta.changes)
                .unwrap_or_default();
            if changed != 1 {
                return Err(RoleManagementRepositoryError::Conflict);
            }
        }
        Ok(())
    }
}
