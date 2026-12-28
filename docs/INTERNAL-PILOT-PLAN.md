# TeamWork 内部试用计划与验收记录模板

> **2026-12-28 最新本地/隔离自动化状态：** Product Worker #838 [Run 52264403010](https://github.com/yitao2/tasks-manager/actions/runs/52264403010) 对产品代码 SHA `980eb730e2b312be040b08a0cf6c5ba65aacbb8a` 完整通过：56 个实际步骤成功，只有 `Install cargo-audit` 因缓存命中 skipped，依赖审计主体实际通过。Product Core #631 [Run 52266126703](https://github.com/yitao2/tasks-manager/actions/runs/52266126703) 与 Product Worker #839 [Run 52266126685](https://github.com/yitao2/tasks-manager/actions/runs/52266126685) 对最终同步 SHA `c5dc7e49c6efafce18c68d5ae90e3a9ffdbeaac8` 均终态 success；Core 16 个实际检查通过，Worker 56 个实际步骤成功、1 个缓存安装步骤 skipped、0 failure。覆盖 KDF Web Crypto/CSPRNG 候选 Runtime、管理员重置 Chromium、Session/改密 D1 Batch 回滚、组织/账号/RBAC/Analytics、Age/Wrangler 本地恢复和 fresh migrations/ledger。以上均为本地/隔离自动化，不构成人工 UAT 或生产验收。M5 22 项本地/隔离人工旅程尚待操作者逐项记录；真实 KDF/凭据成功路径、远程 D1、生产灾备、部署/访问入口和真实员工试用仍未完成或未获授权。

> 版本：0.1.0
> 日期：2026-12-25
> 状态：准备稿；**当前不可启动真实员工试用**
> 对应计划：`docs/PRODUCT-DEVELOPMENT-PLAN.md` M5
> 原则：测试账号验收、受控试用、真实员工分批启用是三个不同阶段；不得跳过前置门禁。

