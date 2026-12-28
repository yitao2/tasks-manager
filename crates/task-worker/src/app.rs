use serde::{Deserialize, Serialize};

use topcoat::{
    Result,
    asset::{AssetConfig, RouterBuilderAssetExt},
    context::Cx,
    cookie::RouterBuilderCookieExt,
    router::{
        BodyLimit, OriginLayer, OriginPolicy, Router, RouterBuilderDiscoverExt, StatusCode,
        content::Json, module_router, page, route,
    },
    runtime::RouterBuilderRuntimeExt,
    session::{RouterBuilderSessionExt, SessionConfig},
    view::{View, view},
};
use web_time::{SystemTime, UNIX_EPOCH};
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

/// Topcoat 产品页面与基础应用壳。
#[path = "ui.rs"]
pub mod ui;

/// 系统管理员账号终态归档 API。
#[path = "account_archive_api.rs"]
pub mod account_archive_api;
/// 系统管理员与团队管理者账号创建 API。
#[path = "account_creation_api.rs"]
pub mod account_creation_api;
/// 系统管理员账号禁用与启用 API。
#[path = "account_status_api.rs"]
pub mod account_status_api;
/// 首个系统管理员初始化 API。
#[path = "admin_bootstrap_api.rs"]
pub mod admin_bootstrap_api;
/// 个人、团队和项目统计 API 路由。
#[path = "analytics_api.rs"]
pub mod analytics_api;
/// 审计查询、脱敏与导出 API 路由。
#[path = "audit_api.rs"]
pub mod audit_api;
/// 正式登录 HTTP API。
#[path = "auth_login_api.rs"]
pub mod auth_login_api;
/// 受限、可测试的 CSV 编码器。
#[path = "csv.rs"]
pub mod csv;
/// 站内通知 API 路由。
#[path = "notification_api.rs"]
pub mod notification_api;
/// 团队、项目、成员目录和直属上级 API 路由。
#[path = "organization_api.rs"]
pub mod organization_api;
/// 团队与项目资源创建、编辑、归档和恢复 API。
#[path = "organization_resource_api.rs"]
pub mod organization_resource_api;
/// 团队与项目资源生命周期 D1 原子仓储。
#[path = "organization_resource_repository.rs"]
pub mod organization_resource_repository;
/// 首次登录、强制改密和主动改密 API。
#[path = "password_change_api.rs"]
pub mod password_change_api;
/// 系统管理员密码重置 API。
#[path = "password_reset_api.rs"]
pub mod password_reset_api;
/// 系统设置、备份状态和运维 Runbook API。
#[path = "settings_api.rs"]
pub mod settings_api;
/// 任务状态、进度和列表查询 API 路由。
#[path = "task_api.rs"]
pub mod task_api;
/// 任务详情、事件与进度历史 API 路由。
#[path = "task_read_api.rs"]
pub mod task_read_api;
/// 公司账号和直属下级账号目录 API。
#[path = "user_directory_api.rs"]
pub mod user_directory_api;

/// 仅在隔离故障注入 Worker 构建中编译的 Session 签发测试 API。
#[cfg(feature = "poc-session-tests")]
#[path = "session_test_api.rs"]
pub mod session_test_api;

/// 仅在隔离 Worker 构建中编译的密码 KDF 候选端到端验收 API。
#[cfg(feature = "poc-kdf-tests")]
#[path = "kdf_test_api.rs"]
pub mod kdf_test_api;

/// 仅在隔离 Worker 构建中编译的改密 D1 Batch 故障注入 API。
#[cfg(feature = "poc-password-change-tests")]
#[path = "password_change_test_api.rs"]
pub mod password_change_test_api;

use crate::{
    authorization_repository::D1AuthorizationRepository,
    delegation_repository::D1DelegationRepository,
    identity_repository::{D1SessionRepository, authenticate_current_session},
    role_repository::D1RoleManagementRepository,
};
use teamwork_identity_application::{
    authorization::EffectiveAuthorizationRepository,
    delegation_management::{DelegationManagementError, DelegationManagementService},
    role_management::{RoleManagementError, RoleManagementService},
    session_lifecycle::SessionLifecycleService,
};
use teamwork_identity_domain::{
    SessionPurpose, authorization::ResourceScope, delegation::EffectivePermissionSource,
};

