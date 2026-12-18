//! TeamWork 账号创建与汇报关系的纯 Rust 领域规则。
//!
//! 本 crate 不依赖 Workers、D1、密码 KDF 或 UI。

use std::collections::{HashMap, HashSet};

/// 账号生命周期状态。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountStatus {
    /// 等待首次登录或修改初始密码。
    Pending,
    /// 可以正常使用。
    Active,
    /// 已禁用，不能登录或执行管理操作。
    Disabled,
    /// 已归档，保留历史但不能登录。
    Archived,
}

/// 可授予新账号的角色。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountRole {
    /// 普通成员。
    Member,
    /// 团队负责人。
    TeamLeader,
    /// 系统管理员。
    SystemAdmin,
}

/// 账号管理权限。
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Permission {
    /// 在授权团队创建直属普通成员账号。
    CreateDirectReport,
}

/// 带资源范围的权限授予。
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct PermissionGrant {
    /// 被授予的权限。
    pub permission: Permission,
    /// 团队资源范围；当前账号创建权限必须绑定团队 ID。
    pub team_id: Option<i64>,
}

/// 当前请求的服务端授权上下文。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountActor {
    /// 当前操作者用户 ID。
    pub user_id: i64,
    /// 当前操作者账号状态。
    pub status: AccountStatus,
    /// 当前操作者是否具有系统管理员全局角色。
    pub is_system_admin: bool,
    /// 当前操作者具有团队负责人角色的团队 ID 集合。
    pub team_leader_team_ids: HashSet<i64>,
    /// 当前操作者仍是有效成员的团队 ID 集合。
    pub active_team_member_team_ids: HashSet<i64>,
    /// 当前操作者被明确授予的权限集合。
    pub permissions: HashSet<PermissionGrant>,
}

/// 创建账号命令。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CreateAccountCommand {
    /// 新账号用户名。
    pub username: String,
    /// 新账号显示名称。
    pub display_name: String,
    /// 新账号加入的团队 ID；系统管理员可留空。
    pub team_id: Option<i64>,
    /// 请求体尝试指定的直属上级；团队负责人不得指定其他人。
    pub requested_manager_id: Option<i64>,
    /// 请求体尝试授予的新账号角色。
    pub requested_role: AccountRole,
}

/// 服务端授权后生成的账号创建决策。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CreateAccountDecision {
    /// 新账号直属上级，由服务端确定。
    pub manager_id: Option<i64>,
    /// 最终授予的新账号角色。
    pub role: AccountRole,
    /// 新账号加入的团队。
    pub team_id: Option<i64>,
}

/// 校验账号创建权限并生成服务端可信的账号创建决策。
pub fn authorize_account_creation(
    actor: &AccountActor,
    command: &CreateAccountCommand,
    active_team_ids: &HashSet<i64>,
    active_user_ids: &HashSet<i64>,
) -> Result<CreateAccountDecision, AccountPolicyError> {
    if actor.status != AccountStatus::Active {
        return Err(AccountPolicyError::ActorNotActive);
    }

    if command.username.trim().is_empty() {
        return Err(AccountPolicyError::EmptyUsername);
    }

    if command.display_name.trim().is_empty() {
        return Err(AccountPolicyError::EmptyDisplayName);
    }

    if actor.is_system_admin {
        if command.requested_role == AccountRole::SystemAdmin {
            return Err(AccountPolicyError::SystemAdminRequiresDedicatedFlow);
        }
        if command.requested_role == AccountRole::TeamLeader && command.team_id.is_none() {
            return Err(AccountPolicyError::TargetTeamRequired);
        }
        if let Some(team_id) = command.team_id {
            if !active_team_ids.contains(&team_id) {
                return Err(AccountPolicyError::TargetTeamNotActive);
            }
        }
        if let Some(manager_id) = command.requested_manager_id {
            if !active_user_ids.contains(&manager_id) {
                return Err(AccountPolicyError::TargetManagerNotActive);
            }
        }
        return Ok(CreateAccountDecision {
            manager_id: command.requested_manager_id,
            role: command.requested_role,
            team_id: command.team_id,
        });
    }

    if command.requested_role != AccountRole::Member {
        return Err(AccountPolicyError::RoleNotAssignable);
    }
    let team_id = command
        .team_id
        .ok_or(AccountPolicyError::TargetTeamRequired)?;
    if !active_team_ids.contains(&team_id) {
        return Err(AccountPolicyError::TargetTeamNotActive);
    }
    if !actor.team_leader_team_ids.contains(&team_id) {
        return Err(AccountPolicyError::TeamScopeDenied);
    }
    if !actor.active_team_member_team_ids.contains(&team_id) {
        return Err(AccountPolicyError::TeamMembershipRequired);
    }
    let permission_grant = PermissionGrant {
        permission: Permission::CreateDirectReport,
        team_id: Some(team_id),
    };
    if !actor.permissions.contains(&permission_grant) {
        return Err(AccountPolicyError::PermissionDenied);
    }
    if command
        .requested_manager_id
        .is_some_and(|manager_id| manager_id != actor.user_id)
    {
        return Err(AccountPolicyError::ManagerOverrideForbidden);
    }
    Ok(CreateAccountDecision {
        manager_id: Some(actor.user_id),
        role: AccountRole::Member,
        team_id: Some(team_id),
    })
}

