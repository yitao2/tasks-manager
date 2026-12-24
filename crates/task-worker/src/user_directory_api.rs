//! 公司账号和直属下级账号只读目录 API。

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

use crate::identity_repository::authenticate_current_session;
use teamwork_identity_domain::SessionPurpose;

#[query_params(error = bad_request)]
struct AdminUserDirectoryQuery {
    status: Option<String>,
    q: Option<String>,
    cursor_id: Option<i64>,
    limit: Option<u32>,
}

#[query_params(error = bad_request)]
struct ManagerUserDirectoryQuery {
    team_id: Option<i64>,
    status: Option<String>,
    q: Option<String>,
    cursor_id: Option<i64>,
    limit: Option<u32>,
}

/// 公司账号目录中的非敏感账号信息。
#[derive(Clone, Debug, Serialize)]
pub struct UserDirectoryView {
    /// 用户 ID。
    pub id: i64,
    /// 登录账号。
    pub username: String,
    /// 用户显示名称。
    pub display_name: String,
    /// 账号生命周期状态。
    pub status: String,
    /// 直属上级用户 ID。
    pub manager_id: Option<i64>,
    /// 账号创建时间，UTC Unix 毫秒。
    pub created_at: i64,
}

/// 账号目录查询响应。
#[derive(Debug, Serialize)]
pub struct UserDirectoryListResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 当前页账号列表。
    pub users: Vec<UserDirectoryView>,
    /// 下一页游标；为空表示没有下一页。
    pub next_cursor_id: Option<i64>,
}

#[derive(Deserialize)]
struct UserDirectoryRow {
    id: i64,
    username: String,
    display_name: String,
    status: String,
    manager_id: Option<i64>,
    created_at: i64,
}

impl From<UserDirectoryRow> for UserDirectoryView {
    fn from(row: UserDirectoryRow) -> Self {
        Self {
            id: row.id,
            username: row.username,
            display_name: row.display_name,
            status: row.status,
            manager_id: row.manager_id,
            created_at: row.created_at,
        }
    }
}

#[derive(Deserialize)]
struct PermissionRow {
    allowed: i64,
}

struct DirectoryFilters {
    status: Option<String>,
    search: Option<String>,
    cursor_id: Option<i64>,
    page_size: usize,
}

fn optional_text(value: Option<&str>) -> D1Type<'_> {
    match value {
        Some(value) => D1Type::Text(value),
        None => D1Type::Null,
    }
}

fn error_response(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<UserDirectoryListResponse>) {
    (
        status,
        Json(UserDirectoryListResponse {
            ok: false,
            error: Some(error),
            users: Vec::new(),
            next_cursor_id: None,
        }),
    )
}

fn normalize_filters(
    status: Option<String>,
    query: Option<String>,
    cursor_id: Option<i64>,
    limit: Option<u32>,
) -> std::result::Result<DirectoryFilters, &'static str> {
    let status = status.filter(|value| !value.is_empty());
    if status
        .as_deref()
        .is_some_and(|value| !matches!(value, "pending" | "active" | "disabled" | "archived"))
    {
        return Err("invalid_user_status");
    }
    let search = query
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    if search.as_ref().is_some_and(|value| value.len() > 100) {
        return Err("user_search_too_long");
    }
    if cursor_id.is_some_and(|value| value <= 0) {
        return Err("invalid_user_cursor");
    }
    if limit.is_some_and(|value| !(1..=100).contains(&value)) {
        return Err("invalid_user_limit");
    }
    Ok(DirectoryFilters {
        status,
        search,
        cursor_id,
        page_size: usize::try_from(limit.unwrap_or(50)).unwrap_or(50),
    })
}

fn page_response(
    mut rows: Vec<UserDirectoryRow>,
    page_size: usize,
) -> (StatusCode, Json<UserDirectoryListResponse>) {
    let has_more = rows.len() > page_size;
    if has_more {
        rows.pop();
    }
    let users = rows
        .into_iter()
        .map(UserDirectoryView::from)
        .collect::<Vec<_>>();
    let next_cursor_id = if has_more {
        users.last().map(|user| user.id)
    } else {
        None
    };
    (
        StatusCode::OK,
        Json(UserDirectoryListResponse {
            ok: true,
            error: None,
            users,
            next_cursor_id,
        }),
    )
}

