//! 账号禁用与启用的应用服务和原子持久化端口。

use teamwork_identity_domain::{
    UserStatus,
    account_status::{
        AccountStatusAction, AccountStatusActor, AccountStatusChange, AccountStatusPolicyError,
        AccountStatusTarget, decide_account_status_change,
    },
};

/// 账号状态变更仓储错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountStatusRepositoryError {
    /// 操作者或目标账号状态已并发变化，条件更新未命中。
    Conflict,
    /// 目标账号不存在。
    NotFound,
    /// 账号、Session 或审计存储不可用。
    Unavailable,
}

/// 账号禁用/启用的服务端一致性快照。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountStatusContext {
    /// 从当前有效 Session 取得的操作者快照。
    pub actor: AccountStatusActor,
    /// 目标账号当前状态、认证版本及管理员角色。
    pub target: AccountStatusTarget,
}

/// 账号状态读取与原子变更持久化端口。
///
/// 实现必须在同一 D1 Batch 中条件更新 users.status/auth_version、撤销目标用户全部活跃
/// Session，并追加 account.disabled/account.enabled 审计记录。必须重新检查操作者仍为 active
/// system_admin 且持有全局 `user:disable:all`，目标旧 auth_version/status 仍匹配，并保护最后一个 active 系统管理员。
#[allow(async_fn_in_trait)]
pub trait AccountStatusRepository {
    /// 读取操作者、目标账号和 active 系统管理员数量的一致性快照。
    async fn load_context(
        &self,
        actor_id: i64,
        target_user_id: i64,
    ) -> Result<AccountStatusContext, AccountStatusRepositoryError>;

    /// 按领域决策原子变更账号状态、认证版本、Session 和审计。
    async fn change_status_atomic(
        &mut self,
        change: AccountStatusChange,
        now: i64,
    ) -> Result<(), AccountStatusRepositoryError>;
}

/// 账号状态变更结果。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountStatusChangeResult {
    /// 目标账号已经处于请求状态，不重复写入审计或撤销操作。
    Unchanged {
        /// 当前账号状态。
        status: UserStatus,
    },
    /// 账号状态已变更。
    Changed(AccountStatusChange),
}

/// 账号禁用/启用用例失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountStatusManagementError {
    /// 用户标识或时间无效。
    InvalidIdentifier,
    /// 仓储返回的操作者身份与当前 Session 不一致。
    InvalidActorContext,
    /// 账号状态规则拒绝请求。
    Forbidden(AccountStatusPolicyError),
    /// 目标账号不存在。
    TargetNotFound,
    /// 状态或认证版本已变化，需要重新读取后重试。
    Conflict,
    /// 账号、Session 或审计存储失败。
    StorageUnavailable,
}

/// 编排账号状态校验与原子持久化的应用服务。
pub struct AccountStatusManagementService<R> {
    repository: R,
}

impl<R> AccountStatusManagementService<R>
where
    R: AccountStatusRepository,
{
    /// 使用账号状态仓储构造应用服务。
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// 禁用或重新启用指定账号；actor_id 必须来自服务端已验证 Session。
    pub async fn change_status(
        &mut self,
        actor_id: i64,
        target_user_id: i64,
        action: AccountStatusAction,
        now: i64,
    ) -> Result<AccountStatusChangeResult, AccountStatusManagementError> {
        if actor_id <= 0 || target_user_id <= 0 || now < 0 {
            return Err(AccountStatusManagementError::InvalidIdentifier);
        }

        let context = self
            .repository
            .load_context(actor_id, target_user_id)
            .await
            .map_err(map_repository_error)?;
        if context.actor.user_id != actor_id {
            return Err(AccountStatusManagementError::InvalidActorContext);
        }

        let Some(change) = decide_account_status_change(context.actor, context.target, action)
            .map_err(AccountStatusManagementError::Forbidden)?
        else {
            return Ok(AccountStatusChangeResult::Unchanged {
                status: context.target.status,
            });
        };

        self.repository
            .change_status_atomic(change, now)
            .await
            .map_err(map_repository_error)?;

        Ok(AccountStatusChangeResult::Changed(change))
    }
}

