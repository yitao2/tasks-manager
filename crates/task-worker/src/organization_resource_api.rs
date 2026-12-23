//! 团队与项目资源创建、编辑、归档和恢复 HTTP API。

use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, raw_path_params, route},
};
use web_time::{SystemTime, UNIX_EPOCH};

use crate::{
    authorization_repository::D1AuthorizationRepository,
    identity_repository::authenticate_current_session,
};
use super::organization_resource_repository::D1OrganizationResourceRepository;
use teamwork_identity_application::organization_resource_lifecycle::{
    CreateProjectCommand, CreateTeamCommand, OrganizationResourceError,
    OrganizationResourceService, RestoreTeamCommand, UpdateProjectCommand, UpdateTeamCommand,
};
use teamwork_identity_domain::SessionPurpose;

/// 资源生命周期 API 的统一响应。
#[derive(Debug, Serialize)]
pub struct OrganizationResourceMutationResponse {
    /// 操作是否成功。
    pub ok: bool,
    /// 稳定错误标识；成功时为空。
    pub error: Option<&'static str>,
}

/// 创建团队请求。
#[derive(Deserialize)]
pub struct CreateTeamBody {
    /// 全局唯一且不可变的团队标识。
    pub team_key: String,
    /// 团队名称。
    pub name: String,
    /// 团队说明。
    pub description: Option<String>,
    /// 初始团队经理用户 ID。
    pub initial_manager_id: i64,
}

/// 更新团队元数据请求。
#[derive(Deserialize)]
pub struct UpdateTeamBody {
    /// 客户端读取团队时的版本号。
    pub expected_version: i64,
    /// 新团队名称。
    pub name: String,
    /// 新团队说明。
    pub description: Option<String>,
}

/// 恢复团队请求。
#[derive(Deserialize)]
pub struct RestoreTeamBody {
    /// 新的 active 初始团队经理用户 ID。
    pub new_manager_id: i64,
    /// 客户端读取归档团队时的版本号。
    pub expected_version: i64,
}

/// 创建项目请求。
#[derive(Deserialize)]
pub struct CreateProjectBody {
    /// 团队内唯一且不可变的项目标识。
    pub project_key: String,
    /// 项目名称。
    pub name: String,
    /// 项目说明。
    pub description: Option<String>,
    /// 可选初始项目负责人；仅系统管理员可指定。
    pub initial_project_leader_id: Option<i64>,
}

/// 更新项目元数据请求。
#[derive(Deserialize)]
pub struct UpdateProjectBody {
    /// 客户端读取项目时的版本号。
    pub expected_version: i64,
    /// 新项目名称。
    pub name: String,
    /// 新项目说明。
    pub description: Option<String>,
}

fn response(
    status: StatusCode,
    ok: bool,
    error: Option<&'static str>,
) -> (StatusCode, Json<OrganizationResourceMutationResponse>) {
    (
        status,
        Json(OrganizationResourceMutationResponse { ok, error }),
    )
}

fn map_error(error: OrganizationResourceError) -> (StatusCode, &'static str) {
    match error {
        OrganizationResourceError::InvalidInput => {
            (StatusCode::BAD_REQUEST, "invalid_resource_input")
        }
        OrganizationResourceError::Forbidden
        | OrganizationResourceError::InvalidAuthorizationContext => {
            (StatusCode::FORBIDDEN, "permission_denied")
        }
        OrganizationResourceError::NotFound => (StatusCode::NOT_FOUND, "resource_not_found"),
        OrganizationResourceError::Conflict => (StatusCode::CONFLICT, "resource_state_conflict"),
        OrganizationResourceError::StorageUnavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            "organization_resource_unavailable",
        ),
    }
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

async fn current_actor_id(cx: &Cx) -> Result<Option<i64>> {
    match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => Ok(Some(session.user_id)),
        Ok(None) => Ok(None),
        Err(_) => Err(topcoat::Error::msg("认证存储暂不可用")),
    }
}

fn service<'a>(
    cx: &'a Cx,
) -> OrganizationResourceService<D1AuthorizationRepository<'a>, D1OrganizationResourceRepository<'a>>
{
    OrganizationResourceService::new(
        D1AuthorizationRepository::new(cx),
        D1OrganizationResourceRepository::new(cx),
    )
}

fn invalid_path(error: &'static str) -> (StatusCode, Json<OrganizationResourceMutationResponse>) {
    response(StatusCode::BAD_REQUEST, false, Some(error))
}

