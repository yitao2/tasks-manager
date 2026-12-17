use serde::Deserialize;
use topcoat::{
    Result,
    asset::{AssetConfig, RouterBuilderAssetExt},
    context::Cx,
    router::{Router, RouterBuilderDiscoverExt, content::Form, module_router, page},
    runtime::RouterBuilderRuntimeExt,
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
    module_router!().discover().assets(assets).runtime().build()
}

/// 渲染最小首页，用于验证 Topcoat 服务端渲染。
///
/// # 参数
/// - `_cx`：当前请求上下文。
///
/// # 返回
/// 包含服务端表单的 HTML 页面。
#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    let _ = cx;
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
                    <input id="message" name="message" required={true} maxlength="120">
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
#[page(POST "/submit")]
async fn submit(cx: &Cx, Form(form): Form<SubmitForm>) -> Result<impl View> {
    let _ = cx;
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

/// 展示 D1 中最近创建的验证记录。
///
/// # 参数
/// - `cx`：当前请求上下文，用于获取 D1 Binding。
///
/// # 返回
/// 展示记录数量和记录内容的服务端渲染页面。
#[page("/items")]
async fn items(cx: &Cx) -> Result<impl View> {
    let items = crate::db::list_items(cx).await?;
    let count = items.len();
    let listing = items
        .iter()
        .map(|item| format!("#{} {} (版本 {})", item.id, item.name, item.version))
        .collect::<Vec<_>>()
        .join("；");
    Ok(view! {
        <!DOCTYPE html>
        <html lang="zh-CN">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <title>"TeamWork D1 验证"</title>
                topcoat::runtime::script()
            </head>
            <body>
                <main>
                    <h1>"TeamWork D1 验证"</h1>
                    <p>"当前记录数：" (count)</p>
                    <p>(listing)</p>
                    <form method="post" action="/create_item">
                        <label for="name">"记录名称：" </label>
                        <input id="name" name="name" required={true} maxlength="120">
                        <button type="submit">"创建记录"</button>
                    </form>
                </main>
            </body>
        </html>
    })
}

#[derive(Deserialize)]
struct ItemForm {
    name: String,
}

/// 接收表单并通过 D1 参数绑定创建记录。
///
/// # 参数
/// - `cx`：当前请求上下文。
/// - `Form(form)`：提交的记录名称。
///
/// # 返回
/// 展示新记录 ID 的服务端渲染页面。
#[page(POST "/create_item")]
async fn create_item(cx: &Cx, Form(form): Form<ItemForm>) -> Result<impl View> {
    let name = form.name.trim();
    if name.is_empty() || name.len() > 120 {
        return Err(topcoat::Error::msg("记录名称长度必须为 1 至 120 字节"));
    }
    let id = crate::db::create_item(cx, name).await?;
    Ok(view! {
        <!DOCTYPE html>
        <html lang="zh-CN">
            <head><meta charset="utf-8"><title>"D1 创建成功"</title></head>
            <body>
                <h1>"D1 创建成功"</h1>
                <p>"新记录 ID：" (id)</p>
                <a href="/items">"查看记录"</a>
            </body>
        </html>
    })
}

/// 执行两条 D1 Batch 插入语句。
///
/// # 参数
/// - `cx`：当前请求上下文。
///
/// # 返回
/// 显示 Batch 实际写入行数的页面。
#[page(POST "/batch_items")]
async fn batch_items(cx: &Cx) -> Result<impl View> {
    let results = crate::db::batch_create_items(cx, "Batch 记录 A", "Batch 记录 B").await?;
    let changed = results.iter().sum::<usize>();
    Ok(view! {
        <html lang="zh-CN">
            <body>
                <h1>"D1 Batch 执行完成"</h1>
                <p>"语句数量：" (results.len())</p>
                <p>"写入行数：" (changed)</p>
                <a href="/items">"查看记录"</a>
            </body>
        </html>
    })
}

/// 检查 D1 Batch 失败时是否回滚前序写入。
///
/// # 参数
/// - `cx`：当前请求上下文。
///
/// # 返回
/// 显示本地 D1 是否满足整体回滚预期。
#[page(POST "/batch_rollback_check")]
async fn batch_rollback_check(cx: &Cx) -> Result<impl View> {
    let marker = "Phase0 Batch Rollback Probe";
    let rolled_back = crate::db::verify_batch_rollback(cx, marker).await?;
    let status = if rolled_back {
        "通过：前序写入已回滚"
    } else {
        "失败：未观察到预期回滚"
    };
    Ok(view! {
        <html lang="zh-CN">
            <body>
                <h1>"D1 Batch 回滚验证"</h1>
                <p>(status)</p>
                <a href="/items">"查看记录"</a>
            </body>
        </html>
    })
}

#[derive(Deserialize)]
struct UpdateItemForm {
    id: i32,
    version: i32,
    name: String,
}

/// 使用版本条件更新 D1 记录。
///
/// # 参数
/// - `cx`：当前请求上下文。
/// - `Form(form)`：记录 ID、预期版本和新名称。
///
/// # 返回
/// 显示实际更新行数，用于识别乐观锁冲突。
#[page(POST "/update_item")]
async fn update_item(cx: &Cx, Form(form): Form<UpdateItemForm>) -> Result<impl View> {
    let changed = crate::db::update_item(cx, form.id, form.version, form.name.trim()).await?;
    let status = if changed == 1 {
        "更新成功"
    } else {
        "版本冲突或记录不存在"
    };
    Ok(view! {
        <html lang="zh-CN">
            <body>
                <h1>"D1 乐观锁更新"</h1>
                <p>(status)</p>
                <p>"受影响行数：" (changed)</p>
                <a href="/items">"查看记录"</a>
            </body>
        </html>
    })
}

#[derive(Deserialize)]
struct DeleteItemForm {
    id: i32,
}

/// 删除指定 D1 验证记录。
///
/// # 参数
/// - `cx`：当前请求上下文。
/// - `Form(form)`：待删除记录的 ID。
///
/// # 返回
/// 显示实际删除行数。
#[page(POST "/delete_item")]
async fn delete_item(cx: &Cx, Form(form): Form<DeleteItemForm>) -> Result<impl View> {
    let changed = crate::db::delete_item(cx, form.id).await?;
    Ok(view! {
        <html lang="zh-CN">
            <body>
                <h1>"D1 删除操作完成"</h1>
                <p>"受影响行数：" (changed)</p>
                <a href="/items">"查看记录"</a>
            </body>
        </html>
    })
}
