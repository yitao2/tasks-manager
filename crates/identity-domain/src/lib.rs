//! TeamWork 身份与会话领域规则。
//!
//! 本 crate 只定义账号生命周期和 Session 有效性，不依赖密码 KDF、Workers、D1 或 UI。

/// 账号创建授权与汇报关系领域规则。
pub mod account;
/// 账号终态归档的领域规则。
pub mod account_archive;
/// 账号禁用与启用的生命周期状态转换规则。
pub mod account_status;
/// 基于 RBAC 资源范围的权限判定。
pub mod authorization;
/// 限时、单层级且不可转授的权限代理规则。
pub mod delegation;

/// 用户账号生命周期状态。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UserStatus {
    /// 账号已创建，等待首次登录或修改初始密码。
    Pending,
    /// 账号正常启用。
    Active,
    /// 账号已禁用，不能登录或访问业务资源。
    Disabled,
    /// 账号已终态归档，不可登录或恢复；仅保留历史业务关联。
    Archived,
}

/// Session 允许访问的接口类别。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionPurpose {
    /// 普通业务接口。
    BusinessApi,
    /// 首次登录或密码重置后的改密接口。
    ChangePassword,
}

/// 持久化的登录会话记录。
///
/// token_hash 只能保存原始 Token 的密码学摘要，不得保存原始 Token。
#[derive(Clone, Eq, PartialEq)]
pub struct SessionRecord {
    /// 会话主键。
    pub id: i64,
    /// 会话所属用户 ID。
    pub user_id: i64,
    /// 原始 Token 的密码学摘要。
    pub token_hash: [u8; 32],
    /// 创建会话时的用户认证版本。
    pub auth_version: i64,
    /// 会话过期时间，UTC Unix 毫秒。
    pub expires_at: i64,
    /// 撤销时间；未撤销时为空。
    pub revoked_at: Option<i64>,
    /// 创建时间，UTC Unix 毫秒。
    pub created_at: i64,
    /// 最近使用时间，UTC Unix 毫秒。
    pub last_seen_at: Option<i64>,
}

/// 校验 Session 时读取的用户认证状态。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UserAuthState {
    /// 当前账号状态。
    pub status: UserStatus,
    /// 当前用户认证版本。
    pub auth_version: i64,
    /// 是否必须先修改密码。
    pub force_password_reset: bool,
}

/// Session 有效性校验失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionValidationError {
    /// 会话标识或用户标识无效。
    InvalidIdentifier,
    /// 会话已撤销。
    Revoked,
    /// 会话已过期。
    Expired,
    /// 用户已禁用或归档。
    UserInactive,
    /// 用户认证版本变化，旧会话失效。
    AuthVersionMismatch,
    /// 用户必须先完成密码修改。
    PasswordResetRequired,
}

/// 校验 Session 是否可访问指定类别的接口。
///
/// 对普通业务接口，pending 用户或 force_password_reset 用户只能访问改密接口。
/// 用户禁用、归档、认证版本变化、会话撤销或过期均立即拒绝。
pub fn validate_session(
    session: &SessionRecord,
    user: UserAuthState,
    now: i64,
    purpose: SessionPurpose,
) -> Result<(), SessionValidationError> {
    if session.id <= 0 || session.user_id <= 0 || now < 0 {
        return Err(SessionValidationError::InvalidIdentifier);
    }
    if session.revoked_at.is_some() {
        return Err(SessionValidationError::Revoked);
    }
    if session.expires_at <= now {
        return Err(SessionValidationError::Expired);
    }
    if matches!(user.status, UserStatus::Disabled | UserStatus::Archived) {
        return Err(SessionValidationError::UserInactive);
    }
    if session.auth_version != user.auth_version {
        return Err(SessionValidationError::AuthVersionMismatch);
    }
    if purpose == SessionPurpose::BusinessApi
        && (user.status == UserStatus::Pending || user.force_password_reset)
    {
        return Err(SessionValidationError::PasswordResetRequired);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> SessionRecord {
        SessionRecord {
            id: 10,
            user_id: 7,
            token_hash: [9; 32],
            auth_version: 3,
            expires_at: 10_000,
            revoked_at: None,
            created_at: 1_000,
            last_seen_at: None,
        }
    }

    fn active_user() -> UserAuthState {
        UserAuthState {
            status: UserStatus::Active,
            auth_version: 3,
            force_password_reset: false,
        }
    }

    #[test]
    fn active_user_can_use_business_session() {
        assert_eq!(
            validate_session(
                &session(),
                active_user(),
                2_000,
                SessionPurpose::BusinessApi
            ),
            Ok(())
        );
    }

    #[test]
    fn revoked_and_expired_sessions_are_rejected() {
        let mut revoked = session();
        revoked.revoked_at = Some(1_500);
        assert_eq!(
            validate_session(&revoked, active_user(), 2_000, SessionPurpose::BusinessApi),
            Err(SessionValidationError::Revoked)
        );
        assert_eq!(
            validate_session(
                &session(),
                active_user(),
                10_000,
                SessionPurpose::BusinessApi
            ),
            Err(SessionValidationError::Expired)
        );
    }

    #[test]
    fn disabled_and_archived_users_are_rejected() {
        for status in [UserStatus::Disabled, UserStatus::Archived] {
            let user = UserAuthState {
                status,
                ..active_user()
            };
            assert_eq!(
                validate_session(&session(), user, 2_000, SessionPurpose::BusinessApi),
                Err(SessionValidationError::UserInactive)
            );
        }
    }

    #[test]
    fn auth_version_change_invalidates_existing_sessions() {
        let user = UserAuthState {
            auth_version: 4,
            ..active_user()
        };
        assert_eq!(
            validate_session(&session(), user, 2_000, SessionPurpose::BusinessApi),
            Err(SessionValidationError::AuthVersionMismatch)
        );
    }

    #[test]
    fn pending_and_forced_reset_users_only_access_change_password() {
        let pending = UserAuthState {
            status: UserStatus::Pending,
            ..active_user()
        };
        assert_eq!(
            validate_session(&session(), pending, 2_000, SessionPurpose::BusinessApi),
            Err(SessionValidationError::PasswordResetRequired)
        );
        assert_eq!(
            validate_session(&session(), pending, 2_000, SessionPurpose::ChangePassword),
            Ok(())
        );

        let forced = UserAuthState {
            force_password_reset: true,
            ..active_user()
        };
        assert_eq!(
            validate_session(&session(), forced, 2_000, SessionPurpose::BusinessApi),
            Err(SessionValidationError::PasswordResetRequired)
        );
        assert_eq!(
            validate_session(&session(), forced, 2_000, SessionPurpose::ChangePassword),
            Ok(())
        );
    }

    #[test]
    fn invalid_identifiers_and_negative_time_are_rejected() {
        let mut invalid = session();
        invalid.user_id = 0;
        assert_eq!(
            validate_session(&invalid, active_user(), 2_000, SessionPurpose::BusinessApi),
            Err(SessionValidationError::InvalidIdentifier)
        );
        assert_eq!(
            validate_session(&session(), active_user(), -1, SessionPurpose::BusinessApi),
            Err(SessionValidationError::InvalidIdentifier)
        );
    }
}
