use serde::Deserialize;
#[cfg(feature = "poc-session-tests")]
use topcoat::session;

use topcoat::{
    Result,
    asset::{AssetConfig, RouterBuilderAssetExt},
    context::Cx,
    cookie::RouterBuilderCookieExt,
    router::{Router, RouterBuilderDiscoverExt, content::Form, module_router, page},
    runtime::RouterBuilderRuntimeExt,
    session::{RouterBuilderSessionExt, SessionConfig},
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
    module_router!()
        .discover()
        .cookies()
        .sessions(SessionConfig::default())
        .assets(assets)
        .runtime()
        .build()
}

/// 渲染最小首页，用于验证 Topcoat 服务端渲染。
///
/// # 参数
/// - `cx`：当前请求上下文。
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
                    <input id="message" name="message" required="" maxlength="120">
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
/// - `cx`：当前请求上下文。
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
    let records = crate::db::list_items(cx).await?;
    let count = records.len();
    let listing = records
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
                        <input id="name" name="name" required="" maxlength="120">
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
    id: i64,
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
    id: i64,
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

#[cfg(feature = "poc-session-tests")]
#[derive(Deserialize)]
struct TestSessionStartForm {
    user_id: i64,
}

#[cfg(feature = "poc-session-tests")]
#[derive(Deserialize)]
struct TestSessionItemForm {
    name: String,
}

/// 创建仅供 Phase 0 使用的模拟用户会话。
///
/// # 参数
/// - `cx`：当前请求上下文。
/// - `Form(form)`：测试用户 ID；该入口不执行真实账号认证。
///
/// # 返回
/// 显示测试会话创建结果的页面。
#[cfg(feature = "poc-session-tests")]
#[page(POST "/test/session/start")]
async fn start_test_session(cx: &Cx, Form(form): Form<TestSessionStartForm>) -> Result<impl View> {
    let session = session::start(cx).await?;
    if let Err(error) = crate::db::store_session(cx, form.user_id, &session).await {
        let _ = session::stop(cx).await;
        return Err(error);
    }
    let status = format!("测试会话创建成功，用户 ID：{}", form.user_id);
    Ok(view! {
        <html lang="zh-CN">
            <body>
                <h1>"Session 创建验证"</h1>
                <p>(status)</p>
            </body>
        </html>
    })
}

/// 查询当前 Cookie 对应的有效会话用户。
///
/// # 参数
/// - `cx`：当前请求上下文。
///
/// # 返回
/// 显示当前用户 ID；没有有效会话时显示未登录状态。
#[cfg(feature = "poc-session-tests")]
#[page("/test/session")]
async fn test_session(cx: &Cx) -> Result<impl View> {
    let status = match crate::db::current_session_user(cx).await? {
        Some(user_id) => format!("当前会话用户：{}", user_id),
        None => "无有效会话".to_owned(),
    };
    Ok(view! {
        <html lang="zh-CN">
            <body>
                <h1>"Session 当前用户"</h1>
                <p>(status)</p>
            </body>
        </html>
    })
}

/// 为当前会话用户创建一条私有测试记录。
///
/// # 参数
/// - `cx`：当前请求上下文。
/// - `Form(form)`：测试记录名称。
///
/// # 返回
/// 显示创建结果；未登录请求不会写入数据。
#[cfg(feature = "poc-session-tests")]
#[page(POST "/test/session/items")]
async fn create_test_user_item(
    cx: &Cx,
    Form(form): Form<TestSessionItemForm>,
) -> Result<impl View> {
    let status = match crate::db::current_session_user(cx).await? {
        Some(user_id) => {
            let name = form.name.trim();
            if name.is_empty() || name.len() > 120 {
                return Err(topcoat::Error::msg("测试记录名称长度必须为 1 至 120 字节"));
            }
            crate::db::create_user_item(cx, user_id, name).await?;
            format!("用户 {} 创建记录成功", user_id)
        }
        None => "无有效会话".to_owned(),
    };
    Ok(view! {
        <html lang="zh-CN">
            <body>
                <h1>"Session 用户数据写入"</h1>
                <p>(status)</p>
            </body>
        </html>
    })
}

