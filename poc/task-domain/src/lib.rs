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
    } else if matches!((current, target), (Review, InProgress) | (Done, InProgress) | (Cancelled, Todo))
        && !has_reason(reason)
    {
        Err(TransitionError::ReasonRequired)
    } else {
        Err(TransitionError::InvalidTransition)
    }
}

/// 校验任务状态与进度值之间的不变量。
pub fn validate_progress(status: TaskStatus, progress: u8) -> Result<(), ProgressError> {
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
    /// 已完成任务的进度必须为 100。
    DoneMustBeComplete,
    /// 待处理任务的进度必须为 0。
    TodoMustBeZero,
}

#[cfg(test)]
mod tests {
    use super::{
        ProgressError, TaskStatus, TransitionError, validate_progress, validate_transition,
    };

    #[test]
    fn allows_normal_execution_flow() {
        assert_eq!(
            validate_transition(
                TaskStatus::Todo,
                TaskStatus::InProgress,
                false,
                false,
                None
            ),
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
            validate_transition(
                TaskStatus::InProgress,
                TaskStatus::Done,
                true,
                false,
                None
            ),
            Err(TransitionError::InvalidTransition)
        );
        assert_eq!(
            validate_transition(
                TaskStatus::InProgress,
                TaskStatus::Done,
                false,
                false,
                None
            ),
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
            validate_transition(
                TaskStatus::Done,
                TaskStatus::InProgress,
                false,
                true,
                None
            ),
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
            validate_transition(
                TaskStatus::Todo,
                TaskStatus::Done,
                false,
                false,
                None
            ),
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
    fn validates_progress_invariants() {
        assert_eq!(
            validate_progress(TaskStatus::Done, 99),
            Err(ProgressError::DoneMustBeComplete)
        );
        assert_eq!(
            validate_progress(TaskStatus::Done, 100),
            Ok(())
        );
        assert_eq!(
            validate_progress(TaskStatus::Todo, 1),
            Err(ProgressError::TodoMustBeZero)
        );
        assert_eq!(
            validate_progress(TaskStatus::Blocked, 45),
            Ok(())
        );
    }
}
