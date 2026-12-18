use topcoat::{
    Result,
    asset::{AssetConfig, RouterBuilderAssetExt},
    context::Cx,
    cookie::RouterBuilderCookieExt,
    router::{Router, RouterBuilderDiscoverExt, module_router, page},
    runtime::RouterBuilderRuntimeExt,
    session::{RouterBuilderSessionExt, SessionConfig},
    view::{View, view},
};

/// 构建正式 TeamWork Worker 路由器。
pub fn router(assets: AssetConfig) -> Router {
    module_router!()
        .discover()
        .cookies()
        .sessions(SessionConfig::default())
        .assets(assets)
        .runtime()
        .build()
}

/// 提供不依赖身份和 D1 的存活探针。
#[page("/health")]
pub async fn health(cx: &Cx) -> Result<impl View> {
    let _ = cx;
    Ok(view! {
        <!DOCTYPE html>
        <html lang="zh-CN">
            <head><meta charset="utf-8"><title>"TeamWork Health"</title></head>
            <body><main><h1>"ok"</h1></main></body>
        </html>
    })
}
