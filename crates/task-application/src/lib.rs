//! TeamWork 任务应用服务层。
//!
//! 本 crate 编排身份授权、领域规则和仓储事务边界；不依赖 Workers、D1 或 HTTP 框架。
//! 具体运行时通过 TaskRepository 实现 D1 Batch 原子写入。

/// 任务创建用例及授权、持久化端口。
pub mod creation;
/// 任务字段编辑用例及授权、持久化端口。
pub mod edit;

use teamwork_task_domain::{
    ProgressError, Task, TaskEventDraft, TaskStatus, TaskUpdateDraft, TransitionError,
    derive_task_events, validate_progress, validate_transition,
};

/// 根据全局、团队和项目范围的有效授权判断是否允许重新打开任务。
///
/// 团队范围授权覆盖该团队内的项目任务；项目范围授权必须同时满足团队与项目成员关系。
pub fn can_reopen_task_with_scoped_permissions(
    is_system_admin: bool,
    is_active_team_member: bool,
    is_active_project_member: bool,
    is_project_task: bool,
    has_team_scope_permission: bool,
    has_project_scope_permission: bool,
) -> bool {
    is_system_admin
        || (is_active_team_member && has_team_scope_permission)
        || (is_project_task
            && is_active_team_member
            && is_active_project_member
            && has_project_scope_permission)
}

/// 状态变更授权结果。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StatusChangeGrant {
    /// 是否具有重新打开已完成或已取消任务的专门权限。
    pub can_reopen: bool,
    /// 代理执行该状态变更时对应的被代理管理者 ID。
    pub delegator_id: Option<i64>,
}

/// 任务状态变更请求。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StatusChangeRequest<'a> {
    /// 目标任务 ID。
    pub task_id: i64,
    /// 目标状态。
    pub target_status: TaskStatus,
    /// 客户端读取任务时的版本号。
    pub expected_version: i64,
    /// 退回或重新打开原因。
    pub reason: Option<&'a str>,
}

/// 任务进展提交请求。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProgressUpdateRequest<'a> {
    /// 目标任务 ID。
    pub task_id: i64,
    /// 客户端读取任务时的版本号。
    pub expected_version: i64,
    /// 更新后的进度百分比。
    pub progress: u8,
    /// 本次完成内容。
    pub content: &'a str,
    /// 当前阻塞原因。
    pub blocker: Option<&'a str>,
    /// 下一步计划。
    pub next_step: Option<&'a str>,
}

/// 仓储层错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskRepositoryError {
    /// 任务版本已被其他请求修改。
    Conflict,
    /// 数据库或持久化服务暂时不可用。
    Unavailable,
}

/// 授权层错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskPolicyError {
    /// 当前操作者没有执行该状态变更的权限。
    Denied,
    /// 授权数据暂时不可用，不能按允许处理。
    Unavailable,
}

/// 任务应用服务错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskApplicationError {
    /// 操作者 ID、任务 ID 或版本号无效。
    InvalidIdentifier,
    /// 任务不存在。
    NotFound,
    /// 已归档任务不能通过普通状态接口修改。
    Archived,
    /// 当前操作者无权执行该操作。
    Forbidden,
    /// 授权数据不可用，按失败关闭处理。
    AuthorizationUnavailable,
    /// 状态转换不符合领域状态机。
    InvalidTransition(TransitionError),
    /// 目标状态与当前进度不符合领域不变量。
    InvalidProgress(ProgressError),
    /// 版本号递增发生整数溢出。
    VersionOverflow,
    /// 进展内容为空。
    EmptyProgressContent,
    /// 任务已被其他请求修改。
    Conflict,
    /// 持久化服务暂时不可用。
    StorageUnavailable,
}

/// 任务状态变更授权端口。
///
/// 实现必须根据认证身份、RBAC 和任务资源范围进行服务端判断；
/// 不得信任请求体中的角色、team_id 或 can_reopen 标志。
#[allow(async_fn_in_trait)]
pub trait TaskPolicy {
    /// 检查操作者是否可以提交该任务的进展。
    async fn authorize_progress_update(
        &self,
        actor_id: i64,
        task: &Task,
    ) -> Result<Option<i64>, TaskPolicyError>;

    /// 检查操作者是否可以将任务变更为目标状态。
    async fn authorize_status_change(
        &self,
        actor_id: i64,
        task: &Task,
        target_status: TaskStatus,
    ) -> Result<StatusChangeGrant, TaskPolicyError>;
}

