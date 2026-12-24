//! 正式 Worker 登录凭据与共享限流 D1 仓储。

use std::net::IpAddr;

use hmac::{Hmac, Mac};
use serde::Deserialize;
use sha2::Sha256;
use topcoat::context::Cx;
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use crate::identity_repository::start_and_persist_session;
use teamwork_identity_application::login::{
    LoginCredential, LoginCredentialRepository, LoginCredentialRepositoryError,
    LoginRateLimitRepository, LoginRateLimitRepositoryError, LoginSessionIssueError,
    LoginSessionIssuer,
};
use teamwork_identity_application::session_issue::SessionIssueError;
use teamwork_identity_domain::UserStatus;

type HmacSha256 = Hmac<Sha256>;

const RATE_LIMIT_SECRET_BINDING: &str = "AUTH_RATE_LIMIT_HMAC_KEY";
const RATE_LIMIT_DOMAIN: &[u8] = b"teamwork-auth-rate-limit:v1\0";
// 限流窗口最长 15 分钟；保留 7 天后清理，避免 D1 摘要桶无限增长。
const RATE_LIMIT_RETENTION_MS: i64 = 7 * 24 * 60 * 60 * 1_000;

/// 从当前 Cloudflare Worker 请求读取并规范化可信来源 IP。
///
/// 只接受 Cloudflare 注入的 `CF-Connecting-IP`。缺失、格式异常或多值头均拒绝；
/// 不读取客户端可控的 `X-Forwarded-For`，不回退到请求体或本地网络地址。
pub fn trusted_source_key(cx: &Cx) -> Result<String, LoginRateLimitRepositoryError> {
    let value = topcoat::router::request::headers(cx)
        .get("cf-connecting-ip")
        .ok_or(LoginRateLimitRepositoryError::Unavailable)?;
    let value = value
        .to_str()
        .map_err(|_| LoginRateLimitRepositoryError::Unavailable)?;
    canonical_source_ip(value)
}

/// 校验并规范化来源 IP，避免 IPv6 不同文本形式形成多个独立限流桶。
fn canonical_source_ip(value: &str) -> Result<String, LoginRateLimitRepositoryError> {
    let value = value.trim();
    if value.is_empty() || value.len() > 128 || value.contains(',') {
        return Err(LoginRateLimitRepositoryError::Unavailable);
    }
    let address = value
        .parse::<IpAddr>()
        .map_err(|_| LoginRateLimitRepositoryError::Unavailable)?;
    Ok(address.to_string())
}

/// 对限流身份计算带版本域和维度分隔的 HMAC-SHA-256 摘要。
///
/// key_material 只允许来自独立 Worker Secret；不得传入普通哈希或明文身份作为替代。
fn rate_limit_digest(
    key_material: &[u8],
    dimension: &str,
    identity: &str,
) -> Result<[u8; 32], LoginRateLimitRepositoryError> {
    if key_material.len() < 32
        || !matches!(dimension, "source" | "account")
        || identity.is_empty()
        || identity.len() > 128
    {
        return Err(LoginRateLimitRepositoryError::Unavailable);
    }

    let mut mac = HmacSha256::new_from_slice(key_material)
        .map_err(|_| LoginRateLimitRepositoryError::Unavailable)?;
    mac.update(RATE_LIMIT_DOMAIN);
    mac.update(dimension.as_bytes());
    mac.update(&[0]);
    mac.update(identity.as_bytes());

    let output = mac.finalize().into_bytes();
    let mut digest = [0_u8; 32];
    digest.copy_from_slice(output.as_slice());
    Ok(digest)
}

/// Cloudflare D1 登录凭据和共享限流仓储。
///
/// 仓储不会将原始用户名、IP 或 HMAC Secret 写入 D1；限流桶只保留固定 32 字节摘要。
pub struct D1LoginRepository<'a> {
    cx: &'a Cx,
}

