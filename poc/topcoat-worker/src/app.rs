use serde::Deserialize;
use topcoat::{
    Result,
    asset::{AssetConfig, RouterBuilderAssetExt},
    context::Cx,
    router::{
        Router, RouterBuilderDiscoverExt, RouterBuilderRuntimeExt,
        content::Form,
        page, route,
    },
    view::{View, view},
};

/// 构建 TeamWork POC 的 Topcoat 路由器。
///
/// # 参数
/// - `assets`：Cloudflare Worker 提供的静态资源配置。
///
/// # 返回
/// 已注册页面、服务端路由和运行时能力的路由器。
pub fn router(assets: AssetConfig) -> Router {
    topcoat::router::module_router!()
        .discover()
        .assets(assets)
        .runtime()
        .build()
}

/// 渲染最小首页，用于验证 Topcoat 服务端渲染。
///
/// # 参数
/// - `_cx`：当前请求上下文。
///
/// # 返回
/// 包含服务端表单的 HTML 页面。
#[page]
pub async fn page(_cx: &Cx) -> Result<impl View> {
    Ok(view! {
        <!DOCTYPE html>
        <html lang="zh-CN">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <title>"TeamWork Phase 0"</title>
                topcoat::runtime::script()
                <style>
                    "body { font-family: sans-serif; max-width: 720px; margin: 48px auto; padding: 0 20px; color: #202124; }"
                    "input, button { padding: 8px 12px; margin-top: 8px; }"
                </style>
            </head>
            <body>
                <h1>"TeamWork 技术验证"</h1>
                <p>"该页面由 Rust + Topcoat 在 Cloudflare Worker 运行时服务端渲染。"</p>
                <form method="post" action="/submit">
                    <label for="message">"输入一段内容，提交到 Rust 服务端：" </label>
                    <br>
                    <input id="message" name="message" required maxlength="120">
                    <button type="submit">"提交验证"</button>
                </form>
            </body>
        </html>
    })
}

#[derive(Deserialize)]
struct SubmitForm {
    message: String,
}

/// 处理首页表单，验证请求数据能够进入 Rust 服务端路由。
///
/// # 参数
/// - `_cx`：当前请求上下文。
/// - `Form(form)`：由表单提交的数据。
///
/// # 返回
/// 显示服务端接收到的内容的 HTML 页面。
#[route(POST)]
async fn submit(_cx: &Cx, Form(form): Form<SubmitForm>) -> Result<impl View> {
    let message = form.message.trim().to_owned();
    Ok(view! {
        <!DOCTYPE html>
        <html lang="zh-CN">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <title>"TeamWork 服务端交互验证"</title>
                topcoat::runtime::script()
            </head>
            <body>
                <main>
                    <h1>"服务端交互成功"</h1>
                    <p>"以下内容由 Rust Worker 接收并返回："</p>
                    <output>(message)</output>
                    <p><a href="/">"返回首页"</a></p>
                </main>
            </body>
        </html>
    })
}
