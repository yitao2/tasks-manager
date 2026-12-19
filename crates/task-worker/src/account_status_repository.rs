use serde::Deserialize;
use topcoat::context::Cx;
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use teamwork_identity_application::account_status_management::{
    AccountStatusContext, AccountStatusRepository, AccountStatusRepositoryError,
};
use teamwork_identity_domain::{
    UserStatus,
    account_status::{
        AccountStatusAction, AccountStatusActor, AccountStatusChange, AccountStatusTarget,
    },
};

/// 将 D1 用户状态文本映射为领域状态。
fn parse_user_status(value: &str) -> Result<UserStatus, AccountStatusRepositoryError> {
    match value {
        "pending" => Ok(UserStatus::Pending),
        "active" => Ok(UserStatus::Active),
        "disabled" => Ok(UserStatus::Disabled),
        "archived" => Ok(UserStatus::Archived),
        _ => Err(AccountStatusRepositoryError::Unavailable),
    }
}

/// 将领域账号状态转换为 D1 存储值。
fn user_status_value(value: UserStatus) -> &'static str {
    match value {
        UserStatus::Pending => "pending",
        UserStatus::Active => "active",
        UserStatus::Disabled => "disabled",
        UserStatus::Archived => "archived",
    }
}

/// 使用 D1 实现账号禁用/启用及 Session 撤销的原子持久化。
pub struct D1AccountStatusRepository<'a> {
    cx: &'a Cx,
}

impl<'a> D1AccountStatusRepository<'a> {
    /// 使用当前 Worker 请求上下文创建账号状态仓储。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }
}

#[derive(Deserialize)]
struct AccountStatusRow {
    actor_id: i64,
    actor_status: String,
    actor_is_system_admin: i64,
    target_id: Option<i64>,
    target_status: Option<String>,
    target_auth_version: Option<i64>,
    target_is_system_admin: Option<i64>,
    target_force_password_reset: Option<i64>,
    active_system_admin_count: i64,
}

