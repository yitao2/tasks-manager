//! 任务创建用例及其授权、持久化端口。

use crate::TaskRepositoryError;
use teamwork_task_domain::{
    Task, TaskDraft, TaskDraftError, TaskPriority, TaskSchedule, TaskScheduleError, TaskSource,
    validate_task_draft, validate_task_schedule,
};

/// 任务创建请求。
///
/// 请求不包含可信的创建者、任务来源、初始状态、进度或验收策略；
/// 这些字段必须由服务端身份和授权结果推导。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CreateTaskRequest {
    /// 目标团队 ID。
    pub team_id: i64,
    /// 可选项目 ID。
    pub project_id: Option<i64>,
    /// 请求分配的负责人；自主创建时会被服务端强制设为当前用户。
    pub assignee_id: Option<i64>,
    /// 任务标题。
    pub title: String,
    /// 任务描述。
    pub description: Option<String>,
    /// 任务优先级。
    pub priority: TaskPriority,
    /// 计划开始日期，格式为 YYYY-MM-DD。
    pub start_date: Option<String>,
    /// 截止日期，格式为 YYYY-MM-DD。
    pub due_date: Option<String>,
    /// 预计耗时，单位为分钟。
    pub estimate_minutes: Option<i64>,
}

/// 创建任务的授权模式。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskCreationMode {
    /// 员工在授权团队内自主创建并负责该任务。
    SelfCreated,
    /// 具有分配权限的主管为团队成员创建任务。
    ManagerAssigned,
}

/// 创建任务的授权结果。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TaskCreationGrant {
    /// 服务端确认的创建模式。
    pub mode: TaskCreationMode,
    /// 代理创建或分配任务时对应的被代理管理者 ID。
    pub delegator_id: Option<i64>,
}

/// 待持久化的新任务数据。
///
/// id 与 task_no 由仓储在数据库写入时生成；仓储还必须在同一 D1 Batch
/// 中追加 task.created 事件，任何一步失败都不得留下部分数据。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewTask {
    /// 所属团队 ID。
    pub team_id: i64,
    /// 可选项目 ID。
    pub project_id: Option<i64>,
    /// 创建者用户 ID。
    pub creator_id: i64,
    /// 代理创建或分配任务时对应的被代理管理者 ID。
    pub delegator_id: Option<i64>,
    /// 主要负责人用户 ID。
    pub assignee_id: i64,
    /// 任务来源。
    pub source: TaskSource,
    /// 任务标题。
    pub title: String,
    /// 任务描述。
    pub description: Option<String>,
    /// 任务优先级。
    pub priority: TaskPriority,
    /// 计划开始日期。
    pub start_date: Option<String>,
    /// 当前截止日期。
    pub due_date: Option<String>,
    /// 创建时保留的原始截止日期。
    pub original_due_date: Option<String>,
    /// 预计耗时，单位为分钟。
    pub estimate_minutes: Option<i64>,
    /// 是否需要验收。
    pub requires_review: bool,
    /// 创建时间，UTC Unix 毫秒。
    pub created_at: i64,
}

/// 创建任务的服务端授权端口。
///
/// 实现必须基于已验证的 Session、RBAC、团队成员和项目成员关系进行检查，
/// 不得信任请求体声明的角色或用户 ID。
#[allow(async_fn_in_trait)]
pub trait TaskCreationPolicy {
    /// 校验操作者能否在指定团队/项目创建任务，并返回服务端确定的创建模式。
    async fn authorize_create(
        &self,
        actor_id: i64,
        team_id: i64,
        project_id: Option<i64>,
        requested_assignee_id: Option<i64>,
    ) -> Result<TaskCreationGrant, TaskCreationPolicyError>;
}

/// 新任务持久化端口。
#[allow(async_fn_in_trait)]
pub trait TaskCreationRepository {
    /// 原子创建任务和初始 task.created 事件，并返回数据库生成完整标识的任务。
    async fn create_task(&mut self, task: NewTask) -> Result<Task, TaskRepositoryError>;
}

/// 创建任务授权失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskCreationPolicyError {
    /// 操作者无权在指定资源范围创建任务。
    Denied,
    /// 授权数据暂时不可用。
    Unavailable,
}

/// 创建任务用例错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CreateTaskError {
    /// 请求中的用户、团队、项目或时间标识无效。
    InvalidIdentifier,
    /// 任务标题为空或预计工时无效。
    InvalidDraft(TaskDraftError),
    /// 任务日期无效或开始日期晚于截止日期。
    InvalidSchedule(TaskScheduleError),
    /// 主管分配任务时没有指定负责人。
    AssigneeRequired,
    /// 当前操作者无权创建该任务。
    Forbidden,
    /// 授权服务不可用，按失败关闭处理。
    AuthorizationUnavailable,
    /// 数据持久化服务不可用。
    StorageUnavailable,
    /// 任务创建冲突。
    Conflict,
}