/// 校验修改直属上级后不会形成汇报关系环。
///
/// 参数 manager_by_user 必须包含当前公司内的用户及其现有直属上级关系。
pub fn validate_manager_change(
    user_id: i64,
    proposed_manager_id: Option<i64>,
    manager_by_user: &HashMap<i64, Option<i64>>,
) -> Result<(), ManagerRelationError> {
    if !manager_by_user.contains_key(&user_id) {
        return Err(ManagerRelationError::UnknownUser);
    }

    let Some(mut current) = proposed_manager_id else {
        return Ok(());
    };

    let mut visited = HashSet::new();
    loop {
        if current == user_id {
            return Err(ManagerRelationError::CycleDetected);
        }

        if !visited.insert(current) {
            return Err(ManagerRelationError::ExistingCycle);
        }

        let Some(manager_id) = manager_by_user.get(&current) else {
            return Err(ManagerRelationError::UnknownManager);
        };

        match manager_id {
            Some(next) => current = *next,
            None => return Ok(()),
        }
    }
}

/// 会话允许访问的接口类别。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionPurpose {
    /// 普通业务接口。
    BusinessApi,
    /// 首次登录或密码重置后的改密接口。
    ChangePassword,
}

/// 持久化的登录会话记录；只保存 TokenHash，不保存原始 Token。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionRecord {
    /// 会话主键。
    pub id: i64,
    /// 会话所属用户 ID。
    pub user_id: i64,
    /// 原始 Token 的密码学哈希。
    pub token_hash: String,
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

/// 校验会话时读取的用户认证状态。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UserAuthState {
    /// 当前账号状态。
    pub status: AccountStatus,
    /// 当前用户认证版本。
    pub auth_version: i64,
    /// 是否必须先修改密码。
    pub force_password_reset: bool,
}

/// 校验 Session 是否可访问指定类别的接口。
pub fn validate_session(
    session: &SessionRecord,
    user: UserAuthState,
    now: i64,
    purpose: SessionPurpose,
) -> Result<(), SessionValidationError> {
    if session.revoked_at.is_some() {
        return Err(SessionValidationError::Revoked);
    }

    if session.expires_at <= now {
        return Err(SessionValidationError::Expired);
    }

    if matches!(
        user.status,
        AccountStatus::Disabled | AccountStatus::Archived
    ) {
        return Err(SessionValidationError::UserInactive);
    }

    if session.auth_version != user.auth_version {
        return Err(SessionValidationError::AuthVersionMismatch);
    }

    if purpose == SessionPurpose::BusinessApi
        && (user.status == AccountStatus::Pending || user.force_password_reset)
    {
        return Err(SessionValidationError::PasswordResetRequired);
    }

    Ok(())
}

/// Session 校验失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionValidationError {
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

