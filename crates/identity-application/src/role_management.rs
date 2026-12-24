//! 角色授予与撤销应用用例。

use teamwork_identity_domain::authorization::{AuthorizationSnapshot, ResourceScope};

use crate::authorization::{AuthorizationRepository, AuthorizationRepositoryError};

/// 角色管理仓储错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoleManagementRepositoryError {
    /// 角色已存在、已撤销或目标成员关系不满足约束。
    Conflict,
    /// 角色或审计数据暂时不可用。
    Unavailable,
}

/// 角色授予与撤销持久化端口。
#[allow(async_fn_in_trait)]
pub trait RoleManagementRepository {
    /// 在同一事务中授予角色并写入审计记录。
    async fn grant_role_atomic(
        &mut self,
        actor_id: i64,
        target_user_id: i64,
        role_key: &str,
        scope: ResourceScope,
        now: i64,
    ) -> Result<(), RoleManagementRepositoryError>;

    /// 在同一事务中撤销角色并写入审计记录。
    async fn revoke_role_atomic(
        &mut self,
        actor_id: i64,
        target_user_id: i64,
        role_key: &str,
        scope: ResourceScope,
        now: i64,
    ) -> Result<(), RoleManagementRepositoryError>;
}

/// 角色管理用例失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoleManagementError {
    /// 用户或资源范围标识无效。
    InvalidIdentifier,
    /// 角色标识不在第一版允许列表内。
    UnsupportedRole,
    /// 操作者没有授予或撤销该角色的权限。
    Forbidden,
    /// 授权仓储返回的用户身份与当前操作者不一致。
    InvalidAuthorizationContext,
    /// 角色已存在、目标不是有效成员或角色已撤销。
    Conflict,
    /// 授权或审计存储不可用。
    StorageUnavailable,
}

/// 按经理→主管→组长→成员的层级规则授予团队角色；经理角色仅由系统管理员授予。
pub struct RoleManagementService<A, R> {
    authorization_repository: A,
    role_repository: R,
}

impl<A, R> RoleManagementService<A, R>
where
    A: AuthorizationRepository,
    R: RoleManagementRepository,
{
    /// 使用授权快照仓储和角色持久化仓储构造服务。
    pub fn new(authorization_repository: A, role_repository: R) -> Self {
        Self {
            authorization_repository,
            role_repository,
        }
    }

    /// 在目标用户已加入对应资源的前提下授予允许列表中的角色。
    pub async fn grant(
        &mut self,
        actor_id: i64,
        target_user_id: i64,
        role_key: &str,
        scope: ResourceScope,
        now: i64,
    ) -> Result<(), RoleManagementError> {
        self.validate_identifiers(actor_id, target_user_id, scope, now)?;
        let authorization = self.load_authorization(actor_id).await?;
        authorize_role_change(&authorization, role_key, scope)?;
        self.role_repository
            .grant_role_atomic(actor_id, target_user_id, role_key, scope, now)
            .await
            .map_err(map_repository_error)
    }

    /// 撤销目标用户在指定资源范围内的角色。
    pub async fn revoke(
        &mut self,
        actor_id: i64,
        target_user_id: i64,
        role_key: &str,
        scope: ResourceScope,
        now: i64,
    ) -> Result<(), RoleManagementError> {
        self.validate_identifiers(actor_id, target_user_id, scope, now)?;
        let authorization = self.load_authorization(actor_id).await?;
        authorize_role_change(&authorization, role_key, scope)?;
        self.role_repository
            .revoke_role_atomic(actor_id, target_user_id, role_key, scope, now)
            .await
            .map_err(map_repository_error)
    }

    fn validate_identifiers(
        &self,
        actor_id: i64,
        target_user_id: i64,
        scope: ResourceScope,
        now: i64,
    ) -> Result<(), RoleManagementError> {
        let valid_scope = match scope {
            ResourceScope::Global => false,
            ResourceScope::Team(id) | ResourceScope::Project(id) => id > 0,
        };
        if actor_id <= 0 || target_user_id <= 0 || !valid_scope || now < 0 {
            return Err(RoleManagementError::InvalidIdentifier);
        }
        Ok(())
    }

    async fn load_authorization(
        &self,
        actor_id: i64,
    ) -> Result<AuthorizationSnapshot, RoleManagementError> {
        let snapshot = self
            .authorization_repository
            .load_authorization(actor_id)
            .await
            .map_err(map_authorization_error)?;
        if snapshot.user_id != actor_id {
            return Err(RoleManagementError::InvalidAuthorizationContext);
        }
        Ok(snapshot)
    }
}