async fn require_actor(
    cx: &Cx,
) -> Result<Result<i64, (StatusCode, Json<OrganizationResourceMutationResponse>)>> {
    match current_actor_id(cx).await {
        Ok(Some(actor_id)) => Ok(Ok(actor_id)),
        Ok(None) => Ok(Err(response(
            StatusCode::UNAUTHORIZED,
            false,
            Some("unauthenticated"),
        ))),
        Err(_) => Ok(Err(response(
            StatusCode::SERVICE_UNAVAILABLE,
            false,
            Some("authentication_unavailable"),
        ))),
    }
}

/// 创建团队并原子建立初始团队经理成员关系与角色。
#[route(POST "/api/teams")]
pub async fn create_team(
    cx: &Cx,
    Json(input): Json<CreateTeamBody>,
) -> Result<(StatusCode, Json<OrganizationResourceMutationResponse>)> {
    let actor_id = match require_actor(cx).await? {
        Ok(actor_id) => actor_id,
        Err(error) => return Ok(error),
    };
    let mut service = service(cx);
    match service
        .create_team(
            actor_id,
            CreateTeamCommand {
                team_key: &input.team_key,
                name: &input.name,
                description: input.description.as_deref(),
                initial_manager_id: input.initial_manager_id,
            },
            now_ms(),
        )
        .await
    {
        Ok(()) => Ok(response(StatusCode::CREATED, true, None)),
        Err(error) => {
            let (status, code) = map_error(error);
            Ok(response(status, false, Some(code)))
        }
    }
}

/// 更新团队名称与说明；team_key 创建后不可修改。
#[route(PATCH "/api/teams/{team_id}")]
pub async fn update_team(
    cx: &Cx,
    Json(input): Json<UpdateTeamBody>,
) -> Result<(StatusCode, Json<OrganizationResourceMutationResponse>)> {
    let actor_id = match require_actor(cx).await? {
        Ok(actor_id) => actor_id,
        Err(error) => return Ok(error),
    };
    let Some(team_id) = path_id(cx, "team_id").filter(|value| *value > 0) else {
        return Ok(invalid_path("invalid_team_id"));
    };
    let mut service = service(cx);
    match service
        .update_team(
            actor_id,
            UpdateTeamCommand {
                team_id,
                expected_version: input.expected_version,
                name: &input.name,
                description: input.description.as_deref(),
            },
            now_ms(),
        )
        .await
    {
        Ok(()) => Ok(response(StatusCode::OK, true, None)),
        Err(error) => {
            let (status, code) = map_error(error);
            Ok(response(status, false, Some(code)))
        }
    }
}

/// 归档团队及其所有子项目，并永久撤销相关成员 Scope 授权。
#[route(POST "/api/teams/{team_id}/archive")]
pub async fn archive_team(
    cx: &Cx,
    Json(input): Json<ExpectedVersionBody>,
) -> Result<(StatusCode, Json<OrganizationResourceMutationResponse>)> {
    let actor_id = match require_actor(cx).await? {
        Ok(actor_id) => actor_id,
        Err(error) => return Ok(error),
    };
    let Some(team_id) = path_id(cx, "team_id").filter(|value| *value > 0) else {
        return Ok(invalid_path("invalid_team_id"));
    };
    let mut service = service(cx);
    match service
        .archive_team(actor_id, team_id, input.expected_version, now_ms())
        .await
    {
        Ok(()) => Ok(response(StatusCode::OK, true, None)),
        Err(error) => {
            let (status, code) = map_error(error);
            Ok(response(status, false, Some(code)))
        }
    }
}

/// 恢复团队并指定新的初始经理；旧成员、角色与代理不会恢复。
#[route(POST "/api/teams/{team_id}/restore")]
pub async fn restore_team(
    cx: &Cx,
    Json(input): Json<RestoreTeamBody>,
) -> Result<(StatusCode, Json<OrganizationResourceMutationResponse>)> {
    let actor_id = match require_actor(cx).await? {
        Ok(actor_id) => actor_id,
        Err(error) => return Ok(error),
    };
    let Some(team_id) = path_id(cx, "team_id").filter(|value| *value > 0) else {
        return Ok(invalid_path("invalid_team_id"));
    };
    let mut service = service(cx);
    match service
        .restore_team(
            actor_id,
            RestoreTeamCommand {
                team_id,
                expected_version: input.expected_version,
                new_manager_id: input.new_manager_id,
            },
            now_ms(),
        )
        .await
    {
        Ok(()) => Ok(response(StatusCode::OK, true, None)),
        Err(error) => {
            let (status, code) = map_error(error);
            Ok(response(status, false, Some(code)))
        }
    }
}

