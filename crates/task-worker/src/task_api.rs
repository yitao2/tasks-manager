use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, route},
};
use worker::{
    d1::{D1Result, D1Type},
    send::{IntoSendFuture, SendWrapper},
};

use crate::{
    identity_repository::authenticate_current_session, task_policy::D1TaskPolicy,
    task_repository::D1TaskRepository,
};
use teamwork_identity_domain::SessionPurpose;
use teamwork_task_application::{
    ProgressUpdateRequest, StatusChangeRequest, TaskApplicationError, TaskApplicationService,
    TaskRepository, TaskRepositoryError,
    edit::{
        EditTaskDetailsError, EditTaskDetailsRequest, TaskDetailsEditPolicy,
        TaskDetailsEditPolicyError, TaskDetailsEditService,
    },
};
use teamwork_task_domain::{
    TaskListDueDateFilterError, TaskPriority, TaskStatus, validate_task_list_due_date_filter,
};
use web_time::{SystemTime, UNIX_EPOCH};

/// 记录任务列表查询的 D1 执行元数据；不输出用户、任务或 Scope 标识。
fn log_task_list_query_meta(result: &D1Result) {
    match result.meta() {
        Ok(Some(meta)) => worker::console_log!(
            "d1_task query=list duration_ms={} rows_read={} rows_written={}",
            meta.duration.unwrap_or_default(),
            meta.rows_read.unwrap_or_default(),
            meta.rows_written.unwrap_or_default()
        ),
        Ok(None) => worker::console_warn!("d1_task query=list meta_missing=true"),
        Err(_) => worker::console_warn!("d1_task query=list meta_error=true"),
    }
}

fn now_ms() -> i64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    i64::try_from(millis).unwrap_or(i64::MAX)
}

fn optional_text(value: Option<&str>) -> D1Type<'_> {
    match value {
        Some(value) => D1Type::Text(value),
        None => D1Type::Null,
    }
}

/// 状态变更 API 请求体。
#[derive(Deserialize)]
pub struct ChangeTaskStatusBody {
    /// 目标任务 ID。
    pub task_id: i64,
    /// 客户端读取任务时的版本号。
    pub expected_version: i64,
    /// 目标状态标识。
    pub target_status: String,
    /// 退回或重新打开原因。
    pub reason: Option<String>,
}

/// 进度更新 API 请求体。
#[derive(Deserialize)]
pub struct UpdateTaskProgressBody {
    /// 目标任务 ID。
    pub task_id: i64,
    /// 客户端读取任务时的版本号。
    pub expected_version: i64,
    /// 进度百分比，服务端按有符号整数校验。
    pub progress: i64,
    /// 本次工作进展内容。
    pub content: String,
    /// 当前阻塞原因。
    pub blocker: Option<String>,
    /// 下一步计划。
    pub next_step: Option<String>,
}

/// 任务变更后的最小响应视图。
#[derive(Serialize)]
pub struct TaskMutationView {
    /// 任务 ID。
    pub id: i64,
    /// 任务编号。
    pub task_no: String,
    /// 当前状态。
    pub status: &'static str,
    /// 当前进度。
    pub progress: u8,
    /// 乐观锁版本。
    pub version: i64,
    /// 最后更新时间。
    pub updated_at: i64,
}

/// 任务变更 API 统一响应。
#[derive(Serialize)]
pub struct TaskMutationResponse {
    /// 操作是否成功。
    pub ok: bool,
    /// 稳定错误标识；成功时为空。
    pub error: Option<&'static str>,
    /// 成功时返回任务快照。
    pub task: Option<TaskMutationView>,
}

fn error_response(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<TaskMutationResponse>) {
    (
        status,
        Json(TaskMutationResponse {
            ok: false,
            error: Some(error),
            task: None,
        }),
    )
}

fn success_response(task: teamwork_task_domain::Task) -> (StatusCode, Json<TaskMutationResponse>) {
    (
        StatusCode::OK,
        Json(TaskMutationResponse {
            ok: true,
            error: None,
            task: Some(TaskMutationView {
                id: task.id,
                task_no: task.task_no,
                status: task.status.as_str(),
                progress: task.progress,
                version: task.version,
                updated_at: task.updated_at,
            }),
        }),
    )
}