/// 检查操作者是否在指定有效团队中持有直接 user:read:team 权限。
async fn has_team_user_read_permission(cx: &Cx, actor_id: i64, team_id: i64) -> Result<bool> {
    let actor_value = actor_id.to_string();
    let team_value = team_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let team = D1Type::Text(team_value.as_str());
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let statement = db
        .prepare(
            r#"SELECT 1 AS allowed
           FROM users actor
           JOIN teams target_team
             ON target_team.id = ?2 AND target_team.status = 'active'
           JOIN team_members actor_membership
             ON actor_membership.team_id = target_team.id
            AND actor_membership.user_id = actor.id
            AND actor_membership.status = 'active'
           JOIN user_roles actor_role
             ON actor_role.user_id = actor.id
            AND actor_role.scope_type = 'team'
            AND actor_role.scope_id = target_team.id
            AND actor_role.revoked_at IS NULL
           JOIN role_permissions role_mapping ON role_mapping.role_id = actor_role.role_id
           JOIN permissions permission ON permission.id = role_mapping.permission_id
           WHERE actor.id = ?1 AND actor.status = 'active'
             AND permission.permission_key = 'user:read:team'
           LIMIT 1"#,
        )
        .bind_refs([&actor, &team])?;
    let row = statement.first::<PermissionRow>(None).into_send().await?;
    Ok(row.is_some_and(|row| row.allowed == 1))
}

/// 在账号详情所有关联读取结束后，重新确认直属下级与团队权限仍然有效。
async fn has_active_manager_user_detail_scope(
    cx: &Cx,
    actor_id: i64,
    target_user_id: i64,
    team_id: i64,
) -> Result<bool> {
    let actor_value = actor_id.to_string();
    let target_value = target_user_id.to_string();
    let team_value = team_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let target = D1Type::Text(target_value.as_str());
    let team = D1Type::Text(team_value.as_str());
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let statement = db
        .prepare(include_str!(
            "../../identity-domain/queries/manager_user_detail_scope.sql"
        ))
        .bind_refs([&actor, &target, &team])?;
    let row = statement.first::<PermissionRow>(None).into_send().await?;
    Ok(row.is_some_and(|row| row.allowed == 1))
}

/// 系统管理员读取全公司账号目录；筛选与分页均在数据库内执行。
#[route(GET "/api/admin/users")]
pub async fn list_admin_users(cx: &Cx) -> Result<(StatusCode, Json<UserDirectoryListResponse>)> {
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
    match super::audit_api::has_global_audit_permission(cx, session.user_id, "user:read:all").await
    {
        Ok(true) => {}
        Ok(false) => return Ok(error_response(StatusCode::FORBIDDEN, "permission_denied")),
        Err(_) => {
            return Ok(error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_directory_unavailable",
            ));
        }
    }

    let query = query_params::<AdminUserDirectoryQuery>(cx)?;
    let filters = match normalize_filters(
        query.status.clone(),
        query.q.clone(),
        query.cursor_id,
        query.limit,
    ) {
        Ok(filters) => filters,
        Err(error) => return Ok(error_response(StatusCode::BAD_REQUEST, error)),
    };
    let actor_value = session.user_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let status = optional_text(filters.status.as_deref());
    let search = optional_text(filters.search.as_deref());
    let cursor_value = filters.cursor_id.map(|value| value.to_string());
    let cursor = optional_text(cursor_value.as_deref());
    let limit_value = filters.page_size.saturating_add(1).to_string();
    let limit = D1Type::Text(limit_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_directory_unavailable",
            ));
        }
    };
    let statement = match db
        .prepare(include_str!(
            "../../task-domain/queries/user_directory_admin.sql"
        ))
        .bind_refs([&actor, &status, &search, &cursor, &limit])
    {
        Ok(statement) => statement,
        Err(_) => {
            return Ok(error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_directory_unavailable",
            ));
        }
    };
    let result = match statement.all().into_send().await {
        Ok(result) => result,
        Err(_) => {
            return Ok(error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_directory_unavailable",
            ));
        }
    };
    let rows = match result.results::<UserDirectoryRow>() {
        Ok(rows) => rows,
        Err(_) => {
            return Ok(error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_directory_unavailable",
            ));
        }
    };
    Ok(page_response(rows, filters.page_size))
}

