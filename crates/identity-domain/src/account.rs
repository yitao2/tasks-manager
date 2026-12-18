//! 账号创建授权与直属汇报关系规则。

use crate::UserStatus;
use std::collections::{HashMap, HashSet};

/// 可授予新账号的角色。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountRole {
    /// 普通成员。
    Member,
    /// 团队组长。
    TeamLeader,
    /// 团队主管。
    TeamSupervisor,
    /// 团队经理。
    TeamManager,
    /// 系统管理员。
    SystemAdmin,
}

/// 账号管理权限。
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Permission {
    /// 在授权团队创建直属下级账号。
    CreateDirectReport,
    /// 授予直属下级团队主管角色。
    AssignTeamSupervisor,
    /// 授予直属下级团队组长角色。
    AssignTeamLeader,
    /// 授予直属下级团队成员角色。
    AssignTeamMember,
}

/// 带资源范围的权限授予。
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct PermissionGrant {
    /// 被授予的权限。
    pub permission: Permission,
    /// 团队资源范围；账号创建权限必须绑定团队 ID。
    pub team_id: Option<i64>,
}

/// 当前请求的服务端授权上下文。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountActor {
    /// 当前操作者用户 ID。
    pub user_id: i64,
    /// 当前操作者账号状态。
    pub status: UserStatus,
    /// 当前操作者是否具有系统管理员全局角色。
    pub is_system_admin: bool,
    /// 当前操作者具有团队经理角色的团队 ID 集合。
    pub team_manager_team_ids: HashSet<i64>,
    /// 当前操作者具有团队主管角色的团队 ID 集合。
    pub team_supervisor_team_ids: HashSet<i64>,
    /// 当前操作者具有团队组长角色的团队 ID 集合。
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
    /// 用户、团队或上级标识无效。
    InvalidIdentifier,
}