fn map_error(error: TaskApplicationError) -> (StatusCode, &'static str) {
    match error {
        TaskApplicationError::InvalidIdentifier
        | TaskApplicationError::EmptyProgressContent
        | TaskApplicationError::InvalidProgress(_) => {
            (StatusCode::BAD_REQUEST, "invalid_task_request")
        }
        TaskApplicationError::NotFound => (StatusCode::NOT_FOUND, "task_not_found"),
        TaskApplicationError::Forbidden => (StatusCode::FORBIDDEN, "permission_denied"),
        TaskApplicationError::AuthorizationUnavailable
        | TaskApplicationError::StorageUnavailable => {
            (StatusCode::SERVICE_UNAVAILABLE, "task_service_unavailable")
        }
        TaskApplicationError::Conflict | TaskApplicationError::Archived => {
            (StatusCode::CONFLICT, "task_conflict")
        }
        TaskApplicationError::InvalidTransition(_) => {
            (StatusCode::BAD_REQUEST, "invalid_task_transition")
        }
        TaskApplicationError::VersionOverflow => {
            (StatusCode::INTERNAL_SERVER_ERROR, "task_version_overflow")
        }
    }
}

fn parse_status(value: &str) -> Option<TaskStatus> {
    match value {
        "todo" => Some(TaskStatus::Todo),
        "in_progress" => Some(TaskStatus::InProgress),
        "blocked" => Some(TaskStatus::Blocked),
        "review" => Some(TaskStatus::Review),
        "done" => Some(TaskStatus::Done),
        "cancelled" => Some(TaskStatus::Cancelled),
        _ => None,
    }
}

fn edit_task_priority(value: &str) -> Option<TaskPriority> {
    match value {
        "urgent" => Some(TaskPriority::Urgent),
        "high" => Some(TaskPriority::High),
        "normal" => Some(TaskPriority::Normal),
        "low" => Some(TaskPriority::Low),
        _ => None,
    }
}

fn deserialize_present_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

/// 任务字段编辑请求体；显式 null 表示清空，可防止遗漏字段被误清空。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditTaskDetailsBody {
    /// 目标任务 ID。
    pub task_id: i64,
    /// 客户端读取任务时的版本号。
    pub expected_version: i64,
    /// 新标题。
    pub title: String,
    /// 新描述；显式 null 表示清空。
    #[serde(default, deserialize_with = "deserialize_present_option")]
    pub description: Option<Option<String>>,
    /// 新负责人 ID。
    pub assignee_id: i64,
    /// 优先级：urgent、high、normal、low。
    pub priority: String,
    /// 新计划开始日期；显式 null 表示清空。
    #[serde(default, deserialize_with = "deserialize_present_option")]
    pub start_date: Option<Option<String>>,
    /// 新截止日期；显式 null 表示清空。
    #[serde(default, deserialize_with = "deserialize_present_option")]
    pub due_date: Option<Option<String>>,
    /// 新预计耗时分钟数；显式 null 表示清空。
    #[serde(default, deserialize_with = "deserialize_present_option")]
    pub estimate_minutes: Option<Option<i64>>,
}

/// 编辑任务字段并可在授权范围内重新分配负责人。
#[route(POST "/api/tasks/edit")]
pub async fn edit_task_details(
    cx: &Cx,
    Json(input): Json<EditTaskDetailsBody>,
) -> Result<(StatusCode, Json<TaskMutationResponse>)> {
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
    let Some(priority) = edit_task_priority(&input.priority) else {
        return Ok(error_response(StatusCode::BAD_REQUEST, "invalid_priority"));
    };
    let (Some(description), Some(start_date), Some(due_date), Some(estimate_minutes)) = (
        input.description,
        input.start_date,
        input.due_date,
        input.estimate_minutes,
    ) else {
        return Ok(error_response(
            StatusCode::BAD_REQUEST,
            "missing_task_field",
        ));
    };

    let mut service = TaskDetailsEditService::new(D1TaskRepository::new(cx), D1TaskPolicy::new(cx));
    let request = EditTaskDetailsRequest {
        task_id: input.task_id,
        expected_version: input.expected_version,
        title: input.title,
        description,
        assignee_id: input.assignee_id,
        priority,
        start_date,
        due_date,
        estimate_minutes,
    };
    match service.edit(session.user_id, request, now_ms()).await {
        Ok(task) => Ok(success_response(task)),
        Err(error) => {
            let (status, code) = match error {
                EditTaskDetailsError::InvalidIdentifier
                | EditTaskDetailsError::InvalidTitle
                | EditTaskDetailsError::InvalidDraft(_)
                | EditTaskDetailsError::InvalidDescription
                | EditTaskDetailsError::InvalidSchedule(_) => {
                    (StatusCode::BAD_REQUEST, "invalid_task_request")
                }
                EditTaskDetailsError::NotFound => (StatusCode::NOT_FOUND, "task_not_found"),
                EditTaskDetailsError::Forbidden => (StatusCode::FORBIDDEN, "permission_denied"),
                EditTaskDetailsError::Conflict
                | EditTaskDetailsError::Archived
                | EditTaskDetailsError::SelfCreatedCannotReassign => {
                    (StatusCode::CONFLICT, "task_conflict")
                }
                EditTaskDetailsError::AuthorizationUnavailable
                | EditTaskDetailsError::StorageUnavailable => {
                    (StatusCode::SERVICE_UNAVAILABLE, "task_service_unavailable")
                }
                EditTaskDetailsError::VersionOverflow => {
                    (StatusCode::INTERNAL_SERVER_ERROR, "task_version_overflow")
                }
            };
            Ok(error_response(status, code))
        }
    }
}

