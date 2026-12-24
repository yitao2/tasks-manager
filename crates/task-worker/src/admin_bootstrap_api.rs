//! 受一次性高熵 Secret 保护的首个系统管理员初始化 HTTP API。

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, route},
};
use teamwork_identity_application::admin_bootstrap::{
    AdminBootstrapError, AdminBootstrapRequest, AdminBootstrapService,
};

use crate::{
    admin_bootstrap_repository::D1AdminBootstrapRepository,
    auth_kdf_gate::WorkerKdfGate,
};

type HmacSha256 = Hmac<Sha256>;
const BOOTSTRAP_SECRET_BINDING: &str = "AUTH_BOOTSTRAP_TOKEN";
const BOOTSTRAP_DOMAIN: &[u8] = b"teamwork-admin-bootstrap:v1\0";

/// 首个管理员初始化请求；Secret 只允许通过独立 HTTP Header 传入。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdminBootstrapBody {
    /// 首个系统管理员登录用户名。
    pub username: String,
    /// 首个系统管理员显示名称。
    pub display_name: String,
    /// 可选联系邮箱。
    pub email: Option<String>,
}

/// 初始化 API 响应；初始密码只在成功响应中返回一次。
#[derive(Serialize)]
pub struct AdminBootstrapResponse {
    /// 操作是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 首个管理员用户 ID。
    pub user_id: Option<i64>,
    /// 首个管理员登录名。
    pub username: Option<String>,
    /// 一次性初始密码；后续不可再次读取。
    pub initial_password: Option<String>,
}

fn response(
    status: StatusCode,
    error: Option<&'static str>,
    user_id: Option<i64>,
    username: Option<String>,
    initial_password: Option<String>,
) -> (StatusCode, Json<AdminBootstrapResponse>) {
    (
        status,
        Json(AdminBootstrapResponse {
            ok: error.is_none(),
            error,
            user_id,
            username,
            initial_password,
        }),
    )
}

/// 使用 HMAC 验证一次性初始化 Secret，避免直接使用普通字符串比较。
fn verify_bootstrap_secret(cx: &Cx) -> Result<bool> {
    let expected = topcoat_cloudflare::env(cx)
        .secret(BOOTSTRAP_SECRET_BINDING)?
        .to_string();
    if expected.len() < 32 || expected.len() > 512 {
        return Ok(false);
    }

    let provided = topcoat::router::request::headers(cx)
        .get("x-teamwork-bootstrap-token")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if provided.len() < 32 || provided.len() > 512 {
        return Ok(false);
    }

    let mut expected_mac = HmacSha256::new_from_slice(expected.as_bytes())
        .map_err(|_| topcoat::Error::msg("初始化凭据验证不可用"))?;
    expected_mac.update(BOOTSTRAP_DOMAIN);
    expected_mac.update(expected.as_bytes());
    let expected_tag = expected_mac.finalize().into_bytes();

    let mut provided_mac = HmacSha256::new_from_slice(expected.as_bytes())
        .map_err(|_| topcoat::Error::msg("初始化凭据验证不可用"))?;
    provided_mac.update(BOOTSTRAP_DOMAIN);
    provided_mac.update(provided.as_bytes());
    Ok(provided_mac.verify_slice(expected_tag.as_slice()).is_ok())
}

fn map_error(error: AdminBootstrapError) -> (StatusCode, &'static str) {
    match error {
        AdminBootstrapError::InvalidRequest => {
            (StatusCode::BAD_REQUEST, "invalid_bootstrap_request")
        }
        AdminBootstrapError::AlreadyInitialized => {
            (StatusCode::CONFLICT, "already_initialized")
        }
        AdminBootstrapError::CredentialUnavailable => {
            (StatusCode::SERVICE_UNAVAILABLE, "password_kdf_unavailable")
        }
        AdminBootstrapError::StorageUnavailable => {
            (StatusCode::SERVICE_UNAVAILABLE, "bootstrap_storage_unavailable")
        }
    }
}

/// 初始化唯一的首个系统管理员。
///
/// 调用前必须在 Worker Secret 中配置至少 32 字节随机值 `AUTH_BOOTSTRAP_TOKEN`，
/// 并通过 `X-TeamWork-Bootstrap-Token` Header 传入。数据库出现第一个用户后永久关闭。
#[route(POST "/api/auth/bootstrap")]
pub async fn bootstrap_first_admin(
    cx: &Cx,
    Json(body): Json<AdminBootstrapBody>,
) -> Result<(StatusCode, Json<AdminBootstrapResponse>)> {
    let authorized = match verify_bootstrap_secret(cx) {
        Ok(value) => value,
        Err(_) => {
            return Ok(response(
                StatusCode::SERVICE_UNAVAILABLE,
                Some("bootstrap_secret_unavailable"),
                None,
                None,
                None,
            ));
        }
    };
    if !authorized {
        return Ok(response(
            StatusCode::UNAUTHORIZED,
            Some("bootstrap_unauthorized"),
            None,
            None,
            None,
        ));
    }

    let mut service = AdminBootstrapService::new(
        D1AdminBootstrapRepository::new(cx),
        WorkerKdfGate,
    );
    match service
        .initialize(
            AdminBootstrapRequest {
                username: body.username,
                display_name: body.display_name,
                email: body.email,
            },
            now_ms(),
        )
        .await
    {
        Ok(result) => Ok(response(
            StatusCode::CREATED,
            None,
            Some(result.user_id),
            Some(result.username),
            Some(result.initial_password),
        )),
        Err(error) => {
            let (status, code) = map_error(error);
            Ok(response(status, Some(code), None, None, None))
        }
    }
}

fn now_ms() -> i64 {
    let millis = web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    i64::try_from(millis).unwrap_or(i64::MAX)
}
