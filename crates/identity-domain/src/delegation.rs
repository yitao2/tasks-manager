//! 限时、范围化且不可转授的权限代理规则。

use crate::authorization::{AuthorizationSnapshot, ResourceScope, ScopedPermission};

/// 判断权限是否属于第一版允许委派的任务操作白名单。
pub fn is_delegable_permission(permission_key: &str) -> bool {
    matches!(
        permission_key,
        "task:manage"
            | "task:assign"
            | "task:assign:project"
            | "task:reopen"
            | "task:review"
            | "task:reopen:project"
    )
}

/// 创建权限代理时的策略失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DelegationPolicyError {
    /// 操作者或目标用户标识无效。
    InvalidIdentifier,
    /// 代理范围不是有效团队或项目范围。
    InvalidScope,
    /// 权限不在允许委派的白名单内。
    PermissionNotDelegable,
    /// 有效期无效或开始时间早于当前时间。
    InvalidTimeWindow,
    /// 操作者缺少同 Scope 的直接权限或代理授权权限。
    PermissionDenied,
}

/// 创建权限代理的命令；被代理人必须是当前已认证操作者。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CreateDelegationCommand {
    /// 被代理的管理者 ID。
    pub delegator_id: i64,
    /// 获得临时权限的代理人 ID。
    pub delegatee_id: i64,
    /// 被委派的权限标识。
    pub permission_key: String,
    /// 权限生效的精确资源范围。
    pub scope: ResourceScope,
    /// 生效时间，UTC Unix 毫秒。
    pub starts_at: i64,
    /// 到期时间，UTC Unix 毫秒。
    pub expires_at: i64,
}

/// 已通过领域策略校验的代理授权决策。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DelegationDecision {
    /// 被代理的管理者 ID。
    pub delegator_id: i64,
    /// 获得临时权限的代理人 ID。
    pub delegatee_id: i64,
    /// 被委派的权限标识。
    pub permission_key: String,
    /// 权限生效的精确资源范围。
    pub scope: ResourceScope,
    /// 生效时间，UTC Unix 毫秒。
    pub starts_at: i64,
    /// 到期时间，UTC Unix 毫秒；到期时刻本身不再有效。
    pub expires_at: i64,
}

/// 校验创建代理授权的请求；仅允许操作者委派自己在相同 Scope 直接持有的权限。
pub fn authorize_delegation(
    authorization: &AuthorizationSnapshot,
    command: &CreateDelegationCommand,
    now: i64,
) -> Result<DelegationDecision, DelegationPolicyError> {
    let actor_id = command.delegator_id;
    let delegatee_id = command.delegatee_id;
    let permission_key = command.permission_key.as_str();
    let scope = command.scope;
    let starts_at = command.starts_at;
    let expires_at = command.expires_at;

    if actor_id <= 0 || delegatee_id <= 0 || actor_id == delegatee_id || now < 0 {
        return Err(DelegationPolicyError::InvalidIdentifier);
    }
    if authorization.user_id != actor_id {
        return Err(DelegationPolicyError::PermissionDenied);
    }

    let scope_valid = match scope {
        ResourceScope::Team(id) | ResourceScope::Project(id) => id > 0,
        ResourceScope::Global => false,
    };
    if !scope_valid {
        return Err(DelegationPolicyError::InvalidScope);
    }
    if !is_delegable_permission(permission_key) {
        return Err(DelegationPolicyError::PermissionNotDelegable);
    }
    if starts_at < now || expires_at <= starts_at {
        return Err(DelegationPolicyError::InvalidTimeWindow);
    }

    let delegate_permission = match scope {
        ResourceScope::Team(_) => "permission:delegate",
        ResourceScope::Project(_) => "permission:delegate:project",
        ResourceScope::Global => return Err(DelegationPolicyError::InvalidScope),
    };
    let has_delegate_permission = authorization
        .permissions
        .iter()
        .any(|grant| grant.permission_key == delegate_permission && grant.scope == scope);
    let has_target_permission = authorization
        .permissions
        .iter()
        .any(|grant| grant.permission_key == permission_key && grant.scope == scope);

    if !has_delegate_permission || !has_target_permission {
        return Err(DelegationPolicyError::PermissionDenied);
    }

    Ok(DelegationDecision {
        delegator_id: actor_id,
        delegatee_id,
        permission_key: permission_key.to_owned(),
        scope,
        starts_at,
        expires_at,
    })
}

