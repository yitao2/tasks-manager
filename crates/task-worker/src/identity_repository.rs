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
    session_issue::{
        SessionIssueCommand, SessionIssueError, SessionIssueRepository,
        SessionIssueRepositoryError, SessionIssueService,
    },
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
        let audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'session.revoked', 'session', ?, '用户主动登出', json_object('session_id', ?), ? WHERE changes() = 1",
            )
            .bind_refs([&actor_id, &session_id, &audit_session_id, &now_value])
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

const SESSION_MAX_LIFETIME_MS: i64 = 30 * 24 * 60 * 60 * 1_000;

/// 将系统时间转换为 UTC Unix 毫秒。
fn system_time_unix_millis(value: SystemTime) -> Option<i64> {
    let millis = value.duration_since(UNIX_EPOCH).ok()?.as_millis();
    i64::try_from(millis).ok()
}

/// 清理签发失败时刚创建的 Cookie；清理失败时必须按基础设施故障处理。
async fn clear_failed_session_cookie(
    cx: &Cx,
    original_error: SessionIssueError,
) -> SessionIssueError {
    if topcoat::session::stop(cx).await.is_err() {
        SessionIssueError::StorageUnavailable
    } else {
        original_error
    }
}

/// 在用户凭据已验证后创建 Topcoat Cookie，并原子持久化 Session 与创建审计。
///
/// 仅能由认证入口在验证用户凭据后调用。D1 写入失败时会清除本次请求刚创建的 Cookie。
pub async fn start_and_persist_session(
    cx: &Cx,
    user_id: i64,
    expected_auth_version: i64,
) -> std::result::Result<(), SessionIssueError> {
    if user_id <= 0 || expected_auth_version < 0 {
        return Err(SessionIssueError::InvalidIdentifier);
    }

    let mut service =
        SessionIssueService::new(D1SessionRepository::new(cx), SESSION_MAX_LIFETIME_MS)?;

    let issued = topcoat::session::start(cx)
        .await
        .map_err(|_| SessionIssueError::StorageUnavailable)?;
    let Some(created_at) = system_time_unix_millis(SystemTime::now()) else {
        return Err(clear_failed_session_cookie(cx, SessionIssueError::InvalidLifetime).await);
    };
    let Some(expires_at) = system_time_unix_millis(issued.expires_at) else {
        return Err(clear_failed_session_cookie(cx, SessionIssueError::InvalidLifetime).await);
    };

    let token_hash: [u8; 32] = *issued.token_hash;
    let command = SessionIssueCommand {
        user_id,
        expected_auth_version,
        token_hash,
        created_at,
        expires_at,
    };

    match service.issue(command).await {
        Ok(()) => Ok(()),
        Err(error) => Err(clear_failed_session_cookie(cx, error).await),
    }
}

