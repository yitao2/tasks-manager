use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    asset::{AssetConfig, RouterBuilderAssetExt},
    context::Cx,
    cookie::RouterBuilderCookieExt,
    router::{
        Router, RouterBuilderDiscoverExt, StatusCode, content::Json, module_router, page, route,
    },
    runtime::RouterBuilderRuntimeExt,
    session::{RouterBuilderSessionExt, SessionConfig},
    view::{View, view},
};
use web_time::{SystemTime, UNIX_EPOCH};

use crate::{
    authorization_repository::D1AuthorizationRepository,
    identity_repository::authenticate_current_session, role_repository::D1RoleManagementRepository,
};
use teamwork_identity_application::{
    authorization::AuthorizationRepository,
    role_management::{RoleManagementError, RoleManagementService},
};
use crate::{
    authorization_repository::D1AuthorizationRepository,
    identity_repository::authenticate_current_session,
    role_repository::D1RoleManagementRepository,
};
use teamwork_identity_domain::{SessionPurpose, authorization::ResourceScope};

/// 构建正式 TeamWork Worker 路由器。
pub fn router(assets: AssetConfig) -> Router {
    module_router!()
        .discover()
        .cookies()
        .sessions(SessionConfig::default())
        .assets(assets)
        .runtime()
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
        .load_authorization(session.user_id)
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
            PermissionView {
                permission_key: permission.permission_key,
                scope_type,
                scope_id,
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