/// 构建正式 TeamWork Worker 路由器。
pub fn router(assets: AssetConfig) -> Router {
    module_router!()
        .discover()
        // 账号与认证 JSON 请求远小于默认 2 MiB；限制只覆盖这些身份路由前缀。
        .layer(BodyLimit::max(8 * 1024).at("/api/auth"))
        .layer(BodyLimit::max(8 * 1024).at("/api/admin/users"))
        .layer(BodyLimit::max(8 * 1024).at("/api/manager/users"))
        // 内置 OriginPolicy 在所有应用 Layer 前拒绝请求；改为等价 OriginLayer，
        // 让最外层 SecurityHeaders 也能覆盖 Origin 拒绝响应。
        .origin_policy(OriginPolicy::dangerous_disable())
        .layer(OriginLayer::new(OriginPolicy::new()))
        .cookies()
        .sessions(
            SessionConfig::builder()
                .lifetime(std::time::Duration::from_secs(30 * 24 * 60 * 60))
                .build(),
        )
        .assets(assets)
        .runtime()
        .layer(crate::security_headers::SecurityHeaders)
        .build()
}

/// 提供不依赖身份和 D1 的存活探针。
#[page("/health")]
pub async fn health(cx: &Cx) -> Result<impl View> {
    let _ = cx;
    Ok(view! {
        <!DOCTYPE html>
        <html lang="zh-CN">
            <head><meta charset="utf-8"><title>"TeamWork Health"</title></head>
            <body><main><h1>"ok"</h1></main></body>
        </html>
    })
}

/// 当前已认证会话对应的非敏感账号信息。
#[derive(Serialize)]
pub struct CurrentSessionUser {
    /// 用户 ID。
    pub id: i64,
    /// 登录用户名。
    pub username: String,
    /// 用户显示名称。
    pub display_name: String,
    /// 账号生命周期状态。
    pub status: String,
    /// 是否必须先完成密码修改。
    pub force_password_reset: bool,
}

/// 当前会话状态响应。
#[derive(Serialize)]
pub struct CurrentSessionResponse {
    /// 当前请求是否已认证。
    pub ok: bool,
    /// 稳定错误标识；成功时为空。
    pub error: Option<&'static str>,
    /// 当前用户的非敏感资料；未认证时为空。
    pub user: Option<CurrentSessionUser>,
    /// Session 到期时间，UTC Unix 毫秒；未认证时为空。
    pub expires_at: Option<i64>,
    /// 前端下一步动作：continue 或 change_password。
    pub next_action: Option<&'static str>,
}

fn current_session_error(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<CurrentSessionResponse>) {
    (
        status,
        Json(CurrentSessionResponse {
            ok: false,
            error: Some(error),
            user: None,
            expires_at: None,
            next_action: None,
        }),
    )
}
#[derive(Deserialize)]
struct CurrentSessionRow {
    user_id: i64,
    username: String,
    display_name: String,
    status: String,
    force_password_reset: i64,
    expires_at: i64,
}

/// 返回当前有效 Session 的非敏感账号状态，不暴露 Token、TokenHash 或授权明细。
#[route(GET "/api/auth/session")]
pub async fn current_session(cx: &Cx) -> Result<(StatusCode, Json<CurrentSessionResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::ChangePassword).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok(current_session_error(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ));
        }
        Err(_) => {
            return Ok(current_session_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };

    let user_id_value = session.user_id.to_string();
    let session_id_value = session.session_id.to_string();
    let now_value = now_ms().to_string();
    let user_id = D1Type::Text(user_id_value.as_str());
    let session_id = D1Type::Text(session_id_value.as_str());
    let now = D1Type::Text(now_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(current_session_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "identity_storage_unavailable",
            ));
        }
    };
    let statement = match db
        .prepare(
            "SELECT u.id AS user_id, u.username, u.display_name, u.status, u.force_password_reset, s.expires_at FROM users u JOIN sessions s ON s.user_id = u.id WHERE u.id = ? AND s.id = ? AND s.revoked_at IS NULL AND s.expires_at > ? AND s.auth_version = u.auth_version AND u.status IN ('active', 'pending') LIMIT 1",
        )
        .bind_refs([&user_id, &session_id, &now])
    {
        Ok(statement) => statement,
        Err(_) => {
            return Ok(current_session_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "identity_storage_unavailable",
            ));
        }
    };
    let row = match statement.first::<CurrentSessionRow>(None).into_send().await {
        Ok(row) => row,
        Err(_) => {
            return Ok(current_session_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "identity_storage_unavailable",
            ));
        }
    };
    let Some(row) = row else {
        return Ok(current_session_error(
            StatusCode::UNAUTHORIZED,
            "unauthenticated",
        ));
    };
    let force_password_reset = row.force_password_reset != 0;
    let next_action = if row.status == "pending" || force_password_reset {
        "change_password"
    } else if row.status == "active" {
        "continue"
    } else {
        return Ok(current_session_error(
            StatusCode::UNAUTHORIZED,
            "unauthenticated",
        ));
    };

    Ok((
        StatusCode::OK,
        Json(CurrentSessionResponse {
            ok: true,
            error: None,
            user: Some(CurrentSessionUser {
                id: row.user_id,
                username: row.username,
                display_name: row.display_name,
                status: row.status,
                force_password_reset,
            }),
            expires_at: Some(row.expires_at),
            next_action: Some(next_action),
        }),
    ))
}