fn authorize_role_change(
    authorization: &AuthorizationSnapshot,
    role_key: &str,
    scope: ResourceScope,
) -> Result<(), RoleManagementError> {
    if role_key == "system_admin" || role_key == "employee" {
        return Err(RoleManagementError::UnsupportedRole);
    }
    let is_system_admin = authorization.has_permission("system:admin", ResourceScope::Global);
    let allowed = match (role_key, scope) {
        ("team_member", ResourceScope::Team(team_id)) => {
            is_system_admin
                || authorization
                    .has_permission("role:assign:team_member", ResourceScope::Team(team_id))
        }
        ("team_leader", ResourceScope::Team(team_id)) => {
            is_system_admin
                || authorization
                    .has_permission("role:assign:team_leader", ResourceScope::Team(team_id))
        }
        ("team_supervisor", ResourceScope::Team(team_id)) => {
            is_system_admin
                || authorization
                    .has_permission("role:assign:team_supervisor", ResourceScope::Team(team_id))
        }
        ("team_manager", ResourceScope::Team(_)) => is_system_admin,
        ("project_member", ResourceScope::Project(project_id)) => {
            is_system_admin
                || authorization
                    .has_permission("project:manage_members", ResourceScope::Project(project_id))
        }
        ("project_leader", ResourceScope::Project(_)) => is_system_admin,
        _ => false,
    };
    if allowed {
        Ok(())
    } else {
        Err(RoleManagementError::Forbidden)
    }
}

fn map_authorization_error(error: AuthorizationRepositoryError) -> RoleManagementError {
    match error {
        AuthorizationRepositoryError::Unavailable => RoleManagementError::StorageUnavailable,
    }
}