/// 账号创建授权失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountPolicyError {
    /// 操作者账号不是 active。
    ActorNotActive,
    /// 用户名不能为空。
    EmptyUsername,
    /// 显示名称不能为空。
    EmptyDisplayName,
    /// 当前操作者没有账号创建权限。
    PermissionDenied,
    /// 目标团队必须明确指定。
    TargetTeamRequired,
    /// 目标团队不存在或不是 active。
    TargetTeamNotActive,
    /// 操作者不是目标团队的有效成员。
    TeamMembershipRequired,
    /// 操作者没有目标团队的管理范围。
    TeamScopeDenied,
    /// 团队负责人不能指定其他直属上级。
    ManagerOverrideForbidden,
    /// 当前操作者不能授予请求的角色。
    RoleNotAssignable,
    /// 系统管理员角色必须走专门的高权限流程。
    SystemAdminRequiresDedicatedFlow,
    /// 指定的直属上级不是 active 用户。
    TargetManagerNotActive,
}

/// 汇报关系校验失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ManagerRelationError {
    /// 当前用户不存在。
    UnknownUser,
    /// 指定的直属上级不存在。
    UnknownManager,
    /// 新关系会形成循环。
    CycleDetected,
    /// 现有汇报关系已经存在循环。
    ExistingCycle,
}

#[cfg(test)]
mod tests {
    use super::{
        AccountActor, AccountPolicyError, AccountRole, AccountStatus, CreateAccountCommand,
        ManagerRelationError, Permission, PermissionGrant, authorize_account_creation,
        validate_manager_change,
    };
    use std::collections::{HashMap, HashSet};

    fn active_teams() -> HashSet<i64> {
        HashSet::from([10, 20])
    }

    fn active_users() -> HashSet<i64> {
        HashSet::from([1, 2, 3])
    }

    fn team_leader() -> AccountActor {
        AccountActor {
            user_id: 2,
            status: AccountStatus::Active,
            is_system_admin: false,
            team_leader_team_ids: HashSet::from([10]),
            active_team_member_team_ids: HashSet::from([10]),
            permissions: HashSet::from([PermissionGrant {
                permission: Permission::CreateDirectReport,
                team_id: Some(10),
            }]),
        }
    }

    fn command() -> CreateAccountCommand {
        CreateAccountCommand {
            username: "new.member".to_owned(),
            display_name: "新成员".to_owned(),
            team_id: Some(10),
            requested_manager_id: None,
            requested_role: AccountRole::Member,
        }
    }

    #[test]
    fn team_leader_can_create_only_a_direct_member_in_managed_team() {
        let decision = authorize_account_creation(
            &team_leader(),
            &command(),
            &active_teams(),
            &active_users(),
        )
        .expect("授权团队负责人应能创建直属普通成员");

        assert_eq!(decision.manager_id, Some(2));
        assert_eq!(decision.role, AccountRole::Member);
        assert_eq!(decision.team_id, Some(10));
    }

    #[test]
    fn team_leader_must_be_an_active_member_of_the_target_team() {
        let mut actor = team_leader();
        actor.active_team_member_team_ids.clear();

        assert_eq!(
            authorize_account_creation(&actor, &command(), &active_teams(), &active_users()),
            Err(AccountPolicyError::TeamMembershipRequired)
        );
    }

    #[test]
    fn team_leader_cannot_create_outside_managed_team() {
        let mut request = command();
        request.team_id = Some(20);

        assert_eq!(
            authorize_account_creation(&team_leader(), &request, &active_teams(), &active_users()),
            Err(AccountPolicyError::TeamScopeDenied)
        );
    }

    #[test]
    fn team_leader_cannot_escalate_role_or_manager() {
        let mut request = command();
        request.requested_role = AccountRole::TeamLeader;
        assert_eq!(
            authorize_account_creation(&team_leader(), &request, &active_teams(), &active_users()),
            Err(AccountPolicyError::RoleNotAssignable)
        );

        let mut request = command();
        request.requested_manager_id = Some(3);
        assert_eq!(
            authorize_account_creation(&team_leader(), &request, &active_teams(), &active_users()),
            Err(AccountPolicyError::ManagerOverrideForbidden)
        );
    }

