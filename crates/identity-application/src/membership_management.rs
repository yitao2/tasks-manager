//! 团队与项目成员关系管理应用用例。

use crate::authorization::{AuthorizationRepository, AuthorizationRepositoryError};
#[cfg(test)]
use teamwork_identity_domain::authorization::AuthorizationSnapshot;
use teamwork_identity_domain::authorization::ResourceScope;

/// 成员关系当前状态。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MembershipStatus {
    /// 成员当前有效。
    Active,
    /// 成员关系已结束。
    Inactive,
}

impl MembershipStatus {
    /// 返回 API 与数据库使用的稳定状态标识。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Inactive => "inactive",
        }
    }
}

/// 成员关系快照。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MembershipRecord {
    /// 成员关系所属资源范围。
    pub scope: ResourceScope,
    /// 成员用户 ID。
    pub user_id: i64,
    /// 成员关系状态。
    pub status: MembershipStatus,
    /// 最近一次加入时间。
    pub joined_at: i64,
    /// 最近一次退出时间；有效成员为空。
    pub left_at: Option<i64>,
}

/// 成员关系仓储错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MembershipRepositoryError {
    /// 资源或成员关系不存在，或写入时授权条件已失效。
    NotFound,
    /// 成员关系数据存在并发冲突。
    Conflict,
    /// D1 或审计存储不可用。
    Unavailable,
}

