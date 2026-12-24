//! 任务字段编辑用例及其授权、持久化端口。

use crate::TaskRepositoryError;
use teamwork_task_domain::{
    Task, TaskDraft, TaskDraftError, TaskEventDraft, TaskPriority, TaskSchedule, TaskScheduleError,
    TaskSource, derive_task_events, validate_task_draft, validate_task_schedule,
};

/// 任务字段编辑请求；不允许修改创建者、来源、任务状态或资源 Scope。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EditTaskDetailsRequest {
    /// 目标任务 ID。
    pub task_id: i64,
    /// 客户端读取任务时的版本号。
    pub expected_version: i64,
    /// 新任务标题。
    pub title: String,
    /// 新任务描述。
    pub description: Option<String>,
    /// 新负责人 ID；自主创建任务不可改派。
    pub assignee_id: i64,
    /// 新优先级。
    pub priority: TaskPriority,
    /// 计划开始日期。
    pub start_date: Option<String>,
    /// 截止日期。
    pub due_date: Option<String>,
    /// 预计耗时，单位为分钟。
    pub estimate_minutes: Option<i64>,
}

/// 任务字段编辑授权结果。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TaskDetailsEditGrant {
    /// 本次操作经代理权限执行时对应的被代理管理者 ID。
    pub delegator_id: Option<i64>,
}

/// 任务编辑授权错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskDetailsEditPolicyError {
    /// 当前操作者无权编辑任务或改派负责人。
    Denied,
    /// 授权数据不可用，必须失败关闭。
    Unavailable,
}

/// 任务字段编辑授权端口。
///
/// 实现必须校验当前 Session、RBAC、团队/项目成员关系和目标负责人资格。
#[allow(async_fn_in_trait)]
pub trait TaskDetailsEditPolicy {
    /// 校验操作者编辑任务及指定负责人是否有效。
    async fn authorize_edit(
        &self,
        actor_id: i64,
        task: &Task,
        target_assignee_id: i64,
    ) -> Result<TaskDetailsEditGrant, TaskDetailsEditPolicyError>;
}

/// 任务字段编辑持久化端口。
///
/// 实现必须在一个 D1 Batch 中乐观锁更新任务、追加生命周期事件和审计记录；
/// 任何一项失败都必须回滚整个批次。
#[allow(async_fn_in_trait)]
pub trait TaskDetailsEditRepository {
    /// 原子提交任务字段、派生事件和审计记录。
    async fn commit_details_edit(
        &mut self,
        actor_id: i64,
        delegator_id: Option<i64>,
        expected_version: i64,
        updated_task: Task,
        events: Vec<TaskEventDraft>,
        changed_fields: Vec<String>,
    ) -> Result<Task, TaskRepositoryError>;
}

/// 任务字段编辑错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EditTaskDetailsError {
    /// 操作者、任务、版本或负责人 ID 无效。
    InvalidIdentifier,
    /// 标题超过允许长度。
    InvalidTitle,
    /// 标题或预计工时不符合领域规则。
    InvalidDraft(TaskDraftError),
    /// 描述超过允许长度。
    InvalidDescription,
    /// 任务日期无效或开始日期晚于截止日期。
    InvalidSchedule(TaskScheduleError),
    /// 任务不存在。
    NotFound,
    /// 任务已归档。
    Archived,
    /// 自主创建任务不能直接改派负责人。
    SelfCreatedCannotReassign,
    /// 当前操作者无权执行该操作。
    Forbidden,
    /// 授权服务不可用，按失败关闭处理。
    AuthorizationUnavailable,
    /// 任务版本已被其他请求修改。
    Conflict,
    /// 版本号递增发生整数溢出。
    VersionOverflow,
    /// 数据持久化服务不可用。
    StorageUnavailable,
}

/// 编排任务编辑授权、领域校验、事件生成和原子持久化的应用服务。
pub struct TaskDetailsEditService<R, P> {
    repository: R,
    policy: P,
}

