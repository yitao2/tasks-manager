//! 全局 HTTP 安全响应头。

use topcoat::{
    context::Cx,
    router::{
        Body, Layer, LayerFuture, Next, Path,
        header::{HeaderName, HeaderValue},
        request::uri,
        response::response_headers,
    },
};

/// 为所有请求添加浏览器安全响应头，包括未匹配路由的错误响应。
pub(crate) struct SecurityHeaders;

impl Layer for SecurityHeaders {
    fn path(&self) -> Option<&Path> {
        None
    }

    fn handle<'a>(&'a self, cx: &'a Cx, body: Body, next: Next<'a>) -> LayerFuture<'a> {
        Box::pin(async move {
            // 静态资源由 Cloudflare Assets 的 public/_headers 统一添加响应头；
            // 跳过 Worker Layer，避免同一安全响应头重复写入。
            if uri(cx).path().starts_with("/_topcoat/assets/") {
                return next.run(cx, body).await;
            }

            // 必须先运行下游。OriginPolicy 等层可能在进入 Handler 前直接拒绝请求，
            // 若提前写入响应头，其拒绝响应可能覆盖这些头，导致 4xx 缺少缓存保护。
            let response = next.run(cx, body).await;

            // 在下游完成后统一补头，覆盖正常响应、未匹配路由和中间件拒绝响应。
            let headers = response_headers(cx);
            // insert 会替换下游已有值，避免同一响应出现重复的缓存控制指令。
            for (name, value) in [
                ("x-content-type-options", "nosniff"),
                ("referrer-policy", "strict-origin-when-cross-origin"),
                ("x-frame-options", "DENY"),
                (
                    "permissions-policy",
                    "camera=(), microphone=(), geolocation=()",
                ),
                ("cross-origin-opener-policy", "same-origin"),
                ("cross-origin-resource-policy", "same-origin"),
                // 页面与 API 可能包含用户资料、Session 状态或一次性凭据，禁止浏览器/CDN 缓存。
                ("cache-control", "no-store"),
            ] {
                headers.insert(
                    HeaderName::from_static(name),
                    HeaderValue::from_static(value),
                );
            }
            response
        })
    }
}
