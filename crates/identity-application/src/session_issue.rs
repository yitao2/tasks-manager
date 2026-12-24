//! Session 签发与持久化应用服务。
//!
//! 本模块只校验签发命令并编排原子仓储；Token 生成和 Cookie 由 Worker 运行时适配器负责。

/// 待创建的 Session 持久化命令。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SessionIssueCommand {
    /// 从已验证凭据对应的用户记录中取得的用户 ID。
    pub user_id: i64,
    /// 凭据验证时读取的用户认证版本。
    pub expected_auth_version: i64,
    /// Topcoat 生成的 32 字节 TokenHash；不得包含原始 Token。
    pub token_hash: [u8; 32],
    /// Session 创建时间，UTC Unix 毫秒。
    pub created_at: i64,
    /// Session 过期时间，UTC Unix 毫秒。
    pub expires_at: i64,
}

/// Session 签发仓储错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionIssueRepositoryError {
    /// 用户状态或 auth_version 已变化，或 TokenHash 发生唯一键冲突。
    Conflict,
    /// D1、Batch 或审计持久化不可用。
    Unavailable,
}

/// Session 签发原子持久化端口。
///
/// 实现必须在一个 D1 Batch 中插入 Session 与 `session.created` 审计；任一写入失败必须整体回滚。
#[allow(async_fn_in_trait)]
pub trait SessionIssueRepository {
    /// 原子创建 Session 记录并追加创建审计。
    async fn create_session_atomic(
        &mut self,
        command: SessionIssueCommand,
    ) -> Result<(), SessionIssueRepositoryError>;
}

/// Session 签发用例错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionIssueError {
    /// 用户 ID 或认证版本无效。
    InvalidIdentifier,
    /// Session 创建时间、过期时间或最大有效期配置无效。
    InvalidLifetime,
    /// 用户状态、认证版本或 TokenHash 唯一性发生冲突。
    Conflict,
    /// Session 或审计记录无法持久化。
    StorageUnavailable,
}

/// 校验 Session 生命周期并编排原子持久化的应用服务。
pub struct SessionIssueService<R> {
    repository: R,
    max_lifetime_ms: i64,
}

impl<R> SessionIssueService<R>
where
    R: SessionIssueRepository,
{
    /// 使用 Session 仓储和最大有效期（毫秒）构造服务。
    pub fn new(repository: R, max_lifetime_ms: i64) -> Result<Self, SessionIssueError> {
        if max_lifetime_ms <= 0 {
            return Err(SessionIssueError::InvalidLifetime);
        }
        Ok(Self {
            repository,
            max_lifetime_ms,
        })
    }

    /// 校验签发参数，并要求仓储原子写入 Session 与审计。
    pub async fn issue(&mut self, command: SessionIssueCommand) -> Result<(), SessionIssueError> {
        if command.user_id <= 0 || command.expected_auth_version < 0 || command.created_at < 0 {
            return Err(SessionIssueError::InvalidIdentifier);
        }

        let _lifetime_ms = command
            .expires_at
            .checked_sub(command.created_at)
            .filter(|lifetime| *lifetime > 0 && *lifetime <= self.max_lifetime_ms)
            .ok_or(SessionIssueError::InvalidLifetime)?;

        self.repository
            .create_session_atomic(command)
            .await
            .map_err(|error| match error {
                SessionIssueRepositoryError::Conflict => SessionIssueError::Conflict,
                SessionIssueRepositoryError::Unavailable => SessionIssueError::StorageUnavailable,
            })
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

    const MAX_LIFETIME_MS: i64 = 30_000;

    struct FakeRepository {
        calls: Cell<u32>,
        last_command: RefCell<Option<SessionIssueCommand>>,
        result: Result<(), SessionIssueRepositoryError>,
    }

    impl SessionIssueRepository for FakeRepository {
        async fn create_session_atomic(
            &mut self,
            command: SessionIssueCommand,
        ) -> Result<(), SessionIssueRepositoryError> {
            self.calls.set(self.calls.get() + 1);
            *self.last_command.borrow_mut() = Some(command);
            self.result
        }
    }

    fn command() -> SessionIssueCommand {
        SessionIssueCommand {
            user_id: 7,
            expected_auth_version: 2,
            token_hash: [9; 32],
            created_at: 1_000,
            expires_at: 2_000,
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

    fn service(
        result: Result<(), SessionIssueRepositoryError>,
    ) -> SessionIssueService<FakeRepository> {
        SessionIssueService::new(
            FakeRepository {
                calls: Cell::new(0),
                last_command: RefCell::new(None),
                result,
            },
            MAX_LIFETIME_MS,
        )
        .expect("positive Session lifetime is valid")
    }

    #[test]
    fn valid_command_is_persisted_atomically() {
        let expected = command();
        let mut service = service(Ok(()));
        assert_eq!(block_on(service.issue(expected)), Ok(()));
        assert_eq!(service.repository.calls.get(), 1);
        assert_eq!(*service.repository.last_command.borrow(), Some(expected));
    }

    #[test]
    fn invalid_identifiers_do_not_call_repository() {
        let mut service = service(Ok(()));
        let mut invalid_user = command();
        invalid_user.user_id = 0;
        assert_eq!(
            block_on(service.issue(invalid_user)),
            Err(SessionIssueError::InvalidIdentifier)
        );

        let mut invalid_version = command();
        invalid_version.expected_auth_version = -1;
        assert_eq!(
            block_on(service.issue(invalid_version)),
            Err(SessionIssueError::InvalidIdentifier)
        );
        assert_eq!(service.repository.calls.get(), 0);
    }

    #[test]
    fn invalid_or_excessive_lifetime_does_not_call_repository() {
        let mut service = service(Ok(()));
        let mut zero_lifetime = command();
        zero_lifetime.expires_at = zero_lifetime.created_at;
        assert_eq!(
            block_on(service.issue(zero_lifetime)),
            Err(SessionIssueError::InvalidLifetime)
        );

        let mut excessive_lifetime = command();
        excessive_lifetime.expires_at = excessive_lifetime.created_at + MAX_LIFETIME_MS + 1;
        assert_eq!(
            block_on(service.issue(excessive_lifetime)),
            Err(SessionIssueError::InvalidLifetime)
        );

        let mut overflow = command();
        overflow.expires_at = i64::MAX;
        overflow.created_at = 0;
        assert_eq!(
            block_on(service.issue(overflow)),
            Err(SessionIssueError::InvalidLifetime)
        );
        assert_eq!(service.repository.calls.get(), 0);
    }

    #[test]
    fn invalid_maximum_lifetime_is_rejected_at_construction() {
        let repository = FakeRepository {
            calls: Cell::new(0),
            last_command: RefCell::new(None),
            result: Ok(()),
        };
        assert!(matches!(
            SessionIssueService::new(repository, 0),
            Err(SessionIssueError::InvalidLifetime)
        ));
    }

    #[test]
    fn repository_conflict_and_unavailability_are_mapped() {
        let mut conflict = service(Err(SessionIssueRepositoryError::Conflict));
        assert_eq!(
            block_on(conflict.issue(command())),
            Err(SessionIssueError::Conflict)
        );

        let mut unavailable = service(Err(SessionIssueRepositoryError::Unavailable));
        assert_eq!(
            block_on(unavailable.issue(command())),
            Err(SessionIssueError::StorageUnavailable)
        );
    }
}
