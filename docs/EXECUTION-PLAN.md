# TeamWork 持续执行计划

## 2026-12-28 最新执行基线（当前权威路线）

Product Worker #848 [Run 52283534331](https://github.com/yitao2/tasks-manager/actions/runs/52283534331) 与 Product Core #640 [Run 52283534326](https://github.com/yitao2/tasks-manager/actions/runs/52283534326) 对 SHA `8edfcc8d12e65ba58fb720c417549e6e7cab593e` 双轨完整成功：Worker 56 个实际步骤、Core 16 项实际检查均 0 failure；每条仅一个缓存命中的 cargo-audit 安装步骤 skipped，审计主体均通过。Worker 同时验证了 opt-in 本地 headed Chromium helper 的 Node 语法和默认自动化流程不受影响。人工桌面运行命令与退出清理说明见 [M5 隔离验收矩阵](M5-ISOLATED-UAT-MATRIX.md)。当前进入 B2：22 项本地/隔离人工 M5 仍待操作者逐项执行。2026-12-29 已完成 B 部分认证源码静态审查，未发现需立即修复的授权/事务缺陷；Remote KDF 资源测量、算法批准和真实认证成功路径仍需单独授权/验收，`WorkerKdfGate` 保持 fail closed。真实员工、生产 D1/DR、正式部署/入口继续分别授权。

## 2026-12-28 最新已验收基线（当前代码自动化主线已关闭）

- Product Worker #848 [Run 52283534331](https://github.com/yitao2/tasks-manager/actions/runs/52283534331) 与 Product Core #640 [Run 52283534326](https://github.com/yitao2/tasks-manager/actions/runs/52283534326) 对 SHA `8edfcc8d12e65ba58fb720c417549e6e7cab593e` 完整终态 success。Worker 56 个实际步骤成功、0 failure；Core 16 项实际检查成功、0 failure。每条仅 cargo-audit 安装因缓存命中 skipped，审计主体实际通过。
- Worker #848 已验证本地 M5 headed Chromium helper 的语法及默认自动化路径；它不会在 CI 中开启交互式人工模式。并发改密 D1 HTTP 200/409、单次 auth_version 更新/审计和旧 Session 撤销已在 #847（SHA `28727c0`）通过。
- B1 本地/隔离自动化已关闭。当前主线转入 B2：本地 M5 browser harness 首次桌面启动和 22 项人工旅程待操作者执行。真实员工、真实匿名业务样本双人复算、生产灾备仍单独授权。
- Remote KDF、真实密码成功登录/Session/初始凭据、生产 D1、DR、部署/访问入口未获授权；`WorkerKdfGate` 保持 fail closed。

## 2026-12-28 执行恢复队列（最新，按此顺序持续推进）

### 当前基线与真实失败

- 当前 `main` 基线：`566d7a373d0f252068b00303e78935c4d5d36873`；唯一分支为 `main`，开放 PR 为 0。
- Product Worker #822 [Run 52246034824](https://github.com/yitao2/tasks-manager/actions/runs/52246034824) 已终态 failure。前置 Rustfmt、Wasm、Clippy、原生 Worker 测试、Rust/npm audit、KDF harness、Age/Wrangler 本地 D1 备份恢复均通过；第 32 步 Topcoat SSR/Chromium 的 `auth-navigation-smoke.mjs` 超时，后续步骤 skipped。
- #822 原始日志定位到 `navigateAndSettle()` 第 67 行：pending 用户访问 `/my-tasks` 后 10 秒内未跳转至 `/change-password`。检查 `ui-smoke.sh` 后发现导航 pending Session 与 `smoke-browser-member` Session 均由 `tokenFor(0x47)` 生成，Token 和 token_hash 完全相同；这是隔离数据夹具冲突，不能作为产品路由失败结论。
- Product Worker #823 [Run 52247463772](https://github.com/yitao2/tasks-manager/actions/runs/52247463772) 当前记录为 `in_progress`，运行 SHA `566d7a373d0f252068b00303e78935c4d5d36873`；它尚不能关闭 #822 的失败。后续修复提交需用新的准确 SHA 复验。
- Product Core #619 [Run 52245910791](https://github.com/yitao2/tasks-manager/actions/runs/52245910791) success，但只覆盖旧 SHA `1856b8da89a01d65906b6da5dd5cd65baf9a7638`，不能替代最新主线 Core 验收。
- Remote KDF #126 [Run 52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 在 Wrangler Remote Dev 启动前失败，没有任何 Cloudflare KDF 请求或资源样本；旧 SHA 授权失效。`WorkerKdfGate` 继续 fail closed。
- M5 人工矩阵为 25 项，其中 22 项可在本地/隔离环境执行、3 项依赖真实员工/匿名业务样本/生产灾备授权；当前没有人工 UAT 完成记录。

### 执行批次

| 顺序 | 工作包 | 执行方式 | 完成判据 |
|---|---|---|---|
| 0 | 修复 Session fixture 冲突：导航 pending Token 改为唯一字节标识，并增加与 browser member Token 的唯一性断言 | 单点修复；不改产品鉴权逻辑 | 本地静态检查 + 最新 Worker 中浏览器导航 smoke 成功 |
| 1A | 认证非 KDF 缺口：Session 生命周期、限流/枚举、账号状态/权限重验、失败关闭 UX、改密/重置 D1 Batch | 与 1B/1C/1D 并行 | 对应 backlog 中每个待测项有精确 SHA 与测试结果 |
| 1B | 组织与 RBAC：逐级账号创建、Scope 边界、代理授权、禁用/归档恢复、审计回滚 | 与 1A/1C/1D 并行 | Spec 对应的自动化缺口关闭；M5 人工结果单独记录 |
| 1C | 统计与数据正确性：独立复算、JSON/CSV 一致性、上海日期边界、EXPLAIN、容量基准 | 与 1A/1B/1D 并行 | 只补缺口，不重复已通过基线；Core/Worker 使用相同数据语义 |
| 1D | 22 项本地/隔离 M5 演练与交付文档校准 | 与自动化工作线并行 | 每项有执行人、环境、步骤、预期/实际结果、证据和复测记录 |
| 2 | Product Worker + Product Core 集成验收 | 批次 1 收敛后同一 SHA 并行 | 两轨道均 success，所有 skipped/failed 都解释清楚 |
| 3 | Remote KDF 资源测量与算法批准 | 串行；需要当前 SHA 的单次明确授权 | 数据完整、资源限制内有余量、安全评审批准 |
| 4 | 生产 KDF 接入与真实认证 E2E | 串行 | 登录、Session、首次/主动改密、重置与回滚全部通过 |
| 5 | 远程 D1、生产备份恢复、部署、访问开放、员工试用 | 每类动作分别授权 | 生产发布检查清单和内部试用退出条件全部满足 |

### B0 第二轮纠偏（2026-12-28）

- Core #620 [Run 52248071662](https://github.com/yitao2/tasks-manager/actions/runs/52248071662)：精确 SHA `e2192edfdaa9ee63d2353d0ce686611996b1573d`，17/17 success。
- Worker #824 [Run 52248071688](https://github.com/yitao2/tasks-manager/actions/runs/52248071688)：同 SHA，Step 32 `ui-smoke.sh` failure。原始日志明确为 `auth-navigation-smoke.mjs:169`，`body.auth_version` 实际 undefined、测试预期 null；pending 导航已越过此前超时位置。
- 修复提交 `b772edf019a45da6ea61d0bd9b9a93e3bfd38bc3` 将断言改为 `Object.hasOwn(body, "auth_version") === false`，保持接口不泄露内部认证版本。当前待新 SHA 的完整 Worker/Core 复验。
- Worker #823（SHA `566d7a373d0f252068b00303e78935c4d5d36873`）已被后续主线触发取消，不计为失败或成功。
- 因 Worker #824 Step 32 失败，Session Cookie Batch、Password Change Batch、KDF candidate Runtime、组织生命周期、D1 查询回归和 migrations/ledger 均未执行；不能提前关闭相关待测项。

### 并发安排与提交纪律

- 1A/1B/1C/1D 互不依赖的审查、测试和文档工作必须并发；修改同一文件、同一迁移或共享 fixture 时先划分文件所有权，避免并发冲突。
- 每轮把相关功能、测试、文档和 CI marker 合并成一个 feature-sized commit，直接提交 `main`；再并行跑 Core/Worker。避免一次一个小文档提交触发重复 CI。
- 自动化通过不代表人工通过；本地模拟不代表 Cloudflare Remote Dev；Remote Dev 不代表生产部署；不得跨层级引用验收结论。
- 失败项第一时间追踪原始日志和失败 job；找到根因后修复、重跑、更新此队列和专项 backlog。不得把失败 run 留在历史备注里而不关闭。
- 真实授权阻塞只暂停依赖该授权的子任务，不暂停 1A–1D 的本地工作。


## 2026-12-28 当前主线增量校准

- Product Worker #809 [Run 52226599245](https://github.com/yitao2/tasks-manager/actions/runs/52226599245) 对 SHA `dfa3ca79f0f1bd0619c7ee8562617d46035ce6b6` 完整 success（54 success、1 个缓存命中 skipped、0 failure）；Rust audit 步骤实际执行并通过。
- #809 的隔离 KDF Runtime smoke 已真实启动本地 Wrangler Worker，覆盖随机 salt、固定版本化哈希、正确/错误密码、未知账号 dummy KDF、损坏哈希拒绝和初始凭据 round-trip。认证待测台账已更新本地候选通过项；这不代表生产适配器启用或算法获批。
- Product Core #613 [Run 52228923512](https://github.com/yitao2/tasks-manager/actions/runs/52228923512) 已完整 success：Workspace tests、Clippy、依赖审计、任务 D1 事务、统计容量基准、Identity/Session Schema、组织/RBAC/Audit migrations 均通过；1 个 cargo-audit 安装步骤缓存命中 skipped。
- Product Worker #812 [Run 52229898676](https://github.com/yitao2/tasks-manager/actions/runs/52229898676) 对 SHA `f7c5b17228f0eaa310682545f620f8cda60262a8` 完整 success：54 个实际检查步骤成功、1 个 cargo-audit 安装步骤命中缓存 skipped、0 failure；最新文档校准已被完整 Worker 轨道复验。
- Product Core #615 [Run 52237268984](https://github.com/yitao2/tasks-manager/actions/runs/52237268984) 与 Product Worker #814 [Run 52237275530](https://github.com/yitao2/tasks-manager/actions/runs/52237275530) 均完整 success；#814 对 SHA `f1ed0d82e427f4b2f6e94431f5f42529ea9d580a` 完成 54 个实际检查步骤，1 个缓存命中 skipped，0 failure。
- Product Core #616 [Run 52239263000](https://github.com/yitao2/tasks-manager/actions/runs/52239263000) 完整 success，改密服务 UTF-8 字节边界与非法请求前置拒绝测试通过。
- Product Worker #816 [Run 52239269792](https://github.com/yitao2/tasks-manager/actions/runs/52239269792) 前置 Worker checks、SSR/Chromium、Session Cookie 故障注入均通过；第 34 步改密 D1 smoke 因静态守卫误报提前退出，未启动 Wrangler、未执行数据库故障注入，后续步骤 skipped。守卫原来要求 `db.batch` 连写，生产代码为换行 `.batch(vec![update, audit, revoke_sessions])`；已修正至真实表达式，提交 `e7b26b2bf8c3d11ec3f573bdb8a6198218e5d23d`，必须重跑。
- `ui-smoke.sh` 的 8 个 HTTP 改密字节边界场景已修复拼接残留，提交 `225407c6840ef226cc639a499fe6b7923264abc3`，尚待 Worker CI。
- `main` 是唯一分支，无开放 PR。Remote KDF #126 失败于 Remote Dev 启动之前，没有云端性能数据；旧授权不能复用。真实认证成功路径继续受 `WorkerKdfGate` 保护。
- M5 矩阵共 25 项：22 项可本地/隔离人工执行，3 项真实员工、真实业务样本和生产灾备用例授权阻塞。CI 和静态审查均不能替代人工 UAT。

### 当前执行队列

1. 空密码 dummy-KDF 已由 Core #615 / Worker #814 验收；改密服务 UTF-8 字节边界已由 Core #616 验收。
2. 重新执行 Worker 改密 D1 Batch smoke。#816 第 34 步是测试脚本静态 guard 误报（源码调用的 `.batch(...)` 分行），修复提交 `e7b26b2bf8c3d11ec3f573bdb8a6198218e5d23d`，但尚无真实 Wrangler 故障注入通过证据。
3. 同一轮执行 `ui-smoke.sh` 的 8 个改密 HTTP UTF-8 字节边界场景；脚本提交 `225407c6840ef226cc639a499fe6b7923264abc3` 待 CI 验证。
4. M5 本地人工旅程继续准备；不将 CI 成功代替人工演练。


---

## 2026-12-28 TeamWork KDF Workflow 跟进与当前门禁

- **失败 Run 已查明并跟进：** Remote KDF #126 [Run 52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) checkout SHA `143549856d273cb7c097f2dcee984f20d3fd6773`。`build-and-test`、remote benchmark 的授权/Secret/config 校验、Rust toolchain、worker-build 和 isolated benchmark Worker build 均通过；唯一失败步骤为 `Run one-time remote development benchmark`。原始日志为 `here-document ... wanted NODE` / `syntax error: unexpected end of file`。根因是 inline Bash Node heredoc 结束标记多缩进两个空格，Bash 无法识别关闭标记。失败发生在 Wrangler Remote Dev 启动前：没有 Cloudflare KDF 请求、没有 Analytics 数据，`deploy-phase0` skipped。
- **已完成修复：** 把 Worker 名称改写与远程调用矩阵拆到独立 `.mjs/.sh`；临时 Worker 名称和 Analytics 查询统一使用 `GITHUB_RUN_ID + GITHUB_RUN_ATTEMPT + algorithm`，隔离同一 workflow rerun。Analytics 校验严格拒绝字符串、布尔值、负值、非整数计数、非有限数和非法 Worker 名称。本地 stub 覆盖 1,082 次成功合成请求、HTTP 503 fail-closed，以及成功/失败后的 Wrangler 进程组清理。
- **Product Worker #807：** [Run 52223523144](https://github.com/yitao2/tasks-manager/actions/runs/52223523144) 对 KDF/benchmark 代码 SHA `c0246dd796c698832005d0bffdb5c3da28eb31e2` 完整 success：54 步成功、1 个 `Install cargo-audit` 因工具缓存命中 skipped、0 failure；Rust audit 步骤实际执行并通过。
- **Auth Benchmark POC #228：** [Run 52223523091](https://github.com/yitao2/tasks-manager/actions/runs/52223523091) 同一 SHA 完整 success（18/18），包括 Wasm build/Clippy、依赖审计、PBKDF2 Web Crypto reference vector 和本地 Worker Runtime smoke。
- **最新产品 Worker 基线复核：** Product Worker #808 [Run 52224833554](https://github.com/yitao2/tasks-manager/actions/runs/52224833554) 对文档归档 SHA `a5bafa73a205d9ffbc72d3af1e702f18c6a6bcb9` 完整 success：54 步成功、1 个缓存命中的 `Install cargo-audit` skipped、0 failure。当前 `main` 为 `bb6d2b1598b2f925a0088bd4177837ad6562ad8a`，仅新增认证 backlog / Runbook / KDF 计划 / M5 矩阵状态校准；本次提交会通过 Worker trigger marker 对这些文档再验收。
- **真正未关闭的 KDF 卡点：** 至今没有一次 Cloudflare Remote Dev 成功执行，因此没有 Workers Free CPU、内存 P999、并发、错误率数据，也未验证 Token 的实际 Cloudflare API 权限。Run #126 的单次授权只覆盖旧 SHA `143549856...`，不可复用。新的远程测试必须对本次最终准确 `main` SHA 重新取得单次明确授权。
- **安全边界：** `WorkerKdfGate` 继续 fail closed；真实登录、Session 成功签发、初始凭据、改密和重置不得放行。远程 KDF 测试不运行 D1 migration、Phase 0/生产部署、routes、workers.dev 或公网入口开放。

