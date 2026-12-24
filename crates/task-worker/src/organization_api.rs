use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, query_params, raw_path_params, route},
};
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use crate::{
    authorization_repository::D1AuthorizationRepository,
    identity_repository::authenticate_current_session,
    manager_repository::D1ManagerChangeRepository, membership_repository::D1MembershipRepository,
};
use teamwork_identity_application::{
    manager_management::{ManagerChangeError, ManagerChangeService},
    membership_management::{
        MembershipManagementError, MembershipManagementService, MembershipRecord,
    },
};
use teamwork_identity_domain::account::ManagerRelationError;
use teamwork_identity_domain::{SessionPurpose, authorization::ResourceScope};
use web_time::{SystemTime, UNIX_EPOCH};

#[query_params(error = bad_request)]
struct ResourceDirectoryQuery {
    status: Option<String>,
}

/// 从当前显式路由中读取并校验整数路径参数。
fn path_id(cx: &Cx, name: &str) -> Option<i64> {
    raw_path_params(cx).find_map(|(parameter, value)| {
        (parameter == name)
            .then(|| value.as_str().parse::<i64>().ok())
            .flatten()
    })
}

/// 团队目录条目。
#[derive(Debug, Serialize)]
pub struct TeamView {
    /// 团队 ID。
    pub id: i64,
    /// 团队唯一标识。
    pub team_key: String,
    /// 团队名称。
    pub name: String,
    /// 团队说明。
    pub description: Option<String>,
    /// 资源版本号，用于并发更新。
    pub version: i64,
    /// 资源状态：active / archived。
    pub status: String,
}

/// 项目目录条目。
#[derive(Debug, Serialize)]
pub struct ProjectView {
    /// 项目 ID。
    pub id: i64,
    /// 所属团队 ID。
    pub team_id: i64,
    /// 项目唯一标识。
    pub project_key: String,
    /// 项目名称。
    pub name: String,
    /// 项目说明。
    pub description: Option<String>,
    /// 资源版本号，用于并发更新。
    pub version: i64,
    /// 资源状态：active / archived。
    pub status: String,
}

/// 团队或项目成员目录条目。
#[derive(Debug, Serialize)]
pub struct OrganizationMemberView {
    /// 用户 ID。
    pub id: i64,
    /// 登录账号。
    pub username: String,
    /// 展示名称。
    pub display_name: String,
    /// 直属上级用户 ID。
    pub manager_id: Option<i64>,
}

/// 团队列表响应。
#[derive(Debug, Serialize)]
pub struct TeamListResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 当前用户可访问的团队。
    pub teams: Vec<TeamView>,
}

/// 项目列表响应。
#[derive(Debug, Serialize)]
pub struct ProjectListResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 当前用户可访问的项目。
    pub projects: Vec<ProjectView>,
}

/// 组织成员列表响应。
#[derive(Debug, Serialize)]
pub struct OrganizationMemberListResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 当前范围内的有效成员。
    pub members: Vec<OrganizationMemberView>,
}

/// 可加入或重新加入当前资源范围的成员候选列表响应。
#[derive(Debug, Serialize)]
pub struct MembershipCandidateListResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 当前操作者在目标资源范围内可管理的候选账号。
    pub candidates: Vec<OrganizationMemberView>,
}

#[derive(Deserialize)]
struct TeamRow {
    id: i64,
    team_key: String,
    name: String,
    description: Option<String>,
    version: i64,
    status: String,
}

impl From<TeamRow> for TeamView {
    fn from(row: TeamRow) -> Self {
        Self {
            id: row.id,
            team_key: row.team_key,
            name: row.name,
            description: row.description,
            version: row.version,
            status: row.status,
        }
    }
}

#[derive(Deserialize)]
struct ProjectRow {
    id: i64,
    team_id: i64,
    project_key: String,
    name: String,
    description: Option<String>,
    version: i64,
    status: String,
}

impl From<ProjectRow> for ProjectView {
    fn from(row: ProjectRow) -> Self {
        Self {
            id: row.id,
            team_id: row.team_id,
            project_key: row.project_key,
            name: row.name,
            description: row.description,
            version: row.version,
            status: row.status,
        }
    }
}

#[derive(Deserialize)]
struct OrganizationMemberRow {
    id: i64,
    username: String,
    display_name: String,
    manager_id: Option<i64>,
}