/// 使用当前登录用户和任务 scope 更新任务状态。

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskCollaboratorsQuery {
    task_id: i64,
}

/// 添加任务协作者请求体。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddTaskCollaboratorBody {
    /// 目标任务 ID。
    pub task_id: i64,
    /// 协作者用户 ID。
    pub user_id: i64,
    /// 协作角色：collaborator 或 observer。
    pub role: String,
}

/// 移除任务协作者请求体。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoveTaskCollaboratorBody {
    /// 目标任务 ID。
    pub task_id: i64,
    /// 协作者用户 ID。
    pub user_id: i64,
}

/// 任务协作者视图。
#[derive(Serialize)]
pub struct TaskCollaboratorView {
    /// 用户 ID。
    pub user_id: i64,
    /// 登录账号。
    pub username: String,
    /// 显示名称。
    pub display_name: String,
    /// 协作角色。
    pub role: String,
}

/// 任务协作者列表响应。
#[derive(Serialize)]
pub struct TaskCollaboratorsResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 当前任务有效协作者。
    pub collaborators: Vec<TaskCollaboratorView>,
}

/// 协作者变更响应。
#[derive(Serialize)]
pub struct TaskCollaboratorMutationResponse {
    /// 操作是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
}

/// 协作者列表查询行。
#[derive(Deserialize)]
struct TaskCollaboratorRow {
    user_id: i64,
    username: String,
    display_name: String,
    role: String,
}

/// 协作者资格查询行。
#[derive(Deserialize)]
struct TaskCollaboratorEligibilityRow {
    eligible: i64,
}

fn task_collaborators_error(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<TaskCollaboratorsResponse>) {
    (
        status,
        Json(TaskCollaboratorsResponse {
            ok: false,
            error: Some(error),
            collaborators: Vec::new(),
        }),
    )
}

fn task_collaborator_mutation_error(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<TaskCollaboratorMutationResponse>) {
    (
        status,
        Json(TaskCollaboratorMutationResponse {
            ok: false,
            error: Some(error),
        }),
    )
}

async fn load_manageable_task(
    cx: &Cx,
    actor_id: i64,
    task_id: i64,
) -> Result<std::result::Result<teamwork_task_domain::Task, (StatusCode, &'static str)>> {
    if actor_id <= 0 || task_id <= 0 {
        return Ok(Err((StatusCode::BAD_REQUEST, "invalid_task_id")));
    }
    let task = match D1TaskRepository::new(cx).find_task(task_id).await {
        Ok(Some(task)) => task,
        Ok(None) => return Ok(Err((StatusCode::NOT_FOUND, "task_not_found"))),
        Err(TaskRepositoryError::Conflict) => {
            return Ok(Err((StatusCode::NOT_FOUND, "task_not_found")));
        }
        Err(TaskRepositoryError::Unavailable) => {
            return Ok(Err((
                StatusCode::SERVICE_UNAVAILABLE,
                "task_service_unavailable",
            )));
        }
    };
    if task.archived_at.is_some() {
        return Ok(Err((StatusCode::CONFLICT, "task_archived")));
    }
    match D1TaskPolicy::new(cx)
        .authorize_edit(actor_id, &task, task.assignee_id)
        .await
    {
        Ok(_) => Ok(Ok(task)),
        Err(TaskDetailsEditPolicyError::Denied) => {
            Ok(Err((StatusCode::FORBIDDEN, "permission_denied")))
        }
        Err(TaskDetailsEditPolicyError::Unavailable) => Ok(Err((
            StatusCode::SERVICE_UNAVAILABLE,
            "authorization_unavailable",
        ))),
    }
}

