# TeamWork 交付提速执行路线（2026-12-28）

> 状态：执行中；P0 主线恢复与 P1 本地/隔离自动化收口已完成，当前阶段为 P2 人工 M5。
> 当前唯一开发分支：`main`。
> 本文优先级高于其他执行台账的历史状态快照；产品范围和业务规则仍由 `PRODUCT-DEVELOPMENT-PLAN.md` 及冻结 Spec 定义。

## 1. 目标与执行原则

本路线将剩余工作拆成可并行工作包和必须串行的发布门禁。目标是减少重复构建、缩短等待链路，并将每次代码、测试、人工验收和授权操作的证据绑定到准确 SHA。不得通过降低安全要求、忽略失败步骤或将自动化测试冒充人工验收来制造交付完成。

- 直接在 `main` 完成 feature-sized 变更；不创建长期功能分支，不提交无关零散改动。
- 任何功能只有在代码、对应测试、专项验收台账同步后才算完成；未测试项显式保留待测状态。
- Product Worker 与 Product Core 在同一轮变更收敛后，对同一 SHA 并行执行。
- Workflow 的失败必须从原始 job logs 定位首个失败命令；修复后重跑。因前置步骤失败而 skipped 的检查不算通过。
- 取消的 run 不算成功或失败；旧 SHA 结果不可替代最新 main 验收。
- KDF 远程实测、生产 D1、正式部署、访问入口、生产灾备和真实员工试用分别需要独立授权；未经授权不执行。

## 2. 当前 main 与最近双轨结果（以本节为准）

- 当前代码验收 SHA：`8edfcc8d12e65ba58fb720c417549e6e7cab593e`；唯一开发分支仍为 `main`。
- Product Worker #848 [Run 52283534331](https://github.com/yitao2/tasks-manager/actions/runs/52283534331) 与 Product Core #640 [Run 52283534326](https://github.com/yitao2/tasks-manager/actions/runs/52283534326) 对同一 SHA 双轨终态 success。Worker 56 个实际步骤成功、0 failure；Core 16 项实际检查成功、0 failure。两条仅各有一个缓存命中 cargo-audit 安装步骤 skipped，Rust 依赖审计主体均实际成功。
- Worker #848 通过 `m5-manual-uat-browser.mjs` Node 语法、默认 UI smoke 流程、Playwright/Chromium、SSR/认证导航、Session Cookie Batch、并发改密 Batch、PBKDF2 Runtime、组织/账号/Bootstrap/限流/RBAC/审计/Analytics/Session/Scope、Age/Wrangler 本地备份恢复和 fresh migrations/ledger。
- `M5_MANUAL_UAT_MODE=1` 是 opt-in 本地桌面入口，不在 CI 启动；验证过的行为包括 localhost 限制、CI 拒绝、TTY/桌面检查、独立 BrowserContext、临时 D1/Session 清理。Worker #848 证明语法与默认自动化路径正常；首次 headed 桌面运行仍待操作者执行。
- B1 本地/隔离自动化已收口；当前正式阶段为 B2 的 22 项人工 M5。CI、Playwright 和 fixture 不可代替实际人工页面/API 操作及记录。
- Remote KDF、生产 D1、生产 DR、部署/入口和真实员工试用仍分别受独立授权门禁约束；`WorkerKdfGate` 必须 fail closed。

## 3. 并行工作包

