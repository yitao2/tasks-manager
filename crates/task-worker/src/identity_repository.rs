use serde::Deserialize;
use topcoat::{Result, context::Cx};
use web_time::{SystemTime, UNIX_EPOCH};
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use teamwork_identity_application::{
    AuthenticatedSession, SessionAuthenticationError, SessionAuthenticationService,
    SessionRepository, SessionRepositoryError, SessionSnapshot,
    session_lifecycle::{SessionRevocationRepository, SessionRevocationRepositoryError},
};
use teamwork_identity_domain::{SessionPurpose, SessionRecord, UserAuthState, UserStatus};

/// Cloudflare D1 Session 查询仓储。
///
/// 通过 token_hash 唯一索引，在单条 JOIN 查询中同时读取 Session 与用户认证状态。
pub struct D1SessionRepository<'a> {
    cx: &'a Cx,
}

impl<'a> D1SessionRepository<'a> {
    /// 使用当前 Worker 请求上下文创建 Session 仓储。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }
}

#[derive(Deserialize)]
struct SessionRow {
    session_id: i64,
    user_id: i64,
    token_hash: Vec<u8>,
    session_auth_version: i64,
    expires_at: i64,
    revoked_at: Option<i64>,
    created_at: i64,
    last_seen_at: Option<i64>,
    user_status: String,
    user_auth_version: i64,
    force_password_reset: i64,
}

fn convert_session_row(row: SessionRow) -> Result<SessionSnapshot, SessionRepositoryError> {
    let token_hash: [u8; 32] = row
        .token_hash
        .try_into()
        .map_err(|_| SessionRepositoryError::Unavailable)?;
    let status = match row.user_status.as_str() {
        "pending" => UserStatus::Pending,
        "active" => UserStatus::Active,
        "disabled" => UserStatus::Disabled,
        "archived" => UserStatus::Archived,
        _ => return Err(SessionRepositoryError::Unavailable),
    };

    Ok(SessionSnapshot {
        session: SessionRecord {
            id: row.session_id,
            user_id: row.user_id,
            token_hash,
            auth_version: row.session_auth_version,
            expires_at: row.expires_at,
            revoked_at: row.revoked_at,
            created_at: row.created_at,
            last_seen_at: row.last_seen_at,
        },
        user: UserAuthState {
            status,
            auth_version: row.user_auth_version,
            force_password_reset: row.force_password_reset != 0,
        },
    })
}

impl SessionRepository for D1SessionRepository<'_> {
    async fn find_session(
        &self,
        token_hash: &[u8; 32],
    ) -> Result<Option<SessionSnapshot>, SessionRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| SessionRepositoryError::Unavailable)?,
        );
        let token_hash = D1Type::Blob(token_hash);
        let row = db
            .prepare(
                "SELECT s.id AS session_id, s.user_id, s.token_hash, s.auth_version AS session_auth_version, s.expires_at, s.revoked_at, s.created_at, s.last_seen_at, u.status AS user_status, u.auth_version AS user_auth_version, u.force_password_reset FROM sessions AS s INNER JOIN users AS u ON u.id = s.user_id WHERE s.token_hash = ? LIMIT 1",
            )
            .bind_refs([&token_hash])
            .map_err(|_| SessionRepositoryError::Unavailable)?
            .first::<SessionRow>(None)
            .into_send()
            .await
            .map_err(|_| SessionRepositoryError::Unavailable)?;

        row.map(convert_session_row).transpose()
    }
}

/// 验证当前请求 Cookie 对应的 Session，并返回服务端可信用户身份。
///
/// 没有 Cookie 或 Session 无效时返回 None；D1 不可用时返回运行时错误。
pub async fn authenticate_current_session(
    cx: &Cx,
    purpose: SessionPurpose,
) -> Result<Option<AuthenticatedSession>> {
    let Some(token_hash) = topcoat::session::token_hash(cx).await? else {
        return Ok(None);
    };
    let token_hash: [u8; 32] = token_hash[..]
        .try_into()
        .map_err(|_| topcoat::Error::msg("Session TokenHash 长度无效"))?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let now = i64::try_from(now).unwrap_or(i64::MAX);
    let service = SessionAuthenticationService::new(D1SessionRepository::new(cx));

    match service.authenticate(&token_hash, now, purpose).await {
        Ok(session) => Ok(Some(session)),
        Err(SessionAuthenticationError::Unauthenticated) => Ok(None),
        Err(SessionAuthenticationError::StorageUnavailable) => {
            Err(topcoat::Error::msg("身份认证服务暂时不可用"))
        }
    }
}