> **最新自动化验收（2026-12-27）：** Product Core [#52109823653](https://github.com/yitao2/tasks-manager/actions/runs/52109823653) 对运行时代码 SHA `ea13507e442ec927efb69ba852b89d3727776d4f` 完整通过；Product Worker [#52116003141](https://github.com/yitao2/tasks-manager/actions/runs/52116003141) 对测试脚本 SHA `73da8c68958f23c1168db47cdcfac3fbe9ec3a12` 完整通过，新增代理授权重叠窗口 D1 migration 与代理人越权撤销 403 Chromium 回归通过。Auth Benchmark POC [#52109828206](https://github.com/yitao2/tasks-manager/actions/runs/52109828206) 的本地 PBKDF2 Web Crypto 参考向量与 Wasm 构建通过。以上仍是本地/隔离自动化证据；真实 KDF 资源测量/凭据登录、远程 D1/生产灾备、部署和员工 UAT 未完成，因此内部试用保持未启动。

> **历史验收记录：** 早期 Worker/Core 结果仅保留作历史追溯；当前唯一有效验收基线以 `docs/EXECUTION-ROADMAP-2026-12-28.md` 和 `docs/PRODUCT-DEVELOPMENT-PLAN.md` 顶部状态为准。
> **当前交付/授权边界：** 本地 KDF candidate Runtime 已通过，但只在隔离 Worker 里验证 Web Crypto/CSPRNG 正确性和故障 fail-closed；`WorkerKdfGate` 继续 fail closed，真实成功登录、Session 签发、初始凭据、改密和管理员重置仍不可用于真实员工。Remote KDF #126 在 Remote Dev 启动前失败，没有 Cloudflare 资源样本，旧 SHA 授权失效。远程 D1、生产灾备、正式部署/访问入口和真实员工试用仍须分别单独授权。本文所引 CI 均不构成人工 UAT 或生产验收。
> **当前交付/授权边界：** 本地 KDF candidate Runtime 已通过，但只在隔离 Worker 里验证 Web Crypto/CSPRNG 正确性和故障 fail-closed；`WorkerKdfGate` 继续 fail closed，真实成功登录、Session 签发、初始凭据、改密和管理员重置仍不可用于真实员工。Remote KDF #126 在 Remote Dev 启动前失败，没有 Cloudflare 资源样本，旧 SHA 授权失效。远程 D1、生产灾备、正式部署/访问入口和真实员工试用仍须分别单独授权。本文所引 CI 均不构成人工 UAT 或生产验收。

## 1. 当前启动状态

隔离环境人工操作用例见 [M5 隔离环境人工验收矩阵](M5-ISOLATED-UAT-MATRIX.md)。该矩阵把自动化证据、人工执行和授权阻塞分开记录；CI 通过不会自动关闭人工用例。

当前产品仍不能向真实员工开放。以下条件全部满足之前，本文只用于准备和本地/隔离环境演练：

- 生产 PasswordVerifier、PasswordHashGenerator、InitialCredentialIssuer 已通过适用算法安全审查和 Workers Free CPU/内存/并发验收；不能以本地耗时或 Wasm 编译替代。
- 登录、Session 签发/撤销、首次改密、主动改密、管理员重置、账号创建和 Bootstrap 的真实密码旅程完成浏览器 E2E。
- Core/Worker 当前代码 SHA 的格式、测试、Clippy、Rust/npm 依赖审计、Wrangler 本地 D1 migrations、SSR/Chromium smoke、备份恢复和安全回归全部通过。
- 对当前具体 commit、Cloudflare 远程 D1 migration、Worker 部署及内部访问入口分别取得单次明确授权；任何一项授权均不隐式包含其他动作。
- 至少完成一次隔离数据库备份恢复演练，恢复后验证账号、任务、任务事件、通知、审计和组织成员关系数量/一致性。
- 20–100 人目标的生产容量、CPU/D1 使用量和成本余量有可追溯证据；本地 100 用户 smoke 不能替代线上容量证据。
- 管理员手册、员工快速上手、FAQ/事故 Runbook 已由实际操作演练验证，所有示例 URL、命令和权限边界与当前部署一致。

**当前已知发布门禁：** 生产 KDF 仍由 fail-closed `WorkerKdfGate` 阻断。即使账号 API/UI 已接线、D1 SQL 回归通过，也不能真实登录、签发初始密码或启动员工试用。

Product Worker #52035767531 对精确 SHA `08b0a18db34966b21e91f427bbc6119d205f9ab5` 完整 success，Session HTTP Cookie 清理隔离故障注入通过；默认 Worker 测试路由 404。此前 #51987697197 已通过 Team/Project 生命周期 Chromium 10 项断言；Product Core #51979925456/#51981103018 通过统计独立参考复算与匿名样本校验器 9 项单测；PBKDF2 Web Crypto 本地固定向量正确。以上均为本地/隔离环境和合成身份证据，不解除生产 KDF、远程 D1、生产灾备、部署和员工 UAT 门禁。

## 2. 试用阶段

### 2.0 自动化覆盖与人工验收边界（2026-12-26）

自动化 CI 通过只证明对应 SHA、对应合成数据和对应本地环境的测试范围，不等于管理员/员工已经完成实际操作演练。当前覆盖边界如下：

| 领域 | 已有自动化证据 | 仍未关闭的人工/环境验收 |
|---|---|---|
| 认证与账号 | 有效合成 Session 下创建/重置/首次改密的 KDF fail-closed HTTP/D1 回归；账号禁用/归档和旧 Session 撤销的 Chromium 旅程 | Workers Free 真实 KDF CPU/内存/并发测量、正式算法审批、真实凭据登录/首次改密/重置密码旅程 |
| 组织与 RBAC | 多层级管理、Scope 授权、团队/项目归档恢复及 D1 原子回滚相关测试；账号归档真实 Chromium UI | 管理员和各层级角色在真实目标环境中的端到端人工操作；实际业务组织数据核对 |
| 任务与通知 | Worker API/D1 真实任务状态、首次/重复完成、重新打开、阻塞区间事件；事件触发通知及收件人隔离回归 | 管理者分配、员工自主创建、协作、验收、通知已读等完整角色旅程的人工可用性确认 |
| 统计与导出 | Product Worker #51931656713 已通过 Chromium 窗口/粒度联动、无 Scope 空状态、跨 Scope JSON/CSV 403、拒绝 CSV 不写审计、部分失败双向故障注入和可选 summary 缺失回退 | 真实业务数据复算、导出内容人工核对 |
| 备份恢复 | 真实 Age 加密/校验、Wrangler 本地 D1 导出并恢复到独立 store、SQLite integrity/foreign_key 检查、15 类关系快照逐项一致；新增 10 项业务不变量已由 Worker #51976032205 的真实 Age + Wrangler 步骤通过 | 本地业务一致性自动核对子项通过；外部备份介质登记、生产 Time Travel、生产恢复和 RPO/RTO 实测仍待授权 |
| 平台与容量 | Rustfmt、Wasm build/Clippy、依赖审计、28 项 migrations、SSR/Chromium、20/50/100 用户本地 Worker/D1 混合负载 | Cloudflare 远程 D1 rows_read/duration/队列、Workers Free 资源余量及目标环境容量证据 |

### 自动化证据定位

| 验收能力 | 当前自动化入口 | 数据/身份边界 |
|---|---|---|
| 登录 HTTP 安全、Bootstrap HMAC、可信来源、BodyLimit、no-store、限流 Secret fail-closed | `crates/task-worker/scripts/auth-http-security-smoke.mjs`、`auth-rate-limit-secret-fail-closed-smoke.mjs`，由 `ui-smoke.sh` 编排 | 仅本地 Wrangler、隔离 D1、合成凭据；不执行真实密码 KDF |
| Session 登录态、登出、账号禁用/归档后的旧 Session 拒绝 | `crates/task-worker/scripts/browser-logout-smoke.mjs` | 本地 Chromium 注入合成 Session Cookie；验证业务授权和撤销，不证明真实登录 |
| 任务协作角色与页面控件隔离 | `crates/task-worker/scripts/task-collaboration-ui-smoke.mjs` | 本地 Chromium + 合成 Session；分别覆盖 observer/collaborator |
| 统计窗口/粒度、无 Scope 空状态、双向部分失败、可选 summary 缺失回退 | `crates/task-worker/scripts/reports-time-analytics-browser-smoke.mjs` | 本地 Chromium、隔离 D1；故障注入仅修改本地响应 |
| 备份密文校验、真实 Age 加密、Wrangler 本地 D1 独立恢复 | `test-backup-d1-age.sh`、`test-backup-d1-wrangler-age.sh`、`test-restore-d1-wrangler-local.sh` | 合成多表数据；不访问远程 D1、不触发生产恢复 |
| 团队/项目归档、恢复和 D1 原子回滚 | `test-organization-resource-lifecycle.py` 与 Worker D1 smoke | 本地隔离数据库；不代表真实业务组织数据已核对 |

上述脚本只能作为隔离环境自动化证据。使用 SQL 直接构造 Session fixture 是测试手段，不能用于生产账号初始化，也不能替代真实 KDF、真实登录与员工操作验收。

**人工验收执行限制：** 当前生产 KDF Gate 仍 fail closed，且未授权远程部署/公网入口，因此不能创建真实员工凭据或启动真实员工试用。不得使用模拟 Session、手工 D1 写入或降低密码参数来伪造人工验收完成。可继续在本地/隔离环境完善自动化旅程和手册；只有真实凭据与目标环境门禁通过后，才执行真实角色人工演练。


### 阶段 A：隔离环境测试账号验收

目标：不接触真实员工账号或生产数据，验证产品完整旅程和权限边界。

参与账号按角色准备：
- 系统管理员：初始化、创建/禁用/重置账号、组织管理、审计和统计。
- 团队经理：创建直属主管，查看被授权团队目录和统计。
- 团队主管：创建直属组长，管理其授权的任务。
- 团队组长：创建直属成员，接收/分配任务。
- 普通成员：自主创建任务、接收任务、更新进展和提交阻塞。
- 项目负责人/项目成员：仅验证项目 Scope 内的成员和任务操作，不隐式取得团队/全局权限。

最小验收旅程：
1. 首个管理员初始化、首次改密、重新登录；验证 Secret 不进入响应以外的位置、日志或审计。
2. 系统管理员创建多层级团队账号；检查 manager_id、team membership、role Scope 和 `account.created` 审计。
3. 团队经理/主管/组长各自创建直属下一层级；尝试跨团队、越级、创建 system_admin 和自我提权，必须被拒绝。
4. 管理员和团队管理者读取目录/详情；尝试越权 user_id、team_id、读取邮箱和全局角色，必须被拒绝或脱敏。
5. 任务分配和自主创建两种路径均执行；覆盖待办、进行中、阻塞、待验收、完成、取消、reopen（按已冻结规则）。
6. 对任务提交进展、阻塞原因和下一步计划；检查任务历史、站内通知、收件人隔离、已读状态和审计记录。
7. 验证个人、团队、项目统计和 CSV 导出；导出的数据必须和当前 Scope 相符，统计字段可由任务/事件数据复算。
8. 禁用账号、撤销角色/代理、移除组织成员后，检查已有 Session、旧 Scope、通知和任务访问即时失效。
9. 执行备份、独立位置恢复和恢复后数据核对；不要在唯一数据库上直接试验破坏性恢复。
10. 验证浏览器跨站写请求拒绝、`Cache-Control: no-store`、敏感响应脱敏、异常错误边界及请求体大小限制。

阶段 A 退出条件：
- 所有 Critical/High 缺陷关闭。
- 所有拒绝用例确认服务端拒绝；不能只依赖按钮隐藏。
- 每条验收项记录测试 commit SHA、Workflow Run、结果和修复提交。
- 无真实员工或生产凭据参与。

### 阶段 B：小范围内部试用

只有阶段 A 通过、生产发布门禁完成、部署及访问入口逐项授权后才允许启动。

试用组织方式：
- 由系统管理员在系统内创建账号；不开放公开自助注册。
- 验证账号创建层级矩阵：系统管理员可创建非 system_admin 账号；团队经理→主管→组长→普通成员只能逐级创建直属下一层，团队管理者不能覆盖 manager_id 或跨团队创建。当前 KDF Gate fail closed，需同时验证 503、无初始密码、无 D1 半成品；不得把表单/策略测试误记为真实凭据发放通过。
- 首批试用人员由业务负责人指定；不因本计划自行决定试用人员、账号数量或真实任务数据范围。
- 首次登录必须完成强制改密；密码只通过批准的安全渠道交付，不在聊天、工单或普通邮件中传播。
- 试用范围限定为已批准的团队、项目和任务；每个试用账号只授予完成工作所需的最小 Scope 权限。
- 试用开始前记录部署 commit、Worker 版本、D1 migration ledger、备份时间、恢复验证结果和回滚负责人。
- 每日收集阻断缺陷、数据隔离问题、操作困惑和统计口径反馈；不采集不必要的个人敏感信息。

重点观察：
- 任务分配与自主创建是否符合实际工作方式。
- 员工能否在不接受额外培训的情况下完成进展更新。
- 主管能否识别阻塞任务、逾期风险和团队进度。
- 通知是否及时、收件人是否正确、是否存在重复/漏发。
- 统计是否与任务状态和业务实际一致。
- 多团队、多项目和多层级汇报下是否出现越权或数据遗漏。
- 页面/API 延迟、Worker CPU/D1 用量、错误率和免费额度余量。

阶段 B 退出条件：
- 关键任务流程没有阻断缺陷。
- 无跨用户/跨团队/跨项目数据泄露。
- 没有未解释的任务、通知、审计或统计数据不一致。
- 操作手册按真实环境更新；所有已知限制有明确记录。
- 业务负责人和系统所有者确认是否扩大范围。

### 阶段 C：分批正式启用

阶段 B 验收后才进入：
1. 按业务组织结构由管理员或具备相应直属创建权限的团队经理/主管/组长分批创建真实员工账号；严格遵守逐级角色链和 Team Scope，system_admin 仅走专用初始化/提权流程。
2. 每批次确认直属上级、团队成员关系、角色授予和项目 Scope。
3. 发送独立的一次性凭据交付通知，并要求首次登录改密。
4. 每批次启用后复核账号目录、组织树、权限快照、任务列表和通知隔离。
5. 保留上一批次结果和可回滚的发布版本；出现严重安全/数据问题立即停止新账号发放。
6. 完成交付版本、部署信息、备份策略、运维流程、已知限制和遗留问题清单。

## 3. 缺陷与反馈记录格式

每条记录至少包含：

| 字段 | 内容要求 |
|---|---|
| 编号 | 唯一 ID，如 PILOT-001 |
| 环境 | 本地、隔离验收、内部试用；记录 Worker 与 D1 环境标识 |
| 代码版本 | 完整 commit SHA 与部署版本 |
| 角色/Scope | 使用的账号角色、team_id/project_id（测试环境 ID 可记录） |
| 页面/API | 页面路径、API 方法与路径 |
| 预期结果 | 按产品 Spec 描述 |
| 实际结果 | HTTP 状态、可复现表现、脱敏截图/日志 |
| 复现步骤 | 可重复的最小步骤和合成数据前置条件 |
| 严重级别 | Critical / High / Medium / Low |
| 数据/安全影响 | 是否影响数据隔离、认证、权限、完整性或可用性 |
| 处理状态 | Open / In progress / Fixed / Verified / Deferred |
| 证据 | 测试命令、Workflow Run、修复 SHA 和复验结果 |

不得在记录中存储密码、Session Token、Cookie、API Token、Age 私钥、明文备份或真实员工的无关个人信息。

## 4. 缺陷分级与处理

- **Critical：** 未授权访问、跨用户/跨 Scope 数据泄露、凭据泄露、数据不可恢复或大范围数据损坏。立即停止试用/新账号发放，保全脱敏证据，按事故流程处置。
- **High：** 认证/权限绕过、任务/组织数据错误、备份恢复失败、主要工作流不可用。暂停受影响功能或批次，修复并完成回归后再继续。
- **Medium：** 非关键功能错误、统计/文案偏差但有安全替代流程。登记负责人和目标修复版本。
- **Low：** 轻微视觉、文案和易用性问题，纳入后续迭代。

任何涉及认证、权限、数据隔离、备份/恢复和远程资源的修复，都必须增加对应自动化回归；不能只在手册中记录“已修复”。

## 5. 停止与回滚原则

触发停止条件：
- 发现任何跨用户、跨团队或跨项目数据泄露。
- 发现未授权的账号创建、角色授予、代理权限或 Session 继续有效。
- 生产 KDF/登录/Session 运行指标超过发布门槛，或出现 CPU/内存超限。
- D1 migration、备份或恢复状态不确定，或账务/配额出现未批准变化。
- 出现无法解释的数据丢失、重复任务事件、通知错发或审计缺失。

停止后：
1. 停止新增账号和新任务写入；不要通过删除用户/任务掩盖问题。
2. 保存当前 commit、Worker 版本、migration ledger、请求 ID 和脱敏日志。
3. 按已批准的访问控制/部署回滚方案关闭入口或恢复上一版本；不能擅自执行远程 D1 restore。
4. 只有在独立备份通过校验、恢复目标明确且取得单次恢复授权后，才执行数据恢复。
5. 恢复后复核用户、组织、任务、事件、通知和审计完整性，再决定是否重新开放。

## 6. 交付物

- 阶段 A：测试账号矩阵、验收结果、缺陷列表、自动化测试 Run 记录。
- 阶段 B：试用范围、参与人员批准记录、每日反馈、容量和资源观察、试用结论。
- 阶段 C：分批账号发放记录、交付版本、部署和回滚说明、备份恢复记录、已知限制和后续路线图。

**本文件是执行计划与记录模板，不构成远程部署、公网开放、真实员工账号创建或生产数据操作授权。**

## 2026-12-26 统计报表隔离验收更新

- Product Worker Run [#51931656713](https://github.com/yitao2/tasks-manager/actions/runs/51931656713) 对产品/测试 SHA `f79a5cf3b3c24b6449ed99843090a4d72e59e368` 全量成功（46/47 success、0 failure、1 cache-hit skipped）。
- Chromium 报表 smoke 明确通过个人/团队/项目统计窗口和粒度、无 Scope 空状态、双向部分失败隔离、可选 summary 缺失回退。
- 本结果仍是本地 Wrangler/隔离 D1/合成身份；真实业务数据复算和 CSV 内容人工核对未关闭。

## 2026-12-26 管理员账号创建失败路径自动化补强（已通过 Worker #51933737120）

- 新增真实 Chromium 表单旅程：系统管理员提交账号创建，生产 KDF Gate 返回 unavailable 时，页面必须展示明确提示、不得展示一次性初始密码，并恢复表单。
- 本地 D1 复核断言该测试用户名没有任何 users 记录，确保 KDF 不可用时不会留下半成品账号。
- Product Worker #51932910376 首轮通过；#51933737120 又通过提示文案异步渲染等待断言稳定化复验（46/47 success、0 failure、1 cache-hit skipped）。该测试使用本地合成 Session，不代表真实登录或账号凭据发放可用。

## 2026-12-26 本地 D1 灾备恢复完整性验收（子项通过）

- Product Worker Run [#51939514837](https://github.com/yitao2/tasks-manager/actions/runs/51939514837) 的步骤 21/46 已通过真实 Age + Wrangler 本地 D1 备份恢复往返；源库和恢复库分别执行 SQLite `integrity_check` 与 `foreign_key_check`，均满足 `ok` / 无违规记录，且 15 类业务表关系快照一致。
- 新增检查由 Python 标准库 sqlite3 只读检查 Wrangler 本地 D1 SQLite 文件；未使用 Wrangler D1 SQL API 读取 PRAGMA 结果，因为该接口对 PRAGMA 返回空 results。
- 整轮 Worker 的 SSR/Chromium、账号/组织/Session D1 专项和 migration ledger 尚待结束；本记录仅关闭本地恢复完整性子项，不代表生产 Time Travel、异地密文或远程恢复已完成。


## 2026-12-26 Product Worker #51939514837 验收矩阵更新

- **本地隔离环境已通过：** Product Worker #51939514837（SHA `ae993087e768f0e31cd2c5ea524bca83cca69c34`）46/47 success、0 failure、1 cache-hit skipped；覆盖 Worker artifact、SSR/Chromium、账号/组织/Session D1 专项、28 项 migrations/ledger，以及真实 Age + Wrangler 本地 D1 备份恢复。
- **灾备恢复校验已通过：** 源库/恢复库 SQLite integrity_check 均为 `ok`，foreign_key_check 均无违规，15 类业务表关系快照一致。
- **不得误标为完成：** 真实 KDF 与登录/凭据签发、生产 D1 容量、生产 Time Travel、外部异地密文介质、生产恢复演练、真实员工账号和员工 UAT 仍未开始/未获授权。合成 Session 浏览器测试不能替代真实员工旅程。
- **后续执行：** 继续完成管理员/员工手册与验收矩阵逐项映射、离线恢复证据和业务一致性核对；远程/生产步骤保持单次授权门禁。


## 2026-12-26 统计 CSV 与 JSON 内容一致性通过

- Product Worker #51947711299 对 SHA `e9ac4ebac3e74b2b121c1ee4a33795eda0431aec` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。Chromium smoke 对个人、团队、项目三个 Scope 的 CSV summary 行与 JSON summary 逐字段比较通过。
- 该结果是隔离合成数据的一致性验收，不等于真实公司业务数据人工复算；真实业务数据复核仍需经授权后在受控数据集上进行。
- 百分比比较现已使用两位小数容差，Product Worker #51948408552 对 SHA `37e1f1a6ec578ce8040aa8f4b7ae0462bd79529e` 完整成功（46/47 success、0 failure、1 cache-hit skipped），百分比两位小数容差比较也通过。


## 2026-12-26 管理与试用文档静态校验

- 对 README、文档索引、管理员手册、员工快速上手、FAQ/Runbook、内部试用计划、产品主计划、执行计划、阻塞台账、灾备 Spec、统计 Spec/测试 Spec、认证验收 backlog 和 KDF Runbook 共 14 份文档执行本地链接与 Markdown 代码围栏检查。
- 共检查 61 个本地 Markdown 链接，0 个失效；14 份文档的 fenced code block 均成对闭合。
- 检查发现 `docs/INDEX.md` 的本地开发命令代码块结束符多一个反引号，已修复并复验通过。该结果只覆盖文档结构与链接，不代表人工操作演练完成。

- 最新 Product Worker #51948408552 已通过两位小数容差复验；CSV summary 与 JSON summary 在个人/团队/项目三个 Scope 的一致性自动验收关闭。真实公司业务数据人工复算仍为独立待办。


## 2026-12-26 登录限流 D1 Batch 故障注入通过

Product Worker #51950036349 完整通过：本地 Wrangler D1 对 cleanup DELETE 与 source reservation INSERT 分别注入失败，登录 API 均 fail closed 返回 503，不签发 Cookie、不回显凭据，完整限流摘要桶快照保持不变。该证据不代表远程/生产 D1。

## 2026-12-26 PBKDF2 解析与初始化页面安全 smoke 通过

- Product Worker #51952667299 对 SHA `78331c920ec7ad73bb5f5195e68815a2a2c51d48` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。
- 3 项 PBKDF2 固定格式解析/hex codec Worker 原生单测通过；这不代表 Web Crypto PBKDF2 派生、Workers Free 资源或生产 KDF 选型已验收。
- `/setup` 匿名动态页面 HTTP smoke 与 Bootstrap API 无/错/超长令牌拒绝路径通过；不代表首个管理员真实初始化成功或一次性凭据已能签发。
- 内部试用仍未启动：生产 KDF、真实员工账号、远程/生产部署、容量和生产灾备门禁未解除。

## 2026-12-26 管理员账号表单角色/团队约束验收通过

Product Worker #51954507518 完整通过：Chromium 覆盖 member 无 Team、三个 team role 必须 Team、模拟创建成功后的表单 reset 恢复。测试使用本地合成管理员 Session，不执行真实账号凭据签发；内部试用和真实登录仍受 KDF/部署门禁限制。

## 2026-12-26 OriginPolicy 默认例外认证授权边界通过

Product Worker #51956259000 完整通过：无 Origin/Fetch Metadata 的非浏览器账号创建请求分别验证匿名 401、普通成员 403、系统管理员 503 KDF Gate，且无 Cookie/凭据泄露、无 D1 账号写入。该结果仅是本地隔离环境安全回归，不代表真实账号登录或生产发布已通过。


## 2026-12-26 晚间自动化验收更新

Product Worker #51957023660 对 SHA `7578a07722ac0e936510fdc2e0df2d0e93337cef` 完整成功（46/47 success、0 failure、1 cargo-audit cache-hit skipped）。新增/复验登录限流 D1 Batch cleanup/reservation 故障注入、PBKDF2 候选格式解析、`/setup` 拒绝路径、管理员账号角色/Team 表单和 OriginPolicy 默认例外认证授权边界。所有测试仍是本地隔离环境与合成身份；生产 KDF/真实凭据、远程 D1、生产部署、生产灾备和真实员工 UAT 均未通过或未获授权，内部试用仍不得启动。


## 2026-12-27 文档静态检查自动化

- 新增 `scripts/check-docs.py`，对 15 份核心文档执行本地链接与 Markdown code fence 检查；命令和适用范围已加入 `docs/INDEX.md`。
- Product Worker #51980436988 完整 success；`Validate core Markdown documentation` 对 15 份核心文档、60 个本地链接和 code fence 全部通过。个人/Team/Project 时间统计独立 Python 参考复算由 Product Core #51979925456 通过。
- 文档静态检查通过不等于管理员/员工手册人工操作演练完成；真实认证、生产部署和 UAT 门禁仍未解除。


## 2026-12-27 最新隔离验收基线

Product Worker [#51987697197](https://github.com/yitao2/tasks-manager/actions/runs/51987697197) 对 SHA `7901c13627dcdd2aaa8eb983879b5b1d8630065f` 完整 success；同轮文档检查覆盖 40 份 Markdown 文档、62 个本地链接及全部 code fence。团队/项目生命周期 Chromium 验收已覆盖授权 Team/Project 编辑、团队经理权限边界、Project 创建/编辑/归档/筛选/恢复、跨 Team Scope 隔离、Team 归档级联、Team 恢复指定新经理且不恢复子 Project，以及恢复 Project 不复活历史成员/角色。

此轮仍是本地 Wrangler、隔离 D1 和合成身份。**内部试用状态仍为未启动**：生产 KDF/真实登录、远程 D1 容量与生产数据、生产备份恢复、部署和内部访问授权均未完成。不得创建真实员工账号或邀请员工进入未获批准环境。试用启动必须在所有发布门禁通过后另行取得明确授权。

## 2026-12-27 Product Worker 全量验收通过：多层任务分配与 Scope 生命周期断言（#52067735725）

- Product Worker [#52067735725](https://github.com/yitao2/tasks-manager/actions/runs/52067735725) 对精确 SHA `e06b1d2562e2ea651b1f62813fff38f36d8a6747` 完整 success。Job `check` 的所有实际执行步骤均成功；`Install cargo-audit` 因工具缓存命中 skipped，但 Rust 依赖审计步骤实际执行并成功。
- 通过范围包括核心 Markdown 检查、Rustfmt、正式/隔离 Feature Wasm 构建、Clippy、Worker 原生测试、Rust/npm 依赖审计、Age + Wrangler local D1 备份恢复、Topcoat Worker artifact、SSR/Chromium、Session Cookie 失败清理故障注入、Team/Project 生命周期、账号/权限/统计 D1 专项、fresh D1 migrations 与 migration ledger。
- Chromium 任务生命周期日志明确通过管理员、team-manager、team-supervisor、team-leader 四类角色的任务分配旅程；并通过成员进度、阻塞/解除阻塞、验收退回/重提/通过、完成任务重开、取消任务重开与历史记录检查。
- 成员恢复后的审计断言按实际 Team/Project Scope 限定：只要求本次离队涉及的 Team `910000201` 与 Project `910000203` 授权/审计事件被撤销或记录，同时验证无关 Team `910000101` 的独立有效角色保留。该修复只调整测试快照范围，没有放宽产品权限或审计行为。
- 本轮提交涉及测试脚本与 CI 触发标记，不修改产品运行时代码。证据来自本地 Wrangler、隔离 D1、合成 Session 和 Chromium，不代表人工 UAT、真实认证或生产验收。
- 仍未执行远程/生产 D1、真实 Workers Free KDF 资源测量与算法审批、生产备份介质/Time Travel/远程恢复、部署、公网/内部访问开放或真实员工 UAT；相关门禁继续关闭。

- 内部试用状态仍为未启动：生产 KDF/真实登录、远程 D1、生产灾备、部署和访问授权未通过。不得因自动化成功创建真实员工账号或邀请员工进入未获批准环境。
