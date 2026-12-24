use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, path_param, route},
};
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use crate::identity_repository::authenticate_current_session;
use teamwork_identity_domain::SessionPurpose;

path_param!(task_id: i64);

/// 任务详情视图。
#[derive(Debug, Serialize)]
pub struct TaskDetailView {
    /// 任务数据库 ID。
    pub id: i64,
    /// 面向用户展示的任务编号。
    pub task_no: String,
    /// 任务标题。
    pub title: String,
    /// 任务描述。
    pub description: Option<String>,
    /// 所属团队 ID。
    pub team_id: i64,
    /// 所属团队名称。
    pub team_name: String,
    /// 所属项目 ID。
    pub project_id: Option<i64>,
    /// 所属项目名称。
    pub project_name: Option<String>,
    /// 创建人用户 ID。
    pub creator_id: i64,
    /// 创建人显示名称。
    pub creator_name: String,
    /// 当前负责人用户 ID。
    pub assignee_id: i64,
    /// 当前负责人显示名称。
    pub assignee_name: String,
    /// 任务创建来源。
    pub source: String,
    /// 当前任务状态。
    pub status: String,
    /// 当前任务优先级。
    pub priority: String,
    /// 当前进度百分比。
    pub progress: i64,
    /// 开始日期。
    pub start_date: Option<String>,
    /// 当前截止日期。
    pub due_date: Option<String>,
    /// 初始截止日期。
    pub original_due_date: Option<String>,
    /// 预计工时分钟数。
    pub estimate_minutes: Option<i64>,
    /// 是否需要验收。
    pub requires_review: bool,
    /// 首次开始时间。
    pub started_at: Option<i64>,
    /// 最近完成时间。
    pub completed_at: Option<i64>,
    /// 乐观锁版本。
    pub version: i64,
    /// 创建时间。
    pub created_at: i64,
    /// 最后更新时间。
    pub updated_at: i64,
    /// 当前用户在该任务上的显式参与角色；普通读取授权用户为空。
    pub collaboration_role: Option<String>,
}

/// 任务详情 API 响应。
#[derive(Serialize)]
pub struct TaskDetailResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 当前用户有权读取的任务详情。
    pub task: Option<TaskDetailView>,
}

#[derive(Deserialize)]
struct TaskDetailRow {
    id: i64,
    task_no: String,
    title: String,
    description: Option<String>,
    team_id: i64,
    team_name: String,
    project_id: Option<i64>,
    project_name: Option<String>,
    creator_id: i64,
    creator_name: String,
    assignee_id: i64,
    assignee_name: String,
    source: String,
    status: String,
    priority: String,
    progress: i64,
    start_date: Option<String>,
    due_date: Option<String>,
    original_due_date: Option<String>,
    estimate_minutes: Option<i64>,
    requires_review: i64,
    started_at: Option<i64>,
    completed_at: Option<i64>,
    version: i64,
    created_at: i64,
    updated_at: i64,
    collaboration_role: Option<String>,
}

impl From<TaskDetailRow> for TaskDetailView {
    fn from(row: TaskDetailRow) -> Self {
        Self {
            id: row.id,
            task_no: row.task_no,
            title: row.title,
            description: row.description,
            team_id: row.team_id,
            team_name: row.team_name,
            project_id: row.project_id,
            project_name: row.project_name,
            creator_id: row.creator_id,
            creator_name: row.creator_name,
            assignee_id: row.assignee_id,
            assignee_name: row.assignee_name,
            source: row.source,
            status: row.status,
            priority: row.priority,
            progress: row.progress,
            start_date: row.start_date,
            due_date: row.due_date,
            original_due_date: row.original_due_date,
            estimate_minutes: row.estimate_minutes,
            requires_review: row.requires_review != 0,
            started_at: row.started_at,
            completed_at: row.completed_at,
            version: row.version,
            created_at: row.created_at,
            updated_at: row.updated_at,
            collaboration_role: row.collaboration_role,
        }
    }
}