fn map_repository_error(error: RoleManagementRepositoryError) -> RoleManagementError {
    match error {
        RoleManagementRepositoryError::Conflict => RoleManagementError::Conflict,
        RoleManagementRepositoryError::Unavailable => RoleManagementError::StorageUnavailable,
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
    struct FakeRoleRepository {
        grant: Option<(i64, i64, String, ResourceScope, i64)>,
        revoke: Option<(i64, i64, String, ResourceScope, i64)>,
        error: Option<RoleManagementRepositoryError>,
    }

    impl RoleManagementRepository for FakeRoleRepository {
        async fn grant_role_atomic(
            &mut self,
            actor_id: i64,
            target_user_id: i64,
            role_key: &str,
            scope: ResourceScope,
            now: i64,
        ) -> Result<(), RoleManagementRepositoryError> {
            if let Some(error) = self.error {
                return Err(error);
            }
            self.grant = Some((actor_id, target_user_id, role_key.to_owned(), scope, now));
            Ok(())
        }

        async fn revoke_role_atomic(
            &mut self,
            actor_id: i64,
            target_user_id: i64,
            role_key: &str,
            scope: ResourceScope,
            now: i64,
        ) -> Result<(), RoleManagementRepositoryError> {
            if let Some(error) = self.error {
                return Err(error);
            }
            self.revoke = Some((actor_id, target_user_id, role_key.to_owned(), scope, now));
            Ok(())
        }
    }

    fn leader_authorization() -> AuthorizationSnapshot {
        AuthorizationSnapshot {
            user_id: 2,
            permissions: vec![ScopedPermission {
                permission_key: "role:assign:team_member".to_owned(),
                scope: ResourceScope::Team(10),
            }],
        }
    }

    fn supervisor_authorization() -> AuthorizationSnapshot {
        AuthorizationSnapshot {
            user_id: 2,
            permissions: vec![ScopedPermission {
                permission_key: "role:assign:team_leader".to_owned(),
                scope: ResourceScope::Team(10),
            }],
        }
    }

    fn manager_authorization() -> AuthorizationSnapshot {
        AuthorizationSnapshot {
            user_id: 2,
            permissions: vec![ScopedPermission {
                permission_key: "role:assign:team_supervisor".to_owned(),
                scope: ResourceScope::Team(10),
            }],
        }
    }

    fn admin_authorization() -> AuthorizationSnapshot {
        AuthorizationSnapshot {
            user_id: 1,
            permissions: vec![ScopedPermission {
                permission_key: "system:admin".to_owned(),
                scope: ResourceScope::Global,
            }],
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
    fn team_leader_can_only_manage_member_role_in_the_authorized_team() {
        let mut service = RoleManagementService::new(
            FakeAuthorizationRepository {
                snapshot: leader_authorization(),
                unavailable: false,
            },
            FakeRoleRepository::default(),
        );
        assert_eq!(
            block_on(service.grant(2, 7, "team_member", ResourceScope::Team(10), 100)),
            Ok(())
        );
        assert_eq!(
            service.role_repository.grant,
            Some((2, 7, "team_member".to_owned(), ResourceScope::Team(10), 100))
        );
        assert_eq!(
            block_on(service.grant(2, 7, "team_member", ResourceScope::Team(20), 100)),
            Err(RoleManagementError::Forbidden)
        );
        assert_eq!(
            block_on(service.grant(2, 7, "team_leader", ResourceScope::Team(10), 100)),
            Err(RoleManagementError::Forbidden)
        );
    }

    #[test]
    fn supervisor_and_manager_can_only_grant_the_next_management_level() {
        let mut supervisor = RoleManagementService::new(
            FakeAuthorizationRepository {
                snapshot: supervisor_authorization(),
                unavailable: false,
            },
            FakeRoleRepository::default(),
        );
        assert_eq!(
            block_on(supervisor.grant(2, 7, "team_leader", ResourceScope::Team(10), 100)),
            Ok(())
        );
        assert_eq!(
            block_on(supervisor.grant(2, 7, "team_supervisor", ResourceScope::Team(10), 100)),
            Err(RoleManagementError::Forbidden)
        );

        let mut manager = RoleManagementService::new(
            FakeAuthorizationRepository {
                snapshot: manager_authorization(),
                unavailable: false,
            },
            FakeRoleRepository::default(),
        );
        assert_eq!(
            block_on(manager.grant(2, 7, "team_supervisor", ResourceScope::Team(10), 100)),
            Ok(())
        );
        assert_eq!(
            block_on(manager.grant(2, 7, "team_manager", ResourceScope::Team(10), 100)),
            Err(RoleManagementError::Forbidden)
        );
    }

    #[test]
    fn project_leader_scope_and_system_admin_role_allowlist_are_enforced() {
        let project_leader = AuthorizationSnapshot {
            user_id: 9,
            permissions: vec![ScopedPermission {
                permission_key: "project:manage_members".to_owned(),
                scope: ResourceScope::Project(100),
            }],
        };
        let mut service = RoleManagementService::new(
            FakeAuthorizationRepository {
                snapshot: project_leader,
                unavailable: false,
            },
            FakeRoleRepository::default(),
        );
        assert_eq!(
            block_on(service.grant(9, 7, "project_member", ResourceScope::Project(100), 100)),
            Ok(())
        );
        assert_eq!(
            block_on(service.grant(9, 7, "project_member", ResourceScope::Project(200), 100)),
            Err(RoleManagementError::Forbidden)
        );

        let mut admin = RoleManagementService::new(
            FakeAuthorizationRepository {
                snapshot: admin_authorization(),
                unavailable: false,
            },
            FakeRoleRepository::default(),
        );
        assert_eq!(
            block_on(admin.grant(1, 7, "team_leader", ResourceScope::Team(10), 100)),
            Ok(())
        );
        assert_eq!(
            block_on(admin.grant(1, 7, "team_manager", ResourceScope::Team(10), 100)),
            Ok(())
        );
        assert_eq!(
            block_on(admin.grant(1, 7, "system_admin", ResourceScope::Team(10), 100)),
            Err(RoleManagementError::UnsupportedRole)
        );
    }

    #[test]
    fn revocation_uses_the_same_scope_authorization_and_storage_errors_fail_closed() {
        let mut service = RoleManagementService::new(
            FakeAuthorizationRepository {
                snapshot: leader_authorization(),
                unavailable: false,
            },
            FakeRoleRepository::default(),
        );
        assert_eq!(
            block_on(service.revoke(2, 7, "team_member", ResourceScope::Team(10), 200)),
            Ok(())
        );
        assert_eq!(
            service.role_repository.revoke,
            Some((2, 7, "team_member".to_owned(), ResourceScope::Team(10), 200))
        );

        let mut failed = RoleManagementService::new(
            FakeAuthorizationRepository {
                snapshot: leader_authorization(),
                unavailable: true,
            },
            FakeRoleRepository::default(),
        );
        assert_eq!(
            block_on(failed.grant(2, 7, "team_member", ResourceScope::Team(10), 100)),
            Err(RoleManagementError::StorageUnavailable)
        );
    }

    #[test]
    fn invalid_ids_and_mismatched_actor_snapshot_are_rejected() {
        let mut service = RoleManagementService::new(
            FakeAuthorizationRepository {
                snapshot: AuthorizationSnapshot {
                    user_id: 8,
                    permissions: Vec::new(),
                },
                unavailable: false,
            },
            FakeRoleRepository::default(),
        );
        assert_eq!(
            block_on(service.grant(0, 7, "team_member", ResourceScope::Team(10), 100)),
            Err(RoleManagementError::InvalidIdentifier)
        );
        assert_eq!(
            block_on(service.grant(2, 7, "team_member", ResourceScope::Team(10), 100)),
            Err(RoleManagementError::InvalidAuthorizationContext)
        );
    }
}
