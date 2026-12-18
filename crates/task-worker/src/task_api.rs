use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, route},
};

use crate::{
    identity_repository::authenticate_current_session,
    task_policy::D1TaskPolicy,
    task_repository::D1TaskRepository,
};
use teamwork_identity_domain::SessionPurpose;
use teamwork_task_application::{
    TaskApplicationError, TaskApplicationService, ProgressUpdateRequest, StatusChangeRequest,
};
use teamwork_task_domain::TaskStatus;
use web_time::{SystemTime, UNIX_EPOCH};

fn now_ms() -> i64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    i64::try_from(millis).unwrap_or(i64::MAX)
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

fn success_response(
    task: teamwork_task_domain::Task,
) -> (StatusCode, Json<TaskMutationResponse>) {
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

/// 使用当前登录用户和任务 scope 更新任务状态。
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
    let mut service = TaskApplicationService::new(
        D1TaskRepository::new(cx),
        D1TaskPolicy::new(cx),
    );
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
    let mut service = TaskApplicationService::new(
        D1TaskRepository::new(cx),
        D1TaskPolicy::new(cx),
    );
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
