use topcoat::{
    Result,
    asset::{Asset, asset},
    context::Cx,
    router::{page, path_param},
    view::{View, view},
};

const APP_CSS: Asset = asset!("./assets/app.css");
const TASKS_JS: Asset = asset!("./assets/tasks.js");

path_param!(task_id: i64);

fn render_page(
    __cx: &Cx,
    title: &'static str,
    description: &'static str,
    active: &'static str,
    task_id: Option<i64>,
) -> impl View {
    let task_id_value = task_id.unwrap_or_default();

    view! {
        <!DOCTYPE html>
        <html lang="zh-CN">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <meta name="color-scheme" content="light">
                <title>"TeamWork · " (title)</title>
                <link rel="stylesheet" href=(APP_CSS)>
                if active == "my-tasks" || active == "work-logs" || active == "dashboard" || active == "teams" || active == "projects" || active == "task-detail" || active == "notifications" || active == "reports" || active == "admin-users" || active == "admin-settings" || active == "login" || active == "change-password" || active == "setup" {
                    <script type="module" src=(TASKS_JS)></script>
                }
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
                                        class=(if active == "work-logs" { "nav-item is-active" } else { "nav-item" })
                                        href="/work-logs"
                                    >
                                        <span>"◷"</span>
                                        "我的进展记录"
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
                                <li>
                                    <a
                                        class=(if active == "admin-settings" { "nav-item is-active" } else { "nav-item" })
                                        href="/admin/settings"
                                    >
                                        <span>"▤"</span>
                                        "系统设置与备份"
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
                            <div class="topbar-actions">
                                <span class="status-pill">
                                    <span class="status-dot"></span>
                                    "认证验收进行中"
                                </span>
                                <a
                                    id="change-password-link"
                                    class="session-logout-button"
                                    href="/change-password"
                                    hidden=""
                                >
                                    "修改密码"
                                </a>
                                <button
                                    type="button"
                                    id="logout-button"
                                    class="session-logout-button"
                                    hidden=""
                                >
                                    "退出登录"
                                </button>
                                <span
                                    id="logout-message"
                                    class="session-logout-message"
                                    role="status"
                                    aria-live="polite"
                                    hidden=""
                                ></span>
                            </div>
                        </header>
                        <section class="welcome-panel">
                            <h2>(title)</h2>
                            <p>(description)</p>
                        </section>
                        if active == "setup" {
                            <section class="detail-card auth-panel">
                                <h2>"初始化首个系统管理员"</h2>
                                <p class="directory-hint">"仅用于空数据库首次初始化。需要预先在 Worker Secret 中配置 AUTH_BOOTSTRAP_TOKEN；数据库创建第一个账号后，该初始化接口将永久关闭。此流程不开放公开注册。"</p>
                                <form id="admin-bootstrap-form" class="task-create-form">
                                    <label class="task-form-field">
                                        <span>"一次性初始化令牌"</span>
                                        <input id="admin-bootstrap-token" name="bootstrap_token" type="password" minlength="32" maxlength="512" autocomplete="off" required="required">
                                    </label>
                                    <label class="task-form-field">
                                        <span>"管理员登录用户名"</span>
                                        <input id="admin-bootstrap-username" name="username" type="text" maxlength="128" autocomplete="username" required="required">
                                    </label>
                                    <label class="task-form-field">
                                        <span>"管理员显示名称"</span>
                                        <input id="admin-bootstrap-display-name" name="display_name" type="text" maxlength="120" required="required">
                                    </label>
                                    <label class="task-form-field">
                                        <span>"联系邮箱（可选）"</span>
                                        <input id="admin-bootstrap-email" name="email" type="email" maxlength="320" autocomplete="off">
                                    </label>
                                    <button id="admin-bootstrap-submit" type="submit">"初始化管理员"</button>
                                </form>
                                <p id="admin-bootstrap-message" class="dashboard-message" role="status" aria-live="polite"></p>
                                <section id="admin-bootstrap-credential" class="detail-card" hidden="hidden">
                                    <h3>"一次性初始密码"</h3>
                                    <p class="directory-hint">"请立即通过安全渠道保存。关闭页面后无法再次读取；管理员首次登录必须修改密码。"</p>
                                    <p><strong id="admin-bootstrap-username-result"></strong></p>
                                    <code id="admin-bootstrap-password-result"></code>
                                    <button id="admin-bootstrap-copy" class="directory-action" type="button">"复制初始密码"</button>
                                    <a class="directory-action" href="/login">"前往登录"</a>
                                </section>
                            </section>
                        } else if active == "login" {
                            <section class="detail-card auth-panel">
                                <h2>"登录 TeamWork"</h2>
                                <p class="directory-hint">"请输入管理员创建的公司账号。系统不开放公开注册。"</p>
                                <form id="login-form" class="task-create-form">
                                    <label class="task-form-field">
                                        <span>"登录用户名"</span>
                                        <input id="login-username" name="username" type="text" maxlength="128" autocomplete="username" required="required">
                                    </label>
                                    <label class="task-form-field">
                                        <span>"密码"</span>
                                        <input id="login-password" name="password" type="password" maxlength="1024" autocomplete="current-password" required="required">
                                    </label>
                                    <button id="login-submit" type="submit">"登录"</button>
                                </form>
                                <p id="login-message" class="dashboard-message" role="status" aria-live="polite"></p>
                            </section>
                        } else if active == "change-password" {
                            <section class="detail-card auth-panel">
                                <h2>"首次登录 / 修改密码"</h2>
                                <p class="directory-hint">"首次登录、管理员重置密码后必须修改密码。修改成功后所有旧会话将失效，需要重新登录。"</p>
                                <form id="change-password-form" class="task-create-form">
                                    <label class="task-form-field">
                                        <span>"当前密码 / 初始密码"</span>
                                        <input id="change-password-current" name="current_password" type="password" maxlength="1024" autocomplete="current-password" required="required">
                                    </label>
                                    <label class="task-form-field">
                                        <span>"新密码（至少 12 字节）"</span>
                                        <input id="change-password-new" name="new_password" type="password" minlength="12" maxlength="1024" autocomplete="new-password" required="required">
                                    </label>
                                    <label class="task-form-field">
                                        <span>"确认新密码"</span>
                                        <input id="change-password-confirm" name="confirm_password" type="password" minlength="12" maxlength="1024" autocomplete="new-password" required="required">
                                    </label>
                                    <button id="change-password-submit" type="submit">"保存新密码"</button>
                                </form>
                                <p id="change-password-message" class="dashboard-message" role="status" aria-live="polite"></p>
                            </section>
                        } else if active == "dashboard" {
                            <section class="metric-grid" id="dashboard-metrics" aria-label="个人任务统计">
                                <article class="metric-card">
                                    <div class="metric-label">"任务总数"</div>
                                    <div class="metric-value" data-summary="total_task_count">"—"</div>
                                </article>
                                <article class="metric-card">
                                    <div class="metric-label">"待处理"</div>
                                    <div class="metric-value" data-summary="todo_count">"—"</div>
                                </article>
                                <article class="metric-card">
                                    <div class="metric-label">"进行中"</div>
                                    <div class="metric-value" data-summary="in_progress_count">"—"</div>
                                </article>
                                <article class="metric-card">
                                    <div class="metric-label">"已阻塞"</div>
                                    <div class="metric-value" data-summary="blocked_count">"—"</div>
                                </article>
                                <article class="metric-card">
                                    <div class="metric-label">"待验收"</div>
                                    <div class="metric-value" data-summary="review_count">"—"</div>
                                </article>
                                <article class="metric-card">
                                    <div class="metric-label">"已完成"</div>
                                    <div class="metric-value" data-summary="done_count">"—"</div>
                                </article>
                            </section>
                            <p
                                id="dashboard-message"
                                class="dashboard-message"
                                role="status"
                                aria-live="polite"
                            >
                                "正在加载个人工作台…"
                            </p>
                        } else if active == "my-tasks" {
                            <section class="task-panel" aria-label="我的任务列表">
                                <div class="task-toolbar">
                                    <label for="task-status">"任务状态"</label>
                                    <select id="task-status">
                                        <option value="">"全部状态"</option>
                                        <option value="todo">"待处理"</option>
                                        <option value="in_progress">"进行中"</option>
                                        <option value="blocked">"已阻塞"</option>
                                        <option value="review">"待验收"</option>
                                        <option value="done">"已完成"</option>
                                        <option value="cancelled">"已取消"</option>
                                    </select>
                                    <label for="task-priority">"优先级"</label>
                                    <select id="task-priority">
                                        <option value="">"全部优先级"</option>
                                        <option value="urgent">"紧急"</option>
                                        <option value="high">"高"</option>
                                        <option value="normal">"普通"</option>
                                        <option value="low">"低"</option>
                                    </select>
                                    <label for="task-due-date-from">"截止日期从"</label>
                                    <input id="task-due-date-from" type="date">
                                    <label for="task-due-date-to">"截止日期至"</label>
                                    <input id="task-due-date-to" type="date">
                                    <button id="task-due-date-clear" class="task-filter-clear" type="button">"清除日期"</button>
                                    <span id="task-due-date-hint" class="task-date-filter-hint" hidden="hidden">
                                        "启用截止日期范围时，没有截止日期的任务不会显示。"
                                    </span>
                                    <label for="task-team">"所属团队"</label>
                                    <select id="task-team">
                                        <option value="">"全部团队"</option>
                                    </select>
                                    <label for="task-project">"所属项目"</label>
                                    <select id="task-project">
                                        <option value="">"全部项目"</option>
                                    </select>
                                    <span
                                        id="task-list-message"
                                        class="task-list-message"
                                        role="status"
                                        aria-live="polite"
                                    >
                                        "正在加载任务…"
                                    </span>
                                </div>
                                <div class="task-table-wrap">
                                    <table class="task-table">
                                        <thead>
                                            <tr>
                                                <th>"任务编号"</th>
                                                <th>"任务标题"</th>
                                                <th>"状态"</th>
                                                <th>"优先级"</th>
                                                <th>"进度"</th>
                                                <th>"截止日期"</th>
                                            </tr>
                                        </thead>
                                        <tbody id="task-list-body">
                                            <tr><td colspan="6">"正在加载任务…"</td></tr>
                                        </tbody>
                                    </table>
                                </div>
                                <div class="task-pagination">
                                    <button id="task-load-more" type="button" hidden="hidden" disabled="disabled">
                                        "加载更多"
                                    </button>
                                </div>
                            </section>
                        } else if active == "teams" {
                            <section id="team-resource-management" class="detail-card" hidden="hidden">
                                <h2>"团队资源管理"</h2>
                                <form id="team-resource-create-form" class="task-create-form">
                                    <label class="task-form-field">
                                        <span>"团队标识（创建后不可修改）"</span>
                                        <input id="team-resource-key" maxlength="48" pattern="[a-z0-9][a-z0-9-]*[a-z0-9]|[a-z0-9]" required="required">
                                    </label>
                                    <label class="task-form-field">
                                        <span>"团队名称"</span>
                                        <input id="team-resource-name" maxlength="120" required="required">
                                    </label>
                                    <label class="task-form-field">
                                        <span>"团队说明"</span>
                                        <textarea id="team-resource-description" maxlength="2000" rows="2"></textarea>
                                    </label>
                                    <label class="task-form-field">
                                        <span>"初始团队经理"</span>
                                        <select id="team-resource-manager" required="required"></select>
                                    </label>
                                    <button id="team-resource-create-button" type="submit">"创建团队"</button>
                                </form>
                                <form id="team-resource-filter-form" class="task-create-form">
                                    <label class="task-form-field">
                                        <span>"团队状态"</span>
                                        <select id="team-resource-status">
                                            <option value="active">"有效团队"</option>
                                            <option value="archived">"已归档团队"</option>
                                        </select>
                                    </label>
                                    <button type="submit">"筛选"</button>
                                </form>
                                <p id="team-resource-action-message" class="dashboard-message" role="status" aria-live="polite"></p>
                            </section>
                            <section class="directory-panel">
                                <p
                                    id="team-directory-message"
                                    class="dashboard-message"
                                    role="status"
                                    aria-live="polite"
                                >
                                    "正在加载授权团队…"
                                </p>
                                <div id="team-directory" class="directory-grid"></div>
                            </section>
                        } else if active == "projects" {
                            <section id="project-resource-management" class="detail-card" hidden="hidden">
                                <h2>"项目资源管理"</h2>
                                <form id="project-resource-create-form" class="task-create-form">
                                    <label class="task-form-field">
                                        <span>"所属团队"</span>
                                        <select id="project-resource-team" required="required"></select>
                                    </label>
                                    <label class="task-form-field">
                                        <span>"项目标识（创建后不可修改）"</span>
                                        <input id="project-resource-key" maxlength="48" pattern="[a-z0-9][a-z0-9-]*[a-z0-9]|[a-z0-9]" required="required">
                                    </label>
                                    <label class="task-form-field">
                                        <span>"项目名称"</span>
                                        <input id="project-resource-name" maxlength="120" required="required">
                                    </label>
                                    <label class="task-form-field">
                                        <span>"项目说明"</span>
                                        <textarea id="project-resource-description" maxlength="2000" rows="2"></textarea>
                                    </label>
                                    <label class="task-form-field" id="project-resource-leader-field" hidden="hidden">
                                        <span>"初始项目负责人（可选）"</span>
                                        <select id="project-resource-leader"></select>
                                    </label>
                                    <button id="project-resource-create-button" type="submit">"创建项目"</button>
                                </form>
                                <form id="project-resource-filter-form" class="task-create-form">
                                    <label class="task-form-field">
                                        <span>"项目状态"</span>
                                        <select id="project-resource-status">
                                            <option value="active">"有效项目"</option>
                                            <option value="archived">"已归档项目"</option>
                                        </select>
                                    </label>
                                    <button type="submit">"筛选"</button>
                                </form>
                                <p id="project-resource-action-message" class="dashboard-message" role="status" aria-live="polite"></p>
                            </section>
                            <section class="directory-panel">
                                <p
                                    id="project-directory-message"
                                    class="dashboard-message"
                                    role="status"
                                    aria-live="polite"
                                >
                                    "正在加载授权项目…"
                                </p>
                                <div id="project-directory" class="directory-grid"></div>
                            </section>
                        } else if active == "task-detail" {
                            <section id="task-detail" class="detail-layout" data-task-id=(task_id_value)>
                                <p id="task-detail-message" class="dashboard-message" role="status" aria-live="polite">
                                    "正在加载任务详情…"
                                </p>
                                <div id="task-detail-summary" class="detail-card"></div>
                                <div class="detail-columns">
                                    <section class="detail-card">
                                        <h2>"任务事件时间线"</h2>
                                        <ol id="task-events" class="history-list"></ol>
                                    </section>
                                    <section class="detail-card">
                                        <h2>"进度更新记录"</h2>
                                        <ol id="task-updates" class="history-list"></ol>
                                    </section>
                                </div>
                            </section>
                        } else if active == "work-logs" {
                            <section id="work-logs" class="reports-panel">
                                <p id="work-logs-message" class="dashboard-message" role="status" aria-live="polite">
                                    "正在读取本人提交的进度记录…"
                                </p>
                                <ol id="work-logs-list" class="history-list"></ol>
                                <div class="task-pagination">
                                    <button id="work-logs-load-more" type="button" hidden="hidden" disabled="disabled">
                                        "加载更多"
                                    </button>
                                </div>
                                <p class="directory-hint">
                                    "仅显示当前登录用户本人提交、且当前仍有权访问的任务进度记录；移出团队或项目后，历史记录不会绕过现有 Scope 授权。"
                                </p>
                            </section>
                        } else if active == "notifications" {
                            <section class="notification-panel">
                                <div class="notification-toolbar">
                                    <span id="notification-unread-count" class="status-pill">"未读数量：—"</span>
                                    <p id="notification-message" class="dashboard-message" role="status" aria-live="polite">
                                        "正在加载站内通知…"
                                    </p>
                                </div>
                                <ol id="notification-list" class="notification-list"></ol>
                                <div class="task-pagination">
                                    <button id="notification-load-more" type="button" hidden="hidden" disabled="disabled">
                                        "加载更多"
                                    </button>
                                </div>
                                <p class="directory-hint">
                                    "当前支持查看通知记录、未读数量，以及逐条或全部标记为已读。"
                                </p>
                            </section>
                        } else if active == "admin-users" {
                            <section id="admin-management" class="reports-panel">
                                <p id="admin-message" class="dashboard-message" role="status" aria-live="polite">
                                    "正在读取当前用户的管理权限…"
                                </p>
                                <section id="global-user-directory" class="detail-card" hidden="hidden">
                                    <h2>"全公司账号目录"</h2>
                                    <form id="global-user-directory-filter" class="task-create-form">
                                        <label class="task-form-field">
                                            <span>"账号状态"</span>
                                            <select id="global-user-directory-status">
                                                <option value="">"全部状态"</option>
                                                <option value="pending">"待激活"</option>
                                                <option value="active">"正常"</option>
                                                <option value="disabled">"已禁用"</option>
                                                <option value="archived">"已归档"</option>
                                            </select>
                                        </label>
                                        <label class="task-form-field">
                                            <span>"账号 / 显示名称"</span>
                                            <input id="global-user-directory-search" type="search" maxlength="100" placeholder="按账号或显示名称搜索">
                                        </label>
                                        <button id="global-user-directory-search-button" type="submit">"搜索"</button>
                                    </form>
                                    <p id="global-user-directory-message" class="dashboard-message" role="status" aria-live="polite"></p>
                                    <div id="global-user-directory-list" class="directory-detail"></div>
                                    <button id="global-user-directory-more" class="directory-action" type="button" hidden="hidden">"加载更多"</button>
                                </section>
                                <section id="manager-user-directory" class="detail-card" hidden="hidden">
                                    <h2>"直属下级账号目录"</h2>
                                    <form id="manager-user-directory-filter" class="task-create-form">
                                        <label class="task-form-field">
                                            <span>"团队范围"</span>
                                            <select id="manager-user-directory-team" required="required"></select>
                                        </label>
                                        <label class="task-form-field">
                                            <span>"账号状态"</span>
                                            <select id="manager-user-directory-status">
                                                <option value="">"全部状态"</option>
                                                <option value="pending">"待激活"</option>
                                                <option value="active">"正常"</option>
                                                <option value="disabled">"已禁用"</option>
                                                <option value="archived">"已归档"</option>
                                            </select>
                                        </label>
                                        <label class="task-form-field">
                                            <span>"账号 / 显示名称"</span>
                                            <input id="manager-user-directory-search" type="search" maxlength="100" placeholder="按账号或显示名称搜索">
                                        </label>
                                        <button id="manager-user-directory-search-button" type="submit">"搜索"</button>
                                    </form>
                                    <p id="manager-user-directory-message" class="dashboard-message" role="status" aria-live="polite"></p>
                                    <div id="manager-user-directory-list" class="directory-detail"></div>
                                    <button id="manager-user-directory-more" class="directory-action" type="button" hidden="hidden">"加载更多"</button>
                                </section>
                                <section class="detail-card">
                                    <h2>"团队账号目录"</h2>
                                    <label class="task-form-field">
                                        <span>"团队范围"</span>
                                        <select id="admin-directory-team"></select>
                                    </label>
                                    <button id="admin-directory-refresh" class="directory-action" type="button">"刷新成员目录"</button>
                                    <p id="admin-directory-message" class="dashboard-message" role="status" aria-live="polite"></p>
                                    <div id="admin-directory-members" class="directory-detail"></div>
                                </section>
                                <section id="membership-management" class="detail-card">
                                    <h2>"团队与项目成员管理"</h2>
                                    <p class="directory-hint">"成员资格与角色授权相互独立。移出团队会级联终止该团队下所有项目成员关系，并永久撤销相关角色和代理；重新加入不会恢复历史授权。"</p>
                                    <div class="detail-columns">
                                        <section id="team-membership-panel" class="detail-card">
                                            <h3>"团队成员"</h3>
                                            <form id="team-membership-form" class="task-create-form">
                                                <label class="task-form-field">
                                                    <span>"团队范围"</span>
                                                    <select id="team-membership-scope" required="required"></select>
                                                </label>
                                                <label class="task-form-field">
                                                    <span>"可加入直属下级"</span>
                                                    <select id="team-membership-candidate" required="required"></select>
                                                </label>
                                                <button id="team-membership-add-button" type="submit">"加入/重新加入团队"</button>
                                            </form>
                                            <p id="team-membership-message" class="dashboard-message" role="status" aria-live="polite"></p>
                                            <ol id="team-membership-list" class="history-list"></ol>
                                        </section>
                                        <section id="project-membership-panel" class="detail-card">
                                            <h3>"项目成员"</h3>
                                            <form id="project-membership-form" class="task-create-form">
                                                <label class="task-form-field">
                                                    <span>"项目范围"</span>
                                                    <select id="project-membership-scope" required="required"></select>
                                                </label>
                                                <label class="task-form-field">
                                                    <span>"可加入项目的团队成员"</span>
                                                    <select id="project-membership-candidate" required="required"></select>
                                                </label>
                                                <button id="project-membership-add-button" type="submit">"加入/重新加入项目"</button>
                                            </form>
                                            <p id="project-membership-message" class="dashboard-message" role="status" aria-live="polite"></p>
                                            <ol id="project-membership-list" class="history-list"></ol>
                                        </section>
                                    </div>
                                </section>
                                <section class="detail-card">
                                    <h2>"团队与项目角色管理"</h2>
                                    <p class="directory-hint">"角色授予必须遵循经理→主管→组长→成员的逐级规则；项目成员角色只管理项目成员资格，不会创建账号。服务端会重新校验授权范围。"</p>
                                    <form id="role-management-form" class="task-create-form">
                                        <label class="task-form-field">
                                            <span>"资源类型"</span>
                                            <select id="role-scope-type">
                                                <option value="team">"团队"</option>
                                                <option value="project">"项目"</option>
                                            </select>
                                        </label>
                                        <label class="task-form-field">
                                            <span>"资源范围"</span>
                                            <select id="role-scope-id" required="required"></select>
                                        </label>
                                        <label class="task-form-field">
                                            <span>"目标成员"</span>
                                            <select id="role-target-user" required="required"></select>
                                        </label>
                                        <label class="task-form-field">
                                            <span>"角色"</span>
                                            <select id="role-key" required="required"></select>
                                        </label>
                                        <button type="submit" id="role-grant-button">"授予角色"</button>
                                        <button type="button" id="role-revoke-button">"撤销角色"</button>
                                    </form>
                                    <p id="role-management-message" class="dashboard-message" role="status" aria-live="polite"></p>
                                </section>
                                <section class="detail-card">
                                    <h2>"临时代理授权"</h2>
                                    <p class="directory-hint">"只能委派本人直接持有且允许代理的权限；代理人必须属于相同团队或项目。权限范围、有效期和撤销由服务端校验。"</p>
                                    <form id="delegation-management-form" class="task-create-form">
                                        <label class="task-form-field">
                                            <span>"资源类型"</span>
                                            <select id="delegation-scope-type">
                                                <option value="team">"团队"</option>
                                                <option value="project">"项目"</option>
                                            </select>
                                        </label>
                                        <label class="task-form-field">
                                            <span>"资源范围"</span>
                                            <select id="delegation-scope-id" required="required"></select>
                                        </label>
                                        <label class="task-form-field">
                                            <span>"代理人"</span>
                                            <select id="delegation-target-user" required="required"></select>
                                        </label>
                                        <label class="task-form-field">
                                            <span>"委派权限"</span>
                                            <select id="delegation-permission" required="required"></select>
                                        </label>
                                        <label class="task-form-field">
                                            <span>"开始时间"</span>
                                            <input id="delegation-start" type="datetime-local" required="required">
                                        </label>
                                        <label class="task-form-field">
                                            <span>"到期时间"</span>
                                            <input id="delegation-expiry" type="datetime-local" required="required">
                                        </label>
                                        <button type="submit" id="delegation-create-button">"创建代理授权"</button>
                                    </form>
                                    <p id="delegation-message" class="dashboard-message" role="status" aria-live="polite"></p>
                                    <ol id="delegation-list" class="history-list"></ol>
                                </section>
                                <section id="manager-management" class="detail-card" hidden="hidden">
                                    <h2>"直属上级维护"</h2>
                                    <p class="directory-hint">"仅系统管理员可调整汇报链；服务端会执行环检测并将变更与审计事件原子提交。"</p>
                                    <form id="manager-change-form" class="task-create-form">
                                        <label class="task-form-field">
                                            <span>"团队范围"</span>
                                            <select id="manager-scope-id" required="required"></select>
                                        </label>
                                        <label class="task-form-field">
                                            <span>"目标成员"</span>
                                            <select id="manager-target-user" required="required"></select>
                                        </label>
                                        <label class="task-form-field">
                                            <span>"新的直属上级（可清空）"</span>
                                            <select id="manager-new-manager"></select>
                                        </label>
                                        <label class="task-form-field">
                                            <span>"调整原因"</span>
                                            <input id="manager-change-reason" type="text" maxlength="500" required="required">
                                        </label>
                                        <button type="submit">"保存直属上级"</button>
                                    </form>
                                    <p id="manager-change-message" class="dashboard-message" role="status" aria-live="polite"></p>
                                </section>
                                <section id="account-create-panel" class="detail-card" hidden="hidden">
                                    <h2>"创建账号"</h2>
                                    <p class="directory-hint">"系统管理员可全局创建非系统管理员账号；具有直属创建权限的团队管理者只能在授权团队创建直属下一层级账号。初始密码仅在本次成功响应显示一次。"</p>
                                    <form id="account-create-form" class="task-create-form">
                                        <label class="task-form-field">
                                            <span>"登录用户名"</span>
                                            <input id="account-create-username" name="username" type="text" maxlength="128" autocomplete="off" required="required">
                                        </label>
                                        <label class="task-form-field">
                                            <span>"显示名称"</span>
                                            <input id="account-create-display-name" name="display_name" type="text" maxlength="120" required="required">
                                        </label>
                                        <label class="task-form-field">
                                            <span>"联系邮箱（可选）"</span>
                                            <input id="account-create-email" name="email" type="email" maxlength="320" autocomplete="off">
                                        </label>
                                        <label class="task-form-field">
                                            <span>"所属团队"</span>
                                            <select id="account-create-team"></select>
                                        </label>
                                        <label id="account-create-manager-field" class="task-form-field" hidden="hidden">
                                            <span>"直属上级（仅系统管理员可指定）"</span>
                                            <select id="account-create-manager"></select>
                                        </label>
                                        <label class="task-form-field">
                                            <span>"账号角色"</span>
                                            <select id="account-create-role" required="required">
                                                <option value="member">"普通成员"</option>
                                                <option value="team_leader">"团队组长"</option>
                                                <option value="team_supervisor">"团队主管"</option>
                                                <option value="team_manager">"团队经理"</option>
                                            </select>
                                        </label>
                                        <button id="account-create-submit" type="submit">"创建账号"</button>
                                    </form>
                                    <p id="account-create-message" class="dashboard-message" role="status" aria-live="polite"></p>
                                    <section id="one-time-credential" class="detail-card" hidden="hidden">
                                        <h3>"一次性初始密码"</h3>
                                        <p class="directory-hint">"请通过安全渠道交付给新成员。此密码不会再次从系统读取；用户首次登录后必须修改密码。"</p>
                                        <p><strong id="one-time-credential-username"></strong></p>
                                        <code id="one-time-credential-password"></code>
                                        <button id="one-time-credential-copy" class="directory-action" type="button">"复制初始密码"</button>
                                    </section>
                                </section>
                                <section id="audit-management" class="detail-card" hidden="hidden">
                                    <h2>"管理审计"</h2>
                                    <p class="directory-hint">"审计记录包含公司级账号、会话、角色、成员与任务管理操作。查询与导出均由独立的全局权限控制。"</p>
                                    <form id="audit-filter-form" class="audit-filter-form">
                                        <label class="task-form-field">
                                            <span>"开始时间"</span>
                                            <input id="audit-from" type="datetime-local">
                                        </label>
                                        <label class="task-form-field">
                                            <span>"结束时间（不包含）"</span>
                                            <input id="audit-to" type="datetime-local">
                                        </label>
                                        <label class="task-form-field">
                                            <span>"操作者 ID"</span>
                                            <input id="audit-actor-id" type="number" min="1">
                                        </label>
                                        <label class="task-form-field">
                                            <span>"目标类型"</span>
                                            <select id="audit-target-type">
                                                <option value="">"全部目标"</option>
                                                <option value="user">"用户"</option>
                                                <option value="session">"会话"</option>
                                                <option value="team">"团队"</option>
                                                <option value="project">"项目"</option>
                                                <option value="task">"任务"</option>
                                            </select>
                                        </label>
                                        <label class="task-form-field">
                                            <span>"目标 ID"</span>
                                            <input id="audit-target-id" type="number" min="1">
                                        </label>
                                        <label class="task-form-field">
                                            <span>"操作类型"</span>
                                            <select id="audit-action">
                                                <option value="">"全部操作"</option>
                                                <option value="account.created">"创建账号"</option>
                                                <option value="account.updated">"更新账号资料"</option>
                                                <option value="account.disabled">"禁用账号"</option>
                                                <option value="account.enabled">"启用账号"</option>
                                                <option value="account.archived">"归档账号"</option>
                                                <option value="password.reset">"重置密码"</option>
                                                <option value="password.changed">"修改密码"</option>
                                                <option value="session.created">"创建会话"</option>
                                                <option value="session.revoked">"撤销会话"</option>
                                                <option value="role.granted">"授予角色"</option>
                                                <option value="role.revoked">"撤销角色"</option>
                                                <option value="team.created">"创建团队"</option>
                                                <option value="team.updated">"更新团队"</option>
                                                <option value="team.archived">"归档团队"</option>
                                                <option value="team.restored">"恢复团队"</option>
                                                <option value="team.member_added">"加入团队"</option>
                                                <option value="team.member_removed">"移出团队"</option>
                                                <option value="project.created">"创建项目"</option>
                                                <option value="project.updated">"更新项目"</option>
                                                <option value="project.archived">"归档项目"</option>
                                                <option value="project.restored">"恢复项目"</option>
                                                <option value="project.member_added">"加入项目"</option>
                                                <option value="project.member_removed">"移出项目"</option>
                                                <option value="task.created">"创建任务"</option>
                                                <option value="task.updated">"更新任务"</option>
                                                <option value="task.status_changed">"变更任务状态"</option>
                                                <option value="task.progress_updated">"更新任务进度"</option>
                                                <option value="audit.exported">"导出数据"</option>
                                            </select>
                                        </label>
                                        <div class="audit-filter-actions">
                                            <button id="audit-search-button" type="submit">"查询审计"</button>
                                            <button id="audit-export-button" type="button" class="directory-action" hidden="hidden">"导出筛选结果 CSV"</button>
                                        </div>
                                    </form>
                                    <p id="audit-message" class="dashboard-message" role="status" aria-live="polite"></p>
                                    <ol id="audit-list" class="history-list"></ol>
                                    <button id="audit-load-more" class="directory-action" type="button" hidden="hidden">"加载更多"</button>
                                </section>
                            </section>
                        } else if active == "admin-settings" {
                            <section id="admin-settings" class="reports-panel">
                                <div class="reports-heading-row">
                                    <p id="settings-message" class="dashboard-message" role="status" aria-live="polite">
                                        "正在读取系统运行与备份登记状态…"
                                    </p>
                                    <button id="settings-refresh" class="directory-action" type="button">"刷新状态"</button>
                                </div>
                                <section class="detail-card">
                                    <h2>"系统与数据库状态"</h2>
                                    <dl id="settings-system-info" class="directory-summary"></dl>
                                </section>
                                <section class="detail-card">
                                    <h2>"备份登记状态"</h2>
                                    <dl id="settings-backup-info" class="directory-summary"></dl>
                                    <p class="directory-hint">"应用不会读取外部备份介质。这里的“未登记”只表示 Worker 没有备份 manifest 登记记录，请在受控运维终端核对实际密文与 manifest。"</p>
                                </section>
                                <section class="detail-card">
                                    <h2>"备份与恢复 Runbook"</h2>
                                    <div id="settings-runbook"></div>
                                </section>
                                <section class="detail-card">
                                    <h2>"操作边界"</h2>
                                    <p class="directory-hint">"此页面只读，不执行远程 D1 导出、导入、Time Travel restore、migration、资源创建或部署。远程数据操作和生产 binding 切换必须单独授权，并在受控终端执行。"</p>
                                </section>
                            </section>
                        } else if active == "reports" {
                            <section id="reports" class="reports-panel">
                                <p id="reports-message" class="dashboard-message" role="status" aria-live="polite">
                                    "正在汇总个人、团队与项目统计…"
                                </p>
                                <section class="reports-section">
                                    <div class="reports-heading-row">
                                        <h2>"个人任务概览"</h2>
                                        <button id="reports-personal-csv" class="directory-action" type="button">"下载个人状态 CSV"</button>
                                        <button id="reports-personal-time-csv" class="directory-action" type="button">"下载个人时间统计 CSV"</button>
                                    </div>
                                    <div id="reports-personal-summary" class="metric-grid"></div>
                                    <div class="reports-heading-row">
                                        <h3>"个人时间统计"</h3>
                                        <div class="reports-export-controls">
                                            <label for="reports-personal-window">"统计周期"</label>
                                            <select id="reports-personal-window">
                                                <option value="7">"最近 7 天"</option>
                                                <option value="30" selected="selected">"最近 30 天"</option>
                                                <option value="90">"最近 90 天"</option>
                                            </select>
                                            <label for="reports-trend-granularity">"趋势粒度"</label>
                                            <select id="reports-trend-granularity">
                                                <option value="day" selected="selected">"按日"</option>
                                                <option value="week">"按周"</option>
                                                <option value="month">"按月"</option>
                                            </select>
                                        </div>
                                    </div>
                                    <p id="reports-personal-time-window" class="directory-hint"></p>
                                    <div id="reports-personal-time-summary" class="metric-grid"></div>
                                    <div id="reports-personal-time-trend" class="reports-grid"></div>
                                </section>
                                <section class="reports-section">
                                    <div class="reports-heading-row">
                                        <h2>"团队工作量"</h2>
                                        <div class="reports-export-controls">
                                            <label for="reports-team-csv-scope">"团队范围"</label>
                                            <select id="reports-team-csv-scope">
                                                <option value="">"选择团队"</option>
                                            </select>
                                            <button id="reports-team-csv" class="directory-action" type="button" disabled="disabled">"下载工作量 CSV"</button>
                                            <button id="reports-team-time-csv" class="directory-action" type="button" disabled="disabled">"下载时间统计 CSV"</button>
                                        </div>
                                    </div>
                                    <div id="reports-team-summary" class="reports-grid"></div>
                                </section>
                                <section class="reports-section">
                                    <div class="reports-heading-row">
                                        <h2>"项目进度"</h2>
                                        <div class="reports-export-controls">
                                            <label for="reports-project-csv-scope">"项目范围"</label>
                                            <select id="reports-project-csv-scope">
                                                <option value="">"选择项目"</option>
                                            </select>
                                            <button id="reports-project-csv" class="directory-action" type="button" disabled="disabled">"下载进度 CSV"</button>
                                            <button id="reports-project-time-csv" class="directory-action" type="button" disabled="disabled">"下载时间统计 CSV"</button>
                                        </div>
                                    </div>
                                    <div id="reports-project-summary" class="reports-grid"></div>
                                </section>
                                <p class="directory-hint">
                                    "个人、团队和项目时间统计统一使用上海业务日期与所选自然日窗口；按时完成无有效样本时显示“暂无样本”。当前提供日/周/月趋势、逾期龄、临近截止、长期未更新、当前阻塞龄、阻塞原因和状态事件异常分布；自动提醒不属于 V1。"
                                </p>
                            </section>
                        } else {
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
                        }
                    </main>
                </div>
            </body>
        </html>
    }
}

