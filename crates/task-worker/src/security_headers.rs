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

            // 将响应头写入请求级槽位；由 Topcoat 在最终响应上统一应用，
            // 因此同样覆盖 OriginLayer 的 403 和未匹配路由响应。
            let headers = response_headers(cx);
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
                headers.append(
                    HeaderName::from_static(name),
                    HeaderValue::from_static(value),
                );
            }
            next.run(cx, body).await
        })
    }
}
