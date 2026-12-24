//! 管理员密码重置的 D1 授权读取与原子持久化适配器。

use serde::Deserialize;
use topcoat::context::Cx;
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use teamwork_identity_application::password_reset::{
    PasswordResetContext, PasswordResetContextError, PasswordResetRepository,
    PasswordResetRepositoryError, PasswordResetTarget,
};
use teamwork_identity_domain::UserStatus;

/// 将数据库账号状态转换为领域状态。
fn parse_user_status(value: &str) -> Option<UserStatus> {
    match value {
        "pending" => Some(UserStatus::Pending),
        "active" => Some(UserStatus::Active),
        "disabled" => Some(UserStatus::Disabled),
        "archived" => Some(UserStatus::Archived),
        _ => None,
    }
}

/// 使用 D1 读取全局重置权限，并原子重置密码、追加审计和撤销旧 Session。
pub struct D1PasswordResetRepository<'a> {
    cx: &'a Cx,
}

impl<'a> D1PasswordResetRepository<'a> {
    /// 使用当前 Worker 请求上下文构造密码重置仓储。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }
}

#[derive(Deserialize)]
struct PasswordResetContextRow {
    actor_allowed: i64,
    target_id: Option<i64>,
    target_status: Option<String>,
    target_auth_version: Option<i64>,
}

impl PasswordResetRepository for D1PasswordResetRepository<'_> {
    async fn load_context(
        &self,
        actor_id: i64,
        target_user_id: i64,
    ) -> Result<PasswordResetContext, PasswordResetContextError> {
        if actor_id <= 0 || target_user_id <= 0 {
            return Err(PasswordResetContextError::Unavailable);
        }

        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| PasswordResetContextError::Unavailable)?,
        );
        let target_value = target_user_id.to_string();
        let actor_value = actor_id.to_string();
        let target = D1Type::Text(target_value.as_str());
        let actor = D1Type::Text(actor_value.as_str());

        let row = db
            .prepare(
                "SELECT EXISTS (SELECT 1 FROM users actor JOIN user_roles actor_role ON actor_role.user_id = actor.id JOIN roles actor_role_definition ON actor_role_definition.id = actor_role.role_id JOIN role_permissions actor_permission ON actor_permission.role_id = actor_role_definition.id JOIN permissions permission_definition ON permission_definition.id = actor_permission.permission_id WHERE actor.id = ?2 AND actor.status = 'active' AND actor_role.scope_type = 'global' AND actor_role.scope_id IS NULL AND actor_role.revoked_at IS NULL AND actor_role_definition.role_key = 'system_admin' AND permission_definition.permission_key = 'user:reset_password:all') AS actor_allowed, target.id AS target_id, target.status AS target_status, target.auth_version AS target_auth_version FROM (SELECT 1) AS singleton LEFT JOIN users target ON target.id = ?1",
            )
            .bind_refs([&target, &actor])
            .map_err(|_| PasswordResetContextError::Unavailable)?
            .first::<PasswordResetContextRow>(None)
            .into_send()
            .await
            .map_err(|_| PasswordResetContextError::Unavailable)?
            .ok_or(PasswordResetContextError::Unavailable)?;

        let target = match row.target_id {
            Some(user_id) => {
                let status = row
                    .target_status
                    .as_deref()
                    .and_then(parse_user_status)
                    .ok_or(PasswordResetContextError::Unavailable)?;
                let auth_version = row
                    .target_auth_version
                    .ok_or(PasswordResetContextError::Unavailable)?;
                if user_id != target_user_id || auth_version < 0 {
                    return Err(PasswordResetContextError::Unavailable);
                }
                Some(PasswordResetTarget {
                    user_id,
                    status,
                    auth_version,
                })
            }
            None => None,
        };

        Ok(PasswordResetContext {
            actor_allowed: row.actor_allowed != 0,
            target,
        })
    }

    async fn commit_password_reset_atomic(
        &mut self,
        actor_id: i64,
        target_user_id: i64,
        expected_auth_version: i64,
        password_hash: &str,
        now_ms: i64,
    ) -> Result<(), PasswordResetRepositoryError> {
        if actor_id <= 0
            || target_user_id <= 0
            || expected_auth_version < 0
            || password_hash.is_empty()
            || password_hash.len() > 4_096
            || now_ms < 0
        {
            return Err(PasswordResetRepositoryError::Unavailable);
        }

        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| PasswordResetRepositoryError::Unavailable)?,
        );
        let password_hash = D1Type::Text(password_hash);
        let now_value = now_ms.to_string();
        let actor_value = actor_id.to_string();
        let target_value = target_user_id.to_string();
        let version_value = expected_auth_version.to_string();
        let now = D1Type::Text(now_value.as_str());
        let actor = D1Type::Text(actor_value.as_str());
        let target = D1Type::Text(target_value.as_str());
        let expected_version = D1Type::Text(version_value.as_str());

        // SQL 在写入时再次验证操作者权限、目标状态、版本和最后一个系统管理员保护。
        let update = db
            .prepare(include_str!(
                "../../identity-domain/queries/auth_admin_password_reset_update.sql"
            ))
            .bind_refs([
                &password_hash,
                &now,
                &target,
                &expected_version,
                &actor,
            ])
            .map_err(|_| PasswordResetRepositoryError::Unavailable)?;

        // 只有密码更新成功才写入 append-only 审计。
        let audit = db
            .prepare(include_str!(
                "../../identity-domain/queries/auth_admin_password_reset_audit.sql"
            ))
            .bind_refs([&actor, &target, &expected_version, &now])
            .map_err(|_| PasswordResetRepositoryError::Unavailable)?;

        // 审计成功后撤销目标账号全部旧 Session；没有存量 Session 也是合法结果。
        let revoke_sessions = db
            .prepare(include_str!(
                "../../identity-domain/queries/auth_revoke_all_sessions_after_credential_change.sql"
            ))
            .bind_refs([&now, &target])
            .map_err(|_| PasswordResetRepositoryError::Unavailable)?;

        let results = db
            .batch(vec![update, audit, revoke_sessions])
            .into_send()
            .await
            .map_err(|_| PasswordResetRepositoryError::Unavailable)?;
        if results.len() != 3 || results.iter().any(|result| !result.success()) {
            return Err(PasswordResetRepositoryError::Unavailable);
        }

        let update_count = results[0]
            .meta()
            .map_err(|_| PasswordResetRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        let audit_count = results[1]
            .meta()
            .map_err(|_| PasswordResetRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();

        if update_count == 0 && audit_count == 0 {
            return Err(PasswordResetRepositoryError::Conflict);
        }
        if update_count != 1 || audit_count != 1 {
            return Err(PasswordResetRepositoryError::Unavailable);
        }

        Ok(())
    }
}