impl From<OrganizationMemberRow> for OrganizationMemberView {
    fn from(row: OrganizationMemberRow) -> Self {
        Self {
            id: row.id,
            username: row.username,
            display_name: row.display_name,
            manager_id: row.manager_id,
        }
    }
}

async fn current_user_id(cx: &Cx) -> Result<Option<i64>> {
    match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => Ok(Some(session.user_id)),
        Ok(None) => Ok(None),
        Err(_) => Err(topcoat::Error::msg("认证服务暂不可用")),
    }
}

fn team_error(status: StatusCode, error: &'static str) -> (StatusCode, Json<TeamListResponse>) {
    (
        status,
        Json(TeamListResponse {
            ok: false,
            error: Some(error),
            teams: Vec::new(),
        }),
    )
}

fn project_error(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<ProjectListResponse>) {
    (
        status,
        Json(ProjectListResponse {
            ok: false,
            error: Some(error),
            projects: Vec::new(),
        }),
    )
}

fn member_error(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<OrganizationMemberListResponse>) {
    (
        status,
        Json(OrganizationMemberListResponse {
            ok: false,
            error: Some(error),
            members: Vec::new(),
        }),
    )
}

/// 查询当前用户所属或有权管理的有效团队。
#[route(GET "/api/teams")]
pub async fn list_teams(cx: &Cx) -> Result<(StatusCode, Json<TeamListResponse>)> {
    let query = query_params::<ResourceDirectoryQuery>(cx)?;
    let archived = match query.status.as_deref().unwrap_or("active") {
        "active" => false,
        "archived" => true,
        _ => {
            return Ok(team_error(
                StatusCode::BAD_REQUEST,
                "invalid_resource_status",
            ));
        }
    };
    let user_id = match current_user_id(cx).await {
        Ok(Some(user_id)) => user_id,
        Ok(None) => return Ok(team_error(StatusCode::UNAUTHORIZED, "unauthenticated")),
        Err(_) => {
            return Ok(team_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let user_value = user_id.to_string();
    let user = D1Type::Text(user_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(team_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    let statement = match db
        .prepare(if archived {
            include_str!("../../task-domain/queries/team_list_archived_admin.sql")
        } else {
            include_str!("../../task-domain/queries/team_list.sql")
        })
        .bind_refs([&user])
    {
        Ok(statement) => statement,
        Err(_) => {
            return Ok(team_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    let result = match statement.all().into_send().await {
        Ok(result) => result,
        Err(_) => {
            return Ok(team_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    let teams = match result.results::<TeamRow>() {
        Ok(rows) => rows.into_iter().map(TeamView::from).collect(),
        Err(_) => {
            return Ok(team_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    Ok((
        StatusCode::OK,
        Json(TeamListResponse {
            ok: true,
            error: None,
            teams,
        }),
    ))
}

/// 查询当前用户可访问的有效项目；团队级任务读取权限可访问团队内全部项目。
#[route(GET "/api/projects")]
pub async fn list_projects(cx: &Cx) -> Result<(StatusCode, Json<ProjectListResponse>)> {
    let query = query_params::<ResourceDirectoryQuery>(cx)?;
    let archived = match query.status.as_deref().unwrap_or("active") {
        "active" => false,
        "archived" => true,
        _ => {
            return Ok(project_error(
                StatusCode::BAD_REQUEST,
                "invalid_resource_status",
            ));
        }
    };
    let user_id = match current_user_id(cx).await {
        Ok(Some(user_id)) => user_id,
        Ok(None) => return Ok(project_error(StatusCode::UNAUTHORIZED, "unauthenticated")),
        Err(_) => {
            return Ok(project_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let user_value = user_id.to_string();
    let user = D1Type::Text(user_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(project_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    let statement = match db
        .prepare(if archived {
            include_str!("../../task-domain/queries/project_list_archived_admin.sql")
        } else {
            include_str!("../../task-domain/queries/project_list.sql")
        })
        .bind_refs([&user])
    {
        Ok(statement) => statement,
        Err(_) => {
            return Ok(project_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    let result = match statement.all().into_send().await {
        Ok(result) => result,
        Err(_) => {
            return Ok(project_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    let projects = match result.results::<ProjectRow>() {
        Ok(rows) => rows.into_iter().map(ProjectView::from).collect(),
        Err(_) => {
            return Ok(project_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    Ok((
        StatusCode::OK,
        Json(ProjectListResponse {
            ok: true,
            error: None,
            projects,
        }),
    ))
}

/// 查询当前用户可访问团队中的有效成员，用于任务负责人选择和组织关系展示。
#[route(GET "/api/teams/{team_id}/members")]
pub async fn list_team_members(
    cx: &Cx,
) -> Result<(StatusCode, Json<OrganizationMemberListResponse>)> {
    let user_id = match current_user_id(cx).await {
        Ok(Some(user_id)) => user_id,
        Ok(None) => return Ok(member_error(StatusCode::UNAUTHORIZED, "unauthenticated")),
        Err(_) => {
            return Ok(member_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let team_id = match path_id(cx, "team_id") {
        Some(value) if value > 0 => value,
        _ => return Ok(member_error(StatusCode::BAD_REQUEST, "invalid_team_id")),
    };
    let team_value = team_id.to_string();
    let user_value = user_id.to_string();
    let team = D1Type::Text(team_value.as_str());
    let user = D1Type::Text(user_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(member_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    let statement = match db
        .prepare(include_str!(
            "../../task-domain/queries/team_members_list.sql"
        ))
        .bind_refs([&team, &user])
    {
        Ok(statement) => statement,
        Err(_) => {
            return Ok(member_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    let result = match statement.all().into_send().await {
        Ok(result) => result,
        Err(_) => {
            return Ok(member_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    let members = match result.results::<OrganizationMemberRow>() {
        Ok(rows) => rows.into_iter().map(OrganizationMemberView::from).collect(),
        Err(_) => {
            return Ok(member_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    Ok((
        StatusCode::OK,
        Json(OrganizationMemberListResponse {
            ok: true,
            error: None,
            members,
        }),
    ))
}

/// 查询当前用户可访问项目中的有效成员，用于项目任务负责人选择。
#[route(GET "/api/projects/{project_id}/members")]
pub async fn list_project_members(
    cx: &Cx,
) -> Result<(StatusCode, Json<OrganizationMemberListResponse>)> {
    let user_id = match current_user_id(cx).await {
        Ok(Some(user_id)) => user_id,
        Ok(None) => return Ok(member_error(StatusCode::UNAUTHORIZED, "unauthenticated")),
        Err(_) => {
            return Ok(member_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let project_id = match path_id(cx, "project_id") {
        Some(value) if value > 0 => value,
        _ => return Ok(member_error(StatusCode::BAD_REQUEST, "invalid_project_id")),
    };
    let project_value = project_id.to_string();
    let user_value = user_id.to_string();
    let project = D1Type::Text(project_value.as_str());
    let user = D1Type::Text(user_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(member_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    let statement = match db
        .prepare(include_str!(
            "../../task-domain/queries/project_members_list.sql"
        ))
        .bind_refs([&project, &user])
    {
        Ok(statement) => statement,
        Err(_) => {
            return Ok(member_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    let result = match statement.all().into_send().await {
        Ok(result) => result,
        Err(_) => {
            return Ok(member_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    let members = match result.results::<OrganizationMemberRow>() {
        Ok(rows) => rows.into_iter().map(OrganizationMemberView::from).collect(),
        Err(_) => {
            return Ok(member_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    Ok((
        StatusCode::OK,
        Json(OrganizationMemberListResponse {
            ok: true,
            error: None,
            members,
        }),
    ))
}

fn membership_candidate_error(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<MembershipCandidateListResponse>) {
    (
        status,
        Json(MembershipCandidateListResponse {
            ok: false,
            error: Some(error),
            candidates: Vec::new(),
        }),
    )
}

async fn query_membership_candidates(
    cx: &Cx,
    scope_id: i64,
    query: &'static str,
) -> Result<(StatusCode, Json<MembershipCandidateListResponse>)> {
    let actor_id = match current_user_id(cx).await {
        Ok(Some(user_id)) => user_id,
        Ok(None) => {
            return Ok(membership_candidate_error(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ));
        }
        Err(_) => {
            return Ok(membership_candidate_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let actor_value = actor_id.to_string();
    let scope_value = scope_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let scope = D1Type::Text(scope_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(membership_candidate_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    let statement = match db.prepare(query).bind_refs([&actor, &scope]) {
        Ok(statement) => statement,
        Err(_) => {
            return Ok(membership_candidate_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    let result = match statement.all().into_send().await {
        Ok(result) => result,
        Err(_) => {
            return Ok(membership_candidate_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    let candidates = match result.results::<OrganizationMemberRow>() {
        Ok(rows) => rows.into_iter().map(OrganizationMemberView::from).collect(),
        Err(_) => {
            return Ok(membership_candidate_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "organization_service_unavailable",
            ));
        }
    };
    Ok((
        StatusCode::OK,
        Json(MembershipCandidateListResponse {
            ok: true,
            error: None,
            candidates,
        }),
    ))
}

/// 查询可加入团队的候选账号；团队管理者仅能看到自己的直属下级。
#[route(GET "/api/teams/{team_id}/membership-candidates")]
pub async fn list_team_membership_candidates(
    cx: &Cx,
) -> Result<(StatusCode, Json<MembershipCandidateListResponse>)> {
    let team_id = match path_id(cx, "team_id") {
        Some(value) if value > 0 => value,
        _ => {
            return Ok(membership_candidate_error(
                StatusCode::BAD_REQUEST,
                "invalid_team_id",
            ));
        }
    };
    query_membership_candidates(
        cx,
        team_id,
        include_str!("../../task-domain/queries/team_membership_candidates.sql"),
    )
    .await
}

/// 查询可加入项目的候选账号；候选人必须是项目所属团队的有效成员。
#[route(GET "/api/projects/{project_id}/membership-candidates")]
pub async fn list_project_membership_candidates(
    cx: &Cx,
) -> Result<(StatusCode, Json<MembershipCandidateListResponse>)> {
    let project_id = match path_id(cx, "project_id") {
        Some(value) if value > 0 => value,
        _ => {
            return Ok(membership_candidate_error(
                StatusCode::BAD_REQUEST,
                "invalid_project_id",
            ));
        }
    };
    query_membership_candidates(
        cx,
        project_id,
        include_str!("../../task-domain/queries/project_membership_candidates.sql"),
    )
    .await
}

/// 修改直属上级 API 请求体。
#[derive(Deserialize)]
pub struct ChangeManagerBody {
    /// 新直属上级用户 ID；设置 clear_manager=true 时必须为空。
    pub manager_id: Option<i64>,
    /// 显式将目标用户调整为组织根节点，避免缺失字段被误解为清空上级。
    #[serde(default)]
    pub clear_manager: bool,
    /// 调整原因，写入不可变组织审计事件，最多 500 个 UTF-8 字节。
    pub reason: Option<String>,
}

/// 直属上级变更 API 响应。
#[derive(Debug, Serialize)]
pub struct ManagerChangeResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 被调整的用户 ID。
    pub user_id: Option<i64>,
    /// 调整后的直属上级 ID。
    pub manager_id: Option<i64>,
}

fn manager_change_error(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<ManagerChangeResponse>) {
    (
        status,
        Json(ManagerChangeResponse {
            ok: false,
            error: Some(error),
            user_id: None,
            manager_id: None,
        }),
    )
}

fn now_ms() -> i64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    i64::try_from(millis).unwrap_or(i64::MAX)
}

/// 仅允许系统管理员调整用户直属上级；服务端校验完整汇报链并写入审计事件。
#[route(PATCH "/api/users/{user_id}/manager")]
pub async fn change_user_manager(
    cx: &Cx,
    Json(input): Json<ChangeManagerBody>,
) -> Result<(StatusCode, Json<ManagerChangeResponse>)> {
    let actor_id = match current_user_id(cx).await {
        Ok(Some(user_id)) => user_id,
        Ok(None) => {
            return Ok(manager_change_error(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ));
        }
        Err(_) => {
            return Ok(manager_change_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let target_user_id = match path_id(cx, "user_id") {
        Some(value) if value > 0 => value,
        _ => {
            return Ok(manager_change_error(
                StatusCode::BAD_REQUEST,
                "invalid_user_id",
            ));
        }
    };
    if input.clear_manager == input.manager_id.is_some() {
        return Ok(manager_change_error(
            StatusCode::BAD_REQUEST,
            "invalid_manager_change",
        ));
    }
    let new_manager_id = if input.clear_manager {
        None
    } else {
        input.manager_id
    };
    let mut service = ManagerChangeService::new(
        D1AuthorizationRepository::new(cx),
        D1ManagerChangeRepository::new(cx),
    );
    match service
        .change(
            actor_id,
            target_user_id,
            new_manager_id,
            input.reason.as_deref(),
            now_ms(),
        )
        .await
    {
        Ok(()) => Ok((
            StatusCode::OK,
            Json(ManagerChangeResponse {
                ok: true,
                error: None,
                user_id: Some(target_user_id),
                manager_id: new_manager_id,
            }),
        )),
        Err(error) => {
            let (status, code) = match error {
                ManagerChangeError::InvalidIdentifier => {
                    (StatusCode::BAD_REQUEST, "invalid_manager_change")
                }
                ManagerChangeError::InvalidReason => {
                    (StatusCode::BAD_REQUEST, "invalid_manager_change_reason")
                }
                ManagerChangeError::Forbidden => (StatusCode::FORBIDDEN, "permission_denied"),
                ManagerChangeError::InvalidAuthorizationContext
                | ManagerChangeError::InvalidRelation(ManagerRelationError::UnknownUser)
                | ManagerChangeError::InvalidRelation(ManagerRelationError::UnknownManager) => {
                    (StatusCode::NOT_FOUND, "user_or_manager_not_found")
                }
                ManagerChangeError::InvalidRelation(
                    ManagerRelationError::CycleDetected | ManagerRelationError::ExistingCycle,
                )
                | ManagerChangeError::Conflict => {
                    (StatusCode::CONFLICT, "manager_relation_conflict")
                }
                ManagerChangeError::StorageUnavailable => (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "organization_service_unavailable",
                ),
            };
            Ok(manager_change_error(status, code))
        }
    }
}

/// 成员关系变更响应。
#[derive(Debug, Serialize)]
pub struct MembershipMutationResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 成员关系所属资源类型。
    pub scope_type: Option<&'static str>,
    /// 团队或项目 ID。
    pub scope_id: Option<i64>,
    /// 成员用户 ID。
    pub user_id: Option<i64>,
    /// 成员关系当前状态。
    pub status: Option<&'static str>,
    /// 最近一次加入时间。
    pub joined_at: Option<i64>,
    /// 最近一次退出时间。
    pub left_at: Option<i64>,
}

fn membership_mutation_error(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<MembershipMutationResponse>) {
    (
        status,
        Json(MembershipMutationResponse {
            ok: false,
            error: Some(error),
            scope_type: None,
            scope_id: None,
            user_id: None,
            status: None,
            joined_at: None,
            left_at: None,
        }),
    )
}

fn membership_mutation_success(
    record: MembershipRecord,
) -> (StatusCode, Json<MembershipMutationResponse>) {
    let (scope_type, scope_id) = match record.scope {
        ResourceScope::Team(id) => ("team", id),
        ResourceScope::Project(id) => ("project", id),
        ResourceScope::Global => unreachable!("成员关系不允许 Global Scope"),
    };
    (
        StatusCode::OK,
        Json(MembershipMutationResponse {
            ok: true,
            error: None,
            scope_type: Some(scope_type),
            scope_id: Some(scope_id),
            user_id: Some(record.user_id),
            status: Some(record.status.as_str()),
            joined_at: Some(record.joined_at),
            left_at: record.left_at,
        }),
    )
}

async fn mutate_membership(
    cx: &Cx,
    scope: ResourceScope,
    target_user_id: i64,
    add: bool,
) -> Result<(StatusCode, Json<MembershipMutationResponse>)> {
    let actor_id = match current_user_id(cx).await {
        Ok(Some(user_id)) => user_id,
        Ok(None) => {
            return Ok(membership_mutation_error(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ));
        }
        Err(_) => {
            return Ok(membership_mutation_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let mut service = MembershipManagementService::new(
        D1AuthorizationRepository::new(cx),
        D1MembershipRepository::new(cx),
    );
    let now = now_ms();
    let result = match (scope, add) {
        (ResourceScope::Team(team_id), true) => {
            service
                .add_team_member(actor_id, team_id, target_user_id, now)
                .await
        }
        (ResourceScope::Team(team_id), false) => {
            service
                .remove_team_member(actor_id, team_id, target_user_id, now)
                .await
        }
        (ResourceScope::Project(project_id), true) => {
            service
                .add_project_member(actor_id, project_id, target_user_id, now)
                .await
        }
        (ResourceScope::Project(project_id), false) => {
            service
                .remove_project_member(actor_id, project_id, target_user_id, now)
                .await
        }
        (ResourceScope::Global, _) => {
            return Ok(membership_mutation_error(
                StatusCode::BAD_REQUEST,
                "invalid_membership_scope",
            ));
        }
    };
    match result {
        Ok(record) => Ok(membership_mutation_success(record)),
        Err(error) => {
            let (status, code) = match error {
                MembershipManagementError::InvalidIdentifier => {
                    (StatusCode::BAD_REQUEST, "invalid_membership_request")
                }
                MembershipManagementError::Forbidden => {
                    (StatusCode::FORBIDDEN, "permission_denied")
                }
                MembershipManagementError::InvalidAuthorizationContext
                | MembershipManagementError::NotFoundOrConflict => {
                    (StatusCode::NOT_FOUND, "membership_not_found")
                }
                MembershipManagementError::StorageUnavailable => (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "organization_service_unavailable",
                ),
            };
            Ok(membership_mutation_error(status, code))
        }
    }
}

/// 将用户加入或重新加入团队；不会自动授予团队角色或恢复项目关系。
#[route(PUT "/api/teams/{team_id}/members/{user_id}")]
pub async fn add_team_member(cx: &Cx) -> Result<(StatusCode, Json<MembershipMutationResponse>)> {
    let team_id = match path_id(cx, "team_id") {
        Some(value) if value > 0 => value,
        _ => {
            return Ok(membership_mutation_error(
                StatusCode::BAD_REQUEST,
                "invalid_team_id",
            ));
        }
    };
    let user_id = match path_id(cx, "user_id") {
        Some(value) if value > 0 => value,
        _ => {
            return Ok(membership_mutation_error(
                StatusCode::BAD_REQUEST,
                "invalid_user_id",
            ));
        }
    };
    mutate_membership(cx, ResourceScope::Team(team_id), user_id, true).await
}

/// 将用户移出团队，并在同一数据库语句内级联终止其全部项目 Scope 授权。
#[route(DELETE "/api/teams/{team_id}/members/{user_id}")]
pub async fn remove_team_member(cx: &Cx) -> Result<(StatusCode, Json<MembershipMutationResponse>)> {
    let team_id = match path_id(cx, "team_id") {
        Some(value) if value > 0 => value,
        _ => {
            return Ok(membership_mutation_error(
                StatusCode::BAD_REQUEST,
                "invalid_team_id",
            ));
        }
    };
    let user_id = match path_id(cx, "user_id") {
        Some(value) if value > 0 => value,
        _ => {
            return Ok(membership_mutation_error(
                StatusCode::BAD_REQUEST,
                "invalid_user_id",
            ));
        }
    };
    mutate_membership(cx, ResourceScope::Team(team_id), user_id, false).await
}

/// 将已加入所属团队的用户加入或重新加入项目。
#[route(PUT "/api/projects/{project_id}/members/{user_id}")]
pub async fn add_project_member(cx: &Cx) -> Result<(StatusCode, Json<MembershipMutationResponse>)> {
    let project_id = match path_id(cx, "project_id") {
        Some(value) if value > 0 => value,
        _ => {
            return Ok(membership_mutation_error(
                StatusCode::BAD_REQUEST,
                "invalid_project_id",
            ));
        }
    };
    let user_id = match path_id(cx, "user_id") {
        Some(value) if value > 0 => value,
        _ => {
            return Ok(membership_mutation_error(
                StatusCode::BAD_REQUEST,
                "invalid_user_id",
            ));
        }
    };
    mutate_membership(cx, ResourceScope::Project(project_id), user_id, true).await
}

/// 将用户移出项目并终止该项目 Scope 下的角色与代理授权。
#[route(DELETE "/api/projects/{project_id}/members/{user_id}")]
pub async fn remove_project_member(
    cx: &Cx,
) -> Result<(StatusCode, Json<MembershipMutationResponse>)> {
    let project_id = match path_id(cx, "project_id") {
        Some(value) if value > 0 => value,
        _ => {
            return Ok(membership_mutation_error(
                StatusCode::BAD_REQUEST,
                "invalid_project_id",
            ));
        }
    };
    let user_id = match path_id(cx, "user_id") {
        Some(value) if value > 0 => value,
        _ => {
            return Ok(membership_mutation_error(
                StatusCode::BAD_REQUEST,
                "invalid_user_id",
            ));
        }
    };
    mutate_membership(cx, ResourceScope::Project(project_id), user_id, false).await
}