async fn collaborator_is_eligible(
    cx: &Cx,
    task: &teamwork_task_domain::Task,
    user_id: i64,
) -> Result<bool> {
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let user_value = user_id.to_string();
    let team_value = task.team_id.to_string();
    let project_value = task.project_id.map(|value| value.to_string());
    let user = D1Type::Text(user_value.as_str());
    let team = D1Type::Text(team_value.as_str());
    let project = optional_text(project_value.as_deref());
    let row = db
        .prepare(
            "SELECT CASE WHEN u.id IS NOT NULL AND EXISTS(SELECT 1 FROM team_members tm JOIN teams t ON t.id = tm.team_id AND t.status = 'active' WHERE tm.team_id = ?2 AND tm.user_id = u.id AND tm.status = 'active') AND (?3 IS NULL OR EXISTS(SELECT 1 FROM project_members pm JOIN projects p ON p.id = pm.project_id AND p.team_id = ?2 AND p.status = 'active' WHERE pm.project_id = ?3 AND pm.user_id = u.id AND pm.status = 'active')) THEN 1 ELSE 0 END AS eligible FROM users u WHERE u.id = ?1 AND u.status = 'active' LIMIT 1",
        )
        .bind_refs([&user, &team, &project])
        .map_err(|error| topcoat::Error::msg(error.to_string()))?
        .first::<TaskCollaboratorEligibilityRow>(None)
        .into_send()
        .await
        .map_err(|error| topcoat::Error::msg(error.to_string()))?;
    Ok(row.is_some_and(|value| value.eligible == 1))
}

/// 查询任务当前有效协作者；仅允许具备该任务管理权限的用户查看管理目录。
#[route(POST "/api/tasks/collaborators/query")]
pub async fn query_task_collaborators(
    cx: &Cx,
    Json(input): Json<TaskCollaboratorsQuery>,
) -> Result<(StatusCode, Json<TaskCollaboratorsResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok(task_collaborators_error(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ));
        }
        Err(_) => {
            return Ok(task_collaborators_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let task = match load_manageable_task(cx, session.user_id, input.task_id).await? {
        Ok(task) => task,
        Err((status, error)) => return Ok(task_collaborators_error(status, error)),
    };
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(task_collaborators_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "task_service_unavailable",
            ));
        }
    };
    let task_value = task.id.to_string();
    let team_value = task.team_id.to_string();
    let project_value = task.project_id.map(|value| value.to_string());
    let task_id = D1Type::Text(task_value.as_str());
    let team_id = D1Type::Text(team_value.as_str());
    let project_id = optional_text(project_value.as_deref());
    let result = match db
        .prepare(
            "SELECT c.user_id, u.username, u.display_name, c.role FROM task_collaborators c JOIN users u ON u.id = c.user_id JOIN team_members tm ON tm.user_id = c.user_id AND tm.team_id = ?2 AND tm.status = 'active' AND EXISTS(SELECT 1 FROM teams t WHERE t.id = tm.team_id AND t.status = 'active') WHERE c.task_id = ?1 AND u.status = 'active' AND (?3 IS NULL OR EXISTS(SELECT 1 FROM project_members pm JOIN projects p ON p.id = pm.project_id AND p.team_id = ?2 AND p.status = 'active' WHERE pm.project_id = ?3 AND pm.user_id = c.user_id AND pm.status = 'active')) ORDER BY u.display_name COLLATE NOCASE, c.user_id",
        )
        .bind_refs([&task_id, &team_id, &project_id])
    {
        Ok(statement) => match statement.all().into_send().await {
            Ok(result) => result,
            Err(_) => {
                return Ok(task_collaborators_error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "task_service_unavailable",
                ));
            }
        },
        Err(_) => {
            return Ok(task_collaborators_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "task_service_unavailable",
            ));
        }
    };
    let collaborators = match result.results::<TaskCollaboratorRow>() {
        Ok(rows) => rows
            .into_iter()
            .map(|row| TaskCollaboratorView {
                user_id: row.user_id,
                username: row.username,
                display_name: row.display_name,
                role: row.role,
            })
            .collect(),
        Err(_) => {
            return Ok(task_collaborators_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "task_service_unavailable",
            ));
        }
    };
    Ok((
        StatusCode::OK,
        Json(TaskCollaboratorsResponse {
            ok: true,
            error: None,
            collaborators,
        }),
    ))
}

