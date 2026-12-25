//! 账号终态归档的纯领域规则。

use crate::UserStatus;

/// 账号归档请求的操作者快照。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountArchiveActor {
    /// 当前操作者用户 ID。
    pub user_id: i64,
    /// 当前操作者账号状态。
    pub status: UserStatus,
    /// 是否持有系统管理员专属的全局账号归档权限。
    pub can_archive_accounts: bool,
}

/// 待归档账号及其归档前置条件快照。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountArchiveTarget {
    /// 目标用户 ID。
    pub user_id: i64,
    /// 目标账号当前状态。
    pub status: UserStatus,
    /// 目标账号当前认证版本。
    pub auth_version: i64,
    /// 当前仍处于 active 状态的直属下级数量。
    pub active_direct_report_count: u64,
    /// 当前 active system_admin 账号数量。
    pub active_system_admin_count: u64,
}

/// 经领域规则批准、交由仓储原子执行的账号归档决策。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountArchiveDecision {
    /// 操作者用户 ID。
    pub actor_id: i64,
    /// 目标用户 ID。
    pub target_user_id: i64,
    /// 归档前认证版本，用于条件更新与并发控制。
    pub previous_auth_version: i64,
    /// 归档后认证版本。
    pub new_auth_version: i64,
}

/// 账号归档规则拒绝请求的原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountArchivePolicyError {
    /// 操作者或目标用户标识无效。
    InvalidIdentifier,
    /// 操作者账号不是 active。
    ActorNotActive,
    /// 操作者没有 system_admin 专属归档权限。
    ArchivePermissionRequired,
    /// 目标账号已不存在。
    TargetNotFound,
    /// 已归档账号不能再次归档或恢复。
    TargetArchived,
    /// 必须先禁用账号，再执行终态归档。
    TargetMustBeDisabled,
    /// 仍存在 active 直属下级，必须先重新指定其直属上级。
    ActiveDirectReportsMustBeReassigned,
    /// 归档后必须仍有至少一名 active system_admin。
    ActiveSystemAdminRequired,
    /// 认证版本已达到整数上限。
    AuthVersionOverflow,
}

/// 根据服务端操作者和目标账号快照判断是否允许执行终态归档。
///
/// 该函数只生成不可变决策，不直接写入数据库。D1 仓储必须在原子批次中再次校验
/// 目标状态、认证版本、操作者权限、直属下级和 active system_admin 数量。
pub fn decide_account_archive(
    actor: AccountArchiveActor,
    target: AccountArchiveTarget,
) -> Result<AccountArchiveDecision, AccountArchivePolicyError> {
    if actor.user_id <= 0 || target.user_id <= 0 || target.auth_version < 0 {
        return Err(AccountArchivePolicyError::InvalidIdentifier);
    }
    if actor.status != UserStatus::Active {
        return Err(AccountArchivePolicyError::ActorNotActive);
    }
    if !actor.can_archive_accounts {
        return Err(AccountArchivePolicyError::ArchivePermissionRequired);
    }
    if target.status == UserStatus::Archived {
        return Err(AccountArchivePolicyError::TargetArchived);
    }
    if target.status != UserStatus::Disabled {
        return Err(AccountArchivePolicyError::TargetMustBeDisabled);
    }
    if target.active_direct_report_count > 0 {
        return Err(AccountArchivePolicyError::ActiveDirectReportsMustBeReassigned);
    }
    if target.active_system_admin_count == 0 {
        return Err(AccountArchivePolicyError::ActiveSystemAdminRequired);
    }

    let new_auth_version = target
        .auth_version
        .checked_add(1)
        .ok_or(AccountArchivePolicyError::AuthVersionOverflow)?;

    Ok(AccountArchiveDecision {
        actor_id: actor.user_id,
        target_user_id: target.user_id,
        previous_auth_version: target.auth_version,
        new_auth_version,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor() -> AccountArchiveActor {
        AccountArchiveActor {
            user_id: 1,
            status: UserStatus::Active,
            can_archive_accounts: true,
        }
    }

    fn target() -> AccountArchiveTarget {
        AccountArchiveTarget {
            user_id: 7,
            status: UserStatus::Disabled,
            auth_version: 4,
            active_direct_report_count: 0,
            active_system_admin_count: 1,
        }
    }

    #[test]
    fn disabled_account_generates_a_versioned_archive_decision() {
        assert_eq!(
            decide_account_archive(actor(), target()),
            Ok(AccountArchiveDecision {
                actor_id: 1,
                target_user_id: 7,
                previous_auth_version: 4,
                new_auth_version: 5,
            })
        );
    }

    #[test]
    fn active_or_pending_account_must_be_disabled_first() {
        for status in [UserStatus::Active, UserStatus::Pending] {
            let mut candidate = target();
            candidate.status = status;
            assert_eq!(
                decide_account_archive(actor(), candidate),
                Err(AccountArchivePolicyError::TargetMustBeDisabled)
            );
        }
    }

    #[test]
    fn archived_account_is_irreversible() {
        let mut candidate = target();
        candidate.status = UserStatus::Archived;
        assert_eq!(
            decide_account_archive(actor(), candidate),
            Err(AccountArchivePolicyError::TargetArchived)
        );
    }

    #[test]
    fn active_direct_reports_must_be_reassigned_before_archive() {
        let mut candidate = target();
        candidate.active_direct_report_count = 1;
        assert_eq!(
            decide_account_archive(actor(), candidate),
            Err(AccountArchivePolicyError::ActiveDirectReportsMustBeReassigned)
        );
    }

    #[test]
    fn archive_requires_a_remaining_active_system_admin() {
        let mut candidate = target();
        candidate.active_system_admin_count = 0;
        assert_eq!(
            decide_account_archive(actor(), candidate),
            Err(AccountArchivePolicyError::ActiveSystemAdminRequired)
        );
    }

    #[test]
    fn archive_requires_an_active_authorized_system_administrator() {
        let mut inactive_actor = actor();
        inactive_actor.status = UserStatus::Disabled;
        assert_eq!(
            decide_account_archive(inactive_actor, target()),
            Err(AccountArchivePolicyError::ActorNotActive)
        );

        let mut unauthorized_actor = actor();
        unauthorized_actor.can_archive_accounts = false;
        assert_eq!(
            decide_account_archive(unauthorized_actor, target()),
            Err(AccountArchivePolicyError::ArchivePermissionRequired)
        );
    }

    #[test]
    fn auth_version_overflow_fails_closed() {
        let mut candidate = target();
        candidate.auth_version = i64::MAX;
        assert_eq!(
            decide_account_archive(actor(), candidate),
            Err(AccountArchivePolicyError::AuthVersionOverflow)
        );
    }
}
