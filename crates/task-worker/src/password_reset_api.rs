//! 系统管理员重置账号密码 HTTP API。

use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, raw_path_params, route},
};
use teamwork_identity_application::password_reset::{
    PasswordResetError, PasswordResetService,
};
use teamwork_identity_domain::SessionPurpose;

use crate::{
    auth_kdf_gate::WorkerKdfGate,
    identity_repository::authenticate_current_session,
    password_reset_repository::D1PasswordResetRepository,
};

/// 管理员密码重置 API 响应；初始密码仅在成功响应中展示一次。
#[derive(Serialize)]
pub struct PasswordResetApiResponse {
    /// 操作是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 被重置的用户 ID。
    pub user_id: Option<i64>,
    /// 一次性初始密码；后续目录和详情接口不会返回。
    pub initial_password: Option<String>,
}

fn response(
    status: StatusCode,
    error: Option<&'static str>,
    user_id: Option<i64>,
    initial_password: Option<String>,
) -> (StatusCode, Json<PasswordResetApiResponse>) {
    (
        status,
        Json(PasswordResetApiResponse {
            ok: error.is_none(),
            error,
            user_id,
            initial_password,
        }),
    )
}

fn path_user_id(cx: &Cx) -> Option<i64> {
    raw_path_params(cx).find_map(|(parameter, value)| {
        (parameter == "user_id")
            .then(|| value.as_str().parse::<i64>().ok())
            .flatten()
            .filter(|value| *value > 0)
    })
}

fn map_error(error: PasswordResetError) -> (StatusCode, &'static str) {
    match error {
        PasswordResetError::InvalidRequest => (StatusCode::BAD_REQUEST, "invalid_user_id"),
        PasswordResetError::Forbidden => (StatusCode::FORBIDDEN, "permission_denied"),
        PasswordResetError::TargetNotFound => (StatusCode::NOT_FOUND, "user_not_found"),
        PasswordResetError::ArchivedAccount => {
            (StatusCode::CONFLICT, "archived_account_immutable")
        }
        PasswordResetError::CredentialUnavailable => {
            (StatusCode::SERVICE_UNAVAILABLE, "password_kdf_unavailable")
        }
        PasswordResetError::Conflict => (StatusCode::CONFLICT, "account_state_conflict"),
        PasswordResetError::StorageUnavailable => {
            (StatusCode::SERVICE_UNAVAILABLE, "password_reset_unavailable")
        }
    }
}

/// 系统管理员重置指定账号密码；服务端重复检查全局权限与最后一个系统管理员保护。
#[route(POST "/api/admin/users/{user_id}/reset-password")]
pub async fn reset_admin_user_password(
    cx: &Cx,
) -> Result<(StatusCode, Json<PasswordResetApiResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok(response(
                StatusCode::UNAUTHORIZED,
                Some("unauthenticated"),
                None,
                None,
            ));
        }
        Err(_) => {
            return Ok(response(
                StatusCode::SERVICE_UNAVAILABLE,
                Some("authentication_unavailable"),
                None,
                None,
            ));
        }
    };

    let Some(target_user_id) = path_user_id(cx) else {
        return Ok(response(
            StatusCode::BAD_REQUEST,
            Some("invalid_user_id"),
            None,
            None,
        ));
    };

    let mut service = PasswordResetService::new(
        D1PasswordResetRepository::new(cx),
        WorkerKdfGate,
    );
    match service
        .reset_password(session.user_id, target_user_id, now_ms())
        .await
    {
        Ok(result) => Ok(response(
            StatusCode::OK,
            None,
            Some(result.user_id),
            Some(result.initial_password),
        )),
        Err(error) => {
            let (status, code) = map_error(error);
            Ok(response(status, Some(code), Some(target_user_id), None))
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
