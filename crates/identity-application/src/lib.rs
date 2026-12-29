//! TeamWork 身份认证应用服务。
//!
//! 本 crate 编排 Session 持久化读取和身份有效性校验；不实现密码 KDF 或平台 Cookie。

use teamwork_identity_domain::{SessionPurpose, SessionRecord, UserAuthState, validate_session};

/// 账号终态归档的应用服务。
pub mod account_archive;
/// 账号创建应用用例与凭据签发端口。
pub mod account_creation;
/// 账号禁用与启用的应用服务。
pub mod account_status_management;
/// 首个系统管理员的一次性初始化用例。
pub mod admin_bootstrap;
/// RBAC 授权查询应用服务。
pub mod authorization;
/// 限时权限代理的创建与撤销用例。
pub mod delegation_management;
/// 登录应用服务与共享限流编排。
pub mod login;
/// 直属上级变更应用用例。
pub mod manager_management;
/// 团队与项目成员关系管理用例。
pub mod membership_management;
pub mod organization_resource_lifecycle;
/// 首次登录、强制改密和主动修改密码应用服务。
pub mod password_change;
/// 管理员重置密码和旧 Session 撤销的应用服务。
pub mod password_reset;
/// 角色授予与撤销应用用例。
pub mod role_management;
/// Session 签发与原子持久化应用服务。
pub mod session_issue;
/// Session 撤销与生命周期用例。
pub mod session_lifecycle;

/// 从同一一致性读取中取得的会话及用户认证状态。
#[derive(Clone, Eq, PartialEq)]
pub struct SessionSnapshot {
    /// 已持久化的会话记录。
    pub session: SessionRecord,
    /// 会话所属用户当前的认证状态。
    pub user: UserAuthState,
}

/// Session 查询仓储错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionRepositoryError {
    /// Session 或用户认证数据暂时不可用。
    Unavailable,
}

/// Session 查询端口。
///
/// 实现必须按 TokenHash 唯一索引查询，并在同一 SQL 语句/一致性快照中读取
/// Session 与用户状态，避免禁用用户或 auth_version 更新时读取到不一致组合。
#[allow(async_fn_in_trait)]
pub trait SessionRepository {
    /// 按 TokenHash 查询会话及所属用户的认证状态。
    async fn find_session(
        &self,
        token_hash: &[u8; 32],
    ) -> Result<Option<SessionSnapshot>, SessionRepositoryError>;
}

/// 已通过服务端校验的身份会话。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AuthenticatedSession {
    /// 当前用户 ID。
    pub user_id: i64,
    /// 当前会话 ID。
    pub session_id: i64,
}

/// Session 认证失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionAuthenticationError {
    /// Token 不存在或 Session 无效。
    Unauthenticated,
    /// Session 查询或用户状态读取失败。
    StorageUnavailable,
}

/// 验证 Session 并返回服务端可信身份的应用服务。
pub struct SessionAuthenticationService<R> {
    repository: R,
}