/// 登出当前 Session；无效或缺失的 Session 也按幂等成功处理。
///
/// 认证用途采用 ChangePassword，确保 pending/首次改密账号也可以安全退出。
/// D1 撤销与审计成功后才清理浏览器 Cookie；D1 不可用时返回 503，不仅清除本地 Cookie。
#[route(POST "/api/auth/logout")]
pub async fn logout_current_session(cx: &Cx) -> Result<(StatusCode, Json<ApiResponse>)> {
    match authenticate_current_session(cx, SessionPurpose::ChangePassword).await {
        Ok(Some(session)) => {
            let service = SessionLifecycleService::new(D1SessionRepository::new(cx));
            if service
                .revoke_current(session.user_id, session.session_id, now_ms())
                .await
                .is_err()
            {
                return Ok(api_error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "session_revocation_unavailable",
                ));
            }
        }
        Ok(None) => {}
        Err(_) => {
            return Ok(api_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    }

    topcoat::session::stop(cx).await?;
    Ok(api_success())
}

/// 团队/项目角色授予或撤销请求。
#[derive(Deserialize)]
pub struct RoleChangeRequest {
    /// 被授予或撤销角色的用户 ID。
    pub target_user_id: i64,
    /// 角色稳定标识。
    pub role_key: String,
    /// 资源范围类型：team 或 project。
    pub scope_type: String,
    /// 资源范围 ID。
    pub scope_id: i64,
}

/// API 操作结果。
#[derive(Serialize)]
pub struct ApiResponse {
    /// 操作是否成功。
    pub ok: bool,
    /// 稳定错误标识；成功时为空。
    pub error: Option<&'static str>,
}

/// 当前用户的一项有效权限。
#[derive(Serialize)]
pub struct PermissionView {
    /// 权限稳定标识。
    pub permission_key: String,
    /// 权限资源范围类型。
    pub scope_type: &'static str,
    /// 团队或项目 ID；全局权限为空。
    pub scope_id: Option<i64>,
    /// 权限来源：direct 或 delegated。
    pub source: &'static str,
    /// 代理授予该权限的管理者 ID；直接权限为空。
    pub delegator_id: Option<i64>,
}

/// 当前用户的有效权限列表。
#[derive(Serialize)]
pub struct PermissionList {
    /// 服务端解析出的有效权限。
    pub permissions: Vec<PermissionView>,
}

fn now_ms() -> i64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    i64::try_from(millis).unwrap_or(i64::MAX)
}

fn api_error(status: StatusCode, error: &'static str) -> (StatusCode, Json<ApiResponse>) {
    (
        status,
        Json(ApiResponse {
            ok: false,
            error: Some(error),
        }),
    )
}

fn api_success() -> (StatusCode, Json<ApiResponse>) {
    (
        StatusCode::OK,
        Json(ApiResponse {
            ok: true,
            error: None,
        }),
    )
}

fn role_scope(input: &RoleChangeRequest) -> Option<ResourceScope> {
    match input.scope_type.as_str() {
        "team" => Some(ResourceScope::Team(input.scope_id)),
        "project" => Some(ResourceScope::Project(input.scope_id)),
        _ => None,
    }
}