/// 校验账号创建权限并生成服务端可信的账号创建决策。
///
/// 系统管理员可在全局范围创建任意非系统管理员角色；
/// 团队经理、主管、组长只能在自己有效管理的团队中创建直属下一层角色。
/// 团队负责人身份、成员关系和权限授予必须由服务端数据构造，不得来自请求体。
pub fn authorize_account_creation(
    actor: &AccountActor,
    command: &CreateAccountCommand,
    active_team_ids: &HashSet<i64>,
    active_user_ids: &HashSet<i64>,
) -> Result<CreateAccountDecision, AccountPolicyError> {
    if actor.user_id <= 0
        || command.team_id.is_some_and(|id| id <= 0)
        || command.requested_manager_id.is_some_and(|id| id <= 0)
    {
        return Err(AccountPolicyError::InvalidIdentifier);
    }
    if actor.status != UserStatus::Active {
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
        if command.requested_role != AccountRole::Member && command.team_id.is_none() {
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

    let team_id = command
        .team_id
        .ok_or(AccountPolicyError::TargetTeamRequired)?;
    if !active_team_ids.contains(&team_id) {
        return Err(AccountPolicyError::TargetTeamNotActive);
    }
    if !actor.active_team_member_team_ids.contains(&team_id) {
        return Err(AccountPolicyError::TeamMembershipRequired);
    }

    let (assign_permission, role) = if actor.team_manager_team_ids.contains(&team_id) {
        (Permission::AssignTeamSupervisor, AccountRole::TeamSupervisor)
    } else if actor.team_supervisor_team_ids.contains(&team_id) {
        (Permission::AssignTeamLeader, AccountRole::TeamLeader)
    } else if actor.team_leader_team_ids.contains(&team_id) {
        (Permission::AssignTeamMember, AccountRole::Member)
    } else {
        return Err(AccountPolicyError::TeamScopeDenied);
    };
    let create_grant = PermissionGrant {
        permission: Permission::CreateDirectReport,
        team_id: Some(team_id),
    };
    let assign_grant = PermissionGrant {
        permission: assign_permission,
        team_id: Some(team_id),
    };
    if !actor.permissions.contains(&create_grant) || !actor.permissions.contains(&assign_grant) {
        return Err(AccountPolicyError::PermissionDenied);
    }
    if command.requested_role != role {
        return Err(AccountPolicyError::RoleNotAssignable);
    }
    if command
        .requested_manager_id
        .is_some_and(|manager_id| manager_id != actor.user_id)
    {
        return Err(AccountPolicyError::ManagerOverrideForbidden);
    }
    Ok(CreateAccountDecision {
        manager_id: Some(actor.user_id),
        role,
        team_id: Some(team_id),
    })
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

/// 校验修改直属上级后不会形成汇报关系环。
///
/// manager_by_user 必须包含当前公司内的用户及其现有直属上级关系。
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

#[cfg(test)]
mod tests {
    use super::*;

    fn active_teams() -> HashSet<i64> {
        HashSet::from([10, 20])
    }

    fn active_users() -> HashSet<i64> {
        HashSet::from([1, 2, 3])
    }

    fn team_leader() -> AccountActor {
        AccountActor {
            user_id: 2,
            status: UserStatus::Active,
            is_system_admin: false,
            team_manager_team_ids: HashSet::new(),
            team_supervisor_team_ids: HashSet::new(),
            team_leader_team_ids: HashSet::from([10]),
            active_team_member_team_ids: HashSet::from([10]),
            permissions: HashSet::from([
                PermissionGrant {
                    permission: Permission::CreateDirectReport,
                    team_id: Some(10),
                },
                PermissionGrant {
                    permission: Permission::AssignTeamMember,
                    team_id: Some(10),
                },
            ]),
        }
    }

    fn team_supervisor() -> AccountActor {
        let mut actor = team_leader();
        actor.team_leader_team_ids.clear();
        actor.team_supervisor_team_ids = HashSet::from([10]);
        actor.permissions.insert(PermissionGrant {
            permission: Permission::AssignTeamLeader,
            team_id: Some(10),
        });
        actor
    }

    fn team_manager() -> AccountActor {
        let mut actor = team_leader();
        actor.team_leader_team_ids.clear();
        actor.team_manager_team_ids = HashSet::from([10]);
        actor.permissions.insert(PermissionGrant {
            permission: Permission::AssignTeamSupervisor,
            team_id: Some(10),
        });
        actor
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
        .unwrap();
        assert_eq!(decision.manager_id, Some(2));
        assert_eq!(decision.role, AccountRole::Member);
        assert_eq!(decision.team_id, Some(10));
    }

    #[test]
    fn team_leader_must_be_an_active_member_and_have_scoped_permission() {
        let mut actor = team_leader();
        actor.active_team_member_team_ids.clear();
        assert_eq!(
            authorize_account_creation(&actor, &command(), &active_teams(), &active_users()),
            Err(AccountPolicyError::TeamMembershipRequired)
        );

        let mut actor = team_leader();
        actor.permissions.clear();
        assert_eq!(
            authorize_account_creation(&actor, &command(), &active_teams(), &active_users()),
            Err(AccountPolicyError::PermissionDenied)
        );
    }

    #[test]
    fn team_leader_cannot_create_outside_managed_team_or_escalate_role() {
        let mut request = command();
        request.team_id = Some(20);
        assert_eq!(
            authorize_account_creation(&team_leader(), &request, &active_teams(), &active_users()),
            Err(AccountPolicyError::TeamScopeDenied)
        );

        let mut request = command();
        request.requested_role = AccountRole::TeamLeader;
        assert_eq!(
            authorize_account_creation(&team_leader(), &request, &active_teams(), &active_users()),
            Err(AccountPolicyError::RoleNotAssignable)
        );
    }

    #[test]
    fn team_leader_cannot_override_direct_manager() {
        let mut request = command();
        request.requested_manager_id = Some(3);
        assert_eq!(
            authorize_account_creation(&team_leader(), &request, &active_teams(), &active_users()),
            Err(AccountPolicyError::ManagerOverrideForbidden)
        );
    }

    #[test]
    fn management_chain_can_create_only_the_immediate_next_level() {
        let mut request = command();
        request.requested_role = AccountRole::TeamSupervisor;
        let manager = authorize_account_creation(
            &team_manager(),
            &request,
            &active_teams(),
            &active_users(),
        ).unwrap();
        assert_eq!(manager.role, AccountRole::TeamSupervisor);
        assert_eq!(manager.manager_id, Some(2));

        request.requested_role = AccountRole::TeamLeader;
        let supervisor = authorize_account_creation(
            &team_supervisor(),
            &request,
            &active_teams(),
            &active_users(),
        ).unwrap();
        assert_eq!(supervisor.role, AccountRole::TeamLeader);

        request.requested_role = AccountRole::Member;
        let leader = authorize_account_creation(
            &team_leader(),
            &request,
            &active_teams(),
            &active_users(),
        ).unwrap();
        assert_eq!(leader.role, AccountRole::Member);
    }

    #[test]
    fn manager_cannot_skip_a_level_or_create_a_peer() {
        let mut request = command();
        request.requested_role = AccountRole::TeamLeader;
        assert_eq!(
            authorize_account_creation(
                &team_manager(),
                &request,
                &active_teams(),
                &active_users(),
            ),
            Err(AccountPolicyError::RoleNotAssignable)
        );
        request.requested_role = AccountRole::TeamSupervisor;
        assert_eq!(
            authorize_account_creation(
                &team_supervisor(),
                &request,
                &active_teams(),
                &active_users(),
            ),
            Err(AccountPolicyError::RoleNotAssignable)
        );
    }

    #[test]
    fn system_admin_can_create_team_leader_but_not_another_system_admin() {
        let actor = AccountActor {
            user_id: 1,
            status: UserStatus::Active,
            is_system_admin: true,
            team_manager_team_ids: HashSet::new(),
            team_supervisor_team_ids: HashSet::new(),
            team_leader_team_ids: HashSet::new(),
            active_team_member_team_ids: HashSet::new(),
            permissions: HashSet::new(),
        };
        let mut request = command();
        request.requested_role = AccountRole::TeamLeader;
        let decision =
            authorize_account_creation(&actor, &request, &active_teams(), &active_users()).unwrap();
        assert_eq!(decision.role, AccountRole::TeamLeader);

        let mut request = command();
        request.requested_role = AccountRole::SystemAdmin;
        assert_eq!(
            authorize_account_creation(&actor, &request, &active_teams(), &active_users()),
            Err(AccountPolicyError::SystemAdminRequiresDedicatedFlow)
        );
    }

    #[test]
    fn manager_change_rejects_cycles_and_unknown_users() {
        let manager_by_user = HashMap::from([(1, None), (2, Some(1)), (3, Some(2)), (4, Some(1))]);
        assert_eq!(
            validate_manager_change(1, Some(3), &manager_by_user),
            Err(ManagerRelationError::CycleDetected)
        );
        assert_eq!(
            validate_manager_change(3, Some(4), &manager_by_user),
            Ok(())
        );
        assert_eq!(
            validate_manager_change(9, Some(1), &manager_by_user),
            Err(ManagerRelationError::UnknownUser)
        );
        assert_eq!(
            validate_manager_change(3, Some(99), &manager_by_user),
            Err(ManagerRelationError::UnknownManager)
        );
    }
}