/// 编排授权、领域校验和任务创建原子提交的应用服务。
pub struct TaskCreationService<R, P> {
    repository: R,
    policy: P,
}

impl<R, P> TaskCreationService<R, P>
where
    R: TaskCreationRepository,
    P: TaskCreationPolicy,
{
    /// 使用任务创建仓储和授权端口构造服务。
    pub fn new(repository: R, policy: P) -> Self {
        Self { repository, policy }
    }

    /// 创建任务；创建者、来源、负责人默认值和验收策略均由服务端确定。
    pub async fn create(
        &mut self,
        actor_id: i64,
        request: CreateTaskRequest,
        now_ms: i64,
    ) -> Result<Task, CreateTaskError> {
        if actor_id <= 0
            || request.team_id <= 0
            || request.project_id.is_some_and(|id| id <= 0)
            || request.assignee_id.is_some_and(|id| id <= 0)
            || now_ms < 0
        {
            return Err(CreateTaskError::InvalidIdentifier);
        }

        let grant = self
            .policy
            .authorize_create(
                actor_id,
                request.team_id,
                request.project_id,
                request.assignee_id,
            )
            .await
            .map_err(map_creation_policy_error)?;

        let title = request.title.trim();
        validate_task_draft(&TaskDraft {
            title,
            estimate_minutes: request.estimate_minutes,
        })
        .map_err(CreateTaskError::InvalidDraft)?;
        validate_task_schedule(&TaskSchedule {
            start_date: request.start_date.as_deref(),
            due_date: request.due_date.as_deref(),
        })
        .map_err(CreateTaskError::InvalidSchedule)?;

        let (source, assignee_id, requires_review) = match grant.mode {
            TaskCreationMode::SelfCreated => (TaskSource::SelfCreated, actor_id, false),
            TaskCreationMode::ManagerAssigned => (
                TaskSource::ManagerAssigned,
                request
                    .assignee_id
                    .ok_or(CreateTaskError::AssigneeRequired)?,
                true,
            ),
        };

        let task = NewTask {
            team_id: request.team_id,
            project_id: request.project_id,
            creator_id: actor_id,
            delegator_id: grant.delegator_id,
            assignee_id,
            source,
            title: title.to_owned(),
            description: request
                .description
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty()),
            priority: request.priority,
            start_date: request.start_date,
            original_due_date: request.due_date.clone(),
            due_date: request.due_date,
            estimate_minutes: request.estimate_minutes,
            requires_review,
            created_at: now_ms,
        };

        self.repository
            .create_task(task)
            .await
            .map_err(map_creation_repository_error)
    }
}

fn map_creation_policy_error(error: TaskCreationPolicyError) -> CreateTaskError {
    match error {
        TaskCreationPolicyError::Denied => CreateTaskError::Forbidden,
        TaskCreationPolicyError::Unavailable => CreateTaskError::AuthorizationUnavailable,
    }
}

