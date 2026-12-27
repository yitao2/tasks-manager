//! 限时权限代理的创建与撤销应用用例。

use crate::authorization::AuthorizationRepository;
use teamwork_identity_domain::delegation::{
    CreateDelegationCommand, DelegationDecision, DelegationPolicyError, DelegationRecord,
    authorize_delegation,
};

/// 权限代理仓储错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DelegationRepositoryError {
    /// 代理授权冲突、无效成员或操作者无权撤销。
    Conflict,
    /// 代理授权或审计数据不可用。
    Unavailable,
}

/// 权限代理持久化端口。
#[allow(async_fn_in_trait)]
pub trait DelegationRepository {
    /// 原子创建代理授权并写入 append-only 审计事件。
    async fn create_delegation_atomic(
        &mut self,
        decision: DelegationDecision,
        now: i64,
    ) -> Result<i64, DelegationRepositoryError>;

    /// 原子撤销代理授权并写入 append-only 审计事件；仅委派人或系统管理员可撤销。
    async fn revoke_delegation_atomic(
        &mut self,
        actor_id: i64,
        delegation_id: i64,
        now: i64,
    ) -> Result<(), DelegationRepositoryError>;

    /// 仅列出当前用户作为委派人或代理人的授权记录。
    async fn list_delegations_for_user(
        &self,
        user_id: i64,
        now: i64,
    ) -> Result<Vec<DelegationRecord>, DelegationRepositoryError>;
}

/// 权限代理用例失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DelegationManagementError {
    /// 请求标识或时间无效。
    InvalidIdentifier,
    /// 操作者授权上下文无效或存储不可用。
    AuthorizationUnavailable,
    /// 代理策略拒绝请求。
    Forbidden(DelegationPolicyError),
    /// 代理授权已存在、已撤销或无权操作。
    Conflict,
    /// 代理授权或审计存储不可用。
    StorageUnavailable,
}

/// 编排授权检查和 D1 代理授权写入的应用服务。
pub struct DelegationManagementService<A, R> {
    authorization_repository: A,
    delegation_repository: R,
}

impl<A, R> DelegationManagementService<A, R>
where
    A: AuthorizationRepository,
    R: DelegationRepository,
{
    /// 使用 RBAC 快照仓储和代理授权仓储构造服务。
    pub fn new(authorization_repository: A, delegation_repository: R) -> Self {
        Self {
            authorization_repository,
            delegation_repository,
        }
    }

    /// 创建代理授权；操作者必须是委派人本人并直接持有被委派权限。
    pub async fn create(
        &mut self,
        command: CreateDelegationCommand,
        now: i64,
    ) -> Result<i64, DelegationManagementError> {
        if command.delegator_id <= 0 || command.delegatee_id <= 0 || now < 0 {
            return Err(DelegationManagementError::InvalidIdentifier);
        }

        let authorization = self
            .authorization_repository
            .load_authorization(command.delegator_id)
            .await
            .map_err(|_| DelegationManagementError::AuthorizationUnavailable)?;
        if authorization.user_id != command.delegator_id {
            return Err(DelegationManagementError::AuthorizationUnavailable);
        }

        let decision = authorize_delegation(&authorization, &command, now)
            .map_err(DelegationManagementError::Forbidden)?;
        self.delegation_repository
            .create_delegation_atomic(decision, now)
            .await
            .map_err(map_repository_error)
    }

    /// 列出当前用户参与的代理授权记录，不返回无关用户的代理关系。
    pub async fn list(
        &self,
        user_id: i64,
        now: i64,
    ) -> Result<Vec<DelegationRecord>, DelegationManagementError> {
        if user_id <= 0 || now < 0 {
            return Err(DelegationManagementError::InvalidIdentifier);
        }
        self.delegation_repository
            .list_delegations_for_user(user_id, now)
            .await
            .map_err(map_repository_error)
    }

    /// 撤销代理授权；仓储必须再次校验操作者是委派人或系统管理员。
    pub async fn revoke(
        &mut self,
        actor_id: i64,
        delegation_id: i64,
        now: i64,
    ) -> Result<(), DelegationManagementError> {
        if actor_id <= 0 || delegation_id <= 0 || now < 0 {
            return Err(DelegationManagementError::InvalidIdentifier);
        }

        let authorization = self
            .authorization_repository
            .load_authorization(actor_id)
            .await
            .map_err(|_| DelegationManagementError::AuthorizationUnavailable)?;
        if authorization.user_id != actor_id {
            return Err(DelegationManagementError::AuthorizationUnavailable);
        }

        self.delegation_repository
            .revoke_delegation_atomic(actor_id, delegation_id, now)
            .await
            .map_err(map_repository_error)
    }
}

