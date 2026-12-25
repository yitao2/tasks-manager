//! TeamWork 任务领域的纯 Rust 规则。
//!
//! 本 crate 不依赖 Workers、D1 或 UI，可在独立上下文中验证任务状态机。

/// 任务当前状态。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskStatus {
    /// 尚未开始。
    Todo,
    /// 正在执行。
    InProgress,
    /// 因依赖或问题无法继续。
    Blocked,
    /// 已提交完成，等待验收。
    Review,
    /// 已完成。
    Done,
    /// 已取消。
    Cancelled,
}

impl TaskStatus {
    /// 返回数据库和事件契约使用的稳定状态标识。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Blocked => "blocked",
            Self::Review => "review",
            Self::Done => "done",
            Self::Cancelled => "cancelled",
        }
    }
}

/// 判断任务状态转换是否合法。
///
/// `can_reopen` 仅用于从终态重新打开任务；`reason` 用于退回或重新打开操作。
pub fn validate_transition(
    current: TaskStatus,
    target: TaskStatus,
    requires_review: bool,
    can_reopen: bool,
    reason: Option<&str>,
) -> Result<(), TransitionError> {
    use TaskStatus::{Blocked, Cancelled, Done, InProgress, Review, Todo};

    let allowed = match (current, target) {
        (Todo, InProgress | Cancelled) => true,
        (InProgress, Blocked | Cancelled) => true,
        (InProgress, Review) => requires_review,
        (InProgress, Done) => !requires_review,
        (Blocked, InProgress | Cancelled) => true,
        (Review, Done) => true,
        (Review, InProgress) => has_reason(reason),
        (Done, InProgress) => can_reopen && has_reason(reason),
        (Cancelled, Todo) => can_reopen && has_reason(reason),
        _ => false,
    };

    if allowed {
        Ok(())
    } else if matches!((current, target), (Done, InProgress) | (Cancelled, Todo)) && !can_reopen {
        Err(TransitionError::ReopenForbidden)
    } else if matches!(
        (current, target),
        (Review, InProgress) | (Done, InProgress) | (Cancelled, Todo)
    ) && !has_reason(reason)
    {
        Err(TransitionError::ReasonRequired)
    } else {
        Err(TransitionError::InvalidTransition)
    }
}

/// 校验任务状态与进度值之间的不变量。
pub fn validate_progress(status: TaskStatus, progress: i64) -> Result<(), ProgressError> {
    if !(0..=100).contains(&progress) {
        return Err(ProgressError::OutOfRange);
    }

    if status == TaskStatus::Done && progress != 100 {
        return Err(ProgressError::DoneMustBeComplete);
    }

    if status == TaskStatus::Todo && progress != 0 {
        return Err(ProgressError::TodoMustBeZero);
    }

    Ok(())
}

fn has_reason(reason: Option<&str>) -> bool {
    reason.is_some_and(|value| !value.trim().is_empty())
}

impl TaskSource {
    /// 返回数据库使用的稳定任务来源标识。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ManagerAssigned => "manager_assigned",
            Self::SelfCreated => "self_created",
        }
    }
}

/// 任务持久化后的领域实体。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Task {
    /// 数据库内部主键。
    pub id: i64,
    /// 面向用户展示的唯一任务编号。
    pub task_no: String,
    /// 任务标题。
    pub title: String,
    /// 任务描述。
    pub description: Option<String>,
    /// 所属团队 ID。
    pub team_id: i64,
    /// 所属项目 ID；不属于项目时为空。
    pub project_id: Option<i64>,
    /// 创建者用户 ID。
    pub creator_id: i64,
    /// 唯一主要负责人用户 ID。
    pub assignee_id: i64,
    /// 任务来源。
    pub source: TaskSource,
    /// 当前任务状态。
    pub status: TaskStatus,
    /// 当前任务优先级。
    pub priority: TaskPriority,
    /// 当前进度，范围为 0..=100。
    pub progress: u8,
    /// 计划开始日期，格式为 YYYY-MM-DD。
    pub start_date: Option<String>,
    /// 当前截止日期，格式为 YYYY-MM-DD。
    pub due_date: Option<String>,
    /// 创建时的原始截止日期，延期时不覆盖。
    pub original_due_date: Option<String>,
    /// 预计耗时，单位为分钟。
    pub estimate_minutes: Option<i64>,
    /// 是否需要主管或项目负责人验收。
    pub requires_review: bool,
    /// 首次进入进行中状态的 UTC Unix 毫秒时间。
    pub started_at: Option<i64>,
    /// 最近一次进入已完成状态的 UTC Unix 毫秒时间。
    pub completed_at: Option<i64>,
    /// 乐观锁版本号。
    pub version: i64,
    /// 创建时间，UTC Unix 毫秒。
    pub created_at: i64,
    /// 最近更新时间，UTC Unix 毫秒。
    pub updated_at: i64,
    /// 逻辑归档时间，UTC Unix 毫秒。
    pub archived_at: Option<i64>,
}