/// 成员关系持久化端口。
#[allow(async_fn_in_trait)]
pub trait MembershipRepository {
    /// 在数据库原子操作中加入或重新加入团队。
    async fn add_team_member_atomic(
        &mut self,
        actor_id: i64,
        team_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<MembershipRecord, MembershipRepositoryError>;

    /// 在数据库原子操作中移出团队，并级联终止其项目 Scope 授权。
    async fn remove_team_member_atomic(
        &mut self,
        actor_id: i64,
        team_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<MembershipRecord, MembershipRepositoryError>;

    /// 在数据库原子操作中加入或重新加入项目。
    async fn add_project_member_atomic(
        &mut self,
        actor_id: i64,
        project_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<MembershipRecord, MembershipRepositoryError>;

    /// 在数据库原子操作中移出项目并终止该项目 Scope 授权。
    async fn remove_project_member_atomic(
        &mut self,
        actor_id: i64,
        project_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<MembershipRecord, MembershipRepositoryError>;
}

/// 成员管理应用用例失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MembershipManagementError {
    /// 操作者、目标用户、资源或时间标识无效。
    InvalidIdentifier,
    /// 当前操作者没有目标 Scope 的成员管理权限。
    Forbidden,
    /// 授权仓储返回的用户身份与当前操作者不一致。
    InvalidAuthorizationContext,
    /// 资源或成员关系不存在，或并发状态已改变。
    NotFoundOrConflict,
    /// 成员关系、级联撤销或审计存储不可用。
    StorageUnavailable,
}

/// 编排授权校验与团队/项目成员关系写入的应用服务。
pub struct MembershipManagementService<A, R> {
    authorization_repository: A,
    membership_repository: R,
}

impl<A, R> MembershipManagementService<A, R>
where
    A: AuthorizationRepository,
    R: MembershipRepository,
{
    /// 使用 RBAC 快照仓储和成员关系仓储构造服务。
    pub fn new(authorization_repository: A, membership_repository: R) -> Self {
        Self {
            authorization_repository,
            membership_repository,
        }
    }

    /// 加入或重新加入指定团队；不会自动授予角色或恢复项目成员关系。
    pub async fn add_team_member(
        &mut self,
        actor_id: i64,
        team_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<MembershipRecord, MembershipManagementError> {
        self.validate_identifiers(actor_id, team_id, user_id, now)?;
        self.authorize(
            actor_id,
            "team:manage_members",
            ResourceScope::Team(team_id),
        )
        .await?;
        self.membership_repository
            .add_team_member_atomic(actor_id, team_id, user_id, now)
            .await
            .map_err(map_repository_error)
    }

    /// 移出指定团队；仓储必须原子终止该用户在团队及其所有项目 Scope 的授权。
    pub async fn remove_team_member(
        &mut self,
        actor_id: i64,
        team_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<MembershipRecord, MembershipManagementError> {
        self.validate_identifiers(actor_id, team_id, user_id, now)?;
        self.authorize(
            actor_id,
            "team:manage_members",
            ResourceScope::Team(team_id),
        )
        .await?;
        self.membership_repository
            .remove_team_member_atomic(actor_id, team_id, user_id, now)
            .await
            .map_err(map_repository_error)
    }

    /// 加入或重新加入指定项目；目标用户必须已是项目所属团队的有效成员。
    pub async fn add_project_member(
        &mut self,
        actor_id: i64,
        project_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<MembershipRecord, MembershipManagementError> {
        self.validate_identifiers(actor_id, project_id, user_id, now)?;
        self.authorize(
            actor_id,
            "project:manage_members",
            ResourceScope::Project(project_id),
        )
        .await?;
        self.membership_repository
            .add_project_member_atomic(actor_id, project_id, user_id, now)
            .await
            .map_err(map_repository_error)
    }

    /// 移出指定项目；仓储必须原子终止该项目 Scope 下的角色与代理授权。
    pub async fn remove_project_member(
        &mut self,
        actor_id: i64,
        project_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<MembershipRecord, MembershipManagementError> {
        self.validate_identifiers(actor_id, project_id, user_id, now)?;
        self.authorize(
            actor_id,
            "project:manage_members",
            ResourceScope::Project(project_id),
        )
        .await?;
        self.membership_repository
            .remove_project_member_atomic(actor_id, project_id, user_id, now)
            .await
            .map_err(map_repository_error)
    }

    fn validate_identifiers(
        &self,
        actor_id: i64,
        scope_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<(), MembershipManagementError> {
        if actor_id <= 0 || scope_id <= 0 || user_id <= 0 || now < 0 {
            return Err(MembershipManagementError::InvalidIdentifier);
        }
        Ok(())
    }

    async fn authorize(
        &self,
        actor_id: i64,
        permission_key: &str,
        scope: ResourceScope,
    ) -> Result<(), MembershipManagementError> {
        let authorization = self
            .authorization_repository
            .load_authorization(actor_id)
            .await
            .map_err(map_authorization_error)?;
        if authorization.user_id != actor_id {
            return Err(MembershipManagementError::InvalidAuthorizationContext);
        }
        if !authorization.has_permission(permission_key, scope) {
            return Err(MembershipManagementError::Forbidden);
        }
        Ok(())
    }
}

fn map_authorization_error(_: AuthorizationRepositoryError) -> MembershipManagementError {
    MembershipManagementError::StorageUnavailable
}

fn map_repository_error(error: MembershipRepositoryError) -> MembershipManagementError {
    match error {
        MembershipRepositoryError::NotFound | MembershipRepositoryError::Conflict => {
            MembershipManagementError::NotFoundOrConflict
        }
        MembershipRepositoryError::Unavailable => MembershipManagementError::StorageUnavailable,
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

    struct FakeAuthorizationRepository {
        snapshot: AuthorizationSnapshot,
        unavailable: bool,
    }

    impl AuthorizationRepository for FakeAuthorizationRepository {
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

    #[derive(Default)]
    struct FakeMembershipRepository {
        last_operation: Option<(&'static str, i64, i64, i64, i64)>,
        record: Option<MembershipRecord>,
        error: Option<MembershipRepositoryError>,
    }

    impl FakeMembershipRepository {
        fn complete(
            &mut self,
            operation: &'static str,
            actor_id: i64,
            scope_id: i64,
            user_id: i64,
            now: i64,
            scope: ResourceScope,
        ) -> Result<MembershipRecord, MembershipRepositoryError> {
            if let Some(error) = self.error {
                return Err(error);
            }
            self.last_operation = Some((operation, actor_id, scope_id, user_id, now));
            let record = self.record.clone().unwrap_or(MembershipRecord {
                scope,
                user_id,
                status: if operation.starts_with("add") {
                    MembershipStatus::Active
                } else {
                    MembershipStatus::Inactive
                },
                joined_at: now,
                left_at: if operation.starts_with("add") {
                    None
                } else {
                    Some(now)
                },
            });
            self.record = Some(record.clone());
            Ok(record)
        }
    }

    impl MembershipRepository for FakeMembershipRepository {
        async fn add_team_member_atomic(
            &mut self,
            actor_id: i64,
            team_id: i64,
            user_id: i64,
            now: i64,
        ) -> Result<MembershipRecord, MembershipRepositoryError> {
            self.complete(
                "add_team",
                actor_id,
                team_id,
                user_id,
                now,
                ResourceScope::Team(team_id),
            )
        }

        async fn remove_team_member_atomic(
            &mut self,
            actor_id: i64,
            team_id: i64,
            user_id: i64,
            now: i64,
        ) -> Result<MembershipRecord, MembershipRepositoryError> {
            self.complete(
                "remove_team",
                actor_id,
                team_id,
                user_id,
                now,
                ResourceScope::Team(team_id),
            )
        }

        async fn add_project_member_atomic(
            &mut self,
            actor_id: i64,
            project_id: i64,
            user_id: i64,
            now: i64,
        ) -> Result<MembershipRecord, MembershipRepositoryError> {
            self.complete(
                "add_project",
                actor_id,
                project_id,
                user_id,
                now,
                ResourceScope::Project(project_id),
            )
        }

        async fn remove_project_member_atomic(
            &mut self,
            actor_id: i64,
            project_id: i64,
            user_id: i64,
            now: i64,
        ) -> Result<MembershipRecord, MembershipRepositoryError> {
            self.complete(
                "remove_project",
                actor_id,
                project_id,
                user_id,
                now,
                ResourceScope::Project(project_id),
            )
        }
    }

    fn authorization(
        user_id: i64,
        permission: &str,
        scope: ResourceScope,
    ) -> AuthorizationSnapshot {
        AuthorizationSnapshot {
            user_id,
            permissions: vec![ScopedPermission {
                permission_key: permission.to_owned(),
                scope,
            }],
        }
    }

    fn admin_authorization() -> AuthorizationSnapshot {
        authorization(1, "system:admin", ResourceScope::Global)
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
    fn team_manager_can_manage_only_the_authorized_team_scope() {
        let mut service = MembershipManagementService::new(
            FakeAuthorizationRepository {
                snapshot: authorization(2, "team:manage_members", ResourceScope::Team(10)),
                unavailable: false,
            },
            FakeMembershipRepository::default(),
        );
        assert_eq!(
            block_on(service.add_team_member(2, 10, 7, 100)).map(|record| record.status),
            Ok(MembershipStatus::Active)
        );
        assert_eq!(
            service.membership_repository.last_operation,
            Some(("add_team", 2, 10, 7, 100))
        );
        assert_eq!(
            block_on(service.remove_team_member(2, 20, 7, 100)),
            Err(MembershipManagementError::Forbidden)
        );
    }

    #[test]
    fn project_manager_can_manage_only_the_authorized_project_scope() {
        let mut service = MembershipManagementService::new(
            FakeAuthorizationRepository {
                snapshot: authorization(2, "project:manage_members", ResourceScope::Project(100)),
                unavailable: false,
            },
            FakeMembershipRepository::default(),
        );
        assert_eq!(
            block_on(service.add_project_member(2, 100, 7, 100)).map(|record| record.scope),
            Ok(ResourceScope::Project(100))
        );
        assert_eq!(
            block_on(service.remove_project_member(2, 200, 7, 100)),
            Err(MembershipManagementError::Forbidden)
        );
    }

    #[test]
    fn system_admin_can_manage_any_valid_scope() {
        let mut service = MembershipManagementService::new(
            FakeAuthorizationRepository {
                snapshot: admin_authorization(),
                unavailable: false,
            },
            FakeMembershipRepository::default(),
        );
        assert!(block_on(service.add_team_member(1, 10, 7, 100)).is_ok());
        assert!(block_on(service.remove_project_member(1, 200, 7, 100)).is_ok());
    }

    #[test]
    fn invalid_actor_snapshot_and_storage_fail_closed() {
        let mut mismatched = MembershipManagementService::new(
            FakeAuthorizationRepository {
                snapshot: admin_authorization(),
                unavailable: false,
            },
            FakeMembershipRepository::default(),
        );
        assert_eq!(
            block_on(mismatched.add_team_member(2, 10, 7, 100)),
            Err(MembershipManagementError::InvalidAuthorizationContext)
        );

        let mut unavailable = MembershipManagementService::new(
            FakeAuthorizationRepository {
                snapshot: admin_authorization(),
                unavailable: true,
            },
            FakeMembershipRepository::default(),
        );
        assert_eq!(
            block_on(unavailable.add_team_member(1, 10, 7, 100)),
            Err(MembershipManagementError::StorageUnavailable)
        );
    }

    #[test]
    fn invalid_identifiers_are_rejected_before_repository_access() {
        let mut service = MembershipManagementService::new(
            FakeAuthorizationRepository {
                snapshot: admin_authorization(),
                unavailable: false,
            },
            FakeMembershipRepository::default(),
        );
        assert_eq!(
            block_on(service.add_team_member(1, 0, 7, 100)),
            Err(MembershipManagementError::InvalidIdentifier)
        );
        assert_eq!(service.membership_repository.last_operation, None);
    }
}