| 工作包 | 范围 | 并行关系 | 交付条件 |
|---|---|---|---|
| A — 认证/账号非 KDF | Session 查询/撤销、登录限流及账号枚举、账号状态/权限重验、首次/主动改密和管理员重置的失败关闭、D1 Batch 故障回滚、no-store/Cookie/凭据不泄露 | 与 B/C/D 并行；认证同一文件/fixture 由单一工作线维护 | 认证待测台账每项都有测试 SHA、命令/步骤及 Worker/Core 证据 |
| B — 组织/RBAC | 直属层级创建、Team/Project Scope、代理授权到期/撤销/冲突、禁用/启用/终态归档、审计原子性 | 与 A/C/D 并行；迁移与共享 fixture 串行 | 冻结 Spec 的服务端正向/负向规则、SQL 和 Worker HTTP 证据齐全 |
| C — 统计/数据 | 独立参考复算、个人/Team/Project JSON/CSV、一致性、上海时区窗口、阻塞区间、EXPLAIN、20/50/100 本地负载 | 与 A/B/D 并行 | 只补缺口；对已有覆盖不重复压测；Core SQL/容量和 Worker HTTP/UI 语义一致 |
| D — M5/交付资料 | 22 项本地/隔离人工旅程、管理员/员工手册、FAQ/事故 Runbook、备份与恢复演练记录 | 文档审查/准备与 A/B/C 并行；人工操作独立记录 | 每条人工记录含日期、角色、环境、SHA、操作步骤、预期/实际和脱敏证据 |
| KDF — 真实认证关键路径 | Workers Free Remote Dev 资源实测、算法/参数安全评审、生产 verifier/hash/credential issuer、真实认证 E2E | 必须串行，不能与生产凭据启用并行 | CPU、memoryUsageBytesP999、冷/热、并发 1/2/5/10、P95、失败率、CPU/1102 证据完整；安全审查通过后再启用 |
| 发布 — 生产准备 | 远程 D1/迁移、Time Travel/外部加密备份/恢复/RPO/RTO、正式 Worker 部署、访问开放、员工试用 | 分项授权，遵循依赖顺序 | 每个动作有独立授权、变更/回滚记录和验收证据 |

## 4. 严格执行顺序

### P0 — 当前主线恢复（已关闭）

- Product Worker #848 与 Product Core #640 已在同一 SHA `8edfcc8` 终态 success。
- Worker 56 项实际步骤、Core 16 项实际检查全部成功；唯一 skipped 为缓存命中的 cargo-audit 安装步骤，审计主体通过。
- 管理员重置 Chromium、Session Cookie Batch、并发改密 D1 Batch、KDF Runtime、组织/账号/统计/Scope 与 migrations/ledger 均在 Worker #848 实际执行通过。
- 新增人工 M5 browser harness 通过 Node 语法检查和默认 CI 路径验证，CI 不会进入交互模式。

### P1 — A/B/C/D 并行收口（本地/隔离自动化已关闭）

- A 认证/账号非 KDF：Session/Cookie 失败清理、改密 Batch、并发改密单赢家、管理员重置 fail-closed、账号创建/归档/Bootstrap/限流等自动化已由 #848 覆盖。
- B 组织/RBAC：多层直属关系、Team/Project Scope、代理授权、禁用/归档/权限撤销与审计原子性自动化已通过。
- C 统计/数据：Core 统计查询容量、Worker Analytics 时区窗口/导出/Scope 与数据库迁移检查已通过。
- D 交付资料：管理员/员工/运维文档已同步最新验收边界；M5 矩阵增加本地 headed Chromium opt-in 入口和操作记录规则。文档仍为验收草稿，不等于生产手册发布。
- 上述结论只关闭本地/隔离自动化 B1；不关闭 22 项人工 UAT，也不批准真实 KDF 或生产行为。

### P2 — M5 本地/隔离人工验收（当前执行阶段）

1. 在 Ubuntu 桌面进入 `crates/task-worker`，按 M5 矩阵的 3.1 节启动 `M5_MANUAL_UAT_MODE=1 PORT=8787 bash scripts/ui-smoke.sh`。
2. 首次确认 10 个独立 Chromium 身份窗口均能加载预期本地页面；任何启动/导航失败均记录为缺陷，不计通过。
3. 对矩阵内 22 项本地/隔离用例逐项通过产品页面/API 操作，记录日期、角色、环境、精确 SHA、预期/实际、HTTP 状态/错误码和脱敏证据。
4. 认证成功路径仍受 `WorkerKdfGate` 保护；对应真实凭据用例应按矩阵标记 blocked/待授权，不通过合成 Session 伪装真实登录。
5. 3 项真实员工、真实匿名业务样本双人复算和生产灾备仍分别授权阻塞。

