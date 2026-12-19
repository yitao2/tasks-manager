# TeamWork Web UI 实施规格

> 版本：0.1.0
> 日期：2026-12-18
> 状态：核心工作台、任务列表、团队与项目目录已接入正式 API；通知和账号页面继续实施
> 目标：20–100 人公司内部使用；无自助注册；部署目标 Cloudflare Workers + D1

## 1. 实施原则

- UI 与 API 同源部署在 Cloudflare Worker，不引入单独付费主机。
- 以 Topcoat Worker adapter 为主；先验证 Topcoat 原生页面/组件能力，采用 SSR-first 和渐进增强。
- 不因使用者规模较小而引入大型前端框架；若 Topcoat 原生能力不足，再通过独立 ADR 决定是否引入轻量 JS。
- UI 仅负责呈现和交互；所有授权判断必须由 Worker/API 再次执行，不能把隐藏按钮当作安全边界。
- 不将 Session token、密码、初始凭据或长期身份材料写入 localStorage。
- 第一版仅站内通知，不接入邮件、短信、企业微信、钉钉、Push 或 Webhook。
- 不做公开注册；账号只能由系统管理员或授权的上级管理人员创建。

## 2. 页面结构

### 2.1 登录与账号安全

- 登录页：用户名、密码、失败提示、密码重置入口。
- 首次登录强制修改初始密码。
- 当前 Session、退出登录、会话失效提示。
- 该页面必须等待生产 KDF 参数与登录/Session API 验收后才能接入真实凭据；不得用模拟身份冒充生产认证。

### 2.2 工作台

- 个人任务总数与 todo / in_progress / blocked / review / done 状态卡片。
- 我的任务列表，支持状态、优先级、团队、项目过滤和游标分页。
- 未读通知数与最近通知。
- 不显示尚未定义业务时区的逾期/今日截止统计。

### 2.3 任务列表与详情

- 列表：任务编号、标题、状态、优先级、负责人、截止日期、进度、团队/项目。
- 详情：描述、创建人、负责人、所属团队/项目、预计工时、当前进度、验收要求。
- 事件时间线：状态、负责人、截止日期等变更；代理操作同时显示实际操作者和被代理管理者。
- 进度更新历史：内容、进度前后值、阻塞原因、下一步计划。
- 操作：创建任务、更新进度、状态流转、提交验收、验收退回、重新打开；按 API 返回的权限和状态展示可用操作。
- 所有写操作提交后以服务端响应为准，不能仅在浏览器本地乐观地宣称成功。

### 2.4 团队工作台

- 团队成员工作量表：未完成任务数、状态分布、预计工时、已估算任务数。
- 成员组织关系：展示经理 → 主管 → 组长 → 成员任意深度的单直属上级树。
- 同一团队允许多个负责人。
- 代理管理信息只显示当前操作者有权查看的代理授权范围、有效期和状态。

### 2.5 项目工作台

- 项目任务总数、完成任务数、取消任务数。
- 任务数量完成比例、预计工时覆盖率、工时加权进度。
- 工时覆盖不完整时明确展示 partial estimate，不把估算任务的加权进度误称为整个项目的绝对进度。

### 2.6 通知中心

- 未读数量、通知列表、单条已读、全部已读。
- 按已冻结的通知事件与接收人映射展示。
- 不向整个管理链自动扩散通知；不展示用户无权访问的任务标题或敏感信息。

### 2.7 管理员工作台

- 账号创建、禁用/启用、强制密码重置。
- 角色授予/撤销，明确 global/team/project scope。
- 多层级汇报关系调整与审计。
- 代理授权创建、撤销、到期状态。
- 系统管理员专属操作必须由服务端权限校验，不能由页面传入角色名称自行决定。

## 3. 已有 API 映射

