//! 归档 D1 查询将整数参数按文本绑定时，必须在表达式比较中显式转换类型。
use serde::Deserialize;
// D1 批次中的 SQL 顺序与结果索引检查必须保持同步。
use topcoat::context::Cx;
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use teamwork_identity_application::account_archive::{
    AccountArchiveContext, AccountArchiveRepository, AccountArchiveRepositoryError,
};
use teamwork_identity_domain::{
    UserStatus,
    account_archive::{AccountArchiveActor, AccountArchiveDecision, AccountArchiveTarget},
};

/// 将 D1 用户状态文本转换为领域账号状态。
fn parse_user_status(value: &str) -> Result<UserStatus, AccountArchiveRepositoryError> {
    match value {
        "pending" => Ok(UserStatus::Pending),
        "active" => Ok(UserStatus::Active),
        "disabled" => Ok(UserStatus::Disabled),
        "archived" => Ok(UserStatus::Archived),
        _ => Err(AccountArchiveRepositoryError::Unavailable),
    }
}

/// 使用 D1 实现账号终态归档和关联授权撤销。
pub struct D1AccountArchiveRepository<'a> {
    cx: &'a Cx,
}

impl<'a> D1AccountArchiveRepository<'a> {
    /// 使用当前 Worker 请求上下文创建归档仓储。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }
}

#[derive(Deserialize)]
struct AccountArchiveRow {
    actor_id: i64,
    actor_status: String,
    actor_can_archive: i64,
    target_id: Option<i64>,
    target_status: Option<String>,
    target_auth_version: Option<i64>,
    active_direct_report_count: i64,
    active_system_admin_count: i64,
}

impl AccountArchiveRepository for D1AccountArchiveRepository<'_> {
    async fn load_context(
        &self,
        actor_id: i64,
        target_user_id: i64,
    ) -> Result<AccountArchiveContext, AccountArchiveRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| AccountArchiveRepositoryError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let target_value = target_user_id.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let target = D1Type::Text(target_value.as_str());

        let row = db
            .prepare(include_str!(
                "../../identity-domain/queries/account_archive_context.sql"
            ))
            .bind_refs([&target, &actor])
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?
            .first::<AccountArchiveRow>(None)
            .into_send()
            .await
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?
            .ok_or(AccountArchiveRepositoryError::Unavailable)?;

        let target_id = row
            .target_id
            .ok_or(AccountArchiveRepositoryError::NotFound)?;
        let target_status = row
            .target_status
            .as_deref()
            .ok_or(AccountArchiveRepositoryError::Unavailable)?;
        let target_auth_version = row
            .target_auth_version
            .ok_or(AccountArchiveRepositoryError::Unavailable)?;
        let active_direct_report_count = u64::try_from(row.active_direct_report_count)
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?;
        let active_system_admin_count = u64::try_from(row.active_system_admin_count)
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?;

        Ok(AccountArchiveContext {
            actor: AccountArchiveActor {
                user_id: row.actor_id,
                status: parse_user_status(&row.actor_status)?,
                can_archive_accounts: row.actor_can_archive != 0,
            },
            target: AccountArchiveTarget {
                user_id: target_id,
                status: parse_user_status(target_status)?,
                auth_version: target_auth_version,
                active_direct_report_count,
                active_system_admin_count,
            },
        })
    }

    async fn archive_account_atomic(
        &mut self,
        decision: AccountArchiveDecision,
        now: i64,
    ) -> Result<(), AccountArchiveRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| AccountArchiveRepositoryError::Unavailable)?,
        );
        let actor_value = decision.actor_id.to_string();
        let target_value = decision.target_user_id.to_string();
        let previous_version_value = decision.previous_auth_version.to_string();
        let new_version_value = decision.new_auth_version.to_string();
        let now_value = now.to_string();

        let actor = D1Type::Text(actor_value.as_str());
        let target = D1Type::Text(target_value.as_str());
        let previous_version = D1Type::Text(previous_version_value.as_str());
        let new_version = D1Type::Text(new_version_value.as_str());
        let now_value = D1Type::Text(now_value.as_str());

        let update = db
            .prepare(include_str!(
                "../../identity-domain/queries/account_archive_update.sql"
            ))
            .bind_refs([&new_version, &now_value, &target, &previous_version, &actor])
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?;
        let audit = db
            .prepare(include_str!(
                "../../identity-domain/queries/account_archive_audit.sql"
            ))
            .bind_refs([&actor, &target, &previous_version, &new_version, &now_value])
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?;
        let revoke_sessions = db
            .prepare(include_str!(
                "../../identity-domain/queries/account_archive_revoke_sessions.sql"
            ))
            .bind_refs([&now_value, &target, &actor, &now_value, &new_version])
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?;
        let remove_team_members = db
            .prepare(include_str!(
                "../../identity-domain/queries/account_archive_remove_team_members.sql"
            ))
            .bind_refs([&now_value, &actor, &target, &new_version])
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?;
        let remove_project_members = db
            .prepare(include_str!(
                "../../identity-domain/queries/account_archive_remove_project_members.sql"
            ))
            .bind_refs([&now_value, &actor, &target, &new_version])
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?;
        let delegation_events = db
            .prepare(include_str!(
                "../../identity-domain/queries/account_archive_delegation_events.sql"
            ))
            .bind_refs([&actor, &now_value, &target, &new_version])
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?;
        let revoke_delegations = db
            .prepare(include_str!(
                "../../identity-domain/queries/account_archive_revoke_delegations.sql"
            ))
            .bind_refs([&now_value, &actor, &target, &new_version])
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?;
        let revoke_roles = db
            .prepare(include_str!(
                "../../identity-domain/queries/account_archive_revoke_roles.sql"
            ))
            .bind_refs([&now_value, &actor, &target, &new_version])
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?;
        let task_collaborator_audit = db
            .prepare(include_str!(
                "../../identity-domain/queries/account_archive_task_collaborator_audit.sql"
            ))
            .bind_refs([&actor, &now_value, &target, &new_version])
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?;
        let remove_task_collaborators = db
            .prepare(include_str!(
                "../../identity-domain/queries/account_archive_remove_task_collaborators.sql"
            ))
            .bind_refs([&target, &actor, &now_value, &new_version])
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?;

        // D1 Batch 保证归档、级联授权撤销和所有审计写入作为一个原子事务提交。
        let results = db
            .batch(vec![
                update,
                audit,
                revoke_sessions,
                remove_team_members,
                remove_project_members,
                delegation_events,
                revoke_delegations,
                revoke_roles,
                task_collaborator_audit,
                remove_task_collaborators,
            ])
            .into_send()
            .await
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?;
        if results.len() != 10 || results.iter().any(|result| !result.success()) {
            return Err(AccountArchiveRepositoryError::Unavailable);
        }

        let updated = results[0]
            .meta()
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        let audited = results[1]
            .meta()
            .map_err(|_| AccountArchiveRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        if updated == 0 {
            return Err(AccountArchiveRepositoryError::Conflict);
        }
        if updated != 1 || audited != 1 {
            return Err(AccountArchiveRepositoryError::Unavailable);
        }
        Ok(())
    }
}
// 批次顺序与下方 changes 检查的结果索引一一对应；调整 SQL 顺序时必须同步修改校验。