/// 只列出当前会话用户自己的测试记录。
///
/// # 参数
/// - `cx`：当前请求上下文。
///
/// # 返回
/// 显示当前用户可见的记录，不返回其他用户的数据。
#[cfg(feature = "poc-session-tests")]
#[page("/test/session/items")]
async fn list_test_user_items(cx: &Cx) -> Result<impl View> {
    let user_id = crate::db::current_session_user(cx).await?;
    let user_items = match user_id {
        Some(user_id) => crate::db::list_user_items(cx, user_id).await?,
        None => Vec::new(),
    };
    let status = match user_id {
        Some(user_id) => format!("当前用户：{}", user_id),
        None => "无有效会话".to_owned(),
    };
    let listing = user_items
        .iter()
        .map(|item| format!("#{} {}", item.id, item.name))
        .collect::<Vec<_>>()
        .join("；");
    Ok(view! {
        <html lang="zh-CN">
            <body>
                <h1>"Session 用户数据隔离"</h1>
                <p>(status)</p>
                <p>(listing)</p>
            </body>
        </html>
    })
}

/// 轮换当前会话 Token，并在 D1 中原子替换旧 TokenHash。
///
/// # 参数
/// - `cx`：当前请求上下文。
///
/// # 返回
/// 显示 Token 轮换结果；D1 更新失败时会尝试撤销旧 Token。
#[cfg(feature = "poc-session-tests")]
#[page(POST "/test/session/rotate")]
async fn rotate_test_session(cx: &Cx) -> Result<impl View> {
    let status = if let Some(user_id) = crate::db::current_session_user(cx).await? {
        if let Some(rotation) = session::rotate(cx).await? {
            match crate::db::rotate_session(cx, &rotation.revoked, &rotation.session, user_id).await
            {
                Ok(()) => "会话 Token 轮换成功".to_owned(),
                Err(error) => {
                    let _ = crate::db::revoke_session(cx, &rotation.revoked).await;
                    let _ = session::stop(cx).await;
                    return Err(error);
                }
            }
        } else {
            "无有效会话".to_owned()
        }
    } else {
        "无有效会话".to_owned()
    };
    Ok(view! {
        <html lang="zh-CN">
            <body>
                <h1>"Session Token 轮换"</h1>
                <p>(status)</p>
            </body>
        </html>
    })
}

/// 撤销当前会话记录并清理浏览器 Cookie。
///
/// # 参数
/// - `cx`：当前请求上下文。
///
/// # 返回
/// 显示会话退出完成状态。
#[cfg(feature = "poc-session-tests")]
#[page(POST "/test/session/stop")]
async fn stop_test_session(cx: &Cx) -> Result<impl View> {
    if let Some(hash) = session::token_hash(cx).await? {
        crate::db::revoke_session(cx, &hash).await?;
    }
    let _ = session::stop(cx).await?;
    Ok(view! {
        <html lang="zh-CN">
            <body>
                <h1>"Session 已退出"</h1>
            </body>
        </html>
    })
}

/// 将当前会话记录设置为过期，用于验证服务端过期检查。
///
/// # 参数
/// - `cx`：当前请求上下文。
///
/// # 返回
/// 显示过期测试操作完成状态。
#[cfg(feature = "poc-session-tests")]
#[page(POST "/test/session/expire")]
async fn expire_test_session(cx: &Cx) -> Result<impl View> {
    if let Some(hash) = session::token_hash(cx).await? {
        crate::db::expire_session(cx, &hash).await?;
    }
    Ok(view! {
        <html lang="zh-CN">
            <body>
                <h1>"Session 已设置为过期"</h1>
            </body>
        </html>
    })
}