### P3 — KDF 与真实认证（串行发布门禁）
1. P0/P1 相关本地 CI 全绿，冻结精确 main SHA。
2. 用户对该 SHA 明确给出一次 Remote Dev benchmark 授权；只允许临时隔离 Worker 资源测量。
3. 验证 CPU、内存 P999、冷/热请求、并发 1/2/5/10、P95、失败率与 1102 事件；缺字段、样本混淆或指标越界即失败关闭。
4. 完成算法/参数安全审查并明确余量后，才实现/启用生产 PasswordVerifier、PasswordHashGenerator、InitialCredentialIssuer。
5. 真实 Worker Runtime 完成 Bootstrap、登录、Session 签发/撤销、首次改密、主动改密、管理员重置及失败原子回滚 E2E。任一未通过，`WorkerKdfGate` 保持 fail closed。

### P4 — 生产与内部试用（逐项授权）
- 远程 D1 容量、migration、数据快照与回滚。
- 生产 Time Travel、外部加密备份、远程恢复和 RPO/RTO。
- 正式 Worker 部署、内部访问入口/域名开放。
- 真实员工试用及真实匿名业务样本双人复算。
以上各项不包含在 KDF benchmark 授权里。

### P5 — 正式交付
- 发布 tag、变更说明、部署/回滚清单。
- 管理员/员工手册与真实环境保持一致。
- Critical/High 缺陷清零；其余遗留项获得明确接受。
- 所有测试、人工 UAT、授权和发布台账关闭或明确登记为批准遗留。

## 5. 并行与停止规则

- A/B/C/D 不是先后阶段，而是可并行工作线；任何一条线被远程授权卡住，不影响其他本地/隔离任务。
- 同一文件、migration、共享 fixture 不进行无协调并发修改；各工作线完成后集中合并。
- 一次功能批次只运行一次同 SHA 的 Worker/Core 全量 CI；发现失败后只针对失败根因修复，不反复触发相同未变更任务。
- 唯一允许暂停的理由：真实外部授权、不可用环境、证据缺失或产品决策冲突。暂停时记录影响和解除条件，其他任务继续。
- 不得在任务台账里用“基本完成”“应该通过”等模糊状态代替通过/失败/待测/授权阻塞。

## 6. 当前立即动作

- [x] 主线恢复：Product Worker #848 / Core #640 在同一 SHA `8edfcc8` 完整通过。
- [x] 本地自动化 B1：认证/账号、组织/RBAC、统计/数据、备份恢复、KDF candidate runtime 和 Migration Ledger 的 Worker/Core 检查全部通过。
- [x] 新增 M5 本地 headed Chromium harness；Worker #848 已验证 Node 语法和默认自动化路径不会进入人工等待。
- [ ] 操作者首次运行 M5 manual harness，确认 10 个角色窗口启动并可导航。
- [ ] 操作者逐项执行 M5 矩阵的 22 项隔离人工验收并留证。
- [ ] 所有本地人工门禁完成后，再分别处理 Remote KDF、生产 D1、生产 DR、部署/入口及真实员工试用；每项都需独立授权。

## 6. 当前立即动作

- [x] 完成主计划、执行队列、阻塞、认证与 M5 台账同步，并更新本路线。
- [x] 已取得 Worker #827 终态并读取原始日志；Step 32 根因是复用已撤销管理员 Session，修复提交 `3b6bd1c`。
- [ ] 对修复后的准确 main SHA 执行 Product Worker + Product Core 并行完整验收。
- [ ] CI 收敛后启动 A/B/C/D 的缺口盘点与并行收口。
- [ ] 等本地 CI 全绿后，再由用户对准确 SHA 单独授权 KDF Remote Dev；本阶段不执行远程生产操作。