| 页面能力 | API |
|---|---|
| 我的任务统计 | `GET /api/analytics/personal` |
| 团队工作量 | `GET /api/teams/{team_id}/analytics/workload` |
| 项目进度 | `GET /api/projects/{project_id}/analytics/progress` |
| 任务列表 | `POST /api/tasks/query` |
| 任务详情 | `GET /api/tasks/{task_id}` |
| 任务事件时间线 | `POST /api/tasks/events/query` |
| 进度更新历史 | `POST /api/tasks/updates/query` |
| 创建任务 | `POST /api/tasks` |
| 状态变更 | `POST /api/tasks/status` |
| 进度更新 | `POST /api/tasks/progress` |
| 团队/项目目录 | `GET /api/teams`、`GET /api/projects` |
| 团队/项目成员 | `GET /api/teams/{team_id}/members`、`GET /api/projects/{project_id}/members` |
| 我的权限 | `GET /api/me/permissions` |
| 角色管理 | `POST /api/roles/grant`、`POST /api/roles/revoke` |
| 代理管理 | `GET /api/delegations`、`POST /api/delegations`、`POST /api/delegations/revoke` |
| 直属上级调整 | `PATCH /api/users/{user_id}/manager` |
| 通知中心 | `GET /api/notifications`、`GET /api/notifications/unread-count`、`POST /api/notifications/read`、`POST /api/notifications/read-all` |

## 4. 实施顺序

1. 基础应用壳与视觉系统：导航、响应式布局、统一错误/空态/加载态；当前用户信息和权限菜单只读取服务端 API，不模拟身份。
2. 任务列表/详情：筛选、游标分页、事件时间线、进度历史；页面调用现有 API，所有数据访问仍由服务端 Session/RBAC 保护。
3. 任务写操作：创建、进度、状态、验收、重开；以服务端响应为准，并按权限快照展示操作入口。
4. 团队与项目工作台：工作量、项目进度、组织树与代理管理视图。
5. 通知中心：未读数、列表、单条已读、全部已读。
6. 管理员工作台：账号、角色、代理、直属上级；账号创建表单先完成 UI 与请求契约，只有真实 KDF/认证门禁通过后才开放提交。
7. 认证闭环：Workers KDF 实测、登录、登出、首次改密、会话吊销；未完成前登录入口保持不可用，不以假身份或模拟凭据代替。
8. 浏览器 E2E、权限矩阵 E2E、键盘可访问性、移动端布局和性能验收。

## 5. UI 验收

- 任何用户只能看到其 API scope 允许的数据。
- 普通成员不能通过改 URL 或直接调用 API 绕过权限。
- 无权限和资源不存在不泄露资源存在性。
- 列表/历史游标翻页稳定，不重复、不漏项。
- 代理操作能区分 delegatee 与 delegator。
- 页面在桌面和窄屏布局均可用；表格在窄屏允许横向滚动或切换卡片。
- 错误、空数据、加载中、网络失败、Session 过期均有明确状态。
- 不把未冻结的时间敏感指标伪造为准确数据。


## 6. 当前实施记录（2026-12-18）

### 6.1 基础应用壳

- 正式 Worker 增加根页面 `GET /`，使用 Topcoat SSR `view!` 渲染，不引入独立前端框架。
- 增加响应式后台布局：侧边导航、工作台标题区、模块状态卡片和下一步说明。
- 样式通过 Topcoat `asset!` 声明并由 Cloudflare adapter 构建内容哈希资源；页面 head 引入 `topcoat::runtime::script()`，路由器已启用 `.runtime()`。
- 认证未通过前，页面只显示模块占位状态，不请求、不渲染真实任务、人员、团队、项目或通知数据；登录入口和业务菜单保持不可用。
- 当前仅完成基础壳，不代表任务列表、组织/项目、通知、管理页面或认证功能已完成。

### 6.2 当前验证状态

- Rustfmt Auto Fix Run `50263996959`：成功；Runner 已执行 workspace `cargo fmt --all` 与 Worker crate `cargo fmt --all`。
- Product Core Run `50263996991`：成功。
- Product Worker Run `50263997096`：排队等待；同分支较早的 Worker 构建 Run `50263138012` 仍在执行 Topcoat Worker artifact build。
- Auth Benchmark Run `50263997058`：排队等待；较早的 benchmark Run `50263138178` 仍在安装 cargo-audit，尚无真实 Workers CPU/内存结论。
- 未执行远程 D1 migration、Worker 部署或公网开放。


### 6.3 真实 API 数据接入