/// 在指定团队下创建项目。
#[route(POST "/api/teams/{team_id}/projects")]
pub async fn create_project(
    cx: &Cx,
    Json(input): Json<CreateProjectBody>,
) -> Result<(StatusCode, Json<OrganizationResourceMutationResponse>)> {
    let actor_id = match require_actor(cx).await? {
        Ok(actor_id) => actor_id,
        Err(error) => return Ok(error),
    };
    let Some(team_id) = path_id(cx, "team_id").filter(|value| *value > 0) else {
        return Ok(invalid_path("invalid_team_id"));
    };
    let mut service = service(cx);
    match service
        .create_project(
            actor_id,
            CreateProjectCommand {
                team_id,
                project_key: &input.project_key,
                name: &input.name,
                description: input.description.as_deref(),
                initial_project_leader_id: input.initial_project_leader_id,
            },
            now_ms(),
        )
        .await
    {
        Ok(()) => Ok(response(StatusCode::CREATED, true, None)),
        Err(error) => {
            let (status, code) = map_error(error);
            Ok(response(status, false, Some(code)))
        }
    }
}

/// 更新项目名称与说明；project_key 和 team_id 创建后不可修改。
#[route(PATCH "/api/projects/{project_id}")]
pub async fn update_project(
    cx: &Cx,
    Json(input): Json<UpdateProjectBody>,
) -> Result<(StatusCode, Json<OrganizationResourceMutationResponse>)> {
    let actor_id = match require_actor(cx).await? {
        Ok(actor_id) => actor_id,
        Err(error) => return Ok(error),
    };
    let Some(project_id) = path_id(cx, "project_id").filter(|value| *value > 0) else {
        return Ok(invalid_path("invalid_project_id"));
    };
    let mut service = service(cx);
    match service
        .update_project(
            actor_id,
            UpdateProjectCommand {
                project_id,
                expected_version: input.expected_version,
                name: &input.name,
                description: input.description.as_deref(),
            },
            now_ms(),
        )
        .await
    {
        Ok(()) => Ok(response(StatusCode::OK, true, None)),
        Err(error) => {
            let (status, code) = map_error(error);
            Ok(response(status, false, Some(code)))
        }
    }
}

/// 归档项目并永久撤销项目成员 Scope 授权。
#[route(POST "/api/projects/{project_id}/archive")]
pub async fn archive_project(
    cx: &Cx,
    Json(input): Json<ExpectedVersionBody>,
) -> Result<(StatusCode, Json<OrganizationResourceMutationResponse>)> {
    let actor_id = match require_actor(cx).await? {
        Ok(actor_id) => actor_id,
        Err(error) => return Ok(error),
    };
    let Some(project_id) = path_id(cx, "project_id").filter(|value| *value > 0) else {
        return Ok(invalid_path("invalid_project_id"));
    };
    let mut service = service(cx);
    match service
        .archive_project(actor_id, project_id, input.expected_version, now_ms())
        .await
    {
        Ok(()) => Ok(response(StatusCode::OK, true, None)),
        Err(error) => {
            let (status, code) = map_error(error);
            Ok(response(status, false, Some(code)))
        }
    }
}

/// 恢复项目资源；历史成员、角色和代理不会恢复。
#[route(POST "/api/projects/{project_id}/restore")]
pub async fn restore_project(
    cx: &Cx,
    Json(input): Json<ExpectedVersionBody>,
) -> Result<(StatusCode, Json<OrganizationResourceMutationResponse>)> {
    let actor_id = match require_actor(cx).await? {
        Ok(actor_id) => actor_id,
        Err(error) => return Ok(error),
    };
    let Some(project_id) = path_id(cx, "project_id").filter(|value| *value > 0) else {
        return Ok(invalid_path("invalid_project_id"));
    };
    let mut service = service(cx);
    match service
        .restore_project(actor_id, project_id, input.expected_version, now_ms())
        .await
    {
        Ok(()) => Ok(response(StatusCode::OK, true, None)),
        Err(error) => {
            let (status, code) = map_error(error);
            Ok(response(status, false, Some(code)))
        }
    }
}

/// 归档或恢复资源时客户端必须回传的版本号。
#[derive(Deserialize)]
pub struct ExpectedVersionBody {
    /// 客户端读取资源时的版本号。
    pub expected_version: i64,
}