/// 团队管理者只读取自己直接管理且同属指定授权团队的下级账号。
#[route(GET "/api/manager/users")]
pub async fn list_manager_users(cx: &Cx) -> Result<(StatusCode, Json<UserDirectoryListResponse>)> {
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
    let query = query_params::<ManagerUserDirectoryQuery>(cx)?;
    let team_id = match query.team_id {
        Some(value) if value > 0 => value,
        _ => return Ok(error_response(StatusCode::BAD_REQUEST, "invalid_team_id")),
    };
    let filters = match normalize_filters(
        query.status.clone(),
        query.q.clone(),
        query.cursor_id,
        query.limit,
    ) {
        Ok(filters) => filters,
        Err(error) => return Ok(error_response(StatusCode::BAD_REQUEST, error)),
    };
    match has_team_user_read_permission(cx, session.user_id, team_id).await {
        Ok(true) => {}
        Ok(false) => return Ok(error_response(StatusCode::FORBIDDEN, "permission_denied")),
        Err(_) => {
            return Ok(error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_directory_unavailable",
            ));
        }
    }

    let actor_value = session.user_id.to_string();
    let team_value = team_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let team = D1Type::Text(team_value.as_str());
    let status = optional_text(filters.status.as_deref());
    let search = optional_text(filters.search.as_deref());
    let cursor_value = filters.cursor_id.map(|value| value.to_string());
    let cursor = optional_text(cursor_value.as_deref());
    let limit_value = filters.page_size.saturating_add(1).to_string();
    let limit = D1Type::Text(limit_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_directory_unavailable",
            ));
        }
    };
    let statement = match db
        .prepare(include_str!(
            "../../task-domain/queries/user_directory_manager.sql"
        ))
        .bind_refs([&actor, &team, &status, &search, &cursor, &limit])
    {
        Ok(statement) => statement,
        Err(_) => {
            return Ok(error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_directory_unavailable",
            ));
        }
    };
    let result = match statement.all().into_send().await {
        Ok(result) => result,
        Err(_) => {
            return Ok(error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_directory_unavailable",
            ));
        }
    };
    let rows = match result.results::<UserDirectoryRow>() {
        Ok(rows) => rows,
        Err(_) => {
            return Ok(error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_directory_unavailable",
            ));
        }
    };
    Ok(page_response(rows, filters.page_size))
}

/// 用户详情中的团队成员关系。
#[derive(Debug, Serialize)]
pub struct UserTeamMembershipDetail {
    /// 团队 ID。
    pub team_id: i64,
    /// 团队名称。
    pub team_name: String,
    /// 成员关系状态。
    pub status: String,
    /// 加入时间，UTC Unix 毫秒。
    pub joined_at: i64,
    /// 移出时间；当前仍为成员时为空。
    pub left_at: Option<i64>,
}

/// 用户详情中的项目成员关系。
#[derive(Debug, Serialize)]
pub struct UserProjectMembershipDetail {
    /// 项目 ID。
    pub project_id: i64,
    /// 项目名称。
    pub project_name: String,
    /// 所属团队 ID。
    pub team_id: i64,
    /// 项目成员关系状态。
    pub status: String,
    /// 加入时间，UTC Unix 毫秒。
    pub joined_at: i64,
    /// 移出时间；当前仍为成员时为空。
    pub left_at: Option<i64>,
}

/// 用户详情中的角色授予记录；不包含权限 Secret 或 Session 信息。
#[derive(Debug, Serialize)]
pub struct UserRoleAssignmentDetail {
    /// 角色稳定标识。
    pub role_key: String,
    /// 角色显示名称。
    pub role_name: String,
    /// 资源范围类型。
    pub scope_type: String,
    /// 资源范围 ID；全局角色为空。
    pub scope_id: Option<i64>,
    /// 授予时间，UTC Unix 毫秒。
    pub granted_at: i64,
    /// 撤销时间；仍有效时为空。
    pub revoked_at: Option<i64>,
}

