# TeamWork 交付提速执行路线（2026-12-28）

> 状态：执行中；当前阶段 P0 主线验收恢复。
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

## 2. 当前 main 与最近双轨失败（以本节为准）

- 当前 main HEAD：`c52318b3d84eb9487febd109356316fca217a1aa`。当前 HEAD 已包含：交付路线与专项台账同步（`c3ffb7c`）、KDF Web Crypto/CSPRNG 异常注入与 KDF/交付文档更新（`348ea55`、`9be70df`）、管理员浏览器 Session 夹具修复（`3b6bd1c`）、KDF 代码 Rustfmt 修复（`c52318b`）。
- 上一轮完整双轨通过仍是 Core #621 [Run 52249575799](https://github.com/yitao2/tasks-manager/actions/runs/52249575799) + Worker #826 [Run 52249575794](https://github.com/yitao2/tasks-manager/actions/runs/52249575794)，SHA `d21daac2159562fef3adf7f0a5ef9c075530c542`；Core 17/17、Worker 56 实际步骤 success，1 个 cargo-audit install cache-hit skipped。
- Worker #827 [Run 52252466213](https://github.com/yitao2/tasks-manager/actions/runs/52252466213) 在旧 SHA `f14e8d6` 的 Step 32 失败。原始日志定位到 `auth-navigation-smoke.mjs:206`：管理员重置浏览器页导航超时。根因是 `ui-smoke.sh` 先登出了 `smoke-admin.token`，后续又复用该 Token；已在 `3b6bd1c` 改为独立 `browser_admin_token`。
- Product Core #622 [Run 52253661646](https://github.com/yitao2/tasks-manager/actions/runs/52253661646) 针对 `241bf8b` 仍在执行统计容量基准；其结果不能代表 `c52318b`。若最终 success，也只作为该 SHA 的 Core 历史证据。
- Product Worker #828 [Run 52253661613](https://github.com/yitao2/tasks-manager/actions/runs/52253661613) 针对 SHA `241bf8b` 在 Step 5 `Check formatting` failure，后续步骤 6–53 全部 skipped。原始 Rustfmt diff 指向 `auth_kdf_pbkdf2_candidate.rs` 一处链式调用，以及 `kdf_test_api.rs` 的 import 顺序、两处 async 调用换行和两处 `Reflect::set` 参数换行；均属格式差异，不是语义测试失败。
- 修复提交 `c52318b3d84eb9487febd109356316fca217a1aa` 已按 CI 精确 diff 格式化上述两文件。下一步对同步文档/trigger marker 后的准确 SHA 并行重跑 Core/Worker；Worker 必须实际跑过全部后续 49 项。
- 本轮待重验重点：KDF `getRandomValues/importKey/deriveBits` 故障注入、管理员重置 fail-closed Chromium、Session Cookie Batch、改密 Batch 原子回滚、KDF 候选 Worker Runtime、组织/账号/统计 SQL 与 migrations/ledger。
- M5 22 项隔离人工旅程仍未开始；3 项真实员工/真实匿名业务样本/生产灾备分别授权。自动化通过不等于人工验收。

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

### P0 — 当前主线恢复
1. 先取得 Worker #827 终态和原始日志；若失败，定位第一个真实失败命令，修复测试或产品代码。
2. 将本路线与执行、阻塞、认证、M5 台账同步到 main，并一起更新 Core/Worker 两个触发标记。
3. 在最终 SHA 上并行执行 Product Core 和 Product Worker。Worker 必须完整跑完 SSR/Chromium、Session Cookie Batch、Password Change Batch、KDF candidate Runtime、组织生命周期、认证/账号/统计 D1 和 fresh migrations/ledger。
4. 两轨均为终态 success，且没有未解释的 skipped 检查，P0 才关闭。

### P1 — A/B/C/D 并行收口
1. A/B/C 各自盘点专项验收文档里的真实未关闭项，仅补缺口，不重复已通过的测试。
2. 每条工作线完成代码、测试与专项台账更新后，集中形成 feature-sized commit。
3. D 同步校验管理员指南、员工快速上手、FAQ/Runbook、备份恢复边界和 M5 证据记录模板。
4. 有共享源文件、migration 或 fixture 的事项先明确写入所有权，避免并发冲突。

### P2 — M5 本地/隔离人工验收
1. 对矩阵中 22 项可本地/隔离执行的旅程逐项实际操作。
2. 角色覆盖 system_admin、team_manager、team_supervisor、team_leader、member、project_leader/member。
3. 人工验收必须由操作者实际通过产品页面/API 操作并记录；CI、Chromium automation、SQL fixture 均不计人工通过。
4. 无法由当前执行主体访问隔离 UI 的用例保持“待执行”，不得伪造签字或结果。
5. 3 项真实员工、真实匿名业务样本、生产灾备仍标记授权阻塞。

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

- [x] 完成主计划、执行队列、阻塞、认证与 M5 台账同步，并更新本路线。
- [x] 已取得 Worker #827 终态并读取原始日志；Step 32 根因是复用已撤销管理员 Session，修复提交 `3b6bd1c`。
- [ ] 对修复后的准确 main SHA 执行 Product Worker + Product Core 并行完整验收。
- [ ] CI 收敛后启动 A/B/C/D 的缺口盘点与并行收口。
- [ ] 等本地 CI 全绿后，再由用户对准确 SHA 单独授权 KDF Remote Dev；本阶段不执行远程生产操作。
