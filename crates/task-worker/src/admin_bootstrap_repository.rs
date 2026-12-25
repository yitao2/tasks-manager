//! 首个系统管理员初始化的 D1 查询与原子写入适配器。

use serde::Deserialize;
use topcoat::context::Cx;
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use teamwork_identity_application::admin_bootstrap::{
    AdminBootstrapRepository, AdminBootstrapRepositoryError,
};

/// Cloudflare D1 首个管理员初始化仓储。
///
/// 仅允许空 users 表执行初始化；创建用户、全局 system_admin 角色和审计记录
/// 在同一 D1 Batch 中提交。普通账号创建 API 不具备授予 system_admin 的能力。
pub struct D1AdminBootstrapRepository<'a> {
    cx: &'a Cx,
}

impl<'a> D1AdminBootstrapRepository<'a> {
    /// 使用当前 Worker 请求上下文构造一次性初始化仓储。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }
}

#[derive(Deserialize)]
struct BootstrapStateRow {
    initialized: i64,
}

impl AdminBootstrapRepository for D1AdminBootstrapRepository<'_> {
    async fn is_initialized(&self) -> Result<bool, AdminBootstrapRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| AdminBootstrapRepositoryError::Unavailable)?,
        );
        let row = db
            .prepare("SELECT EXISTS (SELECT 1 FROM users) AS initialized")
            .first::<BootstrapStateRow>(None)
            .into_send()
            .await
            .map_err(|_| AdminBootstrapRepositoryError::Unavailable)?
            .ok_or(AdminBootstrapRepositoryError::Unavailable)?;
        Ok(row.initialized != 0)
    }

    async fn create_first_admin_atomic(
        &mut self,
        username: &str,
        username_normalized: &str,
        display_name: &str,
        email: Option<&str>,
        password_hash: &str,
        now_ms: i64,
    ) -> Result<i64, AdminBootstrapRepositoryError> {
        validate_bootstrap_account(
            username,
            username_normalized,
            display_name,
            email,
            password_hash,
            now_ms,
        )?;

        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| AdminBootstrapRepositoryError::Unavailable)?,
        );
        let username = D1Type::Text(username);
        let normalized = D1Type::Text(username_normalized);
        let display_name = D1Type::Text(display_name);
        let email = optional_text(email);
        let password_hash = D1Type::Text(password_hash);
        let now_text = now_ms.to_string();
        let now = D1Type::Text(now_text.as_str());

        // users 为空才创建 pending 管理员；首次登录必须完成改密。
        let create_user = db
            .prepare(
                "INSERT INTO users (username, username_normalized, email, display_name, password_hash, status, force_password_reset, manager_id, created_by, auth_version, created_at, updated_at) SELECT ?1, ?2, ?3, ?4, ?5, 'pending', 1, NULL, NULL, 0, ?6, ?6 WHERE NOT EXISTS (SELECT 1 FROM users)",
            )
            .bind_refs([
                &username,
                &normalized,
                &email,
                &display_name,
                &password_hash,
                &now,
            ])
            .map_err(|_| AdminBootstrapRepositoryError::Unavailable)?;

        // 第一个用户只能给自己授予全局系统管理员角色。
        let global_scope = D1Type::Text("global");
        let no_scope = D1Type::Null;
        let grant_admin = db
            .prepare(
                "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) SELECT id, 1, ?1, ?2, id, ?3 FROM users WHERE username_normalized = ?4 AND created_at = ?3 AND changes() = 1",
            )
            .bind_refs([&global_scope, &no_scope, &now, &normalized])
            .map_err(|_| AdminBootstrapRepositoryError::Unavailable)?;

        // 初始化审计以新管理员作为 actor；不包含明文密码、哈希或初始化 Secret。
        let audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT id, 'account.created', 'user', id, '初始化首个系统管理员账号', json_object('role_key', 'system_admin', 'bootstrap', 1), ?1 FROM users WHERE username_normalized = ?2 AND created_at = ?1 AND changes() = 1",
            )
            .bind_refs([&now, &normalized])
            .map_err(|_| AdminBootstrapRepositoryError::Unavailable)?;

        let results = db
            .batch(vec![create_user, grant_admin, audit])
            .into_send()
            .await
            .map_err(|_| AdminBootstrapRepositoryError::Unavailable)?;

        if results.len() != 3 || results.iter().any(|result| !result.success()) {
            return Err(AdminBootstrapRepositoryError::Unavailable);
        }

        let create_count = changes(&results[0])?;
        let role_count = changes(&results[1])?;
        let audit_count = changes(&results[2])?;

        if create_count == 0 && role_count == 0 && audit_count == 0 {
            return Err(AdminBootstrapRepositoryError::AlreadyInitialized);
        }
        if create_count != 1 || role_count != 1 || audit_count != 1 {
            return Err(AdminBootstrapRepositoryError::Unavailable);
        }

        results[0]
            .meta()
            .map_err(|_| AdminBootstrapRepositoryError::Unavailable)?
            .and_then(|meta| meta.last_row_id)
            .filter(|id| *id > 0)
            .ok_or(AdminBootstrapRepositoryError::Unavailable)
    }
}

