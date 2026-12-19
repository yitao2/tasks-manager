//! 直属上级变更应用用例。

use std::collections::HashMap;

use teamwork_identity_domain::{
    account::{ManagerRelationError, validate_manager_change},
    authorization::ResourceScope,
};

use crate::authorization::{AuthorizationRepository, AuthorizationRepositoryError};

/// 直属上级变更仓储错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ManagerChangeRepositoryError {
    /// 目标用户、直属上级或并发版本已发生变化。
    Conflict,
    /// 组织关系或审计数据暂时不可用。
    Unavailable,
}

/// 直属上级变更持久化端口。
#[allow(async_fn_in_trait)]
pub trait ManagerChangeRepository {
    /// 读取所有有效用户及其当前直属上级关系。
    async fn load_manager_graph(
        &self,
    ) -> Result<HashMap<i64, Option<i64>>, ManagerChangeRepositoryError>;

    /// 原子修改直属上级并追加不可变审计事件。
    async fn change_manager_atomic(
        &mut self,
        actor_id: i64,
        user_id: i64,
        expected_manager_id: Option<i64>,
        new_manager_id: Option<i64>,
        reason: &str,
        now: i64,
    ) -> Result<(), ManagerChangeRepositoryError>;
}

/// 直属上级变更用例失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ManagerChangeError {
    /// 用户或时间标识无效。
    InvalidIdentifier,
    /// 操作者没有全局直属上级管理权限。
    Forbidden,
    /// 直属上级发生实际变更时缺少有效原因或原因超过 500 个 UTF-8 字节。
    InvalidReason,
    /// 授权仓储返回的用户身份与当前操作者不一致。
    InvalidAuthorizationContext,
    /// 目标用户、直属上级或现有汇报关系无效。
    InvalidRelation(ManagerRelationError),
    /// 汇报关系已被其他请求修改。
    Conflict,
    /// 组织关系或审计存储不可用。
    StorageUnavailable,
}

/// 仅允许具有全局直属上级管理权限的操作者调整汇报关系。
pub struct ManagerChangeService<A, R> {
    authorization_repository: A,
    manager_repository: R,
}

impl<A, R> ManagerChangeService<A, R>
where
    A: AuthorizationRepository,
    R: ManagerChangeRepository,
{
    /// 使用授权快照仓储和直属上级持久化仓储构造服务。
    pub fn new(authorization_repository: A, manager_repository: R) -> Self {
        Self {
            authorization_repository,
            manager_repository,
        }
    }

    /// 修改用户直属上级；服务端校验完整汇报链并要求系统级权限。
    pub async fn change(
        &mut self,
        actor_id: i64,
        user_id: i64,
        new_manager_id: Option<i64>,
        reason: Option<&str>,
        now: i64,
    ) -> Result<(), ManagerChangeError> {
        if actor_id <= 0 || user_id <= 0 || new_manager_id.is_some_and(|id| id <= 0) || now < 0 {
            return Err(ManagerChangeError::InvalidIdentifier);
        }

        let authorization = self
            .authorization_repository
            .load_authorization(actor_id)
            .await
            .map_err(map_authorization_error)?;
        if authorization.user_id != actor_id {
            return Err(ManagerChangeError::InvalidAuthorizationContext);
        }
        if !authorization.has_permission("user:change_manager", ResourceScope::Global) {
            return Err(ManagerChangeError::Forbidden);
        }

        let manager_graph = self
            .manager_repository
            .load_manager_graph()
            .await
            .map_err(map_repository_error)?;
        validate_manager_change(user_id, new_manager_id, &manager_graph)
            .map_err(ManagerChangeError::InvalidRelation)?;
        let expected_manager_id =
            *manager_graph
                .get(&user_id)
                .ok_or(ManagerChangeError::InvalidRelation(
                    ManagerRelationError::UnknownUser,
                ))?;
        if expected_manager_id == new_manager_id {
            return Ok(());
        }

        // 实际变更必须提供经过去空白处理且不超过 500 字节的审计原因。
        let reason = reason
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or(ManagerChangeError::InvalidReason)?;
        if reason.len() > 500 {
            return Err(ManagerChangeError::InvalidReason);
        }

        self.manager_repository
            .change_manager_atomic(
                actor_id,
                user_id,
                expected_manager_id,
                new_manager_id,
                reason,
                now,
            )
            .await
            .map_err(map_repository_error)
    }
}