/// 一次任务进展提交。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskUpdate {
    /// 进展记录主键。
    pub id: i64,
    /// 关联任务 ID。
    pub task_id: i64,
    /// 提交进展的用户 ID。
    pub author_id: i64,
    /// 更新前进度。
    pub progress_before: u8,
    /// 更新后进度。
    pub progress_after: u8,
    /// 本次完成内容。
    pub content: String,
    /// 当前阻塞原因。
    pub blocker: Option<String>,
    /// 下一步计划。
    pub next_step: Option<String>,
    /// 提交时间，UTC Unix 毫秒。
    pub created_at: i64,
}

/// 尚未持久化的任务进展记录。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskUpdateDraft {
    /// 关联任务 ID。
    pub task_id: i64,
    /// 提交进展的用户 ID。
    pub author_id: i64,
    /// 更新前进度。
    pub progress_before: u8,
    /// 更新后进度。
    pub progress_after: u8,
    /// 本次完成内容。
    pub content: String,
    /// 当前阻塞原因。
    pub blocker: Option<String>,
    /// 下一步计划。
    pub next_step: Option<String>,
    /// 提交时间，UTC Unix 毫秒。
    pub created_at: i64,
}

/// 任务事件类型。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskEventType {
    /// 任务创建。
    Created,
    /// 负责人变更。
    Assigned,
    /// 任务状态变更。
    StatusChanged,
    /// 任务进度变更。
    ProgressUpdated,
    /// 截止日期变更。
    DueDateChanged,
    /// 首次完成。
    CompletedFirst,
    /// 重新打开后再次完成。
    CompletedAgain,
    /// 任务重新打开。
    Reopened,
    /// 进入阻塞状态。
    Blocked,
    /// 离开阻塞状态。
    Unblocked,
    /// 任务归档。
    Archived,
    /// 任务取消。
    Cancelled,
}

impl TaskEventType {
    /// 返回数据库使用的稳定事件标识。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Created => "task.created",
            Self::Assigned => "task.assigned",
            Self::StatusChanged => "task.status_changed",
            Self::ProgressUpdated => "task.progress_updated",
            Self::DueDateChanged => "task.due_date_changed",
            Self::CompletedFirst => "task.completed_first",
            Self::CompletedAgain => "task.completed_again",
            Self::Reopened => "task.reopened",
            Self::Blocked => "task.blocked",
            Self::Unblocked => "task.unblocked",
            Self::Archived => "task.archived",
            Self::Cancelled => "task.cancelled",
        }
    }
}

/// 站内任务通知类型。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskNotificationType {
    /// 任务分配给当前用户。
    TaskAssigned,
    /// 任务进度更新。
    TaskProgressUpdated,
    /// 任务进入阻塞状态。
    TaskBlocked,
    /// 任务提交验收。
    TaskReviewRequested,
    /// 验收退回任务。
    TaskReviewReturned,
    /// 任务完成。
    TaskCompleted,
    /// 任务截止日期变更。
    TaskDueDateChanged,
    /// 任务重新打开。
    TaskReopened,
}

impl TaskNotificationType {
    /// 返回数据库使用的稳定通知类型标识。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TaskAssigned => "task_assigned",
            Self::TaskProgressUpdated => "task_progress_updated",
            Self::TaskBlocked => "task_blocked",
            Self::TaskReviewRequested => "task_review_requested",
            Self::TaskReviewReturned => "task_review_returned",
            Self::TaskCompleted => "task_completed",
            Self::TaskDueDateChanged => "task_due_date_changed",
            Self::TaskReopened => "task_reopened",
        }
    }
}

/// 持久化的站内任务通知。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskNotification {
    /// 通知记录主键。
    pub id: i64,
    /// 接收通知的用户 ID。
    pub recipient_id: i64,
    /// 触发通知的操作者用户 ID。
    pub actor_id: i64,
    /// 关联任务 ID。
    pub task_id: i64,
    /// 触发通知的任务事件 ID。
    pub event_id: i64,
    /// 通知类型。
    pub notification_type: TaskNotificationType,
    /// 已读时间，UTC Unix 毫秒；未读时为空。
    pub read_at: Option<i64>,
    /// 通知创建时间，UTC Unix 毫秒。
    pub created_at: i64,
}