/// 任务持久化端口。
///
/// D1 实现必须在 commit_status_change 中使用单个 D1 Batch：
/// 带 expected_version 条件更新任务，并追加全部 TaskEvent；
/// 任一写入失败必须整体回滚。版本不匹配必须返回 Conflict。
#[allow(async_fn_in_trait)]
pub trait TaskRepository {
    /// 按 ID 读取任务；不存在时返回 None。
    async fn find_task(&self, task_id: i64) -> Result<Option<Task>, TaskRepositoryError>;

    /// 判断任务是否存在首次完成事件。
    async fn has_previous_completion(&self, task_id: i64) -> Result<bool, TaskRepositoryError>;

    /// 原子提交任务状态和对应事件。
    async fn commit_status_change(
        &mut self,
        expected_version: i64,
        updated_task: Task,
        events: Vec<TaskEventDraft>,
    ) -> Result<Task, TaskRepositoryError>;
}

/// 任务进展记录持久化端口。
///
/// 实现必须使用单个 D1 Batch 原子更新任务进度、追加进展记录和任务事件；
/// 版本不匹配时不得写入任何记录。
#[allow(async_fn_in_trait)]
pub trait TaskProgressRepository {
    /// 原子提交任务进度、进展记录和对应事件。
    async fn commit_progress_update(
        &mut self,
        expected_version: i64,
        updated_task: Task,
        update: TaskUpdateDraft,
        events: Vec<TaskEventDraft>,
    ) -> Result<Task, TaskRepositoryError>;
}

/// 编排任务授权、状态机校验、事件生成和原子持久化的应用服务。
pub struct TaskApplicationService<R, P> {
    repository: R,
    policy: P,
}