/// 将有效团队/项目成员添加为协作者或观察者，并记录审计。
#[route(POST "/api/tasks/collaborators/add")]
pub async fn add_task_collaborator(
    cx: &Cx,
    Json(input): Json<AddTaskCollaboratorBody>,
) -> Result<(StatusCode, Json<TaskCollaboratorMutationResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok(task_collaborator_mutation_error(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ));
        }
        Err(_) => {
            return Ok(task_collaborator_mutation_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    if input.user_id <= 0 || !matches!(input.role.as_str(), "collaborator" | "observer") {
        return Ok(task_collaborator_mutation_error(
            StatusCode::BAD_REQUEST,
            "invalid_collaborator",
        ));
    }
    let task = match load_manageable_task(cx, session.user_id, input.task_id).await? {
        Ok(task) => task,
        Err((status, error)) => return Ok(task_collaborator_mutation_error(status, error)),
    };
    if input.user_id == task.creator_id || input.user_id == task.assignee_id {
        return Ok(task_collaborator_mutation_error(
            StatusCode::CONFLICT,
            "user_already_has_task_role",
        ));
    }
    let eligible = match collaborator_is_eligible(cx, &task, input.user_id).await {
        Ok(value) => value,
        Err(_) => {
            return Ok(task_collaborator_mutation_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "task_service_unavailable",
            ));
        }
    };
    if !eligible {
        return Ok(task_collaborator_mutation_error(
            StatusCode::FORBIDDEN,
            "collaborator_outside_task_scope",
        ));
    }

    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(task_collaborator_mutation_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "task_service_unavailable",
            ));
        }
    };
    let task_value = task.id.to_string();
    let user_value = input.user_id.to_string();
    let actor_value = session.user_id.to_string();
    let role_value = input.role.clone();
    let created_value = now_ms().to_string();
    let metadata_value = serde_json::json!({
        "operation": "collaborator.add_or_role_updated",
        "collaborator_id": input.user_id,
        "role": input.role,
    })
    .to_string();
    let summary_value = "更新任务协作者";
    let task_id = D1Type::Text(task_value.as_str());
    let user_id = D1Type::Text(user_value.as_str());
    let actor_id = D1Type::Text(actor_value.as_str());
    let role = D1Type::Text(role_value.as_str());
    let created_at = D1Type::Text(created_value.as_str());
    let metadata = D1Type::Text(metadata_value.as_str());
    let summary = D1Type::Text(summary_value);
    let audit_time = D1Type::Text(created_value.as_str());
    let team_value = task.team_id.to_string();
    let project_value = task.project_id.map(|value| value.to_string());
    let team_id = D1Type::Text(team_value.as_str());
    let project_id = optional_text(project_value.as_deref());
    let insert = db
        .prepare(
            "INSERT INTO task_collaborators (task_id, user_id, role, created_at) SELECT ?1, ?2, ?3, ?4 WHERE EXISTS(SELECT 1 FROM users u JOIN team_members tm ON tm.user_id = u.id AND tm.team_id = ?5 AND tm.status = 'active' JOIN teams t ON t.id = tm.team_id AND t.status = 'active' WHERE u.id = ?2 AND u.status = 'active') AND (?6 IS NULL OR EXISTS(SELECT 1 FROM project_members pm JOIN projects p ON p.id = pm.project_id AND p.team_id = ?5 AND p.status = 'active' WHERE pm.project_id = ?6 AND pm.user_id = ?2 AND pm.status = 'active')) ON CONFLICT(task_id, user_id) DO UPDATE SET role = excluded.role WHERE task_collaborators.role <> excluded.role",
        )
        .bind_refs([&task_id, &user_id, &role, &created_at, &team_id, &project_id])
        .map_err(|error| topcoat::Error::msg(error.to_string()))?;
    let audit = db
        .prepare(
            "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'task.updated', 'task', ?, ?, json(?), ? WHERE changes() = 1",
        )
        .bind_refs([&actor_id, &task_id, &summary, &metadata, &audit_time])
        .map_err(|error| topcoat::Error::msg(error.to_string()))?;
    let results = match db.batch(vec![insert, audit]).into_send().await {
        Ok(results) => results,
        Err(_) => {
            return Ok(task_collaborator_mutation_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "task_service_unavailable",
            ));
        }
    };
    if results.len() != 2 || results.iter().any(|result| !result.success()) {
        return Ok(task_collaborator_mutation_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "task_service_unavailable",
        ));
    }
    let inserted = results[0]
        .meta()
        .map_err(|_| topcoat::Error::msg("读取协作者写入结果失败"))?
        .and_then(|meta| meta.changes)
        .unwrap_or_default();
    if inserted == 0 {
        let still_eligible = collaborator_is_eligible(cx, &task, input.user_id)
            .await
            .unwrap_or(false);
        if !still_eligible {
            return Ok(task_collaborator_mutation_error(
                StatusCode::FORBIDDEN,
                "collaborator_outside_task_scope",
            ));
        }
    }
    Ok((
        StatusCode::OK,
        Json(TaskCollaboratorMutationResponse {
            ok: true,
            error: None,
        }),
    ))
}