/// 任务不可变事件记录。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskEvent {
    /// 事件记录主键。
    pub id: i64,
    /// 关联任务 ID。
    pub task_id: i64,
    /// 执行操作的用户 ID。
    pub actor_id: i64,
    /// 代理执行时对应的被代理管理者 ID；直接执行时为空。
    pub delegator_id: Option<i64>,
    /// 事件类型。
    pub event_type: TaskEventType,
    /// 发生变化的字段名称。
    pub field_name: Option<String>,
    /// 变更前的值。
    pub old_value: Option<String>,
    /// 变更后的值。
    pub new_value: Option<String>,
    /// 操作原因。
    pub reason: Option<String>,
    /// 事件时间，UTC Unix 毫秒。
    pub created_at: i64,
}

/// 尚未持久化的任务事件草稿。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskEventDraft {
    /// 关联任务 ID。
    pub task_id: i64,
    /// 执行操作的用户 ID。
    pub actor_id: i64,
    /// 代理执行时对应的被代理管理者 ID；直接执行时为空。
    pub delegator_id: Option<i64>,
    /// 事件类型。
    pub event_type: TaskEventType,
    /// 发生变化的字段名称。
    pub field_name: Option<String>,
    /// 变更前的值。
    pub old_value: Option<String>,
    /// 变更后的值。
    pub new_value: Option<String>,
    /// 操作原因。
    pub reason: Option<String>,
    /// 事件时间，UTC Unix 毫秒。
    pub created_at: i64,
}

/// 任务事件生成失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskEventDerivationError {
    /// 更新前后的任务 ID 不一致。
    TaskIdMismatch,
}

/// 根据任务更新前后的快照生成追加式事件草稿。
///
/// 调用方必须先完成权限、状态转换和字段校验，再调用本函数；本函数只负责
/// 将已接受的领域变更转换为稳定事件，不执行持久化或授权判断。
pub fn derive_task_events(
    before: &Task,
    after: &Task,
    actor_id: i64,
    created_at: i64,
    has_previous_completion: bool,
    reason: Option<&str>,
) -> Result<Vec<TaskEventDraft>, TaskEventDerivationError> {
    if before.id != after.id {
        return Err(TaskEventDerivationError::TaskIdMismatch);
    }

    let mut events = Vec::new();
    let reason = reason
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);

    if before.status != after.status {
        events.push(TaskEventDraft {
            task_id: after.id,
            actor_id,
            delegator_id: None,
            event_type: TaskEventType::StatusChanged,
            field_name: Some("status".to_owned()),
            old_value: Some(before.status.as_str().to_owned()),
            new_value: Some(after.status.as_str().to_owned()),
            reason: reason.clone(),
            created_at,
        });

        let mut lifecycle_events = Vec::new();

        if before.status == TaskStatus::Blocked && after.status != TaskStatus::Blocked {
            lifecycle_events.push(TaskEventType::Unblocked);
        }

        match (before.status, after.status) {
            (TaskStatus::Done, TaskStatus::InProgress)
            | (TaskStatus::Cancelled, TaskStatus::Todo) => {
                lifecycle_events.push(TaskEventType::Reopened);
            }
            (_, TaskStatus::Done) => {
                lifecycle_events.push(if has_previous_completion {
                    TaskEventType::CompletedAgain
                } else {
                    TaskEventType::CompletedFirst
                });
            }
            (_, TaskStatus::Blocked) => lifecycle_events.push(TaskEventType::Blocked),
            (_, TaskStatus::Cancelled) => lifecycle_events.push(TaskEventType::Cancelled),
            _ => {}
        }

        for event_type in lifecycle_events {
            events.push(TaskEventDraft {
                task_id: after.id,
                actor_id,
                delegator_id: None,
                event_type,
                field_name: None,
                old_value: None,
                new_value: None,
                reason: reason.clone(),
                created_at,
            });
        }
    }

    if before.assignee_id != after.assignee_id {
        events.push(TaskEventDraft {
            task_id: after.id,
            actor_id,
            delegator_id: None,
            event_type: TaskEventType::Assigned,
            field_name: Some("assignee_id".to_owned()),
            old_value: Some(before.assignee_id.to_string()),
            new_value: Some(after.assignee_id.to_string()),
            reason: reason.clone(),
            created_at,
        });
    }

    if before.progress != after.progress {
        events.push(TaskEventDraft {
            task_id: after.id,
            actor_id,
            delegator_id: None,
            event_type: TaskEventType::ProgressUpdated,
            field_name: Some("progress".to_owned()),
            old_value: Some(before.progress.to_string()),
            new_value: Some(after.progress.to_string()),
            reason: reason.clone(),
            created_at,
        });
    }

    if before.due_date != after.due_date {
        events.push(TaskEventDraft {
            task_id: after.id,
            actor_id,
            delegator_id: None,
            event_type: TaskEventType::DueDateChanged,
            field_name: Some("due_date".to_owned()),
            old_value: before.due_date.clone(),
            new_value: after.due_date.clone(),
            reason,
            created_at,
        });
    }

    Ok(events)
}