impl<'a> D1LoginRepository<'a> {
    /// 使用当前 Worker 请求上下文创建登录仓储。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }

    /// 使用 Worker Secret 为一个限流维度原子预留一次额度。
    async fn reserve_bucket(
        &self,
        dimension: &str,
        identity: &str,
        now_ms: i64,
        window_ms: i64,
        maximum_attempts: u32,
    ) -> Result<bool, LoginRateLimitRepositoryError> {
        if now_ms < 0 || window_ms <= 0 || maximum_attempts == 0 {
            return Err(LoginRateLimitRepositoryError::Unavailable);
        }

        let env = topcoat_cloudflare::env(self.cx);
        let secret = env
            .secret(RATE_LIMIT_SECRET_BINDING)
            .map_err(|_| LoginRateLimitRepositoryError::Unavailable)?
            .to_string();
        let digest = rate_limit_digest(secret.as_bytes(), dimension, identity)?;

        let db = SendWrapper::new(
            env.d1("DB")
                .map_err(|_| LoginRateLimitRepositoryError::Unavailable)?,
        );
        let dimension_value = D1Type::Text(dimension);
        let digest_value = D1Type::Blob(&digest);
        let now_text = now_ms.to_string();
        let window_text = window_ms.to_string();
        let maximum_text = maximum_attempts.to_string();
        let now_value = D1Type::Text(now_text.as_str());
        let window_value = D1Type::Text(window_text.as_str());
        let maximum_value = D1Type::Text(maximum_text.as_str());

        let reserve = db
            .prepare(
                "INSERT INTO auth_login_rate_limits (dimension, key_digest, window_started_at, attempt_count, updated_at) VALUES (?1, ?2, ?3, 1, ?3) ON CONFLICT (dimension, key_digest) DO UPDATE SET window_started_at = CASE WHEN ?3 >= auth_login_rate_limits.window_started_at AND (?3 - auth_login_rate_limits.window_started_at) >= ?4 THEN ?3 ELSE auth_login_rate_limits.window_started_at END, attempt_count = CASE WHEN ?3 >= auth_login_rate_limits.window_started_at AND (?3 - auth_login_rate_limits.window_started_at) >= ?4 THEN 1 ELSE auth_login_rate_limits.attempt_count + 1 END, updated_at = ?3 WHERE CASE WHEN ?3 >= auth_login_rate_limits.window_started_at AND (?3 - auth_login_rate_limits.window_started_at) >= ?4 THEN 0 ELSE auth_login_rate_limits.attempt_count END < ?5 RETURNING attempt_count, window_started_at",
            )
            .bind_refs([
                &dimension_value,
                &digest_value,
                &now_value,
                &window_value,
                &maximum_value,
            ])
            .map_err(|_| LoginRateLimitRepositoryError::Unavailable)?;

        // 来源桶预留时顺带清理超过保留期的所有维度摘要；清理失败则限流入口 fail closed。
        let row = if dimension == "source" {
            let cutoff_text = now_ms.saturating_sub(RATE_LIMIT_RETENTION_MS).to_string();
            let cutoff = D1Type::Text(cutoff_text.as_str());
            let cleanup = db
                .prepare("DELETE FROM auth_login_rate_limits WHERE updated_at < ?1")
                .bind_refs([&cutoff])
                .map_err(|_| LoginRateLimitRepositoryError::Unavailable)?;
            let results = db
                .batch(vec![cleanup, reserve])
                .into_send()
                .await
                .map_err(|_| LoginRateLimitRepositoryError::Unavailable)?;
            if results.len() != 2 || results.iter().any(|result| !result.success()) {
                return Err(LoginRateLimitRepositoryError::Unavailable);
            }
            results[1]
                .results::<LoginRateLimitReservationRow>()
                .map_err(|_| LoginRateLimitRepositoryError::Unavailable)?
                .into_iter()
                .next()
        } else {
            reserve
                .first::<LoginRateLimitReservationRow>(None)
                .into_send()
                .await
                .map_err(|_| LoginRateLimitRepositoryError::Unavailable)?
        };

        match row {
            Some(row) if row.attempt_count > 0 && row.window_started_at >= 0 => Ok(true),
            Some(_) => Err(LoginRateLimitRepositoryError::Unavailable),
            None => Ok(false),
        }
    }
}

