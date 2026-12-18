use std::collections::HashMap;

use serde::Deserialize;
use topcoat::context::Cx;
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use teamwork_identity_application::manager_management::{
    ManagerChangeRepository, ManagerChangeRepositoryError,
};

/// D1 直属上级变更仓储。
pub struct D1ManagerChangeRepository<'a> {
    cx: &'a Cx,
}

impl<'a> D1ManagerChangeRepository<'a> {
    /// 使用当前 Worker 请求上下文构造直属上级仓储。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }
}

#[derive(Deserialize)]
struct ManagerGraphRow {
    id: i64,
    manager_id: Option<i64>,
}

impl ManagerChangeRepository for D1ManagerChangeRepository<'_> {
    async fn load_manager_graph(
        &self,
    ) -> Result<HashMap<i64, Option<i64>>, ManagerChangeRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| ManagerChangeRepositoryError::Unavailable)?,
        );
        let result = db
            .prepare("SELECT id, manager_id FROM users WHERE status = 'active'")
            .all()
            .into_send()
            .await
            .map_err(|_| ManagerChangeRepositoryError::Unavailable)?;
        let rows = result
            .results::<ManagerGraphRow>()
            .map_err(|_| ManagerChangeRepositoryError::Unavailable)?;
        Ok(rows
            .into_iter()
            .map(|row| (row.id, row.manager_id))
            .collect())
    }

    async fn change_manager_atomic(
        &mut self,
        actor_id: i64,
        user_id: i64,
        expected_manager_id: Option<i64>,
        new_manager_id: Option<i64>,
        reason: Option<&str>,
        now: i64,
    ) -> Result<(), ManagerChangeRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| ManagerChangeRepositoryError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let user_value = user_id.to_string();
        let old_manager_value = expected_manager_id.map(|id| id.to_string());
        let new_manager_value = new_manager_id.map(|id| id.to_string());
        let now_value = now.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let user = D1Type::Text(user_value.as_str());
        let old_manager = optional_text(old_manager_value.as_deref());
        let new_manager = optional_text(new_manager_value.as_deref());
        let reason = optional_text(reason);
        let now = D1Type::Text(now_value.as_str());

        let update = db
            .prepare(
                "UPDATE users SET manager_id = ?, updated_at = ? WHERE id = ? AND status = 'active' AND manager_id IS ? AND EXISTS (SELECT 1 FROM users actor JOIN user_roles ur ON ur.user_id = actor.id JOIN role_permissions rp ON rp.role_id = ur.role_id JOIN permissions p ON p.id = rp.permission_id WHERE actor.id = ? AND actor.status = 'active' AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND p.permission_key = 'user:change_manager')",
            )
            .bind_refs([&new_manager, &now, &user, &old_manager, &actor])
            .map_err(|_| ManagerChangeRepositoryError::Unavailable)?;
        let audit = db
            .prepare(
                "INSERT INTO manager_change_events (actor_id, user_id, old_manager_id, new_manager_id, reason, created_at) SELECT ?, ?, ?, ?, ?, ? WHERE changes() = 1",
            )
            .bind_refs([&actor, &user, &old_manager, &new_manager, &reason, &now])
            .map_err(|_| ManagerChangeRepositoryError::Unavailable)?;
        let results = db
            .batch(vec![update, audit])
            .into_send()
            .await
            .map_err(|_| ManagerChangeRepositoryError::Unavailable)?;
        if results.len() != 2 || results.iter().any(|result| !result.success()) {
            return Err(ManagerChangeRepositoryError::Unavailable);
        }
        let mut changed = Vec::with_capacity(results.len());
        for result in &results {
            let meta = result
                .meta()
                .map_err(|_| ManagerChangeRepositoryError::Unavailable)?;
            changed.push(
                meta.and_then(|meta| meta.changes)
                    .unwrap_or_default(),
            );
        }
        if changed != [1, 1] {
            return Err(ManagerChangeRepositoryError::Conflict);
        }
        Ok(())
    }
}

fn optional_text(value: Option<&str>) -> D1Type<'_> {
    match value {
        Some(value) => D1Type::Text(value),
        None => D1Type::Null,
    }
}