/// 移除任务协作者并记录审计；重复移除保持幂等。
#[route(POST "/api/tasks/collaborators/remove")]
pub async fn remove_task_collaborator(
    cx: &Cx,
    Json(input): Json<RemoveTaskCollaboratorBody>,
) -> Result<(StatusCode, Json<TaskCollaboratorMutationResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok(task_collaborator_mutation_error(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ));
        }
        Err(_) => {
            return Ok(task_collaborator_mutation_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    if input.user_id <= 0 {
        return Ok(task_collaborator_mutation_error(
            StatusCode::BAD_REQUEST,
            "invalid_collaborator",
        ));
    }
    let task = match load_manageable_task(cx, session.user_id, input.task_id).await? {
        Ok(task) => task,
        Err((status, error)) => return Ok(task_collaborator_mutation_error(status, error)),
    };
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(task_collaborator_mutation_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "task_service_unavailable",
            ));
        }
    };
    let task_value = task.id.to_string();
    let user_value = input.user_id.to_string();
    let actor_value = session.user_id.to_string();
    let metadata_value = serde_json::json!({
        "operation": "collaborator.removed",
        "collaborator_id": input.user_id,
    })
    .to_string();
    let summary_value = "移除任务协作者";
    let created_value = now_ms().to_string();
    let task_id = D1Type::Text(task_value.as_str());
    let user_id = D1Type::Text(user_value.as_str());
    let actor_id = D1Type::Text(actor_value.as_str());
    let metadata = D1Type::Text(metadata_value.as_str());
    let summary = D1Type::Text(summary_value);
    let created_at = D1Type::Text(created_value.as_str());
    let delete = db
        .prepare("DELETE FROM task_collaborators WHERE task_id = ? AND user_id = ?")
        .bind_refs([&task_id, &user_id])
        .map_err(|error| topcoat::Error::msg(error.to_string()))?;
    let audit = db
        .prepare(
            "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'task.updated', 'task', ?, ?, json(?), ? WHERE changes() = 1",
        )
        .bind_refs([&actor_id, &task_id, &summary, &metadata, &created_at])
        .map_err(|error| topcoat::Error::msg(error.to_string()))?;
    let results = match db.batch(vec![delete, audit]).into_send().await {
        Ok(results) => results,
        Err(_) => {
            return Ok(task_collaborator_mutation_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "task_service_unavailable",
            ));
        }
    };
    if results.len() != 2 || results.iter().any(|result| !result.success()) {
        return Ok(task_collaborator_mutation_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "task_service_unavailable",
        ));
    }
    Ok((
        StatusCode::OK,
        Json(TaskCollaboratorMutationResponse {
            ok: true,
            error: None,
        }),
    ))
}

#[route(POST "/api/tasks/status")]
pub async fn change_task_status(
    cx: &Cx,
    Json(input): Json<ChangeTaskStatusBody>,
) -> Result<(StatusCode, Json<TaskMutationResponse>)> {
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
    let Some(target_status) = parse_status(&input.target_status) else {
        return Ok(error_response(
            StatusCode::BAD_REQUEST,
            "invalid_task_status",
        ));
    };
    let mut service = TaskApplicationService::new(D1TaskRepository::new(cx), D1TaskPolicy::new(cx));
    match service
        .change_status(
            session.user_id,
            StatusChangeRequest {
                task_id: input.task_id,
                target_status,
                expected_version: input.expected_version,
                reason: input.reason.as_deref(),
            },
            now_ms(),
        )
        .await
    {
        Ok(task) => Ok(success_response(task)),
        Err(error) => {
            let (status, code) = map_error(error);
            Ok(error_response(status, code))
        }
    }
}

/// 使用当前登录用户和任务 scope 提交进度及工作记录。
#[route(POST "/api/tasks/progress")]
pub async fn update_task_progress(
    cx: &Cx,
    Json(input): Json<UpdateTaskProgressBody>,
) -> Result<(StatusCode, Json<TaskMutationResponse>)> {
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
    let Ok(progress) = u8::try_from(input.progress) else {
        return Ok(error_response(
            StatusCode::BAD_REQUEST,
            "invalid_task_progress",
        ));
    };
    if progress > 100 {
        return Ok(error_response(
            StatusCode::BAD_REQUEST,
            "invalid_task_progress",
        ));
    }
    let mut service = TaskApplicationService::new(D1TaskRepository::new(cx), D1TaskPolicy::new(cx));
    match service
        .update_progress(
            session.user_id,
            ProgressUpdateRequest {
                task_id: input.task_id,
                expected_version: input.expected_version,
                progress,
                content: &input.content,
                blocker: input.blocker.as_deref(),
                next_step: input.next_step.as_deref(),
            },
            now_ms(),
        )
        .await
    {
        Ok(task) => Ok(success_response(task)),
        Err(error) => {
            let (status, code) = map_error(error);
            Ok(error_response(status, code))
        }
    }
}