    #[test]
    fn direct_report_permission_must_match_the_target_team_scope() {
        let mut actor = team_leader();
        actor.team_leader_team_ids = HashSet::from([10, 20]);
        actor.active_team_member_team_ids = HashSet::from([10, 20]);
        let mut request = command();
        request.team_id = Some(20);

        assert_eq!(
            authorize_account_creation(&actor, &request, &active_teams(), &active_users()),
            Err(AccountPolicyError::PermissionDenied)
        );
    }

    #[test]
    fn team_leader_requires_explicit_create_permission() {
        let mut actor = team_leader();
        actor.permissions.clear();

        assert_eq!(
            authorize_account_creation(&actor, &command(), &active_teams(), &active_users()),
            Err(AccountPolicyError::PermissionDenied)
        );
    }

    #[test]
    fn non_team_leader_cannot_create_login_accounts() {
        let actor = AccountActor {
            user_id: 3,
            status: AccountStatus::Active,
            is_system_admin: false,
            team_leader_team_ids: HashSet::new(),
            active_team_member_team_ids: HashSet::new(),
            permissions: HashSet::new(),
        };
        assert_eq!(
            authorize_account_creation(&actor, &command(), &active_teams(), &active_users()),
            Err(AccountPolicyError::TeamScopeDenied)
        );
    }

    #[test]
    fn inactive_actor_cannot_create_accounts() {
        let mut actor = team_leader();
        actor.status = AccountStatus::Disabled;

        assert_eq!(
            authorize_account_creation(&actor, &command(), &active_teams(), &active_users()),
            Err(AccountPolicyError::ActorNotActive)
        );
    }

    #[test]
    fn system_admin_can_create_member_and_team_leader_but_not_admin_via_regular_flow() {
        let actor = AccountActor {
            user_id: 1,
            status: AccountStatus::Active,
            is_system_admin: true,
            team_leader_team_ids: HashSet::new(),
            active_team_member_team_ids: HashSet::new(),
            permissions: HashSet::new(),
        };

        let mut request = command();
        request.requested_role = AccountRole::TeamLeader;
        assert_eq!(
            authorize_account_creation(&actor, &request, &active_teams(), &active_users())
                .expect("系统管理员应能创建团队负责人")
                .role,
            AccountRole::TeamLeader
        );

        request.requested_role = AccountRole::SystemAdmin;
        assert_eq!(
            authorize_account_creation(&actor, &request, &active_teams(), &active_users()),
            Err(AccountPolicyError::SystemAdminRequiresDedicatedFlow)
        );
    }

    #[test]
    fn system_admin_cannot_create_team_leader_without_team_scope() {
        let actor = AccountActor {
            user_id: 1,
            status: AccountStatus::Active,
            is_system_admin: true,
            team_leader_team_ids: HashSet::new(),
            active_team_member_team_ids: HashSet::new(),
            permissions: HashSet::new(),
        };
        let mut request = command();
        request.team_id = None;
        request.requested_role = AccountRole::TeamLeader;

        assert_eq!(
            authorize_account_creation(&actor, &request, &active_teams(), &active_users()),
            Err(AccountPolicyError::TargetTeamRequired)
        );
    }

    #[test]
    fn system_admin_must_choose_active_team_and_manager() {
        let actor = AccountActor {
            user_id: 1,
            status: AccountStatus::Active,
            is_system_admin: true,
            team_leader_team_ids: HashSet::new(),
            active_team_member_team_ids: HashSet::new(),
            permissions: HashSet::new(),
        };

        let mut request = command();
        request.team_id = Some(99);
        assert_eq!(
            authorize_account_creation(&actor, &request, &active_teams(), &active_users()),
            Err(AccountPolicyError::TargetTeamNotActive)
        );

        let mut request = command();
        request.requested_manager_id = Some(99);
        assert_eq!(
            authorize_account_creation(&actor, &request, &active_teams(), &active_users()),
            Err(AccountPolicyError::TargetManagerNotActive)
        );
    }

