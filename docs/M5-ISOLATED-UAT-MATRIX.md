## 2027-01-01 上线后需求方验收状态

正式 Worker 已部署到 Cloudflare Workers Free，首个管理员初始化已完成，bootstrap Secret 已删除。22 项人工用例仍由需求方上线后逐项验收，当前保持未执行，不作为项目方上线门禁；生产真实管理员登录与 Session 也尚待需求方在浏览器验证。远程入口、D1、备份和 CI 的当前证据见 [`docs/PROJECT-STATUS.md`](PROJECT-STATUS.md)。

## 2026-12-30 交付策略变更：转为需求方验收清单

**状态：不再是项目方交付前置门禁。** 用户决定取消 22 项隔离人工验收，改由需求方在交付/试用时直接检查。项目方无需逐项完成本矩阵，也无需保持 10 个角色 Chromium 窗口运行。

- 本矩阵保留给需求方作为功能检查、权限边界观察和缺陷反馈参考。
- 原 22 项未执行项继续标记为“未执行 / 需求方验收阶段”，不得批量改成 Pass。
- 自动化 CI、认证安全、D1 容量/schema、生产备份恢复、部署授权与部署后 smoke 不属于 M5 人工验收豁免范围，仍按独立门禁执行。

---

## 2026-12-30 晚间 M5 环境状态更新