- 工作台调用 `GET /api/analytics/personal`，展示任务总数、待处理、进行中、阻塞、待验收和已完成数量。
- 我的任务调用 `POST /api/tasks/query`，支持状态过滤、每页 30 条和服务端复合游标翻页；不在浏览器自行扩大数据范围。
- 团队页面调用 `GET /api/teams`，并按用户点击调用 `GET /api/teams/{team_id}/analytics/workload` 展示成员工作量。
- 项目页面调用 `GET /api/projects`，并按用户点击调用 `GET /api/projects/{project_id}/analytics/progress` 展示任务完成率、工时覆盖率和工时加权进度。
- API 返回的用户/任务/团队/项目内容使用 DOM 文本节点写入，不把远程字段拼接为 HTML。
- 当前这些页面均为只读；任务创建/更新、通知已读、账号管理等写操作尚未接入，不能据此宣称完整 UI 已交付。
- 未登录、无权限、服务异常、空列表均显示明确状态；不会以静态演示值替代 API 返回。

### 6.4 最新验证记录

- Rustfmt Auto Fix Run `50265414882`：成功，已对 Worker Rust 源码执行 `cargo fmt --all`。
- Product Core Run `50265414915`：成功。
- Worker Run `50265414904` 在格式检查阶段失败，失败内容仅为 `ui.rs` 的 Rustfmt 差异；自动格式化随后已提交为 `6f094bbd120b6e0c5637bba5471cccc3a3c4e21a`。
- 格式化提交后的自动 CI 运行显示 `action_required`，尚未执行 Worker Wasm 编译。因此 Topcoat 宏展开、Wasm 编译、Clippy、资产构建和 D1 migration 验证仍待重新验证。


### 6.5 正式 Worker 构建结果更新

- Product Worker Run `50265600118`：成功。
- `cargo fmt --all -- --check`：成功。
- `cargo check --target wasm32-unknown-unknown`：成功。
- Worker Wasm Clippy：成功。
- `topcoat-cloudflare build`：成功，确认 Topcoat 页面、CSS/JS asset 声明可进入正式 Worker 构建产物。
- 全量 D1 migrations 在全新本地数据库执行：成功；migration ledger 核验：成功。
- 本轮未执行 Cloudflare 远程部署、生产 D1 写入或公网发布。


### 6.6 任务详情与通知中心

- `GET /tasks/{task_id}` 页面调用 `GET /api/tasks/{task_id}`，并行读取 `POST /api/tasks/events/query` 与 `POST /api/tasks/updates/query`，展示任务字段、事件时间线和进度历史。
- 我的任务列表标题链接到任务详情页；任务 ID 从服务端列表结果生成，详情 API 仍重新执行 Session 和资源 Scope 检查。
- 通知中心调用 `GET /api/notifications/unread-count` 与 `GET /api/notifications`，支持服务端游标分页，通知关联任务入口再次通过任务详情 API 做权限检查。
- 通知中心已接通单条/全部已读 API 和 UI；SQLite 查询测试覆盖接收人隔离与幂等。Worker 本地 smoke 已定义跨站 Origin 403、同源无 Session 401 和未认证路由检查，但当前分支 HEAD 尚无对应 Actions 运行；真实 Session 浏览器 E2E 仍未完成。
- 任务详情和通知数据使用 DOM textContent 写入，不把服务端字段拼接成 HTML。

### 6.7 本地 Wrangler 页面冒烟测试

- 在正式 Worker artifact 构建后启动 `wrangler dev --local`，不连接 Cloudflare 远程账户、不访问生产 D1。
- 验证 `/`、`/my-tasks`、`/teams`、`/projects`、`/notifications`、`/admin/users`、`/reports` 和 `/tasks/1` 返回 HTTP 200。
- 从 SSR HTML 提取 CSS/JS asset URL 并请求验证；确认样式和交互脚本资源可被本地 Worker 正常服务。
- 该测试验证路由与资源装配，不替代浏览器 E2E、真实登录或权限矩阵测试。

### 6.8 站内通知已读交互

