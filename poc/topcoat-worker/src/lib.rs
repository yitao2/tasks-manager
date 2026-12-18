//! TeamWork 的最小 Topcoat Cloudflare Worker 验证程序。

mod app;
mod db;
mod identity_repository;
pub mod task_repository;

topcoat_cloudflare::entrypoint!(app::router);