/// 任务历史查询请求。
#[derive(Deserialize)]
pub struct TaskHistoryQueryBody {
    /// 目标任务 ID。
    pub task_id: i64,
    /// 仅返回 ID 小于该值的历史记录。
    pub before_id: Option<i64>,
    /// 每页数量，默认 50，最大 100。
    pub limit: Option<i64>,
}

/// 本人进度记录查询请求。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MyWorkLogQueryBody {
    before_id: Option<i64>,
    limit: Option<i64>,
}

fn valid_my_work_logs_query(input: &MyWorkLogQueryBody) -> bool {
    !input.before_id.is_some_and(|id| id <= 0)
        && !input.limit.is_some_and(|limit| !(1..=100).contains(&limit))
}

/// 单条任务事件历史。
#[derive(Debug, Serialize)]
pub struct TaskEventView {
    /// 事件 ID。
    pub id: i64,
    /// 事件稳定标识。
    pub event_type: String,
    /// 发生变化的字段。
    pub field_name: Option<String>,
    /// 变更前值。
    pub old_value: Option<String>,
    /// 变更后值。
    pub new_value: Option<String>,
    /// 事件原因或说明。
    pub reason: Option<String>,
    /// 事件发生时间。
    pub created_at: i64,
    /// 实际操作者用户 ID。
    pub actor_id: i64,
    /// 实际操作者显示名称。
    pub actor_name: String,
    /// 代理授权人用户 ID；直接操作时为空。
    pub delegator_id: Option<i64>,
    /// 被代理的管理者显示名称。
    pub delegator_name: Option<String>,
}

#[derive(Deserialize)]
struct TaskEventRow {
    id: i64,
    event_type: String,
    field_name: Option<String>,
    old_value: Option<String>,
    new_value: Option<String>,
    reason: Option<String>,
    created_at: i64,
    actor_id: i64,
    actor_name: String,
    delegator_id: Option<i64>,
    delegator_name: Option<String>,
}

impl From<TaskEventRow> for TaskEventView {
    fn from(row: TaskEventRow) -> Self {
        Self {
            id: row.id,
            event_type: row.event_type,
            field_name: row.field_name,
            old_value: row.old_value,
            new_value: row.new_value,
            reason: row.reason,
            created_at: row.created_at,
            actor_id: row.actor_id,
            actor_name: row.actor_name,
            delegator_id: row.delegator_id,
            delegator_name: row.delegator_name,
        }
    }
}

/// 任务事件历史 API 响应。
#[derive(Serialize)]
pub struct TaskEventListResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 当前页事件列表。
    pub events: Vec<TaskEventView>,
    /// 是否还有更早事件。
    pub has_more: bool,
    /// 下一页游标；无更多事件时为空。
    pub next_before_id: Option<i64>,
}

/// 单条进度更新历史。
#[derive(Debug, Serialize)]
pub struct TaskProgressUpdateView {
    /// 进度记录 ID。
    pub id: i64,
    /// 更新人用户 ID。
    pub author_id: i64,
    /// 更新人显示名称。
    pub author_name: String,
    /// 更新前进度。
    pub progress_before: i64,
    /// 更新后进度。
    pub progress_after: i64,
    /// 本次工作进展内容。
    pub content: String,
    /// 当前阻塞原因。
    pub blocker: Option<String>,
    /// 下一步计划。
    pub next_step: Option<String>,
    /// 记录时间。
    pub created_at: i64,
}

#[derive(Deserialize)]
struct TaskProgressUpdateRow {
    id: i64,
    author_id: i64,
    author_name: String,
    progress_before: i64,
    progress_after: i64,
    content: String,
    blocker: Option<String>,
    next_step: Option<String>,
    created_at: i64,
}