/// 阻塞时长计算失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlockedDurationError {
    /// 事件列表包含多个任务。
    MultipleTasks,
    /// 事件时间未按升序排列。
    EventsOutOfOrder,
    /// 尚未进入阻塞状态却收到离开阻塞事件。
    UnblockedWithoutBlocked,
    /// 任务已处于阻塞状态却再次进入阻塞。
    RepeatedBlocked,
    /// 统计截止时间早于事件列表中的最后一个事件。
    CutoffBeforeLastEvent,
    /// 阻塞时长累计发生整数溢出。
    DurationOverflow,
}

/// 根据任务事件计算累计阻塞时长，返回毫秒数。
///
/// 事件必须属于同一任务，并按 created_at 升序排列。任务在统计截止时仍处于
/// blocked 状态时，使用 cutoff_at_ms 作为当前阻塞区间的结束时间。
pub fn calculate_blocked_duration_ms(
    events: &[TaskEvent],
    cutoff_at_ms: i64,
) -> Result<i64, BlockedDurationError> {
    let Some(first_event) = events.first() else {
        return Ok(0);
    };

    let task_id = first_event.task_id;
    let mut previous_event_at = first_event.created_at;
    let mut blocked_since = None;
    let mut total_duration_ms = 0_i64;

    for (index, event) in events.iter().enumerate() {
        if event.task_id != task_id {
            return Err(BlockedDurationError::MultipleTasks);
        }

        if index > 0 {
            if event.created_at < previous_event_at {
                return Err(BlockedDurationError::EventsOutOfOrder);
            }
            previous_event_at = event.created_at;
        }

        match event.event_type {
            TaskEventType::Blocked => {
                if blocked_since.is_some() {
                    return Err(BlockedDurationError::RepeatedBlocked);
                }
                blocked_since = Some(event.created_at);
            }
            TaskEventType::Unblocked => {
                let start_at = blocked_since
                    .take()
                    .ok_or(BlockedDurationError::UnblockedWithoutBlocked)?;
                let duration = event
                    .created_at
                    .checked_sub(start_at)
                    .ok_or(BlockedDurationError::DurationOverflow)?;
                total_duration_ms = total_duration_ms
                    .checked_add(duration)
                    .ok_or(BlockedDurationError::DurationOverflow)?;
            }
            _ => {}
        }
    }

    if cutoff_at_ms < previous_event_at {
        return Err(BlockedDurationError::CutoffBeforeLastEvent);
    }

    if let Some(start_at) = blocked_since {
        let duration = cutoff_at_ms
            .checked_sub(start_at)
            .ok_or(BlockedDurationError::DurationOverflow)?;
        total_duration_ms = total_duration_ms
            .checked_add(duration)
            .ok_or(BlockedDurationError::DurationOverflow)?;
    }

    Ok(total_duration_ms)
}

/// 任务优先级。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskPriority {
    /// 紧急。
    Urgent,
    /// 高优先级。
    High,
    /// 普通优先级。
    Normal,
    /// 低优先级。
    Low,
}

impl TaskPriority {
    /// 返回数据库使用的稳定优先级标识。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Urgent => "urgent",
            Self::High => "high",
            Self::Normal => "normal",
            Self::Low => "low",
        }
    }
}

/// 任务创建来源。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskSource {
    /// 由主管或有分配权限的负责人创建。
    ManagerAssigned,
    /// 由员工自主创建。
    SelfCreated,
}

/// 任务创建时需要校验的基础字段。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskDraft<'a> {
    /// 任务标题。
    pub title: &'a str,
    /// 预计耗时，单位为分钟；未估算时为空。
    pub estimate_minutes: Option<i64>,
}

/// 用于项目进度汇总的任务样本。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TaskProgressSample {
    /// 当前任务状态。
    pub status: TaskStatus,
    /// 当前进度，范围为 0..=100。
    pub progress: u8,
    /// 预计耗时，单位为正整数分钟；未估算时为空。
    pub estimate_minutes: Option<i64>,
    /// 是否已逻辑归档。
    pub is_archived: bool,
}