/// TeamWork 产品入口与个人工作台页面。
#[page("/")]
pub async fn index(cx: &Cx) -> Result<impl View> {
    Ok(render_page(
        cx,
        "工作台",
        "统一查看个人任务、团队进度、项目状态与站内通知。认证验收完成后，将从当前用户的授权范围加载真实摘要。",
        "dashboard",
        None,
    ))
}

/// 我的任务列表页面。
#[page("/my-tasks")]
pub async fn my_tasks(cx: &Cx) -> Result<impl View> {
    Ok(render_page(
        cx,
        "我的任务",
        "集中查看分配给自己和由自己创建的任务，并按状态、优先级、团队与项目筛选。",
        "my-tasks",
        None,
    ))
}

/// 团队管理与团队工作台页面。
#[page("/teams")]
pub async fn teams(cx: &Cx) -> Result<impl View> {
    Ok(render_page(
        cx,
        "团队管理",
        "查看授权团队、成员工作量与多层级汇报关系。团队成员关系与角色授权分别管理。",
        "teams",
        None,
    ))
}

/// 项目管理与项目进度页面。
#[page("/projects")]
pub async fn projects(cx: &Cx) -> Result<impl View> {
    Ok(render_page(
        cx,
        "项目管理",
        "查看授权项目、项目成员、任务分布与项目进度。项目数据按服务端项目 Scope 隔离。",
        "projects",
        None,
    ))
}