fn map_authorization_error(error: AuthorizationRepositoryError) -> ManagerChangeError {
    match error {
        AuthorizationRepositoryError::Unavailable => ManagerChangeError::StorageUnavailable,
    }
}

fn map_repository_error(error: ManagerChangeRepositoryError) -> ManagerChangeError {
    match error {
        ManagerChangeRepositoryError::Conflict => ManagerChangeError::Conflict,
        ManagerChangeRepositoryError::Unavailable => ManagerChangeError::StorageUnavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        future::Future,
        task::{Context, Poll, Waker},
    };
    use teamwork_identity_domain::authorization::{
        AuthorizationSnapshot, ResourceScope, ScopedPermission,
    };

    type RecordedManagerChange = (i64, i64, Option<i64>, Option<i64>, Option<String>, i64);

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
    struct FakeManagerRepository {
        graph: HashMap<i64, Option<i64>>,
        change: Option<RecordedManagerChange>,
        error: Option<ManagerChangeRepositoryError>,
    }

    impl ManagerChangeRepository for FakeManagerRepository {
        async fn load_manager_graph(
            &self,
        ) -> Result<HashMap<i64, Option<i64>>, ManagerChangeRepositoryError> {
            Ok(self.graph.clone())
        }

        async fn change_manager_atomic(
            &mut self,
            actor_id: i64,
            user_id: i64,
            expected_manager_id: Option<i64>,
            new_manager_id: Option<i64>,
            reason: &str,
            now: i64,
        ) -> Result<(), ManagerChangeRepositoryError> {
            if let Some(error) = self.error {
                return Err(error);
            }
            self.change = Some((
                actor_id,
                user_id,
                expected_manager_id,
                new_manager_id,
                Some(reason.to_owned()),
                now,
            ));
            Ok(())
        }
    }

    fn admin_authorization() -> AuthorizationSnapshot {
        AuthorizationSnapshot {
            user_id: 1,
            permissions: vec![ScopedPermission {
                permission_key: "user:change_manager".to_owned(),
                scope: ResourceScope::Global,
            }],
        }
    }

    fn team_manager_authorization() -> AuthorizationSnapshot {
        AuthorizationSnapshot {
            user_id: 2,
            permissions: vec![ScopedPermission {
                permission_key: "user:read:team".to_owned(),
                scope: ResourceScope::Team(10),
            }],
        }
    }

    fn graph() -> HashMap<i64, Option<i64>> {
        HashMap::from([
            (1, None),
            (2, Some(1)),
            (3, Some(2)),
            (4, Some(3)),
            (5, Some(4)),
        ])
    }

    type AdminService = ManagerChangeService<FakeAuthorizationRepository, FakeManagerRepository>;

    fn admin_service() -> AdminService {
        ManagerChangeService::new(
            FakeAuthorizationRepository {
                snapshot: admin_authorization(),
            },
            FakeManagerRepository {
                graph: graph(),
                ..Default::default()
            },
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

    #[test]
    fn actual_manager_change_requires_a_non_blank_audit_reason() {
        for reason in [None, Some(""), Some(" \t\n ")] {
            let mut service = admin_service();
            assert_eq!(
                block_on(service.change(1, 5, Some(2), reason, 500)),
                Err(ManagerChangeError::InvalidReason)
            );
            assert!(service.manager_repository.change.is_none());
        }
    }

    #[test]
    fn manager_change_trims_reason_and_accepts_exactly_500_utf8_bytes() {
        let mut service = admin_service();
        let reason = format!("  {}  ", "a".repeat(500));
        block_on(service.change(1, 5, Some(2), Some(&reason), 500))
            .expect("500 字节的有效原因应被接受");
        assert_eq!(
            service.manager_repository.change.as_ref().unwrap().4,
            Some("a".repeat(500))
        );
    }

    #[test]
    fn manager_change_rejects_reason_over_500_utf8_bytes() {
        let mut service = admin_service();
        let reason = "a".repeat(501);
        assert_eq!(
            block_on(service.change(1, 5, Some(2), Some(&reason), 500)),
            Err(ManagerChangeError::InvalidReason)
        );
        assert!(service.manager_repository.change.is_none());
    }

    #[test]
    fn manager_change_counts_multibyte_reason_by_utf8_bytes() {
        let mut accepted = admin_service();
        let exactly_500_bytes = format!("{}ab", "中".repeat(166));
        assert_eq!(exactly_500_bytes.len(), 500);
        block_on(accepted.change(1, 5, Some(2), Some(&exactly_500_bytes), 500))
            .expect("多字节原因恰好 500 字节应被接受");

        let mut rejected = admin_service();
        let over_500_bytes = "中".repeat(167);
        assert_eq!(over_500_bytes.len(), 501);
        assert_eq!(
            block_on(rejected.change(1, 5, Some(2), Some(&over_500_bytes), 500)),
            Err(ManagerChangeError::InvalidReason)
        );
        assert!(rejected.manager_repository.change.is_none());
    }

    #[test]
    fn system_admin_can_change_manager_without_creating_a_cycle() {
        let mut service = ManagerChangeService::new(
            FakeAuthorizationRepository {
                snapshot: admin_authorization(),
            },
            FakeManagerRepository {
                graph: graph(),
                ..Default::default()
            },
        );

        block_on(service.change(1, 5, Some(2), Some("调整汇报关系"), 500))
            .expect("系统管理员可以调整直属上级");
        assert_eq!(
            service.manager_repository.change,
            Some((1, 5, Some(4), Some(2), Some("调整汇报关系".to_owned()), 500))
        );
    }

    #[test]
    fn manager_without_global_permission_cannot_change_reporting_lines() {
        let mut service = ManagerChangeService::new(
            FakeAuthorizationRepository {
                snapshot: team_manager_authorization(),
            },
            FakeManagerRepository {
                graph: graph(),
                ..Default::default()
            },
        );

        assert_eq!(
            block_on(service.change(2, 5, Some(2), None, 500)),
            Err(ManagerChangeError::Forbidden)
        );
        assert!(service.manager_repository.change.is_none());
    }

    #[test]
    fn descendant_manager_is_rejected_before_persistence() {
        let mut service = ManagerChangeService::new(
            FakeAuthorizationRepository {
                snapshot: admin_authorization(),
            },
            FakeManagerRepository {
                graph: graph(),
                ..Default::default()
            },
        );

        assert_eq!(
            block_on(service.change(1, 2, Some(5), None, 500)),
            Err(ManagerChangeError::InvalidRelation(
                ManagerRelationError::CycleDetected
            ))
        );
        assert!(service.manager_repository.change.is_none());
    }

    #[test]
    fn unknown_or_inactive_manager_is_rejected() {
        let mut service = ManagerChangeService::new(
            FakeAuthorizationRepository {
                snapshot: admin_authorization(),
            },
            FakeManagerRepository {
                graph: graph(),
                ..Default::default()
            },
        );

        assert_eq!(
            block_on(service.change(1, 5, Some(99), None, 500)),
            Err(ManagerChangeError::InvalidRelation(
                ManagerRelationError::UnknownManager
            ))
        );
        assert!(service.manager_repository.change.is_none());
    }

    #[test]
    fn unchanged_manager_does_not_write_audit_event() {
        let mut service = ManagerChangeService::new(
            FakeAuthorizationRepository {
                snapshot: admin_authorization(),
            },
            FakeManagerRepository {
                graph: graph(),
                ..Default::default()
            },
        );

        block_on(service.change(1, 5, Some(4), None, 500)).expect("未变化的直属上级应幂等成功");
        assert!(service.manager_repository.change.is_none());
    }
}
