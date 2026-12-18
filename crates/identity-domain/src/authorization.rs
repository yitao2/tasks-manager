//! 基于统一 RBAC 授权事实来源的资源范围权限判定。

/// 权限判定所针对的资源范围。
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ResourceScope {
    /// 公司全局资源范围。
    Global,
    /// 指定团队资源范围。
    Team(i64),
    /// 指定项目资源范围。
    Project(i64),
}

/// 已从持久化 RBAC 关系解析出的单项权限。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScopedPermission {
    /// 稳定权限标识，例如 `task:create`。
    pub permission_key: String,
    /// 权限被授予的资源范围。
    pub scope: ResourceScope,
}

/// 当前用户的有效授权快照。
///
/// 快照必须由服务端从有效 Session、user_roles、roles、role_permissions、permissions
/// 及对应成员关系查询构造；不得从客户端提交的角色或权限字段构造。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorizationSnapshot {
    /// 当前已认证用户 ID。
    pub user_id: i64,
    /// 当前用户有效权限集合。
    pub permissions: Vec<ScopedPermission>,
}

impl AuthorizationSnapshot {
    /// 判断用户是否在指定资源范围内拥有某项权限。
    ///
    /// 默认拒绝；普通 global 权限不会自动扩展到 team/project scope。
    /// 只有明确授予 global scope 的 `system:admin` 才具有跨范围管理能力。
    pub fn has_permission(&self, permission_key: &str, target: ResourceScope) -> bool {
        if self.user_id <= 0 {
            return false;
        }
        if self.permissions.iter().any(|grant| {
            grant.permission_key == "system:admin" && grant.scope == ResourceScope::Global
        }) {
            return true;
        }
        self.permissions
            .iter()
            .any(|grant| grant.permission_key == permission_key && grant.scope == target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(permissions: Vec<ScopedPermission>) -> AuthorizationSnapshot {
        AuthorizationSnapshot {
            user_id: 7,
            permissions,
        }
    }

    fn grant(key: &str, scope: ResourceScope) -> ScopedPermission {
        ScopedPermission {
            permission_key: key.to_owned(),
            scope,
        }
    }

    #[test]
    fn permission_requires_exact_resource_scope() {
        let auth = snapshot(vec![grant("task:assign", ResourceScope::Team(10))]);
        assert!(auth.has_permission("task:assign", ResourceScope::Team(10)));
        assert!(!auth.has_permission("task:assign", ResourceScope::Team(20)));
        assert!(!auth.has_permission("task:assign", ResourceScope::Project(10)));
        assert!(!auth.has_permission("task:assign", ResourceScope::Global));
    }

    #[test]
    fn global_permission_does_not_implicitly_grant_resource_permissions() {
        let auth = snapshot(vec![grant("user:create", ResourceScope::Global)]);
        assert!(auth.has_permission("user:create", ResourceScope::Global));
        assert!(!auth.has_permission("user:create", ResourceScope::Team(10)));
        assert!(!auth.has_permission("task:read", ResourceScope::Team(10)));
    }

    #[test]
    fn only_explicit_global_system_admin_grant_bypasses_scope_matching() {
        let auth = snapshot(vec![grant("system:admin", ResourceScope::Global)]);
        assert!(auth.has_permission("task:assign", ResourceScope::Team(10)));
        assert!(auth.has_permission("project:manage", ResourceScope::Project(100)));
        assert!(auth.has_permission("user:create", ResourceScope::Global));

        let invalid = snapshot(vec![grant("system:admin", ResourceScope::Team(10))]);
        assert!(!invalid.has_permission("task:assign", ResourceScope::Team(20)));
    }

    #[test]
    fn missing_permissions_and_invalid_actor_fail_closed() {
        let auth = snapshot(Vec::new());
        assert!(!auth.has_permission("task:read", ResourceScope::Team(10)));
        let invalid = AuthorizationSnapshot {
            user_id: 0,
            permissions: vec![grant("system:admin", ResourceScope::Global)],
        };
        assert!(!invalid.has_permission("task:read", ResourceScope::Team(10)));
    }
}