/// 当前用户参与的代理授权记录；用于管理界面展示和撤销操作。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DelegationRecord {
    /// 代理授权记录 ID。
    pub id: i64,
    /// 被代理的管理者 ID。
    pub delegator_id: i64,
    /// 获得临时权限的代理人 ID。
    pub delegatee_id: i64,
    /// 被委派的权限标识。
    pub permission_key: String,
    /// 权限资源范围。
    pub scope: ResourceScope,
    /// 生效时间，UTC Unix 毫秒。
    pub starts_at: i64,
    /// 到期时间，UTC Unix 毫秒。
    pub expires_at: i64,
    /// 撤销时间；未撤销时为空。
    pub revoked_at: Option<i64>,
    /// 当前是否满足时间、账号、Scope 成员和委派人直接权限等全部生效条件。
    pub is_effective: bool,
    /// 创建时间，UTC Unix 毫秒。
    pub created_at: i64,
}

/// 从存储层读取的一条代理授权及其当前有效性事实。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DelegationGrant {
    /// 被代理的管理者 ID。
    pub delegator_id: i64,
    /// 获得临时权限的代理人 ID。
    pub delegatee_id: i64,
    /// 被委派的权限标识。
    pub permission_key: String,
    /// 权限资源范围。
    pub scope: ResourceScope,
    /// 生效时间，UTC Unix 毫秒。
    pub starts_at: i64,
    /// 到期时间，UTC Unix 毫秒。
    pub expires_at: i64,
    /// 撤销时间；未撤销时为空。
    pub revoked_at: Option<i64>,
    /// 被代理人账号是否仍有效。
    pub delegator_active: bool,
    /// 代理人账号是否仍有效。
    pub delegatee_active: bool,
    /// 被代理人是否仍是该 Scope 的有效成员。
    pub delegator_membership_active: bool,
    /// 代理人是否仍是该 Scope 的有效成员。
    pub delegatee_membership_active: bool,
    /// 被代理人是否仍在该 Scope 直接持有此权限。
    pub delegator_holds_direct_permission: bool,
}

/// 一项生效权限的来源。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectivePermissionSource {
    /// 用户本人永久角色授予的权限。
    Direct,
    /// 由指定管理者临时代理获得的权限。
    Delegated {
        /// 授予代理权限的管理者 ID。
        delegator_id: i64,
    },
}

/// 带来源信息的有效权限。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectivePermission {
    /// 权限稳定标识。
    pub permission_key: String,
    /// 权限资源范围。
    pub scope: ResourceScope,
    /// 权限来源。
    pub source: EffectivePermissionSource,
}

/// 合并后的有效授权快照；保留每项权限的来源用于审计和 UI 解释。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectiveAuthorizationSnapshot {
    /// 当前已认证用户 ID。
    pub user_id: i64,
    /// 当前用户可用的直接或代理权限。
    pub permissions: Vec<EffectivePermission>,
}

impl EffectiveAuthorizationSnapshot {
    /// 判断是否在指定 Scope 内拥有直接或代理权限；全局管理员只能由直接全局授予产生。
    pub fn has_permission(&self, permission_key: &str, target: ResourceScope) -> bool {
        self.user_id > 0
            && (self
                .permissions
                .iter()
                .any(|grant| grant.permission_key == permission_key && grant.scope == target)
                || self.permissions.iter().any(|grant| {
                    grant.permission_key == "system:admin"
                        && grant.scope == ResourceScope::Global
                        && grant.source == EffectivePermissionSource::Direct
                }))
    }

    /// 判断用户是否直接持有指定 Scope 的权限。
    pub fn has_direct_permission(&self, permission_key: &str, target: ResourceScope) -> bool {
        self.user_id > 0
            && self.permissions.iter().any(|grant| {
                grant.permission_key == permission_key
                    && grant.scope == target
                    && grant.source == EffectivePermissionSource::Direct
            })
    }

