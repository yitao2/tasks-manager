//! 管理员重置账号密码的应用服务。

use crate::account_creation::{CredentialIssueError, InitialCredentialIssuer};
use teamwork_identity_domain::UserStatus;

/// 管理员重置密码前读取的目标账号快照。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PasswordResetTarget {
    /// 目标用户 ID。
    pub user_id: i64,
    /// 目标账号当前生命周期状态。
    pub status: UserStatus,
    /// 目标账号当前认证版本。
    pub auth_version: i64,
}

/// 重置密码操作所需的服务端授权上下文。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PasswordResetContext {
    /// 操作者是否持有全局账号密码重置权限。
    pub actor_allowed: bool,
    /// 目标账号；不存在时为空。
    pub target: Option<PasswordResetTarget>,
}

/// 重置密码上下文读取错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PasswordResetContextError {
    /// D1 授权或账号读取不可用。
    Unavailable,
}

/// 重置密码持久化错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PasswordResetRepositoryError {
    /// 目标账号状态、认证版本或操作者权限在读取后发生变化。
    Conflict,
    /// 密码、审计或 Session 撤销事务不可用。
    Unavailable,
}

/// 重置密码上下文和原子持久化端口。
#[allow(async_fn_in_trait)]
pub trait PasswordResetRepository {
    /// 在同一读取中检查系统管理员权限并读取目标账号状态。
    async fn load_context(
        &self,
        actor_id: i64,
        target_user_id: i64,
    ) -> Result<PasswordResetContext, PasswordResetContextError>;

    /// 原子重置密码、递增认证版本、写审计并撤销旧 Session。
    async fn commit_password_reset_atomic(
        &mut self,
        actor_id: i64,
        target_user_id: i64,
        expected_auth_version: i64,
        password_hash: &str,
        now_ms: i64,
    ) -> Result<(), PasswordResetRepositoryError>;
}

/// 密码重置成功结果；初始密码只允许在本次响应中展示一次。
pub struct PasswordResetResult {
    /// 被重置密码的用户 ID。
    pub user_id: i64,
    /// 一次性初始密码。
    pub initial_password: String,
}

/// 密码重置用例错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PasswordResetError {
    /// 操作者、目标用户或时间标识无效。
    InvalidRequest,
    /// 操作者没有全局密码重置权限。
    Forbidden,
    /// 目标用户不存在。
    TargetNotFound,
    /// 已归档账号不能重置密码。
    ArchivedAccount,
    /// 初始密码生成或哈希服务不可用。
    CredentialUnavailable,
    /// 操作者权限、目标状态或认证版本发生并发变化。
    Conflict,
    /// 账号、凭据、审计或 Session 数据暂时不可用。
    StorageUnavailable,
}

/// 编排管理员授权、一次性凭据签发和原子密码重置的应用服务。
pub struct PasswordResetService<R, C> {
    repository: R,
    credential_issuer: C,
}