- Product Worker #807 [Run 52223523144](https://github.com/yitao2/tasks-manager/actions/runs/52223523144) 对 SHA `c0246dd796c698832005d0bffdb5c3da28eb31e2` 完整 success：54 个步骤成功、1 个 `Install cargo-audit` 因工具缓存命中跳过、0 failure；Rust 依赖审计步骤实际执行并通过。
- Auth Benchmark POC #228 [Run 52223523091](https://github.com/yitao2/tasks-manager/actions/runs/52223523091) 对同一 SHA 完整 success（18/18）。
- 两个失败 run 均已跟进修复：Product Worker #805 [52221366974](https://github.com/yitao2/tasks-manager/actions/runs/52221366974) 的 4 条缺失字段诊断断言与 #806 [52222052854](https://github.com/yitao2/tasks-manager/actions/runs/52222052854) 的 2 条旧 Worker-name fixtures 已修正；#807 在精确新 SHA 完整通过。
- 本轮本地验收包括 15 项 Analytics validator tests、Worker-name Run Attempt 隔离测试、Bash 语法、1,082 请求 stub、HTTP 503 fail-closed、Wrangler 进程组清理、正式/隔离 Wasm、Clippy、Worker Runtime smoke 和默认路由 404。它们不等于 Cloudflare 远程性能测量。
- main 当前产品代码/CI 验收 SHA 为 `c0246dd796c698832005d0bffdb5c3da28eb31e2`；之后的 `3d20b3c` 为文档校准提交。下一轮 Worker CI 用于复核当前文档基线。
- Remote KDF Run #126 [52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 在 Bash parse 阶段失败，未启动 Wrangler Remote Dev；没有 Cloudflare KDF 请求或 CPU/内存/并发 Analytics 数据。新 SHA 仍需单次用户授权。
- `WorkerKdfGate` 继续 fail closed。真实密码登录、Session 成功签发、初始凭据、改密和重置仍未放行；远程 D1、生产部署/入口、灾备与真实员工 UAT 继续各自独立授权。


## 2026-12-28 KDF 远程基准代码基线（5319d86e9461；后续回归见后续增量）

- Remote KDF Run #126（[52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173)）已终态失败：本地 build-and-test 与 benchmark Worker 构建成功，但远程脚本在 Bash 解析阶段失败；Wrangler Remote Dev 未启动，没有 Cloudflare KDF 请求或 Analytics 数据，deploy-phase0 已 skipped。
- 在 #126 之后，main 已将 Worker 名称替换逻辑提取为独立 Node 模块、将远程调用矩阵提取为 Bash 脚本，并增加 stub npx/curl 的 1,082 请求本地模拟，以及独立 Cloudflare Analytics 指标校验器和负向单测。以上模拟不连接 Cloudflare，不能作为远程性能证据。
- KDF/benchmark 代码验收 SHA 为 `5319d86e9461dee8a900e37abad05a8413bc65d6`；main 后续仅有文档校准提交。
- Run #126 的 `confirm_remote_test=true` 仅对应旧 checkout SHA `143549856d273cb7c097f2dcee984f20d3fd6773`，不得复用。KDF/benchmark 代码 SHA `5319d86e9461dee8a900e37abad05a8413bc65d6` 的 Product Worker #802（54/54）和 Auth Benchmark POC #224（18/18）现已完整成功；新 main SHA 仍需用户单次授权后才能启动 Remote Dev。
- `WorkerKdfGate` 继续 fail closed；Workers Free CPU、并发、内存 P999 和 Cloudflare Token 实际权限均尚无远程测量证据。真实登录、改密、密码重置和初始凭据签发不得放行。



## 2026-12-28 KDF Analytics 严格类型与 Remote Dev 失败清理回归（已由 #807 / #228 通过）

- **代码提交：** `0fd662a76c5f941aaf94773d325e060bee784401`。Analytics 校验器现在拒绝数字字符串、布尔值、负值、非整数计数、非有限数、非数组 GraphQL errors，并要求固定算法与 Run ID Worker 命名后缀一致。
- **新增失败路径测试：** `test-validate-cloudflare-analytics.mjs` 扩展类型与命名负向用例；`test-remote-kdf-benchmark.sh` 增加 HTTP 503 stub 注入，验证 fail-closed 并确认成功/失败时本地 Wrangler 进程组都被回收。stub 全程不连接 Cloudflare。
- **旧基线边界：** Product Worker #802（54 个成功步骤、1 个 cargo-audit 安装步骤 skipped、0 failure）与 Auth Benchmark POC #224（18/18）只验收代码 SHA `5319d86e9461dee8a900e37abad05a8413bc65d6`，不覆盖本次 `0fd662a` 的新改动。
- **本次验收：** Auth Benchmark POC #225 已由该代码提交触发；Product Worker 会由本次同步文档与 CI trigger marker 的下一次提交触发。两者均须在各自精确 checkout SHA 上成功后才能关闭待测项。
- **授权边界：** 仅本地校验和 stub 进程清理测试。没有运行 Wrangler Remote Dev、没有 Cloudflare 请求或 Analytics；生产 `WorkerKdfGate` 继续 fail closed。后续远程测试必须对最终准确 main SHA 重新取得单次授权。


## 2026-12-28 KDF Analytics / Run Attempt 隔离回归（已由 #807 / #228 通过）

- **代码提交：** `697cdfe5de16edd4624e425e89043f94403e2c31`。修复缺失数值字段的独立错误诊断；临时 Worker 名称现在包含 GitHub `GITHUB_RUN_ID` 与 `GITHUB_RUN_ATTEMPT`，Analytics 使用相同完整名称过滤，避免同一 workflow rerun 混合前次样本。
- **失败清理 harness：** stub 进程 PID 改用 Bash `BASHPID` 记录；成功及 HTTP 503 失败路径均断言本地 Wrangler 进程已回收。此前 Linux `setsid` 最小实验验证了会话 leader 进程组按负 PGID 终止并 wait 的行为；仓库测试仍须 CI 验证。
- **上轮失败：** Product Worker #805 [#52221366974](https://github.com/yitao2/tasks-manager/actions/runs/52221366974) 在 SHA `376e1c268dcbfbc46f9b9e20736c25446fb75e61` 的 Analytics validator 15 项中 11 通过、4 失败；失败仅为 4 条“缺失字段”测试的错误文案断言未同步新校验器，新增 12 条严格类型断言全部通过。该次运行不记为通过。
- **Auth Benchmark 历史状态校正：** #225 后已终态完成；#226 被新提交取消；#227 后对 `697cdfe` success（18/18）；最终由 Auth Benchmark POC #228 对 SHA `c0246dd` success（18/18）。这些旧 Run 不能替代当前 KDF Remote Dev 的实际 CPU/内存测量。
- **下一步验收：** 本次文档同步同时更新 Product Worker trigger marker，令 Product Worker 在新 main SHA 上重跑完整文档、Rust/Wasm、Analytics validator、Bash stub、D1/Chromium 等检查。新旧 run 只按各自 `head_sha` 归档。
- **远程门禁：** Run #126 之前后都未完成任何 Cloudflare KDF 远程性能测量；本次提交没有触发 Remote Dev。最终主线本地 CI 全绿后，仍须对准确最新 SHA 取得新的单次授权。`WorkerKdfGate` 保持 fail closed。

## 2026-12-28 CI 并行验收增量

- Product Worker #796 [#52216718619](https://github.com/yitao2/tasks-manager/actions/runs/52216718619) 对 SHA `784893ab80dce6e7226ca9de3fbecde4e0c2f0eb` 完整 success，`check` Job 51/51 成功；该版本先于后续 Node helper 检查步骤。
- Product Core #611 [#52217550898](https://github.com/yitao2/tasks-manager/actions/runs/52217550898) 对 SHA `42510878a81811aac8c7525dbd4ea6cf783ecb19` 完整 success，`rust` Job 16/16 成功。
- Product Worker #800 [#52218391106](https://github.com/yitao2/tasks-manager/actions/runs/52218391106) 后被新的 Product Worker 并发组运行取消（`cancelled`），不得作为通过证据；后续 #802 才重新验收相关变更。

## 2026-12-28 早期并行推进记录（Run #126 后续脚本修复前）

- **Remote KDF Run #126：** [#52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 的本地构建和 benchmark Worker 构建均成功；`Run one-time remote development benchmark` 在 Bash 解析阶段因 heredoc 终止符缩进和 JS 模板字符串转义错误失败。Wrangler Remote Dev 未启动，没有远程 KDF 请求/Analytics；`deploy-phase0` skipped。
- **脚本修复（后续已完成 CI 验收）：** commit `46ce02f115ab1c2fea509612a0e7781ff6ffc173` 将名称重写代码抽到 `poc/auth-benchmark/scripts/apply-benchmark-worker-name.mjs`，最初增加 3 个 Node 单测；后续 Run Attempt 隔离和 stub/Analytics 严格校验由 Product Worker #807（54 success、1 cached install skipped、0 failure）与 Auth Benchmark POC #228（18/18）对 SHA `c0246dd` 验收通过。
- **Product Core #611：** [#52217550898](https://github.com/yitao2/tasks-manager/actions/runs/52217550898) 对 SHA `42510878a81811aac8c7525dbd4ea6cf783ecb19` success；新增严格 UTC `Z` 与 `YYYY-MM-DD` 日期格式负向测试已包含在 Python test discovery 中。
- **产品 Worker #796：** [#52216718619](https://github.com/yitao2/tasks-manager/actions/runs/52216718619) 已完整 success（51/51）；不含后续 Node helper、Bash harness 与 Analytics validator 变更。

## 2026-12-28 早期自动化验收基线（历史记录）

