use std::collections::HashSet;

use serde::Deserialize;
use topcoat::context::Cx;
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use teamwork_identity_application::account_creation::{
    AccountCreationContext, AccountCreationRepository, AccountRepositoryError, NewAccount,
};
use teamwork_identity_domain::{
    UserStatus,
    account::{AccountActor, AccountRole, Permission, PermissionGrant},
};

/// 使用 D1 实现账号授权上下文读取和账号原子持久化。
pub struct D1AccountCreationRepository<'a> {
    cx: &'a Cx,
}

impl<'a> D1AccountCreationRepository<'a> {
    /// 使用当前 Worker 请求上下文创建账号仓储。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }
}

#[derive(Deserialize)]
struct AccountAuthorizationRow {
    user_id: i64,
    user_status: String,
    is_system_admin: i64,
    team_manager_team_ids: Option<String>,
    team_supervisor_team_ids: Option<String>,
    team_leader_team_ids: Option<String>,
    active_team_member_team_ids: Option<String>,
    permission_grants: Option<String>,
    active_team_ids: Option<String>,
    active_user_ids: Option<String>,
}

fn parse_ids(value: Option<&str>) -> Result<HashSet<i64>, AccountRepositoryError> {
    value
        .unwrap_or_default()
        .split(',')
        .filter(|part| !part.is_empty())
        .map(|part| {
            part.parse()
                .map_err(|_| AccountRepositoryError::Unavailable)
        })
        .collect()
}

fn convert_authorization_row(
    row: AccountAuthorizationRow,
) -> Result<AccountCreationContext, AccountRepositoryError> {
    let status = match row.user_status.as_str() {
        "pending" => UserStatus::Pending,
        "active" => UserStatus::Active,
        "disabled" => UserStatus::Disabled,
        "archived" => UserStatus::Archived,
        _ => return Err(AccountRepositoryError::Unavailable),
    };
    let mut permissions = HashSet::new();
    for entry in row
        .permission_grants
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .filter(|entry| !entry.is_empty())
    {
        let (key, scope_id) = entry
            .split_once('|')
            .ok_or(AccountRepositoryError::Unavailable)?;
        let permission = match key {
            "user:create:direct_report" => Some(Permission::CreateDirectReport),
            "role:assign:team_supervisor" => Some(Permission::AssignTeamSupervisor),
            "role:assign:team_leader" => Some(Permission::AssignTeamLeader),
            "role:assign:team_member" => Some(Permission::AssignTeamMember),
            _ => None,
        };
        if let Some(permission) = permission {
            let team_id = scope_id
                .parse()
                .map_err(|_| AccountRepositoryError::Unavailable)?;
            permissions.insert(PermissionGrant {
                permission,
                team_id: Some(team_id),
            });
        }
    }

    Ok(AccountCreationContext {
        actor: AccountActor {
            user_id: row.user_id,
            status,
            is_system_admin: row.is_system_admin != 0,
            team_manager_team_ids: parse_ids(row.team_manager_team_ids.as_deref())?,
            team_supervisor_team_ids: parse_ids(row.team_supervisor_team_ids.as_deref())?,
            team_leader_team_ids: parse_ids(row.team_leader_team_ids.as_deref())?,
            active_team_member_team_ids: parse_ids(row.active_team_member_team_ids.as_deref())?,
            permissions,
        },
        active_team_ids: parse_ids(row.active_team_ids.as_deref())?,
        active_user_ids: parse_ids(row.active_user_ids.as_deref())?,
    })
}