impl AccountStatusRepository for D1AccountStatusRepository<'_> {
    async fn load_context(
        &self,
        actor_id: i64,
        target_user_id: i64,
    ) -> Result<AccountStatusContext, AccountStatusRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| AccountStatusRepositoryError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let target_value = target_user_id.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let target = D1Type::Text(target_value.as_str());
        let row = db
            .prepare(
                "SELECT actor.id AS actor_id, actor.status AS actor_status, EXISTS(SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = actor.id AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND r.role_key = 'system_admin' AND p.permission_key = 'system:admin') AS actor_is_system_admin, target.id AS target_id, target.status AS target_status, target.auth_version AS target_auth_version, EXISTS(SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id WHERE ur.user_id = target.id AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND r.role_key = 'system_admin') AS target_is_system_admin, target.force_password_reset AS target_force_password_reset, (SELECT COUNT(DISTINCT active_user.id) FROM users active_user JOIN user_roles admin_role ON admin_role.user_id = active_user.id JOIN roles admin_role_definition ON admin_role_definition.id = admin_role.role_id WHERE active_user.status = 'active' AND admin_role.scope_type = 'global' AND admin_role.scope_id IS NULL AND admin_role.revoked_at IS NULL AND admin_role_definition.role_key = 'system_admin') AS active_system_admin_count FROM users actor LEFT JOIN users target ON target.id = ? WHERE actor.id = ? LIMIT 1",
            )
            .bind_refs([&target, &actor])
            .map_err(|_| AccountStatusRepositoryError::Unavailable)?
            .first::<AccountStatusRow>(None)
            .into_send()
            .await
            .map_err(|_| AccountStatusRepositoryError::Unavailable)?
            .ok_or(AccountStatusRepositoryError::Unavailable)?;

        let target_id = row
            .target_id
            .ok_or(AccountStatusRepositoryError::NotFound)?;
        let target_status = row
            .target_status
            .as_deref()
            .ok_or(AccountStatusRepositoryError::Unavailable)?;
        let target_auth_version = row
            .target_auth_version
            .ok_or(AccountStatusRepositoryError::Unavailable)?;
        let target_is_system_admin = row
            .target_is_system_admin
            .ok_or(AccountStatusRepositoryError::Unavailable)?;
        let force_password_reset = row
            .target_force_password_reset
            .ok_or(AccountStatusRepositoryError::Unavailable)?;
        let active_system_admin_count = u64::try_from(row.active_system_admin_count)
            .map_err(|_| AccountStatusRepositoryError::Unavailable)?;

        Ok(AccountStatusContext {
            actor: AccountStatusActor {
                user_id: row.actor_id,
                status: parse_user_status(&row.actor_status)?,
                is_system_admin: row.actor_is_system_admin != 0,
            },
            target: AccountStatusTarget {
                user_id: target_id,
                status: parse_user_status(target_status)?,
                auth_version: target_auth_version,
                is_system_admin: target_is_system_admin != 0,
                force_password_reset: force_password_reset != 0,
                active_system_admin_count,
            },
        })
    }

    async fn change_status_atomic(
        &mut self,
        change: AccountStatusChange,
        now: i64,
    ) -> Result<(), AccountStatusRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| AccountStatusRepositoryError::Unavailable)?,
        );
        let actor_value = change.actor_id.to_string();
        let target_value = change.target_user_id.to_string();
        let previous_version_value = change.previous_auth_version.to_string();
        let new_version_value = change.new_auth_version.to_string();
        let now_value = now.to_string();

        let actor = D1Type::Text(actor_value.as_str());
        let target = D1Type::Text(target_value.as_str());
        let previous_version = D1Type::Text(previous_version_value.as_str());
        let new_version = D1Type::Text(new_version_value.as_str());
        let now_value = D1Type::Text(now_value.as_str());
        let new_status = D1Type::Text(user_status_value(change.new_status));
        let previous_status = D1Type::Text(user_status_value(change.previous_status));
        let action = D1Type::Text(match change.action {
            AccountStatusAction::Disable => "account.disabled",
            AccountStatusAction::Enable => "account.enabled",
        });
        let summary = D1Type::Text(match change.action {
            AccountStatusAction::Disable => "禁用用户账号",
            AccountStatusAction::Enable => "启用用户账号",
        });

        // 状态更新时重新检查操作者权限和最后一个 active 系统管理员保护。
        let update = db
            .prepare(
                "UPDATE users SET status = ?, auth_version = ?, updated_at = ? WHERE id = ? AND status = ? AND auth_version = ? AND EXISTS (SELECT 1 FROM users actor WHERE actor.id = ? AND actor.status = 'active' AND EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = actor.id AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND r.role_key = 'system_admin' AND p.permission_key = 'system:admin')) AND NOT (? = 'disabled' AND ? = 'active' AND EXISTS (SELECT 1 FROM user_roles target_role JOIN roles target_role_definition ON target_role_definition.id = target_role.role_id WHERE target_role.user_id = users.id AND target_role.scope_type = 'global' AND target_role.scope_id IS NULL AND target_role.revoked_at IS NULL AND target_role_definition.role_key = 'system_admin') AND (SELECT COUNT(DISTINCT active_user.id) FROM users active_user JOIN user_roles admin_role ON admin_role.user_id = active_user.id JOIN roles admin_role_definition ON admin_role_definition.id = admin_role.role_id WHERE active_user.status = 'active' AND admin_role.scope_type = 'global' AND admin_role.scope_id IS NULL AND admin_role.revoked_at IS NULL AND admin_role_definition.role_key = 'system_admin') <= 1)",
            )
            .bind_refs([
                &new_status,
                &new_version,
                &now_value,
                &target,
                &previous_status,
                &previous_version,
                &actor,
                &new_status,
                &previous_status,
            ])
            .map_err(|_| AccountStatusRepositoryError::Unavailable)?;

        // 只有上一条条件更新真正成功时才写审计；Batch 失败会回滚用户状态。
        let audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, ?, 'user', ?, ?, json_object('previous_status', ?, 'new_status', ?, 'previous_auth_version', ?, 'new_auth_version', ?), ? WHERE changes() = 1",
            )
            .bind_refs([
                &actor,
                &action,
                &target,
                &summary,
                &previous_status,
                &new_status,
                &previous_version,
                &new_version,
                &now_value,
            ])
            .map_err(|_| AccountStatusRepositoryError::Unavailable)?;

        // 若状态更新与审计写入成功，则撤销所有尚未过期的 Session。
        let revoke_sessions = db
            .prepare(
                "UPDATE sessions SET revoked_at = ? WHERE user_id = ? AND revoked_at IS NULL AND expires_at > ? AND changes() = 1",
            )
            .bind_refs([&now_value, &target, &now_value])
            .map_err(|_| AccountStatusRepositoryError::Unavailable)?;

        let results = db
            .batch(vec![update, audit, revoke_sessions])
            .into_send()
            .await
            .map_err(|_| AccountStatusRepositoryError::Unavailable)?;
        if results.len() != 3 || results.iter().any(|result| !result.success()) {
            return Err(AccountStatusRepositoryError::Unavailable);
        }
        let updated = results[0]
            .meta()
            .map_err(|_| AccountStatusRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        if updated != 1 {
            return Err(AccountStatusRepositoryError::Conflict);
        }
        Ok(())
    }
}