/// 系统管理员可见的非敏感用户详情。
#[derive(Debug, Serialize)]
pub struct UserAccountDetail {
    /// 用户 ID。
    pub id: i64,
    /// 登录用户名。
    pub username: String,
    /// 联系邮箱；仅全局账号读取权限可见。
    pub email: Option<String>,
    /// 用户显示名称。
    pub display_name: String,
    /// 账号生命周期状态。
    pub status: String,
    /// 直属上级用户 ID。
    pub manager_id: Option<i64>,
    /// 创建该账号的用户 ID；首位管理员初始化时为空。
    pub created_by: Option<i64>,
    /// 账号创建时间，UTC Unix 毫秒。
    pub created_at: i64,
    /// 团队成员关系（包含历史关系）。
    pub teams: Vec<UserTeamMembershipDetail>,
    /// 项目成员关系（包含历史关系）。
    pub projects: Vec<UserProjectMembershipDetail>,
    /// 角色授予记录（包含已撤销记录）。
    pub roles: Vec<UserRoleAssignmentDetail>,
}

/// 用户详情 API 响应。
#[derive(Debug, Serialize)]
pub struct UserAccountDetailResponse {
    /// 操作是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 账号详情；失败时为空。
    pub user: Option<UserAccountDetail>,
}

#[derive(Deserialize)]
struct UserAccountDetailRow {
    id: i64,
    username: String,
    email: Option<String>,
    display_name: String,
    status: String,
    manager_id: Option<i64>,
    created_by: Option<i64>,
    created_at: i64,
}

#[derive(Deserialize)]
struct UserTeamMembershipRow {
    team_id: i64,
    team_name: String,
    status: String,
    joined_at: i64,
    left_at: Option<i64>,
}

#[derive(Deserialize)]
struct UserProjectMembershipRow {
    project_id: i64,
    project_name: String,
    team_id: i64,
    status: String,
    joined_at: i64,
    left_at: Option<i64>,
}

#[derive(Deserialize)]
struct UserRoleAssignmentRow {
    role_key: String,
    role_name: String,
    scope_type: String,
    scope_id: Option<i64>,
    granted_at: i64,
    revoked_at: Option<i64>,
}

fn user_detail_error(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<UserAccountDetailResponse>) {
    (
        status,
        Json(UserAccountDetailResponse {
            ok: false,
            error: Some(error),
            user: None,
        }),
    )
}

fn requested_user_id(cx: &Cx) -> Option<i64> {
    raw_path_params(cx).find_map(|(parameter, value)| {
        (parameter == "user_id")
            .then(|| value.as_str().parse::<i64>().ok())
            .flatten()
            .filter(|value| *value > 0)
    })
}

