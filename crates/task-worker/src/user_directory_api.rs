//! 公司账号和直属下级账号只读目录 API。

use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, query_params, route},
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