impl From<TaskProgressUpdateRow> for TaskProgressUpdateView {
    fn from(row: TaskProgressUpdateRow) -> Self {
        Self {
            id: row.id,
            author_id: row.author_id,
            author_name: row.author_name,
            progress_before: row.progress_before,
            progress_after: row.progress_after,
            content: row.content,
            blocker: row.blocker,
            next_step: row.next_step,
            created_at: row.created_at,
        }
    }
}

/// 任务进度历史 API 响应。
#[derive(Serialize)]
pub struct TaskProgressHistoryResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 当前页进度记录。
    pub updates: Vec<TaskProgressUpdateView>,
    /// 是否还有更早进度记录。
    pub has_more: bool,
    /// 下一页游标；无更多记录时为空。
    pub next_before_id: Option<i64>,
}

/// 单条本人提交的进度记录。
#[derive(Debug, Serialize)]
pub struct MyWorkLogView {
    /// 进度记录 ID。
    pub id: i64,
    /// 关联任务 ID。
    pub task_id: i64,
    /// 关联任务编号。
    pub task_no: String,
    /// 关联任务标题。
    pub task_title: String,
    /// 更新前进度。
    pub progress_before: i64,
    /// 更新后进度。
    pub progress_after: i64,
    /// 本次工作内容。
    pub content: String,
    /// 阻塞原因。
    pub blocker: Option<String>,
    /// 下一步计划。
    pub next_step: Option<String>,
    /// 记录时间。
    pub created_at: i64,
}

#[derive(Deserialize)]
struct MyWorkLogRow {
    id: i64,
    task_id: i64,
    task_no: String,
    task_title: String,
    progress_before: i64,
    progress_after: i64,
    content: String,
    blocker: Option<String>,
    next_step: Option<String>,
    created_at: i64,
}

impl From<MyWorkLogRow> for MyWorkLogView {
    fn from(row: MyWorkLogRow) -> Self {
        Self {
            id: row.id,
            task_id: row.task_id,
            task_no: row.task_no,
            task_title: row.task_title,
            progress_before: row.progress_before,
            progress_after: row.progress_after,
            content: row.content,
            blocker: row.blocker,
            next_step: row.next_step,
            created_at: row.created_at,
        }
    }
}

/// 本人进度记录列表 API 响应。
#[derive(Serialize)]
pub struct MyWorkLogsResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识；成功时为空。
    pub error: Option<&'static str>,
    /// 当前用户本人提交且当前仍有权读取的进度记录。
    pub logs: Vec<MyWorkLogView>,
    /// 是否还有更早记录。
    pub has_more: bool,
    /// 下一页 ID 游标。
    pub next_before_id: Option<i64>,
}

fn detail_error(status: StatusCode, error: &'static str) -> (StatusCode, Json<TaskDetailResponse>) {
    (
        status,
        Json(TaskDetailResponse {
            ok: false,
            error: Some(error),
            task: None,
        }),
    )
}

fn event_error(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<TaskEventListResponse>) {
    (
        status,
        Json(TaskEventListResponse {
            ok: false,
            error: Some(error),
            events: Vec::new(),
            has_more: false,
            next_before_id: None,
        }),
    )
}

fn progress_error(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<TaskProgressHistoryResponse>) {
    (
        status,
        Json(TaskProgressHistoryResponse {
            ok: false,
            error: Some(error),
            updates: Vec::new(),
            has_more: false,
            next_before_id: None,
        }),
    )
}

fn my_work_logs_error(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<MyWorkLogsResponse>) {
    (
        status,
        Json(MyWorkLogsResponse {
            ok: false,
            error: Some(error),
            logs: Vec::new(),
            has_more: false,
            next_before_id: None,
        }),
    )
}