impl SessionIssueRepository for D1SessionRepository<'_> {
    async fn create_session_atomic(
        &mut self,
        command: SessionIssueCommand,
    ) -> Result<(), SessionIssueRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| SessionIssueRepositoryError::Unavailable)?,
        );
        let user_id_value = command.user_id.to_string();
        let expected_version_value = command.expected_auth_version.to_string();
        let created_at_value = command.created_at.to_string();
        let expires_at_value = command.expires_at.to_string();
        let max_lifetime_value = SESSION_MAX_LIFETIME_MS.to_string();

        let token_hash = D1Type::Blob(&command.token_hash);
        let user_id = D1Type::Text(user_id_value.as_str());
        let expected_version = D1Type::Text(expected_version_value.as_str());
        let created_at = D1Type::Text(created_at_value.as_str());
        let expires_at = D1Type::Text(expires_at_value.as_str());
        let max_lifetime = D1Type::Text(max_lifetime_value.as_str());

        let insert = db
            .prepare(
                "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) SELECT id, ?1, auth_version, ?2, ?3 FROM users WHERE id = ?4 AND status IN ('pending', 'active') AND auth_version = ?5 AND length(?1) = 32 AND ?6 > 0 AND (?2 - ?3) > 0 AND (?2 - ?3) <= ?6",
            )
            .bind_refs([
                &token_hash,
                &expires_at,
                &created_at,
                &user_id,
                &expected_version,
                &max_lifetime,
            ])
            .map_err(|_| SessionIssueRepositoryError::Unavailable)?;

        let audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT session.user_id, 'session.created', 'session', session.id, '创建登录会话', json_object('auth_version', session.auth_version, 'expires_at', session.expires_at), session.created_at FROM sessions AS session WHERE session.user_id = ?1 AND session.token_hash = ?2 AND session.auth_version = ?3 AND session.created_at = ?4 AND session.expires_at = ?5 AND session.revoked_at IS NULL AND changes() = 1",
            )
            .bind_refs([
                &user_id,
                &token_hash,
                &expected_version,
                &created_at,
                &expires_at,
            ])
            .map_err(|_| SessionIssueRepositoryError::Unavailable)?;

        let results = db
            .batch(vec![insert, audit])
            .into_send()
            .await
            .map_err(|_| SessionIssueRepositoryError::Unavailable)?;
        if results.len() != 2 || results.iter().any(|result| !result.success()) {
            return Err(SessionIssueRepositoryError::Unavailable);
        }

        let inserted = results[0]
            .meta()
            .map_err(|_| SessionIssueRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        let audited = results[1]
            .meta()
            .map_err(|_| SessionIssueRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();

        if inserted == 0 && audited == 0 {
            return Err(SessionIssueRepositoryError::Conflict);
        }
        if inserted != 1 || audited != 1 {
            return Err(SessionIssueRepositoryError::Unavailable);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{
        future::Future,
        sync::Arc,
        task::{Context, Poll, Wake, Waker},
    };

    use http::{HeaderMap, Request, header::SET_COOKIE};
    use topcoat::{
        context::CxTestBuilder,
        cookie::{CookieJarCell, Cookies, cookies, write_cookies},
        session::{SessionConfig, SessionState},
    };

    use super::clear_failed_session_cookie;
    use teamwork_identity_application::session_issue::SessionIssueError;

    struct NoopWake;

    impl Wake for NoopWake {
        fn wake(self: Arc<Self>) {}
    }

    fn poll_ready<F: Future>(future: F) -> F::Output {
        let waker = Waker::from(Arc::new(NoopWake));
        let mut context = Context::from_waker(&waker);
        let mut future = Box::pin(future);

        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => output,
            Poll::Pending => {
                panic!("test-only Topcoat session operation must be immediately ready")
            }
        }
    }

    #[test]
    fn failed_d1_session_persistence_clears_the_new_cookie() {
        let (parts, ()) = Request::builder()
            .body(())
            .expect("test request should build")
            .into_parts();
        let cx = CxTestBuilder::new()
            .app_context(SessionConfig::default())
            .request_context(parts)
            .request_context(CookieJarCell::new())
            .request_context(SessionState::new())
            .build();

        let issued = poll_ready(topcoat::session::start(&cx))
            .expect("Topcoat should issue a session into the test cookie jar");
        let issued_cookie = cookies(&cx)
            .get("__Host-session")
            .expect("session start should add the hardened cookie");
        let raw_token = issued_cookie.value().to_owned();
        assert_eq!(
            poll_ready(topcoat::session::token_hash(&cx))
                .expect("issued session token hash should be readable"),
            Some(issued.token_hash),
        );

        let error = poll_ready(clear_failed_session_cookie(
            &cx,
            SessionIssueError::StorageUnavailable,
        ));
        assert_eq!(error, SessionIssueError::StorageUnavailable);
        assert!(
            poll_ready(topcoat::session::token_hash(&cx))
                .expect("session state should remain readable after cleanup")
                .is_none(),
        );
        assert!(
            cookies(&cx).get("__Host-session").is_none(),
            "failed persistence must remove the issued token from the cookie jar",
        );

        let mut response_headers = HeaderMap::new();
        write_cookies(&cx, &mut response_headers);
        assert!(
            response_headers
                .get_all(SET_COOKIE)
                .iter()
                .all(|value| !value.to_str().unwrap_or_default().contains(&raw_token)),
            "the response must never emit the unpersisted active session token",
        );
    }
}