/// 系统管理员读取单个账号的资料、组织关系和角色记录。
///
/// 仅要求全局 user:read:all；不返回 password_hash、auth_version、Session 或一次性密码。
#[route(GET "/api/admin/users/{user_id}")]
pub async fn get_admin_user_detail(
    cx: &Cx,
) -> Result<(StatusCode, Json<UserAccountDetailResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok(user_detail_error(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ));
        }
        Err(_) => {
            return Ok(user_detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };

    match super::audit_api::has_global_audit_permission(cx, session.user_id, "user:read:all").await
    {
        Ok(true) => {}
        Ok(false) => {
            return Ok(user_detail_error(
                StatusCode::FORBIDDEN,
                "permission_denied",
            ));
        }
        Err(_) => {
            return Ok(user_detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_detail_unavailable",
            ));
        }
    }

    let Some(target_user_id) = requested_user_id(cx) else {
        return Ok(user_detail_error(
            StatusCode::BAD_REQUEST,
            "invalid_user_id",
        ));
    };
    let target_value = target_user_id.to_string();
    let actor_value = session.user_id.to_string();
    let target = D1Type::Text(target_value.as_str());
    let actor = D1Type::Text(actor_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(user_detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_detail_unavailable",
            ));
        }
    };

    let user = match db
        .prepare(
            "SELECT target.id, target.username, target.email, target.display_name, target.status, target.manager_id, target.created_by, target.created_at FROM users target WHERE target.id = ?1 AND EXISTS (SELECT 1 FROM users actor JOIN user_roles actor_role ON actor_role.user_id = actor.id AND actor_role.scope_type = 'global' AND actor_role.scope_id IS NULL AND actor_role.revoked_at IS NULL JOIN roles actor_role_definition ON actor_role_definition.id = actor_role.role_id JOIN role_permissions actor_permission ON actor_permission.role_id = actor_role_definition.id JOIN permissions permission_definition ON permission_definition.id = actor_permission.permission_id WHERE actor.id = ?2 AND actor.status = 'active' AND actor_role_definition.role_key = 'system_admin' AND permission_definition.permission_key = 'user:read:all') LIMIT 1",
        )
        .bind_refs([&target, &actor])
    {
        Ok(statement) => match statement.first::<UserAccountDetailRow>(None).into_send().await {
            Ok(Some(row)) => row,
            Ok(None) => {
                return Ok(user_detail_error(StatusCode::NOT_FOUND, "user_not_found"));
            }
            Err(_) => {
                return Ok(user_detail_error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "user_detail_unavailable",
                ));
            }
        },
        Err(_) => {
            return Ok(user_detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_detail_unavailable",
            ));
        }
    };

    let team_rows = match db
        .prepare(
            "SELECT tm.team_id, t.name AS team_name, tm.status, tm.joined_at, tm.left_at FROM team_members tm JOIN teams t ON t.id = tm.team_id WHERE tm.user_id = ?1 ORDER BY tm.team_id",
        )
        .bind_refs([&target])
    {
        Ok(statement) => match statement.all().into_send().await {
            Ok(result) => match result.results::<UserTeamMembershipRow>() {
                Ok(rows) => rows,
                Err(_) => {
                    return Ok(user_detail_error(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "user_detail_unavailable",
                    ));
                }
            },
            Err(_) => {
                return Ok(user_detail_error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "user_detail_unavailable",
                ));
            }
        },
        Err(_) => {
            return Ok(user_detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_detail_unavailable",
            ));
        }
    };

    let project_rows = match db
        .prepare(
            "SELECT pm.project_id, p.name AS project_name, p.team_id, pm.status, pm.joined_at, pm.left_at FROM project_members pm JOIN projects p ON p.id = pm.project_id WHERE pm.user_id = ?1 ORDER BY pm.project_id",
        )
        .bind_refs([&target])
    {
        Ok(statement) => match statement.all().into_send().await {
            Ok(result) => match result.results::<UserProjectMembershipRow>() {
                Ok(rows) => rows,
                Err(_) => {
                    return Ok(user_detail_error(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "user_detail_unavailable",
                    ));
                }
            },
            Err(_) => {
                return Ok(user_detail_error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "user_detail_unavailable",
                ));
            }
        },
        Err(_) => {
            return Ok(user_detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_detail_unavailable",
            ));
        }
    };

    let role_rows = match db
        .prepare(
            "SELECT r.role_key, r.name AS role_name, ur.scope_type, ur.scope_id, ur.created_at AS granted_at, ur.revoked_at FROM user_roles ur JOIN roles r ON r.id = ur.role_id WHERE ur.user_id = ?1 ORDER BY ur.created_at, ur.id",
        )
        .bind_refs([&target])
    {
        Ok(statement) => match statement.all().into_send().await {
            Ok(result) => match result.results::<UserRoleAssignmentRow>() {
                Ok(rows) => rows,
                Err(_) => {
                    return Ok(user_detail_error(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "user_detail_unavailable",
                    ));
                }
            },
            Err(_) => {
                return Ok(user_detail_error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "user_detail_unavailable",
                ));
            }
        },
        Err(_) => {
            return Ok(user_detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_detail_unavailable",
            ));
        }
    };

    // 团队、项目和角色记录分开读取；发送响应前再次检查系统管理员权限仍然有效。
    match super::audit_api::has_global_audit_permission(cx, session.user_id, "user:read:all").await {
        Ok(true) => {}
        Ok(false) => {
            return Ok(user_detail_error(
                StatusCode::FORBIDDEN,
                "permission_denied",
            ));
        }
        Err(_) => {
            return Ok(user_detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_detail_unavailable",
            ));
        }
    }

    Ok((
        StatusCode::OK,
        Json(UserAccountDetailResponse {
            ok: true,
            error: None,
            user: Some(UserAccountDetail {
                id: user.id,
                username: user.username,
                email: user.email,
                display_name: user.display_name,
                status: user.status,
                manager_id: user.manager_id,
                created_by: user.created_by,
                created_at: user.created_at,
                teams: team_rows
                    .into_iter()
                    .map(|row| UserTeamMembershipDetail {
                        team_id: row.team_id,
                        team_name: row.team_name,
                        status: row.status,
                        joined_at: row.joined_at,
                        left_at: row.left_at,
                    })
                    .collect(),
                projects: project_rows
                    .into_iter()
                    .map(|row| UserProjectMembershipDetail {
                        project_id: row.project_id,
                        project_name: row.project_name,
                        team_id: row.team_id,
                        status: row.status,
                        joined_at: row.joined_at,
                        left_at: row.left_at,
                    })
                    .collect(),
                roles: role_rows
                    .into_iter()
                    .map(|row| UserRoleAssignmentDetail {
                        role_key: row.role_key,
                        role_name: row.role_name,
                        scope_type: row.scope_type,
                        scope_id: row.scope_id,
                        granted_at: row.granted_at,
                        revoked_at: row.revoked_at,
                    })
                    .collect(),
            }),
        }),
    ))
}