impl<R> SessionAuthenticationService<R>
where
    R: SessionRepository,
{
    /// 使用 Session 查询仓储构造认证服务。
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// 根据 TokenHash 验证 Session，并按接口类别执行账号生命周期限制。
    pub async fn authenticate(
        &self,
        token_hash: &[u8; 32],
        now: i64,
        purpose: SessionPurpose,
    ) -> Result<AuthenticatedSession, SessionAuthenticationError> {
        let snapshot = self
            .repository
            .find_session(token_hash)
            .await
            .map_err(|_| SessionAuthenticationError::StorageUnavailable)?
            .ok_or(SessionAuthenticationError::Unauthenticated)?;

        if snapshot.session.token_hash != *token_hash
            || validate_session(&snapshot.session, snapshot.user, now, purpose).is_err()
        {
            return Err(SessionAuthenticationError::Unauthenticated);
        }

        Ok(AuthenticatedSession {
            user_id: snapshot.session.user_id,
            session_id: snapshot.session.id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        future::Future,
        task::{Context, Poll, Waker},
    };
    use teamwork_identity_domain::UserStatus;

    struct FakeRepository {
        snapshot: Option<SessionSnapshot>,
        unavailable: bool,
    }

    impl SessionRepository for FakeRepository {
        async fn find_session(
            &self,
            token_hash: &[u8; 32],
        ) -> Result<Option<SessionSnapshot>, SessionRepositoryError> {
            if self.unavailable {
                return Err(SessionRepositoryError::Unavailable);
            }
            Ok(self
                .snapshot
                .as_ref()
                .filter(|snapshot| snapshot.session.token_hash == *token_hash)
                .cloned())
        }
    }

    fn snapshot() -> SessionSnapshot {
        SessionSnapshot {
            session: SessionRecord {
                id: 11,
                user_id: 7,
                token_hash: [5; 32],
                auth_version: 2,
                expires_at: 10_000,
                revoked_at: None,
                created_at: 1_000,
                last_seen_at: None,
            },
            user: UserAuthState {
                status: UserStatus::Active,
                auth_version: 2,
                force_password_reset: false,
            },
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
    fn valid_session_returns_server_authenticated_identity() {
        let service = SessionAuthenticationService::new(FakeRepository {
            snapshot: Some(snapshot()),
            unavailable: false,
        });
        assert_eq!(
            block_on(service.authenticate(&[5; 32], 2_000, SessionPurpose::BusinessApi)),
            Ok(AuthenticatedSession {
                user_id: 7,
                session_id: 11,
            })
        );
    }

    #[test]
    fn missing_or_mismatched_token_is_unauthenticated() {
        let service = SessionAuthenticationService::new(FakeRepository {
            snapshot: Some(snapshot()),
            unavailable: false,
        });
        assert_eq!(
            block_on(service.authenticate(&[6; 32], 2_000, SessionPurpose::BusinessApi)),
            Err(SessionAuthenticationError::Unauthenticated)
        );
        let empty = SessionAuthenticationService::new(FakeRepository {
            snapshot: None,
            unavailable: false,
        });
        assert_eq!(
            block_on(empty.authenticate(&[5; 32], 2_000, SessionPurpose::BusinessApi)),
            Err(SessionAuthenticationError::Unauthenticated)
        );
    }

    #[test]
    fn pending_user_can_only_access_password_change_purpose() {
        let mut data = snapshot();
        data.user.status = UserStatus::Pending;
        let service = SessionAuthenticationService::new(FakeRepository {
            snapshot: Some(data),
            unavailable: false,
        });
        assert_eq!(
            block_on(service.authenticate(&[5; 32], 2_000, SessionPurpose::BusinessApi)),
            Err(SessionAuthenticationError::Unauthenticated)
        );
        assert!(
            block_on(service.authenticate(&[5; 32], 2_000, SessionPurpose::ChangePassword)).is_ok()
        );
    }


    #[test]
    fn revoked_expired_inactive_and_stale_sessions_are_rejected_at_application_boundary() {
        fn assert_rejected(data: SessionSnapshot) {
            let service = SessionAuthenticationService::new(FakeRepository {
                snapshot: Some(data),
                unavailable: false,
            });
            assert_eq!(
                block_on(service.authenticate(
                    &[5; 32],
                    2_000,
                    SessionPurpose::BusinessApi,
                )),
                Err(SessionAuthenticationError::Unauthenticated),
            );
        }

        let mut revoked = snapshot();
        revoked.session.revoked_at = Some(1_500);
        assert_rejected(revoked);

        let mut expired = snapshot();
        expired.session.expires_at = 2_000;
        assert_rejected(expired);

        let mut disabled = snapshot();
        disabled.user.status = UserStatus::Disabled;
        assert_rejected(disabled);

        let mut archived = snapshot();
        archived.user.status = UserStatus::Archived;
        assert_rejected(archived);

        let mut stale_auth_version = snapshot();
        stale_auth_version.user.auth_version += 1;
        assert_rejected(stale_auth_version);
    }

    #[test]
    fn forced_password_reset_session_is_only_accepted_for_password_change() {
        let mut data = snapshot();
        data.user.force_password_reset = true;
        let service = SessionAuthenticationService::new(FakeRepository {
            snapshot: Some(data),
            unavailable: false,
        });

        assert_eq!(
            block_on(service.authenticate(
                &[5; 32],
                2_000,
                SessionPurpose::BusinessApi,
            )),
            Err(SessionAuthenticationError::Unauthenticated),
        );
        assert_eq!(
            block_on(service.authenticate(
                &[5; 32],
                2_000,
                SessionPurpose::ChangePassword,
            )),
            Ok(AuthenticatedSession {
                user_id: 7,
                session_id: 11,
            }),
        );
    }

    #[test]
    fn repository_failure_fails_closed() {
        let service = SessionAuthenticationService::new(FakeRepository {
            snapshot: None,
            unavailable: true,
        });
        assert_eq!(
            block_on(service.authenticate(&[5; 32], 2_000, SessionPurpose::BusinessApi)),
            Err(SessionAuthenticationError::StorageUnavailable)
        );
    }
}