fn map_repository_error(error: AccountStatusRepositoryError) -> AccountStatusManagementError {
    match error {
        AccountStatusRepositoryError::Conflict => AccountStatusManagementError::Conflict,
        AccountStatusRepositoryError::NotFound => AccountStatusManagementError::TargetNotFound,
        AccountStatusRepositoryError::Unavailable => {
            AccountStatusManagementError::StorageUnavailable
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        future::Future,
        task::{Context, Poll, Waker},
    };

    struct FakeRepository {
        context: AccountStatusContext,
        saved: RefCell<Option<AccountStatusChange>>,
        load_calls: Cell<u32>,
        save_calls: Cell<u32>,
        load_error: Option<AccountStatusRepositoryError>,
        save_error: Option<AccountStatusRepositoryError>,
    }

    impl AccountStatusRepository for FakeRepository {
        async fn load_context(
            &self,
            _actor_id: i64,
            _target_user_id: i64,
        ) -> Result<AccountStatusContext, AccountStatusRepositoryError> {
            self.load_calls.set(self.load_calls.get() + 1);
            if let Some(error) = self.load_error {
                return Err(error);
            }
            Ok(self.context)
        }

        async fn change_status_atomic(
            &mut self,
            change: AccountStatusChange,
            _now: i64,
        ) -> Result<(), AccountStatusRepositoryError> {
            self.save_calls.set(self.save_calls.get() + 1);
            if let Some(error) = self.save_error {
                return Err(error);
            }
            *self.saved.borrow_mut() = Some(change);
            Ok(())
        }
    }

    fn context() -> AccountStatusContext {
        AccountStatusContext {
            actor: AccountStatusActor {
                user_id: 1,
                status: UserStatus::Active,
                is_system_admin: true,
            },
            target: AccountStatusTarget {
                user_id: 7,
                status: UserStatus::Active,
                auth_version: 4,
                is_system_admin: false,
                force_password_reset: false,
                active_system_admin_count: 2,
            },
        }
    }

    fn repository() -> FakeRepository {
        FakeRepository {
            context: context(),
            saved: RefCell::new(None),
            load_calls: Cell::new(0),
            save_calls: Cell::new(0),
            load_error: None,
            save_error: None,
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

    #[test]
    fn disable_uses_atomic_repository_and_returns_change_receipt() {
        let mut service = AccountStatusManagementService::new(repository());
        let result =
            block_on(service.change_status(1, 7, AccountStatusAction::Disable, 10_000)).unwrap();

        let AccountStatusChangeResult::Changed(change) = result else {
            panic!("应返回账号状态变更回执");
        };
        assert_eq!(change.new_status, UserStatus::Disabled);
        assert_eq!(change.new_auth_version, 5);
        assert_eq!(service.repository.save_calls.get(), 1);
        assert_eq!(*service.repository.saved.borrow(), Some(change));
    }

    #[test]
    fn repeated_disable_is_idempotent_and_does_not_write_again() {
        let mut data = context();
        data.target.status = UserStatus::Disabled;
        let mut repo = repository();
        repo.context = data;
        let mut service = AccountStatusManagementService::new(repo);

        assert_eq!(
            block_on(service.change_status(1, 7, AccountStatusAction::Disable, 10_000)),
            Ok(AccountStatusChangeResult::Unchanged {
                status: UserStatus::Disabled
            })
        );
        assert_eq!(service.repository.save_calls.get(), 0);
    }

    #[test]
    fn wrong_actor_identity_fails_closed() {
        let mut repo = repository();
        repo.context.actor.user_id = 9;
        let mut service = AccountStatusManagementService::new(repo);
        assert_eq!(
            block_on(service.change_status(1, 7, AccountStatusAction::Disable, 10_000)),
            Err(AccountStatusManagementError::InvalidActorContext)
        );
        assert_eq!(service.repository.save_calls.get(), 0);
    }

    #[test]
    fn invalid_request_does_not_read_or_write_repository() {
        let mut service = AccountStatusManagementService::new(repository());
        assert_eq!(
            block_on(service.change_status(0, 7, AccountStatusAction::Disable, 10_000)),
            Err(AccountStatusManagementError::InvalidIdentifier)
        );
        assert_eq!(service.repository.load_calls.get(), 0);
        assert_eq!(service.repository.save_calls.get(), 0);
    }

    #[test]
    fn storage_conflict_is_reported_without_claiming_success() {
        let mut repo = repository();
        repo.save_error = Some(AccountStatusRepositoryError::Conflict);
        let mut service = AccountStatusManagementService::new(repo);
        assert_eq!(
            block_on(service.change_status(1, 7, AccountStatusAction::Disable, 10_000)),
            Err(AccountStatusManagementError::Conflict)
        );
        assert_eq!(service.repository.save_calls.get(), 1);
    }
}