/// 任务列表查询请求体；所有资源范围仍由 SQL 按当前 Session 和 RBAC 决定。
#[derive(Deserialize)]
pub struct TaskListQueryBody {
    /// 可选团队过滤条件。
    pub team_id: Option<i64>,
    /// 可选项目过滤条件。
    pub project_id: Option<i64>,
    /// 可选负责人过滤条件。
    pub assignee_id: Option<i64>,
    /// 仅查询当前 Session 用户负责或创建的任务。
    #[serde(default)]
    pub mine_only: bool,
    /// 可选状态过滤条件。
    pub status: Option<String>,
    /// 可选优先级过滤条件。
    pub priority: Option<String>,
    /// 截止日期闭区间下界，格式为 YYYY-MM-DD。
    #[serde(default)]
    pub due_date_from: Option<String>,
    /// 截止日期闭区间上界，格式为 YYYY-MM-DD。
    #[serde(default)]
    pub due_date_to: Option<String>,
    /// 下一页游标的更新时间。
    pub cursor_updated_at: Option<i64>,
    /// 下一页游标的任务 ID。
    pub cursor_id: Option<i64>,
    /// 每页数量，服务端限制在 1..=100。
    pub limit: Option<i64>,
}

/// 任务列表中的单条记录。
#[derive(Serialize, Deserialize)]
pub struct TaskListItem {
    /// 任务 ID。
    pub id: i64,
    /// 任务编号。
    pub task_no: String,
    /// 任务标题。
    pub title: String,
    /// 团队 ID。
    pub team_id: i64,
    /// 可选项目 ID。
    pub project_id: Option<i64>,
    /// 创建者 ID。
    pub creator_id: i64,
    /// 负责人 ID。
    pub assignee_id: i64,
    /// 当前状态。
    pub status: String,
    /// 优先级。
    pub priority: String,
    /// 当前进度。
    pub progress: i64,
    /// 截止日期。
    pub due_date: Option<String>,
    /// 更新时间。
    pub updated_at: i64,
    /// 乐观锁版本。
    pub version: i64,
}

/// 稳定游标。
#[derive(Serialize)]
pub struct TaskListCursor {
    /// 更新时间。
    pub updated_at: i64,
    /// 任务 ID。
    pub id: i64,
}

/// 任务列表 API 响应。
#[derive(Serialize)]
pub struct TaskListApiResponse {
    /// 查询是否成功。
    pub ok: bool,
    /// 稳定错误标识；成功时为空。
    pub error: Option<&'static str>,
    /// 当前页任务。
    pub tasks: Vec<TaskListItem>,
    /// 存在下一页时返回的游标。
    pub next_cursor: Option<TaskListCursor>,
}