/// 项目进度统计结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectProgressSummary {
    /// 未归档且未取消的有效任务数量。
    pub active_task_count: usize,
    /// 当前处于 done 状态的有效任务数量。
    pub completed_task_count: usize,
    /// 当前处于 cancelled 状态且未归档的任务数量。
    pub cancelled_task_count: usize,
    /// 有预计工时的有效任务数量。
    pub estimated_task_count: usize,
    /// 按任务数量计算的完成百分比；无有效任务时为空。
    pub task_completion_percent: Option<f64>,
    /// 有预计工时任务占有效任务的百分比；无有效任务时为空。
    pub estimate_coverage_percent: Option<f64>,
    /// 仅按有预计工时任务计算的工时加权进度百分比；无工时样本时为空。
    pub weighted_progress_percent: Option<f64>,
    /// 是否存在未填写预计工时的有效任务。
    pub is_partial_estimate: bool,
}

/// 项目进度计算失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectProgressError {
    /// 任务进度违反范围或终态不变量。
    InvalidProgress(ProgressError),
    /// 预计耗时不是正整数分钟。
    InvalidEstimate,
    /// 工时加权累计发生整数溢出。
    ArithmeticOverflow,
}

/// 根据有效任务样本计算项目任务数进度、工时覆盖率和工时加权进度。
///
/// cancelled 与 archived 任务不进入正常完成率分母；工时缺失时只对已估算任务
/// 计算加权值，并通过 is_partial_estimate 明确标记部分估算。
pub fn calculate_project_progress(
    samples: &[TaskProgressSample],
) -> Result<ProjectProgressSummary, ProjectProgressError> {
    let mut active_task_count = 0_usize;
    let mut completed_task_count = 0_usize;
    let mut cancelled_task_count = 0_usize;
    let mut estimated_task_count = 0_usize;
    let mut total_estimate_minutes = 0_i128;
    let mut weighted_progress_total = 0_i128;

    for sample in samples {
        if sample.is_archived {
            continue;
        }

        if sample.status == TaskStatus::Cancelled {
            cancelled_task_count += 1;
            continue;
        }

        validate_progress(sample.status, i64::from(sample.progress))
            .map_err(ProjectProgressError::InvalidProgress)?;

        if let Some(minutes) = sample.estimate_minutes {
            if minutes <= 0 {
                return Err(ProjectProgressError::InvalidEstimate);
            }

            let estimate = i128::from(minutes);
            total_estimate_minutes = total_estimate_minutes
                .checked_add(estimate)
                .ok_or(ProjectProgressError::ArithmeticOverflow)?;
            let weighted_progress = estimate
                .checked_mul(i128::from(sample.progress))
                .ok_or(ProjectProgressError::ArithmeticOverflow)?;
            weighted_progress_total = weighted_progress_total
                .checked_add(weighted_progress)
                .ok_or(ProjectProgressError::ArithmeticOverflow)?;
            estimated_task_count += 1;
        }

        active_task_count += 1;
        if sample.status == TaskStatus::Done {
            completed_task_count += 1;
        }
    }

    let task_completion_percent = (active_task_count > 0)
        .then_some(completed_task_count as f64 * 100.0 / active_task_count as f64);
    let estimate_coverage_percent = (active_task_count > 0)
        .then_some(estimated_task_count as f64 * 100.0 / active_task_count as f64);
    let weighted_progress_percent = (total_estimate_minutes > 0)
        .then_some(weighted_progress_total as f64 / total_estimate_minutes as f64);

    Ok(ProjectProgressSummary {
        active_task_count,
        completed_task_count,
        cancelled_task_count,
        estimated_task_count,
        task_completion_percent,
        estimate_coverage_percent,
        weighted_progress_percent,
        is_partial_estimate: active_task_count > 0 && estimated_task_count < active_task_count,
    })
}

/// 判断任务是否按时首次完成。
///
/// deadline_at_ms 必须由服务层按公司业务时区将 original_due_date 转换为当日结束时间；
/// 无原始截止日期时返回 None，不将该任务纳入按时完成率分母。
pub fn is_on_time_completion(
    deadline_at_ms: Option<i64>,
    first_completed_at_ms: i64,
) -> Option<bool> {
    deadline_at_ms.map(|deadline| first_completed_at_ms <= deadline)
}

