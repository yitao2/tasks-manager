use topcoat::{
    Result,
    asset::{Asset, asset},
    router::page,
    view::{View, view},
};

const APP_CSS: Asset = asset!("./assets/app.css");

/// TeamWork 产品入口与基础工作台页面。
#[page("/")]
pub async fn index() -> Result<impl View> {
    Ok(view! {
        <!DOCTYPE html>
        <html lang="zh-CN">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <meta name="color-scheme" content="light">
                <title>"TeamWork · 内部任务协作"</title>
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
                                    <a class="nav-item is-active" href="/">
                                        <span>"▦"</span>
                                        "工作台"
                                    </a>
                                </li>
                                <li>
                                    <span class="nav-item is-disabled" aria-disabled="true">
                                        <span>"☷"</span>
                                        "我的任务"
                                    </span>
                                </li>
                                <li>
                                    <span class="nav-item is-disabled" aria-disabled="true">
                                        <span>"♧"</span>
                                        "团队管理"
                                    </span>
                                </li>
                                <li>
                                    <span class="nav-item is-disabled" aria-disabled="true">
                                        <span>"▤"</span>
                                        "项目管理"
                                    </span>
                                </li>
                                <li>
                                    <span class="nav-item is-disabled" aria-disabled="true">
                                        <span>"♧"</span>
                                        "站内通知"
                                    </span>
                                </li>
                            </ul>
                        </div>
                        <div>
                            <p class="nav-label">"管理"</p>
                            <ul class="nav-list">
                                <li>
                                    <span class="nav-item is-disabled" aria-disabled="true">
                                        <span>"⚙"</span>
                                        "账号与权限"
                                    </span>
                                </li>
                                <li>
                                    <span class="nav-item is-disabled" aria-disabled="true">
                                        <span>"▥"</span>
                                        "统计分析"
                                    </span>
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
                                <h1 class="page-title">"工作台"</h1>
                            </div>
                            <span class="status-pill">
                                <span class="status-dot"></span>
                                "认证验收进行中"
                            </span>
                        </header>
                        <section class="welcome-panel">
                            <h2>"任务协作，从清晰的进度开始"</h2>
                            <p>
                                "TeamWork 用于统一管理任务分配、个人进展、团队协作与项目进度。当前正在搭建正式产品界面；认证和会话安全验收完成前，不会加载或展示任何真实业务数据。"
                            </p>
                        </section>
                        <section class="metric-grid" aria-label="工作台模块状态">
                            <article class="metric-card">
                                <div class="metric-label">"我的任务"</div>
                                <div class="metric-value">"—"</div>
                                <div class="metric-hint">"等待认证与数据接口接入"</div>
                            </article>
                            <article class="metric-card">
                                <div class="metric-label">"团队进度"</div>
                                <div class="metric-value">"—"</div>
                                <div class="metric-hint">"等待组织权限页面接入"</div>
                            </article>
                            <article class="metric-card">
                                <div class="metric-label">"项目进度"</div>
                                <div class="metric-value">"—"</div>
                                <div class="metric-hint">"等待项目工作台接入"</div>
                            </article>
                            <article class="metric-card">
                                <div class="metric-label">"未读通知"</div>
                                <div class="metric-value">"—"</div>
                                <div class="metric-hint">"等待通知中心接入"</div>
                            </article>
                        </section>
                        <h2 class="section-heading">"接下来"</h2>
                        <section class="next-step">
                            <div class="next-step-icon">"✓"</div>
                            <div>
                                <strong>"基础应用壳已接入"</strong>
                                <p>
                                    "下一步将按产品计划接入任务列表与详情、组织和项目工作台、通知中心及管理员页面。所有业务内容均通过已认证的服务端 API 获取。"
                                </p>
                            </div>
                        </section>
                    </main>
                </div>
            </body>
        </html>
    })
}