async fn change_role(
    cx: &Cx,
    input: RoleChangeRequest,
    revoke: bool,
) -> Result<(StatusCode, Json<ApiResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => return Ok(api_error(StatusCode::UNAUTHORIZED, "unauthenticated")),
        Err(_) => {
            return Ok(api_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let Some(scope) = role_scope(&input) else {
        return Ok(api_error(StatusCode::BAD_REQUEST, "invalid_scope"));
    };
    let mut service = RoleManagementService::new(
        D1AuthorizationRepository::new(cx),
        D1RoleManagementRepository::new(cx),
    );
    let result = if revoke {
        service
            .revoke(
                session.user_id,
                input.target_user_id,
                &input.role_key,
                scope,
                now_ms(),
            )
            .await
    } else {
        service
            .grant(
                session.user_id,
                input.target_user_id,
                &input.role_key,
                scope,
                now_ms(),
            )
            .await
    };
    match result {
        Ok(()) => Ok(api_success()),
        Err(RoleManagementError::InvalidIdentifier | RoleManagementError::UnsupportedRole) => {
            Ok(api_error(StatusCode::BAD_REQUEST, "invalid_role_request"))
        }
        Err(RoleManagementError::Forbidden) => {
            Ok(api_error(StatusCode::FORBIDDEN, "permission_denied"))
        }
        Err(RoleManagementError::Conflict) => {
            Ok(api_error(StatusCode::CONFLICT, "role_assignment_conflict"))
        }
        Err(
            RoleManagementError::InvalidAuthorizationContext
            | RoleManagementError::StorageUnavailable,
        ) => Ok(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "authorization_unavailable",
        )),
    }
}

/// 返回当前已认证用户的有效 RBAC 权限快照。
#[route(GET "/api/me/permissions")]
pub async fn my_permissions(cx: &Cx) -> Result<(StatusCode, Json<PermissionList>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok((
                StatusCode::UNAUTHORIZED,
                Json(PermissionList {
                    permissions: Vec::new(),
                }),
            ));
        }
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(PermissionList {
                    permissions: Vec::new(),
                }),
            ));
        }
    };
    let snapshot = match D1AuthorizationRepository::new(cx)
        .load_effective_authorization(session.user_id)
        .await
    {
        Ok(snapshot) => snapshot,
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(PermissionList {
                    permissions: Vec::new(),
                }),
            ));
        }
    };
    let permissions = snapshot
        .permissions
        .into_iter()
        .map(|permission| {
            let (scope_type, scope_id) = match permission.scope {
                ResourceScope::Global => ("global", None),
                ResourceScope::Team(id) => ("team", Some(id)),
                ResourceScope::Project(id) => ("project", Some(id)),
            };
            let (source, delegator_id) = match permission.source {
                EffectivePermissionSource::Direct => ("direct", None),
                EffectivePermissionSource::Delegated { delegator_id } => {
                    ("delegated", Some(delegator_id))
                }
            };
            PermissionView {
                permission_key: permission.permission_key,
                scope_type,
                scope_id,
                source,
                delegator_id,
            }
        })
        .collect();
    Ok((StatusCode::OK, Json(PermissionList { permissions })))
}

/// 在服务端授权范围内授予团队或项目角色。
#[route(POST "/api/roles/grant")]
pub async fn grant_role(
    cx: &Cx,
    Json(input): Json<RoleChangeRequest>,
) -> Result<(StatusCode, Json<ApiResponse>)> {
    change_role(cx, input, false).await
}

/// 在服务端授权范围内撤销团队或项目角色。
#[route(POST "/api/roles/revoke")]
pub async fn revoke_role(
    cx: &Cx,
    Json(input): Json<RoleChangeRequest>,
) -> Result<(StatusCode, Json<ApiResponse>)> {
    change_role(cx, input, true).await
}

