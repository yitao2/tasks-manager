use topcoat::{
    Result,
    asset::{Asset, asset},
    router::page,
    view::{View, view},
};

const APP_CSS: Asset = asset!("./assets/app.css");

fn render_page(title: &'static str, description: &'static str, active: &'static str) -> impl View {
    view! {
        <!DOCTYPE html>
        <html lang="zh-CN">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <meta name="color-scheme" content="light">
                <title>"TeamWork · " (title)</title>
                <link rel="stylesheet" href=(APP_CSS)>
                topcoat::runtime::script()
            </head>
            <body>
                <div class="app-shell">
                    <aside class="sidebar">
                        <a class="brand" href="/">
                            <span class="brand-mark">"T"</span>
                            "TeamWork"
                        </a>
                        <div>
                            <p class="nav-label">"工作空间"</p>
                            <ul class="nav-list">
                                <li>
                                    <a
                                        class=(if active == "dashboard" { "nav-item is-active" } else { "nav-item" })
                                        href="/"
                                    >
                                        <span>"▦"</span>
                                        "工作台"
                                    </a>
                                </li>
                                <li>
                                    <a
                                        class=(if active == "my-tasks" { "nav-item is-active" } else { "nav-item" })
                                        href="/my-tasks"
                                    >
                                        <span>"☷"</span>
                                        "我的任务"
                                    </a>
                                </li>
                                <li>
                                    <a
                                        class=(if active == "teams" { "nav-item is-active" } else { "nav-item" })
                                        href="/teams"
                                    >
                                        <span>"♧"</span>
                                        "团队管理"
                                    </a>
                                </li>
                                <li>
                                    <a
                                        class=(if active == "projects" { "nav-item is-active" } else { "nav-item" })
                                        href="/projects"
                                    >
                                        <span>"▤"</span>
                                        "项目管理"
                                    </a>
                                </li>
                                <li>
                                    <a
                                        class=(if active == "notifications" { "nav-item is-active" } else { "nav-item" })
                                        href="/notifications"
                                    >
                                        <span>"♧"</span>
                                        "站内通知"
                                    </a>
                                </li>
                            </ul>
                        </div>
                        <div>
                            <p class="nav-label">"管理"</p>
                            <ul class="nav-list">
                                <li>
                                    <a
                                        class=(if active == "admin-users" { "nav-item is-active" } else { "nav-item" })
                                        href="/admin/users"
                                    >
                                        <span>"⚙"</span>
                                        "账号与权限"
                                    </a>
                                </li>
                                <li>
                                    <a
                                        class=(if active == "reports" { "nav-item is-active" } else { "nav-item" })
                                        href="/reports"
                                    >
                                        <span>"▥"</span>
                                        "统计分析"
                                    </a>
                                </li>
                            </ul>
                        </div>
                        <div class="sidebar-note">
                            "内部协作空间"
                            <br>
                            "业务数据仅在服务端认证与授权验收通过后开放。"
                        </div>
                    </aside>
                    <main class="main-area">
                        <header class="topbar">
                            <div>
                                <p class="eyebrow">"TEAMWORK / WORKSPACE"</p>
                                <h1 class="page-title">(title)</h1>
                            </div>
                            <span class="status-pill">
                                <span class="status-dot"></span>
                                "认证验收进行中"
                            </span>
                        </header>
                        <section class="welcome-panel">
                            <h2>(title)</h2>
                            <p>(description)</p>
                        </section>
                        <h2 class="section-heading">"当前状态"</h2>
                        <section class="next-step">
                            <div class="next-step-icon">"i"</div>
                            <div>
                                <strong>"页面路由已建立，真实数据尚未开放"</strong>
                                <p>
                                    "认证、Session 与资源授权验收完成前，此页面不会读取或展示业务数据。后续将直接接入正式 Worker API，不使用模拟用户或演示数据。"
                                </p>
                            </div>
                        </section>
                    </main>
                </div>
            </body>
        </html>
    }
}

/// TeamWork 产品入口与个人工作台页面。
#[page("/")]
pub async fn index() -> Result<impl View> {
    Ok(render_page(
        "工作台",
        "统一查看个人任务、团队进度、项目状态与站内通知。认证验收完成后，将从当前用户的授权范围加载真实摘要。",
        "dashboard",
    ))
}

/// 我的任务列表页面。
#[page("/my-tasks")]
pub async fn my_tasks() -> Result<impl View> {
    Ok(render_page(
        "我的任务",
        "集中查看分配给自己和由自己创建的任务，并按状态、优先级、团队与项目筛选。",
        "my-tasks",
    ))
}

/// 团队管理与团队工作台页面。
#[page("/teams")]
pub async fn teams() -> Result<impl View> {
    Ok(render_page(
        "团队管理",
        "查看授权团队、成员工作量与多层级汇报关系。团队成员关系与角色授权分别管理。",
        "teams",
    ))
}

/// 项目管理与项目进度页面。
#[page("/projects")]
pub async fn projects() -> Result<impl View> {
    Ok(render_page(
        "项目管理",
        "查看授权项目、项目成员、任务分布与项目进度。项目数据按服务端项目 Scope 隔离。",
        "projects",
    ))
}

/// 站内通知中心页面。
#[page("/notifications")]
pub async fn notifications() -> Result<impl View> {
    Ok(render_page(
        "站内通知",
        "查看与本人直接相关的任务通知，支持未读筛选、单条已读与全部已读。",
        "notifications",
    ))
}

/// 管理员账号与权限管理页面。
#[page("/admin/users")]
pub async fn admin_users() -> Result<impl View> {
    Ok(render_page(
        "账号与权限",
        "管理账号、逐级直属下级、团队/项目角色、临时代理授权与审计记录。",
        "admin-users",
    ))
}

/// 个人、团队和项目统计分析页面。
#[page("/reports")]
pub async fn reports() -> Result<impl View> {
    Ok(render_page(
        "统计分析",
        "汇总个人、团队与项目进度；时间趋势和逾期指标将在业务时区口径冻结后接入。",
        "reports",
    ))
}
