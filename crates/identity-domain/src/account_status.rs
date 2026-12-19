//! 账号禁用与启用的纯领域状态转换规则。

use crate::UserStatus;

/// 账号生命周期管理动作。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountStatusAction {
    /// 禁用账号并撤销其现有 Session。
    Disable,
    /// 重新启用账号，但不恢复历史 Session。
    Enable,
}

/// 账号生命周期管理所需的操作者快照。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountStatusActor {
    /// 当前操作者用户 ID。
    pub user_id: i64,
    /// 当前操作者账号状态。
    pub status: UserStatus,
    /// 当前操作者是否持有全局 system:admin 权限。
    pub is_system_admin: bool,
}

/// 待管理目标账号的服务端快照。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountStatusTarget {
    /// 目标用户 ID。
    pub user_id: i64,
    /// 目标账号当前状态。
    pub status: UserStatus,
    /// 目标账号当前认证版本。
    pub auth_version: i64,
    /// 目标账号是否持有全局系统管理员角色。
    pub is_system_admin: bool,
    /// 是否仍要求目标用户先完成密码修改。
    pub force_password_reset: bool,
    /// 当前 active 系统管理员数量。
    pub active_system_admin_count: u64,
}

/// 账号状态转换后交给仓储执行的不可变决策。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountStatusChange {
    /// 操作者用户 ID。
    pub actor_id: i64,
    /// 目标用户 ID。
    pub target_user_id: i64,
    /// 本次管理动作。
    pub action: AccountStatusAction,
    /// 写入前的账号状态。
    pub previous_status: UserStatus,
    /// 写入后的账号状态。
    pub new_status: UserStatus,
    /// 写入前的认证版本，用于并发条件更新。
    pub previous_auth_version: i64,
    /// 写入后的认证版本。
    pub new_auth_version: i64,
    /// 原样保留的首次改密要求；启用操作不得静默清除。
    pub force_password_reset: bool,
    /// 当前 active 系统管理员数量快照。
    pub active_system_admin_count: u64,
}

/// 账号状态管理规则拒绝请求的原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountStatusPolicyError {
    /// 操作者或目标用户标识无效。
    InvalidIdentifier,
    /// 操作者账号不是 active。
    ActorNotActive,
    /// 操作者没有全局系统管理员权限。
    SystemAdminRequired,
    /// 目标账号不存在。
    TargetNotFound,
    /// 已归档账号不能通过启用操作恢复。
    TargetArchived,
    /// 禁用操作会移除最后一个 active 系统管理员。
    LastSystemAdmin,
    /// 认证版本已达到整数上限。
    AuthVersionOverflow,
}