/// 单条代理授权记录的 API 视图。
#[derive(Serialize)]
pub struct DelegationView {
    /// 代理授权记录 ID。
    pub id: i64,
    /// 被代理的管理者 ID。
    pub delegator_id: i64,
    /// 获得临时权限的代理人 ID。
    pub delegatee_id: i64,
    /// 被委派的权限标识。
    pub permission_key: String,
    /// 资源范围类型。
    pub scope_type: &'static str,
    /// 资源范围 ID。
    pub scope_id: i64,
    /// 生效时间，UTC Unix 毫秒。
    pub starts_at: i64,
    /// 到期时间，UTC Unix 毫秒。
    pub expires_at: i64,
    /// 撤销时间；未撤销时为空。
    pub revoked_at: Option<i64>,
    /// 创建时间，UTC Unix 毫秒。
    pub created_at: i64,
    /// 当前 Session 用户是否为该授权的被代理人（可撤销方）。
    pub can_revoke: bool,
    /// 当前是否满足时间、账号、Scope 成员和委派人直接权限等全部生效条件。
    pub is_active: bool,
}

/// 当前用户参与的代理授权记录列表。
#[derive(Serialize)]
pub struct DelegationListResponse {
    /// 当前用户作为被代理人或代理人的记录。
    pub delegations: Vec<DelegationView>,
}

/// 列出当前用户作为被代理人或代理人的授权记录。
#[route(GET "/api/delegations")]
pub async fn list_delegations(cx: &Cx) -> Result<(StatusCode, Json<DelegationListResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok((
                StatusCode::UNAUTHORIZED,
                Json(DelegationListResponse {
                    delegations: Vec::new(),
                }),
            ));
        }
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(DelegationListResponse {
                    delegations: Vec::new(),
                }),
            ));
        }
    };

    let service = DelegationManagementService::new(
        D1AuthorizationRepository::new(cx),
        D1DelegationRepository::new(cx),
    );
    match service.list(session.user_id, now_ms()).await {
        Ok(records) => {
            let delegations = records
                .into_iter()
                .map(|record| {
                    let (scope_type, scope_id) = match record.scope {
                        ResourceScope::Team(id) => ("team", id),
                        ResourceScope::Project(id) => ("project", id),
                        ResourceScope::Global => ("global", 0),
                    };
                    DelegationView {
                        id: record.id,
                        delegator_id: record.delegator_id,
                        delegatee_id: record.delegatee_id,
                        permission_key: record.permission_key,
                        scope_type,
                        scope_id,
                        starts_at: record.starts_at,
                        expires_at: record.expires_at,
                        revoked_at: record.revoked_at,
                        created_at: record.created_at,
                        can_revoke: session.user_id == record.delegator_id,
                        is_active: record.is_effective,
                    }
                })
                .collect();
            Ok((StatusCode::OK, Json(DelegationListResponse { delegations })))
        }
        Err(DelegationManagementError::InvalidIdentifier) => Ok((
            StatusCode::BAD_REQUEST,
            Json(DelegationListResponse {
                delegations: Vec::new(),
            }),
        )),
        Err(_) => Ok((
            StatusCode::SERVICE_UNAVAILABLE,
            Json(DelegationListResponse {
                delegations: Vec::new(),
            }),
        )),
    }
}

/// 创建限时权限代理的请求体。
#[derive(Deserialize)]
pub struct CreateDelegationRequest {
    /// 获得临时权限的代理人用户 ID。
    pub delegatee_id: i64,
    /// 被委派的权限稳定标识。
    pub permission_key: String,
    /// 资源范围类型：team 或 project。
    pub scope_type: String,
    /// 资源范围 ID。
    pub scope_id: i64,
    /// 权限开始生效时间，UTC Unix 毫秒。
    pub starts_at: i64,
    /// 权限到期时间，UTC Unix 毫秒。
    pub expires_at: i64,
}

/// 撤销限时权限代理的请求体。
#[derive(Deserialize)]
pub struct RevokeDelegationRequest {
    /// 待撤销的代理授权 ID。
    pub delegation_id: i64,
}

/// 代理授权创建结果。
#[derive(Serialize)]
pub struct DelegationApiResponse {
    /// 操作是否成功。
    pub ok: bool,
    /// 稳定错误标识；成功时为空。
    pub error: Option<&'static str>,
    /// 创建成功时返回的代理授权 ID。
    pub delegation_id: Option<i64>,
}

fn delegation_error(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<DelegationApiResponse>) {
    (
        status,
        Json(DelegationApiResponse {
            ok: false,
            error: Some(error),
            delegation_id: None,
        }),
    )
}

