//! 正式 Worker 登录 HTTP API。

use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, route},
};
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};
use teamwork_identity_application::login::{
    LoginError, LoginNextAction, LoginRequest, LoginService, LoginRateLimitPolicy,
};

use crate::{
    auth_kdf_gate::WorkerKdfGate,
    login_repository::{D1LoginRepository, D1LoginSessionIssuer, trusted_source_key},
};

/// 登录请求；仅接受用户名和密码。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoginBody {
    /// 登录用户名。
    pub username: String,
    /// 登录密码。
    pub password: String,
}

/// 登录成功后返回的非敏感用户信息。
#[derive(Serialize)]
pub struct LoginUserView {
    /// 用户 ID。
    pub id: i64,
    /// 登录用户名。
    pub username: String,
    /// 用户显示名称。
    pub display_name: String,
}

/// 登录 API 响应。
#[derive(Serialize)]
pub struct LoginApiResponse {
    /// 操作是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 用户的非敏感资料。
    pub user: Option<LoginUserView>,
    /// continue 或 change_password。
    pub next_action: Option<&'static str>,
}

fn error_response(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<LoginApiResponse>) {
    (
        status,
        Json(LoginApiResponse {
            ok: false,
            error: Some(error),
            user: None,
            next_action: None,
        }),
    )
}

fn map_login_error(error: LoginError) -> (StatusCode, &'static str) {
    match error {
        LoginError::InvalidConfiguration | LoginError::InvalidRequest => {
            (StatusCode::BAD_REQUEST, "invalid_login_request")
        }
        LoginError::AuthenticationFailed => {
            (StatusCode::UNAUTHORIZED, "invalid_credentials")
        }
        LoginError::RateLimited => (StatusCode::TOO_MANY_REQUESTS, "login_rate_limited"),
        LoginError::StorageUnavailable => {
            (StatusCode::SERVICE_UNAVAILABLE, "authentication_unavailable")
        }
    }
}

#[derive(Deserialize)]
struct LoginUserRow {
    username: String,
    display_name: String,
}

/// 使用 D1 共享限流、服务端密码验证端口和 Topcoat Session 签发执行登录。
///
/// 在 Workers Free KDF 资源验证获批前，WorkerKdfGate 会 fail closed 并返回 503；
/// 不会创建 Cookie、签发 Session 或退化到弱哈希。
#[route(POST "/api/auth/login")]
pub async fn login(
    cx: &Cx,
    Json(body): Json<LoginBody>,
) -> Result<(StatusCode, Json<LoginApiResponse>)> {
    let source_key = match trusted_source_key(cx) {
        Ok(value) => value,
        Err(_) => {
            return Ok(error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };

    let service = match LoginService::new(
        D1LoginRepository::new(cx),
        D1LoginRepository::new(cx),
        WorkerKdfGate,
        D1LoginSessionIssuer::new(cx),
        LoginRateLimitPolicy::default(),
    ) {
        Ok(service) => service,
        Err(error) => {
            let (status, code) = map_login_error(error);
            return Ok(error_response(status, code));
        }
    };

    let result = service
        .login(LoginRequest {
            username: body.username,
            password: body.password,
            trusted_source_key: source_key,
            now_ms: now_ms(),
        })
        .await;

    let result = match result {
        Ok(value) => value,
        Err(error) => {
            let (status, code) = map_login_error(error);
            return Ok(error_response(status, code));
        }
    };

    // Session 已由应用服务成功签发后才读取非敏感展示字段。
    let user_id_value = result.user_id.to_string();
    let user_id = D1Type::Text(user_id_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            let _ = topcoat::session::stop(cx).await;
            return Ok(error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let user = db
        .prepare(
            "SELECT username, display_name FROM users WHERE id = ?1 AND status IN ('active', 'pending') LIMIT 1",
        )
        .bind_refs([&user_id])
        .map_err(|_| topcoat::Error::msg("读取登录后用户展示资料失败"))?
        .first::<LoginUserRow>(None)
        .into_send()
        .await;

    let user = match user {
        Ok(Some(value)) => value,
        Ok(None) | Err(_) => {
            let _ = topcoat::session::stop(cx).await;
            return Ok(error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };

    let next_action = match result.next_action {
        LoginNextAction::Continue => "continue",
        LoginNextAction::ChangePassword => "change_password",
    };

    Ok((
        StatusCode::OK,
        Json(LoginApiResponse {
            ok: true,
            error: None,
            user: Some(LoginUserView {
                id: result.user_id,
                username: user.username,
                display_name: user.display_name,
            }),
            next_action: Some(next_action),
        }),
    ))
}

fn now_ms() -> i64 {
    let millis = web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    i64::try_from(millis).unwrap_or(i64::MAX)
}