/// 团队管理者读取自己授权团队内直属下级的详情。
///
/// 不返回邮箱、全局角色和其他团队/项目关系；team_id 必须明确提供并由服务端重新检查。
#[route(GET "/api/manager/users/{user_id}")]
pub async fn get_manager_user_detail(
    cx: &Cx,
) -> Result<(StatusCode, Json<UserAccountDetailResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok(user_detail_error(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ));
        }
        Err(_) => {
            return Ok(user_detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };

    let Some(target_user_id) = requested_user_id(cx) else {
        return Ok(user_detail_error(
            StatusCode::BAD_REQUEST,
            "invalid_user_id",
        ));
    };
    let query = query_params::<ManagerUserDirectoryQuery>(cx)?;
    let Some(team_id) = query.team_id.filter(|value| *value > 0) else {
        return Ok(user_detail_error(
            StatusCode::BAD_REQUEST,
            "invalid_team_id",
        ));
    };

    match has_team_user_read_permission(cx, session.user_id, team_id).await {
        Ok(true) => {}
        Ok(false) => {
            return Ok(user_detail_error(
                StatusCode::FORBIDDEN,
                "permission_denied",
            ));
        }
        Err(_) => {
            return Ok(user_detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_detail_unavailable",
            ));
        }
    }

    let target_value = target_user_id.to_string();
    let team_value = team_id.to_string();
    let actor_value = session.user_id.to_string();
    let target = D1Type::Text(target_value.as_str());
    let team = D1Type::Text(team_value.as_str());
    let actor = D1Type::Text(actor_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(user_detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_detail_unavailable",
            ));
        }
    };

    // 写查询时再次限定 active actor、直属上级、同团队有效成员和 team Scope 读取权限。
    let user = match db
        .prepare(
            "SELECT target.id, target.username, NULL AS email, target.display_name, target.status, target.manager_id, target.created_by, target.created_at FROM users actor JOIN teams target_team ON target_team.id = ?2 AND target_team.status = 'active' JOIN team_members actor_membership ON actor_membership.team_id = target_team.id AND actor_membership.user_id = actor.id AND actor_membership.status = 'active' JOIN users target ON target.id = ?1 AND target.manager_id = actor.id AND target.status = 'active' JOIN team_members target_membership ON target_membership.team_id = target_team.id AND target_membership.user_id = target.id AND target_membership.status = 'active' WHERE actor.id = ?3 AND actor.status = 'active' AND EXISTS (SELECT 1 FROM user_roles actor_role JOIN role_permissions role_mapping ON role_mapping.role_id = actor_role.role_id JOIN permissions permission ON permission.id = role_mapping.permission_id WHERE actor_role.user_id = actor.id AND actor_role.scope_type = 'team' AND actor_role.scope_id = target_team.id AND actor_role.revoked_at IS NULL AND permission.permission_key = 'user:read:team') LIMIT 1",
        )
        .bind_refs([&target, &team, &actor])
    {
        Ok(statement) => match statement.first::<UserAccountDetailRow>(None).into_send().await {
            Ok(Some(row)) => row,
            Ok(None) => {
                return Ok(user_detail_error(StatusCode::NOT_FOUND, "user_not_found"));
            }
            Err(_) => {
                return Ok(user_detail_error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "user_detail_unavailable",
                ));
            }
        },
        Err(_) => {
            return Ok(user_detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_detail_unavailable",
            ));
        }
    };

    let team_rows = match db
        .prepare(
            "SELECT tm.team_id, t.name AS team_name, tm.status, tm.joined_at, tm.left_at FROM team_members tm JOIN teams t ON t.id = tm.team_id WHERE tm.user_id = ?1 AND tm.team_id = ?2 ORDER BY tm.team_id",
        )
        .bind_refs([&target, &team])
    {
        Ok(statement) => match statement.all().into_send().await {
            Ok(result) => match result.results::<UserTeamMembershipRow>() {
                Ok(rows) => rows,
                Err(_) => {
                    return Ok(user_detail_error(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "user_detail_unavailable",
                    ));
                }
            },
            Err(_) => {
                return Ok(user_detail_error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "user_detail_unavailable",
                ));
            }
        },
        Err(_) => {
            return Ok(user_detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_detail_unavailable",
            ));
        }
    };

    let project_rows = match db
        .prepare(
            "SELECT pm.project_id, p.name AS project_name, p.team_id, pm.status, pm.joined_at, pm.left_at FROM project_members pm JOIN projects p ON p.id = pm.project_id WHERE pm.user_id = ?1 AND p.team_id = ?2 ORDER BY pm.project_id",
        )
        .bind_refs([&target, &team])
    {
        Ok(statement) => match statement.all().into_send().await {
            Ok(result) => match result.results::<UserProjectMembershipRow>() {
                Ok(rows) => rows,
                Err(_) => {
                    return Ok(user_detail_error(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "user_detail_unavailable",
                    ));
                }
            },
            Err(_) => {
                return Ok(user_detail_error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "user_detail_unavailable",
                ));
            }
        },
        Err(_) => {
            return Ok(user_detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_detail_unavailable",
            ));
        }
    };

    // 只返回当前团队及其项目 Scope 的角色；其他团队和 global role 不可见。
    let role_rows = match db
        .prepare(
            "SELECT r.role_key, r.name AS role_name, ur.scope_type, ur.scope_id, ur.created_at AS granted_at, ur.revoked_at FROM user_roles ur JOIN roles r ON r.id = ur.role_id WHERE ur.user_id = ?1 AND ((ur.scope_type = 'team' AND ur.scope_id = ?2) OR (ur.scope_type = 'project' AND EXISTS (SELECT 1 FROM projects scoped_project WHERE scoped_project.id = ur.scope_id AND scoped_project.team_id = ?2))) ORDER BY ur.created_at, ur.id",
        )
        .bind_refs([&target, &team])
    {
        Ok(statement) => match statement.all().into_send().await {
            Ok(result) => match result.results::<UserRoleAssignmentRow>() {
                Ok(rows) => rows,
                Err(_) => {
                    return Ok(user_detail_error(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "user_detail_unavailable",
                    ));
                }
            },
            Err(_) => {
                return Ok(user_detail_error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "user_detail_unavailable",
                ));
            }
        },
        Err(_) => {
            return Ok(user_detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_detail_unavailable",
            ));
        }
    };

    // 关联查询分多次执行；响应发送前再次验证权限、团队成员关系和直属上级关系。
    match has_active_manager_user_detail_scope(cx, session.user_id, target_user_id, team_id).await {
        Ok(true) => {}
        Ok(false) => {
            return Ok(user_detail_error(
                StatusCode::NOT_FOUND,
                "user_not_found",
            ));
        }
        Err(_) => {
            return Ok(user_detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "user_detail_unavailable",
            ));
        }
    }

    Ok((
        StatusCode::OK,
        Json(UserAccountDetailResponse {
            ok: true,
            error: None,
            user: Some(UserAccountDetail {
                id: user.id,
                username: user.username,
                email: None,
                display_name: user.display_name,
                status: user.status,
                manager_id: user.manager_id,
                created_by: user.created_by,
                created_at: user.created_at,
                teams: team_rows
                    .into_iter()
                    .map(|row| UserTeamMembershipDetail {
                        team_id: row.team_id,
                        team_name: row.team_name,
                        status: row.status,
                        joined_at: row.joined_at,
                        left_at: row.left_at,
                    })
                    .collect(),
                projects: project_rows
                    .into_iter()
                    .map(|row| UserProjectMembershipDetail {
                        project_id: row.project_id,
                        project_name: row.project_name,
                        team_id: row.team_id,
                        status: row.status,
                        joined_at: row.joined_at,
                        left_at: row.left_at,
                    })
                    .collect(),
                roles: role_rows
                    .into_iter()
                    .map(|row| UserRoleAssignmentDetail {
                        role_key: row.role_key,
                        role_name: row.role_name,
                        scope_type: row.scope_type,
                        scope_id: row.scope_id,
                        granted_at: row.granted_at,
                        revoked_at: row.revoked_at,
                    })
                    .collect(),
            }),
        }),
    ))
}
