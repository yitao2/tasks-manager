use serde::Deserialize;
use topcoat::context::Cx;
use web_time::{SystemTime, UNIX_EPOCH};
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use teamwork_identity_application::authorization::{
    AuthorizationRepository, AuthorizationRepositoryError, EffectiveAuthorizationRepository,
};
use teamwork_identity_domain::{
    authorization::{AuthorizationSnapshot, ResourceScope, ScopedPermission},
    delegation::{
        EffectiveAuthorizationSnapshot, EffectivePermission, EffectivePermissionSource,
    },
};

/// 从 D1 读取 RBAC 直接授权与有效代理授权快照。
pub struct D1AuthorizationRepository<'a> {
    cx: &'a Cx,
}

impl<'a> D1AuthorizationRepository<'a> {
    /// 使用当前 Worker 请求上下文构造授权仓储。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }

    async fn database(&self) -> Result<SendWrapper<worker::D1Database>, AuthorizationRepositoryError> {
        Ok(SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| AuthorizationRepositoryError::Unavailable)?,
        ))
    }

    async fn load_direct_snapshot(
        &self,
        user_id: i64,
    ) -> Result<AuthorizationSnapshot, AuthorizationRepositoryError> {
        if user_id <= 0 {
            return Err(AuthorizationRepositoryError::Unavailable);
        }
        let db = self.database().await?;
        let user_value = user_id.to_string();
        let user = D1Type::Text(user_value.as_str());
        let row = db
            .prepare(
                "SELECT u.id AS user_id, (SELECT group_concat(p.permission_key || '|' || ur.scope_type || '|' || COALESCE(CAST(ur.scope_id AS TEXT), '')) FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id LEFT JOIN team_members tm ON ur.scope_type = 'team' AND tm.team_id = ur.scope_id AND tm.user_id = ur.user_id AND tm.status = 'active' LEFT JOIN teams t ON t.id = ur.scope_id AND t.status = 'active' LEFT JOIN project_members pm ON ur.scope_type = 'project' AND pm.project_id = ur.scope_id AND pm.user_id = ur.user_id AND pm.status = 'active' LEFT JOIN projects pr ON pr.id = ur.scope_id AND pr.status = 'active' WHERE ur.user_id = u.id AND ur.revoked_at IS NULL AND (ur.scope_type = 'global' OR (ur.scope_type = 'team' AND tm.id IS NOT NULL AND t.id IS NOT NULL) OR (ur.scope_type = 'project' AND pm.id IS NOT NULL AND pr.id IS NOT NULL))) AS permission_grants FROM users u WHERE u.id = ? AND u.status = 'active' LIMIT 1",
            )
            .bind_refs([&user])
            .map_err(|_| AuthorizationRepositoryError::Unavailable)?
            .first::<AuthorizationRow>(None)
            .into_send()
            .await
            .map_err(|_| AuthorizationRepositoryError::Unavailable)?
            .ok_or(AuthorizationRepositoryError::Unavailable)?;

        let mut permissions = Vec::new();
        if let Some(grants) = row.permission_grants {
            for grant in grants.split(',') {
                let mut parts = grant.splitn(3, '|');
                let permission_key = parts
                    .next()
                    .ok_or(AuthorizationRepositoryError::Unavailable)?;
                let scope_type = parts
                    .next()
                    .ok_or(AuthorizationRepositoryError::Unavailable)?;
                let scope_id = parts
                    .next()
                    .ok_or(AuthorizationRepositoryError::Unavailable)?;
                let scope = parse_scope(scope_type, scope_id)?;
                let permission = ScopedPermission {
                    permission_key: permission_key.to_owned(),
                    scope,
                };
                if !permissions.contains(&permission) {
                    permissions.push(permission);
                }
            }
        }
        Ok(AuthorizationSnapshot {
            user_id: row.user_id,
            permissions,
        })
    }

    async fn load_effective_snapshot(
        &self,
        user_id: i64,
    ) -> Result<EffectiveAuthorizationSnapshot, AuthorizationRepositoryError> {
        if user_id <= 0 {
            return Err(AuthorizationRepositoryError::Unavailable);
        }
        let db = self.database().await?;
        let user_value = user_id.to_string();
        let user = D1Type::Text(user_value.as_str());
        let now_value = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let now_value = i64::try_from(now_value).unwrap_or(i64::MAX).to_string();
        let now = D1Type::Text(now_value.as_str());
        let row = db
            .prepare(
                "SELECT u.id AS user_id, (SELECT group_concat(grant_entry, ',') FROM (SELECT p.permission_key || '|' || ur.scope_type || '|' || COALESCE(CAST(ur.scope_id AS TEXT), '') || '|direct|0' AS grant_entry FROM user_roles ur JOIN role_permissions rp ON rp.role_id=ur.role_id JOIN permissions p ON p.id=rp.permission_id LEFT JOIN team_members tm ON ur.scope_type='team' AND tm.team_id=ur.scope_id AND tm.user_id=ur.user_id AND tm.status='active' LEFT JOIN teams t ON t.id=ur.scope_id AND t.status='active' LEFT JOIN project_members pm ON ur.scope_type='project' AND pm.project_id=ur.scope_id AND pm.user_id=ur.user_id AND pm.status='active' LEFT JOIN projects pr ON pr.id=ur.scope_id AND pr.status='active' WHERE ur.user_id=u.id AND ur.revoked_at IS NULL AND (ur.scope_type='global' OR (ur.scope_type='team' AND tm.id IS NOT NULL AND t.id IS NOT NULL) OR (ur.scope_type='project' AND pm.id IS NOT NULL AND pr.id IS NOT NULL)) UNION SELECT p.permission_key || '|' || d.scope_type || '|' || CAST(d.scope_id AS TEXT) || '|delegated|' || CAST(d.delegator_id AS TEXT) AS grant_entry FROM permission_delegations d JOIN permissions p ON p.id=d.permission_id JOIN users delegator ON delegator.id=d.delegator_id AND delegator.status='active' JOIN user_roles ur ON ur.user_id=d.delegator_id AND ur.scope_type=d.scope_type AND ur.scope_id=d.scope_id AND ur.revoked_at IS NULL JOIN role_permissions rp ON rp.role_id=ur.role_id AND rp.permission_id=d.permission_id WHERE d.delegatee_id=u.id AND d.revoked_at IS NULL AND d.starts_at <= ? AND d.expires_at > ? AND p.delegable=1 AND ((d.scope_type='team' AND EXISTS(SELECT 1 FROM teams t JOIN team_members dm ON dm.team_id=t.id AND dm.user_id=d.delegator_id AND dm.status='active' JOIN team_members em ON em.team_id=t.id AND em.user_id=d.delegatee_id AND em.status='active' WHERE t.id=d.scope_id AND t.status='active')) OR (d.scope_type='project' AND EXISTS(SELECT 1 FROM projects pr JOIN project_members dm ON dm.project_id=pr.id AND dm.user_id=d.delegator_id AND dm.status='active' JOIN project_members em ON em.project_id=pr.id AND em.user_id=d.delegatee_id AND em.status='active' WHERE pr.id=d.scope_id AND pr.status='active'))))) AS permission_grants FROM users u WHERE u.id = ? AND u.status = 'active' LIMIT 1",
            )
            .bind_refs([&now, &now, &user])
            .map_err(|_| AuthorizationRepositoryError::Unavailable)?
            .first::<AuthorizationRow>(None)
            .into_send()
            .await
            .map_err(|_| AuthorizationRepositoryError::Unavailable)?
            .ok_or(AuthorizationRepositoryError::Unavailable)?;

        let mut permissions = Vec::new();
        if let Some(grants) = row.permission_grants {
            for grant in grants.split(',') {
                let mut parts = grant.splitn(5, '|');
                let permission_key = parts
                    .next()
                    .ok_or(AuthorizationRepositoryError::Unavailable)?;
                let scope_type = parts
                    .next()
                    .ok_or(AuthorizationRepositoryError::Unavailable)?;
                let scope_id = parts
                    .next()
                    .ok_or(AuthorizationRepositoryError::Unavailable)?;
                let source = parts
                    .next()
                    .ok_or(AuthorizationRepositoryError::Unavailable)?;
                let delegator_id = parts
                    .next()
                    .ok_or(AuthorizationRepositoryError::Unavailable)?;
                let scope = parse_scope(scope_type, scope_id)?;
                let source = match source {
                    "direct" => EffectivePermissionSource::Direct,
                    "delegated" => EffectivePermissionSource::Delegated {
                        delegator_id: delegator_id
                            .parse()
                            .map_err(|_| AuthorizationRepositoryError::Unavailable)?,
                    },
                    _ => return Err(AuthorizationRepositoryError::Unavailable),
                };
                let permission = EffectivePermission {
                    permission_key: permission_key.to_owned(),
                    scope,
                    source,
                };
                if !permissions.contains(&permission) {
                    permissions.push(permission);
                }
            }
        }
        Ok(EffectiveAuthorizationSnapshot {
            user_id: row.user_id,
            permissions,
        })
    }
}