impl<R, P> TaskApplicationService<R, P>
where
    R: TaskRepository + TaskProgressRepository,
    P: TaskPolicy,
{
    /// 使用仓储和授权端口创建任务应用服务。
    pub fn new(repository: R, policy: P) -> Self {
        Self { repository, policy }
    }

    /// 提交任务进展，并原子更新任务当前进度与事件历史。
    ///
    /// 授权先于版本检查，避免未授权用户探测任务版本；进展内容、进度范围和
    /// Todo/Done 不变量校验通过后，仓储必须将三类写入放入同一事务批次。
    pub async fn update_progress(
        &mut self,
        actor_id: i64,
        request: ProgressUpdateRequest<'_>,
        now_ms: i64,
    ) -> Result<Task, TaskApplicationError> {
        if actor_id <= 0 || request.task_id <= 0 || request.expected_version <= 0 {
            return Err(TaskApplicationError::InvalidIdentifier);
        }
        if request.content.trim().is_empty() {
            return Err(TaskApplicationError::EmptyProgressContent);
        }

        let before = self
            .repository
            .find_task(request.task_id)
            .await
            .map_err(map_repository_error)?
            .ok_or(TaskApplicationError::NotFound)?;
        let delegator_id = self
            .policy
            .authorize_progress_update(actor_id, &before)
            .await
            .map_err(map_policy_error)?;
        if before.archived_at.is_some() {
            return Err(TaskApplicationError::Archived);
        }
        if before.version != request.expected_version {
            return Err(TaskApplicationError::Conflict);
        }

        validate_progress(before.status, i64::from(request.progress))
            .map_err(TaskApplicationError::InvalidProgress)?;
        let mut after = before.clone();
        after.progress = request.progress;
        after.updated_at = now_ms;
        after.version = before
            .version
            .checked_add(1)
            .ok_or(TaskApplicationError::VersionOverflow)?;

        let update = TaskUpdateDraft {
            task_id: before.id,
            author_id: actor_id,
            progress_before: before.progress,
            progress_after: after.progress,
            content: request.content.trim().to_owned(),
            blocker: request
                .blocker
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned),
            next_step: request
                .next_step
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned),
            created_at: now_ms,
        };
        let mut events = derive_task_events(&before, &after, actor_id, now_ms, false, None)
            .map_err(|_| TaskApplicationError::InvalidIdentifier)?;
        for event in &mut events {
            event.delegator_id = delegator_id;
        }

        self.repository
            .commit_progress_update(request.expected_version, after, update, events)
            .await
            .map_err(map_repository_error)
    }

    /// 执行带乐观锁的任务状态变更。
    ///
    /// 授权、状态机和进度校验全部通过后才生成事件；最终由仓储在单个事务批次中
    /// 提交任务与事件。并发请求若使用旧版本，必须返回 Conflict，不能覆盖新状态。
    pub async fn change_status(
        &mut self,
        actor_id: i64,
        request: StatusChangeRequest<'_>,
        now_ms: i64,
    ) -> Result<Task, TaskApplicationError> {
        if actor_id <= 0 || request.task_id <= 0 || request.expected_version <= 0 {
            return Err(TaskApplicationError::InvalidIdentifier);
        }

        let before = self
            .repository
            .find_task(request.task_id)
            .await
            .map_err(map_repository_error)?
            .ok_or(TaskApplicationError::NotFound)?;

        let grant = self
            .policy
            .authorize_status_change(actor_id, &before, request.target_status)
            .await
            .map_err(map_policy_error)?;

        if before.archived_at.is_some() {
            return Err(TaskApplicationError::Archived);
        }

        if before.version != request.expected_version {
            return Err(TaskApplicationError::Conflict);
        }

        validate_transition(
            before.status,
            request.target_status,
            before.requires_review,
            grant.can_reopen,
            request.reason,
        )
        .map_err(TaskApplicationError::InvalidTransition)?;

        let mut after = before.clone();
        after.status = request.target_status;

        // cancelled -> todo 必须同步清零进度，满足 Todo 的数据库与领域不变量。
        if request.target_status == TaskStatus::Todo {
            after.progress = 0;
        }

        validate_progress(after.status, i64::from(after.progress))
            .map_err(TaskApplicationError::InvalidProgress)?;

        if request.target_status == TaskStatus::InProgress && after.started_at.is_none() {
            after.started_at = Some(now_ms);
        }

        if request.target_status == TaskStatus::Done {
            after.completed_at = Some(now_ms);
        }

        after.updated_at = now_ms;
        after.version = before
            .version
            .checked_add(1)
            .ok_or(TaskApplicationError::VersionOverflow)?;

        let has_previous_completion = if request.target_status == TaskStatus::Done {
            self.repository
                .has_previous_completion(before.id)
                .await
                .map_err(map_repository_error)?
        } else {
            false
        };

        let mut events = derive_task_events(
            &before,
            &after,
            actor_id,
            now_ms,
            has_previous_completion,
            request.reason,
        )
        .map_err(|_| TaskApplicationError::InvalidIdentifier)?;
        for event in &mut events {
            event.delegator_id = grant.delegator_id;
        }

        self.repository
            .commit_status_change(request.expected_version, after, events)
            .await
            .map_err(map_repository_error)
    }
}

fn map_repository_error(error: TaskRepositoryError) -> TaskApplicationError {
    match error {
        TaskRepositoryError::Conflict => TaskApplicationError::Conflict,
        TaskRepositoryError::Unavailable => TaskApplicationError::StorageUnavailable,
    }
}

fn map_policy_error(error: TaskPolicyError) -> TaskApplicationError {
    match error {
        TaskPolicyError::Denied => TaskApplicationError::Forbidden,
        TaskPolicyError::Unavailable => TaskApplicationError::AuthorizationUnavailable,
    }
}

