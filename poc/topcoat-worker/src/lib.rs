//! TeamWork 的最小 Topcoat Cloudflare Worker 验证程序。

mod app;
mod db;

topcoat_cloudflare::entrypoint!(app::router);