impl SessionRevocationRepository for D1SessionRepository<'_> {
    async fn revoke_session(
        &self,
        user_id: i64,
        session_id: i64,
        now: i64,
    ) -> Result<bool, SessionRevocationRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| SessionRevocationRepositoryError::Unavailable)?,
        );
        let user_id_value = user_id.to_string();
        let session_id_value = session_id.to_string();
        let now_value = now.to_string();
        let user_id = D1Type::Text(user_id_value.as_str());
        let session_id = D1Type::Text(session_id_value.as_str());
        let now_value = D1Type::Text(now_value.as_str());
        let revoke = db
            .prepare(
                "UPDATE sessions SET revoked_at = ? WHERE user_id = ? AND id = ? AND revoked_at IS NULL AND expires_at > ?",
            )
            .bind_refs([&now_value, &user_id, &session_id, &now_value])
            .map_err(|_| SessionRevocationRepositoryError::Unavailable)?;
        let actor_id = D1Type::Text(user_id_value.as_str());
        let audit_session_id = D1Type::Text(session_id_value.as_str());
        let audit_time = D1Type::Text(now.to_string().as_str());
        let audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'session.revoked', 'session', ?, '用户主动登出', json_object('session_id', ?), ? WHERE changes() = 1",
            )
            .bind_refs([&actor_id, &session_id, &audit_session_id, &audit_time])
            .map_err(|_| SessionRevocationRepositoryError::Unavailable)?;
        let results = db
            .batch(vec![revoke, audit])
            .into_send()
            .await
            .map_err(|_| SessionRevocationRepositoryError::Unavailable)?;
        if results.len() != 2 || results.iter().any(|result| !result.success()) {
            return Err(SessionRevocationRepositoryError::Unavailable);
        }
        let revoked = results[0]
            .meta()
            .map_err(|_| SessionRevocationRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        let audited = results[1]
            .meta()
            .map_err(|_| SessionRevocationRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        if (revoked > 0 && audited != 1) || (revoked == 0 && audited != 0) {
            return Err(SessionRevocationRepositoryError::Unavailable);
        }
        Ok(revoked > 0)
    }

    async fn revoke_all_active_sessions(
        &self,
        actor_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<u64, SessionRevocationRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| SessionRevocationRepositoryError::Unavailable)?,
        );
        let actor_id_value = actor_id.to_string();
        let user_id_value = user_id.to_string();
        let now_value = now.to_string();
        let actor_id = D1Type::Text(actor_id_value.as_str());
        let user_id = D1Type::Text(user_id_value.as_str());
        let now_value = D1Type::Text(now_value.as_str());
        let revoke = db
            .prepare(
                "UPDATE sessions SET revoked_at = ? WHERE user_id = ? AND revoked_at IS NULL AND expires_at > ?",
            )
            .bind_refs([&now_value, &user_id, &now_value])
            .map_err(|_| SessionRevocationRepositoryError::Unavailable)?;
        let audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'session.revoked', 'user', ?, '批量撤销用户活跃会话', json_object('revoked_count', changes()), ? WHERE changes() > 0",
            )
            .bind_refs([&actor_id, &user_id, &now_value])
            .map_err(|_| SessionRevocationRepositoryError::Unavailable)?;
        let results = db
            .batch(vec![revoke, audit])
            .into_send()
            .await
            .map_err(|_| SessionRevocationRepositoryError::Unavailable)?;
        if results.len() != 2 || results.iter().any(|result| !result.success()) {
            return Err(SessionRevocationRepositoryError::Unavailable);
        }
        let revoked = results[0]
            .meta()
            .map_err(|_| SessionRevocationRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        let audited = results[1]
            .meta()
            .map_err(|_| SessionRevocationRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        if (revoked > 0 && audited != 1) || (revoked == 0 && audited != 0) {
            return Err(SessionRevocationRepositoryError::Unavailable);
        }
        u64::try_from(revoked).map_err(|_| SessionRevocationRepositoryError::Unavailable)
    }
}
