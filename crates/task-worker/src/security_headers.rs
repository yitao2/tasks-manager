//! 全局 HTTP 安全响应头。

use topcoat::{
    context::Cx,
    router::{
        Body, Layer, LayerFuture, Next, Path,
        header::{HeaderName, HeaderValue},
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