async fn load_visible_task(
    db: &SendWrapper<worker::D1Database>,
    actor: &D1Type<'_>,
    task: &D1Type<'_>,
) -> Result<Option<TaskDetailRow>> {
    let statement = db
        .prepare(include_str!("../../task-domain/queries/task_detail.sql"))
        .bind_refs([actor, task])
        .map_err(|_| topcoat::Error::msg("任务详情查询准备失败"))?;
    statement
        .first::<TaskDetailRow>(None)
        .into_send()
        .await
        .map_err(|_| topcoat::Error::msg("任务详情查询失败"))
}

async fn authenticated_user_id(
    cx: &Cx,
) -> Result<std::result::Result<i64, (StatusCode, &'static str)>> {
    match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => Ok(Ok(session.user_id)),
        Ok(None) => Ok(Err((StatusCode::UNAUTHORIZED, "unauthenticated"))),
        Err(_) => Ok(Err((
            StatusCode::SERVICE_UNAVAILABLE,
            "authentication_unavailable",
        ))),
    }
}

/// 查询当前登录用户有权读取的任务详情。
#[route(GET "/api/tasks/{task_id}")]
pub async fn get_task_detail(cx: &Cx) -> Result<(StatusCode, Json<TaskDetailResponse>)> {
    let actor_id = match authenticated_user_id(cx).await? {
        Ok(user_id) => user_id,
        Err((status, error)) => return Ok(detail_error(status, error)),
    };
    let task_id = match path_param::<TaskId>(cx) {
        Ok(value) if *value > 0 => *value,
        _ => return Ok(detail_error(StatusCode::BAD_REQUEST, "invalid_task_id")),
    };
    let actor_value = actor_id.to_string();
    let task_value = task_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let task = D1Type::Text(task_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(detail_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "task_service_unavailable",
            ));
        }
    };
    match load_visible_task(&db, &actor, &task).await {
        Ok(Some(row)) => Ok((
            StatusCode::OK,
            Json(TaskDetailResponse {
                ok: true,
                error: None,
                task: Some(row.into()),
            }),
        )),
        Ok(None) => Ok(detail_error(StatusCode::NOT_FOUND, "task_not_found")),
        Err(_) => Ok(detail_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "task_service_unavailable",
        )),
    }
}

/// 查询当前用户可见任务的不可变事件历史，支持按事件 ID 向前翻页。
#[route(POST "/api/tasks/events/query")]
pub async fn query_task_events(
    cx: &Cx,
    Json(input): Json<TaskHistoryQueryBody>,
) -> Result<(StatusCode, Json<TaskEventListResponse>)> {
    let actor_id = match authenticated_user_id(cx).await? {
        Ok(user_id) => user_id,
        Err((status, error)) => return Ok(event_error(status, error)),
    };
    if input.task_id <= 0
        || input.before_id.is_some_and(|id| id <= 0)
        || input.limit.is_some_and(|limit| !(1..=100).contains(&limit))
    {
        return Ok(event_error(
            StatusCode::BAD_REQUEST,
            "invalid_task_history_query",
        ));
    }
    let actor_value = actor_id.to_string();
    let task_value = input.task_id.to_string();
    let before_value = input.before_id.map(|id| id.to_string());
    let page_size = usize::try_from(input.limit.unwrap_or(50)).unwrap_or(50);
    let query_limit = D1Type::Integer(i32::try_from(page_size + 1).unwrap_or(51));
    let actor = D1Type::Text(actor_value.as_str());
    let task = D1Type::Text(task_value.as_str());
    let before = optional_text(before_value.as_deref());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(event_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "task_service_unavailable",
            ));
        }
    };
    match load_visible_task(&db, &actor, &task).await {
        Ok(Some(_)) => {}
        Ok(None) => return Ok(event_error(StatusCode::NOT_FOUND, "task_not_found")),
        Err(_) => {
            return Ok(event_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "task_service_unavailable",
            ));
        }
    }
    let result = db
        .prepare(include_str!("../../task-domain/queries/task_events.sql"))
        .bind_refs([&actor, &task, &before, &query_limit])
        .map_err(|_| topcoat::Error::msg("任务事件查询准备失败"))?
        .all()
        .into_send()
        .await
        .map_err(|_| topcoat::Error::msg("任务事件查询失败"))?;
    let mut events = result
        .results::<TaskEventRow>()
        .map_err(|_| topcoat::Error::msg("任务事件结果解析失败"))?
        .into_iter()
        .map(TaskEventView::from)
        .collect::<Vec<_>>();
    let has_more = events.len() > page_size;
    if has_more {
        events.truncate(page_size);
    }
    let next_before_id = has_more
        .then(|| events.last().map(|event| event.id))
        .flatten();
    Ok((
        StatusCode::OK,
        Json(TaskEventListResponse {
            ok: true,
            error: None,
            events,
            has_more,
            next_before_id,
        }),
    ))
}

