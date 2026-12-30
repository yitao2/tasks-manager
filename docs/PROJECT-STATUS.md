# TeamWork 项目当前状态（唯一快速入口）

> 最后更新：2026-12-30（Asia/Tokyo）。后续每次续做先读本文件和下方列出的最新 Actions，不再从头扫描长计划。发生新的提交、Run 终态或验收结果时，必须同步更新本文件与对应专项台账。

## 当前主线

- Repository：`yitao2/tasks-manager`
- Branch：`main`
- 记录时 HEAD：`5a247b5aac7e0aae9277145b933e577e55463945`
- 当前目标：尽快完成 V1 生产门禁，部署给需求方小范围试用；不在第一版阶段继续扩大 UI/功能范围。

## A/B/C/D 进度

| 工作线 | 当前判断 | 已有证据 | 未完成事项 |
|---|---|---|---|
| A — 认证与账号 | 非 KDF 自动化主干已通过 | Product Core #653（16/16）与 Product Worker #861（56 个实际步骤通过、0 失败）；Session Cookie、限流、账号状态、改密/归档事务和 KDF fail-closed 有隔离证据 | 真实 KDF 性能/算法批准；真实登录、Session 成功签发、管理员首账号/初始凭据、改密/重置成功路径 |
| B — 组织与 RBAC | 自动化实现/验收主干已通过 | Worker #861 覆盖逐级账号、Team/Project 生命周期、Scope 角色、代理、禁用/归档与原子回滚 | M5 角色人工正向/负向旅程；不重开已冻结的 BLK-035/037 决策 |
| C — 统计与数据 | 本地/隔离验收通过；远程 D1 正在收口 | 本地统计 SQL、JSON/CSV、上海日期、EXPLAIN、20/50/100 混合负载已通过 | 当前远程 D1 容量报告、Free 额度评估；获批匿名样本的双人独立复算 |
| D — M5 人工验收 | 环境已启动过；22 项人工旅程未关闭 | WSL2/WSLg、Playwright/Chromium、Wrangler 环境已准备；10 个隔离角色窗口曾成功启动并做过初步页面查看 | 22 项逐项实际操作、截图/脱敏日志、结果和复核记录；OPS-002 桌面事故演练 |

**口径：** CI、自动化浏览器 smoke、一次性浏览器窗口启动，均不能替代 22 项人工 UAT 逐项留证。

## 当前运行中的远程/专项工作

