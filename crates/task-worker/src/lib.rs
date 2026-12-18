//! TeamWork 正式 Cloudflare Worker 运行时入口。

/// D1 账号创建与授权上下文仓储。
pub mod account_repository;
/// 个人、团队和项目进度统计 API。
pub mod analytics_api;
mod app;
/// D1 统一 RBAC 权限查询仓储。
pub mod authorization_repository;
mod delegation_repository;
/// D1 身份与 Session 访问适配器。
pub mod identity_repository;
/// D1 直属上级变更与审计仓储。
pub mod manager_repository;
/// 站内通知列表、未读数与已读操作 API。
pub mod notification_api;
/// 当前用户可访问的团队、项目与成员目录 API。
pub mod organization_api;
/// D1 角色授予与撤销仓储。
pub mod role_repository;
/// 任务状态与进度更新 API。
pub mod task_api;
/// D1 任务创建资源范围授权策略。
pub mod task_policy;
/// 任务详情、事件与进度历史查询 API。
pub mod task_read_api;
/// D1 任务仓储适配器。
pub mod task_repository;
/// Topcoat 产品页面与基础应用壳。
pub mod ui;

topcoat_cloudflare::entrypoint!(app::router);