/// 查询当前用户可见任务的进度更新记录，包含工作内容、阻塞和下一步计划。
#[route(POST "/api/tasks/updates/query")]
pub async fn query_task_progress_updates(
    cx: &Cx,
    Json(input): Json<TaskHistoryQueryBody>,
) -> Result<(StatusCode, Json<TaskProgressHistoryResponse>)> {
    let actor_id = match authenticated_user_id(cx).await? {
        Ok(user_id) => user_id,
        Err((status, error)) => return Ok(progress_error(status, error)),
    };
    if input.task_id <= 0
        || input.before_id.is_some_and(|id| id <= 0)
        || input.limit.is_some_and(|limit| !(1..=100).contains(&limit))
    {
        return Ok(progress_error(
            StatusCode::BAD_REQUEST,
            "invalid_task_history_query",
        ));
    }
    let actor_value = actor_id.to_string();
    let task_value = input.task_id.to_string();
    let before_value = input.before_id.map(|id| id.to_string());
    let page_size = usize::try_from(input.limit.unwrap_or(50)).unwrap_or(50);
    let query_limit = D1Type::Integer(i32::try_from(page_size + 1).unwrap_or(51));
    let actor = D1Type::Text(actor_value.as_str());
    let task = D1Type::Text(task_value.as_str());
    let before = optional_text(before_value.as_deref());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(progress_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "task_service_unavailable",
            ));
        }
    };
    match load_visible_task(&db, &actor, &task).await {
        Ok(Some(_)) => {}
        Ok(None) => return Ok(progress_error(StatusCode::NOT_FOUND, "task_not_found")),
        Err(_) => {
            return Ok(progress_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "task_service_unavailable",
            ));
        }
    }
    let result = db
        .prepare(include_str!("../../task-domain/queries/task_updates.sql"))
        .bind_refs([&actor, &task, &before, &query_limit])
        .map_err(|_| topcoat::Error::msg("任务进度历史查询准备失败"))?
        .all()
        .into_send()
        .await
        .map_err(|_| topcoat::Error::msg("任务进度历史查询失败"))?;
    let mut updates = result
        .results::<TaskProgressUpdateRow>()
        .map_err(|_| topcoat::Error::msg("任务进度历史结果解析失败"))?
        .into_iter()
        .map(TaskProgressUpdateView::from)
        .collect::<Vec<_>>();
    let has_more = updates.len() > page_size;
    if has_more {
        updates.truncate(page_size);
    }
    let next_before_id = has_more
        .then(|| updates.last().map(|update| update.id))
        .flatten();
    Ok((
        StatusCode::OK,
        Json(TaskProgressHistoryResponse {
            ok: true,
            error: None,
            updates,
            has_more,
            next_before_id,
        }),
    ))
}

