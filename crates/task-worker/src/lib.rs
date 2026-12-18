//! TeamWork 正式 Cloudflare Worker 运行时入口。

mod app;
/// D1 统一 RBAC 权限查询仓储。
pub mod account_repository;
/// D1 统一 RBAC 权限查询仓储。
pub mod authorization_repository;
/// D1 身份与 Session 访问适配器。
pub mod identity_repository;
/// D1 任务仓储适配器。
pub mod task_repository;

topcoat_cloudflare::entrypoint!(app::router);