- 未读通知项提供单条标记已读按钮；通知工具栏提供全部标记为已读按钮。
- 写请求仅发送通知 ID，不发送 recipient/user ID；接收人由服务端 Session 决定。
- 请求使用 same-origin Cookie 和 JSON body；不开放跨域写入，不为通知路由配置 Origin 豁免。
- 操作成功后刷新通知列表和未读数量；失败显示 401/403/服务错误状态，不乐观地提前修改已读状态。
- 本地 smoke test 检查 JS 资产包含单条/批量已读 API 调用；浏览器交互 E2E 仍需覆盖已读幂等、跨用户隔离和跨站请求拒绝。

### 6.9 写请求跨站防护测试

- 本地 Wrangler smoke 对通知写接口发送 `Origin: https://attacker.invalid` 与 `Sec-Fetch-Site: cross-site`，预期 403；验证 Topcoat 0.9 全局 OriginPolicy。
- 同一接口发送当前 Worker Origin 与 `Sec-Fetch-Site: same-origin`，但不带 Session，预期 401；证明同源请求通过 Origin 层后仍由 Session 层执行认证。
- 该 smoke 不替代真实浏览器 E2E，也不替代真实 Session 下的通知已读功能验证。


### 6.10 任务创建与进展提交交互

- 我的任务页面新增自主创建表单：团队从当前用户可访问的 GET /api/teams 动态加载；标题、描述、优先级、截止日期和预计工时由用户填写。
- 表单支持自主创建和按授权范围指定负责人：团队列表、团队成员和项目成员均从当前用户可访问的 API 动态加载；选择项目后负责人候选切换为项目成员。未选择负责人时提交空值，由服务端按当前 Session 设置为自主创建；选择负责人时，服务端重新校验管理权限、团队/项目成员资格和资源 Scope。客户端不提交 creator_id 或 source。
- 任务详情页新增进度更新表单，提交任务 ID、详情读取时的 version、进度、工作内容、阻塞原因和下一步计划至 POST /api/tasks/progress。
- 写入成功后重新读取任务详情与历史；版本冲突提示用户刷新后重试。所有写入仍由 Worker Session、OriginPolicy、任务 Scope 和乐观锁校验，前端按钮不构成授权边界。
- 表单使用 DOM API 创建控件并通过 textContent 写入服务端文本，不使用服务端字段拼接 HTML；窄屏切换为单列布局。
- 当前代码变更涉及 JavaScript、CSS、UI smoke 脚本和规格文档；未修改 Rust 源码，因此本次不产生 Rustfmt 例外。CI 仍须执行 JS 语法检查、Worker 构建与本地 UI smoke。


### 6.11 任务状态流转与验收交互

- 任务详情页按当前状态构建允许的状态目标：开始、阻塞/解除阻塞、提交验收、完成、取消、验收退回及重新打开。
- 重新打开入口只在 /api/me/permissions 返回对应 team/project scope 权限或全局 system:admin 时显示；验收操作按 team task:manage / project task:review 权限快照展示。权限快照不可用时隐藏需要额外权限的操作。
- 退回与重新打开要求填写原因；完成任务前检查进度为 100%。所有状态变更仍提交详情版本号到 POST /api/tasks/status，由服务端状态机、权限和乐观锁做最终校验。
- 成功后重新加载详情、事件和进度历史；版本冲突提示刷新重试。UI smoke 增加状态 API 和权限快照路径断言。


### 6.12 团队组织关系与项目成员目录

- 团队页面增加组织关系视图，调用 GET /api/teams/{team_id}/members，按 manager_id 在当前团队成员集合内构建多层级树；直属上级不在当前团队集合时显示其 ID。
- 组织树使用 visited 集合防止异常环导致无限递归；成员名称、账号和标识通过 DOM textContent 渲染。
- 项目页面增加项目成员表，调用 GET /api/projects/{project_id}/members；该列表与团队成员关系分开展示，不将项目成员关系视为团队授权。
- 页面仅展示当前 Session 有权读取的成员，成员管理/角色变更操作仍需后续接入对应授权 API。


### 6.13 任务列表与详情标签映射回归

- 任务列表使用列表模块内的 statusLabels/priorityLabels；任务详情使用详情模块内的 detailStatusLabels/detailPriorityLabels，避免跨块引用导致运行时 ReferenceError。
- UI smoke 同时检查列表和详情两组映射表达式；JS 语法检查仍由 smoke 脚本执行。