    /// 返回指定权限在目标 Scope 内的代理授予人；直接权限优先时调用方应先检查直接授权。
    pub fn delegated_by(&self, permission_key: &str, target: ResourceScope) -> Option<i64> {
        self.permissions.iter().find_map(|grant| {
            if grant.permission_key != permission_key || grant.scope != target {
                return None;
            }
            match grant.source {
                EffectivePermissionSource::Direct => None,
                EffectivePermissionSource::Delegated { delegator_id } => Some(delegator_id),
            }
        })
    }
}

/// 合并当前用户的直接权限与有效代理权限；代理授权不允许链式转授。
pub fn resolve_effective_permissions(
    user_id: i64,
    user_active: bool,
    direct_permissions: &[ScopedPermission],
    delegations: &[DelegationGrant],
    now: i64,
) -> EffectiveAuthorizationSnapshot {
    let mut permissions: Vec<EffectivePermission> = if user_active && user_id > 0 {
        direct_permissions
            .iter()
            .map(|grant| EffectivePermission {
                permission_key: grant.permission_key.clone(),
                scope: grant.scope,
                source: EffectivePermissionSource::Direct,
            })
            .collect()
    } else {
        Vec::new()
    };

    if user_active && user_id > 0 && now >= 0 {
        for delegation in delegations {
            let scope_valid = matches!(
                delegation.scope,
                ResourceScope::Team(id) | ResourceScope::Project(id) if id > 0
            );
            let valid = delegation.delegatee_id == user_id
                && delegation.delegator_id > 0
                && delegation.delegator_id != user_id
                && scope_valid
                && is_delegable_permission(&delegation.permission_key)
                && delegation.starts_at <= now
                && now < delegation.expires_at
                && delegation.revoked_at.is_none()
                && delegation.delegator_active
                && delegation.delegatee_active
                && delegation.delegator_membership_active
                && delegation.delegatee_membership_active
                && delegation.delegator_holds_direct_permission;
            if !valid {
                continue;
            }

            let grant = EffectivePermission {
                permission_key: delegation.permission_key.clone(),
                scope: delegation.scope,
                source: EffectivePermissionSource::Delegated {
                    delegator_id: delegation.delegator_id,
                },
            };
            if !permissions.contains(&grant) {
                permissions.push(grant);
            }
        }
    }

    EffectiveAuthorizationSnapshot {
        user_id,
        permissions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn direct() -> Vec<ScopedPermission> {
        vec![
            ScopedPermission {
                permission_key: "permission:delegate".into(),
                scope: ResourceScope::Team(10),
            },
            ScopedPermission {
                permission_key: "task:manage".into(),
                scope: ResourceScope::Team(10),
            },
        ]
    }

    fn grant() -> DelegationGrant {
        DelegationGrant {
            delegator_id: 2,
            delegatee_id: 4,
            permission_key: "task:manage".into(),
            scope: ResourceScope::Team(10),
            starts_at: 100,
            expires_at: 500,
            revoked_at: None,
            delegator_active: true,
            delegatee_active: true,
            delegator_membership_active: true,
            delegatee_membership_active: true,
            delegator_holds_direct_permission: true,
        }
    }

    #[test]
    fn manager_can_delegate_only_direct_permission_within_exact_scope() {
        let auth = AuthorizationSnapshot {
            user_id: 2,
            permissions: direct(),
        };
        let allowed = CreateDelegationCommand {
            delegator_id: 2,
            delegatee_id: 4,
            permission_key: "task:manage".into(),
            scope: ResourceScope::Team(10),
            starts_at: 200,
            expires_at: 400,
        };
        assert!(authorize_delegation(&auth, &allowed, 150).is_ok());

        let wrong_scope = CreateDelegationCommand {
            scope: ResourceScope::Team(20),
            ..allowed
        };
        assert_eq!(
            authorize_delegation(&auth, &wrong_scope, 150),
            Err(DelegationPolicyError::PermissionDenied)
        );
    }

    #[test]
    fn global_and_non_allowlisted_permissions_are_rejected() {
        let auth = AuthorizationSnapshot {
            user_id: 2,
            permissions: direct(),
        };
        let global_admin = CreateDelegationCommand {
            delegator_id: 2,
            delegatee_id: 4,
            permission_key: "system:admin".into(),
            scope: ResourceScope::Team(10),
            starts_at: 200,
            expires_at: 400,
        };
        assert_eq!(
            authorize_delegation(&auth, &global_admin, 150),
            Err(DelegationPolicyError::PermissionNotDelegable)
        );

        let global_scope = CreateDelegationCommand {
            permission_key: "task:manage".into(),
            scope: ResourceScope::Global,
            ..global_admin
        };
        assert_eq!(
            authorize_delegation(&auth, &global_scope, 150),
            Err(DelegationPolicyError::InvalidScope)
        );
    }

    #[test]
    fn delegatee_cannot_be_self_and_window_must_be_future_and_nonempty() {
        let auth = AuthorizationSnapshot {
            user_id: 2,
            permissions: direct(),
        };
        let self_delegation = CreateDelegationCommand {
            delegator_id: 2,
            delegatee_id: 2,
            permission_key: "task:manage".into(),
            scope: ResourceScope::Team(10),
            starts_at: 200,
            expires_at: 400,
        };
        assert_eq!(
            authorize_delegation(&auth, &self_delegation, 150),
            Err(DelegationPolicyError::InvalidIdentifier)
        );

        let past_start = CreateDelegationCommand {
            delegatee_id: 4,
            starts_at: 100,
            ..self_delegation
        };
        assert_eq!(
            authorize_delegation(&auth, &past_start, 150),
            Err(DelegationPolicyError::InvalidTimeWindow)
        );
    }

    #[test]
    fn delegated_permissions_require_all_current_validity_conditions() {
        let valid = resolve_effective_permissions(4, true, &[], &[grant()], 100);
        assert!(valid.has_permission("task:manage", ResourceScope::Team(10)));
        assert_eq!(
            valid.permissions[0].source,
            EffectivePermissionSource::Delegated { delegator_id: 2 }
        );

        let invalids = [
            DelegationGrant {
                revoked_at: Some(90),
                ..grant()
            },
            DelegationGrant {
                expires_at: 100,
                ..grant()
            },
            DelegationGrant {
                delegator_active: false,
                ..grant()
            },
            DelegationGrant {
                delegatee_active: false,
                ..grant()
            },
            DelegationGrant {
                delegator_membership_active: false,
                ..grant()
            },
            DelegationGrant {
                delegatee_membership_active: false,
                ..grant()
            },
            DelegationGrant {
                delegator_holds_direct_permission: false,
                ..grant()
            },
        ];
        for invalid in invalids {
            let snapshot = resolve_effective_permissions(4, true, &[], &[invalid], 100);
            assert!(!snapshot.has_permission("task:manage", ResourceScope::Team(10)));
        }
    }

    #[test]
    fn effective_snapshot_preserves_direct_and_delegated_permission_sources() {
        let snapshot = resolve_effective_permissions(4, true, &[], &[grant()], 200);
        assert!(!snapshot.has_direct_permission("task:manage", ResourceScope::Team(10)));
        assert_eq!(
            snapshot.delegated_by("task:manage", ResourceScope::Team(10)),
            Some(2)
        );

        let direct = resolve_effective_permissions(4, true, &direct(), &[grant()], 200);
        assert!(direct.has_direct_permission("task:manage", ResourceScope::Team(10)));
        assert_eq!(
            direct.delegated_by("task:manage", ResourceScope::Team(10)),
            Some(2)
        );
    }

    #[test]
    fn delegation_does_not_become_transitive_or_survive_inactive_delegatee() {
        let first = resolve_effective_permissions(4, true, &[], &[grant()], 200);
        let second = resolve_effective_permissions(5, true, &[], &[grant()], 200);
        let inactive = resolve_effective_permissions(4, false, &direct(), &[grant()], 200);

        assert!(first.has_permission("task:manage", ResourceScope::Team(10)));
        assert!(!second.has_permission("task:manage", ResourceScope::Team(10)));
        assert!(!inactive.has_permission("task:manage", ResourceScope::Team(10)));
    }
}