#[derive(Deserialize)]
struct LoginRateLimitReservationRow {
    attempt_count: i64,
    window_started_at: i64,
}

#[derive(Deserialize)]
struct LoginCredentialRow {
    id: i64,
    username: String,
    display_name: String,
    username_normalized: String,
    password_hash: String,
    status: String,
    force_password_reset: i64,
    auth_version: i64,
}

impl LoginRateLimitRepository for D1LoginRepository<'_> {
    async fn reserve_source(
        &self,
        trusted_source_key: &str,
        now_ms: i64,
        window_ms: i64,
        maximum_attempts: u32,
    ) -> Result<bool, LoginRateLimitRepositoryError> {
        let canonical_ip = canonical_source_ip(trusted_source_key)?;
        self.reserve_bucket("source", &canonical_ip, now_ms, window_ms, maximum_attempts)
            .await
    }

    async fn reserve_account(
        &self,
        normalized_username: &str,
        now_ms: i64,
        window_ms: i64,
        maximum_attempts: u32,
    ) -> Result<bool, LoginRateLimitRepositoryError> {
        if normalized_username != normalized_username.trim()
            || normalized_username != normalized_username.to_lowercase()
        {
            return Err(LoginRateLimitRepositoryError::Unavailable);
        }
        self.reserve_bucket(
            "account",
            normalized_username,
            now_ms,
            window_ms,
            maximum_attempts,
        )
        .await
    }
}

impl LoginCredentialRepository for D1LoginRepository<'_> {
    async fn find_eligible_credential(
        &self,
        normalized_username: &str,
    ) -> Result<Option<LoginCredential>, LoginCredentialRepositoryError> {
        if normalized_username.is_empty()
            || normalized_username.len() > 128
            || normalized_username != normalized_username.trim()
            || normalized_username != normalized_username.to_lowercase()
        {
            return Err(LoginCredentialRepositoryError::Unavailable);
        }

        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| LoginCredentialRepositoryError::Unavailable)?,
        );
        let username = D1Type::Text(normalized_username);
        let row = db
            .prepare(
                "SELECT id, username, display_name, username_normalized, password_hash, status, force_password_reset, auth_version FROM users WHERE username_normalized = ?1 AND status IN ('pending', 'active') LIMIT 1",
            )
            .bind_refs([&username])
            .map_err(|_| LoginCredentialRepositoryError::Unavailable)?
            .first::<LoginCredentialRow>(None)
            .into_send()
            .await
            .map_err(|_| LoginCredentialRepositoryError::Unavailable)?;

        let Some(row) = row else {
            return Ok(None);
        };
        let status = match row.status.as_str() {
            "pending" => UserStatus::Pending,
            "active" => UserStatus::Active,
            _ => return Err(LoginCredentialRepositoryError::Unavailable),
        };
        if row.id <= 0
            || row.auth_version < 0
            || row.password_hash.trim().is_empty()
            || !matches!(row.force_password_reset, 0 | 1)
            || row.username_normalized != normalized_username
        {
            return Err(LoginCredentialRepositoryError::Unavailable);
        }

        Ok(Some(LoginCredential {
            user_id: row.id,
            username: row.username,
            display_name: row.display_name,
            username_normalized: row.username_normalized,
            password_hash: row.password_hash,
            status,
            force_password_reset: row.force_password_reset != 0,
            auth_version: row.auth_version,
        }))
    }
}

/// 将登录应用服务的 SessionIssuer 端口接入已验收的 Topcoat/D1 Session 签发流程。
pub struct D1LoginSessionIssuer<'a> {
    cx: &'a Cx,
}