impl AccountCreationRepository for D1AccountCreationRepository<'_> {
    async fn load_context(
        &self,
        actor_id: i64,
    ) -> Result<AccountCreationContext, AccountRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| AccountRepositoryError::Unavailable)?,
        );
        let actor_id_value = actor_id.to_string();
        let actor_id = D1Type::Text(actor_id_value.as_str());
        let row = db
            .prepare(
                "SELECT u.id AS user_id, u.status AS user_status, EXISTS(SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id WHERE ur.user_id = u.id AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND r.role_key = 'system_admin') AS is_system_admin, (SELECT group_concat(ur.scope_id) FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN teams t ON t.id = ur.scope_id AND t.status = 'active' JOIN team_members tm ON tm.team_id = ur.scope_id AND tm.user_id = ur.user_id AND tm.status = 'active' WHERE ur.user_id = u.id AND ur.scope_type = 'team' AND ur.revoked_at IS NULL AND r.role_key = 'team_manager') AS team_manager_team_ids, (SELECT group_concat(ur.scope_id) FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN teams t ON t.id = ur.scope_id AND t.status = 'active' JOIN team_members tm ON tm.team_id = ur.scope_id AND tm.user_id = ur.user_id AND tm.status = 'active' WHERE ur.user_id = u.id AND ur.scope_type = 'team' AND ur.revoked_at IS NULL AND r.role_key = 'team_supervisor') AS team_supervisor_team_ids, (SELECT group_concat(ur.scope_id) FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN teams t ON t.id = ur.scope_id AND t.status = 'active' JOIN team_members tm ON tm.team_id = ur.scope_id AND tm.user_id = ur.user_id AND tm.status = 'active' WHERE ur.user_id = u.id AND ur.scope_type = 'team' AND ur.revoked_at IS NULL AND r.role_key = 'team_leader') AS team_leader_team_ids, (SELECT group_concat(tm.team_id) FROM team_members tm JOIN teams t ON t.id = tm.team_id AND t.status = 'active' WHERE tm.user_id = u.id AND tm.status = 'active') AS active_team_member_team_ids, (SELECT group_concat(p.permission_key || '|' || COALESCE(CAST(ur.scope_id AS TEXT), '')) FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id LEFT JOIN team_members tm ON ur.scope_type = 'team' AND tm.team_id = ur.scope_id AND tm.user_id = ur.user_id AND tm.status = 'active' LEFT JOIN teams t ON ur.scope_type = 'team' AND t.id = ur.scope_id AND t.status = 'active' LEFT JOIN project_members pm ON ur.scope_type = 'project' AND pm.project_id = ur.scope_id AND pm.user_id = ur.user_id AND pm.status = 'active' LEFT JOIN projects pr ON ur.scope_type = 'project' AND pr.id = ur.scope_id AND pr.status = 'active' WHERE ur.user_id = u.id AND ur.revoked_at IS NULL AND (ur.scope_type = 'global' OR (ur.scope_type = 'team' AND tm.id IS NOT NULL AND t.id IS NOT NULL) OR (ur.scope_type = 'project' AND pm.id IS NOT NULL AND pr.id IS NOT NULL))) AS permission_grants, (SELECT group_concat(id) FROM teams WHERE status = 'active') AS active_team_ids, (SELECT group_concat(id) FROM users WHERE status = 'active') AS active_user_ids FROM users u WHERE u.id = ? LIMIT 1",
            )
            .bind_refs([&actor_id])
            .map_err(|_| AccountRepositoryError::Unavailable)?
            .first::<AccountAuthorizationRow>(None)
            .into_send()
            .await
            .map_err(|_| AccountRepositoryError::Unavailable)?
            .ok_or(AccountRepositoryError::Unavailable)?;
        convert_authorization_row(row)
    }

    async fn create_account_atomic(
        &mut self,
        account: NewAccount,
    ) -> Result<i64, AccountRepositoryError> {
        let normalized_username = validate_new_account(&account)?;

        let role_key = match account.role {
            AccountRole::Member => "member",
            AccountRole::TeamLeader => "team_leader",
            AccountRole::TeamSupervisor => "team_supervisor",
            AccountRole::TeamManager => "team_manager",
            AccountRole::SystemAdmin => return Err(AccountRepositoryError::Unavailable),
        };
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| AccountRepositoryError::Unavailable)?,
        );

        let username = D1Type::Text(account.username.as_str());
        let normalized = D1Type::Text(normalized_username.as_str());
        let email = optional_text(account.email.as_deref());
        let display_name = D1Type::Text(account.display_name.as_str());
        let password_hash = D1Type::Text(account.password_hash.as_str());
        let manager_value = account.manager_id.map(|value| value.to_string());
        let manager = optional_text(manager_value.as_deref());
        let team_value = account.team_id.map(|value| value.to_string());
        let team = optional_text(team_value.as_deref());
        let actor_value = account.created_by.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let now_value = account.created_at.to_string();
        let now = D1Type::Text(now_value.as_str());
        let role_key_param = D1Type::Text(role_key);
        let (parent_role, assign_permission) = match account.role {
            AccountRole::Member => ("team_leader", "role:assign:team_member"),
            AccountRole::TeamLeader => ("team_supervisor", "role:assign:team_leader"),
            AccountRole::TeamSupervisor => ("team_manager", "role:assign:team_supervisor"),
            AccountRole::TeamManager => ("__system_admin_only__", "__system_admin_only__"),
            AccountRole::SystemAdmin => return Err(AccountRepositoryError::Unavailable),
        };
        let parent_role = D1Type::Text(parent_role);
        let assign_permission = D1Type::Text(assign_permission);

        // 在实际 INSERT 中重新验证操作者、目标团队和直属上级，避免授权读取后的状态竞争。
        let create_user = db
            .prepare(
                "INSERT INTO users (username, username_normalized, email, display_name, password_hash, status, force_password_reset, manager_id, created_by, auth_version, created_at, updated_at) SELECT ?, ?, ?, ?, ?, 'pending', 1, ?, ?, 0, ?, ? WHERE EXISTS (SELECT 1 FROM users WHERE id = ? AND status = 'active') AND (EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id WHERE ur.user_id = ? AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND r.role_key = 'system_admin') OR (? IS NOT NULL AND ? = ? AND EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id JOIN team_members tm ON tm.team_id = ur.scope_id AND tm.user_id = ur.user_id AND tm.status = 'active' JOIN teams t ON t.id = ur.scope_id AND t.status = 'active' WHERE ur.user_id = ? AND ur.scope_type = 'team' AND ur.scope_id = ? AND ur.revoked_at IS NULL AND r.role_key = ? AND p.permission_key = ?)) AND (? IS NULL OR EXISTS (SELECT 1 FROM teams WHERE id = ? AND status = 'active')) AND (? IS NULL OR EXISTS (SELECT 1 FROM users WHERE id = ? AND status = 'active')) AND (? NOT IN ('team_leader', 'team_supervisor', 'team_manager') OR ? IS NOT NULL OR EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id WHERE ur.user_id = ? AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND r.role_key = 'system_admin')))",
            )
            .bind_refs([
                &username, &normalized, &email, &display_name, &password_hash,
                &manager, &actor, &now, &now, &actor, &actor,
                &team, &manager, &actor, &actor, &team, &parent_role, &assign_permission,
                &team, &team, &manager, &manager, &role_key_param, &team, &actor,
            ])
            .map_err(|_| AccountRepositoryError::Unavailable)?;

        let global_role = D1Type::Text("global");
        let no_scope = D1Type::Null;
        let grant_employee = db
            .prepare(
                "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) SELECT id, 2, ?, ?, ?, ? FROM users WHERE username_normalized = ? AND created_by = ? AND created_at = ? AND changes() = 1",
            )
            .bind_refs([
                &global_role, &no_scope, &actor, &now, &normalized, &actor, &now,
            ])
            .map_err(|_| AccountRepositoryError::Unavailable)?;

        let mut statements = vec![create_user, grant_employee];
        if let Some(team_value) = team_value.as_deref() {
            let team_id = D1Type::Text(team_value);
            let membership = db
                .prepare(
                    "INSERT INTO team_members (team_id, user_id, status, joined_at, left_at) SELECT ?, id, 'active', ?, NULL FROM users WHERE username_normalized = ? AND created_by = ? AND created_at = ? AND changes() = 1",
                )
                .bind_refs([&team_id, &now, &normalized, &actor, &now])
                .map_err(|_| AccountRepositoryError::Unavailable)?;
            let scoped_role_id = D1Type::Text(match account.role {
                AccountRole::TeamManager => "7",
                AccountRole::TeamSupervisor => "8",
                AccountRole::TeamLeader => "3",
                AccountRole::Member => "4",
                AccountRole::SystemAdmin => unreachable!(),
            });
            let team_scope = D1Type::Text("team");
            let grant_team_role = db
                .prepare(
                    "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) SELECT id, ?, ?, ?, ?, ? FROM users WHERE username_normalized = ? AND created_by = ? AND created_at = ? AND changes() = 1",
                )
                .bind_refs([
                    &scoped_role_id, &team_scope, &team_id, &actor, &now,
                    &normalized, &actor, &now,
                ])
                .map_err(|_| AccountRepositoryError::Unavailable)?;
            statements.push(membership);
            statements.push(grant_team_role);
        }

        let audit_team = optional_text(team_value.as_deref());
        let audit_role = D1Type::Text(match account.role {
            AccountRole::Member => "team_member",
            AccountRole::TeamLeader => "team_leader",
            AccountRole::TeamSupervisor => "team_supervisor",
            AccountRole::TeamManager => "team_manager",
            AccountRole::SystemAdmin => unreachable!(),
        });
        let audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'account.created', 'user', id, '创建成员账号', json_object('team_id', ?, 'role_key', ?, 'manager_id', ?), ? FROM users WHERE username_normalized = ? AND created_by = ? AND created_at = ? AND changes() = 1",
            )
            .bind_refs([
                &actor, &audit_team, &audit_role, &manager, &now,
                &normalized, &actor, &now,
            ])
            .map_err(|_| AccountRepositoryError::Unavailable)?;
        statements.push(audit);

        let expected = statements.len();
        let results = db
            .batch(statements)
            .into_send()
            .await
            .map_err(|_| AccountRepositoryError::Unavailable)?;
        if results.len() != expected || results.iter().any(|result| !result.success()) {
            return Err(AccountRepositoryError::Unavailable);
        }
        for result in &results {
            let changed = result
                .meta()
                .map_err(|_| AccountRepositoryError::Unavailable)?
                .and_then(|meta| meta.changes)
                .unwrap_or_default();
            if changed != 1 {
                return Err(AccountRepositoryError::Conflict);
            }
        }
        results[0]
            .meta()
            .map_err(|_| AccountRepositoryError::Unavailable)?
            .and_then(|meta| meta.last_row_id)
            .ok_or(AccountRepositoryError::Unavailable)
    }
}