impl<R, C> PasswordResetService<R, C>
where
    R: PasswordResetRepository,
    C: InitialCredentialIssuer,
{
    /// 使用密码重置仓储和初始凭据签发端口构造服务。
    pub fn new(repository: R, credential_issuer: C) -> Self {
        Self {
            repository,
            credential_issuer,
        }
    }

    /// 为有全局重置权限的系统管理员重置目标账号密码。
    pub async fn reset_password(
        &mut self,
        actor_id: i64,
        target_user_id: i64,
        now_ms: i64,
    ) -> Result<PasswordResetResult, PasswordResetError> {
        if actor_id <= 0 || target_user_id <= 0 || now_ms < 0 {
            return Err(PasswordResetError::InvalidRequest);
        }

        let context = self
            .repository
            .load_context(actor_id, target_user_id)
            .await
            .map_err(|_| PasswordResetError::StorageUnavailable)?;

        // 先检查操作者权限，再处理目标状态，避免向无权操作者泄露账号是否存在。
        if !context.actor_allowed {
            return Err(PasswordResetError::Forbidden);
        }
        let target = context.target.ok_or(PasswordResetError::TargetNotFound)?;
        if target.user_id != target_user_id || target.auth_version < 0 {
            return Err(PasswordResetError::StorageUnavailable);
        }
        if target.status == UserStatus::Archived {
            return Err(PasswordResetError::ArchivedAccount);
        }
        if !matches!(
            target.status,
            UserStatus::Pending | UserStatus::Active | UserStatus::Disabled
        ) {
            return Err(PasswordResetError::StorageUnavailable);
        }

        let credential = self
            .credential_issuer
            .issue()
            .await
            .map_err(|error| match error {
                CredentialIssueError::Unavailable => PasswordResetError::CredentialUnavailable,
            })?;

        self.repository
            .commit_password_reset_atomic(
                actor_id,
                target_user_id,
                target.auth_version,
                &credential.password_hash,
                now_ms,
            )
            .await
            .map_err(|error| match error {
                PasswordResetRepositoryError::Conflict => PasswordResetError::Conflict,
                PasswordResetRepositoryError::Unavailable => PasswordResetError::StorageUnavailable,
            })?;

        Ok(PasswordResetResult {
            user_id: target_user_id,
            initial_password: credential.initial_password,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account_creation::InitialCredential;
    use std::{
        cell::{Cell, RefCell},
        future::Future,
        task::{Context, Poll, Waker},
    };

    struct FakeRepository {
        context: PasswordResetContext,
        result: Result<(), PasswordResetRepositoryError>,
        context_calls: Cell<u32>,
        commit_calls: Cell<u32>,
        last_actor: Cell<i64>,
        last_target: Cell<i64>,
        last_version: Cell<i64>,
        last_hash: RefCell<Option<String>>,
    }

    impl PasswordResetRepository for FakeRepository {
        async fn load_context(
            &self,
            _actor_id: i64,
            _target_user_id: i64,
        ) -> Result<PasswordResetContext, PasswordResetContextError> {
            self.context_calls.set(self.context_calls.get() + 1);
            Ok(self.context)
        }

        async fn commit_password_reset_atomic(
            &mut self,
            actor_id: i64,
            target_user_id: i64,
            expected_auth_version: i64,
            password_hash: &str,
            _now_ms: i64,
        ) -> Result<(), PasswordResetRepositoryError> {
            self.commit_calls.set(self.commit_calls.get() + 1);
            self.last_actor.set(actor_id);
            self.last_target.set(target_user_id);
            self.last_version.set(expected_auth_version);
            *self.last_hash.borrow_mut() = Some(password_hash.to_owned());
            self.result
        }
    }

    struct FakeCredentialIssuer {
        called: Cell<u32>,
        fail: bool,
    }

    impl InitialCredentialIssuer for FakeCredentialIssuer {
        async fn issue(&self) -> Result<InitialCredential, CredentialIssueError> {
            self.called.set(self.called.get() + 1);
            if self.fail {
                return Err(CredentialIssueError::Unavailable);
            }
            Ok(InitialCredential {
                initial_password: "one-time-reset-password".to_owned(),
                password_hash: "versioned-test-hash".to_owned(),
            })
        }
    }

    fn context(status: UserStatus, actor_allowed: bool) -> PasswordResetContext {
        PasswordResetContext {
            actor_allowed,
            target: Some(PasswordResetTarget {
                user_id: 42,
                status,
                auth_version: 7,
            }),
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

    fn repository(status: UserStatus, allowed: bool) -> FakeRepository {
        FakeRepository {
            context: context(status, allowed),
            result: Ok(()),
            context_calls: Cell::new(0),
            commit_calls: Cell::new(0),
            last_actor: Cell::new(0),
            last_target: Cell::new(0),
            last_version: Cell::new(0),
            last_hash: RefCell::new(None),
        }
    }

    #[test]
    fn admin_reset_uses_atomic_repository_and_returns_password_once() {
        let mut service = PasswordResetService::new(
            repository(UserStatus::Disabled, true),
            FakeCredentialIssuer {
                called: Cell::new(0),
                fail: false,
            },
        );
        let result =
            block_on(service.reset_password(9, 42, 2_000)).expect("有权管理员应能重置非归档账号");
        assert_eq!(result.user_id, 42);
        assert_eq!(result.initial_password, "one-time-reset-password");
        assert_eq!(service.repository.context_calls.get(), 1);
        assert_eq!(service.repository.commit_calls.get(), 1);
        assert_eq!(service.repository.last_actor.get(), 9);
        assert_eq!(service.repository.last_target.get(), 42);
        assert_eq!(service.repository.last_version.get(), 7);
        assert_eq!(
            service.repository.last_hash.borrow().as_deref(),
            Some("versioned-test-hash")
        );
        assert_eq!(service.credential_issuer.called.get(), 1);
    }

    #[test]
    fn unauthorized_actor_is_rejected_before_credential_generation() {
        let mut service = PasswordResetService::new(
            repository(UserStatus::Active, false),
            FakeCredentialIssuer {
                called: Cell::new(0),
                fail: false,
            },
        );
        assert!(matches!(
            block_on(service.reset_password(9, 42, 2_000)),
            Err(PasswordResetError::Forbidden)
        ));
        assert_eq!(service.credential_issuer.called.get(), 0);
        assert_eq!(service.repository.commit_calls.get(), 0);
    }

    #[test]
    fn archived_accounts_are_not_reset_and_do_not_generate_credentials() {
        let mut service = PasswordResetService::new(
            repository(UserStatus::Archived, true),
            FakeCredentialIssuer {
                called: Cell::new(0),
                fail: false,
            },
        );
        assert!(matches!(
            block_on(service.reset_password(9, 42, 2_000)),
            Err(PasswordResetError::ArchivedAccount)
        ));
        assert_eq!(service.credential_issuer.called.get(), 0);
        assert_eq!(service.repository.commit_calls.get(), 0);
    }

    #[test]
    fn concurrent_reset_conflict_does_not_return_generated_password() {
        let mut repo = repository(UserStatus::Active, true);
        repo.result = Err(PasswordResetRepositoryError::Conflict);
        let mut service = PasswordResetService::new(
            repo,
            FakeCredentialIssuer {
                called: Cell::new(0),
                fail: false,
            },
        );
        assert!(matches!(
            block_on(service.reset_password(9, 42, 2_000)),
            Err(PasswordResetError::Conflict)
        ));
        assert_eq!(service.credential_issuer.called.get(), 1);
    }
}