impl<'a> D1LoginSessionIssuer<'a> {
    /// 使用当前 Worker 请求上下文创建 Session 签发适配器。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }
}

fn map_session_issue_error(error: SessionIssueError) -> LoginSessionIssueError {
    match error {
        SessionIssueError::Conflict => LoginSessionIssueError::Conflict,
        SessionIssueError::InvalidIdentifier
        | SessionIssueError::InvalidLifetime
        | SessionIssueError::StorageUnavailable => LoginSessionIssueError::Unavailable,
    }
}

impl LoginSessionIssuer for D1LoginSessionIssuer<'_> {
    async fn issue_session(
        &self,
        user_id: i64,
        expected_auth_version: i64,
    ) -> Result<(), LoginSessionIssueError> {
        start_and_persist_session(self.cx, user_id, expected_auth_version)
            .await
            .map_err(map_session_issue_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_issue_conflict_is_preserved_but_runtime_failures_are_unavailable() {
        assert_eq!(
            map_session_issue_error(SessionIssueError::Conflict),
            LoginSessionIssueError::Conflict
        );
        assert_eq!(
            map_session_issue_error(SessionIssueError::StorageUnavailable),
            LoginSessionIssueError::Unavailable
        );
        assert_eq!(
            map_session_issue_error(SessionIssueError::InvalidIdentifier),
            LoginSessionIssueError::Unavailable
        );
        assert_eq!(
            map_session_issue_error(SessionIssueError::InvalidLifetime),
            LoginSessionIssueError::Unavailable
        );
    }

    #[test]
    fn hmac_digest_is_stable_and_separates_rate_limit_dimensions() {
        let secret = b"0123456789abcdef0123456789abcdef";
        let source_a = rate_limit_digest(secret, "source", "203.0.113.7")
            .expect("a 32-byte HMAC key and valid source must be accepted");
        let source_b = rate_limit_digest(secret, "source", "203.0.113.7")
            .expect("the same HMAC input must be accepted");
        let account = rate_limit_digest(secret, "account", "203.0.113.7")
            .expect("a valid account dimension must be accepted");
        let another_source = rate_limit_digest(secret, "source", "203.0.113.8")
            .expect("a different identity must be accepted");

        assert_eq!(source_a, source_b);
        assert_ne!(source_a, account);
        assert_ne!(source_a, another_source);
        assert_eq!(source_a.len(), 32);
    }

    #[test]
    fn hmac_digest_rejects_short_secrets_and_unknown_dimensions() {
        assert_eq!(
            rate_limit_digest(b"too-short", "source", "203.0.113.7"),
            Err(LoginRateLimitRepositoryError::Unavailable)
        );
        assert_eq!(
            rate_limit_digest(
                b"0123456789abcdef0123456789abcdef",
                "session",
                "203.0.113.7"
            ),
            Err(LoginRateLimitRepositoryError::Unavailable)
        );
        assert_eq!(
            rate_limit_digest(b"0123456789abcdef0123456789abcdef", "source", ""),
            Err(LoginRateLimitRepositoryError::Unavailable)
        );
    }

    #[test]
    fn trusted_source_ip_is_canonicalized_and_forwarded_lists_are_rejected() {
        assert_eq!(
            canonical_source_ip(" 203.0.113.7 "),
            Ok("203.0.113.7".to_owned())
        );
        assert_eq!(
            canonical_source_ip("2001:0db8:0:0:0:0:0:1"),
            Ok("2001:db8::1".to_owned())
        );
        assert_eq!(
            canonical_source_ip("203.0.113.7, 198.51.100.2"),
            Err(LoginRateLimitRepositoryError::Unavailable)
        );
        assert_eq!(
            canonical_source_ip("not-an-ip"),
            Err(LoginRateLimitRepositoryError::Unavailable)
        );
    }
}
