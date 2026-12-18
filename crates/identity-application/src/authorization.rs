//! RBAC 授权查询应用服务与持久化端口。

use teamwork_identity_domain::authorization::{AuthorizationSnapshot, ResourceScope};

/// RBAC 查询仓储错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthorizationRepositoryError {
    /// 授权数据暂时不可用。
    Unavailable,
}

/// RBAC 授权快照读取端口。
#[allow(async_fn_in_trait)]
pub trait AuthorizationRepository {
    /// 读取用户当前有效的角色权限及资源范围。
    ///
    /// 实现必须排除 revoked_at 非空的授权，并对 team/project scope 同时验证有效成员关系。
    async fn load_authorization(
        &self,
        user_id: i64,
    ) -> Result<AuthorizationSnapshot, AuthorizationRepositoryError>;
}

/// 授权查询失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthorizationError {
    /// 用户标识无效。
    InvalidUser,
    /// 授权存储不可用。
    StorageUnavailable,
}

/// 基于服务端授权快照执行默认拒绝的权限查询。
pub struct AuthorizationService<R> {
    repository: R,
}

impl<R> AuthorizationService<R>
where
    R: AuthorizationRepository,
{
    /// 使用 RBAC 仓储构造授权服务。
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// 查询用户是否拥有指定资源范围权限；存储失败时不允许降级放行。
    pub async fn has_permission(
        &self,
        user_id: i64,
        permission_key: &str,
        scope: ResourceScope,
    ) -> Result<bool, AuthorizationError> {
        if user_id <= 0 {
            return Err(AuthorizationError::InvalidUser);
        }
        let snapshot = self
            .repository
            .load_authorization(user_id)
            .await
            .map_err(|_| AuthorizationError::StorageUnavailable)?;
        if snapshot.user_id != user_id {
            return Err(AuthorizationError::StorageUnavailable);
        }
        Ok(snapshot.has_permission(permission_key, scope))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        future::Future,
        task::{Context, Poll, Waker},
    };
    use teamwork_identity_domain::authorization::ScopedPermission;

    struct FakeRepository {
        snapshot: AuthorizationSnapshot,
        unavailable: bool,
    }

    impl AuthorizationRepository for FakeRepository {
        async fn load_authorization(
            &self,
            _user_id: i64,
        ) -> Result<AuthorizationSnapshot, AuthorizationRepositoryError> {
            if self.unavailable {
                return Err(AuthorizationRepositoryError::Unavailable);
            }
            Ok(self.snapshot.clone())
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
    fn service_checks_exact_scope_and_fails_closed() {
        let service = AuthorizationService::new(FakeRepository {
            snapshot: AuthorizationSnapshot {
                user_id: 7,
                permissions: vec![ScopedPermission {
                    permission_key: "task:assign".to_owned(),
                    scope: ResourceScope::Team(10),
                }],
            },
            unavailable: false,
        });
        assert_eq!(
            block_on(service.has_permission(7, "task:assign", ResourceScope::Team(10))),
            Ok(true)
        );
        assert_eq!(
            block_on(service.has_permission(7, "task:assign", ResourceScope::Team(20))),
            Ok(false)
        );
        assert_eq!(
            block_on(service.has_permission(0, "task:assign", ResourceScope::Team(10))),
            Err(AuthorizationError::InvalidUser)
        );
    }

    #[test]
    fn repository_failure_and_identity_mismatch_fail_closed() {
        let failed = AuthorizationService::new(FakeRepository {
            snapshot: AuthorizationSnapshot {
                user_id: 7,
                permissions: Vec::new(),
            },
            unavailable: true,
        });
        assert_eq!(
            block_on(failed.has_permission(7, "task:read", ResourceScope::Team(10))),
            Err(AuthorizationError::StorageUnavailable)
        );

        let mismatched = AuthorizationService::new(FakeRepository {
            snapshot: AuthorizationSnapshot {
                user_id: 8,
                permissions: Vec::new(),
            },
            unavailable: false,
        });
        assert_eq!(
            block_on(mismatched.has_permission(7, "task:read", ResourceScope::Team(10))),
            Err(AuthorizationError::StorageUnavailable)
        );
    }
}