/// 任务计划日期字段。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TaskSchedule<'a> {
    /// 计划开始日期，格式为 YYYY-MM-DD；未指定时为空。
    pub start_date: Option<&'a str>,
    /// 当前截止日期，格式为 YYYY-MM-DD；未指定时为空。
    pub due_date: Option<&'a str>,
}

/// 任务计划日期校验失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskScheduleError {
    /// 计划开始日期格式或取值无效。
    InvalidStartDate(DateError),
    /// 截止日期格式或取值无效。
    InvalidDueDate(DateError),
    /// 计划开始日期晚于截止日期。
    StartAfterDueDate,
}

/// 校验任务计划日期及开始/截止日期顺序。
///
/// 日期均先按真实公历日期校验，再利用固定宽度 ISO 日期的字典序比较先后。
pub fn validate_task_schedule(schedule: &TaskSchedule<'_>) -> Result<(), TaskScheduleError> {
    if let Some(start_date) = schedule.start_date {
        validate_iso_date(start_date).map_err(TaskScheduleError::InvalidStartDate)?;
    }

    if let Some(due_date) = schedule.due_date {
        validate_iso_date(due_date).map_err(TaskScheduleError::InvalidDueDate)?;
    }

    if let (Some(start_date), Some(due_date)) = (schedule.start_date, schedule.due_date) {
        if start_date > due_date {
            return Err(TaskScheduleError::StartAfterDueDate);
        }
    }

    Ok(())
}

/// 校验任务创建字段。
pub fn validate_task_draft(draft: &TaskDraft<'_>) -> Result<(), TaskDraftError> {
    if draft.title.trim().is_empty() {
        return Err(TaskDraftError::EmptyTitle);
    }

    if draft.estimate_minutes.is_some_and(|minutes| minutes <= 0) {
        return Err(TaskDraftError::InvalidEstimate);
    }

    Ok(())
}

/// 校验符合 `YYYY-MM-DD` 格式且真实存在的公历日期。
pub fn validate_iso_date(value: &str) -> Result<(), DateError> {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return Err(DateError::InvalidFormat);
    }

    let year = parse_date_part(&bytes[0..4]).ok_or(DateError::InvalidFormat)?;
    let month = parse_date_part(&bytes[5..7]).ok_or(DateError::InvalidFormat)?;
    let day = parse_date_part(&bytes[8..10]).ok_or(DateError::InvalidFormat)?;

    if year == 0 || !(1..=12).contains(&month) {
        return Err(DateError::OutOfRange);
    }

    let leap_year = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap_year => 29,
        2 => 28,
        _ => return Err(DateError::OutOfRange),
    };

    if !(1..=days_in_month).contains(&day) {
        return Err(DateError::OutOfRange);
    }

    Ok(())
}

fn parse_date_part(bytes: &[u8]) -> Option<u32> {
    bytes.iter().try_fold(0_u32, |value, byte| {
        if !byte.is_ascii_digit() {
            return None;
        }
        Some(value * 10 + u32::from(*byte - b'0'))
    })
}

/// 日期格式或取值不合法的原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DateError {
    /// 日期必须使用 YYYY-MM-DD 格式。
    InvalidFormat,
    /// 日期不是有效公历日期。
    OutOfRange,
}

/// 我的任务列表截止日期筛选范围。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TaskListDueDateFilter<'a> {
    /// 闭区间下界；空字符串会被规范化为未指定。
    pub from: Option<&'a str>,
    /// 闭区间上界；空字符串会被规范化为未指定。
    pub to: Option<&'a str>,
}

/// 我的任务列表截止日期筛选校验失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskListDueDateFilterError {
    /// 任一非空边界不是有效的 YYYY-MM-DD 公历日期。
    InvalidDate,
    /// 下界晚于上界。
    InvalidRange,
}

/// 校验并规范化我的任务列表截止日期筛选。
///
/// 边界独立可选，空字符串视为未设置；非空值必须是有效公历日期，
/// 两端同时存在时要求下界不晚于上界。
pub fn validate_task_list_due_date_filter<'a>(
    from: Option<&'a str>,
    to: Option<&'a str>,
) -> Result<TaskListDueDateFilter<'a>, TaskListDueDateFilterError> {
    let from = from.filter(|value| !value.is_empty());
    let to = to.filter(|value| !value.is_empty());

    if from
        .into_iter()
        .chain(to)
        .any(|value| validate_iso_date(value).is_err())
    {
        return Err(TaskListDueDateFilterError::InvalidDate);
    }

    if from.zip(to).is_some_and(|(from, to)| from > to) {
        return Err(TaskListDueDateFilterError::InvalidRange);
    }

    Ok(TaskListDueDateFilter { from, to })
}

