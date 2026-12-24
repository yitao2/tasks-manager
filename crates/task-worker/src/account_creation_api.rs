//! 管理员与团队管理者账号创建 HTTP API。

use serde::{Deserialize, Serialize};
use teamwork_identity_application::account_creation::{
    AccountCreationService, CreateAccountError, CreateAccountRequest,
};
use teamwork_identity_domain::{SessionPurpose, account::AccountRole};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, route},
};

use crate::{
    account_repository::D1AccountCreationRepository, auth_kdf_gate::WorkerKdfGate,
    identity_repository::authenticate_current_session,
};

/// 创建账号请求；操作者、创建者、直属上级和密码哈希均不作为可信身份字段。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateAccountBody {
    /// 新账号登录用户名。
    pub username: String,
    /// 新账号显示名称。
    pub display_name: String,
    /// 可选联系邮箱。
    pub email: Option<String>,
    /// 新账号加入的团队 ID。
    pub team_id: Option<i64>,
    /// 请求的直属上级；最终是否接受由服务端账号策略决定。
    pub requested_manager_id: Option<i64>,
    /// 请求授予的角色：member/team_leader/team_supervisor/team_manager。
    pub role: String,
}

/// 账号创建成功响应；初始密码只在创建成功的本次响应中返回。
#[derive(Serialize)]
pub struct CreateAccountResponse {
    /// 操作是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 新账号 ID。
    pub user_id: Option<i64>,
    /// 新账号用户名。
    pub username: Option<String>,
    /// 新账号显示名称。
    pub display_name: Option<String>,
    /// 服务端最终确定的直属上级 ID。
    pub manager_id: Option<i64>,
    /// 服务端最终确定的团队 ID。
    pub team_id: Option<i64>,
    /// 服务端最终确定的角色。
    pub role: Option<&'static str>,
    /// 仅展示一次的初始密码；绝不保存到账号目录。
    pub initial_password: Option<String>,
}

fn role_from_request(value: &str) -> Option<AccountRole> {
    match value {
        "member" => Some(AccountRole::Member),
        "team_leader" => Some(AccountRole::TeamLeader),
        "team_supervisor" => Some(AccountRole::TeamSupervisor),
        "team_manager" => Some(AccountRole::TeamManager),
        // 系统管理员必须走单独的初始化/提权流程。
        _ => None,
    }
}

fn role_key(role: AccountRole) -> &'static str {
    match role {
        AccountRole::Member => "member",
        AccountRole::TeamLeader => "team_leader",
        AccountRole::TeamSupervisor => "team_supervisor",
        AccountRole::TeamManager => "team_manager",
        AccountRole::SystemAdmin => "system_admin",
    }
}

fn account_error(error: CreateAccountError) -> (StatusCode, &'static str) {
    match error {
        CreateAccountError::InvalidIdentifier => {
            (StatusCode::BAD_REQUEST, "invalid_account_request")
        }
        CreateAccountError::InvalidAuthorizationContext => {
            (StatusCode::SERVICE_UNAVAILABLE, "authorization_unavailable")
        }
        CreateAccountError::Forbidden(_) => (StatusCode::FORBIDDEN, "permission_denied"),
        CreateAccountError::CredentialUnavailable => {
            (StatusCode::SERVICE_UNAVAILABLE, "password_kdf_unavailable")
        }
        CreateAccountError::Conflict => (StatusCode::CONFLICT, "account_conflict"),
        CreateAccountError::StorageUnavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            "account_storage_unavailable",
        ),
    }
}

fn error_response(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<CreateAccountResponse>) {
    (
        status,
        Json(CreateAccountResponse {
            ok: false,
            error: Some(error),
            user_id: None,
            username: None,
            display_name: None,
            manager_id: None,
            team_id: None,
            role: None,
            initial_password: None,
        }),
    )
}

async fn create_account(
    cx: &Cx,
    body: CreateAccountBody,
) -> Result<(StatusCode, Json<CreateAccountResponse>)> {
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

    let Some(role) = role_from_request(&body.role) else {
        return Ok(error_response(
            StatusCode::BAD_REQUEST,
            "unsupported_account_role",
        ));
    };

    let mut service =
        AccountCreationService::new(D1AccountCreationRepository::new(cx), WorkerKdfGate);
    let request = CreateAccountRequest {
        username: body.username,
        display_name: body.display_name,
        email: body.email,
        team_id: body.team_id,
        requested_manager_id: body.requested_manager_id,
        requested_role: role,
    };
    match service.create(session.user_id, request, now_ms()).await {
        Ok(created) => Ok((
            StatusCode::CREATED,
            Json(CreateAccountResponse {
                ok: true,
                error: None,
                user_id: Some(created.id),
                username: Some(created.username),
                display_name: Some(created.display_name),
                manager_id: created.manager_id,
                team_id: created.team_id,
                role: Some(role_key(created.role)),
                initial_password: Some(created.initial_password),
            }),
        )),
        Err(error) => {
            let (status, code) = account_error(error);
            Ok(error_response(status, code))
        }
    }
}

/// 系统管理员创建公司账号；初始密码在创建成功后仅返回一次。
#[route(POST "/api/admin/users")]
pub async fn create_admin_user(
    cx: &Cx,
    Json(body): Json<CreateAccountBody>,
) -> Result<(StatusCode, Json<CreateAccountResponse>)> {
    create_account(cx, body).await
}

/// 团队管理者创建当前授权团队中的直属下一层级账号。
#[route(POST "/api/manager/users")]
pub async fn create_manager_user(
    cx: &Cx,
    Json(body): Json<CreateAccountBody>,
) -> Result<(StatusCode, Json<CreateAccountResponse>)> {
    create_account(cx, body).await
}

fn now_ms() -> i64 {
    let millis = web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    i64::try_from(millis).unwrap_or(i64::MAX)
}
