//! 系统管理员终态归档已禁用账号的 HTTP API。

use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, raw_path_params, route},
};
use web_time::{SystemTime, UNIX_EPOCH};

use crate::{
    account_archive_repository::D1AccountArchiveRepository,
    identity_repository::authenticate_current_session,
};
use teamwork_identity_application::account_archive::{AccountArchiveError, AccountArchiveService};
use teamwork_identity_domain::SessionPurpose;
use teamwork_identity_domain::account_archive::AccountArchivePolicyError;

/// 账号归档 API 的统一响应。
#[derive(Debug, Serialize)]
pub struct AccountArchiveMutationResponse {
    /// 操作是否成功。
    pub ok: bool,
    /// 稳定错误标识；成功时为空。
    pub error: Option<&'static str>,
    /// 被归档的用户 ID。
    pub user_id: Option<i64>,
    /// 成功时的账号状态。
    pub status: Option<&'static str>,
}

fn error_response(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<AccountArchiveMutationResponse>) {
    (
        status,
        Json(AccountArchiveMutationResponse {
            ok: false,
            error: Some(error),
            user_id: None,
            status: None,
        }),
    )
}

fn success_response(user_id: i64) -> (StatusCode, Json<AccountArchiveMutationResponse>) {
    (
        StatusCode::OK,
        Json(AccountArchiveMutationResponse {
            ok: true,
            error: None,
            user_id: Some(user_id),
            status: Some("archived"),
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

fn map_archive_error(error: AccountArchiveError) -> (StatusCode, &'static str) {
    match error {
        AccountArchiveError::InvalidIdentifier => (StatusCode::BAD_REQUEST, "invalid_user_id"),
        AccountArchiveError::InvalidActorContext => (StatusCode::FORBIDDEN, "permission_denied"),
        AccountArchiveError::Forbidden(reason) => match reason {
            AccountArchivePolicyError::InvalidIdentifier => {
                (StatusCode::BAD_REQUEST, "invalid_user_id")
            }
            AccountArchivePolicyError::ActorNotActive
            | AccountArchivePolicyError::ArchivePermissionRequired => {
                (StatusCode::FORBIDDEN, "permission_denied")
            }
            AccountArchivePolicyError::TargetNotFound => (StatusCode::NOT_FOUND, "user_not_found"),
            AccountArchivePolicyError::TargetArchived => {
                (StatusCode::CONFLICT, "archived_account_immutable")
            }
            AccountArchivePolicyError::TargetMustBeDisabled => {
                (StatusCode::CONFLICT, "account_must_be_disabled")
            }
            AccountArchivePolicyError::ActiveDirectReportsMustBeReassigned => (
                StatusCode::CONFLICT,
                "active_direct_reports_must_be_reassigned",
            ),
            AccountArchivePolicyError::ActiveSystemAdminRequired => {
                (StatusCode::CONFLICT, "active_system_admin_required")
            }
            AccountArchivePolicyError::AuthVersionOverflow => {
                (StatusCode::CONFLICT, "account_auth_version_exhausted")
            }
        },
        AccountArchiveError::TargetNotFound => (StatusCode::NOT_FOUND, "user_not_found"),
        AccountArchiveError::Conflict => (StatusCode::CONFLICT, "account_state_conflict"),
        AccountArchiveError::StorageUnavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            "account_archive_unavailable",
        ),
    }
}

/// 将已禁用账号不可逆地归档，并撤销全部当前组织授权。
#[route(POST "/api/admin/users/{user_id}/archive")]
pub async fn archive_admin_user(
    cx: &Cx,
) -> Result<(StatusCode, Json<AccountArchiveMutationResponse>)> {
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

    let mut service = AccountArchiveService::new(D1AccountArchiveRepository::new(cx));
    match service.archive(session.user_id, user_id, now_ms()).await {
        Ok(result) => Ok(success_response(result.user_id)),
        Err(error) => {
            let (status, code) = map_archive_error(error);
            Ok(error_response(status, code))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_error_mapping_keeps_preconditions_distinct() {
        assert_eq!(
            map_archive_error(AccountArchiveError::Forbidden(
                AccountArchivePolicyError::TargetMustBeDisabled
            )),
            (StatusCode::CONFLICT, "account_must_be_disabled")
        );
        assert_eq!(
            map_archive_error(AccountArchiveError::Forbidden(
                AccountArchivePolicyError::ActiveDirectReportsMustBeReassigned
            )),
            (
                StatusCode::CONFLICT,
                "active_direct_reports_must_be_reassigned"
            )
        );
        assert_eq!(
            map_archive_error(AccountArchiveError::StorageUnavailable),
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "account_archive_unavailable"
            )
        );
    }
}