/// 本人任务进展记录页面。
#[page("/work-logs")]
pub async fn work_logs(cx: &Cx) -> Result<impl View> {
    Ok(render_page(
        cx,
        "我的进展记录",
        "按时间查看本人提交的工作内容、进度变化、阻塞原因和下一步计划。",
        "work-logs",
        None,
    ))
}

/// 站内通知中心页面。
#[page("/notifications")]
pub async fn notifications(cx: &Cx) -> Result<impl View> {
    Ok(render_page(
        cx,
        "站内通知",
        "查看未读数量与通知记录；支持逐条或全部标记为已读。",
        "notifications",
        None,
    ))
}

/// 管理员账号与权限管理页面。
#[page("/admin/users")]
pub async fn admin_users(cx: &Cx) -> Result<impl View> {
    Ok(render_page(
        cx,
        "账号与权限",
        "管理账号、逐级直属下级、团队/项目角色、临时代理授权与审计记录。",
        "admin-users",
        None,
    ))
}

/// 仅系统管理员可查看系统设置与备份运维说明。
#[page("/admin/settings")]
pub async fn admin_settings(cx: &Cx) -> Result<impl View> {
    let authorized = match crate::identity_repository::authenticate_current_session(
        cx,
        teamwork_identity_domain::SessionPurpose::BusinessApi,
    )
    .await
    {
        Ok(Some(session)) => {
            super::audit_api::has_global_audit_permission(cx, session.user_id, "system:admin")
                .await
                .unwrap_or(false)
        }
        Ok(None) | Err(_) => false,
    };

    if authorized {
        Ok(render_page(
            cx,
            "系统设置与备份",
            "只读查看应用版本、数据库 migration ledger 和备份/恢复运维说明。",
            "admin-settings",
            None,
        ))
    } else {
        Ok(render_page(
            cx,
            "无权访问系统设置",
            "此页面仅向系统管理员开放。请使用具有 system_admin 全局角色的账号登录。",
            "admin-settings",
            None,
        ))
    }
}