fn map_creation_repository_error(error: TaskRepositoryError) -> CreateTaskError {
    match error {
        TaskRepositoryError::Conflict => CreateTaskError::Conflict,
        TaskRepositoryError::Unavailable => CreateTaskError::StorageUnavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        future::Future,
        task::{Context, Poll, Waker},
    };
    use teamwork_task_domain::TaskStatus;

    struct FakePolicy {
        grant: Result<TaskCreationGrant, TaskCreationPolicyError>,
    }

    impl TaskCreationPolicy for FakePolicy {
        async fn authorize_create(
            &self,
            _actor_id: i64,
            _team_id: i64,
            _project_id: Option<i64>,
            _requested_assignee_id: Option<i64>,
        ) -> Result<TaskCreationGrant, TaskCreationPolicyError> {
            self.grant
        }
    }

    #[derive(Default)]
    struct FakeRepository {
        created: Option<NewTask>,
        error: Option<TaskRepositoryError>,
    }

    impl TaskCreationRepository for FakeRepository {
        async fn create_task(&mut self, task: NewTask) -> Result<Task, TaskRepositoryError> {
            if let Some(error) = self.error {
                return Err(error);
            }
            self.created = Some(task.clone());
            Ok(Task {
                id: 91,
                task_no: "TW-0091".to_owned(),
                title: task.title,
                description: task.description,
                team_id: task.team_id,
                project_id: task.project_id,
                creator_id: task.creator_id,
                assignee_id: task.assignee_id,
                source: task.source,
                status: TaskStatus::Todo,
                priority: task.priority,
                progress: 0,
                start_date: task.start_date,
                due_date: task.due_date.clone(),
                original_due_date: task.due_date,
                estimate_minutes: task.estimate_minutes,
                requires_review: task.requires_review,
                started_at: None,
                completed_at: None,
                version: 1,
                created_at: task.created_at,
                updated_at: task.created_at,
                archived_at: None,
            })
        }
    }

    fn block_on<F: Future>(future: F) -> F::Output {
        let mut context = Context::from_waker(Waker::noop());
        let mut future = std::pin::pin!(future);
        loop {
            match future.as_mut().poll(&mut context) {
                Poll::Ready(output) => return output,
                Poll::Pending => std::thread::yield_now(),
            }
        }
    }

    fn request(assignee_id: Option<i64>) -> CreateTaskRequest {
        CreateTaskRequest {
            team_id: 10,
            project_id: Some(20),
            assignee_id,
            title: "  完成任务管理页面  ".to_owned(),
            description: Some("  增加列表和筛选  ".to_owned()),
            priority: TaskPriority::High,
            start_date: Some("2026-12-18".to_owned()),
            due_date: Some("2026-12-25".to_owned()),
            estimate_minutes: Some(120),
        }
    }

    #[test]
    fn self_created_task_uses_actor_as_creator_and_assignee() {
        let mut service = TaskCreationService::new(
            FakeRepository::default(),
            FakePolicy {
                grant: Ok(TaskCreationGrant {
                    mode: TaskCreationMode::SelfCreated,
                    delegator_id: None,
                }),
            },
        );
        let created = block_on(service.create(7, request(Some(99)), 1_000)).unwrap();
        assert_eq!(created.creator_id, 7);
        assert_eq!(created.assignee_id, 7);
        assert_eq!(created.source, TaskSource::SelfCreated);
        assert!(!created.requires_review);
        assert_eq!(created.title, "完成任务管理页面");
        assert_eq!(created.description.as_deref(), Some("增加列表和筛选"));
    }

    #[test]
    fn manager_assignment_requires_server_authorized_assignee() {
        let mut service = TaskCreationService::new(
            FakeRepository::default(),
            FakePolicy {
                grant: Ok(TaskCreationGrant {
                    mode: TaskCreationMode::ManagerAssigned,
                    delegator_id: None,
                }),
            },
        );
        let created = block_on(service.create(7, request(Some(8)), 1_000)).unwrap();
        assert_eq!(created.creator_id, 7);
        assert_eq!(created.assignee_id, 8);
        assert_eq!(created.source, TaskSource::ManagerAssigned);
        assert!(created.requires_review);
    }

    #[test]
    fn delegated_assignment_keeps_the_delegator_on_the_new_task() {
        let mut service = TaskCreationService::new(
            FakeRepository::default(),
            FakePolicy {
                grant: Ok(TaskCreationGrant {
                    mode: TaskCreationMode::ManagerAssigned,
                    delegator_id: Some(2),
                }),
            },
        );
        block_on(service.create(7, request(Some(8)), 1_000)).unwrap();
        assert_eq!(
            service.repository.created.as_ref().unwrap().delegator_id,
            Some(2)
        );
    }

    #[test]
    fn manager_assignment_without_assignee_is_rejected_before_write() {
        let mut service = TaskCreationService::new(
            FakeRepository::default(),
            FakePolicy {
                grant: Ok(TaskCreationGrant {
                    mode: TaskCreationMode::ManagerAssigned,
                    delegator_id: None,
                }),
            },
        );
        assert_eq!(
            block_on(service.create(7, request(None), 1_000)),
            Err(CreateTaskError::AssigneeRequired)
        );
        assert!(service.repository.created.is_none());
    }

    #[test]
    fn invalid_schedule_and_empty_title_are_rejected() {
        let mut service = TaskCreationService::new(
            FakeRepository::default(),
            FakePolicy {
                grant: Ok(TaskCreationGrant {
                    mode: TaskCreationMode::SelfCreated,
                    delegator_id: None,
                }),
            },
        );
        let mut invalid = request(None);
        invalid.start_date = Some("2026-12-31".to_owned());
        invalid.due_date = Some("2026-12-01".to_owned());
        assert!(matches!(
            block_on(service.create(7, invalid, 1_000)),
            Err(CreateTaskError::InvalidSchedule(_))
        ));
        let mut empty = request(None);
        empty.title = "  ".to_owned();
        assert!(matches!(
            block_on(service.create(7, empty, 1_000)),
            Err(CreateTaskError::InvalidDraft(_))
        ));
        assert!(service.repository.created.is_none());
    }

    #[test]
    fn authorization_failure_fails_closed_without_write() {
        let mut service = TaskCreationService::new(
            FakeRepository::default(),
            FakePolicy {
                grant: Err(TaskCreationPolicyError::Unavailable),
            },
        );
        assert_eq!(
            block_on(service.create(7, request(None), 1_000)),
            Err(CreateTaskError::AuthorizationUnavailable)
        );
        assert!(service.repository.created.is_none());
    }
}