/// 任务创建字段校验失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskDraftError {
    /// 标题去除首尾空白后不能为空。
    EmptyTitle,
    /// 预计耗时必须是正整数分钟。
    InvalidEstimate,
}

/// 状态转换失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransitionError {
    /// 当前状态不允许转换到目标状态。
    InvalidTransition,
    /// 重新打开任务需要专门权限。
    ReopenForbidden,
    /// 退回或重新打开任务必须填写原因。
    ReasonRequired,
}

/// 进度不变量校验失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProgressError {
    /// 进度必须在 0 到 100 之间。
    OutOfRange,
    /// 已完成任务的进度必须为 100。
    DoneMustBeComplete,
    /// 待处理任务的进度必须为 0。
    TodoMustBeZero,
}

#[cfg(test)]
mod tests {
    use super::{
        ProgressError, TaskListDueDateFilter, TaskListDueDateFilterError, TaskStatus,
        TransitionError, validate_progress, validate_task_list_due_date_filter,
        validate_transition,
    };

    #[test]
    fn exposes_stable_notification_identifiers() {
        use super::TaskNotificationType;

        assert_eq!(TaskNotificationType::TaskAssigned.as_str(), "task_assigned");
        assert_eq!(
            TaskNotificationType::TaskReviewRequested.as_str(),
            "task_review_requested"
        );
    }

    #[test]
    fn exposes_stable_persistence_identifiers() {
        use super::{TaskEventType, TaskPriority, TaskSource};

        assert_eq!(TaskStatus::InProgress.as_str(), "in_progress");
        assert_eq!(TaskPriority::Urgent.as_str(), "urgent");
        assert_eq!(TaskSource::SelfCreated.as_str(), "self_created");
        assert_eq!(
            TaskEventType::CompletedFirst.as_str(),
            "task.completed_first"
        );
    }

    #[test]
    fn allows_normal_execution_flow() {
        assert_eq!(
            validate_transition(TaskStatus::Todo, TaskStatus::InProgress, false, false, None),
            Ok(())
        );
        assert_eq!(
            validate_transition(
                TaskStatus::InProgress,
                TaskStatus::Blocked,
                false,
                false,
                None
            ),
            Ok(())
        );
        assert_eq!(
            validate_transition(
                TaskStatus::Blocked,
                TaskStatus::InProgress,
                false,
                false,
                None
            ),
            Ok(())
        );
    }

    #[test]
    fn review_policy_controls_completion_path() {
        assert_eq!(
            validate_transition(
                TaskStatus::InProgress,
                TaskStatus::Review,
                true,
                false,
                None
            ),
            Ok(())
        );
        assert_eq!(
            validate_transition(TaskStatus::InProgress, TaskStatus::Done, true, false, None),
            Err(TransitionError::InvalidTransition)
        );
        assert_eq!(
            validate_transition(TaskStatus::InProgress, TaskStatus::Done, false, false, None),
            Ok(())
        );
    }

    #[test]
    fn review_rejection_requires_a_non_empty_reason() {
        assert_eq!(
            validate_transition(
                TaskStatus::Review,
                TaskStatus::InProgress,
                true,
                false,
                Some("  ")
            ),
            Err(TransitionError::ReasonRequired)
        );
        assert_eq!(
            validate_transition(
                TaskStatus::Review,
                TaskStatus::InProgress,
                true,
                false,
                Some("验收未通过")
            ),
            Ok(())
        );
    }

    #[test]
    fn reopening_terminal_tasks_requires_permission_and_reason() {
        assert_eq!(
            validate_transition(
                TaskStatus::Done,
                TaskStatus::InProgress,
                false,
                false,
                Some("重新安排")
            ),
            Err(TransitionError::ReopenForbidden)
        );
        assert_eq!(
            validate_transition(TaskStatus::Done, TaskStatus::InProgress, false, true, None),
            Err(TransitionError::ReasonRequired)
        );
        assert_eq!(
            validate_transition(
                TaskStatus::Done,
                TaskStatus::InProgress,
                false,
                true,
                Some("需求变更")
            ),
            Ok(())
        );
        assert_eq!(
            validate_transition(
                TaskStatus::Cancelled,
                TaskStatus::Todo,
                false,
                true,
                Some("重新启动")
            ),
            Ok(())
        );
    }

    #[test]
    fn rejects_unsupported_transitions() {
        assert_eq!(
            validate_transition(TaskStatus::Todo, TaskStatus::Done, false, false, None),
            Err(TransitionError::InvalidTransition)
        );
        assert_eq!(
            validate_transition(
                TaskStatus::Cancelled,
                TaskStatus::InProgress,
                false,
                true,
                Some("重新启动")
            ),
            Err(TransitionError::InvalidTransition)
        );
    }

