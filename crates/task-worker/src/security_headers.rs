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

            let result = next.run(cx, body).await;
            match result {
                Ok(mut response) => {
                    // 成功响应已经生成，可直接替换 Session 等下游 Layer 设置的
                    // Cache-Control，避免出现 private, no-store, no-store。
                    let headers = response.headers_mut();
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
                    Ok(response)
                }
                Err(error) => {
                    // Topcoat 在 Layer 链外把错误转换为 4xx/5xx；
                    // 使用响应头槽位，确保错误响应也获得相同的安全策略。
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
                        ("cache-control", "no-store"),
                    ] {
                        headers.insert(
                            HeaderName::from_static(name),
                            HeaderValue::from_static(value),
                        );
                    }
                    Err(error)
                }
            }
        })
    }
}
