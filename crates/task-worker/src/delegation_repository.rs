use serde::Deserialize;
use topcoat::context::Cx;
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use teamwork_identity_application::delegation_management::{
    DelegationRepository, DelegationRepositoryError,
};
use teamwork_identity_domain::{
    authorization::ResourceScope,
    delegation::{DelegationDecision, DelegationRecord},
};

/// 使用 D1 原子创建/撤销代理授权并写入不可变审计事件的仓储。
pub struct D1DelegationRepository<'a> {
    cx: &'a Cx,
}

impl<'a> D1DelegationRepository<'a> {
    /// 使用当前 Worker 请求上下文创建代理授权仓储。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }
}

#[derive(Deserialize)]
struct DelegationIdRow {
    id: i64,
}

#[derive(Deserialize)]
struct DelegationRow {
    id: i64,
    delegator_id: i64,
    delegatee_id: i64,
    permission_key: String,
    scope_type: String,
    scope_id: i64,
    starts_at: i64,
    expires_at: i64,
    revoked_at: Option<i64>,
    created_at: i64,
}

// D1 migration 0007 的稳定业务错误标记；其他约束/存储错误必须继续按不可用处理。
const DELEGATION_OVERLAP_ERROR_MARKER: &str = "delegation time window overlaps an existing grant";

fn is_delegation_overlap_cause(cause: &str) -> bool {
    cause.contains(DELEGATION_OVERLAP_ERROR_MARKER)
}

fn is_delegation_overlap_error(error: &worker::Error) -> bool {
    match error {
        worker::Error::D1(d1_error) => is_delegation_overlap_cause(&d1_error.cause()),
        _ => false,
    }
}

