use serde::Deserialize;
use topcoat::context::Cx;
use web_time::{SystemTime, UNIX_EPOCH};
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use teamwork_identity_application::authorization::{
    AuthorizationRepository, AuthorizationRepositoryError,
};
use teamwork_identity_domain::authorization::{
    AuthorizationSnapshot, ResourceScope, ScopedPermission,
};

/// 从统一 RBAC 表读取当前用户有效权限的 D1 仓储。
pub struct D1AuthorizationRepository<'a> {
    cx: &'a Cx,
}

impl<'a> D1AuthorizationRepository<'a> {
    /// 使用当前 Worker 请求上下文创建 RBAC 仓储。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }
}

#[derive(Deserialize)]
struct AuthorizationRow {
    user_id: i64,
    permission_grants: Option<String>,
}

fn convert_row(
    row: AuthorizationRow,
) -> Result<AuthorizationSnapshot, AuthorizationRepositoryError> {
    let mut permissions = Vec::new();
    for entry in row
        .permission_grants
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .filter(|entry| !entry.is_empty())
    {
        let mut fields = entry.splitn(3, '|');
        let permission_key = fields
            .next()
            .ok_or(AuthorizationRepositoryError::Unavailable)?;
        let scope_type = fields
            .next()
            .ok_or(AuthorizationRepositoryError::Unavailable)?;
        let scope_id = fields
            .next()
            .ok_or(AuthorizationRepositoryError::Unavailable)?;
        let scope = match scope_type {
            "global" if scope_id.is_empty() => ResourceScope::Global,
            "team" => ResourceScope::Team(
                scope_id
                    .parse()
                    .map_err(|_| AuthorizationRepositoryError::Unavailable)?,
            ),
            "project" => ResourceScope::Project(
                scope_id
                    .parse()
                    .map_err(|_| AuthorizationRepositoryError::Unavailable)?,
            ),
            _ => return Err(AuthorizationRepositoryError::Unavailable),
        };
        permissions.push(ScopedPermission {
            permission_key: permission_key.to_owned(),
            scope,
        });
    }
    Ok(AuthorizationSnapshot {
        user_id: row.user_id,
        permissions,
    })
}

impl AuthorizationRepository for D1AuthorizationRepository<'_> {
    async fn load_authorization(
        &self,
        user_id: i64,
    ) -> Result<AuthorizationSnapshot, AuthorizationRepositoryError> {
        if user_id <= 0 {
            return Err(AuthorizationRepositoryError::Unavailable);
        }
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| AuthorizationRepositoryError::Unavailable)?,
        );
        let user_id_value = user_id.to_string();
        let user_id = D1Type::Text(user_id_value.as_str());
        let now_value = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let now_value = i64::try_from(now_value).unwrap_or(i64::MAX).to_string();
        let now = D1Type::Text(now_value.as_str());
        let row = db
            .prepare(
                "SELECT u.id AS user_id, (SELECT group_concat(grant_entry, ',') FROM (SELECT p.permission_key || '|' || ur.scope_type || '|' || COALESCE(CAST(ur.scope_id AS TEXT), '') AS grant_entry FROM user_roles ur JOIN role_permissions rp ON rp.role_id=ur.role_id JOIN permissions p ON p.id=rp.permission_id LEFT JOIN team_members tm ON ur.scope_type='team' AND tm.team_id=ur.scope_id AND tm.user_id=ur.user_id AND tm.status='active' LEFT JOIN teams t ON t.id=ur.scope_id AND t.status='active' LEFT JOIN project_members pm ON ur.scope_type='project' AND pm.project_id=ur.scope_id AND pm.user_id=ur.user_id AND pm.status='active' LEFT JOIN projects pr ON pr.id=ur.scope_id AND pr.status='active' WHERE ur.user_id=u.id AND ur.revoked_at IS NULL AND (ur.scope_type='global' OR (ur.scope_type='team' AND tm.id IS NOT NULL AND t.id IS NOT NULL) OR (ur.scope_type='project' AND pm.id IS NOT NULL AND pr.id IS NOT NULL)) UNION SELECT p.permission_key || '|' || d.scope_type || '|' || CAST(d.scope_id AS TEXT) AS grant_entry FROM permission_delegations d JOIN permissions p ON p.id=d.permission_id JOIN users delegator ON delegator.id=d.delegator_id AND delegator.status='active' JOIN user_roles ur ON ur.user_id=d.delegator_id AND ur.scope_type=d.scope_type AND ur.scope_id=d.scope_id AND ur.revoked_at IS NULL JOIN role_permissions rp ON rp.role_id=ur.role_id AND rp.permission_id=d.permission_id WHERE d.delegatee_id=u.id AND d.revoked_at IS NULL AND d.starts_at <= ? AND d.expires_at > ? AND p.delegable=1 AND ((d.scope_type='team' AND EXISTS(SELECT 1 FROM teams t JOIN team_members dm ON dm.team_id=t.id AND dm.user_id=d.delegator_id AND dm.status='active' JOIN team_members em ON em.team_id=t.id AND em.user_id=d.delegatee_id AND em.status='active' WHERE t.id=d.scope_id AND t.status='active')) OR (d.scope_type='project' AND EXISTS(SELECT 1 FROM projects pr JOIN project_members dm ON dm.project_id=pr.id AND dm.user_id=d.delegator_id AND dm.status='active' JOIN project_members em ON em.project_id=pr.id AND em.user_id=d.delegatee_id AND em.status='active' WHERE pr.id=d.scope_id AND pr.status='active'))))) AS permission_grants FROM users u WHERE u.id = ? AND u.status = 'active' LIMIT 1",
            )
            .bind_refs([&now, &now, &user_id])
            .map_err(|_| AuthorizationRepositoryError::Unavailable)?
            .first::<AuthorizationRow>(None)
            .into_send()
            .await
            .map_err(|_| AuthorizationRepositoryError::Unavailable)?
            .ok_or(AuthorizationRepositoryError::Unavailable)?;
        convert_row(row)
    }
}
