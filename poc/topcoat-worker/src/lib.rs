//! TeamWork 的最小 Topcoat Cloudflare Worker 验证程序。

mod app;
mod db;
/// D1 身份与 Session 访问适配器。
pub mod identity_repository;
pub mod task_repository;

topcoat_cloudflare::entrypoint!(app::router);