fn validate_bootstrap_account(
    username: &str,
    username_normalized: &str,
    display_name: &str,
    email: Option<&str>,
    password_hash: &str,
    now_ms: i64,
) -> Result<(), AdminBootstrapRepositoryError> {
    if username.is_empty()
        || username.trim() != username
        || username.len() > 128
        || username_normalized.is_empty()
        || username_normalized.len() > 128
        || username.to_lowercase() != username_normalized
        || username.chars().any(char::is_control)
        || display_name.is_empty()
        || display_name.trim() != display_name
        || display_name.chars().count() > 120
        || display_name.chars().any(char::is_control)
        || email.is_some_and(|value| {
            value.is_empty()
                || value.trim() != value
                || value.len() > 320
                || value.chars().any(char::is_control)
        })
        || password_hash.is_empty()
        || password_hash.len() > 4_096
        || now_ms < 0
    {
        return Err(AdminBootstrapRepositoryError::Unavailable);
    }

    Ok(())
}

fn changes(result: &worker::d1::D1Result) -> Result<u64, AdminBootstrapRepositoryError> {
    result
        .meta()
        .map_err(|_| AdminBootstrapRepositoryError::Unavailable)?
        .and_then(|meta| meta.changes)
        .unwrap_or_default()
        .try_into()
        .map_err(|_| AdminBootstrapRepositoryError::Unavailable)
}

fn optional_text(value: Option<&str>) -> D1Type<'_> {
    match value {
        Some(value) => D1Type::Text(value),
        None => D1Type::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_rejected(
        username: &str,
        username_normalized: &str,
        display_name: &str,
        email: Option<&str>,
        password_hash: &str,
        now_ms: i64,
        label: &str,
    ) {
        assert!(
            validate_bootstrap_account(
                username,
                username_normalized,
                display_name,
                email,
                password_hash,
                now_ms
            )
            .is_err(),
            "{label}",
        );
    }

    #[test]
    fn repository_accepts_valid_normalized_bootstrap_input() {
        assert!(
            validate_bootstrap_account(
                "First.Admin",
                "first.admin",
                "首位管理员",
                Some("admin@example.invalid"),
                "test-only-hash",
                1_000
            )
            .is_ok()
        );
    }

    #[test]
    fn repository_rejects_invalid_bootstrap_identifiers_and_credentials() {
        let password_hash = "test-only-hash";
        let time = 1_000;
        assert_rejected(
            "",
            "",
            "管理员",
            None,
            password_hash,
            time,
            "empty username",
        );
        assert_rejected(
            " First.Admin",
            "first.admin",
            "管理员",
            None,
            password_hash,
            time,
            "untrimmed username",
        );
        let long_username = "a".repeat(129);
        assert_rejected(
            &long_username,
            &long_username,
            "管理员",
            None,
            password_hash,
            time,
            "username longer than 128 bytes",
        );
        let expanded = "İ".repeat(64);
        let normalized = expanded.to_lowercase();
        assert_rejected(
            &expanded,
            &normalized,
            "管理员",
            None,
            password_hash,
            time,
            "lowercase username expansion exceeds 128 bytes",
        );
        assert_rejected(
            "bad\nname",
            "bad\nname",
            "管理员",
            None,
            password_hash,
            time,
            "username control character",
        );
        assert_rejected(
            "admin",
            "wrong-normalized",
            "管理员",
            None,
            password_hash,
            time,
            "normalized username mismatch",
        );
        assert_rejected(
            "admin",
            "admin",
            "",
            None,
            password_hash,
            time,
            "empty display name",
        );
        let long_display_name = "界".repeat(121);
        assert_rejected(
            "admin",
            "admin",
            &long_display_name,
            None,
            password_hash,
            time,
            "display name exceeds 120 characters",
        );
        assert_rejected(
            "admin",
            "admin",
            "bad\nname",
            None,
            password_hash,
            time,
            "display name control character",
        );
        assert_rejected(
            "admin",
            "admin",
            "管理员",
            Some(""),
            password_hash,
            time,
            "empty email",
        );
        assert_rejected(
            "admin",
            "admin",
            "管理员",
            Some(" admin@example.invalid"),
            password_hash,
            time,
            "untrimmed email",
        );
        let long_email = "a".repeat(321);
        assert_rejected(
            "admin",
            "admin",
            "管理员",
            Some(&long_email),
            password_hash,
            time,
            "email longer than 320 bytes",
        );
        assert_rejected(
            "admin",
            "admin",
            "管理员",
            Some("person\n@example.invalid"),
            password_hash,
            time,
            "email control character",
        );
        assert_rejected(
            "admin",
            "admin",
            "管理员",
            None,
            "",
            time,
            "empty password hash",
        );
        let long_hash = "h".repeat(4_097);
        assert_rejected(
            "admin",
            "admin",
            "管理员",
            None,
            &long_hash,
            time,
            "password hash exceeds storage bound",
        );
        assert_rejected(
            "admin",
            "admin",
            "管理员",
            None,
            password_hash,
            -1,
            "negative creation time",
        );
    }
}