/// 根据服务端身份与账号快照生成账号状态变更决策。
///
/// 本函数不直接写入数据。仓储必须使用该决策中的旧状态和旧认证版本执行条件更新，
/// 并在同一个 D1 Batch 中递增 auth_version、撤销全部活跃 Session 和追加审计事件。
/// active 系统管理员数量的最终保护必须在原子更新 SQL 中再次检查，不能只依赖本快照。
pub fn decide_account_status_change(
    actor: AccountStatusActor,
    target: AccountStatusTarget,
    action: AccountStatusAction,
) -> Result<Option<AccountStatusChange>, AccountStatusPolicyError> {
    if actor.user_id <= 0
        || target.user_id <= 0
        || target.auth_version < 0
    {
        return Err(AccountStatusPolicyError::InvalidIdentifier);
    }
    if actor.status != UserStatus::Active {
        return Err(AccountStatusPolicyError::ActorNotActive);
    }
    if !actor.is_system_admin {
        return Err(AccountStatusPolicyError::SystemAdminRequired);
    }

    let new_status = match action {
        AccountStatusAction::Disable => match target.status {
            UserStatus::Disabled => return Ok(None),
            UserStatus::Archived => return Err(AccountStatusPolicyError::TargetArchived),
            UserStatus::Pending | UserStatus::Active => {
                if target.status == UserStatus::Active
                    && target.is_system_admin
                    && target.active_system_admin_count <= 1
                {
                    return Err(AccountStatusPolicyError::LastSystemAdmin);
                }
                UserStatus::Disabled
            }
        },
        AccountStatusAction::Enable => match target.status {
            UserStatus::Disabled => UserStatus::Active,
            UserStatus::Archived => return Err(AccountStatusPolicyError::TargetArchived),
            UserStatus::Pending | UserStatus::Active => return Ok(None),
        },
    };

    let new_auth_version = target
        .auth_version
        .checked_add(1)
        .ok_or(AccountStatusPolicyError::AuthVersionOverflow)?;

    Ok(Some(AccountStatusChange {
        actor_id: actor.user_id,
        target_user_id: target.user_id,
        action,
        previous_status: target.status,
        new_status,
        previous_auth_version: target.auth_version,
        new_auth_version,
        force_password_reset: target.force_password_reset,
        active_system_admin_count: target.active_system_admin_count,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn admin() -> AccountStatusActor {
        AccountStatusActor {
            user_id: 1,
            status: UserStatus::Active,
            is_system_admin: true,
        }
    }

    fn member_target() -> AccountStatusTarget {
        AccountStatusTarget {
            user_id: 7,
            status: UserStatus::Active,
            auth_version: 4,
            is_system_admin: false,
            force_password_reset: false,
            active_system_admin_count: 2,
        }
    }

    #[test]
    fn disabling_active_account_increments_auth_version() {
        let change =
            decide_account_status_change(admin(), member_target(), AccountStatusAction::Disable)
                .unwrap()
                .unwrap();

        assert_eq!(change.previous_status, UserStatus::Active);
        assert_eq!(change.new_status, UserStatus::Disabled);
        assert_eq!(change.previous_auth_version, 4);
        assert_eq!(change.new_auth_version, 5);
        assert!(!change.force_password_reset);
    }

    #[test]
    fn pending_account_can_be_disabled_without_changing_reset_requirement() {
        let target = AccountStatusTarget {
            status: UserStatus::Pending,
            force_password_reset: true,
            ..member_target()
        };
        let change = decide_account_status_change(admin(), target, AccountStatusAction::Disable)
            .unwrap()
            .unwrap();

        assert_eq!(change.new_status, UserStatus::Disabled);
        assert!(change.force_password_reset);
    }

    #[test]
    fn enabling_disabled_account_preserves_forced_password_reset() {
        let target = AccountStatusTarget {
            status: UserStatus::Disabled,
            force_password_reset: true,
            ..member_target()
        };
        let change = decide_account_status_change(admin(), target, AccountStatusAction::Enable)
            .unwrap()
            .unwrap();

        assert_eq!(change.new_status, UserStatus::Active);
        assert!(change.force_password_reset);
        assert_eq!(change.new_auth_version, 5);
    }

    #[test]
    fn already_applied_status_is_idempotent() {
        let disabled = AccountStatusTarget {
            status: UserStatus::Disabled,
            ..member_target()
        };
        assert_eq!(
            decide_account_status_change(admin(), disabled, AccountStatusAction::Disable),
            Ok(None)
        );
        assert_eq!(
            decide_account_status_change(admin(), member_target(), AccountStatusAction::Enable),
            Ok(None)
        );
    }

    #[test]
    fn last_active_system_admin_cannot_be_disabled() {
        let target = AccountStatusTarget {
            is_system_admin: true,
            active_system_admin_count: 1,
            ..member_target()
        };
        assert_eq!(
            decide_account_status_change(admin(), target, AccountStatusAction::Disable),
            Err(AccountStatusPolicyError::LastSystemAdmin)
        );
    }

    #[test]
    fn enabling_disabled_last_system_admin_is_allowed() {
        let target = AccountStatusTarget {
            status: UserStatus::Disabled,
            is_system_admin: true,
            active_system_admin_count: 0,
            ..member_target()
        };
        let change =
            decide_account_status_change(admin(), target, AccountStatusAction::Enable)
                .unwrap()
                .unwrap();

        assert_eq!(change.new_status, UserStatus::Active);
        assert_eq!(change.new_auth_version, 5);
    }

    #[test]
    fn non_admin_and_inactive_actor_are_rejected() {
        let non_admin = AccountStatusActor {
            is_system_admin: false,
            ..admin()
        };
        assert_eq!(
            decide_account_status_change(non_admin, member_target(), AccountStatusAction::Disable),
            Err(AccountStatusPolicyError::SystemAdminRequired)
        );

        let inactive = AccountStatusActor {
            status: UserStatus::Disabled,
            ..admin()
        };
        assert_eq!(
            decide_account_status_change(inactive, member_target(), AccountStatusAction::Disable),
            Err(AccountStatusPolicyError::ActorNotActive)
        );
    }

    #[test]
    fn archived_accounts_cannot_be_reactivated() {
        let archived = AccountStatusTarget {
            status: UserStatus::Archived,
            ..member_target()
        };
        assert_eq!(
            decide_account_status_change(admin(), archived, AccountStatusAction::Enable),
            Err(AccountStatusPolicyError::TargetArchived)
        );
    }

    #[test]
    fn auth_version_overflow_is_rejected() {
        let target = AccountStatusTarget {
            auth_version: i64::MAX,
            ..member_target()
        };
        assert_eq!(
            decide_account_status_change(admin(), target, AccountStatusAction::Disable),
            Err(AccountStatusPolicyError::AuthVersionOverflow)
        );
    }
}