/// 个人、团队和项目统计分析页面。
/// 页面同时提供日、周、月趋势粒度切换。
/// 时间范围由页面控件驱动个人时间敏感统计 API。
/// 团队与项目统计使用同一业务时间窗口及指标定义。
/// 时间统计 CSV 与页面展示共用相同的窗口和趋势粒度。
#[page("/reports")]
pub async fn reports(cx: &Cx) -> Result<impl View> {
    Ok(render_page(
        cx,
        "统计分析",
        "汇总个人、团队与项目进度；时间趋势和逾期指标将在业务时区口径冻结后接入。",
        "reports",
        None,
    ))
}

/// 空数据库首次部署的系统管理员初始化页面；初始化完成后 API 会永久拒绝重放。
#[page("/setup")]
pub async fn admin_bootstrap_page(cx: &Cx) -> Result<impl View> {
    Ok(render_page(
        cx,
        "初始化管理员",
        "仅用于首次部署；初始化完成后不可再次创建首个管理员。",
        "setup",
        None,
    ))
}

/// 管理员创建账号后的登录入口；不提供公开注册。
#[page("/login")]
pub async fn login_page(cx: &Cx) -> Result<impl View> {
    Ok(render_page(
        cx,
        "登录",
        "使用管理员创建的公司账号进入 TeamWork。",
        "login",
        None,
    ))
}

/// 首次登录、管理员重置后的强制改密与用户主动修改密码页面。
#[page("/change-password")]
pub async fn change_password_page(cx: &Cx) -> Result<impl View> {
    Ok(render_page(
        cx,
        "修改密码",
        "完成密码修改后需要重新登录。",
        "change-password",
        None,
    ))
}

/// 单个任务详情、事件时间线与进度记录页面。
#[page("/tasks/{task_id}")]
pub async fn task_detail_page(cx: &Cx) -> Result<impl View> {
    let task_id = match path_param::<TaskId>(cx) {
        Ok(value) if *value > 0 => *value,
        _ => 0,
    };
    Ok(render_page(
        cx,
        "任务详情",
        "查看任务基本信息、不可变事件时间线和历史进度更新。内容严格受当前用户的任务访问范围限制。",
        "task-detail",
        Some(task_id),
    ))
}
