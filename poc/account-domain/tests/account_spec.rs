use std::collections::{HashMap, HashSet};
use teamwork_account_domain::{
    AccountActor, AccountPolicyError, AccountRole, AccountStatus, CreateAccountCommand,
    ManagerRelationError, Permission, PermissionGrant, authorize_account_creation,
    validate_manager_change,
};

fn team_leader() -> AccountActor {
    AccountActor {
        user_id: 20,
        status: AccountStatus::Active,
        is_system_admin: false,
        team_leader_team_ids: HashSet::from([100]),
        active_team_member_team_ids: HashSet::from([100]),
        permissions: HashSet::from([PermissionGrant {
            permission: Permission::CreateDirectReport,
            team_id: Some(100),
        }]),
    }
}

fn command() -> CreateAccountCommand {
    CreateAccountCommand {
        username: "new.employee".to_owned(),
        display_name: "新员工".to_owned(),
        team_id: Some(100),
        requested_manager_id: None,
        requested_role: AccountRole::Member,
    }
}

#[test]
fn team_leader_creation_forces_direct_manager_and_member_role() {
    let decision = authorize_account_creation(
        &team_leader(),
        &command(),
        &HashSet::from([100]),
        &HashSet::from([10, 20, 30]),
    )
    .expect("authorized team leader should create a direct member");

    assert_eq!(decision.manager_id, Some(20));
    assert_eq!(decision.role, AccountRole::Member);
    assert_eq!(decision.team_id, Some(100));
}

#[test]
fn team_leader_cannot_choose_another_manager_or_management_role() {
    let mut request = command();
    request.requested_manager_id = Some(30);
    assert_eq!(
        authorize_account_creation(
            &team_leader(),
            &request,
            &HashSet::from([100]),
            &HashSet::from([10, 20, 30]),
        ),
        Err(AccountPolicyError::ManagerOverrideForbidden)
    );

    request.requested_manager_id = None;
    request.requested_role = AccountRole::SystemAdmin;
    assert_eq!(
        authorize_account_creation(
            &team_leader(),
            &request,
            &HashSet::from([100]),
            &HashSet::from([10, 20, 30]),
        ),
        Err(AccountPolicyError::RoleNotAssignable)
    );
}

#[test]
fn team_leader_must_be_an_active_member_of_the_target_team() {
    let mut actor = team_leader();
    actor.active_team_member_team_ids.clear();

    assert_eq!(
        authorize_account_creation(
            &actor,
            &command(),
            &HashSet::from([100]),
            &HashSet::from([10, 20, 30]),
        ),
        Err(AccountPolicyError::TeamMembershipRequired)
    );
}

#[test]
fn team_scope_and_explicit_permission_are_both_required() {
    let mut request = command();
    request.team_id = Some(200);
    assert_eq!(
        authorize_account_creation(
            &team_leader(),
            &request,
            &HashSet::from([100, 200]),
            &HashSet::from([10, 20, 30]),
        ),
        Err(AccountPolicyError::TeamScopeDenied)
    );

    let mut actor = team_leader();
    actor.permissions.clear();
    request.team_id = Some(100);
    assert_eq!(
        authorize_account_creation(
            &actor,
            &request,
            &HashSet::from([100]),
            &HashSet::from([10, 20, 30]),
        ),
        Err(AccountPolicyError::PermissionDenied)
    );

    let mut actor = team_leader();
    actor.team_leader_team_ids = HashSet::from([100, 200]);
    actor.active_team_member_team_ids = HashSet::from([100, 200]);
    request.team_id = Some(200);
    assert_eq!(
        authorize_account_creation(
            &actor,
            &request,
            &HashSet::from([100, 200]),
            &HashSet::from([10, 20, 30]),
        ),
        Err(AccountPolicyError::PermissionDenied)
    );
}

#[test]
fn non_team_leader_cannot_create_login_accounts() {
    let actor = AccountActor {
        user_id: 30,
        status: AccountStatus::Active,
        is_system_admin: false,
        team_leader_team_ids: HashSet::new(),
        active_team_member_team_ids: HashSet::new(),
        permissions: HashSet::new(),
    };
    assert_eq!(
        authorize_account_creation(
            &actor,
            &command(),
            &HashSet::from([100]),
            &HashSet::from([10, 20, 30]),
        ),
        Err(AccountPolicyError::TeamScopeDenied)
    );
}

#[test]
fn inactive_actor_and_inactive_manager_are_rejected() {
    let mut actor = team_leader();
    actor.status = AccountStatus::Disabled;
    assert_eq!(
        authorize_account_creation(
            &actor,
            &command(),
            &HashSet::from([100]),
            &HashSet::from([10, 20, 30]),
        ),
        Err(AccountPolicyError::ActorNotActive)
    );

    let admin = AccountActor {
        user_id: 10,
        status: AccountStatus::Active,
        is_system_admin: true,
        team_leader_team_ids: HashSet::new(),
        active_team_member_team_ids: HashSet::new(),
        permissions: HashSet::new(),
    };
    let mut request = command();
    request.requested_manager_id = Some(99);
    assert_eq!(
        authorize_account_creation(
            &admin,
            &request,
            &HashSet::from([100]),
            &HashSet::from([10, 20, 30]),
        ),
        Err(AccountPolicyError::TargetManagerNotActive)
    );
}

#[test]
fn manager_graph_rejects_self_reference_and_descendant_cycles() {
    let graph = HashMap::from([(10, None), (20, Some(10)), (30, Some(20)), (40, Some(10))]);

    assert_eq!(
        validate_manager_change(20, Some(20), &graph),
        Err(ManagerRelationError::CycleDetected)
    );
    assert_eq!(
        validate_manager_change(10, Some(30), &graph),
        Err(ManagerRelationError::CycleDetected)
    );
    assert_eq!(validate_manager_change(30, Some(40), &graph), Ok(()));
}
