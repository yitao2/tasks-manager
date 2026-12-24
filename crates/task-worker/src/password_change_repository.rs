//! 首次登录、强制改密和主动改密的 D1 仓储适配器。

use serde::Deserialize;
use topcoat::context::Cx;
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use teamwork_identity_application::password_change::{
    PasswordChangeCredential, PasswordChangeCredentialError, PasswordChangeCredentialRepository,
    PasswordChangeRepository, PasswordChangeRepositoryError,
};
use teamwork_identity_domain::UserStatus;

/// 使用 D1 读取改密凭据，并原子更新密码、审计和撤销旧 Session。
pub struct D1PasswordChangeRepository<'a> {
    cx: &'a Cx,
}

impl<'a> D1PasswordChangeRepository<'a> {
    /// 使用当前 Worker 请求上下文构造改密仓储。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }
}

#[derive(Deserialize)]
struct PasswordChangeCredentialRow {
    user_id: i64,
    password_hash: String,
    status: String,
    auth_version: i64,
}

fn parse_changeable_status(value: &str) -> Option<UserStatus> {
    match value {
        "pending" => Some(UserStatus::Pending),
        "active" => Some(UserStatus::Active),
        _ => None,
    }
}

impl PasswordChangeCredentialRepository for D1PasswordChangeRepository<'_> {
    async fn find_password_credential(
        &self,
        user_id: i64,
    ) -> Result<Option<PasswordChangeCredential>, PasswordChangeCredentialError> {
        if user_id <= 0 {
            return Err(PasswordChangeCredentialError::Unavailable);
        }

        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| PasswordChangeCredentialError::Unavailable)?,
        );
        let user_id_value = user_id.to_string();
        let user_id_param = D1Type::Text(user_id_value.as_str());
        let row = db
            .prepare(
                "SELECT id AS user_id, password_hash, status, auth_version FROM users WHERE id = ?1 AND status IN ('pending', 'active') LIMIT 1",
            )
            .bind_refs([&user_id_param])
            .map_err(|_| PasswordChangeCredentialError::Unavailable)?
            .first::<PasswordChangeCredentialRow>(None)
            .into_send()
            .await
            .map_err(|_| PasswordChangeCredentialError::Unavailable)?;

        row.map(|row| {
            let status = parse_changeable_status(&row.status)
                .ok_or(PasswordChangeCredentialError::Unavailable)?;
            if row.user_id != user_id
                || row.auth_version < 0
                || row.password_hash.trim().is_empty()
            {
                return Err(PasswordChangeCredentialError::Unavailable);
            }

            Ok(PasswordChangeCredential {
                user_id: row.user_id,
                password_hash: row.password_hash,
                status,
                auth_version: row.auth_version,
            })
        })
        .transpose()
    }
}

impl PasswordChangeRepository for D1PasswordChangeRepository<'_> {
    async fn commit_password_change(
        &self,
        user_id: i64,
        session_id: i64,
        expected_auth_version: i64,
        password_hash: &str,
        now_ms: i64,
    ) -> Result<(), PasswordChangeRepositoryError> {
        if user_id <= 0
            || session_id <= 0
            || expected_auth_version < 0
            || password_hash.is_empty()
            || password_hash.len() > 4_096
            || now_ms < 0
        {
            return Err(PasswordChangeRepositoryError::Unavailable);
        }

        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| PasswordChangeRepositoryError::Unavailable)?,
        );

        let password_hash = D1Type::Text(password_hash);
        let now_text = now_ms.to_string();
        let user_id_text = user_id.to_string();
        let session_id_text = session_id.to_string();
        let version_text = expected_auth_version.to_string();
        let now = D1Type::Text(now_text.as_str());
        let user = D1Type::Text(user_id_text.as_str());
        let session = D1Type::Text(session_id_text.as_str());
        let expected_version = D1Type::Text(version_text.as_str());

        // 只有指定 Session 仍有效且 auth_version 未变化时才激活账号并更换凭据。
        let update = db
            .prepare(include_str!(
                "../../identity-domain/queries/auth_password_change_update.sql"
            ))
            .bind_refs([
                &password_hash,
                &now,
                &user,
                &expected_version,
                &session,
            ])
            .map_err(|_| PasswordChangeRepositoryError::Unavailable)?;

        // 审计仅在密码更新成功后写入；审计失败会回滚整个 D1 Batch。
        let audit = db
            .prepare(include_str!(
                "../../identity-domain/queries/auth_password_change_audit.sql"
            ))
            .bind_refs([&user, &user, &expected_version, &now])
            .map_err(|_| PasswordChangeRepositoryError::Unavailable)?;

        // 审计成功后撤销该用户所有旧 Session，包括本次改密 Session。
        let revoke_sessions = db
            .prepare(include_str!(
                "../../identity-domain/queries/auth_revoke_all_sessions_after_credential_change.sql"
            ))
            .bind_refs([&now, &user])
            .map_err(|_| PasswordChangeRepositoryError::Unavailable)?;

        let results = db
            .batch(vec![update, audit, revoke_sessions])
            .into_send()
            .await
            .map_err(|_| PasswordChangeRepositoryError::Unavailable)?;
        if results.len() != 3 || results.iter().any(|result| !result.success()) {
            return Err(PasswordChangeRepositoryError::Unavailable);
        }

        let update_count = results[0]
            .meta()
            .map_err(|_| PasswordChangeRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        let audit_count = results[1]
            .meta()
            .map_err(|_| PasswordChangeRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        let revoke_count = results[2]
            .meta()
            .map_err(|_| PasswordChangeRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();

        if update_count == 0 && audit_count == 0 && revoke_count == 0 {
            return Err(PasswordChangeRepositoryError::Conflict);
        }
        if update_count != 1 || audit_count != 1 || revoke_count < 1 {
            return Err(PasswordChangeRepositoryError::Unavailable);
        }

        Ok(())
    }
}