#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::task::{Context, Poll, Waker};

    use super::{
        StatusChangeGrant, StatusChangeRequest, TaskApplicationError, TaskApplicationService,
        TaskPolicy, TaskPolicyError, TaskProgressRepository, TaskRepository, TaskRepositoryError,
        can_reopen_task_with_scoped_permissions,
    };
    use teamwork_task_domain::{
        Task, TaskEventDraft, TaskEventType, TaskPriority, TaskSource, TaskStatus, TaskUpdateDraft,
        TransitionError,
    };

    #[derive(Clone)]
    struct FakePolicy {
        grant: Result<StatusChangeGrant, TaskPolicyError>,
    }

    impl TaskPolicy for FakePolicy {
        async fn authorize_progress_update(
            &self,
            _actor_id: i64,
            _task: &Task,
        ) -> Result<Option<i64>, TaskPolicyError> {
            self.grant.map(|grant| grant.delegator_id)
        }

        async fn authorize_status_change(
            &self,
            _actor_id: i64,
            _task: &Task,
            _target_status: TaskStatus,
        ) -> Result<StatusChangeGrant, TaskPolicyError> {
            self.grant
        }
    }

    struct FakeRepository {
        task: Option<Task>,
        previous_completion: bool,
        commit_error: Option<TaskRepositoryError>,
        committed: Option<(i64, Task, Vec<TaskEventDraft>)>,
        progress_committed: Option<(i64, Task, TaskUpdateDraft, Vec<TaskEventDraft>)>,
    }

    impl TaskRepository for FakeRepository {
        async fn find_task(&self, task_id: i64) -> Result<Option<Task>, TaskRepositoryError> {
            Ok(self
                .task
                .as_ref()
                .filter(|task| task.id == task_id)
                .cloned())
        }

        async fn has_previous_completion(
            &self,
            _task_id: i64,
        ) -> Result<bool, TaskRepositoryError> {
            Ok(self.previous_completion)
        }

        async fn commit_status_change(
            &mut self,
            expected_version: i64,
            updated_task: Task,
            events: Vec<TaskEventDraft>,
        ) -> Result<Task, TaskRepositoryError> {
            if let Some(error) = self.commit_error {
                return Err(error);
            }
            self.committed = Some((expected_version, updated_task.clone(), events));
            Ok(updated_task)
        }
    }

    impl TaskProgressRepository for FakeRepository {
        async fn commit_progress_update(
            &mut self,
            _expected_version: i64,
            updated_task: Task,
            update: TaskUpdateDraft,
            events: Vec<TaskEventDraft>,
        ) -> Result<Task, TaskRepositoryError> {
            if let Some(error) = self.commit_error {
                return Err(error);
            }
            self.progress_committed =
                Some((_expected_version, updated_task.clone(), update, events));
            Ok(updated_task)
        }
    }

    fn task(status: TaskStatus, progress: u8) -> Task {
        Task {
            id: 7,
            task_no: "TW-0007".to_owned(),
            title: "验证状态变更".to_owned(),
            description: None,
            team_id: 10,
            project_id: Some(20),
            creator_id: 1,
            assignee_id: 2,
            source: TaskSource::ManagerAssigned,
            status,
            priority: TaskPriority::Normal,
            progress,
            start_date: None,
            due_date: None,
            original_due_date: None,
            estimate_minutes: None,
            requires_review: false,
            started_at: Some(100),
            completed_at: None,
            version: 3,
            created_at: 100,
            updated_at: 100,
            archived_at: None,
        }
    }

    fn service(
        task: Task,
        grant: Result<StatusChangeGrant, TaskPolicyError>,
    ) -> TaskApplicationService<FakeRepository, FakePolicy> {
        TaskApplicationService::new(
            FakeRepository {
                task: Some(task),
                previous_completion: false,
                commit_error: None,
                committed: None,
                progress_committed: None,
            },
            FakePolicy { grant },
        )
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

    fn run_change_status(
        service: &mut TaskApplicationService<FakeRepository, FakePolicy>,
        actor_id: i64,
        request: StatusChangeRequest<'_>,
        now_ms: i64,
    ) -> Result<Task, TaskApplicationError> {
        block_on(service.change_status(actor_id, request, now_ms))
    }

    fn request(target_status: TaskStatus, reason: Option<&str>) -> StatusChangeRequest<'_> {
        StatusChangeRequest {
            task_id: 7,
            target_status,
            expected_version: 3,
            reason,
        }
    }

    #[test]
    fn delegated_task_updates_keep_the_delegator_in_the_event() {
        let mut progress_service = service(
            task(TaskStatus::InProgress, 30),
            Ok(StatusChangeGrant {
                can_reopen: false,
                delegator_id: Some(9),
            }),
        );
        block_on(progress_service.update_progress(
            7,
            super::ProgressUpdateRequest {
                task_id: 7,
                expected_version: 3,
                progress: 40,
                content: "代理更新进度",
                blocker: None,
                next_step: None,
            },
            600,
        ))
        .unwrap();
        let progress_events = &progress_service
            .repository
            .progress_committed
            .as_ref()
            .unwrap()
            .3;
        assert!(
            progress_events
                .iter()
                .all(|event| event.delegator_id == Some(9))
        );

        let mut status_service = service(
            task(TaskStatus::InProgress, 30),
            Ok(StatusChangeGrant {
                can_reopen: false,
                delegator_id: Some(9),
            }),
        );
        run_change_status(
            &mut status_service,
            7,
            request(TaskStatus::Blocked, Some("代理阻塞")),
            700,
        )
        .unwrap();
        let status_events = &status_service.repository.committed.as_ref().unwrap().2;
        assert!(
            status_events
                .iter()
                .all(|event| event.delegator_id == Some(9))
        );
    }

    #[test]
    fn progress_update_validates_authorization_content_and_domain_invariants() {
        let mut progress_service = service(
            task(TaskStatus::InProgress, 30),
            Ok(StatusChangeGrant {
                can_reopen: false,
                delegator_id: None,
            }),
        );
        let updated = block_on(progress_service.update_progress(
            1,
            super::ProgressUpdateRequest {
                task_id: 7,
                expected_version: 3,
                progress: 60,
                content: " 已完成接口联调 ",
                blocker: Some("  等待测试环境  "),
                next_step: Some("补充回归测试"),
            },
            600,
        ))
        .expect("合法进展应提交");
        assert_eq!(updated.progress, 60);
        assert_eq!(updated.version, 4);
        let committed = progress_service
            .repository
            .progress_committed
            .as_ref()
            .unwrap();
        assert_eq!(committed.0, 3);
        assert_eq!(committed.1.progress, 60);
        assert_eq!(committed.2.content, "已完成接口联调");
        assert_eq!(committed.2.blocker.as_deref(), Some("等待测试环境"));
        assert_eq!(committed.2.next_step.as_deref(), Some("补充回归测试"));
        assert_eq!(committed.3.len(), 1);
        assert_eq!(committed.3[0].event_type, TaskEventType::ProgressUpdated,);

        let mut empty = service(
            task(TaskStatus::InProgress, 30),
            Ok(StatusChangeGrant {
                can_reopen: false,
                delegator_id: None,
            }),
        );
        assert_eq!(
            block_on(empty.update_progress(
                1,
                super::ProgressUpdateRequest {
                    task_id: 7,
                    expected_version: 3,
                    progress: 40,
                    content: "  ",
                    blocker: None,
                    next_step: None,
                },
                600,
            )),
            Err(TaskApplicationError::EmptyProgressContent),
        );

        let mut todo = service(
            task(TaskStatus::Todo, 0),
            Ok(StatusChangeGrant {
                can_reopen: false,
                delegator_id: None,
            }),
        );
        assert_eq!(
            block_on(todo.update_progress(
                1,
                super::ProgressUpdateRequest {
                    task_id: 7,
                    expected_version: 3,
                    progress: 10,
                    content: "开始处理",
                    blocker: None,
                    next_step: None,
                },
                600,
            )),
            Err(TaskApplicationError::InvalidProgress(
                teamwork_task_domain::ProgressError::TodoMustBeZero
            )),
        );
    }

    #[test]
    fn status_change_commits_task_and_events_with_expected_version() {
        let mut service = service(
            task(TaskStatus::InProgress, 30),
            Ok(StatusChangeGrant {
                can_reopen: false,
                delegator_id: None,
            }),
        );

        let updated = run_change_status(&mut service, 1, request(TaskStatus::Blocked, None), 500)
            .expect("合法状态变更应成功");

        assert_eq!(updated.status, TaskStatus::Blocked);
        assert_eq!(updated.version, 4);
        assert_eq!(updated.updated_at, 500);

        let committed = service.repository.committed.as_ref().expect("应提交事务");
        assert_eq!(committed.0, 3);
        assert_eq!(committed.1.status, TaskStatus::Blocked);
        assert_eq!(
            committed
                .2
                .iter()
                .map(|event| event.event_type)
                .collect::<Vec<_>>(),
            vec![TaskEventType::StatusChanged, TaskEventType::Blocked]
        );
    }

    #[test]
    fn blocked_to_cancelled_records_unblock_before_cancelled_event() {
        let mut service = service(
            task(TaskStatus::Blocked, 30),
            Ok(StatusChangeGrant {
                can_reopen: false,
                delegator_id: None,
            }),
        );

        run_change_status(&mut service, 1, request(TaskStatus::Cancelled, None), 500)
            .expect("阻塞任务可以取消");

        let events = &service.repository.committed.as_ref().unwrap().2;
        assert_eq!(
            events
                .iter()
                .map(|event| event.event_type)
                .collect::<Vec<_>>(),
            vec![
                TaskEventType::StatusChanged,
                TaskEventType::Unblocked,
                TaskEventType::Cancelled,
            ]
        );
    }

    #[test]
    fn done_requires_full_progress_before_commit() {
        let mut service = service(
            task(TaskStatus::InProgress, 80),
            Ok(StatusChangeGrant {
                can_reopen: false,
                delegator_id: None,
            }),
        );

        assert_eq!(
            run_change_status(&mut service, 1, request(TaskStatus::Done, None), 500),
            Err(TaskApplicationError::InvalidProgress(
                teamwork_task_domain::ProgressError::DoneMustBeComplete
            ))
        );
        assert!(service.repository.committed.is_none());
    }

    #[test]
    fn reopen_requires_authorization_and_reason() {
        let mut denied = service(
            task(TaskStatus::Done, 100),
            Ok(StatusChangeGrant {
                can_reopen: false,
                delegator_id: None,
            }),
        );
        assert_eq!(
            run_change_status(
                &mut denied,
                1,
                request(TaskStatus::InProgress, Some("重新安排")),
                500,
            ),
            Err(TaskApplicationError::InvalidTransition(
                TransitionError::ReopenForbidden
            ))
        );
        assert!(denied.repository.committed.is_none());

        let mut missing_reason = service(
            task(TaskStatus::Done, 100),
            Ok(StatusChangeGrant {
                can_reopen: true,
                delegator_id: None,
            }),
        );
        assert_eq!(
            run_change_status(
                &mut missing_reason,
                1,
                request(TaskStatus::InProgress, None),
                500,
            ),
            Err(TaskApplicationError::InvalidTransition(
                TransitionError::ReasonRequired
            ))
        );
        assert!(missing_reason.repository.committed.is_none());
    }

    #[test]
    fn team_scope_reopen_permission_covers_project_tasks_in_the_same_team() {
        assert!(can_reopen_task_with_scoped_permissions(
            false, true, false, true, true, false
        ));
    }

    #[test]
    fn project_scope_reopen_requires_active_team_and_project_membership() {
        assert!(can_reopen_task_with_scoped_permissions(
            false, true, true, true, false, true
        ));
        assert!(!can_reopen_task_with_scoped_permissions(
            false, true, false, true, false, true
        ));
        assert!(!can_reopen_task_with_scoped_permissions(
            false, false, true, true, false, true
        ));
    }

    #[test]
    fn team_scope_reopen_permission_cannot_cross_team_membership() {
        assert!(!can_reopen_task_with_scoped_permissions(
            false, false, true, true, true, false
        ));
    }

    #[test]
    fn system_admin_can_reopen_without_resource_membership() {
        assert!(can_reopen_task_with_scoped_permissions(
            true, false, false, true, false, false
        ));
    }

    #[test]
    fn cancelled_reopen_resets_progress_and_records_progress_event() {
        let mut cancelled = task(TaskStatus::Cancelled, 65);
        cancelled.requires_review = true;
        let mut service = service(
            cancelled,
            Ok(StatusChangeGrant {
                can_reopen: true,
                delegator_id: None,
            }),
        );

        let updated = run_change_status(
            &mut service,
            1,
            request(TaskStatus::Todo, Some("重新排期")),
            500,
        )
        .expect("有权限和原因时可以重新打开已取消任务");

        assert_eq!(updated.status, TaskStatus::Todo);
        assert_eq!(updated.progress, 0);
        let events = &service.repository.committed.as_ref().unwrap().2;
        assert!(
            events
                .iter()
                .any(|event| event.event_type == TaskEventType::Reopened)
        );
        assert!(
            events
                .iter()
                .any(|event| event.event_type == TaskEventType::ProgressUpdated)
        );
    }

    #[test]
    fn denied_actor_cannot_probe_task_version() {
        let mut service = service(
            task(TaskStatus::InProgress, 30),
            Err(TaskPolicyError::Denied),
        );
        let mut stale_request = request(TaskStatus::Blocked, None);
        stale_request.expected_version = 1;

        assert_eq!(
            run_change_status(&mut service, 99, stale_request, 500),
            Err(TaskApplicationError::Forbidden)
        );
        assert!(service.repository.committed.is_none());
    }

    #[test]
    fn authorization_unavailable_fails_closed_without_writes() {
        let mut service = service(
            task(TaskStatus::InProgress, 30),
            Err(TaskPolicyError::Unavailable),
        );

        assert_eq!(
            run_change_status(&mut service, 1, request(TaskStatus::Blocked, None), 500),
            Err(TaskApplicationError::AuthorizationUnavailable)
        );
        assert!(service.repository.committed.is_none());
    }

    #[test]
    fn version_overflow_is_rejected_before_persistence() {
        let mut task = task(TaskStatus::InProgress, 30);
        task.version = i64::MAX;
        let mut service = TaskApplicationService::new(
            FakeRepository {
                task: Some(task),
                previous_completion: false,
                commit_error: None,
                committed: None,
                progress_committed: None,
            },
            FakePolicy {
                grant: Ok(StatusChangeGrant {
                    can_reopen: false,
                    delegator_id: None,
                }),
            },
        );

        let mut request = request(TaskStatus::Blocked, None);
        request.expected_version = i64::MAX;
        assert_eq!(
            run_change_status(&mut service, 1, request, 500),
            Err(TaskApplicationError::VersionOverflow)
        );
        assert!(service.repository.committed.is_none());
    }

    #[test]
    fn missing_task_returns_not_found_without_persistence() {
        let mut service = TaskApplicationService::new(
            FakeRepository {
                task: None,
                previous_completion: false,
                commit_error: None,
                committed: None,
                progress_committed: None,
            },
            FakePolicy {
                grant: Ok(StatusChangeGrant {
                    can_reopen: false,
                    delegator_id: None,
                }),
            },
        );

        assert_eq!(
            run_change_status(&mut service, 1, request(TaskStatus::Blocked, None), 500),
            Err(TaskApplicationError::NotFound)
        );
        assert!(service.repository.committed.is_none());
    }

    #[test]
    fn optimistic_lock_conflict_is_returned_without_success() {
        let mut service = service(
            task(TaskStatus::InProgress, 30),
            Ok(StatusChangeGrant {
                can_reopen: false,
                delegator_id: None,
            }),
        );
        service.repository.commit_error = Some(TaskRepositoryError::Conflict);

        assert_eq!(
            run_change_status(&mut service, 1, request(TaskStatus::Blocked, None), 500),
            Err(TaskApplicationError::Conflict)
        );
        assert!(service.repository.committed.is_none());
    }

    #[test]
    fn stale_version_is_rejected_before_authorization_or_commit() {
        let mut service = service(
            task(TaskStatus::InProgress, 30),
            Ok(StatusChangeGrant {
                can_reopen: false,
                delegator_id: None,
            }),
        );
        let mut stale_request = request(TaskStatus::Blocked, None);
        stale_request.expected_version = 2;

        assert_eq!(
            run_change_status(&mut service, 1, stale_request, 500),
            Err(TaskApplicationError::Conflict)
        );
        assert!(service.repository.committed.is_none());
    }

    #[test]
    fn archived_task_cannot_be_changed() {
        let mut archived = task(TaskStatus::InProgress, 30);
        archived.archived_at = Some(200);
        let mut service = service(
            archived,
            Ok(StatusChangeGrant {
                can_reopen: false,
                delegator_id: None,
            }),
        );

        assert_eq!(
            run_change_status(&mut service, 1, request(TaskStatus::Blocked, None), 500),
            Err(TaskApplicationError::Archived)
        );
        assert!(service.repository.committed.is_none());
    }

    #[test]
    fn completed_again_is_derived_from_existing_completion_history() {
        let mut done_task = task(TaskStatus::InProgress, 100);
        done_task.requires_review = false;
        let mut service = TaskApplicationService::new(
            FakeRepository {
                task: Some(done_task),
                previous_completion: true,
                commit_error: None,
                committed: None,
                progress_committed: None,
            },
            FakePolicy {
                grant: Ok(StatusChangeGrant {
                    can_reopen: false,
                    delegator_id: None,
                }),
            },
        );

        run_change_status(&mut service, 1, request(TaskStatus::Done, None), 500)
            .expect("再次完成应成功");

        let events = &service.repository.committed.as_ref().unwrap().2;
        assert!(
            events
                .iter()
                .any(|event| { event.event_type == TaskEventType::CompletedAgain })
        );
    }
}