/// 按当前用户 RBAC scope 查询任务列表，游标顺序固定为 updated_at/id 倒序。
#[route(POST "/api/tasks/query")]
pub async fn query_tasks(
    cx: &Cx,
    Json(input): Json<TaskListQueryBody>,
) -> Result<(StatusCode, Json<TaskListApiResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok((
                StatusCode::UNAUTHORIZED,
                Json(TaskListApiResponse {
                    ok: false,
                    error: Some("unauthenticated"),
                    tasks: Vec::new(),
                    next_cursor: None,
                }),
            ));
        }
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(TaskListApiResponse {
                    ok: false,
                    error: Some("authentication_unavailable"),
                    tasks: Vec::new(),
                    next_cursor: None,
                }),
            ));
        }
    };

    if input.team_id.is_some_and(|id| id <= 0)
        || input.project_id.is_some_and(|id| id <= 0)
        || input.assignee_id.is_some_and(|id| id <= 0)
        || input.cursor_updated_at.is_some_and(|value| value < 0)
        || input.cursor_id.is_some_and(|id| id <= 0)
        || input.cursor_updated_at.is_some() != input.cursor_id.is_some()
        || input.limit.is_some_and(|limit| !(1..=100).contains(&limit))
    {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(TaskListApiResponse {
                ok: false,
                error: Some("invalid_task_query"),
                tasks: Vec::new(),
                next_cursor: None,
            }),
        ));
    }
    if input.status.as_deref().is_some_and(|status| {
        !matches!(
            status,
            "todo" | "in_progress" | "blocked" | "review" | "done" | "cancelled"
        )
    }) {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(TaskListApiResponse {
                ok: false,
                error: Some("invalid_task_status"),
                tasks: Vec::new(),
                next_cursor: None,
            }),
        ));
    }

    if input
        .priority
        .as_deref()
        .is_some_and(|priority| !matches!(priority, "urgent" | "high" | "normal" | "low"))
    {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(TaskListApiResponse {
                ok: false,
                error: Some("invalid_task_priority"),
                tasks: Vec::new(),
                next_cursor: None,
            }),
        ));
    }

    let due_date_filter = match validate_task_list_due_date_filter(
        input.due_date_from.as_deref(),
        input.due_date_to.as_deref(),
    ) {
        Ok(filter) => filter,
        Err(TaskListDueDateFilterError::InvalidDate) => {
            return Ok((
                StatusCode::BAD_REQUEST,
                Json(TaskListApiResponse {
                    ok: false,
                    error: Some("invalid_due_date_filter"),
                    tasks: Vec::new(),
                    next_cursor: None,
                }),
            ));
        }
        Err(TaskListDueDateFilterError::InvalidRange) => {
            return Ok((
                StatusCode::BAD_REQUEST,
                Json(TaskListApiResponse {
                    ok: false,
                    error: Some("invalid_due_date_range"),
                    tasks: Vec::new(),
                    next_cursor: None,
                }),
            ));
        }
    };

    let actor_value = session.user_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let team_value = input.team_id.map(|id| id.to_string());
    let team = optional_text(team_value.as_deref());
    let project_value = input.project_id.map(|id| id.to_string());
    let project = optional_text(project_value.as_deref());
    let assignee_value = input.assignee_id.map(|id| id.to_string());
    let assignee = optional_text(assignee_value.as_deref());
    let mine_only = D1Type::Integer(if input.mine_only { 1 } else { 0 });
    let status = optional_text(input.status.as_deref());
    let priority = optional_text(input.priority.as_deref());
    let cursor_updated_value = input.cursor_updated_at.map(|value| value.to_string());
    let cursor_updated = optional_text(cursor_updated_value.as_deref());
    let cursor_id_value = input.cursor_id.map(|value| value.to_string());
    let cursor_id = optional_text(cursor_id_value.as_deref());
    let page_size = usize::try_from(input.limit.unwrap_or(50)).unwrap_or(50);
    let query_limit_value = i32::try_from(page_size + 1).unwrap_or(51);
    let limit = D1Type::Integer(query_limit_value);
    let due_date_from = optional_text(due_date_filter.from);
    let due_date_to = optional_text(due_date_filter.to);

    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(TaskListApiResponse {
                    ok: false,
                    error: Some("task_service_unavailable"),
                    tasks: Vec::new(),
                    next_cursor: None,
                }),
            ));
        }
    };
    let statement = db
        .prepare(include_str!("../../task-domain/queries/task_list.sql"))
        .bind_refs([
            &actor,
            &team,
            &project,
            &assignee,
            &mine_only,
            &status,
            &priority,
            &cursor_updated,
            &cursor_id,
            &limit,
            &due_date_from,
            &due_date_to,
        ]);
    let statement = match statement {
        Ok(statement) => statement,
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(TaskListApiResponse {
                    ok: false,
                    error: Some("task_service_unavailable"),
                    tasks: Vec::new(),
                    next_cursor: None,
                }),
            ));
        }
    };
    let result = statement.all().into_send().await;
    let result = match result {
        Ok(result) => result,
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(TaskListApiResponse {
                    ok: false,
                    error: Some("task_service_unavailable"),
                    tasks: Vec::new(),
                    next_cursor: None,
                }),
            ));
        }
    };
    log_task_list_query_meta(&result);
    let mut tasks = match result.results::<TaskListItem>() {
        Ok(tasks) => tasks,
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(TaskListApiResponse {
                    ok: false,
                    error: Some("task_service_unavailable"),
                    tasks: Vec::new(),
                    next_cursor: None,
                }),
            ));
        }
    };
    let has_more = tasks.len() > page_size;
    if has_more {
        tasks.truncate(page_size);
    }
    let next_cursor = has_more
        .then(|| tasks.last())
        .flatten()
        .map(|task| TaskListCursor {
            updated_at: task.updated_at,
            id: task.id,
        });
    Ok((
        StatusCode::OK,
        Json(TaskListApiResponse {
            ok: true,
            error: None,
            tasks,
            next_cursor,
        }),
    ))
}