/// 创建限时权限代理；代理人不能通过请求体改变权限范围或被代理人身份。
#[route(POST "/api/delegations")]
pub async fn create_delegation(
    cx: &Cx,
    Json(input): Json<CreateDelegationRequest>,
) -> Result<(StatusCode, Json<DelegationApiResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok(delegation_error(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ));
        }
        Err(_) => {
            return Ok(delegation_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let scope = match input.scope_type.as_str() {
        "team" => ResourceScope::Team(input.scope_id),
        "project" => ResourceScope::Project(input.scope_id),
        _ => return Ok(delegation_error(StatusCode::BAD_REQUEST, "invalid_scope")),
    };
    let mut service = DelegationManagementService::new(
        D1AuthorizationRepository::new(cx),
        D1DelegationRepository::new(cx),
    );
    let command = teamwork_identity_domain::delegation::CreateDelegationCommand {
        delegator_id: session.user_id,
        delegatee_id: input.delegatee_id,
        permission_key: input.permission_key,
        scope,
        starts_at: input.starts_at,
        expires_at: input.expires_at,
    };
    match service.create(command, now_ms()).await {
        Ok(id) => Ok((
            StatusCode::CREATED,
            Json(DelegationApiResponse {
                ok: true,
                error: None,
                delegation_id: Some(id),
            }),
        )),
        Err(
            DelegationManagementError::InvalidIdentifier | DelegationManagementError::Forbidden(_),
        ) => Ok(delegation_error(
            StatusCode::FORBIDDEN,
            "delegation_not_allowed",
        )),
        Err(DelegationManagementError::Conflict) => Ok(delegation_error(
            StatusCode::CONFLICT,
            "delegation_conflict",
        )),
        Err(
            DelegationManagementError::AuthorizationUnavailable
            | DelegationManagementError::StorageUnavailable,
        ) => Ok(delegation_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "delegation_unavailable",
        )),
    }
}

/// 撤销自己创建的代理授权，或由系统管理员执行撤销。
#[route(POST "/api/delegations/revoke")]
pub async fn revoke_delegation(
    cx: &Cx,
    Json(input): Json<RevokeDelegationRequest>,
) -> Result<(StatusCode, Json<DelegationApiResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok(delegation_error(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ));
        }
        Err(_) => {
            return Ok(delegation_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let mut service = DelegationManagementService::new(
        D1AuthorizationRepository::new(cx),
        D1DelegationRepository::new(cx),
    );
    match service
        .revoke(session.user_id, input.delegation_id, now_ms())
        .await
    {
        Ok(()) => Ok((
            StatusCode::OK,
            Json(DelegationApiResponse {
                ok: true,
                error: None,
                delegation_id: Some(input.delegation_id),
            }),
        )),
        Err(DelegationManagementError::InvalidIdentifier) => Ok(delegation_error(
            StatusCode::BAD_REQUEST,
            "invalid_delegation_id",
        )),
        Err(DelegationManagementError::Conflict) => Ok(delegation_error(
            StatusCode::FORBIDDEN,
            "delegation_revoke_denied",
        )),
        Err(
            DelegationManagementError::AuthorizationUnavailable
            | DelegationManagementError::StorageUnavailable
            | DelegationManagementError::Forbidden(_),
        ) => Ok(delegation_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "delegation_unavailable",
        )),
    }
}

/// 任务创建请求体。
#[derive(Deserialize)]
pub struct CreateTaskBody {
    /// 任务所属团队 ID。
    pub team_id: i64,
    /// 可选项目 ID。
    pub project_id: Option<i64>,
    /// 指定负责人；不传表示员工自主创建并由本人负责。
    pub assignee_id: Option<i64>,
    /// 任务标题。
    pub title: String,
    /// 任务描述。
    pub description: Option<String>,
    /// 优先级：urgent、high、normal、low。
    pub priority: String,
    /// 计划开始日期。
    pub start_date: Option<String>,
    /// 截止日期。
    pub due_date: Option<String>,
    /// 预计耗时分钟数。
    pub estimate_minutes: Option<i64>,
}