    #[test]
    fn validates_calendar_dates() {
        use super::{DateError, validate_iso_date};

        assert_eq!(validate_iso_date("2024-02-29"), Ok(()));
        assert_eq!(validate_iso_date("2000-02-29"), Ok(()));
        assert_eq!(validate_iso_date("1900-02-29"), Err(DateError::OutOfRange));
        assert_eq!(validate_iso_date("2025-02-29"), Err(DateError::OutOfRange));
        assert_eq!(validate_iso_date("2025-13-01"), Err(DateError::OutOfRange));
        assert_eq!(validate_iso_date("2025-04-31"), Err(DateError::OutOfRange));
        assert_eq!(
            validate_iso_date("2025/04/30"),
            Err(DateError::InvalidFormat)
        );
        assert_eq!(
            validate_iso_date("2025-4-30"),
            Err(DateError::InvalidFormat)
        );
    }

    #[test]
    fn validates_task_list_due_date_filter_boundaries() {
        assert_eq!(
            validate_task_list_due_date_filter(None, None),
            Ok(TaskListDueDateFilter {
                from: None,
                to: None,
            })
        );
        assert_eq!(
            validate_task_list_due_date_filter(Some(""), Some("")),
            Ok(TaskListDueDateFilter {
                from: None,
                to: None,
            })
        );
        assert_eq!(
            validate_task_list_due_date_filter(Some("2024-02-29"), Some("2024-02-29")),
            Ok(TaskListDueDateFilter {
                from: Some("2024-02-29"),
                to: Some("2024-02-29"),
            })
        );
        assert_eq!(
            validate_task_list_due_date_filter(Some("2025-02-29"), None),
            Err(TaskListDueDateFilterError::InvalidDate)
        );
        assert_eq!(
            validate_task_list_due_date_filter(None, Some("2026-02-30")),
            Err(TaskListDueDateFilterError::InvalidDate)
        );
        assert_eq!(
            validate_task_list_due_date_filter(Some(" 2026-12-01"), None),
            Err(TaskListDueDateFilterError::InvalidDate)
        );
        assert_eq!(
            validate_task_list_due_date_filter(Some("2026-12-01T00:00:00Z"), None),
            Err(TaskListDueDateFilterError::InvalidDate)
        );
        assert_eq!(
            validate_task_list_due_date_filter(Some("2026-12-11"), Some("2026-12-10")),
            Err(TaskListDueDateFilterError::InvalidRange)
        );
    }

    #[test]
    fn validates_task_draft_fields() {
        use super::{TaskDraft, TaskDraftError, validate_task_draft};

        assert_eq!(
            validate_task_draft(&TaskDraft {
                title: "  ",
                estimate_minutes: None,
            }),
            Err(TaskDraftError::EmptyTitle)
        );
        assert_eq!(
            validate_task_draft(&TaskDraft {
                title: "有效标题",
                estimate_minutes: Some(0),
            }),
            Err(TaskDraftError::InvalidEstimate)
        );
        assert_eq!(
            validate_task_draft(&TaskDraft {
                title: "有效标题",
                estimate_minutes: Some(-5),
            }),
            Err(TaskDraftError::InvalidEstimate)
        );
        assert_eq!(
            validate_task_draft(&TaskDraft {
                title: "有效标题",
                estimate_minutes: Some(30),
            }),
            Ok(())
        );
        assert_eq!(
            validate_task_draft(&TaskDraft {
                title: "有效标题",
                estimate_minutes: None,
            }),
            Ok(())
        );
    }

    #[test]
    fn validates_progress_invariants() {
        assert_eq!(
            validate_progress(TaskStatus::Done, 99),
            Err(ProgressError::DoneMustBeComplete)
        );
        assert_eq!(validate_progress(TaskStatus::Done, 100), Ok(()));
        assert_eq!(
            validate_progress(TaskStatus::InProgress, 101),
            Err(ProgressError::OutOfRange)
        );
        assert_eq!(
            validate_progress(TaskStatus::InProgress, -1),
            Err(ProgressError::OutOfRange)
        );
        assert_eq!(
            validate_progress(TaskStatus::Todo, 1),
            Err(ProgressError::TodoMustBeZero)
        );
        assert_eq!(validate_progress(TaskStatus::Blocked, 45), Ok(()));
    }
}

/// 上海业务日期与统计窗口规则。
pub mod analytics_time;