fn validate_new_account(account: &NewAccount) -> Result<String, AccountRepositoryError> {
    if account.username.trim().is_empty()
        || account.username.as_str() != account.username.trim()
        || account.username.len() > 128
        || account.username.chars().any(char::is_control)
        || account.display_name.trim().is_empty()
        || account.display_name.as_str() != account.display_name.trim()
        || account.display_name.chars().count() > 120
        || account.display_name.chars().any(char::is_control)
        || account.email.as_deref().is_some_and(|value| {
            value.trim().is_empty()
                || value.trim() != value
                || value.len() > 320
                || value.chars().any(char::is_control)
        })
        || account.manager_id.is_some_and(|value| value <= 0)
        || account.team_id.is_some_and(|value| value <= 0)
        || account.password_hash.is_empty()
        || account.password_hash.len() > 4_096
        || account.created_by <= 0
        || account.created_at < 0
    {
        return Err(AccountRepositoryError::InvalidInput);
    }

    let normalized_username = account.username.to_lowercase();
    if normalized_username.len() > 128 {
        return Err(AccountRepositoryError::InvalidInput);
    }

    Ok(normalized_username)
}

fn optional_text(value: Option<&str>) -> D1Type<'_> {
    match value {
        Some(value) => D1Type::Text(value),
        None => D1Type::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_account() -> NewAccount {
        NewAccount {
            username: "New.Member".to_owned(),
            display_name: "新成员".to_owned(),
            email: Some("new.member@example.test".to_owned()),
            team_id: Some(10),
            manager_id: Some(2),
            role: AccountRole::Member,
            password_hash: "test-only-hash".to_owned(),
            created_by: 2,
            created_at: 1_000,
        }
    }

    #[test]
    fn repository_normalizes_valid_username_after_rejecting_whitespace() {
        let normalized = validate_new_account(&valid_account()).unwrap();
        assert_eq!(normalized, "new.member");
    }

    #[test]
    fn repository_rejects_untrimmed_and_overlong_identifiers() {
        let mut cases: Vec<(&str, NewAccount)> = Vec::new();

        let mut value = valid_account();
        value.username = " new.member".to_owned();
        cases.push(("untrimmed username", value));

        let mut value = valid_account();
        value.username = "a".repeat(129);
        cases.push(("username longer than 128 bytes", value));

        let mut value = valid_account();
        value.username = "İ".repeat(64);
        cases.push(("lowercase username expansion longer than 128 bytes", value));

        let mut value = valid_account();
        value.username = "bad\nname".to_owned();
        cases.push(("username control character", value));

        let mut value = valid_account();
        value.display_name = "新 成员 ".to_owned();
        cases.push(("untrimmed display name", value));

        let mut value = valid_account();
        value.display_name = "界".repeat(121);
        cases.push(("display name longer than 120 characters", value));

        let mut value = valid_account();
        value.display_name = "bad\nname".to_owned();
        cases.push(("display name control character", value));

        let mut value = valid_account();
        value.email = Some(" new.member@example.test".to_owned());
        cases.push(("untrimmed email", value));

        let mut value = valid_account();
        value.email = Some("a".repeat(321));
        cases.push(("email longer than 320 bytes", value));

        let mut value = valid_account();
        value.email = Some("person\n@example.test".to_owned());
        cases.push(("email control character", value));

        for (label, value) in cases {
            assert_eq!(
                validate_new_account(&value),
                Err(AccountRepositoryError::InvalidInput),
                "{label}"
            );
        }
    }

    #[test]
    fn repository_rejects_invalid_scope_credential_and_audit_metadata() {
        let mut cases: Vec<(&str, NewAccount)> = Vec::new();

        let mut value = valid_account();
        value.team_id = Some(0);
        cases.push(("team id must be positive", value));

        let mut value = valid_account();
        value.manager_id = Some(0);
        cases.push(("manager id must be positive", value));

        let mut value = valid_account();
        value.password_hash.clear();
        cases.push(("password hash must not be empty", value));

        let mut value = valid_account();
        value.password_hash = "h".repeat(4_097);
        cases.push(("password hash exceeds the storage bound", value));

        let mut value = valid_account();
        value.created_by = 0;
        cases.push(("creator id must be positive", value));

        let mut value = valid_account();
        value.created_at = -1;
        cases.push(("creation time must not be negative", value));

        for (label, value) in cases {
            assert!(validate_new_account(&value).is_err(), "{label}");
        }
    }
}
