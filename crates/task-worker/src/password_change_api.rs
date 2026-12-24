//! 首次登录、管理员重置后和用户主动修改密码 HTTP API。

use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, route},
};
use teamwork_identity_application::password_change::{
    PasswordChangeError, PasswordChangeRequest, PasswordChangeService,
};
use teamwork_identity_domain::SessionPurpose;

use crate::{
    auth_kdf_gate::WorkerKdfGate,
    identity_repository::authenticate_current_session,
    password_change_repository::D1PasswordChangeRepository,
};

/// 当前用户修改密码请求；不得接收 user_id、session_id 或 auth_version。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangePasswordBody {
    /// 当前密码。
    pub current_password: String,
    /// 新密码；当前策略要求至少 12 字节。
    pub new_password: String,
}

/// 密码修改 API 响应。
#[derive(Serialize)]
pub struct ChangePasswordApiResponse {
    /// 操作是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 成功后客户端应执行的动作。
    pub next_action: Option<&'static str>,
}

fn response(
    status: StatusCode,
    error: Option<&'static str>,
    next_action: Option<&'static str>,
) -> (StatusCode, Json<ChangePasswordApiResponse>) {
    (
        status,
        Json(ChangePasswordApiResponse {
            ok: error.is_none(),
            error,
            next_action,
        }),
    )
}

fn map_error(error: PasswordChangeError) -> (StatusCode, &'static str) {
    match error {
        PasswordChangeError::InvalidRequest => {
            (StatusCode::BAD_REQUEST, "invalid_password_request")
        }
        PasswordChangeError::AuthenticationFailed => {
            (StatusCode::UNAUTHORIZED, "current_password_invalid")
        }
        PasswordChangeError::StorageUnavailable => {
            (StatusCode::SERVICE_UNAVAILABLE, "password_change_unavailable")
        }
        PasswordChangeError::Conflict => {
            (StatusCode::CONFLICT, "password_change_conflict")
        }
    }
}

/// 首次/强制/主动改密；成功后递增 auth_version、撤销全部旧 Session 并要求重新登录。
#[route(POST "/api/auth/change-password")]
pub async fn change_current_password(
    cx: &Cx,
    Json(body): Json<ChangePasswordBody>,
) -> Result<(StatusCode, Json<ChangePasswordApiResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::ChangePassword).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok(response(
                StatusCode::UNAUTHORIZED,
                Some("unauthenticated"),
                None,
            ));
        }
        Err(_) => {
            return Ok(response(
                StatusCode::SERVICE_UNAVAILABLE,
                Some("authentication_unavailable"),
                None,
            ));
        }
    };

    if body.new_password.len() < 12 || body.new_password.len() > 1_024 {
        return Ok(response(
            StatusCode::BAD_REQUEST,
            Some("new_password_policy_violation"),
            None,
        ));
    }

    let service = PasswordChangeService::new(
        D1PasswordChangeRepository::new(cx),
        WorkerKdfGate,
        WorkerKdfGate,
        D1PasswordChangeRepository::new(cx),
    );
    let request = PasswordChangeRequest {
        current_password: body.current_password,
        new_password: body.new_password,
        now_ms: now_ms(),
    };

    match service
        .change_password(session.user_id, session.session_id, request)
        .await
    {
        Ok(_) => {
            // D1 已撤销所有旧 Session；Cookie 清理失败也不会重新使 Session 有效。
            let _ = topcoat::session::stop(cx).await;
            Ok(response(StatusCode::OK, None, Some("login")))
        }
        Err(error) => {
            let (status, code) = map_error(error);
            Ok(response(status, Some(code), None))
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