/// 查询当前登录用户本人提交、且当前仍在授权范围内的进度记录。
#[route(POST "/api/work-logs/query")]
pub async fn query_my_work_logs(
    cx: &Cx,
    Json(input): Json<MyWorkLogQueryBody>,
) -> Result<(StatusCode, Json<MyWorkLogsResponse>)> {
    let actor_id = match authenticated_user_id(cx).await? {
        Ok(user_id) => user_id,
        Err((status, error)) => return Ok(my_work_logs_error(status, error)),
    };
    if !valid_my_work_logs_query(&input) {
        return Ok(my_work_logs_error(
            StatusCode::BAD_REQUEST,
            "invalid_work_logs_query",
        ));
    }

    let actor_value = actor_id.to_string();
    let before_value = input.before_id.map(|id| id.to_string());
    let page_size = usize::try_from(input.limit.unwrap_or(50)).unwrap_or(50);
    let query_limit = D1Type::Integer(i32::try_from(page_size + 1).unwrap_or(51));
    let actor = D1Type::Text(actor_value.as_str());
    let before = optional_text(before_value.as_deref());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(my_work_logs_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "task_service_unavailable",
            ));
        }
    };

    let result = db
        .prepare(include_str!("../../task-domain/queries/my_work_logs.sql"))
        .bind_refs([&actor, &before, &query_limit])
        .map_err(|_| topcoat::Error::msg("本人进度记录查询准备失败"))?
        .all()
        .into_send()
        .await
        .map_err(|_| topcoat::Error::msg("本人进度记录查询失败"))?;
    let mut logs = result
        .results::<MyWorkLogRow>()
        .map_err(|_| topcoat::Error::msg("本人进度记录结果解析失败"))?
        .into_iter()
        .map(MyWorkLogView::from)
        .collect::<Vec<_>>();
    let has_more = logs.len() > page_size;
    if has_more {
        logs.truncate(page_size);
    }
    let next_before_id = has_more.then(|| logs.last().map(|log| log.id)).flatten();

    Ok((
        StatusCode::OK,
        Json(MyWorkLogsResponse {
            ok: true,
            error: None,
            logs,
            has_more,
            next_before_id,
        }),
    ))
}

fn optional_text(value: Option<&str>) -> D1Type<'_> {
    match value {
        Some(value) => D1Type::Text(value),
        None => D1Type::Null,
    }
}

#[cfg(test)]
mod my_work_logs_request_tests {
    use super::MyWorkLogQueryBody;

    #[test]
    fn request_accepts_only_cursor_and_limit() {
        let request =
            serde_json::from_str::<MyWorkLogQueryBody>(r#"{"before_id":null,"limit":50}"#)
                .expect("合法的分页查询字段应当通过反序列化");
        assert_eq!(request.before_id, None);
        assert_eq!(request.limit, Some(50));
    }

    #[test]
    fn request_rejects_client_supplied_user_identity() {
        let result = serde_json::from_str::<MyWorkLogQueryBody>(
            r#"{"before_id":null,"limit":50,"user_id":910000001}"#,
        );
        assert!(result.is_err(), "客户端不得指定本人进展记录的查询身份");
    }
}

#[cfg(test)]
mod my_work_logs_pagination_tests {
    use super::{MyWorkLogQueryBody, valid_my_work_logs_query};

    #[test]
    fn cursor_and_page_size_boundaries_are_enforced() {
        assert!(valid_my_work_logs_query(&MyWorkLogQueryBody {
            before_id: None,
            limit: None
        }));
        assert!(valid_my_work_logs_query(&MyWorkLogQueryBody {
            before_id: Some(i64::MAX),
            limit: Some(100)
        }));
        assert!(!valid_my_work_logs_query(&MyWorkLogQueryBody {
            before_id: Some(0),
            limit: Some(50)
        }));
        assert!(!valid_my_work_logs_query(&MyWorkLogQueryBody {
            before_id: Some(-1),
            limit: Some(50)
        }));
        assert!(!valid_my_work_logs_query(&MyWorkLogQueryBody {
            before_id: None,
            limit: Some(0)
        }));
        assert!(!valid_my_work_logs_query(&MyWorkLogQueryBody {
            before_id: None,
            limit: Some(101)
        }));
    }
}