fn parse_scope(
    scope_type: &str,
    scope_id: &str,
) -> Result<ResourceScope, AuthorizationRepositoryError> {
    match scope_type {
        "global" => Ok(ResourceScope::Global),
        "team" => Ok(ResourceScope::Team(
            scope_id
                .parse()
                .map_err(|_| AuthorizationRepositoryError::Unavailable)?,
        )),
        "project" => Ok(ResourceScope::Project(
            scope_id
                .parse()
                .map_err(|_| AuthorizationRepositoryError::Unavailable)?,
        )),
        _ => Err(AuthorizationRepositoryError::Unavailable),
    }
}

#[derive(Deserialize)]
struct AuthorizationRow {
    user_id: i64,
    permission_grants: Option<String>,
}

impl AuthorizationRepository for D1AuthorizationRepository<'_> {
    async fn load_authorization(
        &self,
        user_id: i64,
    ) -> Result<AuthorizationSnapshot, AuthorizationRepositoryError> {
        self.load_direct_snapshot(user_id).await
    }
}

impl EffectiveAuthorizationRepository for D1AuthorizationRepository<'_> {
    async fn load_effective_authorization(
        &self,
        user_id: i64,
    ) -> Result<EffectiveAuthorizationSnapshot, AuthorizationRepositoryError> {
        self.load_effective_snapshot(user_id).await
    }
}