/// 创建任务成功响应。
#[derive(Serialize)]
pub struct CreatedTaskView {
    /// 数据库生成的任务 ID。
    pub id: i64,
    /// 数据库生成的任务编号。
    pub task_no: String,
    /// 任务标题。
    pub title: String,
    /// 任务所属团队。
    pub team_id: i64,
    /// 可选项目。
    pub project_id: Option<i64>,
    /// 服务端确认的创建者。
    pub creator_id: i64,
    /// 服务端确认的负责人。
    pub assignee_id: i64,
    /// 服务端确定的来源。
    pub source: &'static str,
    /// 初始状态。
    pub status: &'static str,
    /// 初始版本。
    pub version: i64,
}

/// 任务创建 API 的统一响应体。
#[derive(Serialize)]
pub struct CreateTaskApiResponse {
    /// 操作是否成功。
    pub ok: bool,
    /// 稳定错误标识；成功时为空。
    pub error: Option<&'static str>,
    /// 创建成功时返回的任务信息。
    pub task: Option<CreatedTaskView>,
}

fn task_create_error(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<CreateTaskApiResponse>) {
    (
        status,
        Json(CreateTaskApiResponse {
            ok: false,
            error: Some(error),
            task: None,
        }),
    )
}

fn task_priority(value: &str) -> Option<teamwork_task_domain::TaskPriority> {
    match value {
        "urgent" => Some(teamwork_task_domain::TaskPriority::Urgent),
        "high" => Some(teamwork_task_domain::TaskPriority::High),
        "normal" => Some(teamwork_task_domain::TaskPriority::Normal),
        "low" => Some(teamwork_task_domain::TaskPriority::Low),
        _ => None,
    }
}

/// 在当前用户有权访问的团队/项目内创建任务。
#[route(POST "/api/tasks")]
pub async fn create_task(
    cx: &Cx,
    Json(input): Json<CreateTaskBody>,
) -> Result<(StatusCode, Json<CreateTaskApiResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok(task_create_error(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ));
        }
        Err(_) => {
            return Ok(task_create_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let Some(priority) = task_priority(&input.priority) else {
        return Ok(task_create_error(
            StatusCode::BAD_REQUEST,
            "invalid_priority",
        ));
    };
    let request = teamwork_task_application::creation::CreateTaskRequest {
        team_id: input.team_id,
        project_id: input.project_id,
        assignee_id: input.assignee_id,
        title: input.title,
        description: input.description,
        priority,
        start_date: input.start_date,
        due_date: input.due_date,
        estimate_minutes: input.estimate_minutes,
    };
    let mut service = teamwork_task_application::creation::TaskCreationService::new(
        crate::task_repository::D1TaskRepository::new(cx),
        crate::task_policy::D1TaskCreationPolicy::new(cx),
    );
    let task = match service.create(session.user_id, request, now_ms()).await {
        Ok(task) => task,
        Err(teamwork_task_application::creation::CreateTaskError::Forbidden) => {
            return Ok(task_create_error(
                StatusCode::FORBIDDEN,
                "permission_denied",
            ));
        }
        Err(teamwork_task_application::creation::CreateTaskError::Conflict) => {
            return Ok(task_create_error(
                StatusCode::CONFLICT,
                "task_creation_conflict",
            ));
        }
        Err(
            teamwork_task_application::creation::CreateTaskError::AuthorizationUnavailable
            | teamwork_task_application::creation::CreateTaskError::StorageUnavailable,
        ) => {
            return Ok(task_create_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "task_service_unavailable",
            ));
        }
        Err(_) => {
            return Ok(task_create_error(
                StatusCode::BAD_REQUEST,
                "invalid_task_request",
            ));
        }
    };
    let source = match task.source {
        teamwork_task_domain::TaskSource::ManagerAssigned => "manager_assigned",
        teamwork_task_domain::TaskSource::SelfCreated => "self_created",
    };
    Ok((
        StatusCode::CREATED,
        Json(CreateTaskApiResponse {
            ok: true,
            error: None,
            task: Some(CreatedTaskView {
                id: task.id,
                task_no: task.task_no,
                title: task.title,
                team_id: task.team_id,
                project_id: task.project_id,
                creator_id: task.creator_id,
                assignee_id: task.assignee_id,
                source,
                status: task.status.as_str(),
                version: task.version,
            }),
        }),
    ))
}
/// 系统管理员账号资料更新 API。
#[path = "account_profile_api.rs"]
pub mod account_profile_api;
