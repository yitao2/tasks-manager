//! Session 撤销与生命周期应用服务。

/// Session 撤销仓储错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionRevocationRepositoryError {
    /// Session 数据暂时不可用。
    Unavailable,
}

/// Session 撤销持久化端口。
#[allow(async_fn_in_trait)]
pub trait SessionRevocationRepository {
    /// 撤销指定用户自己的单个会话；重复调用应返回 false，不得报错。
    async fn revoke_session(
        &self,
        user_id: i64,
        session_id: i64,
        now: i64,
    ) -> Result<bool, SessionRevocationRepositoryError>;

    /// 撤销指定用户所有尚未撤销且未过期的会话，返回受影响行数。
    async fn revoke_all_active_sessions(
        &self,
        actor_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<u64, SessionRevocationRepositoryError>;
}

/// Session 撤销用例错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionRevocationError {
    /// 用户、会话或时间标识无效。
    InvalidIdentifier,
    /// Session 持久化服务不可用。
    StorageUnavailable,
}

/// 编排当前会话登出和用户全部活跃会话撤销的应用服务。
pub struct SessionLifecycleService<R> {
    repository: R,
}

impl<R> SessionLifecycleService<R>
where
    R: SessionRevocationRepository,
{
    /// 使用 Session 撤销仓储构造服务。
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// 撤销当前已认证用户的指定 Session。
    ///
    /// user_id/session_id 必须来自服务端已验证的 AuthenticatedSession，
    /// 不得直接采用客户端请求体中的身份字段。
    pub async fn revoke_current(
        &self,
        user_id: i64,
        session_id: i64,
        now: i64,
    ) -> Result<bool, SessionRevocationError> {
        if user_id <= 0 || session_id <= 0 || now < 0 {
            return Err(SessionRevocationError::InvalidIdentifier);
        }
        self.repository
            .revoke_session(user_id, session_id, now)
            .await
            .map_err(|_| SessionRevocationError::StorageUnavailable)
    }

    /// 撤销指定用户所有尚未过期的活跃 Session。
    ///
    /// 用于管理操作批量撤销活跃会话。密码重置或账号禁用还必须由各自用例在同一事务中更新
    /// 用户 auth_version 与相关账号字段；不得只调用本方法替代完整的安全状态变更。
    pub async fn revoke_all_active(
        &self,
        actor_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<u64, SessionRevocationError> {
        if actor_id <= 0 || user_id <= 0 || now < 0 {
            return Err(SessionRevocationError::InvalidIdentifier);
        }
        self.repository
            .revoke_all_active_sessions(actor_id, user_id, now)
            .await
            .map_err(|_| SessionRevocationError::StorageUnavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::Cell,
        future::Future,
        task::{Context, Poll, Waker},
    };

    struct FakeRepository {
        revoke_one_result: bool,
        revoke_all_result: u64,
        unavailable: bool,
        calls: Cell<u32>,
    }

    impl SessionRevocationRepository for FakeRepository {
        async fn revoke_session(
            &self,
            _user_id: i64,
            _session_id: i64,
            _now: i64,
        ) -> Result<bool, SessionRevocationRepositoryError> {
            self.calls.set(self.calls.get() + 1);
            if self.unavailable {
                return Err(SessionRevocationRepositoryError::Unavailable);
            }
            Ok(self.revoke_one_result)
        }

        async fn revoke_all_active_sessions(
            &self,
            _actor_id: i64,
            _user_id: i64,
            _now: i64,
        ) -> Result<u64, SessionRevocationRepositoryError> {
            self.calls.set(self.calls.get() + 1);
            if self.unavailable {
                return Err(SessionRevocationRepositoryError::Unavailable);
            }
            Ok(self.revoke_all_result)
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
    fn current_session_revocation_is_idempotent() {
        let service = SessionLifecycleService::new(FakeRepository {
            revoke_one_result: false,
            revoke_all_result: 0,
            unavailable: false,
            calls: Cell::new(0),
        });
        assert_eq!(block_on(service.revoke_current(7, 11, 1_000)), Ok(false));
    }

    #[test]
    fn all_active_sessions_can_be_revoked() {
        let service = SessionLifecycleService::new(FakeRepository {
            revoke_one_result: false,
            revoke_all_result: 3,
            unavailable: false,
            calls: Cell::new(0),
        });
        assert_eq!(block_on(service.revoke_all_active(7, 7, 1_000)), Ok(3));
    }

    #[test]
    fn invalid_identifiers_do_not_call_repository() {
        let repository = FakeRepository {
            revoke_one_result: false,
            revoke_all_result: 0,
            unavailable: false,
            calls: Cell::new(0),
        };
        let service = SessionLifecycleService::new(repository);
        assert_eq!(
            block_on(service.revoke_current(0, 11, 1_000)),
            Err(SessionRevocationError::InvalidIdentifier)
        );
        assert_eq!(service.repository.calls.get(), 0);
    }

    #[test]
    fn storage_failure_fails_closed() {
        let service = SessionLifecycleService::new(FakeRepository {
            revoke_one_result: false,
            revoke_all_result: 0,
            unavailable: true,
            calls: Cell::new(0),
        });
        assert_eq!(
            block_on(service.revoke_current(7, 11, 1_000)),
            Err(SessionRevocationError::StorageUnavailable)
        );
    }
}