impl<R, P> TaskDetailsEditService<R, P>
where
    R: crate::TaskRepository + TaskDetailsEditRepository,
    P: TaskDetailsEditPolicy,
{
    /// 使用任务仓储和授权端口构造编辑服务。
    pub fn new(repository: R, policy: P) -> Self {
        Self { repository, policy }
    }

    /// 编辑任务标题、描述、负责人、优先级、日期和预计耗时。
    pub async fn edit(
        &mut self,
        actor_id: i64,
        request: EditTaskDetailsRequest,
        now_ms: i64,
    ) -> Result<Task, EditTaskDetailsError> {
        if actor_id <= 0
            || request.task_id <= 0
            || request.expected_version <= 0
            || request.assignee_id <= 0
            || now_ms < 0
        {
            return Err(EditTaskDetailsError::InvalidIdentifier);
        }

        let before = self
            .repository
            .find_task(request.task_id)
            .await
            .map_err(map_repository_error)?
            .ok_or(EditTaskDetailsError::NotFound)?;

        let grant = self
            .policy
            .authorize_edit(actor_id, &before, request.assignee_id)
            .await
            .map_err(map_policy_error)?;

        if before.archived_at.is_some() {
            return Err(EditTaskDetailsError::Archived);
        }
        if before.version != request.expected_version {
            return Err(EditTaskDetailsError::Conflict);
        }
        if before.source == TaskSource::SelfCreated && before.assignee_id != request.assignee_id {
            return Err(EditTaskDetailsError::SelfCreatedCannotReassign);
        }

        let title = request.title.trim();
        if title.chars().count() > 200 {
            return Err(EditTaskDetailsError::InvalidTitle);
        }
        validate_task_draft(&TaskDraft {
            title,
            estimate_minutes: request.estimate_minutes,
        })
        .map_err(EditTaskDetailsError::InvalidDraft)?;

        let description = request
            .description
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        if description
            .as_ref()
            .is_some_and(|value| value.chars().count() > 10_000)
        {
            return Err(EditTaskDetailsError::InvalidDescription);
        }

        validate_task_schedule(&TaskSchedule {
            start_date: request.start_date.as_deref(),
            due_date: request.due_date.as_deref(),
        })
        .map_err(EditTaskDetailsError::InvalidSchedule)?;

        let mut after = before.clone();
        after.title = title.to_owned();
        after.description = description;
        after.assignee_id = request.assignee_id;
        after.priority = request.priority;
        after.start_date = request.start_date;
        after.due_date = request.due_date;
        after.estimate_minutes = request.estimate_minutes;

        let mut changed_fields = Vec::new();
        if before.title != after.title {
            changed_fields.push("title".to_owned());
        }
        if before.description != after.description {
            changed_fields.push("description".to_owned());
        }
        if before.assignee_id != after.assignee_id {
            changed_fields.push("assignee_id".to_owned());
        }
        if before.priority != after.priority {
            changed_fields.push("priority".to_owned());
        }
        if before.start_date != after.start_date {
            changed_fields.push("start_date".to_owned());
        }
        if before.due_date != after.due_date {
            changed_fields.push("due_date".to_owned());
        }
        if before.estimate_minutes != after.estimate_minutes {
            changed_fields.push("estimate_minutes".to_owned());
        }

        if changed_fields.is_empty() {
            return Ok(before);
        }

        after.updated_at = now_ms;
        after.version = before
            .version
            .checked_add(1)
            .ok_or(EditTaskDetailsError::VersionOverflow)?;

        let mut events = derive_task_events(&before, &after, actor_id, now_ms, false, None)
            .map_err(|_| EditTaskDetailsError::InvalidIdentifier)?;
        for event in &mut events {
            event.delegator_id = grant.delegator_id;
        }

        self.repository
            .commit_details_edit(
                actor_id,
                grant.delegator_id,
                request.expected_version,
                after,
                events,
                changed_fields,
            )
            .await
            .map_err(map_repository_error)
    }
}

fn map_repository_error(error: TaskRepositoryError) -> EditTaskDetailsError {
    match error {
        TaskRepositoryError::Conflict => EditTaskDetailsError::Conflict,
        TaskRepositoryError::Unavailable => EditTaskDetailsError::StorageUnavailable,
    }
}

fn map_policy_error(error: TaskDetailsEditPolicyError) -> EditTaskDetailsError {
    match error {
        TaskDetailsEditPolicyError::Denied => EditTaskDetailsError::Forbidden,
        TaskDetailsEditPolicyError::Unavailable => EditTaskDetailsError::AuthorizationUnavailable,
    }
}