- 用户已在 WSL Ubuntu 26.04.1 报告完成 Rust/Cargo 1.98.1、Node 24.15.0/npm 12.1.0、Playwright 1.66.0、Chromium 1259、Wrangler 4.142.0 等环境准备；`npm run build` 成功。
- 用户已运行 `M5_MANUAL_UAT_MODE=1 PORT=8787 bash scripts/ui-smoke.sh`；本地 D1 migrations 已执行至 0007，角色浏览器窗口已启动。此状态仅表示人工验收环境已启动，不代表任何 M5 用例通过。
- 22 项本地/隔离人工用例仍保持未执行，安排在生产上线后由需求方参考本矩阵逐项检查和反馈。项目方不把它们作为上线前置条件，也不把未执行项写成通过。真实匿名样本双人复算和生产灾备仍有各自独立门禁。
- 当前产品 CI [Worker #870](https://github.com/yitao2/tasks-manager/actions/runs/52769819313) 终态 success；本地产品自动化通过不得覆盖人工状态。

# M5 隔离环境人工验收矩阵

> 当前状态见 [`docs/PROJECT-STATUS.md`](PROJECT-STATUS.md)。本矩阵保留为生产上线后需求方试用和缺陷复现参考。22 项尚未执行，不作为项目方上线前置条件，也不代表已验收通过。2027-01-01 正式 Worker 已部署并完成首个管理员初始化，bootstrap Secret 已移除；本地完整登录/账号流程通过自动化，生产真实管理员会话和业务路径仍待需求方验收。


## 2026-12-30 需求方上线后验收参考

- 生产上线后，需求方可按四组浏览检查项：UI/认证、组织与账号、任务/协作/通知、报表/管理员/运维。发现问题时按 M5 ID 留下具体环境、复现步骤和预期/实际结果，供项目方分类处理。
- 每项记录：操作者角色、前置状态、实际操作步骤、预期、实际结果、pass/fail/blocked、脱敏截图或日志、复核人/时间。失败项登记缺陷并重测；未留证不计通过。
- `M5-AUTH-001/002` 只验证匿名安全边界和 KDF fail-closed 提示；Remote KDF #133/#137 均 541/541 合成请求成功，但 Analytics 无 Preview 样本，CPU/内存资源门禁失败关闭，生产 KDF 尚未批准。两轮授权已消耗；旧 Cloudflare 专用 Token 撤销与 GitHub Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 删除仍待留证。新 Preview Token 尚未创建。不得将 503 视为成功登录，也不得测试真实凭据。
- `M5-OPS-001/002` 仅运行本地备份恢复与桌面事故演练；远程 D1、生产部署、生产 DR 和真实员工 UAT 均不在本轮人工验收授权内。
## 2026-12-29 当前执行状态（对齐最新产品自动化基线）

- 最近完整产品自动化基线为 Product Core #650 [Run 52430753074](https://github.com/yitao2/tasks-manager/actions/runs/52430753074) 与 Product Worker #857 [Run 52430753091](https://github.com/yitao2/tasks-manager/actions/runs/52430753091)，同 SHA `5c5ee40ac9f9549299d5e659e44975613ce3bc0f` 均终态 success；Core 16/16，Worker 56 实际步骤 success、0 failure（cargo-audit 安装缓存命中 skipped，审计主体通过）。
- 上述 CI 不是人工验收记录。M5 共 25 项，22 项可本地/隔离人工执行，目前仍无实际人工完成记录；另 3 项真实员工 UAT、真实匿名样本双人复算和生产灾备分别受独立授权/复核约束。
- 人工入口 `M5_MANUAL_UAT_MODE=1` 使用本地 Wrangler、临时 D1 和合成 Session；依赖 WSL2 + WSLg 桌面与 Node Playwright。不会使用 Windows Python Playwright 包或真实 Chrome Profile。
- 用户已在 Ubuntu WSL 终端报告工具链与 CI 对齐：Rust 1.98.1、Cargo 1.98.1、rustfmt 1.9.0、Node 24.15.0、npm 12.1.0、worker-build 0.8.7，且安装 `wasm32-unknown-unknown`。下一步安装 apt 依赖、clone/sync 仓库、npm ci、临时 Node Playwright 1.66.0 与 Chromium；`DISPLAY`/`WAYLAND_DISPLAY` 尚待验证。
- 22 项可以按 UI/认证、组织、任务/通知、报表/管理员/运维四组旅程批量执行以减少环境切换，但每个用例 ID 必须独立记录角色、步骤、预期/实际、状态和脱敏证据。



## 1. 执行边界

本矩阵是 `docs/PRODUCT-DEVELOPMENT-PLAN.md` M5 的隔离验收工作表，与 `docs/INTERNAL-PILOT-PLAN.md` 配套。

- 本地自动化已经验证真实密码认证实现、管理员账号创建/一次性初始密码、密码改密和会话流程；生产环境仍未部署，不能视为真实员工或生产验收。
- 本矩阵的人工项目安排在生产上线后由需求方执行。自动化结果来自本地 Wrangler、隔离 D1、Chromium 和合成账号，不能替代需求方人工试用。
- 不得将本地合成 Session 用于远程环境或生产数据，也不得把尚未执行的人工状态写成通过。
- 远程 KDF、远程 D1 migration/export/restore、Worker 部署、内部/公网访问开放、生产备份介质和真实员工 UAT 均需独立单次授权。一个动作的授权不包含其他动作。
- 任务/账号/成员/角色/代理的人工操作必须使用隔离数据库与可丢弃合成数据；不允许用手工 SQL 代替产品 API/UI 验收。SQL fixture 只允许在自动化脚本中构造测试前置状态。

## 2. 当前自动化覆盖基线

**最新全量证据：** Product Worker #809 [Run 52226599245](https://github.com/yitao2/tasks-manager/actions/runs/52226599245) 在 `dfa3ca79f0f1bd0619c7ee8562617d46035ce6b6` 完整通过（54 success、1 cached cargo-audit install skipped、0 failure）。以下脚本/步骤在该 Worker 中实际执行成功，证据只覆盖本地 Wrangler、隔离 D1、合成账号与 Chromium，不代表人工 UAT、Cloudflare 生产环境或真实员工旅程。

| 范围 | 自动化入口/证据 | 已覆盖内容 | 尚未证明 |
|---|---|---|---|
| Worker/页面基础 | `crates/task-worker/scripts/ui-smoke.sh`；Product Worker #809 [Run 52226599245](https://github.com/yitao2/tasks-manager/actions/runs/52226599245) | 本地 Worker 启动、受保护路由、匿名 401、跨站写入 403、页面 SSR、页面 DOM 锚点、默认测试路由 404 | 人工可用性、真实环境与真实 Session |
| 认证安全边界 | `auth-http-security-smoke.mjs`、`auth-rate-limit-*-smoke.mjs`、`admin-account-kdf-gate-browser-smoke.mjs`；Product Worker #809 [Run 52226599245](https://github.com/yitao2/tasks-manager/actions/runs/52226599245) | 匿名拒绝、Origin/Fetch Metadata、限流 fail closed、账号创建/重置 KDF 503、无初始密码/无账号半成品、表单恢复 | 生产 KDF、真实密码登录、真实凭据发放 |
| Session | `browser-logout-smoke.mjs`、`session-cookie-failure-smoke.sh`；Product Worker #809 [Run 52226599245](https://github.com/yitao2/tasks-manager/actions/runs/52226599245) | 合成 Session 查询/登出/撤销；D1 Session INSERT 与创建审计 INSERT 失败时 503、无 Cookie/残留；默认构建测试路由 404 | 真实密码登录签发的 Session 旅程 |
| Team/Project | `organization-resource-lifecycle-browser-smoke.mjs`；Product Worker #809 [Run 52226599245](https://github.com/yitao2/tasks-manager/actions/runs/52226599245) | 管理员创建 Team、团队经理编辑授权资源、Project 创建/归档/恢复、Team 级联归档/恢复、跨 Scope 隔离、成员/角色不复活 | 真实组织数据核对与逐角色人工操作 |
| 账号/组织管理 | `ui-smoke.sh`、`test_account_archive_queries.py`、账号/组织 D1 专项；Product Worker #780、#809 | 账号目录、资料、禁用/启用有效 Scope 授权失效/恢复、旧 Session 不恢复、终态归档后 memberships/roles/delegations/events 撤销及任务历史保留；归档 Batch 失败注入 | 全部管理表单由管理员逐项操作的人工确认 |
| 任务/协作 | `ui-smoke.sh` 调用的 `task-lifecycle-browser-smoke.mjs` 与 `task-collaboration-ui-smoke.mjs`；Product Worker #809 [Run 52226599245](https://github.com/yitao2/tasks-manager/actions/runs/52226599245) | 浏览器已覆盖管理员、经理、主管、组长四类角色任务分配、员工自主创建、成员进度更新、阻塞/解除阻塞、验收退回/重提/通过、完成/取消任务重开、409 刷新、通知收件人及历史记录；API/D1 覆盖其他状态和权限边界 | 隔离环境逐角色人工演练仍待执行 |
| 通知 | `ui-smoke.sh` 调用的 `browser-logout-smoke.mjs`、`task-lifecycle-browser-smoke.mjs`、合成 TaskEvent/通知 fixture、通知 API/D1 测试；Product Worker #809 [Run 52226599245](https://github.com/yitao2/tasks-manager/actions/runs/52226599245) | 浏览器已覆盖任务分配、阻塞、进展、验收申请/退回、重开通知的收件人规则；通知列表/未读数、单条/全部已读、管理员/成员 Session 隔离、跨用户已读幂等和自主创建不自发通知 | 人工多角色操作确认、业务负责人对通知收件人规则的确认 |
| 统计/导出 | `reports-time-analytics-browser-smoke.mjs`；Product Worker #809 [Run 52226599245](https://github.com/yitao2/tasks-manager/actions/runs/52226599245) | 个人/Team/Project 报表、窗口/粒度、空 Scope、部分失败、JSON/CSV summary 一致性和浏览器下载 | 获批真实匿名样本复算、业务负责人确认指标含义 |
| 备份恢复 | `test-backup-d1-wrangler-age.sh`、`test-restore-d1-wrangler-local.sh`；Product Worker #809 [Run 52226599245](https://github.com/yitao2/tasks-manager/actions/runs/52226599245) | 真实 Age、本地 Wrangler D1 独立恢复、SQLite 完整性/外键、关系快照和业务不变量 | 生产 Time Travel、异地介质、远程恢复、RPO/RTO |
| 资源容量 | 本地 20/50/100 用户混合负载及 D1 元数据 smoke | 本地 Wrangler/SQLite 环境下的请求序列、延迟和查询元数据 | Cloudflare Workers Free 与远程 D1 真实容量/成本 |

**解释规则：** 自动化入口列出某项能力，表示存在对应自动化覆盖，不代表矩阵中的整个人工旅程已经完成。当前完整本地自动化证据以 Product Core #613 与 Product Worker #809 为基线；这些结果只证明本地合成环境自动化，不代表 Cloudflare 生产环境、真实员工登录或人工点击通过。人工状态仍须逐项执行并记录。

## 3. 隔离验收账号与数据准备

在批准的本地/隔离测试环境中准备下列逻辑身份。账号 ID、用户名、Session Token 必须由测试脚本在临时目录生成；本表不固定真实 ID 或凭据。

| 身份 | 最低权限/范围 | 用途 |
|---|---|---|
| SYS-ADMIN | 全局 system_admin | 账号目录、Team/Project、审计和系统只读设置 |
| TEAM-MANAGER | 一个合成 Team 的 team_manager | 创建直属主管、管理授权 Team/Project |
| TEAM-SUPERVISOR | 同 Team 的直属 team_supervisor | 创建直属组长、团队内任务管理 |
| TEAM-LEADER | 同 Team 的直属 team_leader | 创建直属成员、团队内任务操作 |
| MEMBER-A | 同 Team 普通成员 | 自主创建、接收任务、更新进展 |
| MEMBER-B | 同 Team 普通成员 | 协作、观察者、通知接收人隔离 |
| PROJECT-LEADER | 指定 Project Scope 的 project_leader | Project 成员与验收边界 |
| PROJECT-MEMBER | 同 Project 有效成员 | Project Scope 访问与越权拒绝 |
| EMPTY-SCOPE | 无 Team/Project Scope | 空状态和跨 Scope 拒绝 |

建议最小合成资源：两个互不关联的 Team、每个 Team 至少一个 Project、上述角色链、两个普通成员、若干任务（自主创建/主管分配、要求验收/无需验收、阻塞/完成/取消各一）。测试数据必须能在临时 D1 store 中整体销毁重建。

**认证前置：** 当前不能通过登录页创建这些可用身份。隔离自动化使用受控 Session fixture。若进行本地人工页面演练，必须从对应自动化脚本的临时测试环境和测试凭据开始，不得把 Token 复制到文档、聊天或持久化工单。

### 3.1 本地人工 UAT 浏览器环境准备（opt-in）

人工模式复用 `ui-smoke.sh` 的本地迁移和合成 fixture，但不会执行后续自动化断言；只有显式设置 `M5_MANUAL_UAT_MODE=1` 且使用交互式桌面终端时才启动。默认 CI/自动化行为保持不变。

支持两种 Linux 桌面入口：原生 Ubuntu 24.04 Desktop，或 Windows 11 + WSL2/WSLg Ubuntu。两者都要求真实交互式图形会话（DISPLAY 或 WAYLAND_DISPLAY 至少一个非空）；Ubuntu Server/SSH headless 不支持。Windows 原生 PowerShell / Git Bash 不属于受支持入口；**不要直接在 Windows PowerShell 调用 Bash smoke，也不要把 Python Playwright 当作 Node Playwright 依赖**。原生 Ubuntu 步骤见 `docs/M5-UBUNTU-24.04-RUNBOOK.md`；WSL2 步骤见 `docs/M5-WINDOWS-WSL2-RUNBOOK.md`。

在原生 Ubuntu 24.04 或 WSL2 Ubuntu 桌面终端执行（先确保 Node.js 24.15.0、npm 12.1.0、Rust 1.98.1、`worker-build` 0.8.7 已安装；原生 Ubuntu 可按专用 Runbook 准备）：

```bash
cd crates/task-worker
npx --yes npm@12.1.0 ci --no-audit --no-fund
npx --yes npm@12.1.0 install --no-save --package-lock=false playwright@1.66.0
npx playwright install --with-deps chromium
npx --yes npm@12.1.0 run build
M5_MANUAL_UAT_MODE=1 PORT=8787 bash scripts/ui-smoke.sh
```

脚本会建立一次性本地 D1、运行完整 migrations、注入 synthetic Session，并启动仅绑定 `127.0.0.1` 的 Wrangler。随后打开独立 Chromium 窗口，分别加载系统管理员、团队经理、主管、组长、普通成员 A/B、项目负责人、项目成员、空 Scope 和 pending/KDF-gated 身份的对应页面。Cookie 只保存在各自 BrowserContext；不会打印或导出 Token。

执行规则：

1. 按窗口标题确认当前角色，再执行本矩阵对应的用例；项目负责人窗口使用待授予项目角色的合成候选账号；先通过团队经理窗口完成产品 UI 中的角色/成员授权，再验证项目 Scope 与越权边界，不得假设候选账号启动时已具备该权限。
2. 必须通过产品页面/API 进行人工操作，不用 SQL 直接改写验收结果。fixture SQL 只负责构建测试前置状态。
3. 每条用例分别记录 ID、角色、步骤、预期/实际、HTTP 状态/错误码和脱敏证据。浏览器启动本身不算通过。
4. 完成后回到启动终端按 Enter。浏览器关闭后，脚本自动停止本地 Worker 并删除临时 D1、Session fixture、Secret 和日志。
5. 不要在 CI、远程 Worker、生产 D1 或真实员工账号上运行。启动失败时记录错误并将对应人工项保留为待执行/失败，不得伪造通过。

## 4. 人工演练用例

状态值统一为：`待执行`、`执行中`、`通过`、`失败`、`授权阻塞`、`不适用`。可在隔离环境执行的人工用例初始状态为待执行；真实员工、真实业务样本和生产事故/灾备操作按前置门禁标记授权阻塞。本文件不会因 CI 通过自动把人工状态改成通过。

| ID | 角色 | 页面/动作 | 通过标准 | 自动化关联 | 人工状态 |
|---|---|---|---|---|---|
| M5-UI-001 | 全部 | 打开首页、我的任务、团队、项目、通知、报表 | 页面加载、导航和空/错误状态清晰；无未授权数据 | `ui-smoke.sh` | 自动化基础页面/SSR/路由检查通过；人工导航与空/错误状态验收待执行 |
| M5-AUTH-001 | 匿名用户 | 直接访问受保护页面和 API；尝试跨站写请求 | 页面/API 不泄露数据；匿名 API 401；跨站写 403 | `ui-smoke.sh`、`auth-http-security-smoke.mjs` | 自动化 HTTP/Origin/CSRF/匿名拒绝矩阵通过；人工验收待执行 |
| M5-AUTH-002 | SYS-ADMIN / TEAM-MANAGER | 创建直属账号，安全交付一次性初始密码，由新账号首次登录并改密 | 授权创建成功且只显示一次初始密码；新账号须首次改密后进入业务页；越权角色/跨团队请求拒绝；不得泄露密码哈希或留下半成品 | `admin-account-md5-browser-smoke.mjs`、`ui-smoke.sh` | 本地自动化创建路径通过；需求方生产上线后人工旅程待执行 |
| M5-ORG-001 | SYS-ADMIN | 创建 Team 并指定有效初始经理 | Team 出现在目录；经理成为有效成员且获得正确 Team Scope 角色 | `organization-resource-lifecycle-browser-smoke.mjs` | 自动化通过；人工 Team 创建/经理指定演练待执行 |
| M5-ORG-002 | TEAM-MANAGER | 编辑授权 Team/Project；尝试创建或归档 Team | 授权资源编辑成功；无权创建/归档 Team；越权请求由服务端拒绝 | `organization-resource-lifecycle-browser-smoke.mjs` | 自动化通过；人工授权编辑/越权拒绝演练待执行 |
| M5-ORG-003 | SYS-ADMIN / 各级管理者 | 创建直属下级、授予/撤销逐级角色 | manager→supervisor→leader→member；不可跳级、跨 Team、自我提权或创建 system_admin | `ui-smoke.sh`、账号/角色 D1 测试；#520816 覆盖经理/项目负责人 API；#521080 覆盖主管/组长各自 Session 的逐级授予与 D1 直属下级守卫 | API/Worker 自动化通过；人工逐角色演练待执行 |
| M5-ORG-004 | SYS-ADMIN | 调整直属上级 | 必须填写原因；禁止自指/环；并发旧关系返回 409 | manager relation API/D1 测试 | API/D1 自动化覆盖通过；人工管理界面与并发场景验收待执行 |
| M5-ORG-005 | 资源管理者 | 添加/移除 Team/Project 成员，授予/撤销 Scope 角色与代理 | 成员与角色分离；移除成员撤销相关 Scope/代理；重新加入不复活旧授权；代理不可转授/越 Scope | `ui-smoke.sh`、组织成员/代理 D1 测试 | 自动化通过；人工成员/角色/代理生命周期演练待执行 |
| M5-ORG-006 | SYS-ADMIN | 禁用、启用、归档账号 | 禁用撤销 Session，且有效 Scope 角色/代理失效但记录保留；启用后仍有效的原授权恢复、旧 Session 不恢复；归档前调整直属下级；归档原子撤销 Session/成员/角色/双向代理，追加撤销事件并保留任务历史；最后系统管理员受保护；归档不可逆 | `ui-smoke.sh`、`test_account_archive_queries.py`；Product Worker #52134545226 完整 success | 自动化通过；人工账号生命周期演练待执行 |
| M5-ORG-007 | SYS-ADMIN / TEAM-MANAGER / PROJECT-LEADER（负向） | 归档/恢复 Project 和 Team | Team 归档级联 Project；恢复 Team 不恢复 Project；Team Manager 可恢复所属 Team 的 archived Project；Project archive 撤销旧 project_leader membership/role 后，该用户不能恢复（404）；恢复资源不复活旧成员/角色/代理 | `organization-resource-lifecycle-browser-smoke.mjs`；Project Leader 负向恢复用例；Product Worker #52134545226 对 main SHA `ab692c1131aa38d990eb7018755a459465b8bff4` 通过 | 自动化通过；人工资源归档/恢复演练待执行 |
| M5-ORG-008 | SYS-ADMIN / 具备对应 Scope 权限的管理者 / 代理人 | 创建、撤销和检查 Team/Project 临时代理授权 | 仅可将委派人当前在同一 Scope 直接持有且允许委派的权限授予代理人；校验 starts_at ≤ now < expires_at；拒绝 global/system_admin、跨 Scope、二次转授和重叠重复来源；重叠请求 409 `delegation_conflict`，普通 D1/审计事件写入故障 503 `delegation_unavailable`；仅委派人或 system_admin 可撤销；代理人自撤销必须 403 `delegation_revoke_denied`；到期/任一方失去成员资格或原权限后立即失效；审计同时记录委派人和代理人 | Product Worker #52134545226 local Worker HTTP/SQLite 回归通过：Team/Project Scope 有效权限、委派人直接角色撤销、双方账号禁用、overlap 409、审计事件失败回滚与撤销事件去重均通过；代理列表 is_active 与实际权限条件一致 | 自动化通过；人工代理授权演练待执行 |
| M5-TASK-001 | MEMBER-A | 在 /my-tasks 自主创建任务 | 创建成功后列表/详情可见；默认无需验收；不可指定越权负责人或 Scope | `browser-logout-smoke.mjs` + `ui-smoke.sh` | 自动化通过；人工员工自主创建演练待执行 |
| M5-TASK-002 | TEAM-MANAGER / TEAM-SUPERVISOR / TEAM-LEADER | 在同一有效 Team Scope 内分配任务给有效成员（可非直属汇报下级） | 负责人、Team/Project Scope、`requires_review=true` 和 `task_assigned` 通知收件人正确；无 `task:assign` 权限或非有效成员必须拒绝 | `task-lifecycle-browser-smoke.mjs`：管理员、经理、主管、组长四类角色正向旅程；Task API/Domain/D1 测试覆盖成员与 Scope 约束 | 自动化通过；隔离人工逐角色演练待执行 |
| M5-TASK-003 | MEMBER-A | 更新进度、工作内容、阻塞原因和下一步计划 | 0–100；todo 进度为 0、done 为 100；进展、事件和任务版本原子一致 | 成员进度 UI：`browser-logout-smoke.mjs`；Task API/Domain/D1 测试 | 自动化通过；人工成员进度更新演练待执行 |
| M5-TASK-004 | MEMBER-A / 管理者 | 执行 todo→in_progress→blocked→in_progress→review→done，并演练验收退回/重提 | 状态机合法；要求验收的任务必须 review；退回必须填写原因，成员重提后可再次通过 | `browser-logout-smoke.mjs` 覆盖阻塞/解除阻塞；`task-lifecycle-browser-smoke.mjs` 覆盖验收退回/重提/通过 | 自动化通过；人工完整状态机/验收旅程待执行 |
| M5-TASK-005 | 任务负责人 / 管理者 | 完成/取消后带原因 reopen；并发提交旧版本 | 只有具备 reopen 权限者可带原因重开；取消任务重开为 todo 时进度清零；旧 expected_version 返回 409，刷新后可按新版本操作 | `browser-logout-smoke.mjs`、`task-lifecycle-browser-smoke.mjs` 覆盖完成/取消重开与进度清零；旧版本冲突 409 和显式刷新恢复 | 自动化通过；人工重开/并发冲突旅程待执行 |
| M5-TASK-006 | MEMBER-A / MEMBER-B | 以 collaborator 和 observer 打开同一任务 | collaborator 可进展/普通流转但不可管理字段；observer 只读；失去成员资格后访问和协作授权失效 | `task-collaboration-ui-smoke.mjs` | 自动化通过；人工双用户协作/观察者旅程待执行 |
| M5-NOTIF-001 | MEMBER-A / MEMBER-B | 触发任务事件、查看通知、逐条/全部已读 | 只向 Spec 定义的收件人发送；用户之间隔离；已读操作幂等 | `browser-logout-smoke.mjs` + 通知 API/D1 测试 | 自动化通过；人工双用户通知旅程待执行 |
| M5-AN-001 | MEMBER-A / TEAM-MANAGER / PROJECT-LEADER | 查看个人/Team/Project 报表并导出 CSV | Scope 正确；无 Scope 显示空状态；JSON/CSV 窗口、summary 一致；部分失败不伪装为 0 | `reports-time-analytics-browser-smoke.mjs` | 自动化通过；获批真实匿名样本复算与业务口径确认待执行 |
| M5-ADMIN-001 | SYS-ADMIN | 查看账号目录、详情、成员、角色、代理和审计 | 详情字段按权限脱敏；管理操作有原因/版本约束；审计不包含凭据 | `ui-smoke.sh` 页面/API、账号/组织测试 | 目录/详情/权限/审计自动化基础覆盖通过；人工管理员操作演练待执行 |
| M5-OPS-001 | SYS-ADMIN / 运维复核人 | 查看设置状态，执行本地备份/独立恢复 | 设置页只读；本地恢复后 schema、外键、关键关系与审计一致；双人复核记录完整 | Age/Wrangler local D1 backup/restore smoke | 本地 Age/Wrangler 自动化备份恢复通过；人工双人复核与生产灾备待执行 |
| M5-OPS-002 | 运维操作人 + 复核人 | 桌面演练 Worker 5xx、D1 故障、migration 失败、凭据泄露和跨 Scope 事件 | 能正确分级、停止重复写、保留脱敏证据、升级负责人；不擅自远程恢复/部署 | Runbook 静态审查 | 待执行 |
| M5-UAT-001 | 真实员工 | 登录并完成任务创建/接收/更新/验收/通知 | 真实凭据、部署、访问入口、备份与容量门禁全部通过并获批后才能执行 | 不适用 | 授权阻塞 |
| M5-UAT-002 | 业务负责人 + 第二复核人 | 复算匿名真实业务统计样本 | 使用获批匿名 CSV；严格校验器通过；第二人独立复算并签字 | `scripts/validate_analytics_sample.py`、11 项校验器单测 | 授权阻塞 |
| M5-UAT-003 | 运维负责人 + 复核人 | 生产事故/灾备演练 | 生产目标、维护窗口、外部备份介质、恢复点和 RPO/RTO 均审批并记录 | 本地恢复自动化仅作准备 | 授权阻塞 |

## 5. 记录与退出标准

每次人工执行必须新增一条结果记录，至少包含：

- 用例 ID、执行日期、操作者/复核者角色（不记录密码或 Token）。
- 精确代码 SHA、Worker/D1 环境类别和隔离数据集标识。
- 前置账号角色、Team/Project Scope 和任务状态。
- 操作步骤、预期结果、实际结果、HTTP 状态/错误码。
- 缺陷 ID、脱敏截图/日志、修复 commit 和复验 Workflow Run。
- 最终状态：通过、失败、授权阻塞或不适用；不得用“基本通过”。

M5 阶段 A 退出条件：

1. 所有可在本地/隔离环境执行的人工用例完成；认证真实凭据项明确标记授权阻塞，不得伪造通过。
2. 所有 Critical/High 缺陷关闭，并且服务端拒绝路径有证据。
3. 管理员、团队经理、主管、组长、成员、项目负责人/成员角色均至少完成适用的正向和负向旅程。
4. 任务、通知、统计、审计和恢复结果可复核；所有失败/部分失败场景有处置记录。
5. 人工结果与自动化结果分栏记录，不能以 CI 绿灯替代人工验收。

阶段 B 真实员工试用仍必须等待 M4 认证、安全、容量、生产灾备、部署和访问授权门禁全部通过，并取得独立启动授权。

## 6. 当前执行状态

截至 2026-12-28：

- **最新自动化基线：** Product Worker #848 [Run 52283534331](https://github.com/yitao2/tasks-manager/actions/runs/52283534331) 与 Product Core #640 [Run 52283534326](https://github.com/yitao2/tasks-manager/actions/runs/52283534326) 对 SHA `8edfcc8` 双轨终态 success。Worker 56 个实际步骤、Core 16 项实际检查均 0 failure；每条仅 cargo-audit 安装因缓存命中 skipped，审计主体实际成功。
- **自动化覆盖：** Worker #848 已通过新人工 UAT helper 语法、默认 ui-smoke 路径、SSR/Chromium、管理员重置、Session/并发改密 D1 Batch、PBKDF2 Runtime、组织/账号/Bootstrap/限流/RBAC/审计/Analytics/Scope、Age/Wrangler 本地恢复及 fresh migrations/ledger。
- **并发改密：** Worker #847 已实际通过同一旧 auth_version 双请求 D1 HTTP 竞争：一个 200、一个 409；auth_version 只递增一次、只新增一条审计、全部旧 Session 撤销。
- **人工执行入口：** `M5_MANUAL_UAT_MODE=1` 可在 Ubuntu 桌面启动本地 headed Chromium 与 10 个独立合成身份窗口；只绑定 localhost，按 Enter 后自动清理临时 Worker/D1/Session。Worker #848 验证了脚本语法和默认自动化路径；首次桌面启动尚待操作者确认。
- **人工状态：** 22 项本地/隔离人工用例仍全部待执行；3 项真实员工/匿名样本/生产灾备继续分别授权阻塞。不得以 CI 绿灯替代人工操作记录。

## 2026-12-27 自动化证据更新（Product Worker #52051460796）

- Product Worker #52051460796 对验收 SHA `aaa8071346d74cc9306017530f5f36f2fbe45960` 完整成功（49 success、0 failure、1 cache-hit skipped（`Audit formal Worker Rust dependencies` 实际 success））。该轮通过 SSR/Chromium、任务与通知旅程、Team/Project 生命周期、账号/权限/统计 D1 专项、Session HTTP Cookie 故障注入、Age/Wrangler 本地恢复和 migration ledger。
- 员工自主创建任务的首次复验发现合成成员缺少 Team Scope `task:create` grant；夹具已补齐并由本轮完整验收覆盖。产品 RBAC 规则未放宽。
- 本轮只证明自动化与隔离测试环境，不将任何人工状态改为通过。第 4 节所有人工演练仍需逐角色执行并记录；真实员工 UAT、真实统计样本双人复算和生产事故/灾备演练继续按授权门禁处理。


## 2026-12-27 任务生命周期浏览器覆盖增量（Product Worker #52058006874）

- Product Worker [#52058006874](https://github.com/yitao2/tasks-manager/actions/runs/52058006874) 对精确 SHA `92e33a022f6c097fcc0c02904dabd9756b9ff19c` 完整 success：49 项成功、0 失败、1 项 `Install cargo-audit` 因工具缓存跳过，Rust 依赖审计实际成功。
- `browser-logout-smoke.mjs` 新增员工 `in_progress → blocked → in_progress`、阻塞事件、创建者 `task_blocked` 通知、管理员取消任务并带原因重开为 `todo`、进度清零和两条独立 `task.reopened` 历史断言。
- `task-lifecycle-browser-smoke.mjs` 新增验收退回（要求原因）、成员重新提交、管理员再次通过，以及取消任务重开通知收件人核对；清理新增未读通知后再验证自主创建者不收到自己的创建通知。
- 本轮仅修改浏览器验收脚本和 CI 触发标记，没有修改产品运行时代码或放宽 RBAC。自动化通过不代表人工 UAT 通过；团队经理/主管/组长角色各自的任务分配浏览器旅程仍待补齐。

## 2026-12-27 Product Worker 全量验收通过：多层任务分配与 Scope 生命周期断言（#52067735725）

- Product Worker [#52067735725](https://github.com/yitao2/tasks-manager/actions/runs/52067735725) 对精确 SHA `e06b1d2562e2ea651b1f62813fff38f36d8a6747` 完整 success。Job `check` 的所有实际执行步骤均成功；`Install cargo-audit` 因工具缓存命中 skipped，但 Rust 依赖审计步骤实际执行并成功。
- 通过范围包括核心 Markdown 检查、Rustfmt、正式/隔离 Feature Wasm 构建、Clippy、Worker 原生测试、Rust/npm 依赖审计、Age + Wrangler local D1 备份恢复、Topcoat Worker artifact、SSR/Chromium、Session Cookie 失败清理故障注入、Team/Project 生命周期、账号/权限/统计 D1 专项、fresh D1 migrations 与 migration ledger。
- Chromium 任务生命周期日志明确通过管理员、team-manager、team-supervisor、team-leader 四类角色的任务分配旅程；并通过成员进度、阻塞/解除阻塞、验收退回/重提/通过、完成任务重开、取消任务重开与历史记录检查。
- 成员恢复后的审计断言按实际 Team/Project Scope 限定：只要求本次离队涉及的 Team `910000201` 与 Project `910000203` 授权/审计事件被撤销或记录，同时验证无关 Team `910000101` 的独立有效角色保留。该修复只调整测试快照范围，没有放宽产品权限或审计行为。
- 本轮提交涉及测试脚本与 CI 触发标记，不修改产品运行时代码。证据来自本地 Wrangler、隔离 D1、合成 Session 和 Chromium，不代表人工 UAT、真实认证或生产验收。
- 仍未执行远程/生产 D1、真实 Workers Free KDF 资源测量与算法审批、生产备份介质/Time Travel/远程恢复、部署、公网/内部访问开放或真实员工 UAT；相关门禁继续关闭。



## 2026-12-27 角色授予 API 真实 Worker Session 边界测试通过（#520816）

- Product Worker [#520816](https://github.com/yitao2/tasks-manager/actions/runs/52081628773) 对 SHA `6e2acfa8054a7b834f7b4cce3a9ae38693216ec4` 完整 success。
- 团队经理真实 Session：越级授予 `team_leader` → 403；非直属用户授予 `team_supervisor` → 409，由 D1 Repository Guard 拒绝；跨 Team Scope → 403。
- 项目负责人真实 Session：自身 Project Scope 授予 `project_member` → 200；跨 Project Scope → 403。
- 这是隔离 Worker/合成账号的 API 自动化证据；人工逐角色 UAT 和真实认证仍保持待执行/授权阻塞。服务端角色策略未因测试而放宽。


## 2026-12-27 角色授予 API 与联合验收更新

- Product Worker [#520816](https://github.com/yitao2/tasks-manager/actions/runs/52081628773) 已通过经理越级/非直属/跨 Team 授予拒绝，以及项目负责人自身 Project Scope 授予成功和跨 Project Scope 拒绝。
- Product Worker [#521059](https://github.com/yitao2/tasks-manager/actions/runs/52105996000) 文档校准与 Worker 全量复验通过。
- M5-ORG-003、M5-TASK-002 等人工状态保持待执行；CI 自动化不替代隔离环境人工逐角色操作。


## 2026-12-27 逐级角色授予 API 覆盖验收通过（Product Worker #52108002406）

- 使用独立主管与组长直属目标 fixture，通过各级管理者自己的隔离 Session 调用正式 `POST /api/roles/grant`。
- 主管：向直属下级授予 `team_leader` 返回 200；向末级成员越级授予返回 409/`role_assignment_conflict`；尝试授予同级 `team_supervisor` 返回 403。
- 组长：向直属下级授予 `team_member` 返回 200；向非直属用户授予返回 409/`role_assignment_conflict`；尝试授予 `team_leader` 返回 403。
- Product Worker #52108002406 完整成功；这些是隔离 Worker 自动化证据，不关闭 M5-ORG-003 人工逐角色操作状态。


## 2026-12-27 M5 账号生命周期证据边界更新（Product Worker #52134545226）

- M5-ORG-005：Team/Project 资源成员退出与重新加入的 migration 回归已断言 Scope 角色/代理撤销、撤销事件和旧授权不复活；正式隔离环境人工逐项操作仍待执行。
- M5-ORG-006：Product Worker #52134545226 已重新通过完整账号禁用/启用和终态归档 smoke。禁用时有效 Scope 角色/代理失效但成员/角色/代理记录保留；启用后未撤销且未过期的授权恢复，旧 Session 不恢复。归档后 Session、Team/Project memberships、Scope roles、双向 delegations 均撤销，撤销事件完整，任务/任务事件历史保留；三类 Batch 失败注入回滚通过。
- M5-ORG-007：Team/Project 归档恢复已有 SQLite migration 与 Chromium 自动化覆盖；资源恢复不复活旧成员/角色/代理，Team 恢复不自动恢复子 Project。人工逐项操作仍待执行。
- M5-ORG-008：Team/Project 代理有效权限与列表状态、重叠请求 409、审计触发器失败回滚/去重由 Product Worker #52134545226 通过。
- 自动化通过不解除 M5 人工 UAT；所有人工状态仍为待执行，真实员工账号、真实业务数据和生产环境验收仍受独立授权门禁限制。


### M5-ORG-007 新增 Project Leader 恢复权限负向用例（Product Worker #52134545226 已通过）

- 新增独立 project_leader 合成账号和隔离 Session；由管理员将其加入 Team 并创建初始 Project Leader 关系。
- 团队经理归档该 Project 后，方案 A 触发器应终止 Project membership 并撤销 project_leader 的 Project Scope 角色。原 Project Leader 使用自己的 Session 调用 restore API 应返回 404 `resource_not_found`；随后团队经理仍应能恢复该 Project。
- 该用例区分“active Project 的 project:manage 归档权限”和“归档后恢复权限”，避免把二者误合并。Product Worker #52134545226 对 main SHA `ab692c1131aa38d990eb7018755a459465b8bff4` 全量 smoke 已通过；自动化待测项关闭，人工 M5 状态保持待执行。


## 2026-12-29 Windows/WSL2 执行说明

- 为 Windows 操作者增加 WSL2 Ubuntu + WSLg 路径，完整工具链与隔离边界见 `docs/M5-WINDOWS-WSL2-RUNBOOK.md`。
- 本地 M5 人工测试依赖 Node Playwright 1.66.0；Python Playwright 包不满足 Node `import`。手册现补充了 CI 同款临时 Node Playwright 安装步骤。
- 现有脚本默认启动 Playwright 管理的 Chromium，不自动使用 Windows 已安装的 Chrome。


## 2026-12-30 21:43（北京时间）KDF/Preview 安全边界更新

- #133/#137 Remote Dev 请求矩阵已完成，但 Analytics 无 invocation rows，资源门禁均未通过；不得把请求成功记为 KDF 生产验收。
- Worker Preview Harness 尚处于本地 mock/CI 验证阶段，尚未创建真实 Preview。workers.dev Preview URL 默认公开；真实运行需要新专用 Token、准确 SHA 单次授权和公开 URL 风险接受。
- 旧 CLOUDFLARE_REMOTE_TEST_API_TOKEN 撤销与 GitHub Secret 删除仍待用户留证；CLOUDFLARE_PREVIEW_TEST_API_TOKEN 尚未创建。
- 22 项隔离人工旅程仍需逐项执行和留证；10 个角色窗口启动记录不等于用例通过。


## 2026-12-30（北京时间，UTC+8） 当前自动化门禁

- Remote Dev #133/#137 请求矩阵成功但无 Analytics 样本，资源门禁 fail closed；不视为生产 KDF 验收。
- Preview 本地 Harness 的 Analytics 分组、cleanup mock、fail-closed auth 正在由 Auth Benchmark #313 验证（Run 52770045382）。未通过前不创建真实 Preview。
- 22 项 M5 人工旅程仍需用户在隔离浏览器逐项执行并留证；自动化 CI 不替代真实业务角色 UAT。