fn map_repository_error(error: DelegationRepositoryError) -> DelegationManagementError {
    match error {
        DelegationRepositoryError::Conflict => DelegationManagementError::Conflict,
        DelegationRepositoryError::Unavailable => DelegationManagementError::StorageUnavailable,
    }
}

#[cfg(test)]
mod tests {
    use std::{
        future::Future,
        task::{Context, Poll, Waker},
    };

    use crate::authorization::AuthorizationRepositoryError;
    use teamwork_identity_domain::authorization::{
        AuthorizationSnapshot, ResourceScope, ScopedPermission,
    };

    use super::*;

    struct FakeAuthorizationRepository {
        snapshot: AuthorizationSnapshot,
    }

    impl AuthorizationRepository for FakeAuthorizationRepository {
        async fn load_authorization(
            &self,
            _user_id: i64,
        ) -> Result<AuthorizationSnapshot, AuthorizationRepositoryError> {
            Ok(self.snapshot.clone())
        }
    }

    #[derive(Default)]
    struct FakeDelegationRepository {
        created: Option<(i64, i64, String, ResourceScope, i64, i64, i64)>,
        revoked: Option<(i64, i64, i64)>,
    }

    impl DelegationRepository for FakeDelegationRepository {
        async fn create_delegation_atomic(
            &mut self,
            decision: DelegationDecision,
            now: i64,
        ) -> Result<i64, DelegationRepositoryError> {
            self.created = Some((
                decision.delegator_id,
                decision.delegatee_id,
                decision.permission_key,
                decision.scope,
                decision.starts_at,
                decision.expires_at,
                now,
            ));
            Ok(88)
        }

        async fn revoke_delegation_atomic(
            &mut self,
            actor_id: i64,
            delegation_id: i64,
            now: i64,
        ) -> Result<(), DelegationRepositoryError> {
            self.revoked = Some((actor_id, delegation_id, now));
            Ok(())
        }

        async fn list_delegations_for_user(
            &self,
            _user_id: i64,
            _now: i64,
        ) -> Result<Vec<DelegationRecord>, DelegationRepositoryError> {
            Ok(Vec::new())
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

    fn authorization() -> AuthorizationSnapshot {
        AuthorizationSnapshot {
            user_id: 2,
            permissions: vec![
                ScopedPermission {
                    permission_key: "permission:delegate".into(),
                    scope: ResourceScope::Team(10),
                },
                ScopedPermission {
                    permission_key: "task:manage".into(),
                    scope: ResourceScope::Team(10),
                },
            ],
        }
    }

    #[test]
    fn create_delegation_requires_direct_permission_and_exact_scope() {
        let mut service = DelegationManagementService::new(
            FakeAuthorizationRepository {
                snapshot: authorization(),
            },
            FakeDelegationRepository::default(),
        );
        let allowed = CreateDelegationCommand {
            delegator_id: 2,
            delegatee_id: 4,
            permission_key: "task:manage".into(),
            scope: ResourceScope::Team(10),
            starts_at: 200,
            expires_at: 500,
        };

        assert_eq!(block_on(service.create(allowed, 100)), Ok(88));
        assert_eq!(
            service.delegation_repository.created,
            Some((
                2,
                4,
                "task:manage".into(),
                ResourceScope::Team(10),
                200,
                500,
                100
            ))
        );

        let wrong_scope = CreateDelegationCommand {
            scope: ResourceScope::Team(20),
            ..CreateDelegationCommand {
                delegator_id: 2,
                delegatee_id: 4,
                permission_key: "task:manage".into(),
                scope: ResourceScope::Team(10),
                starts_at: 200,
                expires_at: 500,
            }
        };
        assert_eq!(
            block_on(service.create(wrong_scope, 100)),
            Err(DelegationManagementError::Forbidden(
                DelegationPolicyError::PermissionDenied
            ))
        );
    }

    #[test]
    fn invalid_actor_snapshot_is_rejected() {
        let mut service = DelegationManagementService::new(
            FakeAuthorizationRepository {
                snapshot: AuthorizationSnapshot {
                    user_id: 9,
                    permissions: Vec::new(),
                },
            },
            FakeDelegationRepository::default(),
        );
        let command = CreateDelegationCommand {
            delegator_id: 2,
            delegatee_id: 4,
            permission_key: "task:manage".into(),
            scope: ResourceScope::Team(10),
            starts_at: 200,
            expires_at: 500,
        };
        assert_eq!(
            block_on(service.create(command, 100)),
            Err(DelegationManagementError::AuthorizationUnavailable)
        );
    }
}
