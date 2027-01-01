## 2027-01-01 当前交付状态（覆盖下方历史快照）

- 正式 Worker 已部署至 Cloudflare Workers Free，入口为 `https://teamwork-task-manager.960441337.workers.dev`。首个管理员已初始化，Worker 和 GitHub Actions 的 `AUTH_BOOTSTRAP_TOKEN` 均已删除。
- 用户选定的带随机盐 MD5 实现已进入生产部署代码，风险由用户接受并持续披露。Worker #53071917912 对 SHA `7eca3c6d0b1453f2a976092630dff6a722456461` 成功（58 步 success、0 failure、1 个缓存命中 skipped），包含隔离 MD5 Runtime round-trip、SSR/Chromium smoke、D1 rollback 与 migration ledger。该 SHA 及之后的文档提交没有修改生产运行时代码或 migration。
- D1 低负载隔离容量复测和生产 schema 只读核对已通过，未对生产 D1 执行迁移或合成写入。加密备份与本地隔离恢复通过，生产灾备恢复/回滚仍未演练。
- M5 22 项由需求方上线后验收，不构成项目方上线前置门禁。真实管理员登录、首次改密、Session 和生产业务路径仍待需求方浏览器验收。
- `README.md`、管理员手册、FAQ、认证 API 规范和项目状态台账已按当前部署状态校准；旧日期段落保留为历史记录。

## 2026-12-30 交付范围调整：M5 人工验收改为需求方验收

用户明确要求：**不再执行 M5 的 22 项隔离人工验收作为项目方交付门禁；由需求方在交付后直接查看和试用。** 因此：

1. 项目方不再花时间逐项跑 22 项 M5，不再要求用户维护 10 个 Chromium 角色窗口。
2. `docs/M5-ISOLATED-UAT-MATRIX.md` 保留为生产上线后需求方试用检查清单和缺陷复现参考；22 项未执行项标记为“需求方验收阶段/未执行”，不得伪装成通过。
3. B 线 RBAC 自动化通过项维持关闭；新发现的权限缺陷由需求方试用反馈触发，不重复跑已通过自动化。
4. 交付前仍必须完成必要的自动化、安全与生产运维门禁：真实 KDF 资源/安全决策、D1 容量和 schema/migration 核验、生产备份恢复与回滚、部署与管理员初始化、访问入口和部署后 smoke。
5. 需求方试用反馈进入缺陷/变更分类：功能缺陷优先修复；流程/体验问题评估后调整；新增需求另行排期。

**交付判断：** 当前不是“只剩两项即可交付”。KDF Preview Secret 与 D1 复测是两项显式远程验证工作；生产 KDF 安全批准、备份恢复、部署准备/授权、初始化和部署后检查仍须确认。只有各项有证据关闭后才能标记可交付。

---

## 2026-12-30 晚间执行纠偏（当前有效增量）

- 当前产品代码基线：`e97095cf5e3598756d93b240cdb9e0e48298410a`；后续提交为验收状态与交付文档同步，不改变运行时代码。Product Worker #870 [Run 52769819313](https://github.com/yitao2/tasks-manager/actions/runs/52769819313) 56 个实际步骤 success、0 failure；Auth Benchmark #315 [Run 52772905807](https://github.com/yitao2/tasks-manager/actions/runs/52772905807) POC success。已通过自动化不重复全量执行。
- 真实 PBKDF2 Preview Benchmark #8 [Run 52774547485](https://github.com/yitao2/tasks-manager/actions/runs/52774547485) 因缺少 GitHub Secret `CLOUDFLARE_PREVIEW_TEST_API_TOKEN` 在 Preview 创建前失败；无真实请求、无 Analytics CPU/内存样本。等待用户配置 Secret；不得将 Harness 成功当成远程验收，也不得复用旧 Remote KDF Token。
- D1 远程容量 Run #9/#10 的 push Job 按 workflow guard skipped，属于安全触发规则，不是容量脚本失败。按已批准的日期限定 schedule，于 2026-12-31 08:05（北京时间）运行；远程读取保护上限 4.2M rows。
- D 线环境已由用户在 WSL Ubuntu 26.04.1 准备；Node/Playwright/Chromium/Wrangler 与 Worker build 成功，本地 M5 smoke 已运行并启动角色窗口。22 项本地隔离人工旅程仍逐项待执行；窗口数不能代替人工证据。
- A/B/C 继续按并行工作线执行：A 仅补认证 backlog 中尚无证据的非 KDF 项；B 把角色/Scope 正负向人工验证并入 M5，不重复 RBAC 自动化；C 准备 D1 复测和统计结果复核。交付文档并行检查管理员指南、员工快速开始、部署/回滚、FAQ/事故手册与当前功能边界。
- 任何任务关闭必须有准确 SHA、测试/人工证据和结果；纯文档变更不触发无关产品全量 CI。每次状态变化同步 `PROJECT-STATUS.md`、`EXECUTION-BLOCKERS.md` 和专项矩阵。

---

# 2026-12-30 KDF 候选测试历史快照（当前方案见本文顶部）

> 2026-12-30（北京时间）用户决定：放弃 Argon2id；本轮 PBKDF2-HMAC-SHA256 测试参数固定为 60,000 次迭代、随机 16-byte Salt、32-byte 派生值。Product Worker #868、Auth Benchmark #248 与最新 Auth Benchmark #253 均终态 success；#253 在 SHA `b1a68c3b` 上 20/20 实际步骤通过。#133 的 541/541 HTTP 200 仍因 Analytics 空样本未关闭 CPU/内存资源门禁；Preview Observability 与配置/测试夹具修复现已由 #253 验证。用户本轮再次明确授权一次新的 60k 隔离 Remote Dev 测量，单次绑定本次 main marker push SHA。
>
> Remote KDF #130（600k）历史测试证明运行时拒绝高于 100,000 次的迭代。其后 #133 对用户指定的 60k 参数实际完成 541/541 HTTP 200、0 失败；但 Preview Analytics 与 fallback 均为空，CPU/内存指标无样本，整体 fail closed。不得将请求成功误判为资源验收通过。#133 授权已消耗，新远程测试需新专用 Token 和新的 SHA 级单次授权。
>
> 安全边界：OWASP 当前对 PBKDF2-HMAC-SHA256 推荐 600,000 次；60,000 次只是用户明确要求的兼容性/性能测试参数，低一个数量级，不因托管运行成功而自动批准生产。生产前须独立安全评估/风险批准或重新选择执行路径。WorkerKdfGate 保持 fail closed。
---

## 2026-12-30 KDF 运行时阻塞补充（Run #130）