### 6.14 我的任务团队与项目筛选

- 我的任务工具栏增加团队、项目筛选项；选项分别从当前 Session 可访问的 GET /api/teams 与 GET /api/projects 动态加载，不使用静态业务数据。
- 筛选条件通过 POST /api/tasks/query 的 team_id、project_id 字段提交，由服务端继续执行 RBAC Scope 过滤；切换筛选条件时重新从第一页加载，游标不跨筛选条件复用。
- 筛选请求进行中再次切换条件时，记录待刷新状态并在当前请求结束后重新查询，避免旧条件结果覆盖新条件。
- 我的任务查询显式提交 `mine_only=true`；Worker 使用当前 Session 用户 ID 在 SQL 中限制为 `assignee_id = actor OR creator_id = actor`，不会信任客户端 actor_id。其他调用方省略该字段时保留通用授权范围查询语义。
- 优先级筛选由 SSR 页面提供 urgent/high/normal/low 选项；请求 DTO 白名单校验后将 priority 作为 SQL 条件，与 mine_only、团队/项目/状态筛选和稳定复合游标在同一查询中执行，不在浏览器分页后过滤。
- SQLite 查询测试覆盖本人负责、本人创建但由他人负责、仅团队可见的他人任务、四种优先级及 mine_only + priority 组合游标分页；Worker smoke 检查真实页面控件和服务端请求参数。真实 Session 下的浏览器交互 E2E 仍需最终验收。

### 6.15 我的任务截止日期范围筛选

- 增加“截止日期从/至”两个 date input，作为列表筛选控件，与任务创建表单中的 due_date 字段区分。
- 请求提交 `due_date_from` / `due_date_to`，两端独立可选；两端生效时采用包含边界的闭区间。任何日期边界生效时，不包含 `due_date IS NULL` 的任务。
- 日期由服务端校验真实公历有效性；from 不得晚于 to。非法格式、无效日期或反向区间在查询前返回稳定 400，不信任浏览器校验。
- 改变日期边界要清空旧复合游标并从第一页请求；与 mine_only、优先级、状态、团队/项目和 RBAC Scope 在同一服务端 SQL 组合，不能在浏览器分页后过滤。
- 详细 DTO、SQL 参数、错误码、NULL 语义和测试矩阵见 `TASK-LIST-DUE-DATE-FILTER-SPEC.md`（BLK-032）。


### 6.16 认证 Session 登出交互

- 全局顶部栏默认不显示登出按钮；页面加载后只通过 GET /api/auth/session 验证当前服务端 Session。只有响应 ok=true 时才显示按钮，不以 Cookie 存在推断身份。
- 用户点击后显示确认框，向 POST /api/auth/logout 发送 same-origin 请求。只有 API 返回成功才跳转工作台；网络/D1/服务端失败时保留当前页面并通过 role=status 提示错误。
- 本地 Worker smoke 用隔离 D1 中独立的第二个管理员 Session 启动 Chromium：确认按钮仅在已认证页面可见，确认退出触发 POST、返回成功、跳转首页、__Host-session Cookie 清除、旧 Session 后续 API 返回 401。
- 该 E2E 使用本地合成 Session；不代表生产登录、密码 KDF 或 Session 签发已完成。真实浏览器登出 UI 行为与 Session 撤销顺序仍须按最新 Worker CI 验收结果更新状态。


### 6.17 管理审计 CSV 浏览器下载验收

- 系统管理员进入 `/admin/users` 后，只有获得 `audit:export` 的账号才能看到“导出筛选结果 CSV”入口。
- 浏览器 E2E 选择 `account.disabled` 过滤条件并点击导出，必须产生真实下载事件；文件名匹配 `audit-log-{timestamp}.csv`，内容以 UTF-8 BOM 开始，列顺序固定，且结果包含对应过滤事件。
- 下载文件不得包含 password/token/token_hash 等敏感凭据字段；导出完成后服务端必须追加 `audit.exported` 记录。
- 该测试与后续登出 E2E 共用独立的合成管理员 Session，先完成审计导出，再验证登出、Cookie 清理与旧 Session 401。仅使用本地 Wrangler D1，不连接生产数据。