impl DelegationRepository for D1DelegationRepository<'_> {
    async fn create_delegation_atomic(
        &mut self,
        decision: DelegationDecision,
        now: i64,
    ) -> Result<i64, DelegationRepositoryError> {
        let delegator_id = decision.delegator_id;
        let delegatee_id = decision.delegatee_id;
        let permission_key = decision.permission_key.as_str();
        let starts_at = decision.starts_at;
        let expires_at = decision.expires_at;
        let (scope_type, scope_id_value) = match decision.scope {
            ResourceScope::Team(id) if id > 0 => ("team", id),
            ResourceScope::Project(id) if id > 0 => ("project", id),
            _ => return Err(DelegationRepositoryError::Conflict),
        };
        if delegator_id <= 0
            || delegatee_id <= 0
            || delegator_id == delegatee_id
            || starts_at < now
            || expires_at <= starts_at
            || now < 0
        {
            return Err(DelegationRepositoryError::Conflict);
        }
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| DelegationRepositoryError::Unavailable)?,
        );
        let delegator_value = delegator_id.to_string();
        let delegatee_value = delegatee_id.to_string();
        let scope_id_value = scope_id_value.to_string();
        let starts_value = starts_at.to_string();
        let expires_value = expires_at.to_string();
        let now_value = now.to_string();
        let delegator = D1Type::Text(&delegator_value);
        let delegatee = D1Type::Text(&delegatee_value);
        let scope_id = D1Type::Text(&scope_id_value);
        let starts = D1Type::Text(&starts_value);
        let expires = D1Type::Text(&expires_value);
        let created = D1Type::Text(&now_value);
        let scope_kind = D1Type::Text(scope_type);
        let permission = D1Type::Text(permission_key);
        let insert = db.prepare(
            "INSERT INTO permission_delegations (delegator_id, delegatee_id, scope_type, scope_id, permission_id, starts_at, expires_at, created_by, created_at) SELECT ?, ?, ?, ?, p.id, ?, ?, ?, ? FROM permissions p WHERE p.permission_key = ? AND p.scope_type = ? AND p.delegable = 1 AND EXISTS (SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id=ur.role_id WHERE ur.user_id=? AND ur.scope_type=? AND ur.scope_id=? AND ur.revoked_at IS NULL AND rp.permission_id=p.id) AND EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id=ur.role_id JOIN role_permissions rp ON rp.role_id=r.id JOIN permissions dp ON dp.id=rp.permission_id WHERE ur.user_id=? AND ur.scope_type=? AND ur.scope_id=? AND ur.revoked_at IS NULL AND dp.permission_key=CASE WHEN ?='team' THEN 'permission:delegate' ELSE 'permission:delegate:project' END)",
        ).bind_refs([
            &delegator, &delegatee, &scope_kind, &scope_id, &starts, &expires,
            &delegator, &created, &permission, &scope_kind,
            &delegator, &scope_kind, &scope_id,
            &delegator, &scope_kind, &scope_id, &scope_kind,
        ]).map_err(|_| DelegationRepositoryError::Unavailable)?;
        let event = db.prepare(
            "INSERT INTO permission_delegation_events (delegation_id, actor_id, delegator_id, delegatee_id, event_type, created_at, metadata_json) SELECT id, ?, delegator_id, delegatee_id, 'delegation.created', ?, json_object('permission_key', ?, 'scope_type', ?, 'scope_id', ?) FROM permission_delegations WHERE changes() = 1 AND delegator_id=? AND delegatee_id=? AND permission_id=(SELECT id FROM permissions WHERE permission_key=?) AND scope_type=? AND scope_id=? AND starts_at=? AND expires_at=? AND created_at=? AND revoked_at IS NULL ORDER BY id DESC LIMIT 1",
        ).bind_refs([
            &delegator, &created, &permission, &scope_kind, &scope_id,
            &delegator, &delegatee, &permission, &scope_kind, &scope_id,
            &starts, &expires, &created,
        ]).map_err(|_| DelegationRepositoryError::Unavailable)?;
        let results = db
            .batch(vec![insert, event])
            .into_send()
            .await
            .map_err(|error| {
                if is_delegation_overlap_error(&error) {
                    DelegationRepositoryError::Conflict
                } else {
                    DelegationRepositoryError::Unavailable
                }
            })?;
        if results.len() != 2 || results.iter().any(|result| !result.success()) {
            return Err(DelegationRepositoryError::Unavailable);
        }
        for result in &results {
            let changes = result
                .meta()
                .map_err(|_| DelegationRepositoryError::Unavailable)?
                .and_then(|meta| meta.changes)
                .unwrap_or_default();
            if changes != 1 {
                return Err(DelegationRepositoryError::Conflict);
            }
        }
        let row = db.prepare(
            "SELECT id FROM permission_delegations WHERE delegator_id=? AND delegatee_id=? AND permission_id=(SELECT id FROM permissions WHERE permission_key=?) AND scope_type=? AND scope_id=? AND starts_at=? AND expires_at=? AND created_at=? ORDER BY id DESC LIMIT 1",
        ).bind_refs([
            &delegator, &delegatee, &permission, &scope_kind, &scope_id,
            &starts, &expires, &created,
        ]).map_err(|_| DelegationRepositoryError::Unavailable)?
            .first::<DelegationIdRow>(None).into_send().await
            .map_err(|_| DelegationRepositoryError::Unavailable)?
            .ok_or(DelegationRepositoryError::Conflict)?;
        Ok(row.id)
    }

    async fn revoke_delegation_atomic(
        &mut self,
        actor_id: i64,
        delegation_id: i64,
        now: i64,
    ) -> Result<(), DelegationRepositoryError> {
        if actor_id <= 0 || delegation_id <= 0 || now < 0 {
            return Err(DelegationRepositoryError::Conflict);
        }
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| DelegationRepositoryError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let delegation_value = delegation_id.to_string();
        let now_value = now.to_string();
        let actor = D1Type::Text(&actor_value);
        let delegation = D1Type::Text(&delegation_value);
        let timestamp = D1Type::Text(&now_value);
        let update = db.prepare(
            "UPDATE permission_delegations SET revoked_at=?, revoked_by=? WHERE id=? AND revoked_at IS NULL AND EXISTS (SELECT 1 FROM users WHERE id=? AND status='active') AND (delegator_id=? OR EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id=ur.role_id WHERE ur.user_id=? AND ur.scope_type='global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND r.role_key='system_admin'))",
        ).bind_refs([&timestamp, &actor, &delegation, &actor, &actor, &actor])
            .map_err(|_| DelegationRepositoryError::Unavailable)?;
        let event = db.prepare(
            "INSERT INTO permission_delegation_events (delegation_id, actor_id, delegator_id, delegatee_id, event_type, created_at, metadata_json) SELECT id, ?, delegator_id, delegatee_id, 'delegation.revoked', ?, json_object('permission_id', permission_id, 'scope_type', scope_type, 'scope_id', scope_id) FROM permission_delegations WHERE changes() = 1 AND id=? AND revoked_by=? AND revoked_at=?",
        ).bind_refs([&actor, &timestamp, &delegation, &actor, &timestamp])
            .map_err(|_| DelegationRepositoryError::Unavailable)?;
        let results = db
            .batch(vec![update, event])
            .into_send()
            .await
            .map_err(|_| DelegationRepositoryError::Unavailable)?;
        if results.len() != 2 || results.iter().any(|result| !result.success()) {
            return Err(DelegationRepositoryError::Unavailable);
        }
        for result in &results {
            let changes = result
                .meta()
                .map_err(|_| DelegationRepositoryError::Unavailable)?
                .and_then(|meta| meta.changes)
                .unwrap_or_default();
            if changes != 1 {
                return Err(DelegationRepositoryError::Conflict);
            }
        }
        Ok(())
    }

    async fn list_delegations_for_user(
        &self,
        user_id: i64,
    ) -> Result<Vec<DelegationRecord>, DelegationRepositoryError> {
        if user_id <= 0 {
            return Err(DelegationRepositoryError::Conflict);
        }
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| DelegationRepositoryError::Unavailable)?,
        );
        let user_value = user_id.to_string();
        let user = D1Type::Text(&user_value);
        let result = db
            .prepare(
                "SELECT d.id, d.delegator_id, d.delegatee_id, p.permission_key, d.scope_type, d.scope_id, d.starts_at, d.expires_at, d.revoked_at, d.created_at FROM permission_delegations d JOIN permissions p ON p.id=d.permission_id WHERE d.delegator_id=? OR d.delegatee_id=? ORDER BY d.created_at DESC, d.id DESC LIMIT 100",
            )
            .bind_refs([&user, &user])
            .map_err(|_| DelegationRepositoryError::Unavailable)?
            .all()
            .into_send()
            .await
            .map_err(|_| DelegationRepositoryError::Unavailable)?;
        let rows = result
            .results::<DelegationRow>()
            .map_err(|_| DelegationRepositoryError::Unavailable)?;
        rows.into_iter()
            .map(|row| {
                let scope = match row.scope_type.as_str() {
                    "team" => ResourceScope::Team(row.scope_id),
                    "project" => ResourceScope::Project(row.scope_id),
                    _ => return Err(DelegationRepositoryError::Unavailable),
                };
                Ok(DelegationRecord {
                    id: row.id,
                    delegator_id: row.delegator_id,
                    delegatee_id: row.delegatee_id,
                    permission_key: row.permission_key,
                    scope,
                    starts_at: row.starts_at,
                    expires_at: row.expires_at,
                    revoked_at: row.revoked_at,
                    created_at: row.created_at,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::is_delegation_overlap_cause;

    #[test]
    fn only_the_stable_overlap_marker_is_a_business_conflict() {
        assert!(is_delegation_overlap_cause(
            "delegation time window overlaps an existing grant"
        ));
        assert!(is_delegation_overlap_cause(
            "D1_ERROR: delegation time window overlaps an existing grant"
        ));
        assert!(!is_delegation_overlap_cause("constraint failed"));
        assert!(!is_delegation_overlap_cause("database is unavailable"));
        assert!(!is_delegation_overlap_cause(
            "delegation time window overlaps"
        ));
    }
}