- **Product Core：** 最新 [#52134545218](https://github.com/yitao2/tasks-manager/actions/runs/52134545218) 对产品代码 SHA `ab692c1131aa38d990eb7018755a459465b8bff4` 完整 success：workspace tests/Clippy、统计独立参考复算和容量基准通过。
- **Product Worker：** 最新 [#52134545226](https://github.com/yitao2/tasks-manager/actions/runs/52134545226) 对同一 SHA 完整 success：Rustfmt、正式/隔离 Wasm、Clippy、原生 Worker tests、依赖审计、Age/Wrangler local D1 备份恢复、Topcoat artifact、SSR/Chromium、账号生命周期完整快照、Project Leader 归档后恢复 404、Team/Project 代理权限失效边界、migration 0029 审计触发器回滚/去重、代理列表有效状态查询、fresh migrations/ledger 均通过。两条轨道均为本地/隔离自动化，不等同人工 UAT 或生产验收。
- **多层任务分配：** Chromium 已验证管理员、team-manager、team-supervisor、team-leader 四类角色分配任务；成员进度/阻塞/验收/重开、任务通知、成员 Scope 生命周期和无关 Team 独立角色保留断言通过。
- **执行边界：** 两条验收均使用本地 Wrangler、隔离 D1、合成 Session 和测试数据；不等同人工 UAT 或生产验收。生产 KDF/真实凭据登录、远程 D1/容量、生产灾备、部署/访问开放、真实员工试用仍受独立授权门禁约束。

## 2026-12-28 并行审查批次（静态审查结果已记录，人工门禁保持开放）

- **M5 文档/矩阵审查：** 已核对 M5 隔离验收矩阵与管理员/员工/事故文档的职责边界；矩阵共 25 项，其中 22 项可在本地/隔离环境人工执行，另 3 项真实员工、真实业务样本和生产灾备用例受授权门禁阻塞。每项均保留独立执行记录字段。静态核对不等于隔离环境人工点击，不得把这些项目标记为 UAT 通过；逐角色人工演练仍待执行。
- **代理与角色授权边界审查：** 静态交叉核对 delegation_management.rs、delegation.rs、delegation_repository.rs、authorization_repository.rs、role_repository.rs、migration 0005/0007/0029、授权查询 SQL 与现有 Core/Worker 回归。创建时要求委派人本人、同 Scope 直接权限和委派权限；D1 复核账号/双方成员资格；有效权限解析重新验证时间窗、双方账号/成员资格及委派人当前直接权限；撤销限定委派人或 system_admin；角色写入再次校验逐级直属关系与 Scope。未发现需要立即修改代码的遗漏边界；既有自动化证据不替代人工 UAT。
- **统计匿名样本协议审查：** 已对照 ANALYTICS-REAL-DATA-RECALCULATION.md 与 validate_analytics_sample.py，核对严格 CSV 列、伪名、UTC 时间、Scope/成员关系及 task/event/update/collaborator/notification/audit 引用校验；已有 9 项验证器单测由 Product Core #51981103018 通过。未发现足以支持修改校验器规则的协议冲突；真实匿名样本仍须公司批准并由第二复核人独立复算。
- **KDF 候选本地正确性：** Product Worker #52211357713 对 SHA b4d82c3cb2b967d6f30bff07b0491a2d676d7cf3 通过非默认 feature Wasm build、本地 Runtime smoke 与默认路由 404 检查；远程测量另由 Run #52215952173 继续，二者证据不可混为一谈。
- **当前远程 Run：** [#52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 使用 SHA 143549856d273cb7c097f2dcee984f20d3fd6773。最近检查仍在 build-and-test，尚未启动 Remote Dev；Run #52214020335 的失败根因为远程 Job 漏装 rustfmt，已在该 SHA 修复。

## 2026-12-28 KDF Remote Dev 调用面审查

- 已静态核对 `poc/auth-benchmark/src/runtime.rs`、`src/lib.rs`、`wrangler.toml`、`Cargo.toml`、`package.json` 与 `teamwork-poc.yml` 远程 job：Worker 仅按固定 URL path 选取 Argon2id/PBKDF2/scrypt 函数，参数/密码/salt 为源码固定值，不读取 body/query，不访问 D1/KV/R2/DO，不发起普通外部 fetch；当前实际远程工作流仅对 Argon2id 和 PBKDF2-WebCrypto 发 GET。
- 明确发现旧版 KDF-BENCHMARK-PLAN 中 `BENCH_TOKEN` 请求校验要求与当前实现不符：Worker route 未读取或验证此变量。当前流程的运行边界是 Cloudflare API Token 认证 Wrangler Remote Dev 会话、Runner 内 `127.0.0.1` 本地代理、`workers_dev=false`、`preview_urls=false`、无 bindings、无 URL 分享；这不是 Worker 层请求认证。已同步修正文档，明确该实现禁止复用到公开 URL/共享 Preview/持久化部署；若未来出现这类需求，先实现独立请求级认证并测试。
- Cloudflare 官方文档确认 `wrangler dev --remote` 会把 Worker 代码上传并在 Cloudflare 临时远程开发环境执行，且远程模式中的 bindings 会连接远端资源；本审查因此不将其描述为本地模拟。当前无 binding 配置并不代表禁止 Worker 代码通过普通网络 API 发起外连，因此继续保持无外部 fetch 的源代码约束。

## 2026-12-28 Session Cookie 失败清理子项复验

- `crates/task-worker/scripts/session-cookie-failure-smoke.sh` 已复核：只在非默认 `poc-session-tests` feature 下启动 local Wrangler Worker，直接调用生产 `start_and_persist_session()`；分别通过 local D1 trigger 注入 Session INSERT 和 `session.created` audit INSERT 失败。两种情况断言 HTTP 503、无 Session 行、无 Session 创建审计行、Set-Cookie 不含未持久化 Token。
- Product Worker #52032040106 已关闭该故障注入子项；Product Worker [#52211357713](https://github.com/yitao2/tasks-manager/actions/runs/52211357713) 在 SHA `b4d82c3cb2b967d6f30bff07b0491a2d676d7cf3` 再次通过该步骤，默认 Worker 的 feature 测试路由仍由 SSR smoke 检查为 404。
- **关闭范围严格限定为失败签发后的 Cookie 清理与 D1 原子回滚。** 正常密码验证、真实登录成功、真实初始凭据/Session 签发和真实改密仍受 `WorkerKdfGate` 阻断；不得将该隔离测试解释为 BLK-004 关闭。

## 并行执行批次（2026-12-27）

以下工作相互独立，可并行推进；不得把等待授权的远程/生产工作混入本地执行：

1. **M5 操作手册复核：** 对管理员、员工、FAQ/事故 Runbook 与 M5 矩阵逐项核对路由、角色前置条件、错误码、失败恢复动作和自动化覆盖；只修正文档契约，不将静态核对记作人工演练。
2. **授权边界回归审查：** 继续核对代理授权的创建/撤销/到期/重叠唯一性、跨 Scope、非直属目标、失效成员和审计来源；发现未覆盖边界时优先补本地 Core/Worker 自动化。
3. **统计复算准备：** 复核匿名 CSV 校验器与独立计算协议的一致性，准备不含真实数据的合成边界样本；真实匿名样本仍须获批且由第二人复算。
4. **发布门禁整理：** 将 KDF、真实认证、远程 D1、生产灾备和部署逐项列出目标、输入、预期证据、停止条件和单次授权范围；只准备方案，不触碰远程资源。
5. **集中验收：** 同一批产品代码变更完成后并行运行 Product Core 与 Product Worker；文档-only 变更至少运行文档静态校验，不因单项绿灯宣布整体验收完成。

## 2026-12-27 代理授权重叠窗口回归补齐（Product Worker 已验收）

- 在 `crates/task-worker/scripts/test-organization-resource-lifecycle.py` 新增 D1 migration 回归：同一代理人、权限和 Team Scope 下，即使由不同管理者创建，重叠有效时间窗也必须拒绝；前一授权到期时刻开始的相邻半开区间必须允许。
- 在 `crates/task-worker/scripts/browser-logout-smoke.mjs` 新增真实隔离 Session 负向旅程：代理人尝试撤销授予自己的授权必须得到 403 `delegation_revoke_denied`，且拒绝后代理权限仍有效；随后由委派人正常撤销并验证权限立即消失。
- 已用独立 SQLite 最小触发器复现验证 overlap 拒绝与相邻区间接受；Product Worker #52116003141（SHA `73da8c68958f23c1168db47cdcfac3fbe9ec3a12`）随后完整通过，包含 D1 migration 回归、浏览器 smoke、Rust fmt/Wasm/Clippy/native tests 和全量本地 D1 migrations/ledger。
- 新增代理人越权撤销 403 负向旅程所在 Chromium smoke 已随同一 Worker run 通过；拒绝后代理权限仍有效，随后由委派人正常撤销。
- **状态：两项新增自动化回归均已通过 CI；M5-ORG-008 隔离环境人工操作仍待逐项演练，不得把自动化通过等同人工验收。**

## 2026-12-27 代理授权冲突错误码映射问题（已关闭）

- 历史问题已由 Product Worker #52126743471 首次通过 local Worker HTTP 对照验收，后续 Product Worker #52128217461 对同一产品代码再次通过：migration 0007 固定 overlap marker 映射 409 `delegation_conflict`，普通 D1 故障仍为 503 `delegation_unavailable`，失败写入无半成品授权。
- 不得删除/放宽数据库 overlap trigger；该错误分类项已关闭。后续审计事件原子性问题另行修复，不改变 409/503 契约。

## 当前执行队列（持续推进）

1. **M5 手册与人工验收收尾：** 经理/主管/组长任务分配浏览器旅程已由 Product Worker #52108002406 通过；代理重叠窗口与越权撤销负向回归由 #52116003141 通过。后续重点转为隔离环境逐角色人工演练，以及账号/成员/角色/代理操作的可复现性与负向路径核对。自动化证据、静态源码核对、人工演练三类状态分开记录，不把 CI 绿灯写成人工 UAT 通过。
2. **真实统计样本复算准备：** `ANALYTICS-REAL-DATA-RECALCULATION.md` 和严格 CSV 校验器已就绪，Product Core #51981103018 的 9 项校验器单测通过；等待公司批准的匿名化样本及第二位复核人。样本未获批准前不读取或处理生产数据。
3. **V1 发布门禁证据整理：** 分别整理 BLK-001/013 KDF、BLK-004 真实认证、BLK-005 远程 D1/容量、BLK-031 生产灾备的目标资源、测量方法、回滚/恢复边界和需要的单次授权；不自行启动远程操作。
4. **全量回归与文档台账：** 产品代码变更按影响范围执行 Rustfmt、Core、Worker、SSR/Chromium、D1、灾备和 migration/ledger；所有新增/修改功能同步记录测试状态。文档变更在集中更新后执行文档静态校验。

## 授权门禁（不可自动跨越）

- BLK-001/013：Workers Free 真实 KDF CPU/内存/并发测量与算法审批。
- BLK-004：真实密码验证、登录、Session、首次改密、密码重置、账号创建和管理员初始化成功路径。
- BLK-005：远程 D1 真实容量、生产数据核查及部署相关动作。
- BLK-031：生产 Time Travel、外部异地备份介质、远程恢复和 RPO/RTO。
- 正式 Worker 部署、公网/内部入口开放、生产数据迁移、真实员工 UAT。

上述动作需要对准确目标、环境和操作取得单次明确授权；其余本地工作不得因这些门禁停止。


## 2026-12-26 最新 Worker 验收：管理员账号表单角色/团队矩阵

- Product Worker [#51954507518](https://github.com/yitao2/tasks-manager/actions/runs/51954507518) 对 SHA `b761d0f908d160fbe342e0d697d42968cd93d3c7` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。
- 管理员账号创建 Playwright 回归覆盖 member 可无 Team、三个 team role 均 required、form reset 后状态恢复；完整本地 Wrangler/D1、SSR/Chromium、Age 备份恢复和 migration ledger 同轮通过。
- 下一项无远程授权依赖工作：对 OriginLayer 默认非浏览器请求策略做 HTTP 回归，验证无 Origin/Fetch Metadata 时请求经过认证与 RBAC，而不是无条件放行；保留 CSRF 防护。

## 2026-12-26 OriginPolicy 默认例外认证授权矩阵通过

- Product Worker [#51956259000](https://github.com/yitao2/tasks-manager/actions/runs/51956259000) 对 SHA `812115be8c0585cbe9da412069f15f0aa7c0aa8b` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。
- 无 Origin/Fetch Metadata 的非浏览器账号创建 POST：匿名 401、普通成员 403、系统管理员 503 KDF Gate；无 Cookie/凭据泄露，D1 无半成品账号。
- 测试夹具 token 正则已按实际 padded base64url 修正；产品代码未修改。下一项继续扩展 no-store/SSR 隐私覆盖，并处理 Session 真实 Cookie 清理故障注入的 KDF 依赖边界。


## 2026-12-26 PBKDF2 Workers Web Crypto Runtime 固定向量验收关闭

- Rustfmt handoff #51969025173、Product Core #51969076044、Product Worker #51969079038、Auth Benchmark #51969081825 均已成功；产品与基准测试使用相同 SHA `f25d47c09f438da62d144bd6c04fa2279c5c4fa1`。
- Auth Benchmark 已实际执行 `worker-build`、Wasm artifact 构建和 `wrangler dev --local` Worker Runtime HTTP smoke；Workers 原生 Web Crypto PBKDF2-HMAC-SHA256 输出与独立参考向量逐字节一致。
- 关闭范围仅限本地 Runtime 固定向量正确性。没有执行 Remote Dev、真实 Workers Free CPU/内存/并发测量或生产资源操作；不批准生产 KDF 参数，不解除 `WorkerKdfGate`。
- 当前主线已更新至文档校准提交 `687b908eda9c5c8a7c5044965f36c5ac881207cb`。后续优先处理不依赖远程授权的认证失败路径测试、M5 手册可复现性与恢复后业务一致性；Session 签发失败后 Cookie 清理的真实 Worker Runtime 故障注入仍未关闭，需明确区分 KDF Gate 的阻断边界。


## 2026-12-27 本地 D1 恢复业务不变量补强（专项步骤已通过，整轮 Worker 复验中）

- 更新产品主计划、持续执行队列、认证验收 backlog、阻塞台账、管理员手册、员工快速上手、FAQ/事故 Runbook、灾备 Spec 和内部试用计划，校准 PBKDF2 Runtime 最新证据与生产门禁；所有手册仍标记验收草稿。
- `test-backup-d1-wrangler-age.sh` 在原有真实 Age + Wrangler local D1 往返、SQLite integrity_check、foreign_key_check 和 15 类关系快照基础上，新增 10 项独立业务不变量；分别在源库和恢复库直接只读 SQLite 核对。覆盖任务/项目 Team Scope、负责人/进展作者/事件操作者有效成员关系、通知事件引用、Session auth_version、汇报关系、进度更新/事件一致性、Team/Project 角色成员关系。
- Product Worker [#51976032205](https://github.com/yitao2/tasks-manager/actions/runs/51976032205) 对 SHA `e08453a6d85520809069e2278f36c2f766252740` 的真实 Age + Wrangler local D1 备份恢复步骤已 success；Age/restore mock、Rustfmt、Wasm build、Wasm Clippy、Worker native tests、Rust/npm audit 及 Topcoat build 正在按完整工作流执行。整轮 Worker 未最终 success 前不宣称本轮完整验收关闭。
- **Session 签发失败 Cookie 清理已关闭：** Product Worker #727 [Run 52032040106](https://github.com/yitao2/tasks-manager/actions/runs/52032040106)，checkout SHA `5b4c83cab8a0ddfea613f933e0685b9f02c40437`，完整 Job success。步骤 `Test isolated Worker HTTP Session Cookie cleanup after D1 Batch failures`、`Verify Session issuance and session.created D1 atomicity` 均 success。隔离 Worker feature 直接调用生产 `start_and_persist_session()`，本地 D1 trigger 分别注入 Session INSERT 与 `session.created` audit INSERT 失败；两种 HTTP 响应均为 503 `session_issue_failed`，无 Session 行、无 session.created 审计残留、无未持久化的非空 `__Host-session` Cookie。默认 Worker 的同一路由也在独立本地 smoke 中断言 HTTP 404。当前 `session-cookie-failure-smoke.sh` 与 `session_test_api.rs` blob 与该验收 SHA 完全一致；本地 Worker/隔离 D1，不代表真实密码登录或生产 D1。


## 2026-12-27 Product Worker #51976032205 完整验收关闭

- Product Worker [#51976032205](https://github.com/yitao2/tasks-manager/actions/runs/51976032205) 对 SHA `e08453a6d85520809069e2278f36c2f766252740` 完整 success；唯一 skipped 为 cargo-audit 安装步骤命中工具缓存，依赖审计步骤实际执行并通过。
- 真实 Age + Wrangler local D1 源库/恢复库均通过 SQLite `integrity_check`、`foreign_key_check` 和 10 项 TeamWork 业务不变量；15 类业务关系 JSON 快照一致。日志明确输出 source D1 / restored D1 两端 10 项业务不变量全部通过。
- Rustfmt、Worker Wasm build/Clippy、原生测试、Rust/npm 依赖审计、Age/Wrangler 备份恢复、Topcoat artifact、SSR/Chromium、组织生命周期、账号/Session D1 专项、fresh migrations 与 ledger 全部成功。
- 此项只关闭本地灾备业务一致性自动核对子项，不解除生产 Time Travel、外部异地介质、远程恢复、RPO/RTO、真实 KDF、部署和员工 UAT 门禁。
- 新增 `scripts/check-docs.py`，并接入 Product Worker CI；Product Worker #51980436988 完整 success，15 份核心文档、60 个本地链接和 code fence 全部通过。



## 2026-12-27 Session Cookie 适配器测试与文档门禁完整 Worker 通过

- Product Worker [#51978743802](https://github.com/yitao2/tasks-manager/actions/runs/51978743802) 对 SHA `8314153fe7dbd9c1be7f7bbe756a7955f0fa6a88` 完整 success；40/40 原生 Worker 测试通过，包含 `identity_repository::tests::failed_d1_session_persistence_clears_the_new_cookie`。
- 新测试使用真实 Topcoat `CxTestBuilder`、`SessionConfig`、`CookieTokenStore` 和生产 `clear_failed_session_cookie()`；模拟 Session 持久化失败，检查 token state 清空、CookieJar 不含 `__Host-session`、最终 `Set-Cookie` 不包含未持久化原始 Token。
- 同轮通过 Rustfmt、Wasm build/Clippy、Rust/npm audit、Age + Wrangler D1 备份恢复、SQLite 完整性/外键、15 类关系快照、10 项业务不变量、Topcoat、SSR/Chromium、账号/组织/Session/限流专项和 migrations/ledger。
- Product Core #51978741263 success；Auth Benchmark #51978746392 仍在执行。真实 Worker HTTP D1 Batch 故障注入仍未关闭，不能把适配器级测试等同于真实登录旅程。


## 2026-12-27 最新完整验收与非授权工作结果

- Product Worker #51980436988 对 SHA `8ac6a81e1754dc0628513549d6e0a1c6746efca3` 完整 success；文档静态校验 15 份核心文档、60 个本地链接、所有 code fence 全部通过；同轮 fresh D1 migrations/ledger、Age/Wrangler local D1、SQLite integrity/foreign_key、15 类关系快照和 10 项业务不变量通过。
- Product Worker #51978743802 对 SHA `8314153fe7dbd9c1be7f7bbe756a7955f0fa6a88` 完整 success；40/40 原生测试通过，含 Session Cookie 适配器级失败清理测试。
- Product Core #51979925456 完整 success：个人/Team/Project Scope 的独立 Python 统计参考复算通过。Product Core #51981103018 完整 success：匿名统计样本校验器 9 项单元测试通过。
- Auth Benchmark #51978746392 success；只证明本地 Worker Runtime 固定参考向量正确，不代表 Workers Free 真实 CPU/内存/并发测量或生产算法审批。
- 仍未关闭的事项：真实业务样本人工复算、生产 KDF、远程 D1、生产 Time Travel/异地介质、正式部署和员工 UAT。Session 签发失败 Cookie 清理已由 Product Worker #727 完成隔离 Worker HTTP 故障注入验收；所有非授权本地工作继续推进，不把门禁项冒充完成。


## 2026-12-27 组织资源生命周期 Chromium 全量验收通过

- Product Worker [#51987697197](https://github.com/yitao2/tasks-manager/actions/runs/51987697197) 对 SHA `7901c13627dcdd2aaa8eb983879b5b1d8630065f` 完整 success，Job `check` success。Rustfmt、Worker Wasm build/Clippy、40 项原生 adapter tests、Rust/npm audit、Age/Wrangler 本地 D1 备份恢复、Topcoat artifact、SSR/Chromium、账号/组织/Session D1 专项、fresh migrations/ledger、文档链接/code fence 检查均通过；cargo-audit 安装因缓存跳过，但依赖审计本身实际执行成功。
- Chromium 组织资源旅程通过 10 项断言：管理员创建 Team 并指定初始经理；团队经理编辑授权 Team/Project；团队经理不能创建/归档 Team；团队经理创建/编辑/归档/筛选/恢复 Project；归档 Project 的跨 Team Scope 隔离；Team 归档级联子 Project；Team 恢复指定新经理且不恢复子 Project；团队经理恢复授权 Team 内 Project；Project 恢复不复活旧成员或 Scope 角色。
- 此轮没有运行远程 D1、Remote Dev、生产 migration、Worker 部署、公网开放或真实员工账号操作。

### 当前执行队列（按依赖继续，不因授权门禁停止本地工作）

1. **M5 文档可复现性审查：** 逐项对照当前页面、API、权限矩阵和脚本，修订管理员手册、员工快速上手、FAQ/事故 Runbook；明确哪些步骤只在隔离环境可执行，哪些必须等待生产授权。静态链接检查不能代替人工路径核对。
2. **Session 签发失败 Cookie 清理：已关闭。** Product Worker #727 对两个独立 D1 Batch 失败注入均验证 503、无 Cookie 泄漏和无部分 D1 状态；默认 Worker 路由 404。
3. **真实业务样本复算准备：** 匿名统计 CSV 校验器 9 项单测已通过；完善样本脱敏/字段映射/双人复核流程。未获批准样本前不运行、不伪造真实业务结论。
4. **持续全量回归：** 每次代码变更运行对应 Core/Worker 检查，Rust 文件变更先执行 `cargo fmt --all`；测试状态同步开发计划与验收台账。
5. **授权门禁保持关闭：** Workers Free KDF CPU/内存/并发测量与算法审批、真实认证闭环、远程 D1 容量/生产操作、生产 Time Travel/异地备份、正式部署和员工 UAT 需要逐项单次授权。其他本地工作继续推进。


## 2026-12-27 M5 手册路由与 API 契约静态核对

本轮已将手册中的页面路径与当前 Worker 路由声明逐项对照，结果如下：

- 员工手册页面：`/`、`/my-tasks`、`/work-logs`、`/tasks/{task_id}`、`/teams`、`/projects`、`/notifications`、`/reports` 均存在于 `crates/task-worker/src/ui.rs`。
- 管理员手册页面：`/admin/users`、`/admin/settings`、`/setup`、`/login`、`/change-password` 均存在于当前 UI 路由声明。
- 团队/项目资源 API：`POST /api/teams`、`PATCH /api/teams/{team_id}`、Team archive/restore、Team 下创建 Project、`PATCH /api/projects/{project_id}`、Project archive/restore 均存在于 `organization_resource_api.rs`；本地 Chromium 10 项生命周期断言由 #51987697197 通过。
- 站内通知 API：列表、未读数、单条已读、全部已读路由均存在；统计 API 的个人/Team/Project 汇总、CSV 和时间序列路由均存在于 `analytics_api.rs`。
- 这轮是对源码路由声明与文档路径的静态核对，不是部署后人工点击演练；不证明生产 URL、账号权限或实际运行环境已验收。下一步继续核对手册命令的脚本参数、前置条件、清理行为和错误恢复路径，再把需要真实环境的步骤标为授权后人工演练。


## 2026-12-27 M5 备份/恢复命令与副作用边界核对

已将管理员手册中的命令与当前脚本入口及参数逐项核对：

- `test-backup-d1-wrangler-age.sh`：在独立临时 Worker cwd 创建独立 Wrangler D1 store，使用真实 Age 与真实 Wrangler 执行合成关系数据加密/解密/导出/导入；EXIT trap 清理临时目录，不访问 Cloudflare 远程 D1。
- `test-restore-d1-wrangler-local.sh`：Age 使用测试专用 mock，D1 导入和查询使用真实 Wrangler `--local`；默认清理临时目录，只有显式 `KEEP_LOCAL_RESTORE=yes` 才保留隔离 store。
- `verify-d1-backup.sh`：参数为密文与 manifest 两个文件；必须设置 `AGE_IDENTITY_FILE`，要求私钥权限 400/600、密文/manifest/私钥均在仓库外且私钥与密文分离；解密数据流入 SHA-256，不落地明文 SQL。
- `restore-d1-local.sh`：参数为数据库名、密文、manifest；检查 manifest 数据库名与参数一致，固定使用 Wrangler `--local`，默认恢复后清理明文和本地 D1 store，`KEEP_LOCAL_RESTORE=yes` 才保留检查目录。
- `backup-d1.sh`：不是本地测试命令；需要 Age recipient、私钥和输出目录配置，检查 D1 backend 与 Time Travel bookmark 后执行远程 D1 export。它可能影响数据库可用性，必须对目标数据库和维护窗口取得单次授权。

核对结论：管理员手册中的本地测试、密文核验和隔离恢复命令参数与当前脚本一致；生产导出命令仍明确标记为高风险远程操作。该核对是源码/脚本静态审查，不是生产备份、异地介质或恢复演练；后者继续由 BLK-031 授权门禁约束。


### 备份测试远程边界补充

进一步检查 `test-backup-d1-wrangler-age.sh` 后，明确其并非远程 D1 验收：测试通过严格的 `npx` shim 模拟 `backup-d1.sh` 所需的远程 D1 info、Time Travel bookmark、migration ledger 和 export 命令；shim 会拒绝非预期命令，并把 SQL export/import/query 映射为真实 Wrangler `--local` 操作。Age 加密/解密使用真实 Age。另一个 `test-restore-d1-wrangler-local.sh` 用测试 Age mock，真实 Wrangler `--local` 完成本地导入和查询。管理员手册已补充此差异，防止将本地测试误读为远程 D1 或生产备份验收。

- 补充确认：`backup-d1.sh` 默认交互要求输入 `yes`；`CONFIRM_D1_EXPORT_DOWNTIME=yes` 仅跳过交互提示，绝不构成远程操作授权。管理员手册已明确要求先取得针对目标数据库、维护窗口和该次导出的单次授权，并保留操作人与复核人记录。


## 2026-12-27 当前 HEAD / CI 复核

- `main` 当前 HEAD `9f1aafdad0fd286e0a7d6a0048fd0d84912e3046`；无其他分支、无开放 PR。
- Product Worker [#52020847689](https://github.com/yitao2/tasks-manager/actions/runs/52020847689) 对该精确 SHA 完整 success；npm lockfile 持久化工作流 [#52021751303](https://github.com/yitao2/tasks-manager/actions/runs/52021751303) success。
- 该提交主要校准 M5 文档与验收状态。继续队列：手册逐条可复现性审查、匿名真实业务样本双人复算准备；Session 签发失败 Cookie 清理已由 Product Worker #727 关闭。不得跨越 KDF/远程 D1/生产灾备/部署/UAT 授权门禁。


## 2026-12-27 Session Cookie 故障注入可行性审查

- `start_and_persist_session()` 在 Topcoat `session::start` 后计算时间并调用 SessionIssueService；时间转换失败及 Repository issue 失败都会调用 `clear_failed_session_cookie()`。D1 Session INSERT 与 `session.created` audit INSERT 位于同一 Batch，并检查结果数量和 changes。
- 当前 `failed_d1_session_persistence_clears_the_new_cookie` 直接验证生产清理 helper 对 Topcoat SessionState、CookieJar 和最终 Set-Cookie 的影响；它不是 Worker Runtime HTTP 故障注入。
- 登录路由明确注入 `WorkerKdfGate`，该适配器所有密码验证/派生均返回 unavailable。因此正常登录 HTTP 不能到达 Session issuer；不应通过更改 Gate、伪造成功密码或给正式登录增加测试参数解决。
- **该隔离验证方向已实现并验收：** Product Worker #727 [Run 52032040106](https://github.com/yitao2/tasks-manager/actions/runs/52032040106)，checkout SHA `5b4c83cab8a0ddfea613f933e0685b9f02c40437`，完整 Job success。步骤 `Test isolated Worker HTTP Session Cookie cleanup after D1 Batch failures`、`Verify Session issuance and session.created D1 atomicity` 均 success。隔离 Worker feature 直接调用生产 `start_and_persist_session()`，本地 D1 trigger 分别注入 Session INSERT 与 `session.created` audit INSERT 失败；两种 HTTP 响应均为 503 `session_issue_failed`，无 Session 行、无 session.created 审计残留、无未持久化的非空 `__Host-session` Cookie。默认 Worker 的同一路由也在独立本地 smoke 中断言 HTTP 404。当前 `session-cookie-failure-smoke.sh` 与 `session_test_api.rs` blob 与该验收 SHA 完全一致；本地 Worker/隔离 D1，不代表真实密码登录或生产 D1。 `app.rs` 通过 `#[cfg(feature = "poc-session-tests")]` 包含测试路由；Product Worker #727 的默认 Worker smoke 也验证 `/__test/session-issue` 返回 404。

## 2026-12-27 M5 源码可复现性复核增量

- 页面路径与 UI 路由声明已完成静态对照；团队/项目资源 API、站内通知 API、个人/Team/Project 统计 API 路由均已找到对应实现。
- 备份/恢复命令已逐一对照脚本参数、Age identity 文件权限、manifest 数据库名校验、临时目录清理和 `KEEP_LOCAL_RESTORE` 行为；`backup-d1.sh` 的远程导出与维护窗口影响仍需单次授权。
- 当前安全响应头为静态 Assets 与 Worker Layer 分路径处理；不再沿用历史“已删除 public/_headers”的过时结论。
- 剩余 M5 工作转为：逐项核对管理员账号/团队/项目操作的权限前置条件和错误码；核对员工任务生命周期、协作角色与统计空状态；补充每项自动化证据和人工演练限制。

## 2026-12-27 管理员手册权限矩阵源码核对

- 已对照 Identity Application 的 OrganizationResourceService 与 Worker API 核实 Team/Project 创建、编辑、归档、恢复权限：Team 创建/归档/恢复仅系统管理员；Team 编辑可由系统管理员或持有 Team Scope `team:manage` 者执行；Project 创建可由系统管理员或 Team `team:manage` 者执行，但初始项目负责人仅系统管理员可指定；Project 编辑/归档/恢复可由系统管理员、Project `project:manage` 或所属 Team `team:manage` 执行。
- 所有资源变更使用 `expected_version`；API 错误映射为 400/401/403/404/409/503 稳定错误码。手册已补入权限表、不可修改字段、并发冲突处理与错误码说明。
- 本次是源码/契约核对，不是生产人工操作演练；后续仍需隔离环境 Chromium 路径证据与授权后人工演练分别记录。

## 2026-12-27 M5 员工任务生命周期 UI/API 权限核对

- 已对照 `crates/task-worker/src/ui.rs`、`crates/task-worker/src/assets/tasks.js`、`task_api.rs`、`task_policy.rs`、`task-application/src/lib.rs`、`task-domain/src/lib.rs` 静态核对员工任务创建、进展提交、状态流转、任务字段编辑、协作者/观察者及项目验收权限。
- `/my-tasks` 创建表单支持选择团队、可选项目、负责人、优先级、截止日期和预计工时；服务端根据授权结果确定自主创建或主管分配。自主创建默认由当前用户负责且无需验收；指定其他负责人必须通过团队/项目分配权限与成员关系校验，主管分配默认需要验收。
- 进展提交要求非空工作内容，进度为 0–100；待处理必须为 0，已完成必须为 100。任务当前进度、进展记录和事件由同一 D1 Batch 原子写入。阻塞状态本身没有强制的状态原因字段；员工手册已将“必须记录原因”修正为在进展记录中说明原因的操作建议。
- 权限核对：负责人须具备有效成员关系和 `task:update:own`；协作者可提交进展及普通状态操作，但不能取消/提交验收/重开终态；观察者只读；系统管理员或 Team Scope `task:manage` 管理者可编辑任务字段；Project Scope `task:review` 仅处理待验收任务，不自动授予任务字段编辑权限；终态重开需要对应 Scope 的 reopen 权限和原因。
- 状态机与文档核对：`todo -> in_progress/cancelled`；`in_progress -> blocked/review/done/cancelled`（review/done 受任务验收策略约束）；`blocked -> in_progress/cancelled`；`review -> done/in_progress`（退回需原因）；`done -> in_progress`、`cancelled -> todo`（均需 reopen 权限和原因）。已完成任务进度必须为 100%；取消任务重新打开为待处理时进度清零。
- 员工手册补充任务角色权限、状态原因要求、HTTP 错误处理和版本冲突处理：`401 unauthenticated`、`403 permission_denied`、`404 task_not_found`、`409 task_conflict`、`400 invalid_task_transition`、`503 task_service_unavailable`。
- **验收状态：源码静态核对/文档修订完成；本轮未运行新增自动化测试，也未执行浏览器人工演练。** 既有 Product Worker #52020847689 的成功结果未覆盖本轮文档变更；真实员工 UAT 仍受生产 KDF、部署和内部访问授权门禁限制。后续需在隔离 UAT 中逐角色演练创建、负责人分配、进度更新、阻塞、验收通过/退回、冲突刷新、通知与统计。


## 2026-12-27 M5 管理员账号、成员关系与 RBAC 权限核对

- 已对照 `account_creation_api.rs`、`identity-application/account_creation.rs`、`organization_api.rs`、`membership_management.rs`、`role_management.rs`、`role_repository.rs`、`manager_management.rs`、`app.rs` 和管理员 UI，核对账号创建、汇报关系调整、Team/Project 成员变更、角色授予/撤销与代理授权入口。
- 确认 Team/Project 成员关系与 RBAC 角色是独立事实：Team 成员操作要求 Team Scope `team:manage_members`；Project 成员操作要求 Project Scope `project:manage_members`，且 Project 成员必须先是所属 Team 的有效成员；加入资源不会自动授予角色。
- 确认 Team 角色授予层级：team_manager → team_supervisor → team_leader → team_member；管理者必须持有对应 Team Scope 的直接角色授予权限，并且目标用户是操作者直属下级。系统管理员可授予/撤销允许列表中的团队角色；team_manager 角色与 project_leader 角色只能由系统管理员授予。Project Scope 的 project_member 由持有 project:manage_members 的管理者管理。
- 确认直属上级后续调整仅由全局 `user:change_manager` 授权的系统管理员执行；每次实际变更需要 1–500 字节非空原因，服务端防止自指/汇报环并校验旧关系，冲突返回 409 `manager_relation_conflict`。团队经理、主管和组长不能自行修改 manager_id。
- 管理员手册已补充成员关系/角色分离、逐级授予规则、项目角色边界、汇报关系调整权限与错误码说明。
- **验收状态：源码静态核对/文档修订完成；本轮未运行新增自动化测试，也未执行浏览器人工演练。** 现有组织资源 Chromium 验收不覆盖本轮新增的账号目录成员/角色/汇报关系人工演练；真实账号创建仍受 KDF Gate 限制。后续需在隔离 UAT 逐级演练经理/主管/组长账号创建、成员加入/移除、角色授予/撤销、汇报关系变更与代理创建/撤销。


## 2026-12-27 M5 FAQ / 事故 Runbook 任务与组织权限错误路径复核

- 已对照任务状态/进度 API 错误映射、成员管理/角色管理/直属上级变更应用服务与 Worker API，补充 Runbook 对 400/401/403/404/409/503 的分流处理。
- 任务冲突按 `task_conflict` 处理：重新读取详情与事件，基于最新版本提交；不得重放旧请求。非法状态转换 `invalid_task_transition`、权限拒绝 `permission_denied`、服务不可用 `task_service_unavailable` 分别按状态规则、Scope 权限和服务故障排查。
- 成员关系操作错误码：`invalid_membership_request`、`permission_denied`、`membership_not_found`、`organization_service_unavailable`；Project 成员加入还需确认目标用户是所属 Team 的有效成员。
- 角色变更错误码：`invalid_role_request`、`invalid_scope`、`permission_denied`、`role_assignment_conflict`、`authorization_unavailable`。汇报关系变更错误码：`invalid_manager_change`、`invalid_manager_change_reason`、`permission_denied`、`user_or_manager_not_found`、`manager_relation_conflict`、`organization_service_unavailable`。
- **验收状态：源码静态核对与 Runbook 修订完成；本轮未执行真实事故演练或新增自动化测试。** 生产账号、远程 D1、密钥轮换、恢复、部署仍需针对具体目标的单次授权；事故分级和联系人信息仍待公司指定。


## 2026-12-27 Session HTTP Cookie 清理隔离故障注入实现（等待 Worker CI）

- `crates/task-worker/Cargo.toml` 已有非默认 feature `poc-session-tests`（`default = []`）；新增 `session_test_api.rs` 只在该 feature 下由 `app.rs` 编译进路由发现树，直接调用生产 `start_and_persist_session()`。不调用登录 API，不修改 `WorkerKdfGate`，也不提供默认/生产构建中的测试入口。
- 新增专用 `worker-build-poc-session-tests.sh` wrapper，只在隔离 smoke 的 Wrangler dev 构建命令中给 `worker-build` 追加 `--features poc-session-tests`；默认 `npm run build` 和正式 Worker build 仍不启用该 feature。
- 默认 `ui-smoke.sh` 增加测试路由 404 断言；独立 `session-cookie-failure-smoke.sh` 在临时 local D1 中分别用 trigger 拒绝 Session INSERT 和 `session.created` audit INSERT，断言 503、无 Session 行、无 Session 创建审计以及响应 Set-Cookie 不包含任何非空的 `__Host-session` 值。
- Worker workflow 增加 feature Wasm compile 与独立 HTTP smoke；Product Worker #52032040106 对 SHA `5b4c83cab8a0ddfea613f933e0685b9f02c40437` 完整 success，Step 28 隔离 Worker HTTP 故障注入通过；该项关闭。此结果不关闭 KDF 或真实登录发布门禁。


## 2026-12-27 Session HTTP Cookie 清理隔离故障注入验收通过（Product Worker #52032040106）

- Product Worker [#52032040106](https://github.com/yitao2/tasks-manager/actions/runs/52032040106) 对精确 SHA `5b4c83cab8a0ddfea613f933e0685b9f02c40437` 完整 success；Job `check` 所有执行步骤成功，0 failure。
- Rustfmt、正式 Worker Wasm build、`poc-session-tests` feature Wasm build、正式 Worker Wasm Clippy、Worker 原生 adapter tests、Rust/npm 依赖审计、Topcoat Worker artifact、SSR/Chromium、Age/Wrangler local D1 备份恢复、Team/Project 归档恢复与 D1 原子回滚、账号/权限/统计 D1 专项、fresh migrations 和 migration ledger 均通过。
- Step 28 `Test isolated Worker HTTP Session Cookie cleanup after D1 Batch failures` 成功；默认 Worker SSR smoke 中测试路由 404 断言通过。隔离 Worker 使用 local D1 trigger 分别制造 Session INSERT 与 `session.created` audit INSERT 失败，两种场景均通过 HTTP 503、无 Session 行、无 Session 创建审计残留、Set-Cookie 不含未持久化 Token 的断言。
- 该项关闭范围为生产 `start_and_persist_session()` helper 在隔离 Worker Runtime HTTP 中的 D1 Batch 失败 Cookie 清理路径。测试没有调用正式登录路由，没有修改或绕过 `WorkerKdfGate`，不证明真实密码登录可用，也不解除 Workers Free KDF CPU/内存/并发测量与算法审批。
- 当前 `main` HEAD 为上述 SHA；该轮没有执行远程 D1、Remote Dev、生产迁移、部署、公网开放或真实员工操作。


## 2026-12-27 Product Worker 全量复验通过（#52042966945）

- Product Worker [#52042966945](https://github.com/yitao2/tasks-manager/actions/runs/52042966945) 对精确 SHA `27e6748fd49e9c4322017fbd1e89c3bf3a780b39` 完整 success：49 项成功、0 失败、1 项跳过（`Install cargo-audit` 命中缓存；Rust 依赖审计步骤实际执行并成功）。
- 通过项包括：核心 Markdown 静态检查、Rustfmt、正式与隔离 Feature Wasm 构建、Clippy、Worker 原生测试、Rust/npm 依赖审计、真实 Age + Wrangler local D1 备份恢复、Topcoat Worker artifact、SSR/Chromium、Session HTTP Cookie 失败清理故障注入、Team/Project 生命周期、账号/权限/统计 D1 专项、fresh migrations 与 migration ledger。
- 本轮处理的是自动化测试夹具问题，不是放宽产品权限：本人进展页断言改为按合成作者记录隔离；任务生命周期夹具先建立 Team 成员关系再授予 Team Scope 角色；员工自主创建任务的浏览器身份补齐对应 Team 的 `team_member` Scope 角色。服务端原有成员关系与 RBAC 检查保持不变。
- 上述测试修复均在 `main`，本轮没有修改生产业务运行时代码。自动化结果仍来自本地 Wrangler、隔离 D1、合成 Session 和 Chromium，不代表人工 UAT 或生产环境验收。
- 未执行 Remote Dev、远程/生产 D1、生产备份恢复、Worker 部署、公网开放、真实账号数据操作或真实员工 UAT；KDF、真实认证、远程容量和生产灾备门禁继续保持关闭。


## 2026-12-27 M5 任务与通知浏览器自动化证据校准

- 对照 `ui-smoke.sh` 的实际调用关系，确认其会执行 `browser-logout-smoke.mjs`；此前 M5 矩阵对任务/通知浏览器覆盖的描述偏保守，现已按脚本断言修正，不把已有自动化重复列为待开发。
- 任务浏览器旅程已覆盖：管理员创建并分配任务、员工在 `/my-tasks` 自主创建、成员进度与工作记录提交、提交验收、管理员通过验收、完成任务带原因 reopen、任务协作者/观察者 UI 操作及相关通知断言。
- 通知浏览器旅程已覆盖：通知页列表和未读数、TaskEvent 生成进展/阻塞通知、管理员与普通成员独立 Session 收件人隔离、跨用户标记已读幂等、单条已读和全部已读后的 UI 状态。
- 自动化尚未覆盖完整浏览器闭环的部分仍明确保留：真实团队经理/组长角色分配旅程、阻塞/解除阻塞/验收退回/取消全路径、取消任务 reopen 的完整浏览器旅程，以及人工逐角色 UAT。旧 `expected_version` 冲突后的 409 提示与显式刷新恢复已由 Product Worker #52045957949 的 Chromium 回归覆盖。
- 本次仅校准验收矩阵和执行台账，没有修改产品代码；自动化证据对应 Product Worker #52042966945（产品代码 SHA `27e6748fd49e9c4322017fbd1e89c3bf3a780b39`）。


## 2026-12-27 任务旧版本冲突与 UI 刷新浏览器回归通过

- `browser-logout-smoke.mjs` 新增并由 `ui-smoke.sh` 执行：管理员完成并重新打开任务后，成员仍持有旧详情版本；成员提交进度必须收到 HTTP 409 `task_conflict`，请求体携带旧 `expected_version`，页面显示明确刷新提示且提交按钮恢复可用。
- 随后显式刷新任务详情，验证页面重新加载成功并清除旧冲突提示；没有重放旧请求，也没有自动覆盖其他用户的新版本。
- Product Worker [#52045957949](https://github.com/yitao2/tasks-manager/actions/runs/52045957949) 对精确 SHA `56825a49c6f8eb3efd79466593fc9a444548f7f8` 完整 success：49 success、0 failure、1 cache-hit skipped（cargo-audit 安装），依赖审计实际成功；SSR/Chromium 与 D1/migration 专项均通过。
- 本次只增加浏览器回归测试，没有修改任务并发或产品运行时逻辑；真实人工 UAT 仍未执行。


## 2026-12-27 Product Worker 当前 main 全量复验通过（#52050555864）

- Product Worker [#52050555864](https://github.com/yitao2/tasks-manager/actions/runs/52050555864) 对当前 main SHA `6919d2e205eb8facfbef53c34940f8111095b7a6` 完整 success：49 项成功、0 失败、1 项 `Install cargo-audit` 因缓存命中跳过，Rust 依赖审计实际成功。文档静态检查、Rustfmt、正式/隔离 Feature Wasm build、Clippy、原生 Worker tests、Rust/npm audit、Age/Wrangler local D1 备份恢复、Topcoat artifact、SSR/Chromium、Session HTTP 故障注入、Team/Project 生命周期、账号/权限/统计 D1 专项和 fresh migrations/ledger 全部通过。
- 新增的 task-create fixture preflight 通过：actor_active、team_active、team_member、task_create_grant 四项均符合预期；后续任务自主创建、管理员分配、成员越权拒绝和浏览器旅程通过。
- 本轮完整验收当前 main。产品运行时代码自 SHA 75b10336 后未修改；后续提交仅为验收台账和 CI 触发标记更新。
- 继续执行队列不变：M5 隔离人工演练准备、获批匿名统计样本双人复算准备、V1 发布门禁资源/授权清单、全量文档和回归台账维护。人工 UAT 和生产门禁不得由 CI 绿灯代替。

- 文档静态检查在 #52049444318、#52050411552 和本次 #52050555864 均通过；最后一轮覆盖 M5 人工状态列、主线证据引用和 V1 交付门禁说明。


## 2026-12-27 任务生命周期浏览器回归增量（Product Worker #52058006874）

- Product Worker [#52058006874](https://github.com/yitao2/tasks-manager/actions/runs/52058006874) 对精确 SHA `92e33a022f6c097fcc0c02904dabd9756b9ff19c` 完整 success：49 success、0 failure、1 cache-hit skipped（`Install cargo-audit`；Rust 依赖审计实际 success）。
- Chromium 新增并通过员工阻塞/解除阻塞、验收退回要求原因、成员修正并重提、管理员再次验收通过、完成任务重开、取消任务重开为待处理且进度清零；通知收件人/已读清理与自主创建不自发通知断言通过。
- 本轮只修改自动化 smoke 与 CI 触发标记，没有产品运行时代码改动；下一项自动化补强为团队经理/主管/组长各角色的任务分配浏览器旅程。人工逐角色 UAT、真实员工试用和生产授权门禁仍未关闭。

## 2026-12-27 Product Worker 全量验收通过：多层任务分配与 Scope 生命周期断言（#52067735725）

- Product Worker [#52067735725](https://github.com/yitao2/tasks-manager/actions/runs/52067735725) 对精确 SHA `e06b1d2562e2ea651b1f62813fff38f36d8a6747` 完整 success。Job `check` 的所有实际执行步骤均成功；`Install cargo-audit` 因工具缓存命中 skipped，但 Rust 依赖审计步骤实际执行并成功。
- 通过范围包括核心 Markdown 检查、Rustfmt、正式/隔离 Feature Wasm 构建、Clippy、Worker 原生测试、Rust/npm 依赖审计、Age + Wrangler local D1 备份恢复、Topcoat Worker artifact、SSR/Chromium、Session Cookie 失败清理故障注入、Team/Project 生命周期、账号/权限/统计 D1 专项、fresh D1 migrations 与 migration ledger。
- Chromium 任务生命周期日志明确通过管理员、team-manager、team-supervisor、team-leader 四类角色的任务分配旅程；并通过成员进度、阻塞/解除阻塞、验收退回/重提/通过、完成任务重开、取消任务重开与历史记录检查。
- 成员恢复后的审计断言按实际 Team/Project Scope 限定：只要求本次离队涉及的 Team `910000201` 与 Project `910000203` 授权/审计事件被撤销或记录，同时验证无关 Team `910000101` 的独立有效角色保留。该修复只调整测试快照范围，没有放宽产品权限或审计行为。
- 本轮提交涉及测试脚本与 CI 触发标记，不修改产品运行时代码。证据来自本地 Wrangler、隔离 D1、合成 Session 和 Chromium，不代表人工 UAT、真实认证或生产验收。
- 仍未执行远程/生产 D1、真实 Workers Free KDF 资源测量与算法审批、生产备份介质/Time Travel/远程恢复、部署、公网/内部访问开放或真实员工 UAT；相关门禁继续关闭。



## 2026-12-27 角色授予权限 API 边界自动化验收（#520816）

- Product Worker [#520816](https://github.com/yitao2/tasks-manager/actions/runs/52081628773) 对 main SHA `6e2acfa8054a7b834f7b4cce3a9ae38693216ec4` 全量成功。团队经理 Session 的越级角色授予、非直属目标 D1 Repository Guard、跨 Team Scope 拒绝均按预期返回 403/409；项目负责人在自身 Project Scope 授予角色成功，跨 Project Scope 拒绝。
- 同轮完成 Worker 全量检查：Wasm、Rustfmt、Clippy、原生测试、依赖审计、备份恢复、Topcoat、SSR/Chromium、Session 故障注入、账号/组织/权限/统计 D1 专项和 migrations/ledger。
- 此结果只关闭自动化 API 边界覆盖，不关闭 M5-TASK-002 人工逐角色操作，也不代表真实账号凭据认证或生产环境授权验收。


## 2026-12-27 角色授予 API 与联合 Worker 验收更新

- Product Worker #520816 完整通过经理与项目负责人 Session 的角色授予正/负向 API 边界测试。
- Product Worker [#521059](https://github.com/yitao2/tasks-manager/actions/runs/52105996000) 对 `f21d4c3100ae6f90f4c9cb3c98e661ca90efa37c` 全量 success；全部实际执行步骤通过，cargo-audit 安装命中缓存而 skipped，依赖审计实际 success。
- 本轮之后新增管理员密码重置与首次改密响应的 no-store 单值断言；待下一轮 Worker 全量验收后关闭该测试项。


## 2026-12-27 逐级角色授予 API 测试覆盖扩展（待验收）

- 新增主管/组长独立 Session 的正式 Worker API 授予测试，覆盖直属下级成功、越级/非直属 D1 Repository Guard 409 和同级/上级授权拒绝 403。
- 等待下一轮 Product Worker 全量验收；该自动化不替代 M5 人工 UAT。


## 2026-12-27 角色授予与认证缓存边界全量验收通过

- Product Worker [#52107025836](https://github.com/yitao2/tasks-manager/actions/runs/52107025836) 通过管理员密码重置/首次改密 KDF fail-closed 响应单一 no-store 断言、动态路由安全响应头、账号/Session 与 D1 全量回归。
- Product Worker [#52108002406](https://github.com/yitao2/tasks-manager/actions/runs/52108002406) 通过主管/组长各自 Session 的逐级角色授予 API：直属下一层成功、越级/非直属 D1 Guard 409、无权角色 403。
- 自动化通过不关闭 M5 人工逐角色 UAT，也不解除真实 KDF、远程 D1、生产灾备与部署授权门禁。


## 2026-12-27 BLK-016 窗口解析器测试与并行验收通过

- 新增统计 API 窗口解析器 Rust 单测，覆盖默认 30 天、快捷 7/30/90 天、自定义 365/366 天、部分/混合参数和非法日期。
- Product Core #52109823653、Product Worker #52109826059、Auth Benchmark POC #52109828206 对代码 SHA `ea13507e442ec927efb69ba852b89d3727776d4f` 并行执行并全部 success。
- BLK-016 的决策、实现和自动化验收均关闭；真实匿名样本人工复算与远程 D1 容量不由合成测试替代。


## 2026-12-27 并行复核增量：代理授权错误分类与 M5 覆盖边界

### 代理授权重叠冲突错误分类

- 复核文件：`crates/task-worker/src/delegation_repository.rs`、`crates/identity-application/src/delegation_management.rs`、`crates/task-worker/Cargo.toml`。
- 当前仓储将 `db.batch(vec![insert, event]).await` 的执行错误统一映射为 `DelegationRepositoryError::Unavailable`；应用层将其映射为 `StorageUnavailable`。因此 migration 的重叠窗口约束可以阻止写入，但 API 可能把业务冲突返回为 503，而不是 409。
- Batch 中的 INSERT 与审计 INSERT 仍然保持同一原子批次；不能通过先插入、捕获冲突后另行写审计的方式修复，也不能将所有 D1/SQLite constraint 错误统统映射为 Conflict。
- **关闭证据：** Product Worker #779 [Run 52126743471](https://github.com/yitao2/tasks-manager/actions/runs/52126743471) 对 SHA `8b030f479fc03a31ca87a1f986aa1bb709f28567` 通过本地 Worker HTTP 对照：重叠 Team `task:manage` 请求返回 409 `delegation_conflict`；临时 D1 trigger 注入 `delegation.created` 审计写入失败时返回 503 `delegation_unavailable`，且失败 Batch 不留下代理记录。
- **当前状态：已关闭。** Rust 仓储使用 workers-rs 0.8.7 `D1Error::cause()` 读取底层 marker，并保留普通 D1 error → 503 的 fail-closed 路径；对应 Rustfmt / Worker 全量验收由 #779 完成。
- **关闭结论：** overlap marker → 409、普通 D1 审计写入故障 → 503，以及失败 Batch 原子回滚均有本地 Worker HTTP 运行时证据；M5-ORG-008 人工 UAT 仍待执行。

### M5 与认证验收状态再核对

- Session 签发失败 Cookie 清理已由 Product Worker #52032040106 对精确 SHA `5b4c83cab8a0ddfea613f933e0685b9f02c40437` 完成隔离 Worker Runtime HTTP 验收：Session INSERT 与创建审计 INSERT 两种 Batch 失败均为 503、无 Session/审计残留、无未持久化 Token Cookie；默认 Worker 测试路由为 404。此项不再列为待实现。
- 角色授予自动化已由 #52108002406 覆盖主管/组长独立 Session 的直属下一层成功、越级/非直属 D1 Guard 拒绝和无权角色拒绝；多层任务分配另由 #52116003141 覆盖管理员、经理、主管、组长。M5-ORG-003、M5-TASK-002 的人工状态仍为待执行。
- 认证 backlog 中的 KDF fail-closed HTTP、no-store、账号创建无半成品、管理员重置/首次改密拒绝路径有自动化证据；真实 KDF 选型/Workers Free 资源测量、真实凭据签发、真实登录与首次改密成功路径仍受 BLK-001/013 阻塞，不得以拒绝路径测试替代成功路径验收。
- M5 隔离矩阵的可执行人工用例仍待逐角色执行；真实员工 UAT、真实匿名业务样本双人复算、生产事故/灾备演练仍为授权阻塞。自动化证据不改变人工状态。

### 并行执行队列

1. 继续确认 worker 0.8.7 D1 错误载荷并准备精确 marker 分类修复；只有在本地 Rust 格式化与测试可执行时才修改/提交 Rust。
2. 并行复核代理授权创建/撤销的跨 Scope、失效成员、委派人原权限撤销、代理人禁用/归档和时间边界正反向测试是否均有独立证据。
3. 继续逐条检查 M5 剩余手工演练步骤与 UI/API 的实际错误路径，保持自动化/静态审查/人工状态分栏。
4. 整理匿名统计样本字段映射、脱敏校验和双人复算操作记录模板；未获批准样本前不读取生产数据。
5. 保持 KDF、远程 D1、生产灾备、部署和访问开放等授权门禁关闭；不因这些门禁暂停本地工作。


## 2026-12-27 代理授权与 Scope 成员生命周期第二轮源码审查（历史快照；错误分类已由 #779 关闭）

### 已确认的安全约束

- `0005_permission_delegations.sql` 的 `permission_delegations_validate_insert` trigger 在数据库写入时再次要求委派人和代理人均为 active 用户，且双方均为目标 Team/Project 的 active member；委派人还必须在相同 Scope 直接持有被委派权限。该约束与应用层授权快照形成双重检查，避免仅依赖先读后写的授权快照。
- `0010_organization_membership_management.sql` 的 Project 成员离队 trigger 会 append-only 记录相关代理撤销事件，并不可逆撤销该成员在该 Project Scope 的代理授权与直接角色；Team 离队 trigger 先级联结束其 Project memberships，再撤销 Team Scope 角色/代理。撤销记录保留 actor、时间和授权来源。
- `0013_organization_resource_lifecycle.sql` 将上述成员生命周期触发器纳入资源归档：Project 归档关闭其成员 Scope；Team 归档级联归档子 Project，再终止剩余 Team memberships。恢复资源不会自动恢复旧成员关系或旧角色/代理授权；重新加入需要新的显式成员操作。
- 以上 SQL 源码核对支持 M5-ORG-005 / M5-ORG-007 的权限撤销和不可复活规则；本轮属于源码静态审查，不新增人工验收结果。现有 migration/D1 回归证据继续按其精确 SHA 和 workflow 记录。

### 仍需保留的边界

- **当时的未证实边界已关闭：** Product Worker #779 已在 Wrangler local Worker Runtime 实测 `D1Error::cause()` 的 marker 分类：重叠授权 409 `delegation_conflict`；普通 `delegation.created` 审计 trigger 故障 503 `delegation_unavailable`；失败 Batch 无部分记录。不要再把该项列为开放技术卡点。
- Team/Project 成员移除、资源归档和重新加入的触发器逻辑已静态核对；仍需保持对应 D1/Worker 自动化、隔离人工操作、生产环境结果三类证据分开记录。

### 后续并行任务

1. **代理重叠错误分类已关闭**；剩余仅为 M5-ORG-008 隔离环境人工 UAT。
2. 继续核对账号 disable/enable 与 archive 的差异：临时禁用期间权限必须不可用；不可逆归档必须永久撤销 Session、成员、角色和代理授权。
3. 核对 Team/Project 归档、恢复与成员重新加入的自动化夹具是否同时断言旧代理事件、旧角色不可复活，以及新的显式授予才能恢复访问。
4. 不将本轮源码静态核对写成 M5 人工通过；M5-ORG-005、M5-ORG-007 等人工状态继续待执行。


## 2026-12-27 SSR 私有数据与响应缓存边界静态复核

- `crates/task-worker/src/ui.rs` 的共享 `render_page()` 只接收固定标题、描述、导航状态和可选 task_id；页面主体是静态壳，不在 SSR 阶段查询用户目录、任务详情、通知、Session Token 或凭据。普通业务页面通过后续 API 加载数据。
- `/admin/settings` 在页面层先验证 BusinessApi Session，再检查全局 `system:admin`；未认证、权限不足或认证存储失败均渲染无权页面，不读取设置数据。`/admin/users` 的 SSR 仅渲染静态入口，账号数据由 API 提供；已有 Worker smoke 验证普通成员读取全局账号目录返回 403。
- `SecurityHeaders` Worker Layer 对动态成功与错误响应统一覆盖单一 `Cache-Control: no-store`，并设置 nosniff、Referrer-Policy、X-Frame-Options、Permissions-Policy、COOP 和 CORP；Topcoat hashed assets 由 Assets `public/_headers` 处理，避免重复头。
- 当前 Worker smoke 已验证首页 SSR shell、受保护页面可返回静态页面、普通成员账号目录 403、pending Session 不可访问 BusinessApi、Session 查询不返回 token/token_hash，以及管理员重置/首次改密 KDF 503 响应恰好一个 no-store 且不签发 Cookie。
- **结论边界：** 源码静态审查支持“SSR 当前不输出私有业务数据”的结论；现有 smoke 不是针对所有页面/所有角色的 SSR 数据泄漏 fuzz 测试。认证 backlog 中的“页面无 SSR 私有数据泄露”保持待补完整负向断言；不得因静态审查而标记为全项自动化关闭。


## 2026-12-27 账号禁用/启用与终态归档语义复核（历史静态审查；自动化补测已由后续 Run 关闭）

- `D1AccountStatusRepository::change_status_atomic` 在同一 D1 Batch 中条件更新用户状态和 `auth_version`、写入审计并撤销该用户全部未过期 Session；SQL 不撤销其 Team/Project memberships、直接角色或代理授权。
- `D1AuthorizationRepository` 的直接与有效授权查询都要求当前用户为 active；代理授权有效性还要求委派人、代理人和双方 Scope 成员资格均有效。因此 disabled 用户不能访问业务 API，也不能作为有效委派来源；重新启用后，仍未到期且未撤销的原授权可重新生效，但旧 Session 已撤销，不会因启用而恢复。
- 终态 archive 路径与 disable 不同：归档 Batch 会撤销 Session、移除 Team/Project 成员关系、撤销对应 Scope 角色和代理授权并写入审计；归档用户不能通过 enable API 恢复。该差异符合“先禁用、再归档”的终态归档决策。
- 当前 Worker smoke 已覆盖禁用后旧 Session 失效、启用后旧 Session 仍失效，以及归档后 Session 失效；本轮源码审查确认数据库授权过滤与状态语义一致。
- **当时列出的待补断言已关闭：** 后续 Product Worker #779 [Run 52126743471](https://github.com/yitao2/tasks-manager/actions/runs/52126743471)，checkout SHA `8b030f479fc03a31ca87a1f986aa1bb709f28567`，完整 success。该 Run 的 `ui-smoke.sh` 已通过 disable/enable 的 Team/Project roles、双向 delegations、memberships 与 Session 快照；`browser-logout-smoke.mjs` 已通过 Chromium 终态归档、旧 Session 401、重复归档 409、四条代理撤销事件和任务/事件历史保留；归档 Batch 五类故障注入也通过。详细断言和自动化/人工验收边界见紧随其后的“账号生命周期自动化覆盖第三轮：验收关闭与人工 UAT 边界”。


## 2026-12-27 账号生命周期自动化覆盖第三轮：验收关闭与人工 UAT 边界

### 已关闭的自动化验收项（以精确 Run / SHA 为证据）

- **禁用期间授权失效、启用后授权恢复：** Product Worker #779 [Run 52126743471](https://github.com/yitao2/tasks-manager/actions/runs/52126743471)，checkout SHA `8b030f479fc03a31ca87a1f986aa1bb709f28567`，完整 success。该 Run 的 `crates/task-worker/scripts/ui-smoke.sh` 已包含独立的 Team/Project Scope 夹具：目标用户和 peer 具有双向 Team/Project memberships、直接 Scope roles 以及四条双向 delegations。禁用后快照断言 `auth_version=1`、Session 数量为 0、有效 Scope roles / delegations 为 0，而 memberships 保留 2 条、原始 delegations 保留 4 条；重新启用后断言 `auth_version=2`、Scope roles 恢复 2 项、有效 delegations 恢复 4 条，旧 Session 仍不可用。该结果证明临时禁用不删除授权事实，但权限在 disabled 状态下不生效。
- **账号终态归档 Chromium + D1 快照：** 同一 Product Worker #779 通过 `ui-smoke.sh` 调用 `browser-logout-smoke.mjs`，使用真实 Chromium 管理目录 UI 归档已禁用的合成账号。浏览器断言包括归档前状态、归档按钮、HTTP 200、归档目录显示、归档操作消失、重复归档返回 409 `archived_account_immutable`，以及原账号 Session 立即返回 401。归档后 D1 快照断言：`status=archived`、`auth_version=1`、活动 Session / membership / Scope role / delegation 均为 0，双向 delegation 撤销 4 条且有 4 条 `delegation.revoked` 事件，任务与任务事件各保留 1 条。
- **归档事务原子性和策略负向测试：** 同一 Run 的 `Verify terminal account archival D1 Batch ordering and rollback` 步骤通过；`crates/identity-domain/tests/test_account_archive_queries.py` 在该 checkout SHA 已包含审计写入失败、Task collaborator 审计失败、delegation event 失败、membership cleanup 失败、Scope role revoke 失败等 Batch 回滚注入，以及直属下级阻止归档、独立 archive permission、append-only 审计和重复归档冲突测试。
- **当前代码一致性复核：** 上述 `ui-smoke.sh` 关键 disable/enable 与 archive 快照断言均存在于 #779 的 checkout 版本；`browser-logout-smoke.mjs` 与 `test_account_archive_queries.py` 当前 blob 与 #779 checkout 完全一致。其后 `ui-smoke.sh` 有其他测试增量，但这组账户生命周期快照未被移除。

### 已关闭的自动化待补项

1. 原待补“禁用后有效权限清空、重新启用后未过期授权恢复、旧 Session 不恢复”——已由上述 #779 本地 D1/Worker smoke 关闭。
2. 原待补“账号归档后 Team/Project memberships、Scope roles、双向 delegations 的 D1 快照及撤销事件”——已由上述 #779 Chromium + D1 快照关闭。
3. 原待补“delegation event、membership cleanup、Scope role revoke 失败时整个归档 Batch 回滚”——已由上述 #779 及归档查询测试关闭。

### 仍保持开放的边界

- 自动化证据全部来自本地 Wrangler、隔离 D1、合成身份与 Chromium；不构成 Cloudflare 生产 D1、生产凭据、真实员工数据或生产部署验收。
- M5-ORG-005、M5-ORG-006、M5-ORG-007 的人工 UAT 仍待执行。角色用户现场操作、人工结果复核与签字不能由 CI 自动化替代。
- 归档仍遵循 BLK-035 方案 A：先禁用、调整在职直属下级，再做不可逆终态归档；不得归档最后一名有效 system_admin。KDF 生产门禁与远程部署门禁不因本项自动化通过而改变。

### 本轮结论

- **账号禁用/启用和账号终态归档的上述自动化测试已关闭**，证据为 Product Worker #779（Run ID 52126743471，SHA 8b030f4）和其执行的本地 D1 / Chromium / rollback tests。
- **人工 M5 UAT、生产环境验收仍开放**；不得把自动化通过描述为人工验收或生产通过。

## 2026-12-27 CI 触发策略复核与文档提交验收边界

- Product Core 的 main push 只监听 .github/ci/trigger-product-core 与自身 workflow 文件；PR 才监听 Cargo.toml、Cargo.lock、crates/**。Product Worker 的 main push 只监听 .github/ci/trigger-worker-product-check 与自身 workflow 文件；PR 才监听 Worker/Domain/Application 源码、迁移和配置。Auth Benchmark main push 只监听其 POC 目录与自身 workflow。
- 因此本轮仅修改 docs/** 的提交不会触发产品构建；这符合“文档更新不重复跑完整 Worker/Core，运行时代码或测试脚本变化时再验收”的约定。Product Worker 成功后的 npm lockfile 持久化工作流只监听成功的 main push/workflow_dispatch，不会由文档提交启动。
- 本轮四份文档提交后未发现由这些 SHA 触发的 Product Core、Product Worker 或 Auth Benchmark push run；没有把历史成功 Run 冒充本轮提交验收。
- 本轮没有修改 CI workflow、产品运行时代码或测试脚本。后续若补充账号生命周期 D1/Worker 测试，测试脚本改动会触发对应 Worker 验收；若修改共享 Rust crate 则按实际路径触发 Core/Worker 对应轨道。


## 2026-12-27 匿名统计复算样本结构与脱敏边界复核

- scripts/validate_analytics_sample.py 采用严格 CSV 文件/列 allowlist：users 仅保留伪名 user_key 与 account_status；tasks 不包含 title、description、自由文本工作内容或姓名/邮箱；task_events 不包含 reason；task_updates 只保留进度数值、阻塞布尔值与时间；scope_memberships 使用伪名 Scope 和权限键。未知列、重复列、未标头额外列、非伪名 ID、非法时间、孤儿引用、重复事件序号和不一致成员关系均拒绝。
- 任务事件的当前领域生成器 derive_task_events 对 old_value/new_value 使用受控状态、assignee ID、progress、due_date 值；用户填写的 reason 不进入样本 schema。此处属于源码结构审查，不代表任意手工构造的 CSV 已被自动检测所有字段值中的个人信息。
- crates/task-domain/tests/test_analytics_sample_validator.py 提供 9 项独立 Python unittest：合法样本、PII 额外列、孤儿事件、重复事件序号、非 UTC 时间、协作者成员资格、Project 父 Team 成员资格、无表头额外列、通知孤儿引用。历史 Product Core #51979925456/#51981103018 已记录该 9 项校验器测试通过。
- 校验器成功输出仅报告各类行数，不输出样本行值或伪名 ID。样本目录必须来自获批的脱敏导出，不应把校验器通过视为源数据脱敏流程本身已获批准。
- **当前仍缺少的不是校验器代码，而是获批的匿名真实业务样本和第二复核人。** 获批前不读取生产数据；拿到样本后先运行严格校验，再由两人分别按冻结公式独立复算个人/Team/Project 汇总和时间趋势，记录差异与签字。


## 2026-12-27 并行执行：代理冲突分类与账号归档事务回滚补测

### 已实施，等待自动化验收

- 按仓库锁定的 `worker = 0.8.7` 源码核实：D1 Batch Promise rejection 被转换为 `worker::Error::D1(D1Error)`；该版本公开 `D1Error::cause() -> String`，从底层 JS Error cause 读取 D1 详细错误。
- `D1DelegationRepository::create_delegation_atomic` 现在只在 D1 cause 包含 migration 0007 的固定 marker `delegation time window overlaps an existing grant` 时映射为 `DelegationRepositoryError::Conflict`（API 409）。其他 D1 error variant、未知 cause、普通约束错误仍映射为 `Unavailable`（API 503），没有把所有 constraint error 泛化为业务冲突。
- 新增纯分类器单测：固定 marker 正例、带 D1 前缀正例、普通约束错误、存储不可用和不完整 marker 负例。
- 账号归档 Python migration 测试新增 delegation event、membership cleanup、Scope role revoke 三个失败注入；每项统一断言完整事务回滚，测试目标包含双向 Team/Project delegations、角色、成员、Session、审计和任务历史。
- 以上代码和测试已进入本次待提交变更集；Worker CI 通过后才能将其状态更新为自动化通过。D1 cause 在实际 Workers Runtime 中的精确字符串仍需由隔离 Worker HTTP 回归确认；若运行时返回未知 cause，当前实现安全退回 503。

### 后续仍需并发推进

1. 在隔离 Worker HTTP 路由上验证重叠代理请求返回 409，且非重叠的 D1 Batch 故障返回 503；若当前 smoke 无合适注入点，新增仅测试构建可用的 D1 故障注入，不进入默认/生产 Wasm。
2. 为 disable/enable 账号夹具补充真实 Team/Project membership、Scope role、双向 delegation，断言禁用时授权失效、重新启用后未过期授权按规则恢复而旧 Session 不恢复。
3. 为账号归档 Chromium 旅程增加归档后 D1 membership/role/delegation/event 快照，独立于当前 SQL migration 回滚测试。


## 2026-12-27 账号生命周期 Worker smoke 夹具补强（等待本轮 CI）

- `crates/task-worker/scripts/ui-smoke.sh` 已扩展两组独立账号生命周期 Scope fixture：禁用/启用目标和归档目标各自拥有 Team、Project membership、Team Manager/Project Leader 直接角色，以及双方互为 delegator/delegatee 的 Team/Project 有效代理授权。
- 禁用后快照现在同时断言有效 Scope 角色和有效代理授权为 0，而 membership 与 delegation 记录仍保留；启用后断言原有未撤销授权恢复有效，但旧 Session 仍为 401。
- 归档目标先以 active 身份建立合法成员/角色/代理关系，再转为 disabled；归档后 D1 快照断言 Team/Project memberships inactive、Scope roles revoked、双向代理全部 revoked、每条代理有撤销事件，并保留任务与任务事件历史。
- 该改动补足此前两个明确的 smoke 证据缺口；脚本及 Worker CI 未通过前仍标记为待验收。SQLite migration 失败注入、Worker HTTP/Chromium 快照是不同层级证据，不能互相替代。


## 2026-12-27 代理冲突 Worker HTTP 故障分类回归（等待 CI）

- `ui-smoke.sh` 继续增加两条真实 local Worker HTTP 路径：重叠的 Team `task:manage` 代理创建必须返回 409 `delegation_conflict`；通过临时 D1 trigger 制造 `delegation.created` 审计写入失败，必须返回 503 `delegation_unavailable`。
- 503 场景还检查 D1 Batch 回滚，不允许留下权限代理记录。测试用目标账号重新启用后签发的合成 Session，不走真实密码登录，也不改变 `WorkerKdfGate`。
- 请求窗口预留 60 秒启动裕量，避免 HTTP 调用因时间推进而误触发 starts_at 校验。
- 该项用于确认 worker 0.8.7 `D1Error::cause()` 在 Wrangler local Worker Runtime 中的真实载荷；本轮 Worker workflow 通过前保持待验收。


## 2026-12-27 Worker #775 账号生命周期 smoke 失败分析与修正

- Product Worker #775 在 `ui-smoke.sh` 的禁用后快照断言失败；HTTP 禁用、Session 撤销和账号状态均符合预期，失败发生在新加的测试快照口径。
- 首版快照把该用户在既有通知测试 Team 中的成员关系也计入，实际 active membership 为 3，而测试错误地期望只统计新建生命周期 Scope 的 2 条；首版 Scope role 子查询也未把账号 active 状态纳入过滤，因而把仍保留但在 disabled 状态下不可生效的角色误计为有效角色。
- 已修正为仅统计专用 Team/Project ID，并在有效 Scope role 子查询中连接 `users.status='active'`；启用后使用同一口径验证原角色/代理恢复。不是产品行为缺陷，不应删除既有通知测试成员关系。
- 修正后的完整 Worker 回归由后续 Run 执行；在成功前仍保持待验收。


## 2026-12-27 Worker #777 运行时错误分类结果与归档前快照修正

- #777 已实际执行两条新代理 HTTP 对照：重叠 Team `task:manage` 请求返回 409；D1 Batch 中 `delegation.created` 事件写入被临时 trigger 拒绝时返回 503。该运行时证据确认 worker 0.8.7 的 D1 cause marker 分类按预期工作，普通 D1 错误未被误报为业务冲突。
- 同轮账号禁用/启用授权快照、旧 Session 不恢复均已通过。
- #777 随后在 Chromium 归档前快照断言失败：查询已扩展出 Team/Project membership、Scope roles、双向 delegation 和任务历史，但 expected 对象仍保留旧的四字段结构。实际 D1 快照为 disabled、1 个未撤销 Session、2 个成员关系、2 个 Scope 角色、4 条未撤销双向代理、0 条撤销事件、1 个任务及 1 条任务事件；数据符合归档前预期。
- 已将归档前断言同步扩展为完整快照，下一轮 Worker CI 将继续验证浏览器归档后状态。该失败是测试 expected 未同步，不是产品行为异常。


## 2026-12-27 归档后快照查询与断言同步修正

- 复核 #777 归档前快照断言时发现，归档后的 SQL 查询仍是旧四字段，而 expected 已扩展为完整授权/历史快照。已将归档后查询同步扩展为 membership、Scope role、delegation、撤销事件、任务及任务事件字段，确保归档前后可作一致对照。
- 此修正属于测试 SQL 查询/断言同步；后续 Worker Run 需实际完成 Chromium 归档并验证最终快照，之前任何静态审查均不能关闭归档 E2E 项。


## 2026-12-27 Product Worker #52126743471 账号生命周期与代理错误分类验收通过

- Product Worker [#52126743471](https://github.com/yitao2/tasks-manager/actions/runs/52126743471) 对 main SHA `8b030f479fc03a31ca87a1f986aa1bb709f28567` 完整 success。Rustfmt、正式/隔离 Worker Wasm、Clippy、原生 Worker adapter tests、依赖审计、Age/Wrangler local D1 备份恢复、Topcoat artifact、SSR/Chromium、Session 故障注入、专项 D1 测试、fresh migrations 与 ledger 均通过。
- `ui-smoke.sh` 通过：禁用账号时有效 Team/Project Scope 角色和双向代理授权失效，原成员/角色/代理记录保留；重新启用后原授权恢复，旧 Session 仍 401。
- 同一 smoke 通过终态账号归档 Chromium 旅程：归档后 Session、Team/Project memberships、Scope roles 和双向 delegations 均撤销，4 条 `delegation.revoked` 事件存在，任务及任务事件历史保留。
- 代理错误分类的 Worker HTTP 对照通过：overlap marker → 409 `delegation_conflict`；普通 D1 审计事件写入失败 → 503 `delegation_unavailable`，失败 Batch 不留下代理记录。
- 账号归档 Python migration 回归新增 3 类事务失败注入（代理事件、成员清理、Scope 角色撤销），全部随本轮 Worker 专项检查通过。以上均为本地/隔离环境自动化证据，不代表人工 UAT 或生产验收。
- 后续仍需执行 M5 隔离人工演练、等待获批匿名业务样本及第二复核人完成统计复算；生产 KDF/真实认证、远程 D1、生产灾备、部署和员工 UAT 仍受独立授权门禁限制。


## 2026-12-27 统计参考复算器独立性补强（等待 Core/Worker CI）

- 复核 `reference_time_metrics` 发现个人统计参考计算器只按 `assignee_id` 选任务，而产品 SQL 的个人可见集合同时包含 assignee 与 task collaborator。此前测试夹具没有协作者独有任务，未暴露此差异。
- 已将个人参考任务集改为从原始任务/协作关系独立构造，并在个人统计测试中新增一条“由他人负责、当前用户仅作为 observer”的任务及其创建事件，复算预期同时覆盖 due-soon、created、stale 指标。
- 该变更只增强测试参考模型，不改变产品 SQL 或 API。等待 Product Core/Worker 双轨对精确 SHA 验收。


## 2026-12-27 并行验收：统计参考复算器与账号生命周期（Core #601 / Worker #780）

- Product Core [#52128217485](https://github.com/yitao2/tasks-manager/actions/runs/52128217485) 与 Product Worker [#52128217461](https://github.com/yitao2/tasks-manager/actions/runs/52128217461) 对 main SHA `173fa9217e76abbe24dcdad5023b0872ff80f691` 均完整 success。
- 统计个人时间指标的独立 Python 参考计算器已补齐协作者/observer 可见任务；新增合成任务由他人负责、当前用户仅作为 observer，验证 created、due-soon、stale 等指标，Core/Worker 双轨通过。
- Worker 同轮再次通过账号禁用/启用授权失效与恢复、旧 Session 不恢复、终态归档完整快照、代理 409/503 对照、归档事务回滚、D1 fresh migrations/ledger。
- 真实匿名业务样本双人复算仍待授权样本与第二复核人；不使用合成 fixture 冒充真实业务数据。


## 2026-12-27 并发复核：员工任务列表口径与资源恢复权限契约校准

- 对照 `task_list.sql` 与 `test_task_list_scope.py`，确认“仅看我的任务”不仅包含负责人/创建者，也包含显式 collaborator/observer；并且协作者仍受 Team/Project active membership 约束。员工 Quickstart 已修正文案，避免误导用户认为协作者任务不会进入本人任务列表。
- 对照 `OrganizationResourceService::restore_project`、D1 `restore_project_atomic`、资源生命周期 Chromium smoke 和 M5 矩阵，确认 Project archive 会永久撤销旧 Project Scope 角色；Project restore 的实际授权边界为 system_admin 或所属 active Team 的 team_manager，而非历史 project_leader。Spec 已修正，避免将不可恢复的历史 Project 角色描述为恢复权限。
- Team/Project CRUD/API/UI 已实现，最新 Product Worker #52134545226 通过本地 Wrangler/隔离 D1/Chromium 回归；Spec 开头的历史“尚无 CRUD/API/UI”陈述已改为当前实现状态，并明确未部署到生产。
- 当前双轨 Core #52134545218 / Worker #52134545226 对 SHA `ab692c1131aa38d990eb7018755a459465b8bff4` 均通过。以上为源码/自动化契约核对与文档修订，不记作人工 UAT。


## 2026-12-27 Team 代理有效权限 SQL 回归补强（Core/Worker 双轨通过）

- `D1AuthorizationRepository::load_effective_snapshot` 的 Team/Project delegated grant 分支都会要求委派人与代理人账号 active、双方 Scope membership active、委派人仍直接持有相同权限、代理未撤销且当前时间处于授权窗口。
- 既有 Python migration 测试有 Project SQL 形状测试，但缺少 Team 分支的独立 SQL 形状回归。现新增 Team 有效授权测试，并覆盖过期、错误 Scope、委派人直接角色撤销、代理人 membership inactive、委派人/代理人账号禁用。Product Core #52134545218 与 Product Worker #52134545226 对 SHA `ab692c1131aa38d990eb7018755a459465b8bff4` 均通过。
- 同步修正应用服务 API 文档注释：撤销权限属于委派人（delegator）或系统管理员，不是代理人（delegatee）；代理人不能撤销授予自己的授权，既有 Worker 403 Chromium 旅程保持该契约。

## 2026-12-27 代理审计事件原子性与授权列表有效状态修复（Core/Worker 双轨通过）

- 复核 D1 Batch 代理创建/撤销时发现，手工在 Batch 第二条语句插入事件可能在条件更新无变化时误追加审计；不依赖未明确保证的跨 Batch 语句 `changes()` 读取。
- migration 0029 使用数据库触发器：授权 INSERT 自动追加 `delegation.created`；首次从未撤销转为已撤销时自动追加 `delegation.revoked`。撤销触发器识别成员退出/账号归档流程已先写入的同 actor/time 撤销事件，避免重复。审计写入失败会使原始写入/更新语句失败并回滚。
- 创建/撤销仓储使用单条 `INSERT ... RETURNING id` / `UPDATE ... RETURNING id` 确认主行是否实际变更，由数据库触发器在同一 SQL 语句事务内负责事件；不依赖跨 Batch 语句 `changes()`，也不把包含触发器写入的 D1 `meta.changes` 总数误当成主行数。Cloudflare D1 文档推荐条件写入使用 `UPDATE ... WHERE ... RETURNING`，且 `meta.changes` 采用 SQLite `sqlite3_total_changes()`。
- 同时修复 `GET /api/delegations` 的 `is_active` 语义：按当前时间、双方账号状态、双方 Scope membership、委派人当前直接权限和 Scope 状态计算实际有效性；无效但未撤销的记录在 UI 标记为“当前无效”。
- Product Core #52134545218 与 Product Worker #52134545226 对 SHA `ab692c1131aa38d990eb7018755a459465b8bff4` 均完整通过，包含完整 D1/Worker/Chromium 路径。该改动未访问远程或生产 D1。

## 2026-12-28 Session 签发失败 Cookie 清理自动化验收关闭

- Product Worker #727 [Run 52032040106](https://github.com/yitao2/tasks-manager/actions/runs/52032040106)，checkout SHA `5b4c83cab8a0ddfea613f933e0685b9f02c40437`，完整 Job success。步骤 `Test isolated Worker HTTP Session Cookie cleanup after D1 Batch failures`、`Verify Session issuance and session.created D1 atomicity` 均 success。隔离 Worker feature 直接调用生产 `start_and_persist_session()`，本地 D1 trigger 分别注入 Session INSERT 与 `session.created` audit INSERT 失败；两种 HTTP 响应均为 503 `session_issue_failed`，无 Session 行、无 session.created 审计残留、无未持久化的非空 `__Host-session` Cookie。默认 Worker 的同一路由也在独立本地 smoke 中断言 HTTP 404。当前 `session-cookie-failure-smoke.sh` 与 `session_test_api.rs` blob 与该验收 SHA 完全一致；本地 Worker/隔离 D1，不代表真实密码登录或生产 D1。
- 该项只关闭 Session helper / HTTP / 本地 D1 故障注入及默认 Worker 路由隔离的自动化测试。真实密码登录、真实 KDF、生产 D1 和生产凭据仍受独立门禁约束；不因本项通过而放行。

## 2026-12-28 KDF 本地 CI 当前校准（优先于旧快照）

- **Auth Benchmark POC #227：** [Run 52221891544](https://github.com/yitao2/tasks-manager/actions/runs/52221891544) 对代码 SHA `697cdfe5de16edd4624e425e89043f94403e2c31` 完整 success（18/18）。该轨道验证 Cargo 格式/native tests、Wasm Clippy、Worker Build、依赖审计、PBKDF2 Web Crypto reference vector 与本地 Worker smoke；不包含 Product Worker 单独运行的 Worker-name helper Node tests。
- **Product Worker #806：** [Run 52222052854](https://github.com/yitao2/tasks-manager/actions/runs/52222052854) checkout SHA `b6b5b6eca4d64ae9cd3b11efb5c03a529c869029`，失败于 `Test isolated KDF benchmark Worker name helper`。44 个 Worker native tests 已通过；失败原因是两条测试 fixture 仍使用旧命名格式：成功断言漏掉 `-2-`，重复 base name 负向用例也漏掉 Run Attempt，导致在检查重复 base name 前先被白名单拒绝。不是 Rust Worker 实现错误，没有执行 Cloudflare API 或 Remote Dev。
- **本次修复：** 成功期望改为 `teamwork-auth-benchmark-<Run ID>-<Run Attempt>-argon2id`；重复 base name fixture 使用合法 Run Attempt；新增缺少 Run Attempt 必须被白名单拒绝的负向断言。此提交同时更新 Product Worker trigger marker，并触发 Auth Benchmark POC 和 Product Worker 在相同新 SHA 上并行验收。
- **远程执行状态：** Remote KDF Run #126 [52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 在脚本解析阶段失败，未启动 Wrangler Remote Dev；没有 Cloudflare KDF 请求或 Analytics 数据。后续尚无成功的远程 KDF 测量。
- **安全门禁：** `WorkerKdfGate` 继续 fail closed；生产登录、Session 签发、初始凭据、改密、重置仍不得放行。新 SHA 的 Cloudflare Remote Dev 必须在本地 CI 全绿后由用户重新进行准确 SHA 的单次授权。不得部署、迁移远程 D1 或开放公网入口。

## 2026-12-28 KDF 当前执行状态与人工门禁

- ca05ebd 的 Product Worker #52205233676 失败于 Rustfmt，KDF feature build 与 Worker Runtime smoke 未运行；Rustfmt 已在 main 修复，当前 main 精确 SHA 尚未取得对应 CI 证据。
- 用户现在需要做的第一步是手动启动 TeamWork - Product Worker 的 workflow_dispatch（branch=main）。这只运行本地/隔离自动化，不接触 Cloudflare 远程资源。
- Remote KDF workflow 已收敛为 Argon2id/PBKDF2 两候选，每项 541 请求；请求响应与 Preview Analytics CPU/内存缺失或超阈值均失败关闭。scrypt 不远程做 128 MiB OOM 测试。
- 只有 Product Worker 精确 SHA 通过、远程工作流可执行条件复核后，用户才需要创建 Cloudflare API Token 并写入 GitHub Actions Secrets，然后单次手动启动 Remote Dev；confirm_remote_test=true、confirm_deploy=false。
- 不使用 TinyFish、不购买付费计划；若 Cloudflare Free 下候选都不满足安全基线，不降低 KDF 参数，继续 fail closed 并评估免费身份提供方/认证替代架构。
- 后续独立门禁：M5 隔离环境人工角色验收；公司批准的匿名业务样本与第二复核人；生产 D1 Time Travel/外部加密备份介质/恢复演练；远程 D1、生产部署和访问开放的逐项授权。

## 2026-12-29 B 部分认证与 KDF 审查

- 已审查登录限流与账号枚举防护、Session 签发与 Cookie 失败清理、首次/主动改密、管理员密码重置、D1 原子 Batch、auth_version 并发约束、生产 KDF Gate 与 PBKDF2 候选。
- 静态审查未发现需立即修复的认证授权或事务缺陷；已将审查范围、结论和未关闭门禁同步至认证验收清单与 KDF Runbook。
- 下一步串行关键路径：准确 SHA 单次授权 → Remote Dev 资源测量 → 算法/参数安全评审 → 生产适配器接入 → 真实 Worker Runtime 认证 E2E。任何一步未通过，WorkerKdfGate 不得解除。
- 本轮未运行 Remote Dev、未触达远程 D1/生产环境，未使用真实员工凭据。


## 2026-12-29 Remote KDF #127 失败诊断修复状态

- Run #127 [52388455644](https://github.com/yitao2/tasks-manager/actions/runs/52388455644) 使用 SHA `58b29fbef2a9f439c78800573c70789e368efa21`。本地构建、测试和 Analytics 预检通过，但 Wrangler Remote Dev 在本地代理就绪前退出；没有 KDF 请求、CPU/内存/并发或 Analytics 有效样本，不能用于算法选型。
- 旧脚本只检查 `setsid` launcher PID，未可靠记录 session leader PID 与退出码；失败路径也没有安全保留诊断日志。因此目前不能把失败归因于 Cloudflare Token 权限或 Wrangler 兼容性。
- 新实现让 session leader 写出 PID，使用 `setsid --wait` 获取退出状态；失败时清理整个进程组并记录每个算法的 status。原始 Wrangler 日志只留在 Runner 临时目录，URL、Bearer 凭据、Token 和 Account ID 脱敏后才输出/上传。
- 回归 harness 固定验证 1,082 请求矩阵，并注入 HTTP 503、Wrangler 提前退出（退出码 37）、就绪超时、脱敏和进程清理；本地 CI 需实际通过后才能关闭脚本修复项。远程失败不改变 `WorkerKdfGate` fail closed 状态。
- 本批次不触发 Remote Dev，不部署、不迁移 D1、不开放公网入口。新 SHA 的本地 CI 通过后，仍需用户重新手动启动一次 Remote KDF workflow；Run #127 授权不延伸至新 SHA。


## 2026-12-29 远程进程树收尾补强

- 进程清理按 session/PGID 终止整个进程组，即使最初的 Wrangler leader 已退出也不会跳过仍存活的后代进程。
- 本地 stub harness 在 Wrangler 模拟启动失败时额外派生后台子进程，断言退出码保留、敏感日志脱敏且遗留子进程被回收；该回归由 Auth Benchmark POC CI 自动执行。


## 2026-12-29 B / M5 阶段 A 并行推进边界

- B 阶段中非 KDF 的认证审查、Session/授权重验和 Workers Free 测量材料准备不依赖 Remote Dev，可继续并行执行。
- Remote KDF 真实测量、算法/参数审批、生产 KDF 接入和真实密码认证成功路径组成独立串行门禁；只有本地 CI 通过、测量方案与资源清理准备完成后，才向用户申请针对准确 main SHA 的一次性远程测量授权。
- M5 阶段 A 的 22 项本地/隔离人工用例可与 B 的非 KDF 工作并行，不等待 KDF 远程授权。pending/KDF-gated 身份只用于验证界面和 fail-closed 拒绝；不得将其记为密码登录成功。
- Windows 操作者使用 `docs/M5-WINDOWS-WSL2-RUNBOOK.md` 在 WSL2 Ubuntu/WSLg 中运行现有隔离入口；人工结果逐项写入 M5 矩阵，不以 CI 绿灯代替人工验收。


## 2026-12-29 B 阶段授权点与 A 阶段并行

- M5 阶段 A 的 22 项本地/隔离人工验收可立即开始，不需要 Remote KDF 授权。
- B 非 KDF：Session/授权重验、认证用例补测、Workers Free 测量材料准备持续并行。
- Remote KDF 一次性授权安排在 Auth Benchmark 失败诊断回归和最新同 SHA Core/Worker 全部通过后立即提出；不等待 22 项 M5 完成。
- 授权对象仅为一次性 Remote Dev KDF 资源测量，workflow 输入 `confirm_remote_test=true`、`confirm_deploy=false`；远程 D1、生产部署、入口开放和真实员工试用均不包含在内。
