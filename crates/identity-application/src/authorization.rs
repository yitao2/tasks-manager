use teamwork_identity_domain::{
    authorization::AuthorizationSnapshot,
    delegation::EffectiveAuthorizationSnapshot,
};

/// RBAC 权限快照读取错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthorizationRepositoryError {
    /// 授权数据或存储不可用。
    Unavailable,
}

/// 读取用户直接授予的有效权限；代理权限不得通过此接口返回。
#[allow(async_fn_in_trait)]
pub trait AuthorizationRepository {
    /// 返回用户当前直接拥有的 RBAC 权限快照。
    async fn load_authorization(
        &self,
        user_id: i64,
    ) -> Result<AuthorizationSnapshot, AuthorizationRepositoryError>;
}

/// 读取包含有效代理权限的授权快照；只供业务资源授权和权限展示使用。
#[allow(async_fn_in_trait)]
pub trait EffectiveAuthorizationRepository {
    /// 返回用户当前直接权限与有效代理权限的合并快照。
    async fn load_effective_authorization(
        &self,
        user_id: i64,
    ) -> Result<EffectiveAuthorizationSnapshot, AuthorizationRepositoryError>;
}