| 工作 | 最新 Run | 当前状态 | 已通过步骤 / 失败情况 | 下一动作 |
|---|---|---|---|---|
| 远程 D1 Schema + 容量 | [Run #6](https://github.com/yitao2/tasks-manager/actions/runs/52674947238)，SHA `5bf50c09` | 已结束：Schema 成功，容量 Job 因读取预算超限失败 | 生产 `teamwork-production` 的 29 项 Migration 成功；20/50 用户采样完成；累计 `rows_read=5,147,660`，超过 5M Free 日额度；100 用户档未执行；临时容量库已清理 | 等待 2026-12-31 00:00 UTC（东京 09:00）配额重置后，使用 800-task / 每虚拟用户每档一条 SQL / 4.2M 保护阈值的新 harness 复测 |
| KDF 本地 harness 回归 | [Auth Benchmark #234](https://github.com/yitao2/tasks-manager/actions/runs/52674549704)，SHA `3d986113` | 已通过 | Rust fmt/native tests、Wasm Clippy/build、PBKDF2 固定向量、Rust/npm audit、Remote Dev 失败诊断 harness 和本地 Worker Web Crypto smoke 全部通过 | 复用该证据；不重复运行，除非 KDF harness 代码再次变化 |
| 真实 Remote KDF | [TeamWork POC #129](https://github.com/yitao2/tasks-manager/actions/runs/52676195741)，授权 SHA `fb9f8901` | <badge>失败：Free CPU 限制 + PBKDF2 500 + Analytics 无指标</badge> | Argon2id 541 次请求失败 46 次，全部在 concurrency=10（254/300 成功）；Wrangler 明确报告 Worker exceeded CPU time limit。PBKDF2 cold 请求 HTTP 500，未进入 warm waves。Preview Analytics 精确查询无数据。未部署 Worker | 已修复下一轮 Analytics 无 Preview 回退、请求超时和冷请求错误摘录；重新测量前必须重新完成 KDF 参数/代码诊断和一次性授权 |
| 产品主干自动化基线 | [Product Core #654](https://github.com/yitao2/tasks-manager/actions/runs/52676502311) / [Product Worker #863](https://github.com/yitao2/tasks-manager/actions/runs/52677470912) | 已通过 | Core 16/16；Worker 56 个实际步骤成功、0 失败，修复后本地 D1 restore、SSR/Chromium、PBKDF2 runtime、RBAC/归档、fresh migrations/ledger 均通过 | 仅运行变更影响面测试；不重复全量 CI |

## 远程 D1 当前事实

- Cloudflare D1 专用 Secret：`CLOUDFLARE_D1_API_TOKEN`；Account ID 复用既有 `CLOUDFLARE_ACCOUNT_ID`。不在文档记录 Token 值。
- `teamwork-production` 预检发现原先只有 Cloudflare 内部表 `_cf_KV`，没有用户业务表；当前 #52674947238 已成功应用产品正式 29 项 migrations。
- 容量数据库按 Run ID + Attempt 唯一命名，只写合成数据；本轮写入按列数动态分块，单条 SQL 绑定参数不超过 D1 100 参数限制。
- 当前容量测试是 D1 REST SQL query-plane 基准，不等同 Worker HTTP 端到端延迟；最终必须与 Workers CPU/内存和 API 端到端指标结合分析。
- 远程容量验证完成后只清理本轮创建的临时容量库；生产库不注入合成业务数据。

## 生产部署剩余门禁

1. **KDF 与认证：** Workers Free 环境实测 CPU/内存/并发/P95/错误率/Analytics；算法和参数安全评审批准；生产适配器接入；真实密码登录、Session、初始凭据、改密和重置成功路径验收。当前 `WorkerKdfGate` 必须保持 fail closed。
2. **D1：** 远程容量和 Free 额度分析；生产 Schema ledger/数据完整性核对；生产导出与恢复路径验证。
3. **DR：** D1 Time Travel、独立 Age 加密备份介质、远程恢复演练和 RPO/RTO 证据。当前只完成本地 Age/Wrangler 恢复，未完成生产灾备。
4. **部署/入口：** 指定准确 SHA、Worker 环境绑定/Secrets、部署和回滚检查、HTTPS 外网入口与访问安全验证。当前正式产品 Worker 尚未部署，公网入口未开放。
5. **试用：** 真实员工试用必须等待认证、数据、灾备、部署和入口门禁通过；真实匿名统计样本需业务负责人授权并由第二人复算。

## 本轮授权边界

用户已明确授权本轮 Cloudflare Remote KDF 合成测量和 D1 远程操作；KDF 与 D1 使用独立最小权限 Token。该授权不代表正式 Worker 部署、公网开放、真实员工数据写入、生产灾备或真实员工 UAT 已获授权。

## 接下来按此顺序并行推进

1. 收完当前 #52674947238：D1 容量报告、数据正确性、Free 额度和临时库清理。
2. 收完当前 #52674549704：KDF 本地 benchmark harness 回归。
3. 其后启动新 SHA 的 Remote KDF 实测；按完整矩阵拿到两个候选算法和 Cloudflare Analytics 证据。
4. 与远程工作并行，需求方/操作者按 `docs/M5-ISOLATED-UAT-MATRIX.md` 执行 22 项本地隔离旅程；逐项登记，不虚报通过。
5. KDF/D1 结果明确后，收口生产 DR、Worker 部署与公网入口，再部署给需求方试用。

## 后续状态维护规则

- 只把本文件视为“现在做到哪里”的快速事实入口；完整需求/WBS 以 `PRODUCT-DEVELOPMENT-PLAN.md` 为准，授权/技术阻塞以 `EXECUTION-BLOCKERS.md` 为准，具体测试矩阵以各专项文档为准。
- 每完成一项、每次 Run 进入终态、每次发现失败或用户完成本地人工验收，都更新本文件及对应专项文档，并记录准确 SHA、Run URL、结论和下一动作。
- 后续会话先读取本文件，再只读取它指向的当前 Run/专项段落。除非有代码/计划冲突、状态缺失或新失败，不全量扫描历史长文档。

## 2026-12-30 远程门禁最新结果

- D1 Run [#52674947238](https://github.com/yitao2/tasks-manager/actions/runs/52674947238) 已完成：生产库 `teamwork-production` 29 项 Migration 成功，Schema 已在 Cloudflare 远程 D1 建立；容量库测试报告 Artifact `18208298722`。20/50 并发样本已取得，100 并发未执行；本轮累计读取 5,147,660 rows，超过 Workers Free 日限额。临时容量数据库已删除，生产库数据保留。下一轮不早于 2026-12-31 00:00 UTC。
- 远程 D1 新 harness 改为 800 tasks、每虚拟用户每档只执行一条查询，三类 SQL 均衡分配，每档启动前预留读取预算，保护阈值 4.2M rows。普通 push 不再触发 D1 远程工作流。
- Auth Benchmark #234 [Run 52674549704](https://github.com/yitao2/tasks-manager/actions/runs/52674549704) 已全绿；新远程 KDF 已按本轮授权通过单次专用 marker push 触发。触发 commit 的 SHA 和实际 Run ID 在触发后追加。
- Cloudflare Workers Free D1 官方当前额度：5M rows read/day、100k rows written/day；每日 00:00 UTC 重置。官方说明超额后 D1 查询会被拒绝，直到重置；已存储数据不受影响。

## 2026-12-30 生产 D1 binding 与 C 线优化

- 正式生产库 `teamwork-production` UUID `73222b38-7445-4f24-bff1-be63128ec719` 的 29 项 migrations 已通过；`crates/task-worker/wrangler.jsonc` 已将 DB binding 从本地占位 ID 对齐到该生产库。仅准备部署配置，不代表 Worker 已部署；`workers_dev=false` / `preview_urls=false` 仍关闭。
- 首轮 D1 统计查询每次 rows_read：personal metrics 38,586，team metrics 34,593（1,000 合成任务）。已对重复引用的统计 CTE 加 `AS MATERIALIZED`；下一轮 Core/Worker CI 验证结果一致性，本地容量结果与下一 UTC 窗口远程 D1 复测共同判断是否保留优化。

## 2026-12-30 统计 SQL 物化优化实测（Product Core #52676502311）

- 当前优化代码 SHA：`f72272cb74228b79ffcb335da5fc382245231fc6`；Product Core Run [#52676502311](https://github.com/yitao2/tasks-manager/actions/runs/52676502311) 终态 success。Analytics Artifact `18209873399`。
- 相对上一份 Core baseline Artifact `18107268004`（优化前），新 Artifact `18209873399` 的统计 P95：
  - Small：personal -45.6%，Team -46.9%，Project -43.7%。
  - Target：personal -51.1%，Team -52.4%，Project -52.8%。
  - Stress：personal -58.1%，Team -61.2%，Project -64.4%。
  - History：personal -60.5%，Team -66.0%，Project -66.9%。
- 新 EXPLAIN 显示 personal/Team/Project metrics 的 `visible_tasks`、`period_events`、`latest_block_events`、`current_blocked` 进入 MATERIALIZE 路径；查询输出与 Core 容量/Workspace 检查通过。
- 该结果是本地合成 SQLite，不能替代 Cloudflare D1 `rows_read`/Worker CPU 证据。下一次远程 D1 复测需在 2026-12-31 00:00 UTC 额度重置后完成，使用已修复的一请求/虚拟用户预算模型。

## 2026-12-30 最新同 SHA 产品回归

- Product Core [#52676502311](https://github.com/yitao2/tasks-manager/actions/runs/52676502311)，SHA `f72272cb`：终态 success；Rust fmt、workspace tests、Clippy、SQL transaction tests 和 analytics benchmark 均通过，上传 Artifact `18209873399`。
- Product Worker [#52676502386](https://github.com/yitao2/tasks-manager/actions/runs/52676502386)，SHA `f72272cb`：仍在执行；Worker Wasm/feature builds、Clippy、原生单测通过，当前在真实 Age + Wrangler local D1 backup/restore 往返步骤。
- Remote KDF TeamWork POC #129 [Run 52676195741](https://github.com/yitao2/tasks-manager/actions/runs/52676195741)，SHA `fb9f8901`：build-and-test 仍在执行，尚未进入 remote-auth-benchmark Job。
- 正式 Worker Wrangler binding 已指向 `teamwork-production` 的 UUID `73222b38-7445-4f24-bff1-be63128ec719`；`workers_dev=false`、`preview_urls=false` 保持不变，未部署。

## 2026-12-30 Worker CI 恢复测试兼容性修复

- Product Worker [#52676502386](https://github.com/yitao2/tasks-manager/actions/runs/52676502386)，SHA `f72272cb`：正式 Wasm/隔离 feature build、Clippy、native tests 和真实 Age 主备份恢复已通过；在第二条 local restore fixture 失败。
- 根因：`test-restore-d1-wrangler-local.sh` 将 `teamwork-local` 写死，但正式 `wrangler.jsonc` 的 DB binding 现为 `teamwork-production`。不是生产 D1 故障，也没有远程写入。
- 已改为从 `wrangler.jsonc` 动态读取 DB binding 名称，用在本地 manifest / restore / query；Wrangler D1 命令仍全部带 `--local`。触发 Worker-only 回归；不重复 Core，也不执行远程 D1。

## 2026-12-30 部署 Secret 预检

- 当前已源码确认的正式 Worker Secret：`AUTH_RATE_LIMIT_HMAC_KEY`，用于登录限流身份的 HMAC-SHA256 摘要。生产代码要求 UTF-8 bytes 长度至少 32；缺失或过短会返回不可用并 fail closed。
- 正式部署准备阶段需为生产 Worker 单独生成至少 32 字节随机值，并通过 `wrangler secret put AUTH_RATE_LIMIT_HMAC_KEY`（在受控终端交互输入或安全 stdin）配置。不得把值写入 Git、日志、聊天，也不得复用 Cloudflare 管理 API Token。
- 当前不创建/修改该生产 Secret；生产 Worker 尚未部署，需等准确 SHA 的部署授权与发布门禁。其他认证成功路径仍受 WorkerKdfGate 阻断。

## 2026-12-30 Product Worker #863 终态

- Product Worker [#52677470912](https://github.com/yitao2/tasks-manager/actions/runs/52677470912)，SHA `6d0cba1e03024243e8e2857fae146a451cc41e08`：终态 success，56 个实际步骤成功、0 失败。包括正式 Worker Wasm/Clippy/native tests、KDF diagnostics/helper、真实 Age + Wrangler local D1 备份恢复、修复后的 `test-restore-d1-wrangler-local.sh`、Topcoat SSR/assets、PBKDF2 candidate runtime、Team/Project 归档回滚、改密审计、上海日期/Scope analytics、fresh D1 migrations 和 ledger。
- 修复的恢复用例现在从 `wrangler.jsonc` 动态读取 `DB` binding 的 `database_name`；restore/import/query 全部使用 `--local`。因此生产 binding 指向 `teamwork-production` 不再让本地恢复夹具引用过期的 `teamwork-local` 名称。
- 生产 Worker 仍未部署；`workers_dev=false` 和 `preview_urls=false` 仍保持关闭。

- KDF TeamWork POC [#129 / Run 52676195741](https://github.com/yitao2/tasks-manager/actions/runs/52676195741)，授权 SHA `fb9f8901ca1d113a6919757a0859b373c2ab0e2a`：前置 build-and-test 23 个实际步骤全部 success；remote-auth-benchmark 的 Secret/授权/隔离配置检查、Analytics Run 过滤及 Linux/Rust prerequisites、worker-build 安装均通过；当前在 Build isolated benchmark Worker。实际 Remote Dev 请求矩阵和 Workers Analytics 尚未启动。deploy-phase0 明确 skipped。


## 2026-12-30 续做状态复核（main `5a247b5a`）

- Product Worker #863（Run `52677470912`，SHA `6d0cba1e03024243e8e2857fae146a451cc41e08`）已终态 success：56 个实际步骤成功、0 失败。上一轮 #862 的本地 D1 restore fixture 名称硬编码缺陷已关闭。
- Remote KDF #129（Run `52676195741`，授权 SHA `fb9f8901ca1d113a6919757a0859b373c2ab0e2a`）：前置 build-and-test success；Remote Dev Worker build 和 Analytics preflight success；实际 Remote Dev benchmark 步骤已结束为 failure。当前 Analytics 查询步骤仍在执行，最终 Artifact/脱敏日志尚未可取。没有触发 `deploy-phase0`，没有正式 Worker 部署。
- 远程 D1 #6（Run `52674947238`）：生产库 29 项 Migration 成功；容量测试因实际 rows_read 达到 `5,147,660` 超过 Free 额度而失败，100 用户档未执行；临时容量库已清理。修复后 harness 的下一运行不得早于 `2026-12-31 00:00 UTC`（东京时间 09:00）。
- 本地 Core #654 / Worker #863 已覆盖当前产品运行时代码；main 后续差异主要为状态文档，不重复全量产品测试。
- M5 10 角色窗口只完成启动和页面初看，22 项人工旅程仍未逐项留证；真实员工试用建议与第一版部署后的需求方试用区分记录。
- 正式 D1 schema 已建立但 Worker 未部署；`workers_dev=false`、`preview_urls=false` 继续保持。生产登录 Secret `AUTH_RATE_LIMIT_HMAC_KEY` 仍待正式部署窗口生成/配置。

## D1 容量复测已安排

- 当前 D1 日读取额度已超 5M，2026-12-30 00:00 UTC 前停止远程查询。
- 已配置日期限定 GitHub Actions schedule：2026-12-31 00:05 UTC（东京时间 09:05）启动本轮已授权的容量复测；只在 2026-12-31 事件放行。工作流第一步仍检查 quota reset 已发生，D1 harness 保护阈值 4.2M rows。
- 此 commit 本身不会触发远程 D1；常规 push 也不会触发。容量库仍为一次性隔离合成数据，生产库仅核查 Migration Ledger。


## 2026-12-30 KDF #129 终态诊断与后续处理

- [Run #52676195741](https://github.com/yitao2/tasks-manager/actions/runs/52676195741) 已终态 failure。Token、权限、isolated Worker build、Analytics schema/read preflight 均通过，问题发生在真实 Remote Dev 请求。
- Argon2id：19 MiB / t=2 / p=1，共 541 次请求；concurrency=1 为 30/30 成功，2 为 60/60 成功，5 为 150/150 成功，10 为 254/300 成功（46 次 HTTP 503）。Wrangler 日志明确记录 `Worker exceeded CPU time limit`。此参数不能直接放行到 Workers Free 生产环境。
- PBKDF2-WebCrypto：cold request HTTP 500（约 522 ms），没有进入并发矩阵。该次 runner 没有归档 response body，根因未证实。独立 Node WebCrypto 参考向量正确，不等于 Remote Worker 路径通过。
- Analytics：`isPreview=1` 精确查询连续未找到本次 Worker 行，因此没有 CPU P95 / memory P999 证据。后续同一 KDF Workflow 已增加精确 `scriptName` + 时间窗的无 Preview 过滤回退，并给 GraphQL curl 添加连接/总超时和有限重试。
- 后续 runner 将在 cold HTTP 非 200 时，把响应体前 240 个可打印字符写入合成报告。不会降低 KDF 参数或关闭 fail-closed。
- 单独创建的只读 Analytics reconciliation workflow 两次均未生成任何 Job（Run #52680317124 / #52680427593），未执行 Cloudflare API 请求；该实验 workflow、marker 和脚本已从 main 清除，后续复核统一纳入正式 KDF workflow。
- 本次 Run 已结束；完成临时 Preview 资源核查后，撤销本轮 KDF Token 并删除 GitHub Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN`。下一次真正 Remote Dev 需要新的、绑定新 SHA 的单次授权。
