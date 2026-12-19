//! 系统管理员账号禁用与启用 API。

use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, raw_path_params, route},
};
use web_time::{SystemTime, UNIX_EPOCH};

use crate::{
    account_status_repository::D1AccountStatusRepository,
    identity_repository::authenticate_current_session,
};
use teamwork_identity_application::account_status_management::{
    AccountStatusChangeResult, AccountStatusManagementError, AccountStatusManagementService,
};
use teamwork_identity_domain::{
    SessionPurpose, UserStatus,
    account_status::{AccountStatusAction, AccountStatusPolicyError},
};

/// 账号状态写入 API 的统一响应。
#[derive(Debug, Serialize)]
pub struct AccountStatusMutationResponse {
    /// 操作是否成功。
    pub ok: bool,
    /// 稳定错误标识；成功时为空。
    pub error: Option<&'static str>,
    /// 被管理的用户 ID。
    pub user_id: Option<i64>,
    /// 写入后的账号状态。
    pub status: Option<&'static str>,
    /// 认证版本；状态未变化时为空。
    pub auth_version: Option<i64>,
}

fn status_name(status: UserStatus) -> &'static str {
    match status {
        UserStatus::Pending => "pending",
        UserStatus::Active => "active",
        UserStatus::Disabled => "disabled",
        UserStatus::Archived => "archived",
    }
}

fn error_response(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<AccountStatusMutationResponse>) {
    (
        status,
        Json(AccountStatusMutationResponse {
            ok: false,
            error: Some(error),
            user_id: None,
            status: None,
            auth_version: None,
        }),
    )
}

fn success_response(
    user_id: i64,
    status: UserStatus,
    auth_version: Option<i64>,
) -> (StatusCode, Json<AccountStatusMutationResponse>) {
    (
        StatusCode::OK,
        Json(AccountStatusMutationResponse {
            ok: true,
            error: None,
            user_id: Some(user_id),
            status: Some(status_name(status)),
            auth_version,
        }),
    )
}

fn path_id(cx: &Cx, name: &str) -> Option<i64> {
    raw_path_params(cx).find_map(|(parameter, value)| {
        (parameter == name)
            .then(|| value.as_str().parse::<i64>().ok())
            .flatten()
    })
}

fn now_ms() -> i64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    i64::try_from(millis).unwrap_or(i64::MAX)
}

fn map_management_error(
    error: AccountStatusManagementError,
) -> (StatusCode, &'static str) {
    match error {
        AccountStatusManagementError::InvalidIdentifier => {
            (StatusCode::BAD_REQUEST, "invalid_user_id")
        }
        AccountStatusManagementError::InvalidActorContext => {
            (StatusCode::FORBIDDEN, "permission_denied")
        }
        AccountStatusManagementError::Forbidden(reason) => match reason {
            AccountStatusPolicyError::InvalidIdentifier => {
                (StatusCode::BAD_REQUEST, "invalid_user_id")
            }
            AccountStatusPolicyError::ActorNotActive
            | AccountStatusPolicyError::SystemAdminRequired => {
                (StatusCode::FORBIDDEN, "permission_denied")
            }
            AccountStatusPolicyError::TargetNotFound => {
                (StatusCode::NOT_FOUND, "user_not_found")
            }
            AccountStatusPolicyError::TargetArchived => {
                (StatusCode::CONFLICT, "archived_account_cannot_be_reactivated")
            }
            AccountStatusPolicyError::LastSystemAdmin => {
                (StatusCode::CONFLICT, "last_system_admin")
            }
            AccountStatusPolicyError::AuthVersionOverflow => {
                (StatusCode::CONFLICT, "account_auth_version_exhausted")
            }
        },
        AccountStatusManagementError::TargetNotFound => {
            (StatusCode::NOT_FOUND, "user_not_found")
        }
        AccountStatusManagementError::Conflict => {
            (StatusCode::CONFLICT, "account_state_conflict")
        }
        AccountStatusManagementError::StorageUnavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            "account_status_unavailable",
        ),
    }
}

async fn change_account_status(
    cx: &Cx,
    action: AccountStatusAction,
) -> Result<(StatusCode, Json<AccountStatusMutationResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => return Ok(error_response(StatusCode::UNAUTHORIZED, "unauthenticated")),
        Err(_) => {
            return Ok(error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };

    let user_id = match path_id(cx, "user_id") {
        Some(value) if value > 0 => value,
        _ => return Ok(error_response(StatusCode::BAD_REQUEST, "invalid_user_id")),
    };

    let mut service =
        AccountStatusManagementService::new(D1AccountStatusRepository::new(cx));
    match service
        .change_status(session.user_id, user_id, action, now_ms())
        .await
    {
        Ok(AccountStatusChangeResult::Changed(change)) => Ok(success_response(
            change.target_user_id,
            change.new_status,
            Some(change.new_auth_version),
        )),
        Ok(AccountStatusChangeResult::Unchanged { status }) => {
            Ok(success_response(user_id, status, None))
        }
        Err(error) => {
            let (status, code) = map_management_error(error);
            Ok(error_response(status, code))
        }
    }
}

/// 禁用指定账号；仅接受当前有效的全局系统管理员 Session。
#[route(POST "/api/admin/users/{user_id}/disable")]
pub async fn disable_admin_user(
    cx: &Cx,
) -> Result<(StatusCode, Json<AccountStatusMutationResponse>)> {
    change_account_status(cx, AccountStatusAction::Disable).await
}

/// 启用已禁用账号；历史 Session 不会恢复，强制改密标记保持不变。
#[route(POST "/api/admin/users/{user_id}/enable")]
pub async fn enable_admin_user(
    cx: &Cx,
) -> Result<(StatusCode, Json<AccountStatusMutationResponse>)> {
    change_account_status(cx, AccountStatusAction::Enable).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_response_uses_only_stable_lifecycle_values() {
        assert_eq!(status_name(UserStatus::Pending), "pending");
        assert_eq!(status_name(UserStatus::Active), "active");
        assert_eq!(status_name(UserStatus::Disabled), "disabled");
        assert_eq!(status_name(UserStatus::Archived), "archived");
    }

    #[test]
    fn error_mapping_keeps_policy_and_storage_failures_distinct() {
        assert_eq!(
            map_management_error(AccountStatusManagementError::Forbidden(
                AccountStatusPolicyError::LastSystemAdmin
            )),
            (StatusCode::CONFLICT, "last_system_admin")
        );
        assert_eq!(
            map_management_error(AccountStatusManagementError::Forbidden(
                AccountStatusPolicyError::SystemAdminRequired
            )),
            (StatusCode::FORBIDDEN, "permission_denied")
        );
        assert_eq!(
            map_management_error(AccountStatusManagementError::TargetNotFound),
            (StatusCode::NOT_FOUND, "user_not_found")
        );
        assert_eq!(
            map_management_error(AccountStatusManagementError::StorageUnavailable),
            (StatusCode::SERVICE_UNAVAILABLE, "account_status_unavailable")
        );
    }
}