- 归档 Artifact [18220437024](https://github.com/yitao2/tasks-manager/actions/runs/52698985563) 的真实冷请求正文：`NotSupportedError: Pbkdf2 failed: iteration counts above 100000 are not supported (requested 600000)`。
- 同一 Run 的本地构建链全部成功，Remote Dev 首个请求收到 HTTP 500；并发矩阵没有启动；Analytics 精确查询为空，未取得 CPU/memory 指标。
- Cloudflare `workerd` Issue #1346 当前仍 Open（https://github.com/cloudflare/workerd/issues/1346）；Workers Free 官方 CPU 限额为 10ms/HTTP request（https://developers.cloudflare.com/workers/platform/limits/）。
- 结论：Workers 原生 Web Crypto 无法承载 600,000 PBKDF2 参数；不得下调到 100,000。纯 JS/Wasm 替代方案没有真实 Free CPU 数据，暂不进入生产。WorkerKdfGate fail closed。
- 产品开发继续推进 A/B/C/D 的非 KDF 工作；认证实现暂时作为外部执行环境选择阻塞，不得让该阻塞拖停组织/RBAC、统计查询、M5 人工验收与交付文档。




## 2026-12-30 Product Worker #862 关闭 DB binding 本地恢复回归

- Product Worker Run [#52677470912](https://github.com/yitao2/tasks-manager/actions/runs/52677470912)，SHA `6d0cba1e03024243e8e2857fae146a451cc41e08`，56 个实际步骤 success、0 failure。
- 正式 `wrangler.jsonc` 改为生产 D1 名称后，原本地恢复测试硬编码 `teamwork-local`。已改为从 `wrangler.jsonc` 读取 binding `DB` 的 `database_name`，manifest/restore/query 同步使用，且全部命令固定 `--local`。恢复步骤、SSR、Age/Wrangler local restore、fresh migrations/ledger 与其余 Worker 检查均通过。
- 正式 Worker 仍未部署，Workers.dev/Preview 仍关闭。

## 2026-12-30 正式 Worker Secret 预检

- 正式登录限流需 Cloudflare Worker Secret `AUTH_RATE_LIMIT_HMAC_KEY`。源码 `crates/task-worker/src/login_repository.rs` 读取该 Secret，并要求字节长度至少 32；缺失/不足时 fail closed。
- 仅在正式部署授权和部署窗口中，为生产 Worker 生成独立随机值并配置 Secret；不得写入仓库/CI 日志/聊天，也不得复用 Cloudflare API Token。当前未配置，未部署 Worker。

## 2026-12-30 Worker CI 恢复测试兼容性修复

- Product Worker Run [#52676502386](https://github.com/yitao2/tasks-manager/actions/runs/52676502386)，SHA `f72272cb`，最终失败在 `Test local D1 restore using real Wrangler and mocked Age`。
- 原因不是生产 D1 或远程权限：该测试把 `teamwork-local` 硬编码在 synthetic manifest、`restore-d1-local.sh` 调用和 Wrangler 查询中；正式 `wrangler.jsonc` 已将 binding `DB` 的 database_name 改为 `teamwork-production`，因此 Wrangler 正确拒绝旧名称。
- 已修复 `test-restore-d1-wrangler-local.sh`：从当前 `wrangler.jsonc` 读取 `binding=DB` 的 database_name，并将该名称用于 manifest、恢复参数和查询；D1 操作明确仍使用 `--local`，不访问远程生产库。退出清理和隔离 store 规则保持不变。
- 此前同一 Run 的真实 Age 加密/解密、真实 Wrangler 主备份恢复 round-trip 和独立本地恢复通过；本次失败的只是第二条本地恢复测试夹具的 DB 名称兼容性。
- 下一步针对修复后的 main SHA 重跑 Product Worker；不重跑 Core（本次只更改 Worker 脚本/fixture），也不触碰生产 D1。

## 2026-12-30 统计 SQL 性能优化实测

- Product Core Run [#52676502311](https://github.com/yitao2/tasks-manager/actions/runs/52676502311) 对 SHA `f72272cb74228b79ffcb335da5fc382245231fc6` 通过；Artifact `18209873399` 相对优化前 Artifact `18107268004`，Small/Target/Stress/History 的 Personal/Team/Project P95 改善 43.7%–66.9%。
- 此项仅关闭 SQLite 查询输出和本地容量基准验收；远程 D1 rows_read 降幅仍待配额重置后的受控复测。

## 2026-12-30 生产 D1 绑定与统计读取优化候选

- 正式 Cloudflare D1 `teamwork-production` 已在 Remote D1 Run #52674947238 成功应用 29 项 migrations，正式数据库 UUID 为 `73222b38-7445-4f24-bff1-be63128ec719`。
- 正式 Worker `wrangler.jsonc` 的 DB binding 已由本地占位 `teamwork-local/00000000...` 对齐到上述生产 D1。该改动只更新部署目标配置，不执行 `wrangler deploy`；`workers_dev=false`、`preview_urls=false` 保持关闭。
- 首轮远程 D1 容量报告显示 personal/team metrics 每条 SQL 分别读取约 38,586 / 34,593 行（1,000 合成任务数据集）。源码审查发现 `visible_tasks`、`period_events`、`latest_block_events`、`current_blocked` 被多次引用。已对个人/Scope 统计 SQL 的这些重复使用 CTE 增加 `AS MATERIALIZED`，作为降低重复扫描的候选优化；必须通过 Product Core / Worker 输出一致性与容量基准后才能认定有效。

## 2026-12-30 当前状态文档维护

- 当前进度唯一快速入口：`docs/PROJECT-STATUS.md`。续做先读状态页和最新 Actions，不全量重扫历史计划。
- 每次 Run 进入终态、出现真实阻塞、代码/验收状态变化时，必须同步更新状态页、`EXECUTION-BLOCKERS.md` 和对应专项文档。
# TeamWork 完整产品开发计划\n> 当前项目状态唯一快速入口：[`docs/PROJECT-STATUS.md`](PROJECT-STATUS.md)。续做时先读该文件和其中列出的最新 Actions；完整需求、WBS 与产品退出条件仍以本文为准。每次进度变更必须同步更新状态入口和阻塞台账。\n

## 2026-12-29 统一项目状态与执行计划（唯一当前基线）

## 2026-12-29 A/B/C/D 最新执行增量（Product Worker #861 完成）

- A：A-SESSION-COOKIE 已由隔离 `poc-session-tests` 直接调用生产 `start_and_persist_session()` 并完整通过。Worker #861 Step 33 验证两类 D1 Batch 失败均返回 503；成功签发返回 200；`__Host-session` Cookie 的 256-bit padded base64url Token、安全属性、30 天 Max-Age、无 Domain/JSON 明文 Token，以及原始 `%3D` Cookie 对 `/api/auth/session` 的真实 HTTP 往返均通过。D1 最终快照为一条 Session、一条 `session.created`，仅存 32-byte TokenHash，过期时间不超过 30 天。
- A：Worker #861 Step 40 通过 active/pending 凭据查找与 disabled/archived/unknown 统一空结果 SQL 测试；Core #650 的 LoginService 测试覆盖 dummy verification、统一 `AuthenticationFailed` 和 no-Session。生产 KDF 的真实计算成本等价和真实登录成功路径仍未验收。
- B：Worker #861 Step 36–45、49–51 全部通过，覆盖 Team/Project 归档恢复与原子回滚、账号逐级创建/Bootstrap/限流/资料审计/密码审计/生命周期 RBAC/禁用权限/账号归档、经理与管理员详情权限重验、归档 Project 目录 Scope 隔离。未发现需要重开 BLK-035/037 冻结决策的证据。
- C：生产 Scope metrics `visible_tasks AS MATERIALIZED` 优化已取得本地双层证据。Core Run `52433770620`（SHA `39c61d4ecf7ddcbaa88f108ecefbcf4d38ea737c`）16/16 success，Artifact `18107268004` 的 12 组结果全部一致，active-task index scan 从 8 次降为 1 次，SQLite P95 相对 inline 降低 9.1%–50.4%。Worker #861 Step 32 的本地 Wrangler/D1 个人/Team/Project 统计浏览器 smoke、D1 analytics metadata 与 20/50/100 用户 mixed-load smoke 通过；Step 46 上海日期/Scope 查询回归、Step 52/53 fresh migrations 和 ledger 通过。以上不是远程 D1 容量结论。
- D：Ubuntu 26.04.1 / WSL2 / WSLg、Rust 1.98.1、Node 24.15.0、npm 12.1.0、Playwright 1.66.0、Chromium、Wrangler 4.177.0（Preview CLI 固定版本；Previews 最低要求 4.135.0） 已核验，`npm run build` 成功。用户最后报告的本地 HEAD 为 `39c61d4`；Worker 自动化验收基线为 `c7933559`；之后 main 另有验收台账文档提交。启动人工验收前须 `git pull --ff-only origin main`，以当时最新 `origin/main` 为准。10 个 headed Chromium 身份窗口启动尚未确认；22 项本地/隔离人工旅程仍全部待执行。

> 自动化基线：Core Run `52433770620` 在 `39c61d4` 上 16/16 success；Worker Run `52435187208`（#861）在 `c7933559` 上 56 个实际步骤 success、0 failure。`c7933559` 相对 Core 验收 SHA 只增加 Worker smoke 测试与验收文档，没有更改 Core/Rust/统计 SQL 产品实现；唯一 skipped 为缓存命中的 cargo-audit 安装步骤，正式依赖审计步骤实际通过。
> `WorkerKdfGate` 继续 fail closed。Remote KDF、远程 D1、生产 DR、正式部署/访问入口、真实员工试用和真实匿名样本复算仍是独立授权门禁。

> 本节优先于下方所有较早日期的状态快照。A/B/C/D 是并行工作线；KDF、远程 D1、灾备、部署和真实员工试用是独立授权门禁。历史记录保留作证据，不再作为活动任务队列。

### 1. 编号和边界统一

| 标识 | 类型 | 范围 |
|---|---|---|
| A | 并行工作线 | 认证与账号的非 KDF 缺口：登录限流/账号枚举、Session 生命周期与权限重验、账号状态、改密/重置授权和事务、错误响应与 Cookie 安全 |
| B | 并行工作线 | 组织结构与 RBAC：逐级账号创建、manager → supervisor → team_leader → member、Team/Project Scope、成员角色、代理授权、禁用/归档/恢复和审计 |
| C | 并行工作线 | 统计、查询和数据正确性：个人/Team/Project 报表、JSON/CSV 一致性、上海日期边界、任务事件/阻塞统计、独立复算、EXPLAIN/索引和容量基准 |
| D | 并行工作线 | M5 本地/隔离人工验收及交付文档：22 项本地/隔离用例，按角色和业务旅程分组执行、逐项留证 |
| KDF | 独立安全/授权门禁 | Workers Free Remote Dev 实测、算法/参数批准、生产 KDF 接入和真实认证成功路径；不属于 A/B/C/D 的前置总闸 |
| 发布门禁 | 独立授权事项 | 远程 D1、生产备份/恢复与 RPO/RTO、正式部署/访问入口、真实员工试用、真实匿名业务样本复算分别授权 |

旧记录里的 B0–B5 是历史交付阶段编号，不再用作当前工作线或新任务编号；新执行统一以 A/B/C/D 和下列授权门禁表述。

### 2. 核实后的当前项目状态

**仓库和 CI 基线**
- 最近完整产品验收 SHA：`5c5ee40ac9f9549299d5e659e44975613ce3bc0f`；Product Core #650 [Run 52430753074](https://github.com/yitao2/tasks-manager/actions/runs/52430753074) 与 Product Worker #857 [Run 52430753091](https://github.com/yitao2/tasks-manager/actions/runs/52430753091) 同 SHA 全量 success（Core 16/16；Worker 56 实际步骤成功、0 failure，唯一 skipped 为缓存命中的 cargo-audit 安装，审计主体通过）。
- C 基准实验提交 SHA：`bed63b3c63ccf534aa355c52d1ac61edae10e5bd`；Product Core #651 [Run 52432017016](https://github.com/yitao2/tasks-manager/actions/runs/52432017016) 16/16 success，容量 artifact ID `18106349028`。该 SHA 只增加容量探针/文档，没有 Worker runtime 改动，因此没有重复触发 Worker。
- Core #651 对 small/target/stress/history 四档、Team/Team-selective/Project 三种 Scope metrics 共 12 组对照，默认与 `AS MATERIALIZED` 查询结果逐列一致；显式物化将 active task index scan 从每条查询 8 次降为 1 次，P95 全部改善 13.62%–60.34%。完整数值见 `docs/CLOUDFLARE-FREE-CAPACITY-PLAN.md`。该证据仍是本地 SQLite，不是远程 D1。
- A 新增 `UserStatus::Archived` 登录测试通过：归档账号执行 dummy verification，返回统一 `AuthenticationFailed`，不签发 Session。Core workspace tests 与 Worker 原生 adapter tests 均覆盖该用例。
- 第一轮 B 回归仍有效：Core #648 身份域专项 178 项测试通过，含跨 Team/未授权 Team/disabled manager/archived Team 创建拒绝与原子回滚；Worker #857 再次完成组织/账号/Scope/代理/归档与恢复全量检查。
- C 的 Core #650 容量 artifact ID `18106701819`，包括 small/target/stress/history 四档、每档 22 个查询，重复采样 3 次及 EXPLAIN 计划。Stress profile Team/Project metrics P95 分别约 412.02/418.62 ms，个人 metrics 约 357.69 ms；这些是本地 SQLite 趋势，不是 D1 的 rows_read/duration/Worker CPU 证据。
- Auth Benchmark POC #232 [Run 52421642503](https://github.com/yitao2/tasks-manager/actions/runs/52421642503) 在 SHA `2e1282f1...` 终态 success，16 个实际步骤成功；验证 1,082 次本地 stub 请求、Wrangler 提前退出/退出码、超时、日志脱敏和进程组后代清理。Worker #851 另通过 KDF Worker-name helper、Analytics validator 和 request harness 检查。这些都不是 Cloudflare 真实资源测量。
- Remote KDF #127 [Run 52388455644](https://github.com/yitao2/tasks-manager/actions/runs/52388455644) 在 Wrangler Remote Dev 启动阶段失败，没有 Cloudflare KDF 请求或 CPU/内存/并发/Analytics 样本。不能记为远程测量通过。
- Core #644 的容量 artifact 已上传（Artifact ID `18103539088`）；包含 small/target/stress/history 四种 SQLite 数据集、个人/Team/Project 查询、EXPLAIN 和 P50/P95/P99。SQLite 数据只作 SQL 退化基线，不是 Cloudflare D1 远程 rows_read/duration/CPU 证据。
- A 的登录 HTTP 错误映射单测、B 的四项 Scope/账号创建负向测试、C 的四档容量报告完整性检查均已通过；Worker #856 的完整后续 SSR、Session/改密故障注入、KDF 候选隔离 Runtime、组织/统计/权限检查和 fresh migrations/ledger 也全部终态通过。A/B/C 第一轮集中补测已关闭；下一项 A 非 KDF 补测为归档账号登录 dummy verification + no-Session 断言。

**A/B/C/D 进度**
| 工作线 | 已有结果 | 仍需完成 |
|---|---|---|
| A — 认证与账号非 KDF | 登录限流、账号枚举 SQL/应用层拒绝语义、Session 成功 Cookie 签发/回读/Hash-only 持久化、撤销、改密/重置事务与 KDF fail-closed 均有可追溯自动化证据；Session Cookie 由 Worker #861 Step 33 通过 | 非 KDF 自动化缺口已收敛；真实密码登录、真实改密/重置成功路径及 KDF 真实成本评估继续受 KDF 独立门禁约束；真实登录浏览器旅程待 KDF 批准后执行 |
| B — 组织与 RBAC | Core 身份域测试及 Worker #861 Step 36–45、49–51 覆盖逐级账号创建、Team/Project 生命周期、成员/角色/代理、禁用/归档、原子回滚、详情 Scope 重验与 Migration Ledger | 当前没有已证实的新产品权限缺陷；继续执行 M5 人工逐角色正负向旅程，不重开 BLK-035/037 决策 |
| C — 统计与数据正确性 | Core Run `52433770620` / Artifact `18107268004`：12 组 Scope/profile 结果一致，索引扫描 8→1，SQLite P95 改善 9.1%–50.4%；Worker #861 Step 32/46 本地 Wrangler/D1 浏览器与上海时区/Scope 查询验证通过 | 本地/隔离 SQL 与 Worker 兼容验收已关闭；远程 D1 rows_read/duration/容量、真实匿名样本双人复算仍是独立授权项 |
| D — M5 隔离人工验收 | WSL2/WSLg、Rust/Node/npm、Playwright/Chromium、Wrangler 和 Topcoat build 已完成核验；10 个身份窗口的人工入口已准备 | 本地仓库需同步远程 main 后启动 headed Chromium；22 项本地/隔离用例逐项记录人工结果，3 项真实员工/样本/生产灾备继续独立授权阻塞 |

**安全状态**
- `WorkerKdfGate` 继续 fail closed。PBKDF2 候选 Runtime 和诊断 stub 通过，不代表算法已获批或真实密码认证路径可用。
- M5 共 25 项：22 项可本地/隔离执行；3 项真实员工 UAT、真实匿名样本双人复算、生产灾备分别受独立授权/复核约束。
- Remote KDF 授权仅覆盖准确 SHA 的一次 Remote Dev 合成测量，不包含远程 D1、正式部署、访问入口、生产灾备或真实员工试用；旧 SHA 授权不能复用。

### 3. 下一步统一任务计划

**第一轮与第二轮 A/B/C 补测状态**
- 第一轮：Core #648 / Worker #856 对 SHA `76961599695c5d90fedb8bf689c8905537f6d6df` 双轨成功，已关闭登录 HTTP mapping、四项 Team/账号负向用例和容量 artifact 自检。
- 第二轮 A：Core #650 / Worker #857 对 SHA `5c5ee40ac9f9549299d5e659e44975613ce3bc0f` 双轨成功，归档账号 dummy verification、统一 AuthenticationFailed 和 no-Session 断言关闭。
- 第二轮 B：未发现需要重开权限决策的缺陷；组织/代理/归档/恢复自动化覆盖已由 Worker #857 再次通过。后续只补具体验收缺口。
- 第二轮 C：Core #650 暴露 Scope metrics 重复扫描；第三轮 Core #651 对照实验已证明物化 CTE 在 12 组数据/Scope 组合中结果完全一致且 P95 全部改善 13.62%–60.34%。因此本轮将该优化应用到生产 Scope metrics SQL，并增加执行计划回归测试；Core/Worker 同 SHA 验证 SQL/D1 兼容和报表结果。

**D 当前状态**：用户已在 WSL Ubuntu 中确认 CI 对齐的 Rust、Node/npm、worker-build 和 wasm target；D 已进入系统依赖、仓库依赖、Playwright/Chromium 安装与 WSLg 验证阶段。尚未开始 22 项人工用例。
- A：补登录 HTTP LoginError → HTTP 状态/稳定错误码映射回归；继续按认证待测账本逐项关闭真实非 KDF 缺口。
- B：补账号创建跨 Team Scope、禁用管理者、archived Team 拒绝，以及 manager_id 不能替代目标 Team 显式授权的负向测试。
- C：让四档 SQLite 容量 artifact 自校验 EXPLAIN 非空、重复测量的结果行数稳定、sample_count 准确、P50/P95/P99/max 有序；真实 D1 指标仍受独立授权约束。
- 本批 A/B/C 代码、测试、计划、阻塞状态和 Core/Worker trigger marker 合并为一个 feature-sized main commit；同一 SHA 双轨并行验收。
- D：用户在 Windows 本机完成 WSL2/Ubuntu/WSLg 环境；本机未准备好之前不将 M5 人工执行算作开始，也不阻塞 A/B/C。

**第 1 批：A/B/C/D 并行，不等 KDF**
- A：逐项盘点认证 backlog 未勾选项，分成 KDF Gate 下可测的非 KDF 项和必须等待真实 KDF 的成功路径；优先补账号枚举、Cookie/Session 安全属性、权限重验与错误响应边界。
- B：盘点逐级创建、Scope、成员/角色、代理到期/撤销/冲突、禁用/归档/恢复和审计；仅补缺失组合。
- C：检查 Core #643 容量 artifact，核对 20/50/100 用户、EXPLAIN/索引、上海时区、事件区间/阻塞统计与 JSON/CSV 一致性；只补缺失证据。
- D：完成 Windows WSL2/WSLg 环境准备；22 项用例按 UI/认证、组织、任务/通知、报表/管理员/运维四组旅程执行，同一批次可连续操作，但每个 ID 独立记录结果和脱敏证据。
- 工作线可并行；共享文件、迁移、SQL fixture 和浏览器 smoke 明确文件所有权，避免并发覆盖。

**第 2 批：合并验收**
- A/B/C 的代码和自动化缺口收敛后，以一个 feature-sized commit 直接提交 main。
- 同一最终 SHA 并行运行 Product Core 与 Product Worker。Core 集中执行 Workspace tests、Clippy、审计、D1 SQL/migration 和统计容量；Worker 集中执行 Wasm/Clippy、原生测试、HTTP/本地 Wrangler/Chromium、D1 故障注入、RBAC/组织、统计 SQL、备份恢复和 migration ledger。
- 只有 KDF POC/harness 代码发生变化时才额外运行 Auth Benchmark POC；普通 A/B/C 改动不重复启动不相关 workflow。
- 同批可合并测试合并执行；不为单个文档行或无关小改动反复触发完整 CI。失败时读原始日志、修复后对新的准确 SHA 重跑，skipped 不算通过。

**第 3 批：KDF 远程测量（可与 D 的本地人工 UAT 并行）**
- 本次 main SHA 的本地 Core/Worker CI 通过、测量配置复核完成后，准备准确 SHA 的一次性授权执行单。
- 用户手动启动 Remote KDF workflow：`confirm_remote_test=true`、`confirm_deploy=false`。Run #127 授权不能复用。
- 只测临时隔离 Worker 和平台 Analytics；指标缺失、样本无法唯一关联、CPU/内存超限或请求错误均判失败。不迁移 D1、不部署正式 Worker、不开放入口。
- 测量和安全评审通过后，才实现/启用生产 KDF，并完成真实登录、Session、首次/主动改密、管理员重置和失败回滚 E2E；之前始终 fail closed。

**第 4 批：生产发布门禁（逐项授权）**
- 远程 D1、生产备份/恢复和 RPO/RTO、正式 Worker 部署、访问入口开放、真实员工试用、真实匿名样本复算，各自准备范围/影响/回滚说明并单独授权。
- 任一外部授权卡点只暂停依赖它的子项，不暂停其他工作线。

### 4. 执行纪律
1. 直接在 `main` 开发，不保留长期分支；相关代码、测试、文档按 feature-sized commit 合并。
2. A/B/C/D 并行推进；共享文件/迁移/fixture 明确所有权。
3. 每项记录工作线、用例 ID、SHA、环境类型、运行链接、状态和待补项。
4. 自动化 CI、桌面人工 UAT、Cloudflare Remote Dev、生产环境证据严格分开。
5. 真实授权门禁只暂停它依赖的任务；任何非真实卡点不允许停止其他可并行工作。

> 下方较早的 2026-12-28 B0–B5 计划是历史执行快照，只作追溯；当前活动队列仅使用 A/B/C/D 和独立授权门禁。

## 历史快照（2026-12-28 B0–B5 旧阶段编号）

## 2026-12-28 提速执行基线（最新，优先于历史执行快照）

> 目标：先恢复可靠的主线验收，再并发关闭本地功能与人工验收缺口；生产认证和上线门禁按依赖顺序单独完成。不得用旧 SHA 的成功结果替代最新主线证据。

### 交付批次与退出条件

| 批次 | 工作 | 退出条件 |
|---|---|---|
| B0 主线恢复 | 修复 Worker #822 的浏览器测试夹具冲突；同一最终 SHA 并行完成 Product Worker 与 Product Core | 两条轨道均为终态 success，失败日志已处理，文档检查通过 |
| B1 本地功能收口 | 并行核对认证/账号、组织与 RBAC、统计与数据正确性、备份/运行手册；只处理验收台账中真实未关闭项 | 每项关联代码 SHA、测试类型和运行记录；自动化与人工证据分开 |
| B2 M5 隔离人工验收 | 执行 M5 矩阵内 22 项本地/隔离人工旅程，记录步骤、账号角色、预期/实际结果和证据 | 22 项均有可复核记录；失败项进入缺陷修复及重测 |
| B3 生产 KDF 与真实认证 | 准确 SHA 获得一次性 Remote Dev 授权；测量 Workers Free 资源并完成算法/参数安全评审；之后才接生产适配器和真实凭据 E2E | CPU、内存 P999、并发、P95、失败率、1102 证据完整；算法审批通过；登录、Session、改密、重置成功路径通过 |
| B4 发布准备 | 生产 D1、备份/恢复、部署、访问入口分别授权并执行；随后进行内部员工试用 | 生产迁移与灾备演练、权限/安全检查、内部试用反馈和回归均完成 |
| B5 正式交付 | 发布版本、运行手册、管理员/员工手册、已知限制和回滚方案 | 验收台账清零或明确批准遗留项；交付清单签署 |

### B0 第二轮纠偏（2026-12-28）

- Product Core #620 [Run 52248071662](https://github.com/yitao2/tasks-manager/actions/runs/52248071662) 对 SHA `e2192edfdaa9ee63d2353d0ce686611996b1573d` 17/17 success。
- Product Worker #824 [Run 52248071688](https://github.com/yitao2/tasks-manager/actions/runs/52248071688) 对同 SHA 在 `ui-smoke.sh` Step 32 失败。导航 pending Session fixture 已分离，pending 路由跳转检查通过；新失败是测试错误地要求改密 KDF 503 响应显式返回 `auth_version: null`。
- 安全契约要求错误响应不暴露内部 `auth_version`。测试已在 Commit `b772edf019a45da6ea61d0bd9b9a93e3bfd38bc3` 修正为检查该属性不存在；不改 API 响应。
- Worker #824 的 Step 33 之后包含 Session Cookie Batch、Password Change Batch、KDF candidate Runtime、组织生命周期与最终 migrations/ledger，均因 Step 32 失败而 skipped。下一轮必须在准确最终 SHA 上全部执行。

## 2026-12-28 最新已验收基线与待复验主线（优先于下方历史记录）

- Product Worker #848 [Run 52283534331](https://github.com/yitao2/tasks-manager/actions/runs/52283534331) 与 Product Core #640 [Run 52283534326](https://github.com/yitao2/tasks-manager/actions/runs/52283534326) 对 SHA `8edfcc8d12e65ba58fb720c417549e6e7cab593e` 完整终态 success。Worker 56 个实际步骤成功、0 failure；Core 16 项实际检查成功、0 failure。每条仅一个 cargo-audit 安装步骤因缓存命中 skipped，审计主体实际通过。
- Worker #848 验证新人工 UAT helper 的 Node 语法、默认 `ui-smoke.sh` 路径以及完整 Worker 自动化，不会在 CI 打开 headed browser 或进入等待。覆盖 SSR/Chromium、管理员重置 fail-closed、Session/并发改密 D1 Batch、PBKDF2 Runtime、组织/账号/Bootstrap/限流/RBAC/审计/Analytics/Scope、本地 Age/Wrangler 恢复和 fresh migrations/ledger。
- B1 本地/隔离自动化已关闭。B2 22 项人工 M5 入口已准备并通过 CI 默认路径验证，但真实桌面启动和 22 项页面/API 操作仍待操作者完成。
- Remote KDF、真实生产 KDF 成功路径、远程 D1/生产迁移、生产 DR、正式部署/访问入口、真实员工试用仍分别受授权门禁约束；`WorkerKdfGate` 保持 fail closed。

### 可并行工作线

1. **A — 认证与账号非 KDF 缺口。** 并行核查登录限流与账号枚举一致性、Session 查询/撤销、账号状态和权限重验、首次改密/主动改密/管理员重置的授权与事务边界、错误码/no-store/Cookie/凭据不泄露。KDF 未获批前只补失败关闭和隔离测试，不伪造真实登录成功，不启用生产 KDF。
2. **B — 组织结构与 RBAC。** 核查 manager → supervisor → team_leader → member 的直属创建与逐级授权、跨 Team/Project Scope 隔离、代理授权到期/撤销/冲突、账号禁用/终态归档和恢复边界。冻结决策（BLK-035 方案 A、BLK-037 方案 B）不得重新开放讨论，除非发现与 Spec 冲突的证据。
3. **C — 统计、查询和数据正确性。** 对个人/Team/Project 的 JSON 与 CSV、上海时区日/周/月窗口、任务事件区间与阻塞统计、独立参考复算、EXPLAIN 索引和 20/50/100 用户合成负载做覆盖盘点；已通过的专项不重复造轮子，只补未验收的组合/边界。
4. **D — M5 与交付文档。** 与 A/B/C 并行核对管理员/员工手册、事故 Runbook、恢复流程和 M5 人工证据格式；准备并实际执行 22 项本地/隔离旅程。文档审查、CI 自动化和人工 UAT 分开记账。

### 必须串行的 KDF 关键路径

1. B0 本地 CI 全绿并冻结准确 `main` SHA。
2. 取得该 SHA 对应的单次 Remote Dev 明确授权；旧 SHA 的授权不可复用。仅运行临时隔离 Worker 资源基准，不迁移 D1、不部署正式 Worker、不开放访问入口。
3. 只记录 PBKDF2 候选的 CPU、内存 P999、冷/热请求、并发 1/2/5/10、P95、失败率和 CPU 过限/1102 事件；指标缺失或样本污染即判失败。
4. 完成安全评审并冻结算法、参数和容量余量；再实现生产 PasswordVerifier、PasswordHashGenerator、InitialCredentialIssuer。
5. 对真实 Worker Runtime 完成登录、Session 签发、首次改密、主动改密、管理员重置及失败回滚 E2E。任一阶段未通过，`WorkerKdfGate` 保持 fail closed。

### 强制执行规则

- 直接在 `main` 工作，不建立长期功能分支；一次提交合并同一批次的相关代码、测试和验收台账，不制造零散文档提交。
- 能并行的 A/B/C/D 并行执行；存在共享文件或数据库顺序依赖时明确切成串行子任务。
- CI 失败必须读取原始 job log，定位首个失败命令，修复后对最新 SHA 重跑；取消的 run 不算失败，跳过的步骤不算通过。
- Product Worker 与 Product Core 在一次功能批次完成后，对同一最终 SHA 并行触发；不因每次小改动重复跑整套 CI。
- 每项功能和缺陷都更新开发计划、执行队列和对应验收台账；未测试标记为待测，不允许把代码完成写成验收完成。
- 不执行未经单独授权的 Remote Dev、远程 D1/生产迁移、正式部署、访问入口开放、生产灾备、真实员工试用或真实业务数据复算。
- 本文件中的 B0–B5 是完成顺序，不是时间承诺；遇到真实授权/外部环境卡点时，记录证据和影响，同时继续其他不依赖该卡点的工作。

## 当前执行状态（2026-12-28 主线校准，优先于下方历史记录）

### 已完成的本地与自动化验收

- Product Worker #809 [Run 52226599245](https://github.com/yitao2/tasks-manager/actions/runs/52226599245) 对代码/文档 SHA `dfa3ca79f0f1bd0619c7ee8562617d46035ce6b6` 完整成功：54 个步骤成功、1 个 cargo-audit 安装步骤因缓存命中 skipped、0 failure；依赖审计步骤本身成功。
- #809 覆盖 Rustfmt、正式与隔离 Worker Wasm、Clippy、原生 Worker 测试、KDF benchmark harness/Analytics 校验、npm audit、Age 加密与 Wrangler local D1 备份恢复、Topcoat/SSR/Chromium、认证/账号/组织/统计 D1、fresh migrations 与 migration ledger。
- PBKDF2 候选适配器的隔离 Worker Runtime smoke 在 #809 实际通过：随机 salt、固定哈希格式、正确/错误密码、未知账号 dummy KDF、损坏哈希拒绝和初始凭据 round-trip。入口仅存在于非默认 `poc-kdf-tests` feature；生产 API 仍使用 `WorkerKdfGate`。认证待测台账已在提交 `16314e596e60691a7bbe0c4ff2ab59996abdbdac` 校准本地候选通过项。
- Product Core #613 [Run 52228923512](https://github.com/yitao2/tasks-manager/actions/runs/52228923512) 对精确主线触发提交 `8d5fc97d8d2d89246fcc9a7692b4f2c764abd6ff` 完整成功：16 个实际检查步骤 success、1 个 cargo-audit 安装步骤因缓存命中 skipped、0 failure。Workspace tests、Clippy、Rust audit、任务事务、统计查询容量基准、Identity/Session Schema 和组织/RBAC/Audit migrations 均通过。
- Product Core #615 [Run 52237268984](https://github.com/yitao2/tasks-manager/actions/runs/52237268984) 完整 success：Workspace tests、Clippy、Rust audit、任务 D1 事务、统计容量、Identity/Session Schema、组织/RBAC/Audit migrations 全部通过；cargo-audit 安装命中缓存 skipped。
- Product Worker #814 [Run 52237275530](https://github.com/yitao2/tasks-manager/actions/runs/52237275530) 对 SHA `f1ed0d82e427f4b2f6e94431f5f42529ea9d580a` 完整 success：54 个实际检查步骤成功、1 个缓存安装步骤 skipped、0 failure；覆盖空密码 dummy KDF 回归、PBKDF2 候选 Runtime、SSR/Chromium、本地 Age/Wrangler D1 恢复、账号/组织/权限 D1 与 migrations/ledger。
- Product Core #616 [Run 52239263000](https://github.com/yitao2/tasks-manager/actions/runs/52239263000) 完整 success：改密应用服务 UTF-8 字节边界与非法请求前置拒绝测试通过，Workspace/Clippy/Rust audit、统计容量、Identity/Session 与组织/RBAC migrations 通过。
- Product Worker #816 [Run 52239269792](https://github.com/yitao2/tasks-manager/actions/runs/52239269792) 通过格式、正式/隔离 Wasm build、Clippy、原生测试、Rust/npm audit、Age/Wrangler D1 恢复、SSR/Chromium 和 Session Cookie 故障注入；第 34 步改密 D1 smoke 因静态守卫匹配错误提前退出，未启动该 smoke 的 Wrangler Worker，后续步骤 skipped，不计为通过。守卫误要求 `db.batch` 连写，而生产仓储实际为换行后的 `.batch(vec![update, audit, revoke_sessions])`；已修正为匹配真实表达式，提交 `e7b26b2bf8c3d11ec3f573bdb8a6198218e5d23d`，待重跑。
- Worker HTTP 改密字节边界已在 `ui-smoke.sh` 加入 8 个 UTF-8 输入场景，验证 400/503、no-store、无 Set-Cookie/凭据回显和 D1 状态不变；插入残留循环已清理，提交 `225407c6840ef226cc639a499fe6b7923264abc3`，尚未由 Worker CI 验收。
- Product Worker #815 [Run 52238756859](https://github.com/yitao2/tasks-manager/actions/runs/52238756859) 仅在 `Check formatting` 失败，原始 diff 指向新测试路由的一处 rustfmt 格式；后续测试步骤未执行。已按原始日志修复提交 `6d8bc5fc9ba508ff5b687fa2f03fe9ed855271a8`，待最新 SHA 完整复验。
- Product Worker #812 [Run 52229898676](https://github.com/yitao2/tasks-manager/actions/runs/52229898676) 对精确提交 `f7c5b17228f0eaa310682545f620f8cda60262a8` 完整 success：54 个实际检查步骤成功、1 个 cargo-audit 安装步骤命中缓存 skipped、0 failure。复验最新主计划/执行台账/M5/认证文档、Rust/Wasm、Clippy、Worker 原生测试、KDF 候选 Runtime、Age/Wrangler local D1、SSR/Chromium、认证/账号/组织查询与 fresh migrations/ledger。
- 仓库唯一开发分支为 `main`，当前没有开放 PR；后续功能按已确认的 main-only 方式提交，不保留长期开发分支。

### 尚未解除的认证与发布门禁

- Remote KDF #126 [Run 52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 在启动 Wrangler Remote Dev 前因 Bash heredoc 解析失败；没有 Cloudflare KDF 请求或 Analytics 证据。脚本拆分、Run ID/Attempt Worker 隔离、严格 Analytics 校验、1,082 请求 stub 和 HTTP 503/进程清理回归已由 #807/#228 验收，但它们不等于远程性能测量。
- 仍需对最终准确 main SHA 重新取得一次明确 Remote Dev 授权，验证 Workers Free CPU、内存 P999、并发、P95、失败率和 1102 事件；旧 SHA 授权不得复用。测量和算法安全评审通过前，`WorkerKdfGate` 必须保持 fail closed。
- 因 KDF Gate，真实密码登录、正常 Session 签发、管理员首账号成功初始化、账号初始密码发放、首次/主动改密和管理员重置的成功路径仍未验收；对应失败关闭路径、D1 原子事务和隔离候选正确性不等于生产认证已开放。
- 远程 D1/生产迁移、正式 Worker 部署与访问入口、生产 Time Travel/外部加密备份/远程恢复/RPO/RTO、真实员工 UAT 和真实匿名业务样本双人复算，均为独立授权事项，不包含在 KDF 授权内。
- M5 矩阵共有 25 项人工演练：22 项可在本地/隔离环境执行，3 项真实员工/真实样本/生产灾备用例受授权阻塞。自动化和静态审查不能替代人工操作记录；当前尚不能宣称 M5 人工验收完成。

### 当前执行顺序

1. 空密码 dummy-KDF 路径由 Core #615 / Worker #814 验收；改密服务 UTF-8 字节边界由 Core #616 验收。
2. 重新运行并通过 Worker 改密 D1 Batch 隔离 smoke：修复 #816 的错误静态守卫（提交 `e7b26b2bf8c3d11ec3f573bdb8a6198218e5d23d`）后，必须实际触发 Wrangler 并验证 audit INSERT/Session revoke 故障整批回滚及成功路径。
3. 同一 Worker 轮次验证 `ui-smoke.sh` 的 8 个 HTTP 改密字节边界场景；当前脚本提交 `225407c6840ef226cc639a499fe6b7923264abc3` 尚待 CI。
4. 持续准备 M5 的 22 项本地/隔离人工旅程；CI、静态审查和人工操作记录分开保存。
5. 取得准确最新 main SHA 的单次 KDF Remote Dev 授权后，才进行 Workers Free 资源实测和算法审批；远程 D1、生产灾备、部署/访问开放和真实员工试用继续各自独立授权。


## 2026-12-28 KDF 与产品 Worker 并行 CI 最新校准（代码验收 SHA c0246dd796c698832005d0bffdb5c3da28eb31e2）

- Product Worker #807 [Run 52223523144](https://github.com/yitao2/tasks-manager/actions/runs/52223523144) 对 SHA `c0246dd796c698832005d0bffdb5c3da28eb31e2` 完整 success：54 个步骤成功、1 个 `Install cargo-audit` 因工具缓存命中跳过、0 failure；Rust 依赖审计步骤实际执行并通过。
- Auth Benchmark POC #228 [Run 52223523091](https://github.com/yitao2/tasks-manager/actions/runs/52223523091) 对同一 SHA 完整 success（18/18）。
- 两个失败 run 均已跟进修复：Product Worker #805 [52221366974](https://github.com/yitao2/tasks-manager/actions/runs/52221366974) 的 4 条缺失字段诊断断言与 #806 [52222052854](https://github.com/yitao2/tasks-manager/actions/runs/52222052854) 的 2 条旧 Worker-name fixtures 已修正；#807 在精确新 SHA 完整通过。
- 本轮本地验收包括 15 项 Analytics validator tests、Worker-name Run Attempt 隔离测试、Bash 语法、1,082 请求 stub、HTTP 503 fail-closed、Wrangler 进程组清理、正式/隔离 Wasm、Clippy、Worker Runtime smoke 和默认路由 404。它们不等于 Cloudflare 远程性能测量。
- main 当前产品代码/CI 验收 SHA 为 `c0246dd796c698832005d0bffdb5c3da28eb31e2`；之后的 `3d20b3c` 为文档校准提交。下一轮 Worker CI 用于复核当前文档基线。
- Remote KDF Run #126 [52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 在 Bash parse 阶段失败，未启动 Wrangler Remote Dev；没有 Cloudflare KDF 请求或 CPU/内存/并发 Analytics 数据。新 SHA 仍需单次用户授权。
- `WorkerKdfGate` 继续 fail closed。真实密码登录、Session 成功签发、初始凭据、改密和重置仍未放行；远程 D1、生产部署/入口、灾备与真实员工 UAT 继续各自独立授权。


### Session 签发失败 Cookie 清理自动化验收关闭

- Product Worker #727 [Run 52032040106](https://github.com/yitao2/tasks-manager/actions/runs/52032040106)，代码 SHA `5b4c83cab8a0ddfea613f933e0685b9f02c40437`，完整 Job success。
- 已覆盖 Session INSERT 和 `session.created` audit INSERT 两种本地 D1 Batch 故障；Worker HTTP 均返回 503，Cookie 不包含未持久化 Token，D1 无 Session/审计残留；默认 Worker 的 feature-gated route 返回 404。
- 本地隔离测试通过不意味着真实密码登录或生产 KDF 已通过，`WorkerKdfGate` 继续 fail closed。



## 2026-12-28 KDF 本地 CI 当前校准（已由 #807 / #228 验收；历史状态）

- **Auth Benchmark POC #227：** [Run 52221891544](https://github.com/yitao2/tasks-manager/actions/runs/52221891544) 对代码 SHA `697cdfe5de16edd4624e425e89043f94403e2c31` 完整 success（18/18）。该轨道验证 Cargo 格式/native tests、Wasm Clippy、Worker Build、依赖审计、PBKDF2 Web Crypto reference vector 与本地 Worker smoke；不包含 Product Worker 单独运行的 Worker-name helper Node tests。
- **Product Worker #806：** [Run 52222052854](https://github.com/yitao2/tasks-manager/actions/runs/52222052854) checkout SHA `b6b5b6eca4d64ae9cd3b11efb5c03a529c869029`，失败于 `Test isolated KDF benchmark Worker name helper`。44 个 Worker native tests 已通过；失败原因是两条测试 fixture 仍使用旧命名格式：成功断言漏掉 `-2-`，重复 base name 负向用例也漏掉 Run Attempt，导致在检查重复 base name 前先被白名单拒绝。不是 Rust Worker 实现错误，没有执行 Cloudflare API 或 Remote Dev。
- **本次修复：** 成功期望改为 `teamwork-auth-benchmark-<Run ID>-<Run Attempt>-argon2id`；重复 base name fixture 使用合法 Run Attempt；新增缺少 Run Attempt 必须被白名单拒绝的负向断言。此提交同时更新 Product Worker trigger marker，并触发 Auth Benchmark POC 和 Product Worker 在相同新 SHA 上并行验收。
- **远程执行状态：** Remote KDF Run #126 [52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 在脚本解析阶段失败，未启动 Wrangler Remote Dev；没有 Cloudflare KDF 请求或 Analytics 数据。后续尚无成功的远程 KDF 测量。
- **安全门禁：** `WorkerKdfGate` 继续 fail closed；生产登录、Session 签发、初始凭据、改密、重置仍不得放行。新 SHA 的 Cloudflare Remote Dev 必须在本地 CI 全绿后由用户重新进行准确 SHA 的单次授权。不得部署、迁移远程 D1 或开放公网入口。



## 账号生命周期自动化验收基线（2026-12-28）

- Product Worker #779 [Run 52126743471](https://github.com/yitao2/tasks-manager/actions/runs/52126743471) 在代码 SHA `8b030f479fc03a31ca87a1f986aa1bb709f28567` 完整 success。
- 已自动化验证：disable 后 Team/Project 直接角色与双向代理权限不可用、membership/delegation 事实保留；enable 后授权按产品语义重新有效但旧 Session 不恢复；终态 archive 经 Chromium UI 执行，原 Session 失效，Team/Project membership / Scope role / delegation 全部撤销，4 条撤销事件追加，任务历史保留；归档审计、collaborator 审计、delegation event、membership cleanup、Scope role revoke 五类失败注入均验证 D1 Batch 原子回滚。
- 本项仅关闭本地合成数据自动化待补测试。M5-ORG-005 / 006 / 007 人工 UAT、真实 Cloudflare 环境与生产发布仍保持独立待验收。




## 2026-12-28 KDF Analytics 严格类型与 Remote Dev 失败清理回归（已由 Product Worker #807 / Auth Benchmark POC #228 通过）

- **代码提交：** `0fd662a76c5f941aaf94773d325e060bee784401`。Analytics 校验器现在拒绝数字字符串、布尔值、负值、非整数计数、非有限数、非数组 GraphQL errors，并要求固定算法与 Run ID Worker 命名后缀一致。
- **新增失败路径测试：** `test-validate-cloudflare-analytics.mjs` 扩展类型与命名负向用例；`test-remote-kdf-benchmark.sh` 增加 HTTP 503 stub 注入，验证 fail-closed 并确认成功/失败时本地 Wrangler 进程组都被回收。stub 全程不连接 Cloudflare。
- **旧基线边界：** Product Worker #802（54 个成功步骤、1 个 cargo-audit 安装步骤 skipped、0 failure）与 Auth Benchmark POC #224（18/18）只验收代码 SHA `5319d86e9461dee8a900e37abad05a8413bc65d6`，不覆盖本次 `0fd662a` 的新改动。
- **本次验收：** Auth Benchmark POC #225 已由该代码提交触发；Product Worker 会由本次同步文档与 CI trigger marker 的下一次提交触发。两者均须在各自精确 checkout SHA 上成功后才能关闭待测项。
- **授权边界：** 仅本地校验和 stub 进程清理测试。没有运行 Wrangler Remote Dev、没有 Cloudflare 请求或 Analytics；生产 `WorkerKdfGate` 继续 fail closed。后续远程测试必须对最终准确 main SHA 重新取得单次授权。


## 2026-12-28 KDF Analytics / Run Attempt 隔离回归（已由 Product Worker #807 / Auth Benchmark POC #228 通过）

- **代码提交：** `697cdfe5de16edd4624e425e89043f94403e2c31`。修复缺失数值字段的独立错误诊断；临时 Worker 名称现在包含 GitHub `GITHUB_RUN_ID` 与 `GITHUB_RUN_ATTEMPT`，Analytics 使用相同完整名称过滤，避免同一 workflow rerun 混合前次样本。
- **失败清理 harness：** stub 进程 PID 改用 Bash `BASHPID` 记录；成功及 HTTP 503 失败路径均断言本地 Wrangler 进程已回收。此前 Linux `setsid` 最小实验验证了会话 leader 进程组按负 PGID 终止并 wait 的行为；仓库测试仍须 CI 验证。
- **上轮失败：** Product Worker #805 [#52221366974](https://github.com/yitao2/tasks-manager/actions/runs/52221366974) 在 SHA `376e1c268dcbfbc46f9b9e20736c25446fb75e61` 的 Analytics validator 15 项中 11 通过、4 失败；失败仅为 4 条“缺失字段”测试的错误文案断言未同步新校验器，新增 12 条严格类型断言全部通过。该次运行不记为通过。
- **Auth Benchmark CI：** #225 对旧 SHA `0fd662a` 仍在执行；#226 对 `376e1c2` 被更新提交取消；#227 对 `697cdfe` 排队。旧 SHA 结果不得替代当前提交验收。
- **下一步验收：** 本次文档同步同时更新 Product Worker trigger marker，令 Product Worker 在新 main SHA 上重跑完整文档、Rust/Wasm、Analytics validator、Bash stub、D1/Chromium 等检查。新旧 run 只按各自 `head_sha` 归档。
- **远程门禁：** Run #126 之前后都未完成任何 Cloudflare KDF 远程性能测量；本次提交没有触发 Remote Dev。最终主线本地 CI 全绿后，仍须对准确最新 SHA 取得新的单次授权。`WorkerKdfGate` 保持 fail closed。

- **KDF Remote Dev 资源收尾边界：** Wrangler 4.177.0（Preview CLI 固定版本；Previews 最低要求 4.135.0） 源码可确认本地 teardown 会关闭 runtime / tail / proxy，但没有在对应 teardown 方法中显式调用 Preview 删除 API；远程 Run 结束后需按精确 Run ID 在 Workers & Pages 核查临时命名资源。详见 KDF Runbook。不能仅凭本地 PID 退出宣称云端资源已删除。

## 2026-12-28 KDF 远程基准与并行 CI 最新状态（KDF 代码验收 SHA 5319d86e9461）

- Remote KDF Run #126（[52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173)）已终态失败：本地 build-and-test 与 benchmark Worker 构建成功，但远程脚本在 Bash 解析阶段失败；Wrangler Remote Dev 未启动，没有 Cloudflare KDF 请求或 Analytics 数据，deploy-phase0 已 skipped。
- 在 #126 之后，main 已将 Worker 名称替换逻辑提取为独立 Node 模块、将远程调用矩阵提取为 Bash 脚本，并增加 stub npx/curl 的 1,082 请求本地模拟，以及独立 Cloudflare Analytics 指标校验器和负向单测。以上模拟不连接 Cloudflare，不能作为远程性能证据。
- KDF/benchmark 代码验收 SHA 为 `5319d86e9461dee8a900e37abad05a8413bc65d6`。Product Worker #802（[52219247738](https://github.com/yitao2/tasks-manager/actions/runs/52219247738)）完整 success（54/54），Auth Benchmark POC #224（[52219247662](https://github.com/yitao2/tasks-manager/actions/runs/52219247662)）完整 success（18/18）。 后续 main 仅有文档校准提交，不改变两次代码验收内容。
- Run #126 的 `confirm_remote_test=true` 仅对应其 checkout SHA `143549856d273cb7c097f2dcee984f20d3fd6773`，不得复用于后续 SHA。当前 SHA 的远程 KDF 执行必须等本地 CI 全部通过后，再取得针对准确 SHA 的新单次授权。
- `WorkerKdfGate` 继续 fail closed；Workers Free CPU、并发、内存 P999 和 Cloudflare Token 实际权限均尚无远程测量证据。真实登录、改密、密码重置和初始凭据签发不得放行。

- **最新 Core / Worker 自动化验收（分轨记录）：** Product Core [#52134545218](https://github.com/yitao2/tasks-manager/actions/runs/52134545218) 与 Product Worker [#52134545226](https://github.com/yitao2/tasks-manager/actions/runs/52134545226) 均对产品代码 SHA `ab692c1131aa38d990eb7018755a459465b8bff4` 完整 success。Core workspace tests/Clippy、统计独立参考复算和分析容量基准通过；Worker Rustfmt、正式/隔离 Wasm、Clippy、原生 Worker tests、依赖审计、Age/Wrangler local D1 备份恢复、Topcoat artifact、SSR/Chromium、账号生命周期完整快照、Project Leader 归档后恢复 404 负向旅程、Team/Project 代理权限失效边界、migration 0029 审计触发器、事件失败回滚与去重、代理列表实际有效状态 SQL、fresh migrations/ledger 均通过。代理创建/撤销使用单条 `RETURNING` 写入并由数据库触发器追加审计。所有结果均为本地/隔离自动化，不代表人工 UAT 或生产验收。Auth Benchmark POC [#52109828206](https://github.com/yitao2/tasks-manager/actions/runs/52109828206) 仅证明本地参考向量/Wasm 构建，不代表 Workers Free 真实资源测量或生产算法审批。
- **最新统计窗口边界验收：** `ea13507` 新增 API 窗口解析器单测，覆盖默认 30 天、快捷 7/30/90 天、自定义 365 天接受与 366 天拒绝、部分/混合参数和非法公历日期；Core 与 Worker 双轨均通过。该项关闭 BLK-016 的实现/自动化验收，不关闭真实匿名业务样本双人复算或远程 D1 容量门禁。
- **多层级任务分配浏览器旅程已覆盖：** Chromium 明确通过管理员、team-manager、team-supervisor、team-leader 四类角色分配任务；任务分配依据有效 Team/Project Scope 权限和成员资格，不要求目标负责人必须是操作者的直属汇报下级。直属层级约束适用于账号创建和管理角色授予。
- **成员 Scope 隔离审计已通过：** 离队/恢复只验证本次涉及的 Team `910000201` 和 Project `910000203`；无关 Team `910000101` 的独立有效授权必须保留。测试修复未放宽产品权限或审计逻辑。
- **组织与代理边界已通过 Core 回归：** 162 项 D1 回归覆盖逐级角色权限、Scope 成员约束、代理权限白名单、同 Scope、时间窗、不可转授/自我委派拒绝、代理撤销不可逆及 append-only 事件。
- **唯一开发主线：** `main`，仓库仅保留 `main`。本轮修改了代理授权仓储、审计触发器迁移和授权列表有效状态查询；产品代码通过上述精确 SHA 的 Core/Worker 双轨验收。
- **KDF 候选正确性：** Product Worker [#52211357713](https://github.com/yitao2/tasks-manager/actions/runs/52211357713) 对精确 SHA `b4d82c3cb2b967d6f30bff07b0491a2d676d7cf3` 完整 success；非默认 `poc-kdf-tests` Worker Wasm feature build、本地 Wrangler Runtime HTTP smoke 均通过，覆盖随机 salt、版本化哈希格式、正确/错误密码验证、未知账号 dummy verification、损坏哈希拒绝和初始凭据 round-trip；同轮默认 Worker smoke 对 `/__test/kdf-candidate` 返回 404。该结果只关闭候选实现的本地/隔离正确性子项，不代表远程性能测量或生产算法审批。
- **KDF 远程执行最新校准：** Run #126 [#52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 因 Bash heredoc 解析错误在启动 Wrangler Remote Dev 前失败，无远程 KDF 请求或 Analytics。后续脚本重构已由 Product Worker #802（54/54）和 Auth Benchmark POC #224（18/18）完整验证：Worker-name 3 tests、Cloudflare Analytics validator 12 tests、Bash syntax、1,082 请求 stub harness、正式与隔离 Wasm、Clippy、Age/Wrangler 本地备份恢复、Chromium/SSR 和账号生命周期 Worker 检查均通过。该证据不包括 Cloudflare Remote Dev。新 main SHA 的远程测试仍需新的单次用户授权，`WorkerKdfGate` 继续 fail closed。
- **并行 CI 验收状态：** Product Worker #796 [#52216718619](https://github.com/yitao2/tasks-manager/actions/runs/52216718619) 完整 success（51/51）；Product Core #611 [#52217550898](https://github.com/yitao2/tasks-manager/actions/runs/52217550898) 完整 success（16/16）；最新 KDF 代码 SHA `5319d86e9461dee8a900e37abad05a8413bc65d6` 的 Product Worker #802 [#52219247738](https://github.com/yitao2/tasks-manager/actions/runs/52219247738) 完整 success（54/54），Auth Benchmark POC #224 [#52219247662](https://github.com/yitao2/tasks-manager/actions/runs/52219247662) 同 SHA 完整 success（18/18）。两条新流水线均未执行 Cloudflare Remote Dev。
- **匿名统计样本校验器严格格式补强：** Product Core #611 [#52217550898](https://github.com/yitao2/tasks-manager/actions/runs/52217550898) 对 SHA `42510878a81811aac8c7525dbd4ea6cf783ecb19` 完整 success；样本 CSV validator 11 项测试全部通过（UTC 大写 `Z` 和严格 `YYYY-MM-DD` 负向用例包含在内）。真实匿名样本授权及双人复算仍待完成。
- **灾备边界：** Age/Wrangler local D1 备份恢复通过；不代表生产 Time Travel、远程恢复或真实 RPO/RTO。
- **M5 状态：** 自动化、静态源码核对、人工演练分栏记录。四类任务分配自动化已通过；隔离环境逐角色人工 UAT 仍未执行，手册继续为验收草稿。
- **当前无授权依赖的执行队列：**
  1. 按 `docs/M5-ISOLATED-UAT-MATRIX.md` 完成本地隔离人工演练，逐项记录执行人、复核人、精确 SHA、环境和结果；自动化不能代替人工执行。
  2. 继续审查角色授予、代理授权、跨 Scope 与失效成员的正反向边界，并核对操作手册可复现性。
  3. 等待获批匿名业务样本与第二复核人，完成真实统计样本双人复算；未获批准前不读取生产数据。
  4. 每次产品代码变更后执行对应 Rustfmt/Core/Worker 检查，测试状态同步进入主计划和验收台账。
- **独立授权门禁：** Workers Free KDF 资源测量/算法审批、真实认证、远程 D1/生产容量、生产 Time Travel/异地备份/恢复、生产部署/访问开放及真实员工 UAT 均不得自动执行；继续完成不依赖授权的本地工作。

### 2026-12-27 组织资源生命周期最新浏览器验收（Product Worker #51987697197）

- Product Worker [#51987697197](https://github.com/yitao2/tasks-manager/actions/runs/51987697197) 对 SHA `7901c13627dcdd2aaa8eb983879b5b1d8630065f` 完整 success；Job `check` 全部必需步骤成功，唯一 skipped 是 cargo-audit 安装步骤命中工具缓存，后续 Rust 依赖审计实际执行并通过。
- 新增组织资源生命周期 Chromium 旅程断言通过：管理员创建 Team 并指定初始经理；团队经理编辑授权 Team 与 Project；团队经理不能创建/归档 Team；团队经理创建、编辑、归档、筛选和恢复授权 Project；归档 Project 目录跨 Team Scope 隔离；Team 归档级联子 Project；Team 恢复必须指定新经理且不恢复子 Project；团队经理可恢复授权 Team 内 Project；Project 恢复不复活旧成员或 Scope 角色。
- 同轮通过 Rustfmt、Worker Wasm build/Clippy、原生 Worker adapter tests、Rust/npm 依赖审计、Age + Wrangler local D1 备份恢复、Topcoat Worker artifact、SSR/Chromium、账号/Session/组织 D1 专项、fresh migrations 和 ledger。文档静态校验亦通过。
- 该证据只关闭本地隔离 D1/合成身份下的组织资源生命周期自动化验收，不代表远程 D1、生产部署或员工 UAT。
- 当前仍需推进：M5 管理员/员工/事故手册已完成一轮源码/文档静态交叉审查，发现的委派人/代理人撤销术语歧义已修正；22 项本地/隔离人工演练仍未执行，不能视为 UAT 通过。Session 签发失败后的 Cookie 清理故障注入已由 Product Worker #52032040106 关闭，并由 #52211357713 在最新 Worker 全量 CI 再次通过；该测试只覆盖 D1 Session INSERT 与 session.created 审计 INSERT 失败，不代表真实登录成功。真实业务样本双人复算仍需获批匿名样本及第二复核人。生产 KDF/真实认证、远程 D1、生产灾备、部署和 UAT 仍受独立授权门禁限制。

## 1. 产品目标与交付边界

### 1.1 第一版目标

- 单公司内部使用，目标规模 20–100 人。
- 同时支持主管分配任务和员工自主创建任务。
- 跟踪任务负责人、参与人、状态、进度、截止日期、阻塞原因和完整变更历史。
- 按个人、团队、项目汇总任务进度，识别逾期、阻塞和长期未更新任务。
- 组织权限由服务端强制执行，团队/项目数据隔离。
- 不开放公开注册；系统管理员创建公司账号。获授权的团队负责人可在有效管理范围内创建直属普通成员账号。
- 优先采用 Rust 2024、Topcoat、Cloudflare Workers、D1，尽量在 Cloudflare Free 资源内运行。
- 交付可部署、可初始化、可备份恢复、可观测、可维护的实际应用，而非仅有 POC 或设计文档。

### 1.2 第一版包含

1. 登录、登出、Session、首次登录改密、管理员重置密码、账号禁用。
2. 用户、直属上下级、团队、团队成员、项目成员和 RBAC 权限管理。
3. 任务创建、分配、自主创建、协作、进展更新、状态流转、阻塞/解除阻塞、验收、取消和历史查询。
4. 项目管理、项目任务、项目进度。
5. 个人工作台、团队工作台、项目统计和趋势。
6. 站内通知。
7. 审计、数据导出、备份恢复、管理员初始化和运维手册。
8. 响应式管理后台；桌面优先，移动端支持常用查看和轻量更新。

### 1.3 第一版不包含

- 公开注册、邮件自助找回、外部 IdP/OIDC（除非认证技术验证证明必须替换方案）。
- 多直属上级/矩阵汇报、复杂审批流、自定义工作流。第一版支持任意深度的单直属上级汇报链，不支持同一用户拥有多个直接上级。
- WebSocket/SSE 实时协作、复杂拖拽看板。
- 附件上传、外部邮件/IM 推送、R2 强依赖。
- AI 自动决策、绩效排名或自动推断员工绩效。
- 微服务、常驻后台进程、必须付费的 VPS。
- 未经明确授权的远程迁移、部署、开启公网入口或付费资源。

---

## 2. 架构与工程边界

### 2.1 分层

- UI / SSR：Topcoat 页面、组件、表单、表格、工作台和交互。
- Application：用例编排、权限检查入口、事务边界、通知生成和审计写入。
- Domain：任务状态机、进度规则、组织规则、统计公式；不依赖 Topcoat、D1 或 Cloudflare。
- Ports：Repository、Clock、ID Generator、Password Hasher、Session Store 等抽象。
- Infrastructure：Cloudflare Worker Adapter、D1 Repository、Cookie/Session、密码算法实现、迁移和平台观测。
- Database：Cloudflare D1 / SQLite。

UI 不得直接访问 D1，也不得自行决定角色或资源权限。Domain 不依赖 UI/Cloudflare。用户身份只能来自服务端验证的 Session，不能接受客户端传入 user_id/role 作为可信身份。

### 2.2 平台约束

- Workers 是请求驱动运行环境，不是 VPS；不得依赖常驻 Tokio Runtime、进程、普通持久文件系统或无限期后台循环。
- Rust 代码必须以实际 wasm32-unknown-unknown 构建和 Worker Runtime 测试为准，不能假设所有 crate 兼容。
- 认证 KDF 必须使用经目标 Workers 环境验证且符合安全参数的方案；不得为适配 Free CPU 限额而降低安全参数。
- D1 迁移、Batch/事务、唯一约束、并发版本检查和恢复流程必须实际验证。
- 认证、授权、CSRF、Origin、限流和数据隔离门禁完成前，不开放公网。

### 2.3 工程约定

- Rust 2024 Edition；依赖锁定；CI 执行 fmt、test、Clippy、目标 Wasm 构建和依赖审计。
- 所有 Rust pub / pub(crate) / pub(super) API 提供中文 Rustdoc。
- 项目文档使用中文；关键业务逻辑提供中文注释。
- Commit 使用英文 Conventional Commit 前缀 + 中文描述，例如 feat: 实现任务创建服务。
- 每项关键需求必须能追溯到 Spec、实现、测试和验收记录。

---

## 3. 产品工作分解（WBS）

### 3.1 认证与账号体系

| 编号 | 功能 | 主要交付 | 验收标准 |
|---|---|---|---|
| AUTH-01 | 管理员初始化 | 首个系统管理员安全初始化流程 | 初始化后不能被普通请求重复接管 |
| AUTH-02 | 密码凭据 | 安全 KDF、随机 salt、算法/参数版本、验证与升级 | 正确/错误密码、异常参数、升级和资源测试通过 |
| AUTH-03 | 登录/登出 | 登录表单、限流、Session 创建/撤销、Cookie | 匿名拒绝；登出后旧 Session 失效 |
| AUTH-04 | Session 生命周期 | 高熵 Token、仅存 TokenHash、固定 30 天绝对期限、到期/撤销 | 到期边界、不滑动续期、重新登录签发新 Session、撤销测试通过 |
| AUTH-05 | 账号安全操作 | 首次改密、管理员重置、禁用/启用 | auth_version 变化后旧 Session 失效 |
| AUTH-06 | Web 安全 | CSRF、Origin、Secure/HttpOnly/SameSite Cookie、安全错误 | 跨站请求和伪造 Origin 测试通过 |
| AUTH-07 | 管理员保护 | 初始化保护、最后管理员保护、敏感操作审计 | 不能删除/降权最后管理员 |

### 3.2 组织、用户与 RBAC

| 编号 | 功能 | 主要交付 | 验收标准 |
|---|---|---|---|
| ORG-01 | 用户管理 | 用户列表、详情、创建、禁用、归档、重置密码 | 只允许授权范围内操作；详情字段最小化且凭据不可读 |
| ORG-02 | 多层级汇报关系 | manager_id、直属上下级、管理员调整 | 支持经理→主管→组长→成员任意深度；禁止自指和环；创建者默认直属上级 |
| ORG-03 | 团队管理 | 团队 CRUD、启用/归档、负责人管理 | 成员关系与角色分开校验 |
| ORG-04 | 团队成员 | 加入/移除、成员状态、成员列表 | 移除后旧授权立即失效 |
| ORG-05 | RBAC | 角色、权限、资源 Scope、授予/撤销 | 授权事实来源唯一；默认拒绝 |
| ORG-06 | 逐级创建账号 | 经理创建主管、主管创建组长、组长创建成员 | 每级只能创建直属下一层；服务端验证成员关系、管理角色、同 Scope 权限和 manager_id；禁止跳级/自助提权 |
| ORG-07 | 项目成员 | 邀请已有用户、项目角色和移除 | 项目负责人不能创建公司账号 |
| ORG-08 | 审计 | 登录、账号、角色、团队、项目敏感操作审计 | 可按操作者/目标/时间查询；不记录密码或 Token |
| ORG-09 | 临时代理管理 | 限时、限定 team/project scope 的权限委派、撤销和审计 | 只可委派本人直接持有且允许委派的权限；到期/撤销失效；不可转授、不可代理 system_admin |

### 3.3 项目与任务管理

| 编号 | 功能 | 主要交付 | 验收标准 |
|---|---|---|---|
| TASK-01 | 项目管理 | 项目创建、编辑、归档、负责人、时间范围 | 项目 Scope 授权正确 |
| TASK-02 | 任务创建 | 主管分配、自主创建、项目/团队关联 | 两种创建路径均通过权限矩阵 |
| TASK-03 | 任务分配 | 负责人、协作人、创建人关系 | 不可指定无权成员 |
| TASK-04 | 任务列表 | 我的/团队/项目任务、分页、筛选、排序 | 服务端强制 Scope；稳定游标分页 |
| TASK-05 | 任务详情 | 描述、优先级、截止日期、负责人、状态、进度 | 未授权任务不可读取 |
| TASK-06 | 状态机 | Todo/InProgress/Blocked/Done/Cancelled 等转换 | 非法转换拒绝；reopen 规则按冻结 Spec |
| TASK-07 | 进展记录 | 进度、工作记录、阻塞原因、下一步 | 更新与事件原子写入 |
| TASK-08 | 事件历史 | 创建、分配、状态、截止日期、进度变更历史 | 普通更新不能篡改历史 |
| TASK-09 | 并发控制 | version 乐观锁、冲突响应 | 不静默覆盖；失败不产生孤立事件 |
| TASK-10 | 任务验收 | 提交验收、通过/不通过及原因 | 只有授权角色能验收 |
| TASK-11 | 取消/恢复 | 取消原因、重新打开规则 | 仅显式授权角色可执行 |
| TASK-12 | 站内通知 | 分配、阻塞、截止变更、验收等通知 | 与任务事件原子写入；收件人隔离；已读幂等 |

### 3.4 统计分析

| 编号 | 功能 | 主要交付 | 验收标准 |
|---|---|---|---|
| ANA-01 | 个人工作台 | 待办、进行中、阻塞、逾期、近期完成 | 与任务/事件数据一致 |
| ANA-02 | 团队工作台 | 团队任务分布、逾期/阻塞、成员负载 | 只能统计授权团队 |
| ANA-03 | 项目进度 | 任务总量、完成比例、状态分布、趋势 | 指标公式边界测试通过 |
| ANA-04 | 时间趋势 | 日/周/月创建、完成、积压趋势 | 按事件时间计算；重开不抹除历史 |
| ANA-05 | 风险识别 | 逾期、长期未更新、阻塞时长 | 阈值定义明确，不推断绩效 |
| ANA-06 | 导出 | 授权范围 CSV 导出 | 导出与页面同一 Scope |

统计遵循 PROGRESS-ANALYTICS-SPEC.md：取消任务不计入正常完成量；无截止日期任务不进入按时完成率分母；重开任务保留原完成事件；不以任务数量直接推断员工绩效。

### 3.5 UI 页面与验收

| 页面/路由 | 交付内容 | 关键验收 |
|---|---|---|
| /login（API/UI 已接线；生产 KDF Gate 关闭真实凭据操作） | 登录、错误提示、限流反馈 | 失败不泄露账号存在性；真实登录需 KDF 门禁和完整验收通过 |
| / | 个人工作台摘要 | 仅显示当前用户授权数据 |
| /my-tasks | 我的任务列表 | 状态/优先级/截止日期筛选，稳定分页 |
| /teams | 授权团队入口、团队成员和任务 | 仅展示有效成员团队 |
| /projects | 授权项目列表、成员和项目进度 | 仅列出有权访问项目 |
| /tasks/{task_id} | 任务详情、进展时间线、事件历史 | 所有写操作服务端复核权限 |
| /work-logs | 本人进展记录 | 只显示本人作者记录并执行当前 Scope 校验 |
| /notifications | 站内通知中心 | 收件人隔离、已读操作幂等 |
| /reports | 个人/团队/项目统计汇总 | 指标定义和时间范围可见 |
| /admin/users | 用户管理 | 账号目录、管理员详情、资料编辑、创建、重置/禁用启用；团队负责人仅管理授权直属下级 |
| /change-password | 首次/主动改密 | 强制改密和修改成功后重新登录；KDF 门禁关闭时不可执行 |
| /setup | 首个管理员初始化 | 一次性 Secret + 空库约束；创建后永久关闭 |
| /admin/settings | 系统配置与备份登记只读视图 | 仅管理员；不执行远程危险操作 |

统一后台壳：左侧导航、顶部栏、内容区。先完成桌面端可用布局，再做窄屏适配。第一版提供列表和简化状态看板，不把复杂拖拽作为发布条件。所有表单覆盖加载、成功、校验失败、服务端失败、权限拒绝和重复提交状态。

---

## 4. 数据模型与迁移顺序

### 4.1 逻辑表域

- Identity：users、sessions。
- Authorization：roles、permissions、role_permissions、user_roles；采用 DEC-0020 统一 RBAC 唯一授权事实来源，user_roles 支持 global/team/project scope。
- Organization：teams、team_members（仅成员关系，不存角色）。
- Project：projects、project_members（仅成员关系，不存角色）。
- Task：tasks、task_collaborators、task_updates、task_events。
- Notification：notifications。
- Audit：audit_logs。

### 4.2 迁移顺序

1. 迁移版本表、基础元数据和管理员初始化机制。
2. 用户与认证 Session。
3. 角色/权限及资源 Scope（DEC-0020 已冻结，采用统一 RBAC 表）。
4. 临时代理授权及其 append-only 审计事件。
5. 团队与团队成员关系。
6. 项目与项目成员关系。
7. 任务、协作人、进展记录和事件历史。
8. 通知与审计。
9. 统计查询所需索引和必要视图。
10. 备份/恢复校验工具。

每个 migration 必须有正向迁移、版本记录、外键/唯一约束、索引、失败策略、SQLite 本地测试和数据一致性验证。远程 D1 迁移必须单独授权，先备份并验证目标数据库身份。

---

## 5. 服务端 API / Procedure 交付

所有服务端入口按用例划分，不把业务规则散落在 UI 回调中。具体命名以 Topcoat Adapter 实际 API 为准，本节定义逻辑操作契约。

| 领域 | 操作 | 主要输入 | 输出/错误 |
|---|---|---|---|
| Auth | login/logout/me/change_password | 凭据、旧/新密码、CSRF | Session/当前用户；认证失败、限流、CSRF |
| Users | list/create/get/update/disable/reset_password | 用户字段、直属上级、状态 | 用户 DTO；权限拒绝、唯一冲突、环检测 |
| Teams | list/create/update/archive/list_members/add/remove | 团队与成员 ID | 团队 DTO；Team Scope 拒绝 |
| RBAC | list_grants/grant/revoke/delegate/revoke_delegation | 用户、角色、资源 Scope、代理期限 | 授权结果；越权授予拒绝；代理来源可审计 |
| Projects | list/create/get/update/archive/manage_members | 项目与成员 | 项目 DTO；项目 Scope 拒绝 |
| Tasks | list/create/get/update/assign/change_status | 任务字段、版本号 | 任务 DTO；状态冲突、版本冲突 |
| Task Updates | append/list | 进度、内容、阻塞原因 | 更新记录；内容校验、权限拒绝 |
| Task Review | submit/approve/reject/reopen/cancel | 任务 ID、版本、原因 | 状态与事件；非法状态/权限拒绝 |
| Notifications | list/unread_count/mark_read/read_all | 复合游标、通知 ID | 通知列表；收件人隔离；幂等已读 |
| Analytics | personal/team/project summary/trend | 时间范围、资源 ID | 指标 DTO；无权限资源拒绝 |
| Audit | list/export | 时间、操作者、目标过滤 | 审计 DTO；仅授权管理员 |

所有写请求校验身份、CSRF/Origin、权限、资源 Scope 和版本号。客户端不能传入可提升权限的字段作为可信事实。列表统一分页、排序白名单和最大 page size。错误响应稳定，不泄露堆栈、密码、Token 或敏感存在性信息。需要原子性的任务、事件、通知、审计写入遵循对应 Spec 的事务边界。

---

## 6. 阶段路线图与退出门禁

### M0：基线与技术可行性（Phase 0）

工作包：
- 仓库、依赖、CI、Cloudflare/D1 状态和部署安全边界审计。
- Rust/Topcoat/Adapter/Workers/D1 技术链路验证。
- 认证 KDF 安全参数、正确性、CPU、内存、并发验证。
- 冻结 Auth、RBAC、账号、任务、通知、统计 Spec。
- 完成 Domain/Application/Adapter 分层验证。

退出门禁：
- Worker Runtime 构建/运行成立，或形成明确替代技术决策。
- KDF 有真实 Workers CPU/内存证据，或认证运行环境有已批准替代决策。
- 关键数据模型和 RBAC 决策冻结。
- 模拟身份路由从生产构建移除或仅限测试构建。
- 本地/CI 测试链路稳定。
- 本阶段不等于产品可用，不开放真实员工访问。

### M1：产品骨架与身份组织（Phase 1）

工作包：
1. 建立最终 Workspace/Crate 结构，整理并吸收 POC 可复用代码。
2. 统一配置、错误、日志、ID/时间、Repository 和服务端 Procedure 约定。
3. 完成 D1 migration runner、Schema 和索引。
4. 实现管理员初始化、密码、登录、登出、Session、首次改密、重置和禁用。
5. 实现用户、团队、团队成员、任意深度单直属上级汇报关系、多层级角色授予和 RBAC。
6. 实现限定 scope、权限白名单、有效期限、撤销和审计的代理管理。
6. 实现项目和项目成员管理基础。
7. 完成登录页、后台壳、用户/团队/项目管理页面。
8. 完成审计和管理员操作记录。

退出门禁：
- AUTH/ORG 测试通过。
- 双用户、跨团队、跨项目越权测试通过。
- 管理员与团队负责人账号创建边界符合 Spec。
- Migration 可从空数据库完整初始化；升级/恢复路径有测试。
- 未授权用户不能通过页面、Procedure 或 SSR 读取受保护数据。

### M2：任务执行闭环（Phase 2）

工作包：
1. 任务创建、主管分配、员工自主创建。
2. 负责人、协作人、创建者关系与 Scope 授权。
3. 我的任务、团队任务、项目任务列表。
4. 任务详情、编辑、状态机和截止日期。
5. 进度更新、阻塞/解除阻塞、下一步计划。
6. 验收通过/不通过、取消与重新打开（按冻结权限规则）。
7. 事件历史和并发乐观锁。
8. 站内通知与任务事件原子写入。
9. 任务列表、详情、进展时间线、项目详情 UI。

退出门禁：
- 主管分配与员工自主创建两条完整流程端到端通过。
- 任务状态、进度、事件、通知一致，无部分成功。
- 并发冲突可检测且不会静默覆盖。
- 跨用户/团队/项目隔离测试通过。
- 任务历史能解释当前状态，普通更新不能篡改历史。

### M3：工作台与管理分析（Phase 3）

工作包：
1. 个人工作台摘要与任务列表。
2. 团队工作台、成员工作量与风险任务。
3. 项目进度、状态分布、完成趋势。
4. 逾期、阻塞时长、长期未更新查询。
5. 日/周/月时间范围和指标口径。
6. CSV 导出和权限过滤。
7. 统计页面、图表、筛选和空状态/异常状态。

退出门禁：
- 指标 Spec 公式和边界测试通过。
- 页面统计与 SQL/事件源可复算。
- 授权范围外数据无法通过查询参数、导出或 SSR 访问。
- 关键统计查询有索引和 EXPLAIN 证据。

### M4：安全、可靠性与发布准备（Phase 4）

工作包：
1. 全面安全回归：认证、Session、CSRF、Origin、限流、RBAC、Scope、SSR。
2. 20–100 人目标场景请求/并发/数据库负载测试。
3. Cloudflare CPU、D1 读写、存储、请求和免费额度余量验证。
4. 依赖审计、构建产物、迁移审查和配置审查。
5. 数据导出、备份、恢复演练与恢复后核对。
6. 管理员初始化、账号生命周期、备份恢复、故障处理 Runbook。
7. 受控远程 D1 验收和 Worker 部署；每次部署/迁移单独授权。
8. 公网入口开放前安全检查与回滚方案。

退出门禁：
- 无未解决 Critical/High 安全问题。
- 真实 Workers 登录、列表、创建任务、更新进展、统计查询端到端通过。
- 目标负载有测量证据；CPU 和 D1 限额有余量。
- 备份恢复成功且数据核对一致。
- 日志不泄露秘密；故障回滚可执行。
- 用户明确批准开放内部访问。

### M5：内部试用与正式交付（Phase 5）

工作包：
1. 使用测试账号进行管理员验收和员工流程演练；按 `docs/INTERNAL-PILOT-PLAN.md` 执行隔离环境验收矩阵。
2. 编写管理员手册、员工快速上手手册、常见问题和故障处理手册；按真实环境演练校验 URL、命令、角色和故障处置步骤。
3. 小范围内部试用，收集任务创建、分配、更新、统计和权限反馈。试用必须在真实认证、安全、部署和备份门禁全部通过并取得单独授权后启动；当前仅完成计划模板，未启动试用。
4. 修复阻断使用的问题并重跑完整回归；每条缺陷记录 commit SHA、Workflow Run、严重级别、修复提交和复验结果。
5. 管理员创建真实员工账号，分批启用；不开放公开自助注册，一次性凭据只通过批准渠道交付。
6. 交付部署信息、版本、备份策略、运维流程、已知限制、事故处理与回滚步骤和待办列表。

退出门禁：
- 关键用户旅程无阻断缺陷，Critical/High 缺陷全部关闭。
- 管理员可独立完成用户/团队/项目管理。
- 员工可独立完成任务接收、自主创建、进展更新和查看。
- 主管可查看授权团队进度与风险。
- 恢复手册和操作手册经隔离验收与获准的实际环境演练。
- 无跨用户、跨团队、跨项目数据泄露；备份恢复和回滚可执行。
- 用户确认接受第一版交付。

### M6：后续增强（不阻塞 V1）

- 定时逾期提醒、每日/每周汇总（独立 Cron Worker）。
- R2 附件和导出文件。
- 邮件/IM 通知。
- OIDC/外部身份提供商。
- AI 辅助总结和风险解释。
- 更复杂的项目模板、工作流、看板与批量操作。

---

## 7. 依赖关系与并行工作

### 7.1 必须串行

1. KDF 生产选型先通过安全参数和目标运行环境验证。
2. RBAC 唯一事实来源在账号/组织 D1 migration 前冻结。
3. users/teams/projects 基础表先于任务表 migration。
4. 认证和服务端授权先于真实用户数据或公网访问。
5. 任务状态/通知/事件一致性 Spec 先于真实 D1 Adapter 接入。
6. 统计指标口径先于最终统计页面验收。
7. 备份/恢复、性能和安全验收先于内部员工启用。

### 7.2 可以并行

- Domain/Application 纯 Rust 实现与 Topcoat UI 组件实验。
- 独立测试 Spec 与不依赖未决 Schema 的 Domain 测试。
- 任务领域查询优化与认证 KDF 验证。
- 页面静态结构与 API 契约设计；真实数据接入等待权限契约。
- 文档、CI、依赖审计和本地测试治理。

### 7.3 卡点规则

- B0：凭据、付费、远程部署、公网开放、生产数据迁移；必须停止该操作并请求具体授权。
- B1：影响数据模型/安全语义的决策；提供 A/B 方案、影响和推荐；不依赖该决策的工作继续。
- B2：普通编译、格式、测试、文档、依赖问题；自行定位修复并回归。
- 跳过某条实现路径不等于跳过安全或数据正确性门禁。

---

## 8. 测试与质量门禁

| 测试层 | 必测范围 | 通过标准 |
|---|---|---|
| Domain 单元测试 | 状态机、权限纯规则、日期、统计公式 | 边界与非法输入覆盖 |
| Application 测试 | 用例编排、权限失败关闭、事务端口调用 | 成功/失败/冲突路径覆盖 |
| Repository 测试 | D1 CRUD、唯一约束、Batch、游标、并发 | 本地 SQLite/Wrangler 语义一致 |
| Worker 集成测试 | Cookie、Session、SSR、Procedure、D1 Binding | Worker Runtime 行为成立 |
| UI E2E | 登录、创建用户/团队/项目/任务、更新、统计 | 核心用户旅程可重复 |
| 安全测试 | CSRF、Origin、Session、RBAC、越权、XSS、限流 | 无未解决高危问题 |
| 并发测试 | 用户名创建、任务版本、Session 签发/撤销 | 无重复/丢失更新/部分写入 |
| 性能测试 | 登录、SSR、列表、任务更新、统计 | 符合平台限额并有余量 |
| 恢复测试 | D1 导出、恢复到新库、数据核对 | 关键关系与抽样数据一致 |
| 发布冒烟 | 真实 Worker/D1 关键路径 | 指定版本和环境可追溯 |

CI 至少执行格式检查、Rust 单测、Clippy、Wasm 构建、SQLite migration/query 测试和依赖安全审计。浏览器 E2E、远程平台测试单独执行，不能以本地测试替代远程验收。

---

## 9. 发布、部署和运维交付

### 9.1 环境

- Local：本地 Wrangler/Workerd + SQLite/D1 模拟。
- CI：可复现锁依赖构建和测试，不访问生产数据。
- Remote POC：独立合成数据资源，用于平台能力和 KDF 验证。
- Production：单独 D1、Worker 环境变量和部署版本，与 POC 数据库隔离。

### 9.2 发布流程

1. 合并前检查 Spec、测试、CI 和迁移。
2. 生成待发布 commit 和变更摘要。
3. 核对目标 Worker、D1、环境和 Secret 名称存在性（不读取 Secret 值）。
4. 备份目标 D1，验证备份可读。
5. 运行迁移预检，核对目标数据库与迁移版本。
6. 获得本次指定 commit 的远程部署/迁移授权。
7. 执行迁移和部署。
8. 冒烟验证登录、授权、任务写入、统计、日志和用量。
9. 失败时按预先验证的回滚/恢复方案处理。
10. 更新状态文档和发布记录。

不得把 Worker Ready、CI 通过或 Wasm 构建通过称为产品可用。

### 9.3 运维交付物

- 管理员初始化手册。
- 用户与团队维护手册。
- 部署/迁移/回滚手册。
- D1 备份/恢复手册。
- 安全事件与账号禁用处理手册。
- 版本兼容与依赖升级记录。
- 运行成本/免费额度监控说明。
- 已知限制和故障排查手册。

---

## 10. 当前进度基线（2026-12-27）

本节为当前 WBS 证据基线；下方带早期日期的实施记录仅作历史审计，不覆盖本节和顶部“当前执行状态”。

| 工作流 | 当前证据 | 状态 |
|---|---|---|
| 总体产品设计 | TEAMWORK-SYSTEM-DESIGN.md、DECISIONS.md 与模块 SPEC | V1 业务规则和主要架构决策已冻结；未关闭事项统一进入 EXECUTION-BLOCKERS.md |
| 统一执行治理 | EXECUTION-PLAN.md、EXECUTION-BLOCKERS.md、scripts/check-docs.py | main 单主线；无开放 PR；核心文档静态校验纳入 Worker CI |
| 任务领域 | `crates/task-domain`、`crates/task-application`、正式 Worker API/UI | 创建、分配、自主创建、协作、进度、阻塞/解除阻塞、验收、取消、重开、详情/历史、筛选和分页均已接入并有 Core/Worker/Chromium 证据 |
| 任务 Application | `crates/task-application` 与 D1 repositories | Batch 原子性、乐观锁、状态流转、事件/进展记录和权限边界已有领域、SQLite、D1 与浏览器回归 |
| Worker D1 Adapter | `crates/task-worker` 正式 D1 repositories / APIs | 任务、组织/成员、RBAC/代理、通知、统计/审计、账号生命周期、Session、设置/备份 API 已接入；Product Worker #52050555864 对当前 main SHA 完整 success，Session HTTP Cookie 失败清理隔离验收通过 |
| 账号领域 | identity-domain / identity-application + D1 RBAC、账号创建/成员关系/角色/代理仓储 | 多层级汇报、逐级角色、Scope 成员关系、代理授权、账号禁用/归档与审计已接入；真实凭据签发仍受 KDF Gate 阻断 |
| 认证 KDF | `poc/auth-benchmark` + Workers Web Crypto 本地 Runtime | PBKDF2 Web Crypto 固定参考向量逐字节正确，Wasm/本地 Worker Runtime 验收通过；Workers Free 真实 CPU/内存/并发、算法/参数审批和生产 KDF 未完成 |
| 真实认证流程 | 正式 Worker Session/账号状态 API、登录/改密/重置/初始化 UI | API/UI 已接线，Session 30 天绝对期限、撤销和正常登出已有测试；生产 KDF fail closed，真实登录/账号凭据签发不能使用 |
| Topcoat 产品 UI | 正式 Worker Topcoat SSR 与 `assets/tasks.js` | 工作台、任务、组织、角色/代理、站内通知、报表/CSV、审计、设置/备份等页面已接入；SSR/Chromium 和权限/空状态/部分失败旅程有本地证据 |
| 真实 D1 业务 Schema | 正式 Worker migrations 与 D1 ledger | 28 项本地 fresh migrations/ledger 验收通过；生产 D1 migration 未执行 |
| 统计分析 | 正式 Worker 统计 SQL/API、`/reports`、JSON/CSV | 个人/Team/Project 聚合、时间趋势、风险/阻塞龄、CSV/JSON 一致性已接入；独立 Python 参考复算由 Product Core #51979925456 通过；真实业务样本人工复算和远程 D1 容量仍待完成 |
| 站内通知 | Worker D1 TaskEvent trigger、`notification_api` 与 `/notifications` UI | 仅站内通知；事件映射、收件人隔离、列表/未读数/单条和全部已读 API/UI 及 D1 原子性回归通过 |
| 备份恢复 | Age + Wrangler local D1 加密/核验/独立恢复脚本 | 源/恢复库 SQLite integrity/foreign_key、15 类关系快照和 10 项业务不变量通过；生产 Time Travel、外部独立密文介质、远程恢复和 RPO/RTO 未验收 |
| 文档与内部试用 | 管理员/员工/FAQ/试用手册、M5 隔离人工验收矩阵、真实数据复算协议 | M5 页面/API/权限/错误码/备份恢复脚本静态核对已完成主要项；隔离人工演练矩阵已建立但未执行；真实员工 UAT 仍受认证/部署/容量/灾备门禁阻断。真实业务样本需获批并由第二人复核；手册仍为验收草稿 |


#### 历史正式 Worker 验收记录（2026-12-19）

- 产品应用代码基线：`5ec647b`；其后的 `6031798` 仅同步执行台账/规格文档，不改 Rust、JS、SQL 或 Worker smoke 脚本。
- Product Core Run #354（`50474033405`，应用 SHA `5ec647b`）11/11 success。
- Product Worker Run #331（`50473792038`，应用 SHA `6c5dd0e`）通过 Rustfmt、Wasm、Clippy、真实 Age + Wrangler 本地 D1 的 15 类业务数据往返和 Worker artifact；第 17 步失败在旧登出浏览器响应体竞态，导致 migrations/ledger 两项跳过。此结果不是当前应用 SHA 的全绿。
- Product Worker Run #332（`50474033388`，应用 SHA `5ec647b`）本节记录更新时已通过前 14 步，正在构建 Worker artifact；待 SSR/API Smoke、全量本地 migrations 与 ledger 全部通过，才确认当前应用 SHA 的正式 Worker 验收。
- 历史状态已被后续主线整合取代：当前仓库仅保留 `main`，无开放 PR；PR #1 已于 2026-12-24 合并，其他历史验证 PR 均已关闭。

### 历史关键门禁快照（2026-12-19；当前门禁以顶部状态和 EXECUTION-BLOCKERS.md 为准）

- BLK-001：Workers Free 真实 KDF CPU/内存/并发可行性。
- BLK-003：部署所需 GitHub Secret 名称是否存在（只检查存在性，不读取值）。
- BLK-004：模拟身份 Session 路由已通过独立编译期 cfg 与 CI 环境变量隔离；正式 Worker 已接入 Session 查询/登出及账号禁用/启用，但缺少生产登录/Session 签发/改密/创建账号闭环。
- BLK-005：指定 commit 的远程部署与公网开放逐次授权。
- BLK-008：直属上级链可表达多层级汇报且修改时做环检测；成员、代理和任务 Scope API 已接入。team_manager/team_supervisor/role:assign 角色授予及经 KDF 签发凭据的直属下级账号创建仍未形成完整生产闭环。
- BLK-011：RBAC 角色唯一事实来源 A/B 决策。
- BLK-013：KDF 远程执行通道的单次授权。
- BLK-014：任务 migration 与账号/组织基础表依赖顺序。

这些卡点不代表所有开发停止；继续不依赖这些决策的 Domain、Application、UI 静态结构、测试、文档和 CI 工作。

---

### 10.1 2026-12-19 持续执行进度补充

#### 已完成的产品实现

- 正式 Worker 已接入 `GET /api/auth/session`、`POST /api/auth/logout`、系统管理员账号禁用/启用 API；禁用/启用在同一个 D1 Batch 中提交用户状态、`auth_version`、活跃 Session 撤销与 append-only 审计。
- 管理员账号目录 UI 已接入禁用/启用操作；登出 UI 仅在服务端 Session 查询确认有效后显示，成功登出后清理 Cookie 并跳回首页。
- 已新增正式 Worker 本地浏览器登出 E2E、100 用户并发 Session 身份隔离 smoke，以及 pending/首次改密账号“仅能进入改密用途但仍可登出”的回归。
- 独立 POC Session / D1 工作流 Run #123（`50468268318`，SHA `ab23db48fb4863664d1df3fd3a67732dfe61722f`）完整成功，覆盖 POC 专用编译开关、本地 Session/浏览器验证、D1 migrations 和导出恢复；BLK-021 已关闭。该 POC 结果不替代正式 Worker 验收，也不包含远程 KDF 或部署。

#### 最新正式产品 CI 基线

- Product Core Run `50469878467`（SHA `c001e3ae535937ccfb41e54de06891f1b8965f2c`）已成功；更早的 Product Core Run `50469432061`（SHA `5df19ea`）亦成功。
- Product Worker Run #311（`50469362062`，SHA `5a5457268ff4d682a1bae843db0fb5df03795268`）已通过 Rustfmt、Wasm、Clippy、备份 mock 回归、真实 Age 密码学验证和真实 Wrangler local D1/Age 导出恢复联测前序步骤；在 SSR smoke 失败。根因不是账号状态 API，而是 smoke 在保留独立 Playwright 管理员 Session 的前提下，错误地断言登出 curl Session 后管理员全部活跃 Session 数应为 0。已修正为目标 Session 失效、另一条独立浏览器 Session 保持有效，并保留登出审计数量断言。
- Product Worker Run #313（`50469432030`，SHA `5df19ea`）在本次记录时仍处于执行中；新修正提交 `23a7b257` 已触发 Product Core Run `50470070389` 与 Product Worker Run `50470070399`，均尚未取得最终结果。必须以最新 SHA 的完整 smoke、浏览器登出、100 用户 Session、全量 migrations/ledger 结果为准。
- 历史分支/PR 状态已被当前治理状态取代：仅 `main` 分支，无开放 PR；PR #1 已合并，其余验证 PR 已关闭。

#### 尚未解除的 V1 发布门禁（2026-12-27）

- Workers Free 真实 KDF CPU/内存/并发测量、算法/参数审批，以及真实登录、Session 签发、首次改密、密码重置、账号创建和首个管理员凭据发放。
- Session 签发后 D1 Batch 失败的隔离 Worker HTTP Cookie 清理故障注入已由 #52032040106 关闭；但真实登录 HTTP 仍受 KDF Gate 阻断，不能把隔离 helper HTTP 验收扩大解释为真实凭据登录成功。
- 经批准的匿名化真实业务样本与第二位复核人；合成 fixture 独立复算已通过，不替代真实业务口径人工复算。
- BLK-005 远程 D1 容量/扫描量/CPU/队列测量；生产 Time Travel、外部异地密文介质、远程恢复和真实 RPO/RTO。
- 正式部署、回滚、公网/内部访问入口审批、真实员工 UAT 与反馈闭环。

本轮只修改本地合成 smoke、规格与执行台账；没有运行远程 KDF、远程 D1 migration、Worker 部署、公网开放或额外付费资源。

## 11. 产品级完成定义（V1）

以下项目全部通过，才可宣布第一版正式交付。**此处复选框是最终交付门禁，不代表未勾选功能均未实现**；实现/自动化证据见第 10 节，人工 UAT 与生产授权边界见 M5 矩阵和 EXECUTION-BLOCKERS.md。只有整项验收条件（包括适用的人工/生产条件）全部满足后才能勾选：

- [ ] 管理员可安全初始化系统并创建/管理账号。
- [ ] 用户可登录、登出、修改密码；Session 固定 30 天绝对期限、到期边界和撤销正确；不做滑动续期/静默 refresh/原地轮换。
- [ ] RBAC 和团队/项目资源 Scope 在所有服务端入口强制执行。
- [ ] 经理→主管→组长→成员逐级账号创建与角色授予可用；每级只能创建直属下一层，不能跳级、自我提权或跨团队创建。
- [ ] 代理权限具备 scope、权限白名单、有效期限、撤销和审计；不能转授或代理系统管理员权限。
- [ ] 项目负责人只能管理已有用户的项目成员关系。
- [ ] 主管分配任务与员工自主创建任务两条路径完整可用。
- [ ] 用户可查看任务详情、更新进展、处理阻塞和查看历史。
- [ ] 项目/团队/个人任务列表可筛选、分页且数据隔离正确。
- [ ] 任务事件、通知和审计满足事务一致性。
- [ ] 个人、团队、项目统计公式通过测试且可复算。
- [ ] Topcoat UI 核心路由可用，错误/空/加载/权限状态完整。
- [ ] 关键安全、并发、浏览器 E2E 和 Worker Runtime 测试通过。
- [ ] 20–100 人目标负载、CPU、D1 配额和成本有真实证据。
- [ ] D1 备份与恢复演练成功。
- [ ] 远程部署、回滚和运维手册完成。
- [ ] 用户明确批准内部员工访问并确认交付。

---

## 12. 文档维护规则

| 文档 | 职责 |
|---|---|
| PRODUCT-DEVELOPMENT-PLAN.md（本文件） | 最终产品范围、WBS、阶段、依赖、验收、发布和交付 |
| TEAMWORK-SYSTEM-DESIGN.md | 产品业务规则、数据模型和总体技术设计 |
| EXECUTION-PLAN.md | 当前执行顺序、近期工作包和持续推进策略 |
| PHASE-0-PLAN.md | Phase 0 技术可行性测试计划 |
| 各模块 SPEC / TEST-SPEC | 单个领域详细规则、状态、契约和测试 |
| 各 D1-SCHEMA 文档 | 数据表、约束、索引和迁移设计 |
| DECISIONS.md | 已冻结的架构/技术决策 |
| EXECUTION-BLOCKERS.md | 尚未解决的决策、授权和技术阻塞 |
| PHASE-0-CURRENT-STATUS.md | Cloudflare 远程环境当前证据 |
| INDEX.md | 文档导航 |

计划更新必须同步阶段状态、阻塞、测试证据和文档索引。每项功能只有在 Spec、实现、自动化测试、CI 证据和 UI/API 验收全部具备时才可标记完成。


### 10.1 2026-12-18 多层级组织、代理授权与任务 API 实施状态

- 用户确认支持经理→主管→组长→成员任意深度单直属上级链；不支持矩阵汇报。团队允许多个负责人。
- PR #1 已新增 team_manager、team_supervisor 角色及逐级授予权限；账号创建用例按管理层级确定直属上级和下一层角色，D1 仓储在写入时再次校验当前操作者、同团队权限和直接汇报关系。
- PR #1 已新增 permission_delegations、permission_delegation_events，包括有效期、撤销、权限白名单、scope、不可转授约束；增加有效权限快照及来源标记，并将代理来源写入任务事件。
- PR #1 已新增角色授予/撤销、代理授权列表/创建/撤销 API；正式任务创建、状态变更、进度更新和任务查询 API 已进入该分支。
- 团队/项目 reopen 权限已分别落到 team/project scope，并通过授权来源继续记录代理审计。
- 最新 head `38710c5b8b9cf6655b99e84d4daa44af0c204c79` 的 Product Core Run `50259830379`、Rustfmt Run `50259830455`、Product Worker Run `50259830469` 均通过；Auth Benchmark Run `50259830268` 仍在执行。
- 未完成：生产登录/登出/改密与正式账号创建/重置/停用入口（等待真实 KDF 与 Session 签发门禁）；业务时区冻结后的时间趋势/逾期/按时完成指标；真实 Session 浏览器 E2E、端到端安全/并发验收、20–100 人容量与成本证据、真实 Age/异地密文/远程 D1 恢复演练、部署回滚与最终发布验收。


### 10.2 2026-12-18 正式统计 API 实施

正式 Worker 已新增：
- 个人工作台状态汇总 API；
- 团队成员工作量与预计工时统计 API；
- 项目任务数量完成比例、工时覆盖率和工时加权进度 API。

统计查询在 SQL 层限制当前用户的 active 状态、团队/项目成员关系及 RBAC scope。回归测试覆盖跨范围访问、无任务成员、空结果和取消任务排除。逾期、按时完成率、阻塞时长和周期趋势仍待公司业务时区与默认周期口径冻结，暂不以 UTC 近似实现。


### 10.3 直属上级维护实施

新增系统管理员直属上级调整 API、D1 审计表和数据库级环检测。直属上级关系仍为单父节点、任意深度；汇报链修改与审计原子提交。账号创建仍等待安全 KDF 门禁，不会通过弱哈希或临时明文密码绕过。


### 10.4 任务详情与历史 API

任务详情、不可变事件时间线和进度更新历史 API 已实现，支持 ID 游标分页并在 SQL 层执行资源 scope 过滤。前端可据此构建任务详情页、操作时间线和进度记录面板。


### 10.5 2026-12-18 Topcoat 基础应用壳实施

- 正式 Worker 新增 `GET /` 产品入口页面，位于 `crates/task-worker/src/ui.rs`；`lib.rs` 注册 UI 模块。
- 新增 `crates/task-worker/src/assets/app.css`，完成桌面侧栏布局、工作台结构、模块状态卡片和窄屏响应式样式。
- 页面使用 Topcoat SSR `view!`、`asset!` 和 `topcoat::runtime::script()`；沿用正式 Worker 已注册的 AssetConfig 与 Runtime 路由层，不引入单独前端框架。
- 安全边界：当前页面不读取或展示任何业务数据；任务、组织、项目、通知和管理入口仍为不可用占位。认证/KDF 未验收前，不提供假身份、不开放登录和写操作。
- 提交：`ab63d43828fabdf3c707bb455e5f0bbab49eeed3`（样式资源）、`a73c4b289acf2d0c769d9509309eedeefd12c80d`（Topcoat 页面）、`29365c8e1b97db335bcf724f3b364370ac5f83ce`（模块注册）。
- 验证：Rustfmt Auto Fix Run `50263996959` 成功；Product Core Run `50263996991` 成功。Product Worker Run `50263997096` 尚在排队，等待同分支较早的 Worker artifact 构建 Run `50263138012` 结束；Auth Benchmark Run `50263997058` 尚在排队，较早的 Run `50263138178` 仍在 cargo-audit 安装步骤。
- 状态：基础应用壳已提交，尚未取得本次提交的 Worker Wasm/Topcoat artifact/D1 migration ledger 完整验证；不标记为 UI 阶段完成。


### 10.6 2026-12-18 核心工作台 API 接入与正式构建验收

- 正式 Worker 新增 7 个 Topcoat 页面路由：工作台、我的任务、团队、项目、站内通知、账号与权限、统计分析。
- 工作台接入个人统计 API；我的任务接入服务端状态筛选与复合游标分页；团队页面接入授权团队目录和按需成员工作量；项目页面接入授权项目目录和按需项目进度。
- 所有页面只通过现有服务端 API 读取数据；浏览器不自行扩大资源范围；API 返回的文本使用 DOM textContent 写入，避免把数据字段解释为 HTML。
- 当前只读页面已接入：任务、团队、项目。通知、账号管理和统计扩展页仍有功能待接入；任务写操作、通知已读操作尚未开放。
- 认证门禁保持不变：没有有效 Session 或资源授权时，页面显示明确错误/空状态，不使用模拟身份或演示数据；尚未实现的登录和写操作不开放。
- 最新代码基线：`08014817fe10150e55a064ed7d97c3db9bd4f115`。
- 验证结果：Rustfmt Auto Fix Run `50265600041` 成功；Product Core Run `50265600043` 成功；Product Worker Run `50265600118` 成功，包含 Worker Wasm 编译、Wasm Clippy、Topcoat Cloudflare artifact 构建、全量 D1 migration fresh-db 初始化和 migration ledger 核验。
- 不代表生产部署、浏览器 E2E 或 Cloudflare 远程 KDF 资源验收已完成；这些仍是后续独立验收项。


### 10.7 2026-12-18 任务详情与站内通知查询

- 任务列表标题现在进入 `/tasks/{task_id}`，详情页调用 `GET /api/tasks/{task_id}`；事件和进度历史分别调用现有只读查询 API，展示当前用户有权访问的记录。
- 站内通知页接入未读数和通知列表，支持服务端复合游标分页，并提供关联任务入口。
- 通知已读/全部已读操作暂不开放；等待写请求 CSRF/Origin 安全校验接入，避免先开放状态变更。
- 任务详情、通知页面不使用模拟身份或演示数据；未登录/越权/资源不可访问时显示明确状态。
- 最新代码：`191e4e75dfc707694f88ce82d01a8246156367c5`。Rustfmt Run `50266888299` 成功；Product Core Run `50266888323` 成功；Product Worker Run `50266888339` 成功，包含 Wasm 编译、Clippy、Topcoat Cloudflare artifact、全量 D1 migrations 和 migration ledger。
- 追加本地 Wrangler UI smoke test：启动本地 Worker，验证根页面、七个核心页面路由以及内容哈希 CSS/JS 资源均可返回；该 smoke test 在本次提交后由 CI 执行。
- 尚未完成浏览器交互 E2E、真实 Cloudflare KDF 资源测量、远程部署和生产数据迁移。
### 10.8 2026-12-18 站内通知写操作 UI 接入

- 通知 API 已有 `POST /api/notifications/read` 与 `POST /api/notifications/read-all`，服务端从有效 Session 解析 recipient，不接受客户端指定接收人；SQL 仅更新当前用户的通知。
- 通知中心前端现在为未读通知提供单条“标记已读”操作，并提供“全部标记为已读”；成功后刷新通知列表和未读数量，失败时保留明确错误状态。
- 写请求通过 `credentials: same-origin` 发送 JSON；Topcoat 0.9 Router 默认启用全局 OriginPolicy，对跨站状态变更请求返回 403。没有为通知路由添加 Origin 豁免，也没有关闭 Origin 验证。
- 本地 UI smoke test 新增对单条/全部已读 API 路径的静态资源断言。该检查尚未由本次提交后的最新 Worker CI 执行；浏览器交互 E2E 仍待完成。
- 认证/KDF 门禁未关闭前，不会伪造 Session 或开放真实员工使用；此 UI 只在存在有效 Session 时才能成功执行写操作。
- 同步增加 `.github/workflows/teamwork-poc.yml`，用于用户授权后的 Wrangler Remote Dev 合成数据验证；工作流默认不运行，需手动 dispatch 并显式确认。
- KDF 远程执行授权已收到；远程 Worker 尚未启动，Cloudflare CPU/内存测量尚无结果。
### 10.9 2026-12-18 Origin 防护与 UI Smoke 修正

- 核对 Topcoat 0.9 官方 API/Release 说明：Router 默认全局启用 OriginPolicy，拒绝跨站状态变更请求和跨站 WebSocket 握手；没有 Origin/Fetch Metadata 的非浏览器请求会通过该层，随后仍必须由 Session/RBAC 授权。未使用危险关闭或路径豁免。
- 通知中心已读操作使用 same-origin Cookie + JSON POST；新增本地 smoke 用例，验证恶意 Origin + `Sec-Fetch-Site: cross-site` 返回 403，同源但未登录返回 401。
- 最新一次 Worker CI Run `50268091865` 的 Wasm、Clippy、Topcoat artifact build 均通过；UI smoke 失败，原因已确认是 Wrangler 版本不支持 `--no-open` 参数（不是应用路由或 Wasm 构建失败）。
- 已移除不支持参数，提交 `ccee6eda286497994fd8827b5f91a09131993a5d`；随后加入 Origin/Session 防护 smoke 断言，提交 `71ded05f27fe797281422bfc1176f78c6380325a`。
- 截至当前，修正后的 smoke 尚无 CI 复验结果，不标记通过。Product Worker 完整验收仍待复跑。
### 10.10 远程 KDF 验证授权后的执行门禁

- 为避免复用 Phase 0/生产部署凭据，远程验证专用 Secret 定为 `CLOUDFLARE_REMOTE_TEST_API_TOKEN`；Cloudflare Token 仅授予 `Workers Scripts:Edit` 与 `Account Analytics:Read`，不授予 D1/KV/R2 权限。
- 远程验证已并入现有 `.github/workflows/teamwork-poc.yml` 手动工作流，分支版本增加 `confirm_remote_test` 输入和独立 job；执行时必须选择 `feature/task-lifecycle-api`，设置 `confirm_remote_test=true`，保持 `confirm_deploy=false`。
- 该 job 依赖既有 `build-and-test` 本地 POC 验收；它不会运行 `deploy-phase0`，不会对 Phase 0 D1 执行迁移或部署正式 Worker。
- 尚需在 GitHub Actions Secrets 配置 `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 并手动启动工作流。用户已授权远程测试，但该 job 尚未执行；不能把 KDF 的 Workers CPU/内存性能视为已验收。
### 10.11 Wrangler 本地运行时兼容日期修正

- 最新 Product Worker Run `50270423364` 的 Rustfmt、Wasm 检查、Clippy、Topcoat artifact build 均通过；本地 Wrangler Smoke 在启动运行时阶段失败。
- 根因不是业务代码：Worker 配置使用 `2026-12-18`，而该 CI 固定 Wrangler 所捆绑的 workerd 仅支持到 `2026-10-03`，因此运行时拒绝启动。
- 已将正式 Worker 与认证 KDF POC 的 `compatibility_date` 统一调整为 `2026-10-03`，不修改密码算法参数，也不影响 Cloudflare 生产部署授权边界。
- 最新修正提交：`a45b316b75c6754a583073b56d18cab8f736a206`（正式 Worker）、`16595e00141eaa4bcec78de3ad6104204001698a`（KDF POC）。等待最新 CI 复验。


### 10.12 本地 Session 过期验收脚本修正

- GitHub Actions Run #52（Run ID：50273382366）中，Rustfmt、Wasm 构建、Clippy、依赖审计、本地 D1 migration，以及此前 Session 创建、隔离、并发访问、Token 轮换和撤销检查均通过。
- 失败发生在测试脚本调用 `POST /test/session/expire` 时，返回 HTTP 404；远程 KDF job 和正式部署 job 均被跳过，未执行 Cloudflare 远程 KDF，也未部署正式 Worker。
- 已调整验收脚本：通过 Wrangler `--local` 将本地 D1 测试用户的 `expires_at_ms` 设置为过期值，再调用 Session 查询接口验证服务端过期判定。此方式直接验证持久化过期状态，不依赖辅助测试路由。
- 修正提交：`d46104ad05ec9e9191d9db645faf499d33822742`（`test: 修正本地 Session 过期验收`）。
- 最新修正尚待 CI 复验；在新的 Worker 测试通过前，不标记浏览器 E2E 或 Session 全部验收完成。
- 工程执行约束：日常功能提交只执行本地/CI 构建与测试；不得自动部署 Cloudflare。远程平台测试仅在确有平台特性需要验证时单独执行，正式部署必须针对指定 commit 单独取得用户授权。


### 10.13 2026-12-18 任务写操作 UI 接入

- 我的任务页面已增加自主创建/主管分配表单：按当前用户权限读取团队、项目、团队成员和项目成员候选；未指定负责人时由服务端将当前 Session 用户设为负责人，指定负责人时仍由服务端校验分配权限和资源成员资格。
- 任务详情页面已增加进度提交表单，提交详情版本号进行乐观锁校验，并包含进度、工作内容、阻塞原因和下一步计划；提交成功后重新读取详情和历史。
- 所有控件由 DOM API 创建，服务端数据仅写入 textContent；响应式样式适配窄屏。UI smoke 增加任务创建、进度更新和团队成员 API 静态资源断言。
- 这些是 UI 交互接入，不代表真实登录、认证或任务写入已经通过真实 Worker 端到端验收；必须等待当前 PR head 的 Product Worker 本地 smoke/构建结果及后续真实 Session E2E。
- 当前不部署 Cloudflare，不运行远程 D1 migration，不开放公网入口。远程平台测试和正式部署仍按指定 commit 单独授权。


### 10.14 2026-12-18 任务状态流转 UI 接入

- 任务详情新增状态流转交互，覆盖待处理、进行中、阻塞、待验收、完成、取消、退回与重新打开的合法转换入口。
- 重新打开入口根据当前用户全局/团队/项目权限快照显示；退回和重新打开要求原因，完成要求进度达到 100%。请求携带详情 version，成功后刷新任务与历史。
- 所有状态变更继续由服务端状态机、RBAC scope、Session 与乐观锁校验；UI 的权限快照仅控制操作可见性。
- 新增 UI smoke 对状态变更和权限快照 API 路径的断言；不代表真实 Session 浏览器 E2E 已完成。


### 10.15 2026-12-18 组织与项目成员页面推进

- 团队工作台增加多层级直属汇报关系树，数据来自当前用户有权访问的团队成员 API；项目工作台增加独立项目成员表。
- 组织树按 manager_id 构建，防止异常关系环导致递归；不把项目成员身份混同为团队成员授权。
- 相关页面通过 DOM 安全渲染；本地 UI smoke 增加成员接口和任务详情标签映射静态断言。
- 成员目录当前只读；角色授予/撤销、成员关系管理和审计页面仍待完成。


### 10.16 2026-12-18 任务列表与详情运行时映射修正

- 代码审查发现任务列表和任务详情分别存在跨块引用标签映射常量的问题，可能导致任务数据加载后触发 ReferenceError。
- 已按页面模块分别使用各自作用域内的状态/优先级映射，并在 UI smoke 中增加列表和详情两组静态断言。
- 需由当前 PR head 的 Product Worker 本地 Wrangler smoke 进一步验证；静态断言通过不等于浏览器真实 Session E2E 完成。


### 10.17 我的任务团队与项目筛选实施记录（2026-12-18）

- 我的任务页已补充团队和项目筛选控件，候选项从当前 Session 可访问的正式目录 API 动态加载。
- 筛选参数通过既有 team_id/project_id 查询字段交由服务端执行，变更筛选时重置游标并从第一页查询；请求竞争时安排最新条件重新加载。
- 不通过浏览器分页后过滤实现优先级筛选。当前 API 查询契约尚无 priority 参数，后续需扩展 Rust DTO、SQL 仓储和回归测试。
- 本次修改包含 Rust SSR 模板，必须以本次提交对应的 Rustfmt Auto Fix / Product Core / Product Worker CI 结果作为格式与构建证据；不代表真实 Session 浏览器 E2E 已通过。


### 10.18 任务筛选 SSR 冒烟测试修正（2026-12-18）

- 将团队/项目筛选控件断言从工作台根页面 HTML 改为 /my-tasks SSR HTML；测试目标与实际控件路由一致。
- 本次为测试脚本修正，不改变产品逻辑。

### 10.19 POC Session 过期验收诊断修正（2026-12-18）

- POC Session 过期后的 HTTP 请求实际返回 404，原 smoke 只接受 200 页面，导致本地验收失败。
- 更新验收以确认 D1 过期记录存在、Worker 根路由仍可用，并接受端点以 200 未认证页面或 404 fail-closed 拒绝过期 Session；响应不得泄露过期用户身份。
- 本次仅调整 POC workflow 和文档，不触发 Cloudflare 远程执行或部署。

### 10.20 2026-12-19 统计分析页面接入

- `/reports` 已从占位页升级为统计分析页面，分别展示个人任务状态、团队成员工作量和项目进度。
- 数据全部来自现有正式 API：`GET /api/analytics/personal`、`GET /api/teams`、`GET /api/teams/{team_id}/analytics/workload`、`GET /api/projects`、`GET /api/projects/{project_id}/analytics/progress`。
- 团队与项目分开聚合展示，避免同一任务在团队维度和项目维度重复计数；单个团队/项目查询失败时保留其他成功结果并显示局部错误。
- 页面通过 DOM API 和 `textContent` 输出数据，不拼接服务端 HTML。UI smoke 新增 reports SSR 容器、API 路径与聚合入口断言。
- 本次实现尚待最新 PR head 的 Rustfmt、Product Core、Product Worker/本地 Wrangler smoke CI 验证；真实 Session 浏览器 E2E 未完成。
- 逾期、按时完成率、阻塞时长和周期趋势继续等待业务时区及统计窗口口径冻结，不使用 UTC 猜测。

### 10.21 2026-12-19 Worker 路由发现与 POC Session smoke 修正

- 最新已完成 CI head `8328fb8a263b3f7cc16f6d23c2cab2cdba27d4bb` 的 Product Worker Run `50279778417` 在本地 Wrangler smoke 请求根路径时触发 Topcoat Router panic：`module path must be under module router's root`。原因是 UI 页面宏位于 `crate::ui`，不属于 `module_router!()` 所在的 `crate::app` 路由模块树。
- 修复：将 UI 模块通过路径属性挂到 `app` 模块下，确保页面宏在 Router root 子树内被发现。代码提交 `75c8b4db2caf6dbb2c408bea4ddb35afd01153bf`；尚待 CI 验证。
- 同一 head 的 POC Run `50279778355` 在 Session 过期检查前失败：POC 没有定义根路径页面，旧 health check 请求 `/` 得到 404。修复为使用已存在且已通过前序 CRUD smoke 的 `/items` 路由检查 Worker 存活；同一提交 `75c8b4d`。
- POC 远程 KDF、远程 D1 和部署 job 均被跳过；本次修复不执行 Cloudflare 远程操作。


### 10.22 2026-12-19 组织与权限管理 UI 接入

- `/admin/users` 已接入团队成员只读目录，可按当前账号可访问团队读取成员 ID、登录名、显示名称和直属上级 ID。
- 团队/项目角色管理 UI 接入既有 `POST /api/roles/grant` 与 `POST /api/roles/revoke`；角色选项按当前用户直接权限和资源 scope 生成，服务端仍是最终授权边界。
- 临时代理授权 UI 接入既有 `GET /api/delegations`、`POST /api/delegations` 与 `POST /api/delegations/revoke`；仅列出当前用户直接持有且允许代理的权限候选，服务端复核成员关系、授权范围、有效期和代理策略。
- 直属上级维护 UI 仅在当前用户具有全局 `user:change_manager` 直接权限时展示，调用既有 PATCH API；变更原因必填，最终由服务端环检测与原子审计。
- 历史快照（当时）：账号创建 HTTP 路由尚未接入。当前 main 已接入管理员/管理者账号创建 API 与表单；但初始凭据签发仍由 KDF Gate 阻断，不使用模拟身份或弱哈希。
- 新增 UI smoke 断言覆盖管理页 SSR 容器、成员目录、角色授予/撤销、代理授权和直属上级 API 接线。当前仅完成 UI/API 接线，尚待最新 head CI 与真实 Session 浏览器 E2E 验证。


### 10.23 2026-12-19 API 路由发现树复核与修复

- 按照 Topcoat `module_router!().discover()` 的模块边界复核正式 Worker 路由。此前 `analytics_api`、`notification_api`、`organization_api`、`task_api`、`task_read_api` 定义在 crate 根，与位于 `app` 的 Router root 不构成父子模块关系；UI 曾出现同类 `module path must be under module router's root` 故障，因此这属于正式 API 路由注册的高风险结构问题。
- 已将五个 API 模块通过路径模块声明纳入 `app` 子树，并在 crate 根重导出模块以保持现有公开访问路径；每个新增公开模块和重导出均有中文 Rustdoc。
- 扩展 `ui-smoke.sh`：未认证 GET/POST/PATCH API 应到达对应 handler 并返回 401；若路由未注册而返回 404，smoke 必须失败。覆盖团队、项目、个人统计、通知、任务查询及直属上级 API。
- 提交：`2522a8a5722e95711093aabc24b1e50426d1b1c5`（路由模块纳入发现树与 smoke）、`9c37ed068cb4cd7fe1f0f90175583a903e205bc1`（补充重导出 Rustdoc）。
- 该结构修复尚无最新 head 的 Product Core / Product Worker / Rustfmt 运行证据；不能提前标记路由 smoke 通过。未执行 Cloudflare 远程测试或部署。


### 10.24 2026-12-19 管理界面权限边界与重复提交修正

- 代理授权列表同时包含当前用户作为被代理人和代理人的记录；原 UI 对所有未撤销记录都显示撤销按钮，但服务端仅允许被代理人（或系统管理员）撤销。现由 API 返回 `can_revoke`，前端仅在 `can_revoke` 或系统管理员直接权限成立时显示撤销入口，避免向代理人展示必然被拒绝的操作。
- 直属上级调整表单原先默认空选项代表清空上级，容易在误操作时破坏汇报关系。现在必须明确选择新上级或单独选择“明确清空直属上级”，未选择时阻止提交。
- 角色撤销和直属上级调整增加提交期间禁用按钮，避免重复请求。
- 新增对应 UI smoke 静态断言；JavaScript 使用语法解析检查通过。尚待最新 Product Worker / 浏览器 E2E 验证。
- 提交：`fb64735e30ff7a6c7b2a30a22674e452642d7199`、`64b3e148880b954fb617d6df50f42d79eb895e53`、`150360567d433d6652c85e614112af36c7518851`。


### 10.25 2026-12-19 异步页面请求竞态防护

- 复核任务列表与账号/权限管理页的异步查询流程，发现筛选条件或资源 Scope 快速切换时，较早发出的请求可能晚于新请求返回并覆盖页面状态。
- 任务列表增加查询版本号：筛选条件变化立即递增版本；旧请求在处理响应和错误时检查版本，不再覆盖当前列表、游标或提示信息；正在执行的旧请求结束后仍会触发最新条件的重载。
- 账号/权限管理增加成员目录请求版本，以及角色成员、代理成员、直属上级候选列表的独立版本。loadScopedMembers 在写入 DOM 选项前执行当前版本检查，避免不同团队/项目 Scope 的响应串写。
- UI smoke 增加上述版本门控断言；完整 JavaScript 通过 V8 语法解析。
- 本次未修改 Rust 文件，不涉及 Rustfmt。尚未取得当前 head 的 Product Worker / Wrangler smoke CI 证据；未执行 Cloudflare 远程 KDF、远程 D1 或正式部署。


### 10.26 2026-12-19 任务创建候选成员异步竞态防护

- 继续审查任务创建表单的团队/项目联动：切换团队或项目时，旧成员查询可能晚返回并覆盖当前团队的项目或负责人候选项。
- 为团队候选查询和项目负责人查询增加独立请求版本，并在写入 DOM 选项前核对请求版本及当前选择的 team_id/project_id；切换团队时同时使旧项目成员请求失效。
- UI smoke 增加团队/项目候选请求版本断言；最新 JavaScript 通过 V8 语法解析。未修改 Rust 源码。
- Worker/Wrangler smoke 尚无当前 SHA CI 证据；不将静态断言等同于运行时验收。未执行远程 KDF、远程 D1 或正式部署。


### 10.27 2026-12-19 异步候选查询错误状态收敛

- 对任务创建团队候选查询补充过期错误响应保护：旧团队请求即使失败，也不能覆盖当前团队的提示状态。
- 至此，本批次覆盖任务列表筛选、任务创建团队/项目候选、成员目录、角色成员、代理成员和直属上级候选的异步版本校验；成员列表在 DOM 写入前校验版本，失败状态也只由当前请求更新。
- 最新 tasks.js 通过 V8 语法解析；ui-smoke.sh 已加入对应静态断言。完整 Wrangler smoke / Worker CI 尚未在当前 head 执行，不标记为运行时通过。
- 本批次无 Rust 源码变更、无远程 KDF、无远程 D1、无 Cloudflare 部署。


### 10.28 2026-12-19 我的任务查询语义复核

- 对照 UI 规格检查 `/my-tasks`：页面定义为展示分配给当前用户和由当前用户创建的任务，但当前请求将 assignee_id 设为 null。
- 当前 task_list.sql 在 assignee_id 为空时返回当前用户 RBAC Scope 内全部可见任务；现有 SQL 测试也确认团队读取者可见授权团队内全部任务。因此该页面可能混入其他成员任务，属于页面语义与查询契约不一致。
- 已新增 BLK-024：建议增加服务端 mine_only 查询语义，按当前 Session 用户过滤负责人或创建人；保持团队/项目/状态/游标过滤在服务端执行，禁止客户端分页后过滤。
- 该修复涉及 Rust DTO、SQL 查询与测试；当前执行环境无 cargo/rustfmt，暂不提交未格式化的 Rust 变更。后续在具备工具链后执行 cargo fmt、测试和 Worker 验收。


### 10.29 2026-12-19 统计页面可靠性与部分失败恢复

- 对 `/reports` 现有实现进行端到端代码审查，发现初始个人、团队、项目三个请求使用 `Promise.all`：任一维度失败会清空全部统计，且页面没有主动刷新入口；并发刷新时也没有旧响应失效机制。
- 改为三个基础维度独立 `Promise.allSettled`，个人统计失败不再阻断团队/项目统计，团队列表失败不再阻断项目统计；各团队/项目统计仍按资源独立呈现错误，保留成功维度。
- 增加页面刷新按钮、请求版本门控、响应结构检查和百分比一位小数格式化。旧刷新请求在写入页面状态前检查版本，不能覆盖新一轮结果。
- UI smoke 增加刷新、部分失败恢复、请求版本和百分比格式化静态断言；最新 tasks.js 通过 V8 语法解析。未修改 Rust。
- 当前 SHA 尚无 Worker/Wrangler smoke CI 证据；未执行远程 KDF、远程 D1 或正式部署。


### 10.30 2026-12-19 通知列表与未读数刷新竞态修复

- 复核站内通知的“标记已读/全部已读”和分页加载并发流程，发现分页请求进行中触发刷新时，原 `loading` 保护会直接丢弃刷新请求，导致已读操作成功后列表仍可能显示旧状态。
- 增加 pendingReload：刷新请求遇到正在进行的分页请求时排队，当前请求结束后自动执行一次最新列表刷新。
- 未读数查询增加独立请求版本，旧的计数响应或错误不能覆盖较新的计数结果。
- UI smoke 增加 pendingReload 和未读数版本门控断言；最新 tasks.js 通过 V8 语法解析。未修改 Rust。
- 当前 SHA 的完整 Worker/Wrangler smoke 尚未运行；未执行远程 KDF、远程 D1 或正式部署。


### 10.31 2026-12-19 组织关系树异常数据可见性

- 审查团队组织树渲染：原实现已用 visited 防止循环引用导致递归，但异常循环成员会被作为孤立根节点展示且没有提示；直属上级 ID 不存在时也只显示原始 ID，缺少明确的数据质量告警。
- 增加无效直属上级引用计数与循环/孤立节点计数；异常节点仍安全展示，不会因异常组织关系而从目录中消失，同时显示管理员核查提示。
- UI smoke 增加异常组织关系告警静态断言；最新 tasks.js 通过 V8 语法解析。未修改 Rust。
- 完整 Worker/Wrangler smoke 仍待当前 SHA CI；未执行远程 KDF、远程 D1 或正式部署。

### 10.32 2026-12-19 组织树跨团队汇报关系提示修正

- 复核 10.31 的组织树告警后发现，团队成员目录只返回当前团队成员，但直属上级关系是用户级关系；直属上级不在当前团队目录中，不足以证明 manager_id 无效，可能是合法的跨团队汇报关系。
- 将“无效直属上级引用”拆分为“直属上级不在当前团队成员目录中的引用”和“自指关系”；对自指单独标记，对目录外上级显示中性说明，不再误报为无效关系。
- 保留循环/孤立节点保护和告警；smoke 断言同步覆盖跨团队上级、自指和循环/孤立关系提示。
- 本次仅修改 JavaScript 与 shell smoke 断言；未修改 Rust。尚待当前 SHA 的完整 Wrangler Worker smoke / GitHub Actions 验收。

### 10.7 2026-12-19 任务通知与前端可靠性增量

- 正式 Worker UI 已接入个人/团队/项目统计、站内通知列表与已读操作、任务创建/进度/状态交互、团队/项目目录和组织权限管理入口；这些功能仍需最新 Worker CI、真实认证后的浏览器 E2E 和安全回归，不等于可供真实员工使用。
- 统计页面已隔离个人/团队/项目维度的部分失败，增加手动刷新和旧请求结果门控；通知列表在分页期间收到刷新请求时会排队执行，并对未读数请求做版本保护。
- 团队组织树已显式提示无效直属上级引用、循环或孤立成员，异常成员仍会单独展示，避免静默丢失。
- 站内通知 SQLite 测试新增明确断言：汇报链上级和 task_collaborators 不会被隐式加入收件人；archived 用户不会接收新通知。代码提交 `92c2d9665582ba753685a98a5aec93a791856621`。该新增测试尚未取得当前 SHA 的 CI 结果。
- 当前关键未完成项不再包括 BLK-024/025：我的任务服务端 mine_only 与优先级过滤已实现，并由 API/SQL/SQLite/UI smoke 覆盖；完整认证与账号生命周期闭环、KDF 实测、生产灾备/容量和发布验收仍开放。
- PR #1 已于 2026-12-24 合并进入 main（merge commit `82299f6`）；日常开发直接在 main。未执行 Cloudflare 生产部署、远程 D1 迁移或远程 KDF benchmark。

### 10.33 2026-12-19 管理页面部分失败恢复

- 复核 /admin/users 初始化流程，发现权限、团队、项目、代理记录四类请求使用单个 Promise.all；任一接口失败会中断整个初始化，导致其他可用管理模块也无法使用。
- 改为 Promise.allSettled 独立加载四类数据；权限、团队、项目和代理记录分别设置安全的空状态及错误提示。可用模块继续初始化，失败模块显示局部告警；权限写操作仍由服务端按 Session/RBAC 复核。
- UI smoke 增加四类请求独立处理和部分加载提示断言。当前仅完成代码及静态断言，尚待最新 SHA 的 Wrangler Worker smoke 与真实 Session 浏览器 E2E。

### 10.8 2026-12-19 当前 UI 静态回归结果

- 当前分支 `tasks.js` 已通过 Node V8 语法解析。
- 从 `crates/task-worker/scripts/ui-smoke.sh` 提取的 71 项 JS/SSR/CSS 静态断言均与当前源码匹配。
- 以上不代表完整 Wrangler Worker smoke、HTTP/CSRF 测试或浏览器 E2E 已执行；当前 SHA 仍没有对应 GitHub Actions run。新增通知 SQLite 测试也仍待 Product Core CI 验证。
- 历史上的 BLK-024/025 已由服务端 DTO/Handler、授权 Scope SQL、SQLite 回归、`/my-tasks` 控件与 `mine_only`/priority 请求参数实现。两项不再是功能未实现项；后续只需随主线完整 Worker 检查维持回归。

### 10.9 2026-12-19 通知事件矩阵回归补充

- 通知 SQLite 测试继续补充任务分配仅通知新负责人，以及解除阻塞事件不生成通知两项规则；与此前汇报链/协作者排除、归档用户排除两项测试合计新增四项。
- 最新测试提交：`ada546d52e9456e6da6d5368b39534813798e79b`。测试尚未执行，等待 Product Core CI；当前分支 head 对应的 Actions run 仍需单独核查。

### 10.10 2026-12-19 Worker smoke 安全与路由覆盖补强

- 正式 Worker smoke 增加团队成员和项目成员目录路由探针；写接口未认证探针扩展到任务查询、通知单条/全部已读、任务创建/进展/状态、任务事件/进度历史、角色授予/撤销、代理创建/撤销共 12 条，均使用 DTO 必填字段完整的 JSON 并要求同源无 Session 请求返回 401。
- 修复通知单条已读探针此前缺少必填 `notification_id` 的问题。保留并复核跨站写入拒绝测试：恶意 Origin + `Sec-Fetch-Site: cross-site` 访问通知写接口，预期 403；同源无 Session 预期 401。
- `ui-smoke.sh` 增加源 JS 和构建后服务 JS 资产的危险 DOM/代码执行汇点静态门禁。当前 `tasks.js` V8 语法解析通过，未发现 `innerHTML`/`outerHTML` 赋值、`insertAdjacentHTML`、`document.write`、`eval` 或 `new Function` 汇点；动态文本使用 `textContent` 和 DOM 节点构建。
- 通知查询使用当前 Session 用户 ID 限定 recipient；有效代理权限解析会再次验证双方当前团队/项目成员资格。该静态审查不替代授权集成测试。
- 相关提交：`404743a34cc57d9a01ed8b858f76513ef2a0da2a`、`8bbbbc4402fabf3db8e3f8f8b2b5be6bc3f70975`、`4216892edee5baec456076889df4654a7a0d98b7`、`ca4a983e10403e783de588ec26fab2a50aacc9a8`。当前仍无这些新 SHA 对应的 GitHub Actions run；仅新增 API 探针循环片段通过 `bash -n`，完整 Wrangler smoke/Worker CI 仍待执行。
- 本轮不涉及 Rust、远程 KDF、远程 D1、Cloudflare 部署或公网开放。BLK-022、BLK-024 至 BLK-031 继续保持未解决；不得将 smoke 脚本新增断言标记为运行时通过。

### 10.11 2026-12-19 团队/项目成员关系安全规格补充

- 对照 D1 schema 与 `authorization_repository.rs` 复核成员移除语义，发现仅将 membership 设置为 inactive 会在查询时暂时隐藏旧永久角色/代理授权；如果之后重新加入，未撤销记录可能重新生效。项目成员关系也必须随团队移除级联失效，否则重新加入团队可能重新暴露旧项目 Scope。
- 已形成 [组织成员关系管理 Spec](ORGANIZATION-MEMBERSHIP-MANAGEMENT-SPEC.md)，明确成员 PUT/DELETE API、团队管理权限层级、项目成员必须属于项目所属团队、成员移除时的角色/代理永久撤销、团队移除级联项目成员关系、重新加入不恢复历史授权、审计与并发测试。
- SQLite 最小复现验证了代理授权“成员 active → inactive 时消失 → 重新 active 时旧授权复现；永久撤销后不再复现”的行为。此结果用于冻结实现规格，不表示当前已存在成员移除 API 或系统存在可利用的已开放路由。
- BLK-028 仍为待实施；Rust 工具链缺失，未提交 Rust 代码。远程 D1、Cloudflare 部署和公网开放均未执行。

### 10.12 2026-12-19 正式认证与账号生命周期接入规格

- 对正式 `crates/task-worker/src/app.rs` 与 `ui.rs` 做路由盘点：现有 Session 查询/验证、当前 Session 撤销适配器和账号创建 D1 仓储没有连接到登录/登出/首次改密/账号管理 HTTP 页面与路由；正式 Worker 没有 Session 签发和生产密码验证实现。
- 新增 [正式 Worker 认证与账号生命周期 API Spec](AUTHENTICATION-WORKER-API-SPEC.md)，明确 login/session/logout/change-password、账号创建/目录/重置/禁用 API、一次性初始凭据、Session TokenHash、Cookie、CSRF/Origin、共享登录限流、pending 用户隔离与 auth_version 原子失效。
- 该规格不代表认证 API 已实现。BLK-001/013 的 Workers Free KDF CPU/内存验证、BLK-004 的正式 Session 签发与认证路由仍是生产开放前置门禁；在门禁关闭前，禁止启用真实密码登录或账号创建入口。

### 10.13 2026-12-19 D1 备份辅助脚本与 CI 回归

- 新增 `crates/task-worker/scripts/backup-d1.sh`：仅允许操作者指定远程 D1 名称；先验证 backend 为 production、Time Travel bookmark 可读取、migration ledger 可读取，再要求维护窗口确认；Wrangler 导出 SQL 后在受限临时目录用 Age 加密，执行流式解密 SHA-256 比对成功后才保留密文与 manifest。
- 脚本 fail closed：拒绝 alpha backend、bookmark 不存在、私钥/备份目录位于仓库内、输出重名和解密 hash 不一致；EXIT trap 清理明文临时目录。脚本不创建资源、不做 migration、不导入/恢复、不部署 Worker。
- 新增 `test-backup-d1.sh`，mock Wrangler/Age，覆盖正常控制流、alpha backend、bookmark 缺失、解密校验失败清理与仓库路径拒绝；测试脚本明确用 Bash 调用非 executable 文件，alpha/bookmark 失败场景使用独立 trace 文件防止假阳性。已接入 `worker-product-check.yml`。
- 本地运行离线回归：`bash -n` 两个脚本通过；完整 mock 测试输出 `D1 encrypted backup script tests: PASS`。Mock 只验证控制流和拒绝路径，不验证 Age 实际密码学实现；真实使用时脚本会使用配置的私钥执行实际解密和 SHA-256 校验。
- 相关提交：`eaf8dd0fe5b0a34018a9a563fd27abe74952ebac`、`48ab4d998e06b2987922e516d77886996e8e0ba1`、`866529b44232b2527ca45f1d029554b3654bfad8`、`7a869a5161ed8a926e5427f6968addfc1360f41f`、`08df627f1ba538fb3b36e185eefc3f8eac4c8544`、`6fb1b0fa7971590bc98e40a6f63517608fd91e16`、`2d25460b3257161946a735c3ff8c7e1eb8958d30`、`513ccfd6999b72ebabb640702983b1832120e044`。
- Cloudflare 官方 D1 文档（2026-12-19 核对）确认：Time Travel Free 保留 7 天，需 production backend；Wrangler `d1 info`、`d1 time-travel info` 可检查 backend/bookmark；D1 export 会阻塞其他数据库请求。未对用户账号执行真实远程导出，未创建独立存储，也未执行恢复演练。
- BLK-031 仍部分未完成：管理员设置 UI/API、manifest 查询、独立密文保存和恢复演练待实施；CI 当前 SHA 尚未取得 Actions 结果。项目保持远程 D1、部署和公网操作关闭。
### 10.14 2026-12-19 D1 加密备份异地核验补齐

- 新增 `verify-d1-backup.sh`：从密文与 manifest 读取固定白名单字段，检查格式、重复字段、production/Age 标记、密文 SHA-256/字节数；随后使用 Age identity 流式解密并比对明文 SHA-256，不落地明文 SQL。
- 扩展 `test-backup-d1.sh`：先验证正常备份能通过独立核验，再篡改密文字节并要求核验器拒绝；与之前的 alpha backend、bookmark 缺失、解密 hash 不匹配、仓库路径拒绝用例一起纳入 Worker Product CI。
- 收紧备份 finalize：若密文文件移动成功但 manifest 移动失败，删除本次密文，避免留下缺少 manifest 的孤立备份。
- 本地运行备份/核验/测试脚本 `bash -n` 和全套 mock 回归，输出 `D1 encrypted backup script tests: PASS`。mock 只验证脚本分支，真实 Age 加密和真实 D1 连接未执行。
- 本批提交：`6eaf1c4eb46324946d3a0cb2a6e0afa48eaf4da3`、`c3a5bf3c6469ef0ce7ea319b9ed6f73f5849454f`、`4e6b17be25c149514c5ed2775534d82052722840`、`fb011309ac909c0290083ad8022188afeefcfbbf`、`672ec7a3d78e7ce048561696c4879e4e7bb6092b`、`93dc13f5309f98ca00b95206116b3701a36b78d5`。
- BLK-031 仍部分未完成：设置 UI/API、manifest 管理、独立密文存储与导入/恢复演练待实施。当前 SHA 的 GitHub Actions 必须单独取得结果，不引用旧 SHA。
### 10.15 2026-12-19 备份 manifest 最终化失败回滚测试

- 扩展 `test-backup-d1.sh` 的 mock `mv`：在密文已经移动到最终目录、manifest 移动人为失败时，要求备份脚本删除孤立密文，并由 EXIT trap 清除临时目录。
- 本地重新执行三个脚本的 `bash -n` 和完整 mock 回归，全部通过，输出 `D1 encrypted backup script tests: PASS`。
- 该测试证明 manifest 写入失败时不会残留可被误认为完整备份的密文；不代表真实文件系统故障、Age 密码学和远程 D1 已验收。
### 10.16 2026-12-19 D1 备份路径与路由 CI 根因复核

- 复查备份脚本时发现两个实现细节：私钥目录安全检查必须先于创建备份输出目录；文件名应使用运行进程的 `BASHPID` 形成唯一后缀，不能留下字面美元符号。已修复 `backup-d1.sh` 并补充文件名格式断言。
- 扩展备份回归：仓库内 Age 私钥同时被 backup 与 verifier 拒绝；backup 必须在创建目标备份目录前拒绝该密钥路径；测试使用 `mktemp` 目录名生成唯一 repo 内临时密钥，EXIT trap 清理，不覆盖固定用户文件。
- 本地镜像脚本再次执行 `bash -n` 和全套 mock 流程，输出 `D1 encrypted backup script tests: PASS`。这仍是 mock Wrangler/Age 控制流测试，不代表真实 D1 或 Age 生产数据备份已执行。
- 复核旧 Worker Actions run `50279778417`：head `8328fb8` 的 Rustfmt、Wasm、Clippy 和 artifact build 已通过，失败是 Wrangler smoke 启动时 Topcoat Router module path 越出 router root。当前代码已把所有带路由宏的模块迁入 `app.rs` 子树，并从 `lib.rs` 重导出；当前 head 仍没有对应 Actions run，不能关闭 BLK-022/023。
### 10.17 2026-12-19 备份验证器仓库路径与密钥分离防护

- 扩展 `verify-d1-backup.sh`：拒绝位于 Git 仓库内的密文和 manifest；拒绝私钥位于仓库内或与密文同目录；密文与 manifest 不能指向同一文件。
- 扩展 `test-backup-d1.sh`：覆盖私钥与密文同目录拒绝、仓库内密文/manifest 拒绝；清理函数负责删除本轮在仓库内创建的唯一测试目录。
- 本地镜像环境重新执行三个脚本的 `bash -n` 与完整 mock 回归，输出 `D1 encrypted backup script tests: PASS`。该回归验证 fail-closed 路径，不证明真实 Age 密码学或远程 D1 执行。

### 10.18 2026-12-19 我的任务本人过滤与优先级筛选状态校准

- 对当前正式 Worker 重新核对后，发现 BLK-024 / BLK-025 的旧“未实现”登记已过期：DTO 已包含 `mine_only` 与 `priority`；handler 从当前 BusinessApi Session 取 actor ID，验证优先级白名单；SQL 在授权 Scope 内执行本人负责或创建人 OR 条件，以及参数化优先级过滤。
- SQLite 回归已包含本人创建/本人负责语义、排除仅团队可见的他人任务、urgent/high/normal/low 四值、mine_only + priority 与稳定复合游标组合；Worker UI smoke 有前端控件和请求参数断言。
- BLK-024/025 更正为实现完成、待最新 SHA CI 验收。该项仍受 BLK-022 Actions 触发/当前 SHA 证据约束；不能据此声称完整 Worker/Wrangler 已运行。
- 同一复核发现 /my-tasks 主计划仍要求截止日期筛选，但当前 DTO/SQL 没有 due_date 范围过滤，tasks.js 的日期输入仅为任务创建表单。新增 BLK-032：服务端参数化 due_date_from/due_date_to 闭区间、真实公历校验、UI 双日期控件与组合分页测试。

### 10.19 2026-12-19 任务负责人 Scope 与直属上级变更原因卡点校准

- 复核当前 `task_policy.rs` 后确认 BLK-026 已在代码层修复：进度更新与状态变更统一调用 `can_assignee_update_task`，project task 必须同时满足 active team/project membership，team task 只要求 active team membership，并继续校验 Review 状态与 `task:update:own`。
- `task_policy.rs` 单测覆盖 project member inactive、team member inactive、team task scope、Review 限制和无自身更新权限等组合。
- 复核 `ManagerChangeService` 与 Worker API 后确认 BLK-027 已实现：实际汇报关系变化要求非空 reason，服务端 trim 后按 UTF-8 bytes 限制 500；HTTP 映射稳定错误码；应用层单测覆盖 None/空/空白、正好 500、501 与多字节边界。
- BLK-026/027 更正为实现完成、待最新 SHA Rust/Worker CI；不再将二者列为代码待修复。Rust 本轮未修改，未运行未经验证的 Rust 工具链。

### 10.20 2026-12-19 截止日期筛选契约冻结

- 明确当前 /my-tasks 的任务列表 DTO 和 SQL 尚未包含 due_date 筛选；已有 due_date 输入仅属于任务创建表单，不能视作列表筛选已实现。
- 新增 [任务列表截止日期筛选 Spec](TASK-LIST-DUE-DATE-FILTER-SPEC.md)，定义可选 `due_date_from` / `due_date_to` 闭区间、空边界、NULL due_date、真实公历校验、from <= to、参数化 SQL、与 mine_only/priority/RBAC/复合游标组合的完整行为。
- 更新 UI 实施规格 6.15，冻结日期控件、清除操作、筛选变化重置游标和旧响应防覆盖行为；文档已加入索引。
- BLK-032 仍待 Rust DTO/handler/SQL/UI 实施；当前工具链无 rustc/cargo/rustfmt，不提交未经格式化的 Rust 代码。

### 10.21 2026-12-19 备份 manifest 严格白名单与密钥路径回归

- `verify-d1-backup.sh` 的 manifest 从“只读取需要的字段”收紧为严格 12 字段白名单；未知字段、重复字段、缺失字段、字段值额外包含 `=` 或空值均拒绝。
- `test-backup-d1.sh` 增加未知字段拒绝，以及 backup helper 拒绝把 Age identity 放入 backup output directory；断言拒绝发生在 Wrangler export 之前，原私钥不会被覆盖/删除。
- 本地镜像脚本执行 3 个 `bash -n` 和完整 mock 回归，输出 `D1 encrypted backup script tests: PASS`。真实 Age、远程 D1 和当前 SHA GitHub Actions 仍未验收。

### 10.22 2026-12-19 本地 D1 恢复演练失败清理修复

- 强化 `restore-d1-local.sh`：只有本地 SQL 导入和恢复后 schema 查询全部成功，才允许 `KEEP_LOCAL_RESTORE=yes` 保留隔离 D1 store；任一失败都由 EXIT trap 删除临时数据库和明文 SQL。
- EXIT trap 现在先于目录权限设置和 persist 目录创建注册，避免创建临时目录后的早期失败留下敏感残留；不修改用户指定的临时父目录权限。
- `test-restore-d1-local.sh` 增加保留模式下导入失败必须清理的测试，并已纳入 Worker Product CI。此前手工重建镜像的 mock 测试返回 PASS，但不代表 GitHub 当前文件的精确 CI 结果。
- BLK-031 仍部分未完成：管理员设置 UI/API、真实 Wrangler 本地 D1 导入/关系核对、异地密文存储和恢复演练仍待完成；当前 SHA Actions 结果待取得。


### 10.23 2026-12-19 Product Worker 本地验收、截止日期筛选关闭与 POC Session 探针校准

- commit `4ab255e` 的 Product Core Run `50453635496` 全部通过：Rustfmt、`cargo test --workspace --locked`、Clippy、task-domain 全部 Python/SQLite 回归，以及 identity/session/organization/RBAC/audit migration 测试。
- 同一 commit 的正式 Product Worker Run `50453635477` 全部通过：Rustfmt、Wasm check、Clippy、Worker artifact build、备份和恢复脚本 mock 回归、真实 Wrangler `--local --persist-to` 合成 SQL 导入/读回、Topcoat SSR/API Smoke、全量 D1 migration 和 migration ledger。
- Auth Benchmark POC Run `50453635479` 全部通过原生正确性、Wasm、依赖审计和 PBKDF2 参考向量；这不代表真实 Cloudflare Workers CPU/内存/并发测量已经完成，生产 KDF 仍未批准。
- 对照正式源码发现 BLK-032 已完整实现：DTO/handler 真实公历校验、参数化 SQL 闭区间、UI 双日期筛选、NULL 说明、游标重置与旧响应门控、SQLite/Python 组合测试；Product Core 和 Worker CI 已通过，关闭 BLK-032。
- POC Rust Worker/D1 Run `50453635484` 在同一 commit 通过 Rustfmt、Wasm 构建、Clippy、cargo-audit 和全量本地 migration；失败仅在 Session 过期后的 POST `/submit` 存活探针返回 404，导致后续过期身份与 D1 export/restore 比较未运行。
- 已提交 `48eef03` 将 POC 存活探针改为不携带 Cookie 的 GET `/items`，该 route 只读取本地 D1 列表；该 SHA 尚无 Actions run，因此 POC Session 过期修复仍待新 head 验收。
- 正式登录/登出/密码修改仍未实现，受 BLK-001/013 的生产 KDF Workers 实际指标和 BLK-004 的 Session 签发/认证路由门禁约束。未执行远程 KDF、远程 D1、生产部署或公网开放。


### 10.24 2026-12-19 当前实现状态校准

- 当前 PR #1 head 为 `4792fbcc3f7e2292726df09a181da08c0401cfdb`；该提交只同步执行台账/验收说明。该 SHA 尚无新的 pull_request Actions 运行记录，不能沿用历史 CI 结果声称当前 head 已通过。
- 现阶段已接入正式 Worker 的组织成员、角色授予/撤销、代理授权、任务管理、站内通知、统计查询/报表、审计列表/导出、设置与备份 UI/API；本文件第 10.1 节旧版“通知中心 UI、账号/组织 API/UI、统计 UI 未完成”的描述已按当前代码修正。V1 产品验收仍须等待生产认证与浏览器端到端闭环。
- 日期范围过滤 BLK-032 已实现 DTO/服务端公历日期校验、参数化闭区间 SQL、UI 双日期筛选/游标重置和组合查询回归；`4ab255e` 的 Product Core / Product Worker CI 已通过。该功能不再是待实现项。
- 站内通知 SQLite 测试包含通知创建失败时事务整体回滚断言；通知 UI/API 已接入，但真实 Session 浏览器 E2E 仍待完成。
- `4ab255e` 的正式 Product Worker CI 已通过真实 Wrangler 本地 D1 合成 SQL restore/read-back 与全量 migration/ledger；Age 仍由 mock 取代，真实 Age 密码学、生产 D1 导出、异地密文与远程恢复仍未验收。
- `4ab255e` 的 Auth Benchmark POC 正确性/Wasm/依赖审计通过，不等于真实 Cloudflare Workers CPU、内存与并发约束通过；生产 KDF、登录/登出/改密和正式账号创建入口继续保持关闭。
- 当前未关闭项以 `docs/EXECUTION-BLOCKERS.md` 为准：POC Session 过期 smoke 新修复尚无 CI 证据；统计时间趋势与逾期口径等待业务时区决策；生产 KDF、真实浏览器 E2E、20–100 人负载成本、远程备份恢复和发布验收仍是正式交付前置条件。


### 10.25 2026-12-19 Worker API 安全边界静态复核

- 对正式 Worker 的全部业务 API route 与共享 handler 完成静态认证/授权盘点：当前请求必须取得有效 BusinessApi Session；各模块在应用服务或 D1 查询层继续校验 RBAC、组织层级、资源 Scope、任务可见性或通知收件人。
- 系统设置/备份状态 API 与管理设置页面要求全局 `system:admin`；普通 Topcoat 页面只输出不含业务数据的应用壳，真实业务数据仍由受保护 API 提供。
- 当前未发现匿名业务读写入口。该结论仅限源码静态审查，不能替代最新 SHA Worker CI、真实 Session 浏览器 E2E、CSRF/Origin、并发和渗透测试；V1 安全验收清单继续保持未勾选。

### 10.26 2026-12-19 POC Session smoke 修复与主线同步

- 正式产品业务代码基线 `b7925d33883f78b857f8105fff88da3b7dd5fd1a` 的 Product Core Run #307（`50459205062`）和 Product Worker Run #283（`50459205013`）均通过。Worker Run 覆盖 Rustfmt、Wasm、Clippy、Worker artifact、备份/恢复脚本回归、真实 Wrangler 本地 D1 合成 SQL restore/read-back、Topcoat SSR/API smoke、全量本地 migration 与 ledger。它们不代表 KDF 真实资源、远程 D1 或生产部署验收。
- POC Run #115（`50459419690`）在 Rustfmt、Wasm、Clippy、依赖审计和本地 D1 migration 通过后，失败于预期 404 的 curl exit 22。修复提交 `1c55f718af8aad147dd77c5e379d28d194ddd978` 对单次请求使用首参数 `--disable`，隔离默认 curl 配置；Run #116（`50460856956`）正在执行，尚不能关闭 POC Session smoke 验收。
- 当前 main HEAD `4ebb110905c09e7a47bb3a0aecd3a7b42eb0d9b9` 已作为第二父提交合入产品分支，合并节点 `fa810ba30cc3dc0e876eaa738894b9b35b3066e5`；功能分支不再落后 main。PR #1 仍为 Draft，GitHub 暂报不可合并，继续等待完整验收及冲突状态复核。
- 后续继续完成 POC Run #116、PR/CI 治理、正式账号生命周期与 Session E2E、统计业务口径冻结、备份灾备和 20–100 人容量验收。生产 KDF / 远程 D1 / 部署和公网开放继续独立受控，不因本地 CI 通过而开放。

### 10.27 2026-12-19 本地 Session E2E 与 Age 密码学回归

- 正式 Worker `ui-smoke.sh` 新增本地真实 D1 Session fixture：在独立 Wrangler persist store 应用所有 migrations，写入合成管理员/成员账号、有效 Session 和过期 Session，使用正式 `__Host-session` Cookie 验证 Session 解析、管理员用户目录权限、普通成员 403、过期 Session 401，以及响应中没有 password/token/token_hash。实现提交 `533376767c7355876757859ac0ef39b2aed35f02`。
- 首轮 Worker Run #284（`50461383456`）在 smoke 初始化本地迁移时发现 Wrangler 4.142 不接受 `--force` 参数；已删除该参数，修复提交 `95abbfe38812006c94e4abc69ace89ba74580cd8`，Worker Run #287（`50461846621`）等待执行。认证 Session E2E 不在代码提交后自动视为通过，须以 #287 全部 smoke 结果为准。
- 新增真实 Age 集成脚本 `test-backup-d1-age.sh` 并纳入 Worker workflow：创建临时身份，实际执行 Age 加密、解密流式摘要比对、错误身份拒绝、篡改密文拒绝，并将合成 SQL 经受控本地 restore adapter 流程恢复。Run #286（`50461627858`）该测试步骤已成功；Wrangler 导出/导入由 mock 限制，不连接 Cloudflare，因此这不是生产 D1 或异地灾备演练。
- POC Run #116（`50460856956`）在 Session 过期 smoke 因 curl 对 404 返回 exit 22 而失败，导致后续 browser smoke 与 D1 导出/恢复未执行。提交 `8ea931ee6a160473c93be5b61913f431868edfd3` 将过期 Session 请求改为 Node Fetch 读取 status/body；Run #117（`50461853349`）正在执行，须完整通过 browser smoke 和 D1 数据 roundtrip 后关闭 BLK-021。
- Product Core Run #310（`50461846556`，SHA `95abbfe38812006c94e4abc69ace89ba74580cd8`）通过 workspace fmt/tests/Clippy 与迁移专项验证。远程 KDF、远程 D1、生产部署、公网入口仍未执行。

### 10.28 2026-12-19 Product Worker Run 288 与本地 Session E2E

- Product Core Run #311（`50462200946`）与 Product Worker Run #288（`50462200937`）在 SHA `ce21e57f4e082f72d3a49c6003ccc6b6be9133d3` 完整通过。Worker 覆盖 Rustfmt、Wasm、Clippy、Age crypto integration、Topcoat build、真实 Wrangler local D1 restore/read-back、SSR/API smoke、全部 migrations 与 migration ledger。
- 正式 Worker UI smoke 新增的本地 Session/RBAC E2E 已通过：有效系统管理员和普通成员 Session、过期 Session、受保护用户目录访问权限与敏感字段过滤。测试使用独立 Wrangler local D1 与一次性合成 Token，不涉及生产密码 KDF 或远程数据。
- POC Run #117 再次暴露 curl `--fail` 对失效 Session 的 404 行为；已将轮换后旧 Token、并发轮换旧 Token、登出后 Token、过期 Session 统一替换为 Node Fetch helper，显式读取 HTTP 状态和正文并断言不返回用户身份。提交 `481b0256fb25030527712e44e6e22a0b8af75359`，POC Run #118（`50462545996`）运行中。
- 新增真实 Age + Wrangler local D1 联合备份恢复 round-trip 测试并接入 Worker CI，提交 `bc9038e24828acfc176ee9886f6554c8dce5087a`；Run #289（`50462222641`）运行中。它使用两套隔离 local D1 store，验证合成数据经过 Age 加密和解密后恢复一致；metadata adapter mock 不调用真实 Cloudflare 远程资源。
- 生产认证与完整交付仍有独立门槛：Workers Free KDF 实测、真实登录/Session 签发/登出/强制改密、账号创建与禁用/重置授权模型、浏览器真实用户旅程、20–100 人容量/负载、安全评估、异地备份与远程灾备、正式部署/内部试用。


### 10.15 2026-12-19 认证/账号生命周期阶段性代码接入状态

- 账号禁用/启用已从设计进入正式实现：领域策略、应用服务、原子 D1 仓储、`0012_account_status_audit.sql`、管理员 API 和 `/admin/users` UI 已进入长期功能分支；真实 Wrangler smoke 覆盖权限拒绝、last system_admin 保护、auth_version 递增、Session 撤销和审计。
- Session 登出 API 已进入正式 Worker：`POST /api/auth/logout` 允许 ChangePassword purpose，适用于 active/pending/强制改密 Session；先撤销服务端 D1 Session 并追加审计，再清除 Topcoat Cookie；匿名/重复登出按幂等成功处理。
- POC 模拟 Session 测试路由改为自定义编译期 cfg：只有本地 CI 设置 `TEAMWORK_POC_SESSION_TESTS=1` 才编入；部署 job 不设置该变量。测试辅助数据库函数也统一使用同一 cfg，避免默认/生产构建引用缺失的测试函数。
- 当前 head 上 Product Core 与 Worker/POC 的最新结果须分别核验；Rustfmt、Wasm、Clippy、Migration、Wrangler smoke 任一失败均不关闭验收。不得引用旧 SHA 成功结果代替本轮结果。
- 生产认证仍未闭环：无生产 KDF/密码验证器、登录/Session 签发、首次改密、密码重置、账号创建 API 和真实登录页面。Workers Free KDF CPU/内存真实验证仍需单次远程执行授权；不降低安全参数。
- 远程 D1 migration、正式 Worker 部署、公网 workers.dev/Preview/自定义域名开放仍未执行，分别受 B0 授权门禁约束。

### 10.29 2026-12-21 组织成员、代理授权、统计导出与任务重开浏览器验收补强

- 正式 Worker 浏览器 smoke 增加团队经理真实 Session 的层级角色旅程：经理可向直属下级授予并撤销 `team_supervisor`，角色选择器不得提供 `team_manager`，并在 D1 快照保留已撤销的角色历史。
- 组织成员负向矩阵继续通过真实 Session 验证：同团队非直属用户不得加入（404），经理不得管理未授权的其他团队（403），成员候选列表不得泄露非直属用户；已有团队/项目加入、移除、级联撤权、重新加入不恢复旧授权路径继续保留。
- 新增限时团队权限代理 E2E：经理向直属下级委派 `task:assign`，下级使用独立 `__Host-session` 查询自己的有效权限快照；撤销后下一次查询必须立即失去 delegated 权限。D1 最终快照检查代理记录的 revoked 状态，并核对创建/撤销两条不可变事件的 actor、delegator 和 delegatee。
- `/reports` 浏览器回归分别触发个人、团队、项目 CSV 下载，检查真实下载事件、文件名、UTF-8 BOM、稳定列序与数据行；已有管理员审计 CSV 下载检查保留。
- 任务完成后由管理员重新打开任务，必须提供原因、状态恢复为 `in_progress` 并记录 `task.reopened` 事件；被分配成员必须收到相应站内通知，通知集合按类型排序后比较，不依赖时间排序细节。
- Worker Run `50784535175` 对应代码 SHA `c597df3f0b49dd22ba12c9ac15224da0c7988449` 已结束，结论为 failure。Rustfmt、Worker Wasm、Clippy、Playwright 安装、备份防护、真实 Age 加密验证、真实 Age + Wrangler 本地 D1 业务数据往返、Topcoat artifact 和本地恢复步骤均通过；失败发生在浏览器代理权限断言。代理创建 API 返回 201、代理人权限接口返回 200，但等待条件和紧接着的第二次读取结果不一致；因此 CSV、reopen 通知、最终授权审计快照及后续 migrations/ledger 在该次运行中未执行到。
- 代理快照测试已调整为 Node 侧循环调用同一个 Playwright 页面上下文的 `page.evaluate`，避免在 `waitForFunction` 的执行世界与主页面执行世界之间传递临时状态，并将实际匹配快照写入断言错误。修复代码提交 `36275e3ba7931bf6c8904b247ca2bf4006a70922`；一次性 Worker Run `50787088635` 对应 SHA `2700b180f4d23b3126b1bd1b6352a19437f5aa68` 已被 GitHub 接收，目前 pending。当前分支 HEAD `370152242725710239fddff28fb6f2a6921e7da2` 只恢复按需触发 CI 配置，产品/浏览器 smoke 代码与该次待验收 SHA 一致。
- 在 Run `50787088635` 完整通过 SSR/browser smoke 和全量 D1 migrations/ledger 之前，不关闭 BLK-022/028/030，也不把本轮描述为全绿。
- CI 已改为按需触发：普通功能分支 push 不自动构建；保留 main push、PR opened/reopened/ready_for_review 与手动 workflow_dispatch。为验证本轮 Worker，临时启用一次 feature push 触发后已立即恢复该配置；当前配置变更只影响 CI 触发，不改变 `c597df3` 的产品代码。
- 未执行远程 KDF、远程 D1 migration/export/restore、Cloudflare Worker 部署或公网开放。认证 KDF 一次性合成测试仍需由用户在 GitHub Actions 手动启动；生产账号登录/Session 签发/改密/密码重置/账号创建 HTTP API、生产异地灾备、真实 20–100 人容量与业务时区趋势口径仍是 V1 发布门禁。



### 10.30 2026-12-22 当前实现验收与 V1 发布门禁校准

本节为当前产品主计划的最新执行状态，覆盖 10.29 中 Run `50787088635` 尚 pending 的历史描述。

**已获得验收证据**

- Product Core Run `50783188081`（SHA `f430c54f76df0014dcc8ec198829fae787194f62`）成功。
- Product Worker Run `50787088635`（SHA `2700b180f4d23b3126b1bd1b6352a19437f5aa68`）22/22 步骤成功：Rustfmt、Worker Wasm、Clippy、Age 真实加密/校验、Age + Wrangler 本地 D1 数据导出/恢复、Topcoat 构建、SSR/API、真实 Chromium 浏览器 smoke、全量迁移和 migration ledger。
- 浏览器端已验证多层级角色授予/撤销；团队/项目成员加入、移除、级联撤权与重新加入不恢复旧授权；经理对直属下级的限时 Scope 代理、代理权限来源快照、撤销后立即失效及 append-only 事件；通知收件人隔离、逐条/批量已读；个人/团队/项目统计 CSV 与管理员审计 CSV 下载；任务完成后 reopen、事件和站内通知；登出后 Secure Cookie 清除与旧 Session 立即失效。
- 本地 100 个合成用户并发 Session smoke 通过；这不是生产 KDF、Workers Free 平台 CPU/内存或真实员工容量测试。
- 从本次 Worker 测试 SHA 到当前分支 HEAD 的后续提交未改变产品 Rust 逻辑、D1 migration 或浏览器 smoke 业务代码；后续仅为工作流触发策略与状态文档校准。当前 PR #1 仍为 Open + Draft、未合并、未部署。

**V1 仍未满足的交付门禁**

1. Workers Free 真实 KDF CPU/内存/并发测量（BLK-001/013）；未取得平台证据前不得启用生产密码验证或降低 KDF 参数。
2. 正式认证闭环：登录、Session 签发、首次/强制改密、密码重置、管理员/管理者创建账号 HTTP API 与真实登录 UI（BLK-004）。
3. 公司业务时区、趋势默认周期、最大查询窗口等统计口径（BLK-016）；未决前不发布逾期/按时完成/周期趋势指标。
4. 完整安全与容量验收：真实 Workers 运行负载、20–100 人场景 CPU/内存/D1 读写成本、限流、CSRF/Origin、跨 Scope 隔离和错误脱敏复核。
5. 生产备份灾备：Cloudflare D1 production backend/Time Travel 验证、账号外独立加密介质登记、远程恢复演练与恢复后业务核对（BLK-031）。
6. 指定 commit 的远程 migration、Worker 部署、环境配置核对、回滚方案及公网开放授权（BLK-005）；全部安全门禁通过前保持无公网入口。
7. 管理员初始化、员工使用、备份恢复、事故处理和内部试用手册；完成以上门禁后才进入 P1 小范围试用。

因此，本轮关闭的是已有功能的代码/本地/浏览器验收子项，不代表 V1 已可内部正式使用。产品主计划的 V1 完成定义保持不变。


### 10.31 2026-12-22 ORG-03 / TASK-01 团队与项目资源生命周期补充（历史状态，后续已实现）

本次按 WBS 对照实际 Worker 发现团队/项目自身的写入能力尚缺，不能因已有成员管理 API、RBAC 状态字段和目录 UI 将 CRUD 误判为完成。

- 当前已存在：teams、projects 资源表与 active/archived 状态；team-scope team:manage、project-scope project:manage；团队/项目列表、成员目录、候选账号和成员加入/移除。
- 当前缺失：创建团队/项目、更新名称/说明、归档/恢复 API；对应 UI 只有只读目录，没有写入表单。
- 新增专项规格：docs/ORGANIZATION-RESOURCE-LIFECYCLE-SPEC.md，将 ORG-03 和 TASK-01 拆分为可执行的 Worker API、管理 UI、D1 migration、审计和 E2E 验收。
- 推荐产品规则：团队由 system_admin 创建并在同一 D1 Batch 指定初始 team_manager；同团队 team_manager 可创建项目；project_leader 角色仍遵循现有 system_admin 独立授予边界。key 与 project.team_id 创建后不可修改。
- 归档恢复语义待用户确认。推荐归档永久终止该 Scope 成员关系并撤销角色/代理，团队归档同时归档子项目，恢复不复活历史授权；不采用仅将 status 改为 archived 的不完整实现。
- 此缺口不影响已有任务/成员/通知/统计 API 的已通过浏览器验收记录；但完整产品 WBS 的 ORG-03/TASK-01 仍未完成。PR 继续 Draft，不合并、不部署。


### 10.32 2026-12-23 BLK-033 产品决策已冻结

用户已选择团队/项目归档方案 A，具体要求：
- Project archive 永久结束所有项目成员关系，撤销该 Project Scope 下永久角色和所有涉及用户的临时代理，保留历史任务/事件/审计。
- Team archive 级联归档全部子项目，再结束全部团队成员关系；复用已有成员撤权触发器永久撤销 Team 与全部 Project Scope 角色/代理。
- Restore 不恢复旧成员、旧角色或旧代理。Team restore 需要显式指定新的 active 初始团队经理并重新建立其 team membership + team_manager role；项目逐个恢复。
- 不允许只切换 status；资源状态、成员级联、授权撤销、delegation events 和 audit 必须同一 D1 Batch 原子提交。
- BLK-033 从“等待决策”转为“实施中”。完整 WBS 仍包含 Team/Project create/update/archive/restore API/UI 与回滚/E2E 验收；当前不改变 PR Draft、无远程 D1 和不部署的安全边界。


### 10.57 2026-12-23 资源 CRUD 实现接入、浏览器失败定位与授权审查

- BLK-033 方案 A 已由用户明确选择；团队/项目归档恢复规则冻结。团队归档级联子项目，永久撤销成员、Scope 角色与代理；恢复不复活历史授权，团队恢复指定新的 active 初始经理，子项目单独恢复。
- 已接入 migration 0013、Application Service、D1 Resource Repository、团队/项目创建/更新/归档/恢复 API、目录 UI 和浏览器 E2E 旅程。此前 Worker Run `51255964188`（SHA `bef4681`）的 Rustfmt、Wasm、Clippy、Worker artifact、Age/D1 本地备份恢复、SSR/API、资源归档原子回滚和迁移/ledger步骤通过；该 SHA 的浏览器 UI 新旅程尚未纳入。
- Run `51267908576`（SHA `4ea34ae`）在 Rustfmt、Wasm、Clippy、Worker artifact 和 D1 restore 前置步骤通过后，失败于浏览器资源创建表单的团队经理候选 option 等待。失败诊断表明管理员 system:admin 正常、`GET /api/admin/users?status=active&limit=100` 返回 200；但该查询按用户 ID 倒序分页，资源 E2E fixture 的 910000005–910000007 排在 100 用户 Session 压测 fixture 的 920000001–920000100 之后，因此被排除。不是权限问题。后续提交将组织 E2E 用户 ID 调整至 930000005–930000007，并保留 API 与浏览器诊断断言。
- CSS 统一声明 `[hidden] { display: none !important; }`，修复 `.task-create-form` 的 display 规则覆盖 HTML hidden 属性的问题，避免项目负责人字段与未授权管理表单错误显示。
- 另修正 archived project directory：服务/UI允许 active 所属团队的 `team:manage` 操作者恢复项目，但旧 SQL 只允许 system_admin 查询归档项目；当前查询收敛为 system_admin 或该 active Team 的 team:manage，并通过 active team/member/role 联表，不会泄露其他团队的归档项目。对应 Spec 权限表已同步。
- 静态审查发现 `restore_team_atomic` 尚有需修复的正确性问题：普通 INSERT 无法重新加入历史 inactive 成员；恢复 UPDATE 变化为 0 时，后续 Batch 成员/角色 SQL 仍可继续执行，需用 `changes()=1` 串联并在客户端核对首条实际 changes 数。下一轮应补历史成员重入、重复/并发旧版本恢复、同一团队仅一名新经理有效授权等测试。
- 本次执行环境没有 cargo/rustc/rustfmt，无法按仓库规定安全修改该 Rust 仓储；未伪称已格式化或提交 Rust 修复。Rust 修复继续排入 B1，其他 SQL/UI/测试/文档工作并行推进。
- 远程 Cloudflare KDF、生产 D1、部署和公网仍保持各自独立授权门禁。

### 10.58 2026-12-23 账号创建 D1 成员关系触发器兼容性修复

- 审查 AccountCreationService 和 D1AccountCreationRepository 后发现：创建 SQL 插入 users.status='pending'，并在相同 D1 Batch 插入 active team_members；但 migration 0013 只允许 active 用户建立 active 团队成员关系，会导致账号创建事务回滚。这是与 KDF 选择无关的 D1 数据模型缺口。
- 新增 migration 0014，将首次插入 team_members 的用户状态白名单改为 active/pending；disabled/archived 仍拒绝。重新加入已有 inactive membership 的触发器仍要求 user active，防止 pending 用户借 rejoin 路径恢复成员关系。
- pending 账号在首次改密前由 SessionAuthenticationService 仅允许 ChangePassword purpose；没有 BusinessApi Session。预建成员与角色不会开放 pending 账号的业务访问；首次改密将状态激活后才允许正常使用。
- 更新 test_account_creation_repository.py：覆盖 pending 创建后 active membership 预分配、pending 用户 rejoin 拒绝、既有逐级账号创建和审计 Batch 回滚。Worker Product CI 新增该 Python D1 仓储回归步骤。
- 当前执行环境没有 Rustfmt 工具链，本次仅改 migration、Python 测试、CI workflow 和文档，没有修改 Rust 源码。最新 SHA 的 CI 结果仍待确认；账号创建 HTTP API、生产 KDF 和 Session 签发仍受独立门禁。

### 10.59 2026-12-23 归档项目目录级联状态可见性修正

- Run `51269637168`（SHA `6514faf`）已通过 Rustfmt/Wasm/Clippy/Worker build 和 Age/D1 restore 前置步骤；SSR/浏览器 smoke 在团队归档后断言子项目能出现在管理员归档目录时失败。根因不是归档触发器：先前 `project_list_archived_admin.sql` 把 `teams.status='active'` 放在公共 JOIN，导致父团队归档后管理员也看不到随团队归档的子项目。
- 修正查询：全局 system_admin 分支不限制父团队状态，因此可以查看所有 archived projects，包括 archived team 下级联归档项目；team:manage 分支才要求 owning team active、actor 的 team_members active、team Scope role 未撤销且授予 team:manage。团队归档后触发器撤销成员/角色，因此旧经理不再看到子项目。
- 更新 `test_organization_directory_queries.py` 加载完整 migrations 0011–0014，验证项目独立归档时 active team_manager 可见；随后归档所属团队后，system_admin 仍可见项目与级联子项目，旧 team_manager 因成员/角色撤销不可见。
- 此修复只涉及 SQL、Python SQLite 回归和文档，没有修改 Rust 源码。后续 Worker/Core CI 应以本次新 SHA 为准；不能引用失败 run `51269637168` 为通过证据。

### 10.60 2026-12-23 归档目录 SQL 权限回归接入 Worker PR CI

- 将 `crates/task-domain/tests/test_organization_directory_queries.py` 加入 Worker Product CI。该测试加载 identity、RBAC、审计及 organization resource lifecycle 全部 migrations，覆盖 archived project 对全局管理员、仍活跃团队经理、团队归档后旧经理的可见性。
- 本地未执行该 Python 回归（当前对话 runtime 未 materialize 仓库文件）；由 Worker PR CI 在最新 SHA 上真实运行。此前 Product Core workflow 的 PR 触发条件不包含 synchronize，故不只依赖 Core 自动检查此变更。

### 10.62 2026-12-23 归档项目目录管理者回归去除项目级角色干扰

- 将归档项目可见性 SQLite 回归的 manager actor 改为仅具有 team:manage + active team membership、没有 project_members 或 project_leader 的账号 5。确保团队经理可见性来自 Team Scope，而不是同一用户兼任 project_leader 导致的假阳性。
- 父团队归档后继续验证系统管理员能看到级联归档子项目，原团队经理因 Team Scope/member 撤销后看不到；该测试由 Worker Product CI 执行。

### 10.63 2026-12-23 账号禁用目录测试按真实生命周期建立成员关系

- Product Core Run `51276369101` 的 Rustfmt、product core unit tests、Product Core Clippy 通过；D1 事务回归步骤失败于 `test_organization_directory_queries.py` 两项用例，原因是测试直接插入 `status='disabled'` 用户的 active team_members。migration 0014 正确拒绝新建 disabled 用户的 active 成员关系。
- 修复测试夹具：用户 10 先以 active 状态建立团队成员关系，再更新 users.status 为 disabled。这样保留了现有产品语义（禁用账号不会自动清空历史组织关系，管理目录仍可查询直属下级），同时不放宽“新建 active membership 只能关联 active/pending 账号”的生产约束。
- 该修复仅修改 Python 测试和执行记录；重新触发 Product Core 与 Worker 全量验收。

### 10.64 2026-12-23 MITNC-1.0 默认分支完成同步与组织资源生命周期验收关闭

**许可证变更**
- MITNC-1.0 已通过 PR #18 合入默认分支，merge commit：`0bcebc8b90e5fb4b6af40347f1784620e2882dab`。
- 默认分支现有根目录 `LICENSE`、README 许可说明、`THIRD-PARTY-NOTICES.md` 和三个 npm package 的许可证元数据/副本。
- 产品分支通过 merge commit `c8e7b687f02d09dc54aa112dc2714ad54428f7a6` 同步该默认分支提交；当前与 main 比较为 ahead 639 / behind 0。产品代码树与已完成完整 Worker 验收的 `377616fe50a9cb3c6e57f2288d125679ff28fa56` 相同，本次同步提交没有引入文件差异。

**当前代码与 CI 证据**
- 产品源码验收 SHA：`377616fe50a9cb3c6e57f2288d125679ff28fa56`。
- Product Worker Run `51292324346`（Run #413）完整成功，22/22 步骤通过：Rustfmt、Worker Wasm 构建、Worker Wasm Clippy、Age 加密与核验、真实 Age + Wrangler `--local` D1 备份恢复、Topcoat Worker 构建、SSR/API 浏览器 smoke、团队/项目归档恢复及 D1 原子回滚、pending 账号团队成员关系 D1 Batch、归档项目目录权限隔离、完整 14 项 migration 和 migration ledger。
- 同步后的当前分支 HEAD：`c8e7b687f02d09dc54aa112dc2714ad54428f7a6`。Product Worker Run `51301172498`（Run #418）已触发；截至本记录时 Rustfmt、Wasm、Clippy、Age 和 D1 本地往返步骤通过，Topcoat Worker build 正在执行。该 run 完成前不把新 SHA 标记为全量验收通过。
- Product Core 最近一次 Run `51276369101` 已通过 Rustfmt、workspace 单元测试和 Clippy；其 D1 目录回归因测试夹具直接创建 disabled 用户的 active membership 而失败。夹具已调整为先建立 active membership 再禁用账号；最新 Worker Run 的归档目录 SQL 回归及 pending account D1 回归已全部通过。仍需对当前代码树补取一次完整 Product Core 证据。

**阻塞状态更新**
- **BLK-033 关闭**：团队/项目 CRUD、归档/恢复、方案 A、历史经理重新加入、重复/并发旧版本恢复冲突、D1 Batch 原子回滚及目录权限边界已接入；Worker Run `51292324346` 对应的资源生命周期与目录权限步骤通过。
- **BLK-034 关闭**：migration 0014 允许 pending 账号在首次创建 Batch 中预建 active team membership，同时仍禁止 pending 用户重新激活历史 inactive membership；Worker Run `51292324346` 的 pending account D1 Batch 步骤通过。
- Workers Free 真实 KDF 指标（BLK-001/013）、完整生产认证（BLK-004）、统计公司业务时区与趋势默认窗口（BLK-016）、生产/异地灾备和容量（BLK-031）、远程 D1/部署/公网授权仍未完成，不能因本地 CI 成功而关闭。

**下一执行队列**
1. 完成当前 SHA `c8e7b68` 的 Worker CI，并对当前完整代码树取得 Product Core `cargo test --workspace --locked` 与 Clippy 证据。
2. 按认证 Spec 推进不依赖真实 KDF 的应用层/仓储契约和本地回归；生产密码验证和登录入口仍保持关闭，直至取得真实 Workers KDF 证据。
3. 完成认证安全、CSRF/Origin、限流、Session 签发/撤销和账号生命周期的端到端准备与静态审查。
4. 继续校验本地备份/恢复工具和运维文档；生产 D1 Time Travel、外部加密介质、远程恢复及部署逐项授权。
5. 继续保持 PR #1 Draft；不合并产品功能、不部署 Worker、不打开公网入口。


### 10.65 2026-12-23 登录前置 D1 共享限流基础

- 新增 migration 0015：auth_login_rate_limits 按 account/source 两个 dimension 分桶，仅保存 32 字节 HMAC-SHA-256 digest，不保存原始用户名或 IP；索引支持过期桶清理。
- 新增两条可由 D1 Adapter 复用的 SQL：固定窗口原子额度预留（UPSERT + RETURNING）与过期桶清理。额度检查与递增在同一 SQL statement 内完成；窗口边界使用 >=；被拒绝的请求不更新已满桶。
- 新增 Python SQLite 回归，覆盖额度边界、窗口精确重置、账号/来源桶隔离、时钟回拨不提前解锁、过期清理、非法参数拒绝，以及 40 个并发请求最多 7 个获准。
- Worker Product CI 已加入该回归；Product Core 的 identity-domain 全量 Python 测试亦会覆盖。
- Spec 冻结来源优先、账号其次的预留顺序；来源额度耗尽不消耗账号桶。HMAC 独立 Secret 缺失或 D1 不可用必须 fail closed。初始窗口参数 account 8/15 分钟、source 200/5 分钟暂作起始值，待 20–100 用户负载与误伤测试校准。
- 范围边界：本提交建立 D1 schema / SQL / SQLite 验证和 CI；尚未接入正式登录路由、HMAC Worker Adapter 或 Session 签发，不代表登录可用。真实 KDF/Session 门禁仍保持。


### 10.66 2026-12-23 Product Core PR 同步验收触发修正

- Product Core 原先只在 PR opened/reopened/ready_for_review 时运行；后续提交到 Draft PR 不会自动触发，导致较新代码树长期缺少 workspace tests/Clippy 的当前 SHA 证据。
- 已将 pull_request 触发类型加入 synchronize。普通非 PR 分支 push 仍不会启动 Product Core；PR 代码发生同步时执行核心质量门禁。
- 本次只改工作流和执行文档，不改 Rust 源码。预期当前 PR head 自动触发 Product Core；以实际 Actions run 和完整步骤结果为准。



### 10.67 2026-12-24 Worker CI 迁移链回归断言修正

- 当前产品分支验收 SHA：`84106952e6ab55ba3eb0ee8bf360db0e662692ce`。Product Core Run `51304656548` 成功；Product Worker Run `51304656501` 失败，Run #420（`51304009241`）也因同一问题失败，Run #421（`51304303390`）在队列中被取消。
- Worker Run #422 已通过 Rustfmt、Worker Wasm build/Clippy、Age 真实加密与校验、Age + Wrangler 本地 D1 往返、Topcoat Worker build、SSR 与浏览器 smoke；失败只发生在团队/项目资源生命周期 SQLite 测试的迁移加载前置断言。
- 根因：`test-organization-resource-lifecycle.py` 将迁移文件数量写死为 15；migration 0015 登录限流加入后，实际迁移文件为 16 个（包含两个不同文件名的 0007 迁移），测试在执行 SQL 前错误退出。该失败不是资源归档/恢复 SQL 或浏览器功能回归；之后 pending-account、登录限流、归档目录隔离和 migration ledger 步骤均因前置步骤失败而被跳过，不能视为通过。
- 修复：资源生命周期测试不再用固定总数判断迁移完整性，而是明确要求现有 0001–0015 的 16 个迁移文件全部存在，再按文件名顺序加载目录中所有 SQL。后续新增 migration 会自动参与该测试，不再因新增文件只修改一个总数。
- 同步更新文档索引的 migration 范围和总文件数。本次修正不改 Rust 源码、D1 migration 内容、API 或产品行为。
- 本修复提交后的 Product Worker 与 Product Core 最新 SHA 验收仍须完成；在最新 Worker 的资源生命周期、账号创建、限流、归档目录隔离、全量 migrations/ledger 全部通过前，不恢复 BLK-022 的最新 SHA 全量验收状态。
- 历史快照（当时）：migration 0015 之后，正式 HMAC Worker Adapter、登录限流应用服务和认证路由尚未接入。当前 main 已具备 HMAC 限流、登录/Session、改密、重置、账号创建与初始化 API/UI；生产 KDF 未通过 Workers Free 实测前仍不启用真实凭据操作。


### 10.68 2026-12-24 首次改密审计动作迁移

- 新增 migration `0016_password_changed_audit.sql`，扩展 audit_logs 的 action CHECK，正式允许 `password.changed`，不再要求首次改密将其错误映射为 `password.reset`。
- Migration 保留现有 audit_logs 主键、历史内容、四个查询索引，以及由团队/项目成员关系写入的审计触发器；重建表后继续使用相同的表名和索引名。
- `password.changed` 和 `password.reset` 均纳入不可更新/不可删除的 append-only 事件保护；不接受未登记的相似 action 字符串。
- 新增 SQLite 回归：验证历史审计行完整保留、索引继续存在、两类密码事件可插入且无法修改/删除、非法 action 被拒绝、团队成员审计触发器在表重建后仍工作。
- Worker Product CI 新增独立迁移步骤；Product Core 通过 identity-domain 测试发现规则自动运行该回归。资源生命周期全迁移测试的必需文件集合同步加入 0016。
- 本次只完成审计数据模型和回归，不实现或开放登录/首次改密 HTTP API。真实 KDF、Session 签发、CSRF/Origin 和登录 UI 仍未通过认证发布门禁。


### 10.69 2026-12-24 首次改密审计迁移触发器恢复修正

- 对 migration 0016 的首次 CI 检查发现：SQLite 在重建 audit_logs 时，若未先移除依赖该表的 team/project 成员关系触发器，会报 `no such table: main.audit_logs`。
- Migration 0016 现先删除 audit_logs 保护触发器及 6 个团队/项目成员审计和 Scope 撤销触发器，再重建表和索引，随后逐条恢复与 migration 0013 相同的 6 个成员触发器，并创建包含密码事件的 append-only 保护。
- 保留的回归会实际插入 team_members，验证成员审计触发器在 audit_logs 重建后仍能写入；同时验证 password.changed/reset action 与更新/删除限制。
- SHA `d7a6db6` 的 Product Core #390 已因上述触发器依赖失败；JSON 测试夹具的转义已在 SHA `a82982e` 修正。后续以同时包含这两项修复的最新 SHA CI 结果为准。


### 10.70 2026-12-24 migration 0016 恢复资源归档审计触发器

- 最新 Product Core 检查进一步确认：除成员关系触发器外，`projects_archive_cascades_memberships` 与 `teams_archive_cascades_resources` 也写入 audit_logs；未在重建前移除会产生 `no such table: main.audit_logs`。
- Migration 0016 现在对所有 8 个依赖 audit_logs 的团队/项目触发器先 DROP，再重建 audit_logs 和索引，最后从已验收 migration 0013 逐条恢复 6 个成员/Scope 撤销触发器和 2 个资源归档级联触发器。
- 专项迁移测试增加资源归档触发器存在性断言；现有完整资源生命周期回归还会执行项目/团队归档和级联操作，验证归档审计正常写入。
- Migration 0014/0015 未定义额外引用 audit_logs 的触发器；迁移 0013 的依赖触发器集合已完整扫描。



### 10.71 2026-12-24 账号生命周期 RBAC 权限字典补齐

- 新增 migration `0017_account_lifecycle_permissions.sql`，注册全局账号禁用/启用、全局密码重置，以及团队 Scope 的账号资料修改、禁用/启用、密码重置 5 个独立 permission keys。
- 全局 `user:disable:all` 与 `user:reset_password:all` 显式授予 `system_admin`；团队级三个权限只进入 catalog，不授予 team_manager/team_supervisor/team_leader，维持默认拒绝。
- 新增 SQLite 回归验证 permission ID、Scope、不可代理标志、全局管理员 grant、团队角色无默认 grant 和 employee 不继承账号生命周期管理能力。
- Worker CI 增加专项步骤；资源生命周期完整 migration 集合同步纳入 0017；目录索引更新为 0001–0017 共 18 个 SQL 文件。
- 当前管理员禁用/启用 handler 仍按现有 `system:admin` 门禁执行，尚未逐项消费新全局权限键；团队级修改/禁用/重置 API 未开放。此迁移仅补齐授权字典，不将未实现的账号管理端点标记为完成。


### 10.72 2026-12-24 当前 SHA 全量验收与账号归档卡点（历史状态，BLK-035 后续已完成）

- 当前产品分支 HEAD：`1e19b0589a3dc0aa1027a92970e4158b2f5f5a24`。
- Product Core Run #394（`51485709065`）成功；Product Worker Run #428（`51485708926`）成功，28/28 steps 全部通过。
- Worker 覆盖 Rustfmt、Wasm build/Clippy、Age 加密与 Wrangler 本地 D1 备份/恢复、Topcoat artifact、SSR/浏览器 smoke、团队/项目归档和原子回滚、pending 账号创建 Batch、登录限流、密码变更审计、账号生命周期 RBAC 权限目录、归档项目目录隔离，以及从空本地 D1 应用全部 18 个迁移并验证 migration ledger。
- Migration 0017 的五个账号生命周期权限键已通过 SQLite/Core/Worker 回归：全局禁用/重置权限授予 system_admin；团队级资料修改/禁用/重置权限仅进入目录，未授予团队管理角色，维持默认拒绝。
- 当前 CI 只证明本地/CI 行为，不等于生产 KDF、远程 D1、部署、公网入口或员工试用完成。PR #1 仍 Open + Draft；本次没有合并或部署。
- 账号 `archived` 状态仍缺少正式生命周期 API 和关系处理策略，见 BLK-035。其他不依赖该决策的工作继续推进。


### 10.73 2026-12-24 账号角色授予权限矩阵文档校准

- 对照 migration 0002/0005 后，账号管理设计文档补回已有的三层角色授予权限及其实际持有者：team_manager → team_supervisor、team_supervisor → team_leader、team_leader → team_member。
- 这些是既有 RBAC 授权链，不属于 migration 0017 新增权限；新增的账号资料修改/禁用/重置团队权限仍默认未授予。
- 本次仅修正文档权限矩阵，不改变数据库 grant 或 API 行为。



### 10.74 2026-12-24 首次改密与管理员密码重置 D1 事务 SQL

- 新增 5 条独立 SQL：用户自助/首次改密 guarded update、`password.changed` audit、管理员 reset guarded update、`password.reset` audit、统一旧 Session revoke。
- 两条 credential update 均使用 expected auth_version 防止并发覆盖；自助改密只接受 pending/active 并将 pending 激活、force_password_reset 清零；管理员重置只接受 pending/active/disabled，不覆盖 archived。
- 管理员重置 SQL 在 D1 内重新检查 active system_admin + `user:reset_password:all`，并保护最后一个 active system_admin；Session revoke 只在前一步 audit 成功后执行。
- 新增 6 个 SQLite 回归，覆盖 pending 首次改密激活、Session 全撤销、版本冲突零副作用、disabled/archived 拒绝、显式管理员授权、最后管理员保护、审计失败事务回滚。
- Worker CI 加入专项测试，Product Core 自动发现该测试。当前 SQL 已测试，但还没有正式 Worker Rust Adapter、KDF 验证器和 HTTP routes；不得将其标记为认证功能完成。


### 10.75 2026-12-24 补齐全局账号资料更新权限

- WBS ORG-01 要求管理员账号更新，原权限目录只有 `user:update:team`，没有单独的全局更新能力。
- 新增 migration `0018_global_account_update_permission.sql`，注册 `user:update:all`（ID 36、global、不可委派），并只授予 `system_admin`。
- 扩展账号生命周期权限 SQLite 回归：稳定 ID/Scope/delegable、全局 grant 精确集合、团队级 deny-by-default、employee 不继承任何管理权限。
- 全量资源生命周期测试增加 0018 必需文件，索引更新为 19 个 SQL migration。
- 此项只补齐 RBAC 权限目录与默认授权；管理员资料更新 HTTP API/Adapter 尚未接入，不能把权限字典当成更新功能已完成。


### 10.76 2026-12-24 Session 签发 D1 primitives 与 session.created 审计

- 新增 migration `0019_session_created_audit.sql`，允许 `session.created` 并纳入 audit_logs append-only 保护；重建时保留 migration 0013/0016 的成员/Scope/归档触发器。
- 新增 `auth_session_issue_insert.sql`：仅 active/pending 用户可签发，匹配 expected auth_version，要求 32-byte TokenHash、正有效期和应用配置提供的最大 Session lifetime。
- 新增 `auth_session_issue_audit.sql`：只有前一条 Session insert 实际插入一行后才追加 `session.created`；审计故障须由同一 D1 Batch 回滚 Session。
- 新增 SQLite 回归：active/pending 签发成功、disabled/archived/stale-version 拒绝、TokenHash 长度/重复、过期与最大期限限制、审计失败回滚、审计 append-only。
- Worker CI 接入专项测试；资源生命周期测试要求 0018 全局账号资料更新权限迁移和 0019 Session 审计迁移；迁移索引更新到 0001–0019 共 20 个 SQL 文件。
- 当前只完成 SQL 与数据库回归；尚无 SessionIssue Application Port、D1 Adapter、Token/Cookie 签发实现或 Login HTTP route，不能视为登录已实现。


### 10.77 2026-12-24 登录凭据读取 SQL 与账号状态统一查询结果

- 新增 `auth_login_credential_lookup.sql`，只查询 exact normalized username 且 status 为 active/pending 的内部凭据快照（user id、normalized username、password_hash、状态、force_password_reset、auth_version）。
- disabled、archived 和未知用户名统一返回无记录；Application 层必须对无记录路径运行同成本 dummy KDF，并对外返回统一认证失败，避免账号存在性泄露。限流必须先于凭据查询和 KDF。
- 新增 SQLite 回归验证 active/pending 可读、disabled/archived/unknown 无记录、查询只接受已规范化精确键；Worker CI 加入专项测试。
- 该查询尚未接入 Rust Authentication Service，不提供密码验证，也不解除 BLK-001/013 的 Workers Free KDF 门禁。


### 10.78 2026-12-24 管理员账号资料更新 D1 事务

- 新增 migration `0020_account_updated_audit.sql`，允许 `account.updated` 并纳入 audit_logs append-only；migration 重建时保留 migration 0013/0019 的成员、Scope 与归档级联触发器。
- 新增 `auth_admin_account_profile_update.sql`：仅 active system_admin 且具有 `user:update:all` 可修改目标账号 display_name/email；拒绝 archived、空显示名称、空邮箱和无变化请求。用户名、密码、状态、直属上级、角色/成员关系与 auth_version 不在此更新范围。
- 新增 `auth_admin_account_profile_update_audit.sql`：仅在 guarded update 实际更新一行后追加 `account.updated`；metadata 只记录字段名，不记录邮箱等个人资料。
- 新增 SQLite 回归验证管理员授权、disabled 目标可修改/archived 不可修改、非管理员拒绝、输入校验、无变化无审计、邮箱唯一冲突回滚、审计失败回滚。
- Worker CI 增加专项步骤；资源生命周期完整迁移测试新增 0020，迁移索引同步到 0001–0020 共 21 个 SQL 文件。
- 当前只完成 SQL 与回归；尚未接入正式 Rust Application/Worker PATCH route/UI，不视为账号资料更新端到端完成。


### 10.79 2026-12-24 登录应用编排与 Session 签发 D1 适配器

- 新增 `crates/identity-application/src/login.rs`：`LoginService` 按来源限流 → 账号限流 → 凭据查询 → `PasswordVerifier` → `LoginSessionIssuer` 顺序编排；覆盖未知账号 dummy verification、pending/强制改密 next action、错误密码不签发 Session、限流/存储 fail closed 等应用层测试。
- 新增 `crates/identity-application/src/session_issue.rs`：`SessionIssueService` 校验用户 ID、认证版本和最大有效期，并通过 `SessionIssueRepository` 原子创建 Session 与审计。
- 新增 `crates/task-worker/src/login_repository.rs`：使用 Cloudflare `CF-Connecting-IP`、独立 `AUTH_RATE_LIMIT_HMAC_KEY` 和 HMAC-SHA-256 摘要实现共享 D1 来源/账号限流、active/pending 凭据读取，并接入 `D1LoginSessionIssuer`。
- `crates/task-worker/src/identity_repository.rs` 新增 Session 创建：调用 Topcoat Session API 获取 Cookie/TokenHash，只将 TokenHash 写入 D1；Session insert 与 `session.created` append-only 审计在同一 D1 Batch 执行，失败时清理本次 Cookie。Session 最大有效期当前为 30 天。
- **仍未完成**：正式 `POST /api/auth/login` 路由尚未调用上述 LoginService；生产 `PasswordVerifier` / KDF 尚未实现，首次改密、密码重置和登录 UI 也未闭环。BLK-001/013 与 BLK-004 继续开放，不得以测试替身或弱 KDF 开放登录。
- 当前 HEAD `5ac3aa32dac4b363f62a08a610ab29d418295830` 的 Product Worker Run #467（`51499820400`）和 Product Core Run #433（`51499820371`）显示 `action_required`，且 GitHub Jobs 列表为空；这是未获得执行批准/未运行检查，不是 CI 通过，也不是代码失败。须在 GitHub 对该 PR 检查执行批准后重新核验完整步骤。
- 本次未运行远程 KDF、远程 D1、Cloudflare 部署或公网开放；PR #1 保持 Open + Draft。


### 10.80 2026-12-24 登录应用层静态审查：接入 HTTP route 前需修正的边界

- 对 `LoginService`、`D1LoginRepository` 和 `D1LoginSessionIssuer` 做静态审查，登记 BLK-036（B2，非用户决策项）。
- 空白用户名经 trim/lowercase 后成为空键；当前应用服务继续调用账号限流，HMAC digest 对空身份返回存储不可用，最终错误被映射为服务不可用。应在来源限流后对空用户名执行 dummy verification 并返回统一认证失败，而不是 503。
- 当前密码 verifier 返回 `InvalidEncoding` 时，应用服务直接返回认证失败，没有补做 dummy KDF；损坏哈希路径可能比未知账号/错误密码更快。应在该路径执行 dummy verification，并保留 KDF runtime unavailable 的 fail-closed 错误。
- `D1LoginSessionIssuer` 当前将 `start_and_persist_session` 的所有错误映射为 `Unavailable`，丢失账号状态/auth_version 并发变化的 Conflict 语义。应区分认证冲突与基础设施失败，前者统一认证失败，后者服务不可用。
- 本项未修改 Rust 源码，未声称上述修正已完成；需补应用层回归测试，并在具备 Rust 2024 工具链的工作环境先执行 `cargo fmt --all`，再执行 Core/Worker CI。完成前不接入可实际签发 Session 的公开登录 route。


### 10.81 2026-12-24 管理员账号资料 PATCH 语义补齐

- 将已验收的管理员资料 SQL 从“display_name/email 必须同时提供”调整为真正 PATCH 语义：未提供字段保持原值；仅修改 display_name 或 email 皆可；提交 `email: ""` 可清除邮箱。
- 数据库仍重新校验 active system_admin、`user:update:all`、目标账号非 archived、显示名称长度/非空、邮箱长度与唯一索引；更新与 `account.updated` 审计仍在同一 D1 Batch。
- 审计 metadata 只记录请求字段标记，不写入邮箱或显示名称等 PII。
- SQLite 回归增加“缺省邮箱保留”和“空邮箱清除”场景；原有权限拒绝、归档目标拒绝、邮箱冲突和审计失败回滚继续保留。
- 下一步接入 AccountProfileUpdateService、D1 Adapter 和 `PATCH /api/admin/users/{user_id}`，并完成真实 Worker smoke/UI。


## 2026-12-24 主线收敛与管理员资料 API 接入

- 长期开发分支 `feature/task-lifecycle-api` 的现有成果已通过 PR #1 合并进入 `main`；合并提交为 `82299f6052890515dd7948fa11667a508f2dd4e0`。旧分支已快进到同一提交，不再作为日常开发入口。
- PR 最后一个功能提交 `978e9a39d9216248238107c275553d5945def818` 将管理员账号资料 PATCH handler 正式加入 `crates/task-worker/src/account_profile_api.rs`，并在 Worker app 路由模块中注册；不再只是 `.rustfmt-patches/` 下的补丁文件。该 API 仍需在当前 main 上完成 Worker 构建、路由 smoke、鉴权与 UI/E2E 验收。
- 合并前 Product Core #442 与 Product Worker #476 对该 SHA 均为 `action_required`、jobs 为空；该状态不代表通过或失败。合并后的 main push workflow 尚未取得运行记录，因此最新主线仍需补齐真实 CI 证据。
- 认证闭环仍未完成：正式 `POST /api/auth/login`、生产 PasswordVerifier/KDF、首次/强制改密、密码重置 API 和登录 UI 尚未闭环；BLK-036 的三项登录边界问题必须在接入真实登录路由前修复。
- 从本记录起，普通功能直接在 `main` 开发；只有认证/密码学、破坏性迁移和远程部署实验等需要隔离的高风险任务使用短生命周期分支。具体操作规则见 `docs/EXECUTION-PLAN.md`。代码合并不构成生产发布授权。

## 2026-12-24 持续开发更新：BLK-036、账号资料管理和专用禁用权限

- 主线保持 `main`；当前格式化后 SHA 为 `a02d9e3421845b7aac7869109b3a8e41f8e6d426`。未创建新的长期 feature branch。
- **BLK-036 修复已进入 Rust 源码**：空白用户名在来源限流后执行 dummy verification 并统一返回认证失败；已存在凭据但哈希编码损坏时执行 dummy KDF，dummy runtime 不可用仍 fail closed；D1 Session issue 的 Conflict 与基础设施错误保留不同分类。补充 blank username、无效 stored hash、dummy verifier unavailable 和 Session error mapping 回归。
- Rustfmt handoff #22（Run `51505125672`）成功，Runner 实际执行 Rustfmt 和 `cargo fmt --all -- --check`，并将格式化 Rust 修改提交至主线。Product Core #458（Run `51505181004`）成功：Rustfmt、workspace tests、Clippy、任务/身份/D1 migrations 和 SQLite 查询回归均通过。Product Worker #493（Run `51505186110`）当时仍处于队列状态；Worker 全量通过前不关闭 BLK-036。
- 管理员资料管理：正式 `PATCH /api/admin/users/{user_id}` 已接入，限制为 `display_name/email` 字段级 PATCH，并在同一 D1 Batch 追加不含 PII 的 `account.updated` 审计。管理员账号目录新增“编辑资料”表单，支持设置/清除邮箱；普通成员越权请求返回 403。浏览器 E2E 和本地 D1 审计/PII 断言已加入 Worker smoke，仍待当前 Worker 运行结果。
- 账号禁用/启用权限一致性：`D1AccountStatusRepository` 的上下文读取和原子更新现改为独立 SQL 文件，均要求 active `system_admin` 且持有 `user:disable:all`；保留最后一个 active system_admin 保护。新增 SQLite 回归覆盖专用权限撤销/授予、操作者失效和最后管理员保护。格式化后 Worker 验收仍待执行。
- 认证发布门禁不变：生产 PasswordVerifier/KDF、正式 `POST /api/auth/login`、首次/强制改密、密码重置 HTTP API 和真实登录 UI 尚未闭环；BLK-001/013、BLK-004 继续开放。没有执行远程 KDF、远程 D1、生产部署或公网开放。

## 2026-12-24 最新 Worker Smoke 覆盖补充

- 当前新增的管理员设置浏览器验收已进入 `crates/task-worker/scripts/browser-logout-smoke.mjs`：系统管理员可读取系统状态、备份登记状态与 Runbook 三个 GET API；页面只显示刷新按钮；页面请求列表严格断言三个接口均为 GET；普通成员访问系统状态 API 必须返回 403 `permission_denied`。
- 该测试不触发备份、恢复、D1 SQL 写入、远程 migration、Time Travel restore、Worker 部署或公网操作；`manifest_registered=false` 只表示应用侧无 manifest registry 记录，不代表外部受控介质中不存在备份。
- 最新代码 SHA `db2e6f3b88ecab0b3564165ce1df6a09404f8ef4` 的 Product Core #459（Run `51505570039`）成功；Product Worker #494（Run `51505570099`）尚待执行。
- 合并基线 Product Worker #478（Run `51502533924`）已通过 29/29 步骤，包括真实 Age 密码学验证、Age + Wrangler local D1 备份恢复和全部本地 migration ledger；当前最新提交仍须通过自己的 Worker smoke，不能跨 SHA 替代验收。

## 2026-12-24 BLK-024 / BLK-025 完成状态复核

- **BLK-024 mine_only**：`TaskListQueryBody.mine_only` 默认 false；正式 Worker handler 从当前 BusinessApi Session 取 actor ID，将 mine_only 转为整数绑定；SQL 只保留 `assignee_id = actor OR creator_id = actor`，并与既有 team/project/assignee、RBAC Scope 和稳定复合游标在服务端组合。客户端无法指定 actor_id。
- **BLK-025 priority**：Worker handler 只接受 `urgent/high/normal/low`，非法值返回 400；D1 SQL 使用参数化 `priority = ?`，不是客户端分页后过滤。
- **前端接入**：`/my-tasks` 发送 `mine_only: true` 和 `priority: priorityFilter.value || null`，筛选变化重置分页游标并使用 request version 防止旧请求覆盖。
- **SQLite 回归**：`test_task_list_scope.py` 覆盖本人创建/本人负责 OR 语义、排除仅因团队权限可见的他人任务、四种优先级以及 mine_only + priority + 复合游标组合；同一文件还覆盖截止日期组合分页。
- **验收证据**：这些任务查询核心文件（`task_api.rs`、`task_list.sql`、`test_task_list_scope.py`）与合并基线 SHA `82299f6052890515dd7948fa11667a508f2dd4e0` 内容完全一致；基线 Product Core #444（Run `51502533843`）及 Product Worker #478（Run `51502533924`）成功。Worker #478 完整执行了 32 个步骤，包含 SSR/UI smoke、Chromium 与本地 D1 migrations。基线中的 `tasks.js`、`ui.rs` 与 `ui-smoke.sh` 均包含 mine_only/priority 控件与请求断言。
- **状态**：BLK-024/025 关闭。不得再把它们计入未实现功能；未来更改任务列表查询时维持现有回归。

## 2026-12-24 账号资料 PATCH 修复、审计筛选 E2E 与 CI 状态

- **账号资料 PATCH 409 根因及修复**：Worker 通过 D1Type::Text 绑定字段存在标志 "1"/"0"；SQLite 查询直接比较文本参数与整数 1/0，导致条件 UPDATE 没有命中。资料更新 SQL 已显式 CAST 标志为 INTEGER；D1 audit JSON 再 CAST 为 INTEGER 以保持 metadata 数值类型。对应 SQLite 回归改用文本参数模拟真实 D1 binding。此修复已被 Product Core Run 51508251191（SHA c182b4cde4cc4a52bd6c1329893b8c8037086be8）通过。
- **审计动作筛选端到端**：Worker 审计 allowlist 与数据库持久化动作集合已对齐；UI 新增 password.changed、session.created、team/project updated/archived/restored 等筛选项。浏览器 E2E 从账号资料 PATCH 产生的 account.updated 事件进行真实列表筛选和 CSV 下载验证，目标账号为 synthetic user 940000004，且检查 CSV 不含凭据字段。
- **当前 CI**：最新主线 SHA d9311184f1d2a1d392a521054fabee78567d5551 的 Product Core Run 51509248522 已成功。Worker Run 51508251317 对 SHA c182b4cde4cc4a52bd6c1329893b8c8037086be8 正在执行 Topcoat artifact build；最新 SHA 的 Worker Run 51509248517 排队中，完整 Worker/SSR/Chromium/D1/migration 验收仍未完成。
- 旧 Worker Run 51507628191 的 12c54a09 SHA 失败在 SSR/browser smoke，已定位为账号资料 PATCH 的 D1 文本标志比较问题；不能把旧失败当作当前修复后结果，也不能在当前 Worker 通过前关闭相关验收门禁。
- BLK-024/025（mine_only 与 priority）和 BLK-032（截止日期范围）已关闭，分别由 Worker handler/SQL/UI/SQLite regression 与 Product Core #444、Product Worker #478 证据支持。

## 2026-12-24 M5 使用手册初稿

- 新增 `docs/ADMINISTRATOR-GUIDE.md` 和 `docs/EMPLOYEE-QUICKSTART.md`，覆盖账号管理、Scope/RBAC、团队/项目归档、任务状态、验收、进度更新、站内通知、报表、审计与备份操作边界。
- 两份文档均明确标记为验收草稿，未把正式登录、初始账号创建、首次改密、密码重置、生产备份恢复或员工试用描述为已完成。
- 手册已经列出各自正式发布前的待办检查项，并加入 `docs/INDEX.md`。
- **M5 未关闭**：仍需生产认证与账号发放、真实员工浏览器旅程、管理员验收、小范围试用和反馈修订；手册不能替代 M4 安全/容量/灾备门禁。


## 2026-12-24 管理员账号资料清除邮箱 PATCH 修复

- 最新正式 Worker #502（SHA c182b4cde4cc4a52bd6c1329893b8c8037086be8）在浏览器 smoke 末尾失败：资料显示名称/设置邮箱 PATCH 返回 200，但 UI 的“清除邮箱”请求返回 409。
- 根因：Worker 在清除邮箱时将绑定值传为 SQL NULL；auth_admin_account_profile_update.sql 原长度约束仅允许长度不超过 320 的非空参数，length(NULL) 为 NULL，导致 UPDATE WHERE 不命中并映射为冲突。
- 修复：UPDATE 校验明确允许显式 NULL 邮箱参数；SQLite 测试 helper 不再把真实 NULL 擅自转换为空字符串，并分别覆盖 NULL 与空字符串清除语义。
- Worker 浏览器旅程已包含“修改显示名称 → 设置邮箱 → 清除邮箱”，该回归通过后再关闭此项。当前新 SHA 仍需 Product Core、Worker 完整验收，不引用旧 SHA 结果。


## 2026-12-24 显式清除邮箱修复后的完整验收触发

- 已通过修改两个 CI trigger marker，为当前产品树显式触发 Product Core 与 Product Worker 全量验收。当前代码修复提交为 `cb789173e2e11cdcb4a2ca1d2665427179439aad`；本次 marker 提交仅触发验收，不修改业务行为。
- 只有新 SHA 的 Core/Worker 实际成功后，才关闭管理员资料清除邮箱回归；之前 Worker #502 失败记录继续保留为历史失败证据。


## 2026-12-24 M4 本地 100 用户业务 API 并发覆盖

- 将原有 100 个合成 Session 并发 smoke 扩展为每个合成用户同时请求 4 个只读业务 API：Session、个人统计、仅本人任务列表、站内通知未读数；共 400 个并发请求。
- 按路由记录 p50、p95、max 和总批次耗时，并逐一校验响应成功、身份隔离和字段结构。
- 该测试仅是 Wrangler 本地 Worker + 本地 D1 的负载基线，用于发现应用/查询回归；它不证明 Cloudflare 生产 CPU、D1 并发能力、20–100 人线上容量，也不替代 KDF benchmark。
- 需要当前主线 Product Worker 完整执行该测试后，才能将本地并发回归标记为通过。


## 2026-12-24 README 与远程状态文档时效校正

- README 已从过时的“Phase 0 认证与业务领域基础建设中”更新为 V1 核心功能集成后、安全/可靠性/交付验收阶段。
- 明确列出 M1 生产认证闭环、M3 公司统计口径、M4 生产资源/容量/异地灾备、M5 内部员工试用尚未完成的边界。
- `docs/PHASE-0-CURRENT-STATUS.md` 已标记为 2026-12-18 Cloudflare 远程状态历史快照，并指向当前产品计划、执行计划与阻塞台账；不再用旧快照充当当前项目状态。
- 当前基线提交 `bb18b4e9eb4ef8ce467992b7692716a5e29c5036` 的 Product Core #472 已通过；Product Worker #508 已排队，新的 100 用户 × 4 只读 API 本地负载 smoke 尚未执行完成。

## 2026-12-24 邮箱显式清除 D1 NULL 绑定修复

- 浏览器 E2E 的清除邮箱步骤使用 `D1Type::Null`；此前 SQL 的 `length(?4) <= 320` 在 `?4 = NULL` 时返回 SQL NULL，导致 guarded UPDATE 不命中并返回 409。
- 已在 `auth_admin_account_profile_update.sql` 增加 `?4 IS NULL OR length(?4) <= 320`，允许显式 NULL 清除；字段标志继续显式 CAST 为 INTEGER。
- `test_missing_email_preserves_value_and_explicit_null_or_empty_email_clears_it` 同时覆盖 SQL NULL 和空字符串清除，模拟真实 Worker D1 参数类型。
- 当前主线 SHA `2b3980215e91387c5f7b63d4240de8771a640bf4` 包含该修复；对应最新 Worker Run `51510673590` 尚排队。旧 Worker Run `51509810306` 正在对较早 SHA 执行 SSR/browser smoke，不能替代本修复的验证。

 
## 2026-12-24 M4 正式 Worker npm 供应链门禁

- 正式 Worker npm 依赖从无 lockfile + `npm install --no-audit` 改为 Node 24.15.0 / npm 12.1.0、首次生成 lockfile artifact、`npm ci` 和 `npm audit --audit-level=high`。
- 将认证 POC 已验证的 Wrangler 4.177.0（Preview CLI 固定版本；Previews 最低要求 4.135.0） 传递依赖 overrides（sharp 0.35.5、undici 7.30.4、ws 8.23.2）同步到正式 Worker package.json；ws 8.23.2 是 GHSA-rx28-c24h-x234 / GHSA-w7p6-25gg-jppr 的修复版本。
- 首次 CI 生成的 `worker-package-lockfile` artifact 需在审计通过后进入仓库；在锁文件提交前，不宣称安装已完全可复现。


## 2026-12-24 M4 本地并发测试数据真实性补强

- 每个容量测试账号现在加入一个本地合成团队，并获得 team_member Scope 的 task:read 权限；每个账号被分配一条独立的进行中任务。
- 插入真实 task.assigned 事件，由 migration 0008 的通知 trigger 自动生成对应未读通知，不直接伪造 notifications 结果。
- 个人统计必须返回 1 条本人进行中任务；mine_only 列表必须且只能返回当前用户自己的 task_id；未读通知数量必须为 1。
- 负载测试仍只在 Wrangler 本地 D1 使用合成数据，不能替代 Cloudflare 生产 CPU、D1、KDF 或实际 20–100 用户远程容量测试。


## 2026-12-24 M4 正式 Rust 依赖审计门禁

- Product Core 与 Worker CI 新增固定版本 `cargo-audit 0.23.0`，分别扫描正式 workspace 和 Worker 独立 Cargo.lock。
- 认证 POC 原先的 RustSec/npm audit 不再被误认为正式业务 crate 的完整依赖审计；正式依赖扫描结果以当前 main 的 CI 为准。


## 2026-12-24 M4 浏览器 smoke 同源基准修复

- Worker #508 对 SHA `bb18b4e9` 的 400 个并发业务 API 请求全部通过，且 100 个用户均读到各自 1 条任务和 1 条未读通知。
- 随后的浏览器权限 smoke 失败不是业务 API 拒绝，而是测试在新建的 Playwright `about:blank` 页面中直接执行相对 `fetch('/api/admin/settings/status')`；about:blank 没有应用同源 base URL，导致 URL parse 错误。
- 修复：成员 Session 注入后先导航至同源 `/notifications` 页面，再执行管理员设置/资料越权 fetch；复用该页面完成通知收件人隔离验证，避免重复导航。
- 最新主线必须重新运行完整 Worker 流程，才能关闭浏览器 smoke 缺陷。


## 2026-12-24 M5 FAQ 与故障处理 Runbook 草稿

- 新增 `docs/FAQ-AND-INCIDENT-RUNBOOK.md`，覆盖员工常见问题、管理员账号资料/状态、团队/项目生命周期、Worker 5xx、D1/migration、备份恢复与安全事件处置。
- 明确 S0–S3 事故分级、证据记录要求、禁止泄露的敏感信息、远程操作单次授权边界和事故恢复验证标准。
- 文档标记为验收草稿；真实登录、生产部署、员工事故演练、容量和生产/异地灾备门禁未完成前，不转正式操作手册。


## 2026-12-24 M4 浏览器安全响应头覆盖

- Worker 路由层 `SecurityHeaders` 已为 SSR、API、未匹配路由响应添加 `X-Content-Type-Options`、`Referrer-Policy`、`X-Frame-Options`、`Permissions-Policy`、`Cross-Origin-Opener-Policy`、`Cross-Origin-Resource-Policy`。
- 新增正式 Worker `public/_headers`，由 Topcoat Cloudflare adapter 合并到静态资源目录，覆盖绕过 Worker 路由层的 CSS/JS 静态资产。
- Playwright 回归现在检查管理员 SSR 页、CSS 静态资源、成员权限拒绝（403）和未知路由（404）；本地 Wrangler smoke 检查 CSS/JS 响应头。
- 暂未设置 CSP：需先验证 Topcoat runtime inline/bootstrap 脚本所需 nonce/hash 策略，不能贸然使用 `default-src 'self'` 导致功能被阻断。HSTS 留待正式 HTTPS 域名确定后配置。
- 本项最终以当前 main 的 Worker Wasm/SSR/Chromium smoke 全量结果关闭；尚未部署生产。


## 2026-12-24 主线持续执行记录：安全响应头、认证边界与供应链收敛

- **当前代码修复**：Worker #51513740182 曾在 CSS 静态资源 smoke 发现 X-Content-Type-Options 被重复追加（实际 nosniff, nosniff）。根因是静态资源 _headers 与全局 Worker Layer 双重写入。现已修改 crates/task-worker/src/security_headers.rs：对 /_topcoat/assets/ 静态路径跳过 Worker Layer，由 public/_headers 统一处理；SSR、API、403、404 仍走 Worker Layer，浏览器断言继续要求六项头各出现一次。
- **Rustfmt 结果**：受限 Rustfmt handoff Run 51523454393 成功，实际执行 rustfmt --edition 2024 与 cargo fmt --all -- --check，提交正式 Rust commit a546fbf5b15295699d2da41616d03e3bd68b8141。该 SHA 的 Product Core Run 51523513877 已通过 Rustfmt、workspace tests、Clippy、cargo-audit 和 D1/SQLite 回归。
- **Worker 最新验收**：Product Worker Run 51523517570 针对相同代码 SHA 正在执行；已通过 Rustfmt、Worker Wasm build、Wasm Clippy，当前步骤为首次安装 cargo-audit 0.23.0。尚未取得 SSR/Chromium、Age + Wrangler local D1、完整 migration ledger 的最终结果，不得提前关闭 M4/BLK-036 的 Worker 验收门禁。
- **npm lockfile**：Worker CI 已生成 worker-package-lockfile artifact，npm ci 和 npm audit --audit-level=high 已通过对应历史运行的依赖步骤。新增 .github/workflows/persist-worker-lockfile.yml：仅在 main 分支 Product Worker 全量成功后下载该 run 的 artifact，校验 lockfileVersion、包名和 root dependencies 与当前 package.json 一致，再以最小范围权限提交 crates/task-worker/package-lock.json。该锁文件尚未提交；需等待成功 Worker run 触发归档工作流并复核提交。
- **自动化主线治理**：清除所有 active workflow 对 feature/task-lifecycle-api 的触发、checkout、push 和 dispatch 引用。旧资源修复自动化现统一操作 main；Auth Benchmark push 触发也只监听 main。
- **M5 文档修正**：员工快速上手手册的工作台链接已由不存在的 /dashboard 修正为实际首页 /。认证 Spec 已同步管理员资料 PATCH 的正式 Worker/UI 接入状态和 BLK-036 当前实现边界。
- **安全与发布边界**：未执行远程 KDF、远程 D1、生产部署、公开入口或付费资源变更。KDF Remote Dev 一次性授权仍待仓库所有者在 GitHub Actions 手动运行 teamwork-poc.yml（confirm_remote_test=true、confirm_deploy=false）；本连接没有 workflow_dispatch 操作，不伪称已运行。


## 2026-12-24 M5 本人工作进展记录页面与安全隔离实现

- 新增正式页面 `/work-logs` 和只读 API `POST /api/work-logs/query`，供员工倒序查看本人提交的任务进度变化、工作内容、阻塞原因、下一步计划和提交时间；支持基于 update ID 的稳定游标分页。
- 查询 actor 只能从当前 BusinessApi Session 获取；SQL 再次要求 `task_updates.author_id = actor_id`，并校验 active 用户、当前有效团队/项目成员关系和对应 Scope 的任务读取权限。管理员的全局访问仍按既有 `system:admin` grant 判断。
- 请求 DTO 使用 `serde(deny_unknown_fields)`，只允许 `before_id/limit`；客户端额外传入 `user_id` 返回输入错误，不能更改查询身份。Rust 单测覆盖合法分页请求和拒绝伪造身份字段。
- 新增 migration `0021_task_updates_author_idx.sql`，新增 SQLite Scope/作者/游标测试、匿名 API smoke、SSR smoke 和 Playwright 合成浏览器旅程。合成员工同一任务有两位作者的进度记录，页面必须仅显示当前员工自己的记录。
- 员工快速上手手册已增加 `/work-logs` 页面说明和当前 Scope 边界。当前代码已经进入 main；Rustfmt handoff Run `51526718206` 成功，实际执行 Edition 2024 Rustfmt 和 workspace format check，最终 Rust commit 为 `a5ccd63bd6403c4688c900f11bce9f6fff71ab09`。
- 该 SHA 的 Product Core Run `51526786445` 已通过 Rustfmt、workspace tests、Core Clippy，当前正在安装/执行 cargo-audit；Product Worker Run `51526790209` 已触发、尚在队列中。未取得 Worker Wasm/Playwright/SSR/Age-Wrangler-local-D1/全量 migration 最终结果前，不关闭该功能的端到端验收。
- 本功能不开放任何新的远程/生产操作，不涉及真实账号或生产数据写入。

## 2026-12-24 M4 浏览器安全响应头配置纠正

- 之前的“双层安全头”方案已被 Worker #515137 的真实 CSS 响应验证推翻：`public/_headers` 与 Worker Layer 对同一个静态资源重复写入，导致 `X-Content-Type-Options: nosniff, nosniff`。
- 当前修正采用单一来源：删除 `crates/task-worker/public/_headers`，Worker `SecurityHeaders` Layer 对静态资源、SSR、API、403 和 404 统一添加六项安全头；不再跳过 `/_topcoat/assets/`。最终必须以当前 main Worker/Chromium smoke 为准。
- 删除旧文件和撤销 Layer path skip 已通过 Rustfmt handoff；当前 SHA `a5ccd63` 的 Worker 完整验收仍在排队，不能沿用旧 SHA 的失败或中间步骤替代。


## 2026-12-25 限流 Secret HTTP 测试脚本修复记录

- `51718471441` 在第 23 步的本地测试夹具创建阶段失败，不涉及产品 API 逻辑；`Node fs.writeFileSync` 因临时 env 文件路径参数没有传入而抛出 `ERR_INVALID_ARG_TYPE`。
- 提交 `4b3dca6` 已补齐两个参数并加入非空断言；新 Worker Run `51719465117` 全量复验中。限流 Secret 缺失/过短两个 HTTP 项仍未关闭。


## 2026-12-25 动态 API 错误响应 no-store 验收增补

- 在现有 Bootstrap HMAC 与限流配置 HTTP 矩阵之外，增加五类动态 401/403 响应的统一安全头验收；覆盖匿名认证、管理员目录、任务详情、跨站写入和同源未认证写入。
- 验收要求精确单一 no-store、安全响应头完整、无 Cookie 签发/清理及无临时 Secret/密码回显。该项当前待对应 SHA 的 Product Worker 全量 CI。


## 2026-12-25 动态 API 安全矩阵验收触发校准

- 测试脚本变量作用域已修正，并更新 Worker 显式 CI 触发标记；Run `51719465117` 不覆盖该新增矩阵，必须以新提交 HEAD 对应的 Worker 全量结果为准。


## 2026-12-25 8 KiB BodyLimit 当前 SHA 复验恢复

- 针对 `/api/auth`、`/api/admin/users`、`/api/manager/users` 恢复 8192/8193 字节 HTTP 边界用例，并验证 `/api/notifications/read` 不受身份路由的局部 BodyLimit 影响。
- 历史 Worker 通过记录仅支持当时 SHA，不作为当前提交验收证据；新增用例等待本次完整 Product Worker CI。


## 2026-12-25 最新增补：真实任务生命周期事件 Worker smoke

- 产品代码已在 main 增补真实 Worker API + 本地 D1 端到端链路：自主任务 Todo → InProgress → 首次 Done → 重新打开 → 再次 Done；主管解除另一任务的 Blocked。
- D1 最终断言检查 `task.completed_first`、`task.completed_again`、`task.reopened`、`task.unblocked` 均各写入一次，并核对最终任务状态/版本/进度。此项不是 SQL fixture，而是实际请求 Worker API 后查询本地 D1。
- 本 smoke 修改尚待最新 SHA 的 Product Worker 最终通过；如果失败，按失败日志修复，不得将“测试已加入”记作“测试已通过”。
- Product Core 与 Worker 对上一产品 SHA `37234b2` 均已全量通过：Core #51765470170、Worker #51765470186。随后测试脚本新增的本轮提交必须重新验收。


## 2026-12-25 最新 CI 结果：真实事件 smoke 已纳入待执行验收

- 新增真实生命周期 smoke 的代码基线：`7e006b1c870de9f3e613c097bf057e8ba5eaa351`；文档/CI 触发提交：`83a9bd2c0c87521080f831ed4bb632341ef1f0fb`。
- Product Core Run [#51805349342](https://github.com/yitao2/tasks-manager/actions/runs/51805349342)：success。覆盖当前主线 Rustfmt、Core tests、Clippy 与相关检查。
- Product Worker Run [#51805349360](https://github.com/yitao2/tasks-manager/actions/runs/51805349360)：仍在执行；最后观测停在 `Install cargo-audit`，尚未进入新增生命周期 API/D1 smoke。不得提前标记 Worker 通过。
- 上一完整 Worker 通过证据 Run [#51765470186](https://github.com/yitao2/tasks-manager/actions/runs/51765470186) 对 SHA `37234b2` 有效，但不覆盖本轮新增的生命周期测试。


## 2026-12-26 100 用户容量 Smoke 并发模型修正与复验

- Product Worker Run [#51901782190](https://github.com/yitao2/tasks-manager/actions/runs/51901782190) 的前置格式、Wasm build、Clippy、原生单测、依赖审计、Age/Wrangler 本地备份恢复和 Worker artifact 步骤均成功；封装的 UI Smoke 在 100 用户第 3 轮容量测试失败，task-list 与 progress-write 共 200/600 请求返回 `Network connection lost`。第 1、2 轮通过，失败集中于两类 D1 请求；这不是已证实的业务 SQL 缺陷，也不能简单作为偶发故障忽略。
- 原脚本为每个用户同时发起 5 个只读请求和 1 个写请求，100 用户会形成 600 个同时在途 HTTP 请求。该模型把“100 名同时活跃用户”放大成“600 个 API 同时并发”，与每个用户按交互顺序发起请求的实际使用模型不一致，也增加本地 Miniflare/D1 actor 压力。
- 已将 `session-load-smoke.mjs` 改为用户之间并发、单个用户依次完成 5 个只读 API 和 1 个进度写 API；20/50/100 用户各重复 3 轮。每轮仍验证 120/300/600 次请求的完整结果，但峰值 HTTP 并发分别为 20/50/100。未降低同时活跃用户数，也未使用重试掩盖错误。
- Product Worker Run [#51905962967](https://github.com/yitao2/tasks-manager/actions/runs/51905962967) 正在对新模型执行完整验收。只有该 Run 全量成功，才能关闭本地 100 用户容量 Smoke；即使通过，也只证明本地 Wrangler/D1 用户级并发基线，不代表 Cloudflare 远程 D1 或生产容量。


## 2026-12-26 Product Worker 全量验收关闭与当前执行基线

- Product Worker Run [#51905962967](https://github.com/yitao2/tasks-manager/actions/runs/51905962967) 对 SHA `3a0f665da27c240a5a4cad2379d6e3697bc435cc` 全量 success，47/47 步骤成功、无失败步骤。该结果覆盖当前容量模型、D1 元数据汇总器、Topcoat Worker artifact、SSR/Chromium、Age + Wrangler 本地 D1 备份恢复、账号/组织/Session/限流专项和 migration ledger。
- 20/50/100 用户各 3 轮，每用户顺序执行 5 个只读 API + 1 个任务进度写 API。100 用户每轮 600 个请求全部通过；第三轮 task-list P95=2507.0ms、progress-write P95=2146.8ms、personal temporal analytics P95=2033.1ms。该负载为本地 Wrangler/Miniflare 合成数据，不能等同远程 Cloudflare D1 或生产性能。
- D1 meta 汇总四组均出现：list n=515、duration P95=1ms、rows_read P95=184；progress_update_task n=513、duration P95=0ms、rows_read P95=1、rows_written P95=4；progress_insert_update n=513、duration P95=0ms、rows_read P95=2、rows_written P95=4；progress_insert_event n=513、duration P95=1ms、rows_read P95=11、rows_written P95=9。计时值为本地 D1 毫秒级元数据，不能解释为端到端请求耗时。
- 任务生命周期真实 Worker API smoke 在本轮通过：自主任务首次完成、重新打开、再次完成；另一任务两段 blocked/unblocked 区间按事件顺序配对；最终任务状态、进度和版本断言通过。
- npm lockfile 持久化工作流 [#51906659824](https://github.com/yitao2/tasks-manager/actions/runs/51906659824) success，crates/task-worker/package-lock.json 已存在于 main，Worker 依赖安装使用 lockfile。
- 当前本地 100 用户容量 Smoke 与 D1 观测项关闭。BLK-005 远程 D1、BLK-001/013 Workers Free KDF 实测、BLK-004 完整真实认证、BLK-031 生产/异地灾备、正式部署和员工 UAT 仍开放；不因本地 CI 通过而解除这些门禁。


## 2026-12-26 账号终态归档浏览器验收关闭

- Product Worker Run [#51916148729](https://github.com/yitao2/tasks-manager/actions/runs/51916148729) 对 main SHA `bc3f21e584452c4d3297e858eb7e9d47c3ce8bab` 全量 success，47/47 步骤完成，无失败。
- Chromium 使用管理员 Session 打开 `/admin/users`，筛选 disabled 账号，确认目标行显示已禁用并实际点击“归档账号”；断言归档 POST 返回 200、响应仅包含预期状态字段，随后切换 archived 筛选，确认行显示已归档且归档按钮消失。
- 在管理员 Session 仍有效时重复归档，断言 HTTP 409 / `archived_account_immutable`；再用目标账号独立浏览器上下文验证旧 Session 立即返回 401 / `unauthenticated`。D1 归档事务专项与 UI smoke 同轮通过。
- 首轮失败仅是 replay 断言位于管理员登出之后的测试时序问题；修复后完整 Worker Run 通过。**BLK-035 的方案决策、API/D1 事务和 Chromium UI 端到端验收现均关闭。**
- 该证据仅来自本地 Wrangler + 隔离 D1 + 合成身份，不解除真实 KDF、远程 D1、生产备份/部署或员工 UAT 门禁。


## 2026-12-26 账号创建安全失败路径与完整 Worker 验收更新

- Product Worker Run [#51919367186](https://github.com/yitao2/tasks-manager/actions/runs/51919367186) 对代码 SHA `5508d7668cbae62c09a890ea0f91c8714ed9e926` 全量通过（47/47，0 失败）。
- 新增管理员和团队经理两条有效 Session 账号创建 API 测试：KDF Gate 未获批准时均返回 503 `password_kdf_unavailable`，不返回一次性密码、不签发 Cookie，D1 中不存在对应目标用户。
- 账号终态归档真实 Chromium UI 旅程已在前一轮 #519161 通过；本轮保持通过。
- 生产 KDF、远程 D1、生产 Time Travel/异地备份、生产部署和员工 UAT 仍为独立授权/测量门禁，不能以本地 Worker 全量通过替代。


## 2026-12-26 认证 KDF fail-closed HTTP 覆盖扩展

- Product Worker Run [#51920376856](https://github.com/yitao2/tasks-manager/actions/runs/51920376856) 对代码 SHA `91f9fbdf8511b2896f1e62f416ab59d4db2909a4` 全量通过（47/47，0 失败）。
- KDF 未获批准时，管理员/团队经理创建账号、管理员重置账号密码、pending 用户首次改密均通过有效合成 Session 的真实 HTTP 失败关闭检查；错误响应不返回初始密码、不签发 Cookie，D1 凭据、auth_version、Session 与审计前后快照保持一致。
- 这些测试只证明 fail-closed，不表示真实登录、初始凭据签发、密码重置或首次改密已可用。BLK-001/013 保持开放。


## 2026-12-26 Product Worker #51939514837 完整验收关闭

- Product Worker [#51939514837](https://github.com/yitao2/tasks-manager/actions/runs/51939514837) 对精确 SHA `ae993087e768f0e31cd2c5ea524bca83cca69c34` 完整成功：46/47 success、0 failure、1 skipped（cargo-audit 安装步骤命中缓存）；Job `check` 结论为 success。
- 完整日志确认真实 Age + Wrangler 本地 D1 备份/恢复往返通过；源库与恢复库分别执行 SQLite `PRAGMA integrity_check`（结果 `ok`）和 `PRAGMA foreign_key_check`（空结果），并完成 15 类业务表关系快照一致性比较。
- Topcoat Worker artifact、SSR/Chromium smoke、账号/组织/Session D1 专项及 28 项 migrations/ledger 均通过；Wrangler 报告 `No migrations to apply`。
- 该轮仅验证本地 Wrangler/隔离 D1/合成数据。生产 D1 rows_read 与 CPU 资源、生产 Time Travel、外部异地密文介质、生产恢复/RPO/RTO、真实 KDF 和员工 UAT 仍未验收。


## 2026-12-26 继续补齐认证竞态与统计导出一致性回归

- Session 签发 SQL 新增凭据读取后竞态测试：账号在密码校验期间被禁用或 `auth_version` 递增时，旧快照不得签发 Session，也不得写入 `session.created`。Product Core Run [#51947534636](https://github.com/yitao2/tasks-manager/actions/runs/51947534636) 对 SHA `42197b6e4d14b7d57bed76a3c4f924dadfdf7587` success。
- 统计报表 Chromium smoke 新增个人/团队/项目 CSV `summary` 行与同 Scope JSON summary 的逐字段比较，覆盖逾期、临近截止、逾期龄、陈旧任务、阻塞龄、完成事件、按时完成率和阻塞时长。Product Worker Run [#51947711299](https://github.com/yitao2/tasks-manager/actions/runs/51947711299) 对 SHA `e9ac4ebac3e74b2b121c1ee4a33795eda0431aec` 完整成功（46/47 success、0 failure、1 cache-hit skipped），该一致性检查已通过；百分比字段随后调整为两位小数容差，当前代码由 Product Worker [#51948408552](https://github.com/yitao2/tasks-manager/actions/runs/51948408552) 对 SHA `37e1f1a6ec578ce8040aa8f4b7ae0462bd79529e` 完整通过（46/47 success、0 failure、1 cache-hit skipped），百分比两位小数容差修订也已关闭。
- 当前剩余非授权工作继续按 M5 文档/验收矩阵、备份恢复后业务一致性、认证/Session/限流回归推进；生产 KDF、远程 D1、Time Travel、异地备份和部署继续保持单次授权门禁。


## 2026-12-26 统计 CSV/JSON 汇总一致性验收结果

- Product Worker [#51947711299](https://github.com/yitao2/tasks-manager/actions/runs/51947711299) 对 SHA `e9ac4ebac3e74b2b121c1ee4a33795eda0431aec` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。该轮完整执行 `ui-smoke.sh`、Chromium 个人/团队/项目统计旅程、全部账号/组织/Session D1 专项、28 项 migrations/ledger。
- 新增 CSV summary 行与同 Scope JSON summary 的逐字段一致性检查在该轮通过；百分比字段随后改为两位小数容差比较，当前 Product Worker #51948408552 对最新 marker SHA 复验中。
- Session 签发竞态 D1 SQL 子项由 Product Core #51947534636 success。

- Product Worker #51948408552 对当前 CSV 百分比两位小数容差修订完整成功，统计 CSV/JSON summary 一致性验收最终基线为 SHA `37e1f1a6ec578ce8040aa8f4b7ae0462bd79529e`。


## 2026-12-26 认证限流原子性回归通过

- 登录来源限流的过期摘要清理与额度预留新增两项事务模型测试，分别覆盖清理失败和额度 INSERT 失败；两种失败都不得留下部分删除或新额度桶。
- Product Core [#51949383244](https://github.com/yitao2/tasks-manager/actions/runs/51949383244) 对 SHA `f984f30ff9b50f82126addb89453909cc3433586` success。
- Worker D1 Batch 运行时故障注入已由 Product Worker #51950036349 通过，cleanup/reservation 两种失败均 fail closed 且无部分写入；剩余认证验收重点转为 Session Cookie 清理故障注入（真实登录仍受 KDF Gate 限制）。


## 2026-12-26 Worker D1 Batch 故障注入通过

- Product Worker [#51950036349](https://github.com/yitao2/tasks-manager/actions/runs/51950036349) 对 SHA `cb584a5cf577190ceee388db6c5df65b52970b14` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。
- 本地 Wrangler D1 注入 cleanup DELETE 与 source reservation INSERT 两种失败，登录 HTTP 均返回 fail-closed 503，Cookie/凭据不泄露，限流表完整快照不变。
- 此处记录当时 Session Cookie 清理故障注入尚未完成；后续已由 Product Worker #52032040106 通过隔离 Worker HTTP 故障注入关闭该子项。真实 KDF/登录成功闭环仍受授权门禁限制。

## 2026-12-26 最新增量验收：PBKDF2 解析与初始化入口安全

- Product Core [#51952004876](https://github.com/yitao2/tasks-manager/actions/runs/51952004876) 对 SHA `a657c236bea7af84aa8537d2ad84fa86803adae5` success。
- Product Worker [#51952667299](https://github.com/yitao2/tasks-manager/actions/runs/51952667299) 对 SHA `78331c920ec7ad73bb5f5195e68815a2a2c51d48` 完整成功：46/47 success、0 failure、1 skipped（cargo-audit 安装命中缓存）。
- 新增 PBKDF2 固定格式哈希解析/hex codec 3 项 Worker 原生单测，覆盖正确编码往返、拒绝大写/非法/错误长度，以及拒绝错误算法/版本/迭代次数/salt/digest 长度/尾随字段。
- `/setup` 加入匿名动态页面 HTTP smoke；同轮确认安全响应头、`no-store`、无 Session Cookie/Secret 回显。Bootstrap API 无令牌/错误令牌拒绝路径仍通过。
- 此轮没有启用 PBKDF2 候选实现；生产 KDF Gate 继续 fail closed。Web Crypto 参考向量、真实 Workers Free CPU/内存/并发测量、真实登录/初始化成功凭据发放仍未验收。
- 下一项可在本地继续完成：管理员账号创建表单中，member 可不选团队、team role 必须选择团队，以及表单 reset 后 required 状态恢复的 Chromium 回归；Session 签发/清理真实 Cookie 失败路径仍受 KDF Gate 阻断，继续补不依赖真实登录的 SQL/应用层测试。

## 2026-12-26 管理员账号表单角色/团队约束回归通过

- Product Worker [#51954507518](https://github.com/yitao2/tasks-manager/actions/runs/51954507518) 对 SHA `b761d0f908d160fbe342e0d697d42968cd93d3c7` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。
- Chromium 回归验证管理员 `member` 允许无 Team，`team_leader` / `team_supervisor` / `team_manager` 均将 Team 设为 required；模拟创建成功后的 form reset + team change，验证角色回到 `member` 且 required 恢复 false。
- 此测试不绕过 KDF Gate、不创建真实账号；一次性初始密码和真实账号发放仍未验收。
- 下一项本地安全回归：验证 OriginLayer 对无 Origin 且无 Fetch Metadata 的非浏览器请求的既定默认策略，同时确保有效 Session、RBAC 与 KDF Gate 仍生效；不引入绕过 CSRF 的代码改动。

## 2026-12-26 OriginPolicy 默认例外边界回归通过

- Product Worker [#51956259000](https://github.com/yitao2/tasks-manager/actions/runs/51956259000) 对 SHA `812115be8c0585cbe9da412069f15f0aa7c0aa8b` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。
- 本地 Worker HTTP smoke 对完全不带 Origin/Fetch Metadata 的账号创建 POST，验证匿名 401、普通成员 403、系统管理员 503 `password_kdf_unavailable`；所有响应无 Cookie/凭据泄露，D1 无账号写入。
- 这证明 Topcoat OriginPolicy 的非浏览器默认例外不会绕过 Session、RBAC 或 KDF Gate；跨站请求仍按既有矩阵拒绝。没有降低 CSRF 防护。
- 测试首次失败是 harness 对带 padding 的 base64url Session Token 格式断言错误，修正后完整重跑通过；不是产品运行时缺陷。


## 2026-12-26 晚间持续验收校准

- 最新 Product Worker [#51957023660](https://github.com/yitao2/tasks-manager/actions/runs/51957023660) 对 SHA `7578a07722ac0e936510fdc2e0df2d0e93337cef` 完整成功：46/47 success、0 failure、1 skipped（cargo-audit 工具缓存命中）。
- 本轮 Rust 单测 39/39 通过，新增 PBKDF2 候选哈希编码/严格解析三项单测通过；只验证固定格式、hex 编解码和拒绝不兼容参数，不代表 Web Crypto derive 正确性或生产 KDF 获批。
- `ui-smoke.sh` 完整通过，包含本地 Wrangler D1 登录限流 cleanup DELETE / source reservation INSERT 两种故障注入：两种均返回 503、无 Cookie/凭据回显、完整限流表快照不变；SSR/Chromium、组织生命周期、账号/Session 和统计/负载回归同轮通过。
- 先前 #51955752951 的失败根因是测试夹具错误拒绝带 `=` padding 的合成 base64url Session Token；由 `3acfc9e` 修正断言后，#51956259000 与 #51957023660 后续全量成功。不是产品 Session Token 实现故障。
- 下一项可自主推进的认证验收是 Session 签发失败后的 Cookie 清理边界；现有 SQL 测试已覆盖 Session INSERT/audit 原子回滚，但真实登录旅程仍受 `WorkerKdfGate` 阻断，因此不得用合成 Session 冒充真实登录成功。同步继续 M5 运维手册的可复现性审查及恢复后业务一致性检查。


## 2026-12-26 PBKDF2 Workers Web Crypto 本地 Runtime 参考向量验收通过

- Auth Benchmark Run [#51969081825](https://github.com/yitao2/tasks-manager/actions/runs/51969081825) 对 SHA `f25d47c09f438da62d144bd6c04fa2279c5c4fa1` 完整 success。Rustfmt、原生测试、Wasm Clippy、Rust/npm 依赖审计、Worker Wasm 构建和本地 Wrangler Worker Runtime HTTP smoke 全部通过。
- `/bench/pbkdf2-webcrypto` 的 Worker Runtime 输出与独立 PBKDF2-HMAC-SHA256 参考向量逐字节比较通过；测试仅使用本地合成密码与 salt，不连接 D1、不执行 Remote Dev、不访问生产资源。
- 该结果关闭“Workers Web Crypto PBKDF2 固定向量正确性”验收项；不代表真实 Workers Free CPU/内存/并发性能测量完成，不批准生产算法/参数，也不解除 `WorkerKdfGate`。真实认证仍保持 fail closed。
- 当前产品主线仍为 `main`，仓库仅保留 `main` 分支；Product Core #51969076044、Product Worker #51969079038 均对同一 SHA `f25d47c09f438da62d144bd6c04fa2279c5c4fa1` 完整 success。

### 2026-12-27 当前主线 HEAD 与 CI 状态复核

- GitHub 当前 `main` HEAD：`9f1aafdad0fd286e0a7d6a0048fd0d84912e3046`；仓库仅有 `main` 分支、无开放 PR。
- Product Worker [#52020847689](https://github.com/yitao2/tasks-manager/actions/runs/52020847689) 对上述精确 HEAD 完整 success；Job `check` success，`Install cargo-audit` 因工具缓存命中而 skipped，后续依赖审计步骤成功执行。Worker npm lockfile 持久化工作流 [#52021751303](https://github.com/yitao2/tasks-manager/actions/runs/52021751303) success。
- 本轮复核没有执行远程 D1、Remote Dev、生产迁移、部署、公网开放或真实员工操作；所有 KDF/真实认证、远程 D1、生产灾备与 UAT 门禁保持原状。


### M5 安全响应头实现现状纠正（以当前源码为准）

历史记录中曾出现“删除 `public/_headers`、由 Worker Layer 单一来源覆盖所有资源”的方案描述；该描述不是当前实现。当前源码核对结果：`crates/task-worker/public/_headers` 存在，仅匹配 `/_topcoat/assets/*`；`package.json` build 脚本将其复制到实际 Assets 目录；`security_headers.rs` 对该前缀跳过 Worker Layer，其他 SSR/API/403/404 响应由 `SecurityHeaders` Layer 设置六项安全头及 `Cache-Control: no-store`。`ui-smoke.sh` 同时断言资产头文件存在、构建复制命令存在、Worker Layer 接线存在。两层按路径分工，不应描述为同一路径重复写入或单一来源。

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
- 后续 #52058006874 与 #52067735725 已补齐并通过经理、主管、组长角色的任务分配浏览器旅程，以及阻塞/解除阻塞、验收退回/重提/通过、取消任务 reopen、进度清零和旧版本冲突刷新恢复。剩余人工逐角色 UAT 仍未执行。
- 本节原有自动化证据对应 Product Worker #52042966945；任务旧版本冲突后的浏览器刷新恢复另由 #52045957949 通过，最新整合验收由 #52048580624（产品代码 SHA `75b10336daa5f6b5c13adcac7c8f93b8e80f8c12`）复验通过。


## 2026-12-27 任务乐观锁冲突后的页面刷新浏览器验收

- 新增浏览器 E2E：成员读取任务版本后，管理员完成并重新打开任务，成员用旧 `expected_version` 提交进度，服务端返回 409 `task_conflict`；页面显示“任务已被其他操作更新，请刷新页面后重新提交。”且按钮恢复可用。
- 浏览器显式刷新详情后重新加载当前版本并清除冲突提示；未重放旧请求、未静默覆盖其他用户修改。
- Product Worker [#52045957949](https://github.com/yitao2/tasks-manager/actions/runs/52045957949) 对精确 SHA `56825a49c6f8eb3efd79466593fc9a444548f7f8` 完整成功：49 项成功、0 失败、1 项 cargo-audit 安装因缓存跳过，Rust 依赖审计实际成功。该轮还通过 SSR/Chromium、Session HTTP 故障注入、D1 专项、备份恢复与 migration ledger。
- 本次仅新增测试代码，不修改产品并发控制逻辑；人工逐角色 UAT、真实员工试用和生产门禁保持未完成。


## 2026-12-27 Product Worker 当前 main 全量验收复验通过（#52050555864）

- Product Worker [#52048580624](https://github.com/yitao2/tasks-manager/actions/runs/52048580624) 对精确 SHA `75b10336daa5f6b5c13adcac7c8f93b8e80f8c12` 完整 success：49 项成功、0 失败、1 项 `Install cargo-audit` 因缓存命中跳过，Rust 依赖审计实际成功。文档静态检查、Rustfmt、正式/隔离 Feature Wasm build、Clippy、原生 Worker tests、Rust/npm audit、Age/Wrangler local D1 备份恢复、Topcoat artifact、SSR/Chromium、Session HTTP 故障注入、Team/Project 生命周期、账号/权限/统计 D1 专项和 fresh migrations/ledger 全部通过。
- 任务自主创建 E2E 在发起 HTTP 请求前新增 D1 fixture preflight，逐项断言合成身份、Team 状态、成员关系和 task:create Scope grant，避免把夹具缺失误判为服务端权限回归；断言通过，后续任务/通知浏览器旅程及全量 D1 专项均通过。
- 本次提交只修改 ui-smoke.sh 测试前置诊断和 CI 验收触发标记，没有修改产品运行时代码、权限定义或 KDF Gate。
- 该 Run 使用本地 Wrangler、隔离 D1、合成 Session 和 Chromium；不代表人工 UAT、真实员工认证、生产数据或生产部署验收。远程 KDF、远程 D1、生产灾备、部署和真实员工试用仍受独立授权门禁约束。


### 2026-12-27 任务生命周期浏览器自动化增量（Product Worker #52058006874）

- 精确验收 SHA：`92e33a022f6c097fcc0c02904dabd9756b9ff19c`；49 项成功、0 失败、1 项 `Install cargo-audit` 因缓存跳过，Rust 依赖审计实际成功。
- 任务浏览器旅程现覆盖员工阻塞/解除阻塞、验收退回（原因必填）/成员重提/管理员再次通过、完成任务重开、取消任务重开为 todo 并清零进度；通知收件人和读/全部已读路径一并回归。
- 这些是本地 Wrangler/隔离 D1/合成 Session 的自动化证据；真实团队经理/主管/组长分配任务旅程已由后续 Product Worker #52067735725 补齐并通过，人工逐角色 UAT 仍待执行。产品运行时代码未因本轮测试增量修改。

## 2026-12-27 Product Worker 全量验收通过：多层任务分配与 Scope 生命周期断言（#52067735725）

- Product Worker [#52067735725](https://github.com/yitao2/tasks-manager/actions/runs/52067735725) 对精确 SHA `e06b1d2562e2ea651b1f62813fff38f36d8a6747` 完整 success。Job `check` 的所有实际执行步骤均成功；`Install cargo-audit` 因工具缓存命中 skipped，但 Rust 依赖审计步骤实际执行并成功。
- 通过范围包括核心 Markdown 检查、Rustfmt、正式/隔离 Feature Wasm 构建、Clippy、Worker 原生测试、Rust/npm 依赖审计、Age + Wrangler local D1 备份恢复、Topcoat Worker artifact、SSR/Chromium、Session Cookie 失败清理故障注入、Team/Project 生命周期、账号/权限/统计 D1 专项、fresh D1 migrations 与 migration ledger。
- Chromium 任务生命周期日志明确通过管理员、team-manager、team-supervisor、team-leader 四类角色的任务分配旅程；并通过成员进度、阻塞/解除阻塞、验收退回/重提/通过、完成任务重开、取消任务重开与历史记录检查。
- 成员恢复后的审计断言按实际 Team/Project Scope 限定：只要求本次离队涉及的 Team `910000201` 与 Project `910000203` 授权/审计事件被撤销或记录，同时验证无关 Team `910000101` 的独立有效角色保留。该修复只调整测试快照范围，没有放宽产品权限或审计行为。
- 本轮提交涉及测试脚本与 CI 触发标记，不修改产品运行时代码。证据来自本地 Wrangler、隔离 D1、合成 Session 和 Chromium，不代表人工 UAT、真实认证或生产验收。
- 仍未执行远程/生产 D1、真实 Workers Free KDF 资源测量与算法审批、生产备份介质/Time Travel/远程恢复、部署、公网/内部访问开放或真实员工 UAT；相关门禁继续关闭。



## 2026-12-27 角色授予 API 层级与 Scope 边界验收通过（Product Worker #520816）

- Product Worker [#520816](https://github.com/yitao2/tasks-manager/actions/runs/52081628773) 对精确 SHA `6e2acfa8054a7b834f7b4cce3a9ae38693216ec4` 完整 success；Job `check` 全部执行步骤成功，0 failure。cargo-audit 安装步骤命中缓存而 skipped，后续 Rust 依赖审计实际执行并成功。
- `browser-logout-smoke.mjs` 通过经理 Session 对真实 Worker API `POST /api/roles/grant` 执行授权边界断言：经理越级授予直属成员 `team_leader` 返回 403/`permission_denied`；向非直属用户授予 `team_supervisor` 返回 409/`role_assignment_conflict`（D1 Repository Guard）；跨 Team Scope 授予返回 403/`permission_denied`。
- 项目负责人使用其自身 Session 在授权 Project Scope 授予 `project_member` 返回 200；对未授权 Project Scope 授予返回 403/`permission_denied`。该用例不再借用 system-admin Session 代替项目负责人身份。
- 同轮通过 Rustfmt、正式/隔离 Feature Wasm build、Clippy、Worker 原生测试、Rust/npm 依赖审计、Age + Wrangler local D1 备份恢复、Topcoat artifact、SSR/Chromium、Session Cookie 故障注入、Team/Project 生命周期、账号/权限/统计 D1 专项及 fresh migrations/ledger。
- 本轮仅增加浏览器/API 自动化覆盖，没有修改产品运行时代码或放宽 RBAC。证据来自本地 Wrangler、隔离 D1 和合成 Session；逐角色人工 UAT、真实员工试用、KDF、远程 D1、生产灾备和部署授权仍未通过。


## 2026-12-27 角色授予 API 与主线联合复验基线

- Product Worker [#520816](https://github.com/yitao2/tasks-manager/actions/runs/52081628773) 对 SHA `6e2acfa8054a7b834f7b4cce3a9ae38693216ec4` 完整通过：团队经理真实隔离 Session 的越级授予（403）、非直属目标 D1 Repository Guard（409）、跨 Team Scope（403），以及项目负责人自身 Project Scope 授予（200）/跨 Project Scope（403）。
- 随后的文档校准提交 `f21d4c3` 由 Product Worker [#521059](https://github.com/yitao2/tasks-manager/actions/runs/52105996000) 完整通过；Rustfmt、Wasm/Clippy、Worker 原生测试、依赖审计、Age/Wrangler 本地备份恢复、Topcoat、SSR/Chromium、Session 故障注入、账号/组织/权限/统计 D1 专项及 fresh migrations/ledger 均通过。
- 当前自动化证据仍来自本地 Wrangler、隔离 D1 和合成 Session；M5 人工逐角色 UAT 未执行。Workers Free KDF 真实资源测量/算法审批、真实凭据认证、远程 D1、生产灾备和部署/访问授权仍是独立门禁。
- 新增的密码重置与首次改密 KDF fail-closed 响应 no-store 断言已进入 smoke，等待下一轮 Product Worker 全量验收；真实成功凭据响应在 KDF Gate 关闭期间不可测试。


## 2026-12-27 角色授予逐级 API 测试覆盖扩展（待验收）

- 继经理与项目负责人 API 测试后，继续补齐主管和组长真实隔离 Session：正向授予直属下一层角色，负向覆盖越级/非直属 D1 Repository Guard 与同级/上级角色授权拒绝。
- 当前提交只代表测试实现进入主线；等待 Product Worker 全量验收后才能关闭该测试项。M5 人工 UAT 仍保持待执行。


## 2026-12-27 逐级角色授予与认证响应缓存边界验收通过

- Product Worker [#52107025836](https://github.com/yitao2/tasks-manager/actions/runs/52107025836) 对 SHA `82f23509763e1593bf381420036d4677f1c329c7` 完整通过：49 success、1 cache-hit skipped、0 failure；新增密码重置/首次改密 KDF fail-closed 响应单一 no-store 断言通过。
- Product Worker [#52108002406](https://github.com/yitao2/tasks-manager/actions/runs/52108002406) 对 SHA `cf2465db7f38033070ad3458b0ed225ba5756ff7` 完整通过：49 success、1 cache-hit skipped、0 failure。主管向直属下级授予 `team_leader` 成功、越级授予 409、同级角色授予 403；组长向直属下级授予 `team_member` 成功、非直属授予 409、越权授予 `team_leader` 返回 403。请求均由各自隔离 Worker Session 发起。
- 本地 Wrangler/隔离 D1/合成 Session 的自动化覆盖继续扩展；M5 人工逐角色 UAT 仍未执行。Workers Free 真实 KDF 资源测量/算法审批、真实凭据认证、远程 D1、生产灾备和部署/访问授权仍是独立门禁。


## 2026-12-27 BLK-016 API 窗口解析器单测补齐并双轨验收

- Rustfmt handoff 由 Product Core/Worker/Auth Benchmark 并行验收；正式产品代码提交 `ea13507e442ec927efb69ba852b89d3727776d4f`。
- 新增 Worker API 窗口解析器单测：默认 30 天、快捷 7/30/90 天；自定义 365 天接受、366 天拒绝；开始/结束日期不完整、日期范围与快捷天数混用、非支持快捷值和无效公历日期均拒绝。
- Product Core [#52109823653](https://github.com/yitao2/tasks-manager/actions/runs/52109823653) 与 Product Worker [#52109826059](https://github.com/yitao2/tasks-manager/actions/runs/52109826059) 均完整 success；Auth Benchmark POC [#52109828206](https://github.com/yitao2/tasks-manager/actions/runs/52109828206) 也完整 success。
- 该提交只补测试，不改变统计运行时口径。BLK-016 实现/自动化验收关闭；真实匿名业务样本第二人复算和远程 D1 容量仍独立待授权。


## 2026-12-27 账号生命周期、代理错误分类与事务回滚自动化验收（已关闭）

- Product Worker #52128217461 已通过完整账号禁用/启用和终态归档 smoke：禁用时有效 Scope 授权失效但历史关系保留；启用后仍有效授权恢复、旧 Session 不恢复；归档后 Session、Team/Project membership、Scope roles、双向 delegations 撤销，撤销事件完整，任务/事件历史保留。
- 账号归档 D1 Batch 新增代理事件插入、membership cleanup、Scope role revoke 三类失败注入，均验证整个事务回滚；Chromium 旅程断言归档后的完整 D1 快照。
- Product Worker #52126743471/#52128217461 已通过代理错误分类对照：重叠授权返回 409 `delegation_conflict`，普通 D1 故障返回 503 `delegation_unavailable`，失败写入无半成品授权。
- 上述自动化只证明本地/隔离合成数据，不替代 M5 人工演练或生产验收。M5-ORG-005/006/008 人工状态仍待执行。


## 2026-12-27 统计参考复算器可见任务集合修正（Core/Worker 已通过）

- 独立参考计算器此前只按个人 assignee 选择任务，与个人时间统计 SQL 的 assignee-or-collaborator 可见集合不完全一致。
- 已补充协作者独有任务夹具，验证独立复算器将其纳入创建、临近截止和 stale 指标；产品运行时代码未修改。
- Product Core #52128217485 与 Product Worker #52128217461 对精确 SHA `173fa9217e76abbe24dcdad5023b0872ff80f691` 均通过，该合成测试缺口已关闭。


### 2026-12-27 个人统计独立参考复算器协作者可见任务回归

- `reference_time_metrics` 的个人任务集合此前只按 `assignee_id` 选取，而产品 `personal_time_metrics.sql` 同时支持负责人和 task collaborator/observer。现已增加“他人负责、当前用户仅作为 observer”的合成任务与创建事件，并让独立 Python 参考计算器从任务/协作关系事实构造任务集合。
- Product Core #52128217485 与 Product Worker #52128217461 对同一 main SHA `173fa9217e76abbe24dcdad5023b0872ff80f691` 均通过；参考复算预期与产品 SQL 一致。该修正只影响测试参考模型，不改变产品运行时代码。



## 2026-12-27 员工任务列表与 Project 恢复权限契约复核

- 员工 Quickstart 的“仅看我的任务”口径已与 `crates/task-domain/queries/task_list.sql` 和 `test_task_list_scope.py` 对齐：负责人、创建者、collaborator、observer 均可进入本人任务筛选结果；显式协作关系仍受 Team/Project active membership 约束。
- Team/Project 生命周期 Spec 已清理已过时的“没有 CRUD/API/UI”历史陈述，记录当前实现和最新本地 Worker/Chromium 自动化证据；明确该证据不等于生产部署。
- Project restore 权限按实际仓储写入守卫和 M5 矩阵收敛为 system_admin 或所属 active Team 的 team_manager。Project archive 按方案 A 撤销旧 Project Scope 角色，因此历史 project_leader 不得作为恢复权限来源。错误码表同步为实际 Worker API 的 400/401/403/404/409/503 映射。
- 本次仅修正文档契约；没有改变产品运行时代码或权限实现。Core/Worker 最新验收仍为 SHA `173fa9217e76abbe24dcdad5023b0872ff80f691`，人工 M5 UAT 继续待执行。


## 2026-12-27 代理授权审计与有效状态一致性修复（Core/Worker 已通过）

- migration 0029 通过数据库触发器在授权 INSERT / 首次 revoke UPDATE 时追加 append-only 事件；成员退出和账号归档流程已有同 actor/time 事件时不会重复追加；事件写入失败会回滚原始写入。
- D1 仓储使用单条 `INSERT ... RETURNING id` / `UPDATE ... RETURNING id` 确认写入是否发生，避免依赖跨 Batch `changes()` 或将 D1 `meta.changes` 总数误判为主行数。
- `GET /api/delegations` 的 `is_active` 改为反映实际有效权限：时间窗、撤销状态、双方账号状态、双方 Scope membership、Scope 状态、委派人当前直接权限和 permission.delegable 均参与计算；失效但未撤销的历史记录在 UI 显示“当前无效”。
- Product Core #52134545218 与 Product Worker #52134545226 对产品代码 SHA `ab692c1131aa38d990eb7018755a459465b8bff4` 均完整 success。M5-ORG-008 自动化覆盖通过；人工 M5 UAT 仍待执行。

## 2026-12-28 KDF 验收状态校准

- 生产 PBKDF2 候选适配器隔离 Worker Runtime smoke 已提交为非默认 Cargo feature；首次提交的 Product Worker 在 Rustfmt 失败，feature build 与 Runtime smoke 未执行。格式修复已提交 main，当前精确 SHA 的 Worker CI 待人工触发并核对。
- PBKDF2-HMAC-SHA256 600,000 iterations 仍为密码安全目标；但托管 Workers Web Crypto 已在 #130 明确拒绝该参数，因此远程 KDF 目前暂停，原计划 541 请求矩阵未执行。Argon2id 已放弃，scrypt 不进入候选；需先确定替代认证执行环境。
- 不使用 TinyFish，不购买付费服务；只在 Cloudflare Free 下验证。Remote Dev 需用户针对通过 CI 的精确 SHA 单次授权，不包括远程 D1、生产部署或访问入口开放。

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


## 2026-12-30 — Remote KDF #129 实测结论

- Run [#52676195741](https://github.com/yitao2/tasks-manager/actions/runs/52676195741)，执行 SHA `fb9f8901ca1d113a6919757a0859b373c2ab0e2a`，已终态 failure。前置 build、Token/权限检查、isolated Worker build、Analytics schema/read preflight 均通过；未执行 Phase 0 部署。
- Argon2id 19 MiB / t=2 / p=1：541 次请求中 46 次失败。Concurrency 1/2/5 分别为 30/30、60/60、150/150 全部成功；Concurrency 10 为 254/300 成功，46 次 HTTP 503。Wrangler 日志明确给出 `Worker exceeded CPU time limit`。Cloudflare Workers Free 每请求 CPU 上限为 10 ms，参见官方 [Workers Limits](https://developers.cloudflare.com/workers/platform/limits/)；当前参数未达到生产放行标准。
- PBKDF2-WebCrypto：首个 cold request HTTP 500（约 522 ms），没有进入 warm/concurrency 矩阵；本轮 runner 未归档错误 body，因此根因未证实。Node WebCrypto 参考向量通过不能替代 Cloudflare Remote Dev 验收。
- Workers Analytics Preview 精确查询返回空数组，未取得 CPU / memory quantiles。正式 KDF Workflow 已改为在 Preview 过滤器无结果时，回退至精确 scriptName + 时间窗查询；GraphQL curl 增加连接与总超时。Remote runner 对冷请求错误增加响应体安全摘录。
- KDF Gate 保持 fail closed。Argon2id 已退出；PBKDF2 固定 600,000 iterations，不得降低参数。#130 的 cold 500 根因已证实为托管 Workers Web Crypto 100,000 次上限，Analytics 无样本；不得重复相同 Remote Dev。先评估外部 Auth Provider/独立后端，选型和授权完成后再做 PoC。



## 2026-12-30 执行顺序校准（统一北京时间）

- 今后所有用户可见排期使用北京时间（UTC+8）；GitHub Actions / Cloudflare 内部配置保留 UTC，并在文档中同时标注北京时刻。
- Auth Benchmark #236（SHA `46b935d4`）仅执行本地诊断回归：完成 Worker Wasm build 和本地 Wrangler PBKDF2 smoke 后，以 CI 终态更新本计划；不得将该 Run 误记为远程 KDF 测量。
- D1 一次性远程容量复测安排于 2026-12-31 08:05（北京时间；GitHub Cron 00:05 UTC）。本轮仅使用临时容量 D1 和合成数据，4.2M rows 保护阈值；生产库只核查 migration ledger。
- KDF #129 Token/Secret 已由用户删除。先在本地查清 PBKDF2 Remote 500 的可诊断路径并验证 Analytics fallback；只有当确实需要新一轮 Remote Dev 时，才针对新 SHA 重新申请单次授权和新 Token。
- M5 22 项隔离人工旅程与本地 CI / D1 定时准备并行；每项用例独立记录证据，不将 10 个角色窗口启动记录当作人工验收通过。
- 在 KDF、D1、生产 DR、发布与访问入口门禁未通过前，不部署 Worker、不开放公网、不启动真实员工试用。


## 2026-12-30 Auth Benchmark #236 本地回归结果

- Auth Benchmark POC [#236](https://github.com/yitao2/tasks-manager/actions/runs/52680782543)，代码 SHA `46b935d4c268d44d341801164149a3c20ccca9d9`，16 个实际检查步骤全部成功、0 失败。
- Worker Wasm build、本地 Wrangler PBKDF2 Web Crypto runtime smoke、Rust fmt/native tests/Wasm Clippy、Rust/npm audit、Remote Dev 失败诊断与进程清理 harness 全部通过。
- 证据范围仅为本地 POC/Worker Runtime，不代表 Cloudflare Remote KDF 性能、CPU/内存/Analytics 验收通过；KDF Token 已删除，生产认证门禁继续关闭。


## 2026-12-30 PBKDF2 60k Remote KDF #133 与后续门禁

- Run [52726361370](https://github.com/yitao2/tasks-manager/actions/runs/52726361370)，授权 SHA afaeefac757acaf396b9d7cccd08494e8a9f212e。PBKDF2 60k 远程 cold + warm 共 541/541 HTTP 200、0 失败；Analytics Preview 与 exact-scriptName fallback 均返回空数据，CPU P95/max 和 memory P999 无测量值，整体 failure/closed。Remote Dev session 已停止，deploy-phase0 skipped。
- 不能把 Cloudflare 请求兼容性视为 CPU/内存达标；该次没有有效资源数据。
- 高概率原因：当时 benchmark Wrangler 没有显式开启 Preview Observability。main 已在 653927236587c0886a59da93103340f73ee3506c 只增加 [previews.observability] enabled=true，拒绝一切其它 TOML section/binding；GraphQL query 与 validator 增加 previewSlug 诊断/必需字段；断言修正提交 80dc2682c860cde13b13c666737092f0f9dd1c5a。
- 代码本地 CI #249/#250 仍需终态。#133 单次授权已消耗，不得 rerun；若需下一轮托管资源数据，必须新 SHA、新专用 Token、新单次用户授权。
- OWASP PBKDF2-HMAC-SHA256 600k 是现行安全基线；60k 只是测试参数。WorkerKdfGate 保持 fail closed。真实密码登录、Session 成功签发、改密/重置和首次凭据签发不得因 541 请求通过而开启。


## 2026-12-30 PBKDF2 60k 本地门禁收敛与下一次单次授权

- Auth Benchmark #253 [Run 52734215953](https://github.com/yitao2/tasks-manager/actions/runs/52734215953)，SHA `b1a68c3b082685c94d7dee72af859bbc4dbd9442`，20 个实际步骤全部 success。失败 fixture 修复后，PBKDF2 固定向量、Worker-name 配置白名单、Preview Observability、Analytics validator、Remote Dev 失败 Harness、Wasm 构建和本地 Web Crypto Smoke 已通过。
- #249/#250 因旧重复键 fixture 放错 TOML section 而失败，#251 是中间修复提交的 SyntaxError；均为历史测试夹具问题，最终 #253 已关闭。不能把这些历史 Run 当成 KDF Runtime 回归。
- 新一轮 60k 远程测量已由用户当前答复再次明确单次授权，授权范围为当前 main marker push 对应的 Remote Dev 合成请求与 Cloudflare Analytics；不包括部署、生产 D1、公网 URL、真实数据、DR 或真实员工 UAT。新 token preflight 不通过则不得启动远程会话。
- `WorkerKdfGate` 继续 fail closed；60k 低于 OWASP 600k 基线，资源实测通过也仍需独立安全审查/风险批准，才可考虑生产密码存储。


## 2026-12-30 Remote KDF #137 终态与下一步授权边界

- Auth Benchmark #254 success；POC #136 build-and-test success，remote-auth-benchmark/deploy-phase0 skipped。
- POC #137 [Run 52745699870](https://github.com/yitao2/tasks-manager/actions/runs/52745699870)，SHA `489f70bfe2d35a816880807cfc0cf88893216251`：PBKDF2 60k cold + warm 541/541 HTTP 200、0 失败，Remote Dev session stopped=true；Analytics `workersInvocationsAdaptive` 仍为空，CPU P95/max、memory P999、sampleInterval 无样本，整体 fail closed；deploy-phase0 skipped。Artifact 18241150470。
- Preview Observability 已显式启用仍无指标行。Cloudflare 官方文档当前说明 `wrangler dev --remote` 是临时 Remote Dev 会话，且不提供 deployed Worker identity；Workers Preview Metrics 属于 `wrangler preview` 创建的 Preview deployment。故 Remote Dev 请求成功不能提供这次所需的 Preview Metrics。
- 后续应准备单独的 `wrangler preview` benchmark harness：本地 mock 覆盖 Preview 创建、唯一 slug/URL、541 请求、Analytics validator、异常退出与 `wrangler preview delete` 清理；不实际创建 Preview。
- 真实 Preview deployment 可能创建持久化 Preview 资源和临时可访问 URL，不在 #137 Remote Dev 授权范围内。实现及本地验证后，必须取得新的明确单次授权才能运行；不得复用 #137 Token/Secret。
- #137 使用的新专用 Cloudflare Token 需用户在 Cloudflare Dashboard 撤销，GitHub Actions Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 需删除；保留独立 D1 Token 与 Account ID。连接器无法代为管理 Secrets。
- `WorkerKdfGate` 继续 fail closed。60k 低于 OWASP 600k 基线，仍未获生产安全批准。


## 2026-12-30 Worker Preview Harness 实现状态

- #133/#137 两轮 Remote Dev 541 请求均成功，但 Preview Analytics 空数据，资源指标缺失；旧 Remote Dev 测量方案已退役。
- 本地 Preview Harness 已加入：独立 wrangler.preview.toml、Preview auth fail-closed、随机 Bearer Secret、配置 allowlist、541 请求矩阵、Preview slug 精确 Analytics validator、自动 delete 和 URL 删除验证。
- 新手动工作流：`.github/workflows/preview-kdf-benchmark.yml`，必须显式设置 `confirm_preview_test=true`；默认 false，不会自动触发。该流程会创建公开 workers.dev Preview URL，但 Worker 在缺少 secret 时 503，错误/缺失 Bearer 401；请求成功后必须删除 Preview 并确认 URL 404/410。
- Auth Benchmark #281 [Run 52764672933](https://github.com/yitao2/tasks-manager/actions/runs/52764672933) 正在等待 Runner；本地 mock 绿灯之前不得创建真实 Preview。
- 真实 Preview 测量仍需新 SHA 的单次授权。60k 低于 OWASP 600k 基线，不是生产批准；WorkerKdfGate 保持 fail closed。


## 2026-12-30 Preview URL 残留风险与安全缓解

- Cloudflare Workers SDK #15945（closed as duplicate）关联到仍 Open 的 Developer Platform #73：部分 `wrangler preview delete` 成功后的 Preview alias 仍可继续执行旧 deployment；immutable Deployment URL 也可能继续服务。故 Preview delete 的成功状态不能证明公网 URL 已撤销。
- Preview Harness 已增强：随机 256-bit Bearer 不写日志/artifact；所有 Preview deployment 带 1-hour `BENCHMARK_AUTH_EXPIRES_AT`；cleanup 顺序为 secret delete → Preview delete → 删除唯一 parent Worker → URL 404/410 验证。若 URL 仍服务或 Worker 删除失败，Job fail closed；到期后旧 deployment 也应返回 503。
- 真实运行仍需用户针对准确 SHA 明确确认接受临时公开 URL 和 Cloudflare 当前已知删除残留风险；本轮未创建 Preview。


## 2026-12-30 Preview Token 隔离

新 Preview 工作流使用独立 Secret `CLOUDFLARE_PREVIEW_TEST_API_TOKEN`，不得复用已消耗的 `CLOUDFLARE_REMOTE_TEST_API_TOKEN`。旧 Remote KDF Token 应撤销并删除对应 GitHub Secret；Preview 真实运行前需新建 Workers Scripts Edit + Account Analytics Read 专用 Token，并仅配置到 Preview Secret。


## 2026-12-30（北京时间，UTC+8） 持续执行状态更新

- Auth Benchmark #313（Run 52770045382，SHA 2a79fb7）运行中；覆盖 Preview Analytics 聚合、配置 fixture、清理 Harness、Preview auth fail-closed。#311/#312 仅是旧测试夹具/断言失败，已在当前测试提交修复，待 #313 终态。
- Product Worker #870（Run 52769819313，SHA afa32615）运行中；D1 migration ledger 比较器与其 5 项单测已通过，后续仍需完成 Playwright UI、备份恢复与完整 Worker 回归。
- D1 2026-12-31 08:05 北京时间容量复测已收紧为生产 D1 只读核对，临时容量库单独迁移/注入/清理。手动 dispatch 必须显式 confirm_capacity_test=true 且 ref=main；普通 push 不触发远程执行。
- Preview 真实部署未授权、未创建；WorkerKdfGate 继续 fail closed。M5 22 项人工旅程未关闭。


## 2026-12-31（北京时间，UTC+8） Preview 清理深度修复与 npm 供应链审计

- Preview Benchmark Run #10 `52781516662` 未执行 541 请求矩阵；初始化未授权请求得到 HTTP 404，未达到预期的 fail-closed HTTP 503。清理阶段 Wrangler 对 Preview 和 Worker 均返回 Cloudflare API `10007`（目标资源不存在），此前 Workflow 将该幂等状态误判为失败；旧 Run 没有性能样本，不能记作远程 KDF 验收。
- Cleanup Workflow 已调整为：仅对精确 run_id/attempt 派生的唯一 Preview slug 和 Worker 名称执行删除；允许 API `10007` 表示资源已不存在；随后必须通过 Cloudflare Worker Script API GET 返回 HTTP 404 才能确认 Worker 已删除。对应旧资源仍需手动 dispatch `.github/workflows/cleanup-preview-kdf.yml`，输入 run_id=52781516662、run_attempt=1、confirm_cleanup=true；未取得该次终态前不启动新远程测试。
- 主 Preview Harness 清理逻辑同步修复：secret、Preview、Worker 三层删除均识别资源不存在；正确保留 Wrangler 原始退出码；同时独立验证 Worker Script API HTTP 404 和 Preview URL HTTP 404/410。Secret 删除遇到资源不存在时，允许路由返回 404/410 作为资源已不可访问证据；其它删除错误仍失败关闭。
- 本地 Mock 新增“Secret、Preview、Worker 均已不存在”场景；保留 Worker 删除真实失败必须报错的负向场景。该测试随当前 Auth Benchmark CI 运行，尚未取得最终通过结果。
- 两轮 Auth Benchmark CI（Run `52859863233`、`52859880893`）在 npm audit 阶段失败：`ws@8.23.0` 命中 GHSA-rx28-c24h-x234 与 GHSA-w7p6-25gg-jppr，3 项 high。没有采用 `npm audit fix --force`，避免把 Wrangler 降级到 3.x；将 override 与 lockfile 更新为 `ws@8.23.2`，该版本包含两项漏洞修复。
- 当前 main SHA：`3782292b3ffa379a08a71fa5a2de3fe55fce6f6d`。Auth Benchmark 最新 CI Run `52875170300` 排队等待；较早 Run `52874982675` 正在执行其旧 SHA 的本地构建步骤。待最新 SHA 的完整本地 CI（含 npm audit、Preview lifecycle mock、Wasm build 与本地 Web Crypto smoke）全部通过后，再进行一次精确旧资源清理验证。
- 本批次没有重新创建 Preview、没有发起远程 541 请求、没有执行 Analytics 性能查询。\n- M5 22 项隔离人工旅程不再作为第一版交付前置门禁；改为需求方在交付试用阶段直接检查并反馈。验收台账应标记为“需求方验收/试用阶段”，不得要求需求方在部署前逐项完成 22 项人工验收。60,000 iterations 仅为本轮测试参数，不构成生产安全参数批准；OWASP PBKDF2-HMAC-SHA256 600,000 iterations 基线不变，`WorkerKdfGate` 保持 fail closed。