    fn session_record() -> super::SessionRecord {
        super::SessionRecord {
            id: 1,
            user_id: 10,
            token_hash: "synthetic-token-hash".to_owned(),
            auth_version: 3,
            expires_at: 10_000,
            revoked_at: None,
            created_at: 1,
            last_seen_at: None,
        }
    }

    fn active_auth_state() -> super::UserAuthState {
        super::UserAuthState {
            status: AccountStatus::Active,
            auth_version: 3,
            force_password_reset: false,
        }
    }

    #[test]
    fn session_validation_rejects_revoked_expired_inactive_and_stale_sessions() {
        use super::{SessionPurpose, SessionValidationError, validate_session};

        let mut session = session_record();
        session.revoked_at = Some(100);
        assert_eq!(
            validate_session(
                &session,
                active_auth_state(),
                200,
                SessionPurpose::BusinessApi
            ),
            Err(SessionValidationError::Revoked)
        );

        let mut session = session_record();
        session.expires_at = 200;
        assert_eq!(
            validate_session(
                &session,
                active_auth_state(),
                200,
                SessionPurpose::BusinessApi
            ),
            Err(SessionValidationError::Expired)
        );

        let mut user = active_auth_state();
        user.status = AccountStatus::Disabled;
        assert_eq!(
            validate_session(&session_record(), user, 100, SessionPurpose::BusinessApi),
            Err(SessionValidationError::UserInactive)
        );

        let mut user = active_auth_state();
        user.auth_version += 1;
        assert_eq!(
            validate_session(&session_record(), user, 100, SessionPurpose::BusinessApi),
            Err(SessionValidationError::AuthVersionMismatch)
        );
    }

    #[test]
    fn pending_or_reset_required_users_can_only_access_password_change() {
        use super::{SessionPurpose, SessionValidationError, validate_session};

        let mut user = active_auth_state();
        user.status = AccountStatus::Pending;
        user.force_password_reset = true;
        assert_eq!(
            validate_session(&session_record(), user, 100, SessionPurpose::BusinessApi),
            Err(SessionValidationError::PasswordResetRequired)
        );
        assert_eq!(
            validate_session(&session_record(), user, 100, SessionPurpose::ChangePassword),
            Ok(())
        );

        user.status = AccountStatus::Active;
        assert_eq!(
            validate_session(&session_record(), user, 100, SessionPurpose::BusinessApi),
            Err(SessionValidationError::PasswordResetRequired)
        );
        assert_eq!(
            validate_session(&session_record(), user, 100, SessionPurpose::ChangePassword),
            Ok(())
        );
    }

    #[test]
    fn manager_change_rejects_self_and_descendant_cycles() {
        let graph = HashMap::from([(1, None), (2, Some(1)), (3, Some(2)), (4, Some(1))]);

        assert_eq!(
            validate_manager_change(2, Some(2), &graph),
            Err(ManagerRelationError::CycleDetected)
        );
        assert_eq!(
            validate_manager_change(1, Some(3), &graph),
            Err(ManagerRelationError::CycleDetected)
        );
        assert_eq!(validate_manager_change(3, Some(4), &graph), Ok(()));
        assert_eq!(validate_manager_change(3, None, &graph), Ok(()));
    }

    #[test]
    fn manager_change_rejects_unknown_users_and_existing_cycles() {
        let graph = HashMap::from([(1, Some(2)), (2, Some(1)), (3, None)]);

        assert_eq!(
            validate_manager_change(1, Some(9), &graph),
            Err(ManagerRelationError::UnknownManager)
        );
        assert_eq!(
            validate_manager_change(3, Some(9), &graph),
            Err(ManagerRelationError::UnknownManager)
        );
        assert_eq!(
            validate_manager_change(3, Some(1), &graph),
            Err(ManagerRelationError::ExistingCycle)
        );
        assert_eq!(
            validate_manager_change(9, Some(1), &graph),
            Err(ManagerRelationError::UnknownUser)
        );
    }
}
