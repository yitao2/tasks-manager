//! TeamWork 正式 Cloudflare Worker 运行时入口。

/// KDF 发布门禁未通过时 fail-closed 的认证适配器。
mod auth_kdf_gate;
/// 固定参数 Web Crypto PBKDF2 候选实现；未通过资源验收前不得注入生产路由。
#[allow(dead_code)]
mod auth_kdf_pbkdf2_candidate;
/// 全局浏览器安全响应头层。
mod security_headers;

/// D1 账号终态归档与关联授权撤销原子仓储。
mod account_archive_repository;
/// D1 账号创建与授权上下文仓储。
pub mod account_repository;
/// D1 账号禁用/启用与 Session 撤销原子仓储。
mod account_status_repository;
/// 首个系统管理员初始化的 D1 原子仓储。
pub mod admin_bootstrap_repository;
mod app;

/// 重导出 API 模块，同时使其实际定义位于 app Router 的发现树内。
pub use app::{
    analytics_api, audit_api, csv, notification_api, organization_api, task_api, task_read_api,
};
/// D1 统一 RBAC 权限查询仓储。
pub mod authorization_repository;
mod delegation_repository;
/// D1 身份与 Session 访问适配器。
pub mod identity_repository;
/// 登录凭据与 HMAC 共享限流 D1 仓储。
pub mod login_repository;
pub mod manager_repository;
/// D1 直属上级变更与审计仓储。
mod membership_repository;
/// 首次登录、强制改密和主动改密的 D1 仓储。
pub mod password_change_repository;
/// 管理员密码重置和旧 Session 撤销的 D1 仓储。
pub mod password_reset_repository;
/// D1 角色授予与撤销仓储。
pub mod role_repository;
/// D1 任务创建资源范围授权策略。
pub mod task_policy;
/// D1 任务仓储适配器。
pub mod task_repository;

topcoat_cloudflare::entrypoint!(app::router);
