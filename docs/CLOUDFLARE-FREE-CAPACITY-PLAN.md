
## 2027-01-01 00:15 UTC 单次 D1 容量复测安排

- D1 Free 日额度在 UTC 00:00 重置。GitHub Actions 仅在 2027-01-01 00:15 UTC（北京时间 08:15）的日期限定 schedule 放行，其他日期自动跳过。
- 2026-12-31 只读预检 [Run #52913949469](https://github.com/yitao2/tasks-manager/actions/runs/52913949469) 观测账户 899,437 reads / 40,904 writes，额度 gate 拒绝后续步骤，未创建容量库、未运行迁移、未写入 seed。
- 下一轮会先核对新 UTC 日账户级 rows_read / rows_written。API 失败、窗口不完整、结果达到 API 上限、已观测 reads 超过 250,000 或 writes 超过 5,000 时 fail closed。
- 预检通过后才允许 Run/Attempt 唯一临时库容量测量。合成数据为 800 tasks；20/50/100 虚拟用户每人每档一条混合 SQL。SQL rows_read 测试硬预算 2.5M，额外保留 500k 应对 Analytics 延迟/其他活动及 250k 应对 provision/migrations；writes 测试预算 40k 且预留 15k。生产库只读核对 migrations ledger，不写业务数据。

## 2026-12-30 统计 SQL 物化优化本地证据

- Product Core [#52676502311](https://github.com/yitao2/tasks-manager/actions/runs/52676502311) SHA `f72272cb` 通过，Artifact `18209873399`。与优化前 Artifact `18107268004` 对比：Small/Target/Stress/History 的 personal/Team/Project 指标 P95 分别改善 43.7%–66.9%；最大改善为 History Project 66.9%。
- 新 EXPLAIN 中重复引用的 `period_events`、`current_blocked` 明确 MATERIALIZE，减少重复计算；输出检查通过。
- 以上是本地 SQLite 合成数据，不代表远程 D1 rows_read 已降低。需在 D1 Free 配额重置后使用新的一查询/用户预算模型确认。

## 2026-12-30 远程统计 rows_read 观察与 SQL 优化候选

- 首轮 D1 远程容量 Artifact `18208298722`：1,000 tasks / 5,000 task_events 合成数据下，personal metrics 每次 `rows_read=38,586`，team metrics 每次 `rows_read=34,593`；50 并发时 D1 SQL duration P95 分别 23.787ms / 23.376ms。
- 查询源码中 `period_events` 被多个聚合子查询重复引用，`latest_block_events` / `current_blocked` 也被多个统计列复用。已尝试将这些重复使用 CTE 显式 `AS MATERIALIZED`（个人与 Team/Project Scope SQL），以减少重复扫描；变更待 Core/Worker SQL 输出一致性和本地容量基准验收。
- 本次远程读超 Workers Free 5M rows/day，下一次远程验证必须等北京时间 08:00 重置后用修正后的单请求/用户模型，限制到 4.2M rows。

## 2026-12-30 首轮 Cloudflare 远程 D1 实测结果

- Run [`52674947238`](https://github.com/yitao2/tasks-manager/actions/runs/52674947238)，SHA `5bf50c09`。正式库 `teamwork-production`（UUID `73222b38-7445-4f24-bff1-be63128ec719`）和临时容量库均成功应用正式 29 项 migrations；生产 migration ledger 已存在。临时容量库在压测失败后自动删除。
- Artifact `18208298722`：`rows_read=5,147,660`、`rows_written=49,870`。20/50 并发各完成 task_list、personal_metrics、team_metrics 三类查询；100 并发未执行。20 并发 SQL duration P50：1.555 / 19.468 / 22.385 ms；50 并发：1.463 / 17.988 / 19.500 ms。50 并发 REST 网络 P50：383 / 1,208 / 1,145 ms。REST 网络延迟不是 Worker HTTP E2E 指标。
- 首轮读取量超过 Workers Free D1 每日 5M rows 限额。本轮停止远程 D1 查询；Free 日限额在 00:00 UTC 重置，超限期间查询会被拒绝，但已保存数据不受影响。
- harness 已修正为每个虚拟用户每波只执行一条 SQL（3 类查询均衡分配），数据集缩至 800 个合成任务；每档并发启动前预留读取预算，整体保护阈值 4.2M rows。普通代码 push 不再自动启动远程 D1。
# Cloudflare Workers Free / D1 容量与性能验收\n> 当前远程 D1 执行状态见 [`PROJECT-STATUS.md`](PROJECT-STATUS.md)。当前 Run：[#52674947238](https://github.com/yitao2/tasks-manager/actions/runs/52674947238)，已通过生产/容量库 29 项 migrations，远程合成数据压测进行中。\n

> 校准日期：2026-12-26。以下限额以 Cloudflare 官方文档当前公布值为准；正式部署前再次核对。

## 1. 已核实的免费计划约束

| 项目 | Workers Free / D1 Free 限额 | 对系统的影响 |
|---|---:|---|
| D1 单数据库最大容量 | 500 MB | 全公司任务、事件、审计和通知共用一个库时必须控制保留策略 |
| D1 账户总存储 | 5 GB | 同账户所有 D1 数据库合计 |
| D1 每日读取行数 | 5,000,000 rows/day | 全表扫描会直接消耗免费读取额度 |
| D1 每日写入行数 | 100,000 rows/day | 任务事件、审计、通知及索引维护均需计入 |
| D1 数据库数量 | 10 | 不采用每用户一个数据库的设计 |
| D1 Time Travel | 7 天 | 不能代替长期异地备份 |
| Worker 单次调用 D1 查询数 | 默认 1,000 | 同一请求内应合并/批量执行，避免无意义往返 |
| 单条 D1 SQL 最大执行时间 | 30 秒 | 不允许用长查询掩盖索引/查询设计问题 |
| 单个 D1 数据库并发 | 单线程顺序处理 | 并发请求会排队；吞吐取决于 SQL 执行时间 |
| Workers Free 每日请求数 | 100,000 | 所有 Worker 请求共享 |
| Workers Logs Free | 0.5 GB/day ingestion，7 天保留 | 与其他 Observability 产品共享账户额度，需采样控制日志体积 |
| Workers Free 单次 CPU 时间 | 10 ms | 密码 KDF 必须先验证算法成本与部署环境预算 |

官方来源：
- D1 定价与行读取/写入计数：<https://developers.cloudflare.com/d1/platform/pricing/>
- D1 容量、查询数、单线程和 SQL 时间限制：<https://developers.cloudflare.com/d1/platform/limits/>
- Workers Free 请求数与 CPU 时间：<https://developers.cloudflare.com/workers/platform/pricing/>
- D1 超过 Free 每日读取/写入限额后请求会失败，额度在 UTC 午夜重置：<https://developers.cloudflare.com/changelog/post/2026-09-01-d1-free-tier-limit-enforcement/>

## 2. 架构约束

1. V1 采用一个公司级 D1 数据库，不按用户拆库；20–100 名内部用户的业务数据由 team/project Scope 隔离。
2. 每个查询必须在 SQL 层执行权限与 Scope 过滤，不能先读取全公司事件再在 Worker 内存中过滤。
3. 高频事件查询必须命中索引。当前时间范围统计使用 `idx_task_events_created_task_type`；任务时间线/最新阻塞状态使用 `idx_task_events_task_created_id`；最新进展原因使用 `idx_task_updates_task_created_id`。
4. 统计页面应避免每个卡片单独请求；一个统计 API 返回 summary、trend、blocked reason breakdown，CSV 复用同一查询结果。
5. 同一统计 API 内的 metrics、trend、blocked reasons、blocked events 应优先使用 D1 `batch()` 合并为一次 Worker→D1 调用；Free 每次 Worker invocation 默认最多 1,000 次 D1 query，而一个 batch 计为一次。
6. D1 是单线程执行模型。不能仅以 Worker 并发能力推断数据库吞吐；必须测量 SQL duration、rows_read、队列等待和端到端 p95。 Cloudflare 给出的粗略上限示例是 SQL 平均 1 ms 约 1,000 queries/s，100 ms 约 10 queries/s，实际还要扣除请求开销与排队。
7. 7 天 Time Travel 只用于短期误操作恢复；长期备份必须写入独立 R2/外部介质并验证恢复。

## 3. 必须采集的运行指标

每条 D1 查询至少记录/汇总：
- endpoint / query key；
- `meta.duration`；
- `meta.rows_read`；
- `meta.rows_written`；
- 成功/失败与 D1 overload / quota 错误分类。

每日聚合：
- rows_read / 5,000,000；
- rows_written / 100,000；
- Worker requests / 100,000；
- D1 数据库大小 / 500 MB；
- 统计 API p50/p95/p99；
- 同一数据库并发排队与 overload 次数。

达到 70% 时进入观察；达到 85% 时限制非必要报表刷新并清理可过期数据；达到 95% 时进入容量处置，不允许等到超过限额后才处理。此处阈值是本项目的运维预警策略，不是 Cloudflare 平台默认值。

## 4. 合成负载验收矩阵

至少使用以下数据规模做本地 D1/SQLite 与隔离 Cloudflare D1 双层测试：

| 数据集 | 任务数 | task_events | task_updates | 目标 |
|---|---:|---:|---:|---|
| 小型 | 2,000 | 50,000 | 20,000 | 基本功能与索引计划 |
| 目标规模 | 10,000 | 500,000 | 100,000 | 对应约 100 用户、每人约 100 个任务的保守数据量 |
| 压力规模 | 25,000 | 1,500,000 | 300,000 | 检查事件历史增长与统计查询退化 |

每种规模分别测试：
- 个人统计、Team 统计、Project 统计；
- 日/周/月趋势；
- 当前阻塞龄、阻塞原因；
- CSV 导出；
- 20 个并发报告请求；
- 任务创建、进度更新、阻塞/解除阻塞等写入事务。

记录每个 endpoint 的 p50/p95/p99、rows_read、rows_written、SQL duration、错误率。SQLite 本地结果只能用于发现 SQL/索引退化，不能替代隔离 Cloudflare D1 的实际测量。

## 5. 当前状态

- 2026-12-29 Core Run `52433770620`（SHA `39c61d4`）的 `analytics-capacity-baseline` Artifact `18107268004` 完成 small/target/stress/history × Team/Team-selective/Project 共 12 组对照：production 与 inline 结果全部一致；production 每条 Scope metrics query 的 active-task index scan 为 1 次，inline 为 8 次；SQLite P95 相对 inline 改善 9.1%–50.4%（每组 3 次样本）。
- Product Worker #861 [Run `52435187208`](https://github.com/yitao2/tasks-manager/actions/runs/52435187208)（SHA `c7933559`）Step 32 通过本地 Wrangler/D1 的 Personal/Team/Project analytics 浏览器 smoke、空 Scope 和 20/50/100-user mixed-load；日志记录 local D1 `scope.metrics` rows_read P95=131、`scope.trends`=204、`personal.metrics`=285，相关 query duration P95 为 0–1 ms（此为合成 local Wrangler D1 metadata）。Step 46 上海日期边界/Scope SQL 测试通过。
- 上述 SQLite 与 Wrangler local D1 数据仅关闭本地 SQL/Worker 兼容性验收；不代表 Cloudflare 远程 D1 的实际 rows_read、duration、CPU、队列或 Free 配额余量。远程 D1 容量测量仍需独立授权。
- SQL 索引和 EXPLAIN QUERY PLAN 回归已纳入 Core CI。
- Product Worker Run [#51875602489](https://github.com/yitao2/tasks-manager/actions/runs/51875602489)，代码 SHA `cf37a8df`：本地 Wrangler D1 100 用户 × 4 只读 API 共 400 并发请求，整体 3,468 ms；各 API P95 约 3,106–3,429 ms。该单轮旧基线仅作历史参考，不与不同 runner 的后续数据直接比较。
- Product Worker Run [#51879046862](https://github.com/yitao2/tasks-manager/actions/runs/51879046862)：20/50/100 用户三档，每档 3 轮，每用户同时请求 Session、个人统计、任务列表、未读通知 4 个只读 API；分别为 80/200/400 个并发请求。各档最慢接口 P95 上限约 427 ms / 1,102 ms / 2,389 ms，P99 上限约 429 ms / 1,106 ms / 2,391 ms。100 用户第三轮整体用时 2,397 ms。仅为本地 Wrangler D1/Worker 基线，不代表 Cloudflare 远程延迟、CPU 或 rows_read 额度。
- 当前风险统计、阻塞原因、阻塞龄 API/CSV/UI 已接线。
- 统计 API 已开始记录 D1 `meta.duration`、`meta.rows_read`、`meta.rows_written`，日志仅包含 query key 和聚合元数据，不记录用户 ID、Scope ID 或参数；覆盖个人/Team/Project metrics、trend、blocked reason、blocked events 查询。
- 个人/Team/Project 统计 API 已将 metrics、trend、blocked reasons、blocked events 四条只读语句合并为一次 `db.batch()`；按 D1 SDK 保证的 statement 顺序解析结果，并逐条记录 meta。该设计将每次统计 API 的 D1 invocation query 从 4 次降为 1 次，同时在同一批次读取，减少往返与单线程排队。Product Worker Run [#51875602489](https://github.com/yitao2/tasks-manager/actions/runs/51875602489) 全量成功，覆盖 Wasm build、Clippy、Rust 单测、D1 migrations、SSR/Chromium、CSV、备份恢复和相关 API smoke。
- 真实业务双区间事件配对断言与 20/50/100 用户并发基线已由 Product Worker Run [#51879046862](https://github.com/yitao2/tasks-manager/actions/runs/51879046862) 全量通过。
- 三档本地 SQLite 容量基线已由 Product Core Run [#51887409819](https://github.com/yitao2/tasks-manager/actions/runs/51887409819) 成功执行，JSON artifact 已上传；覆盖个人/Team/Project metrics、trends、blocked reasons、blocked events，每条 SQL 预热后重复 3 次并记录 P50/P95/P99/max 与 EXPLAIN。
- 首轮基线暴露历史事件/进展的窗口排名扫描：压力规模 metrics P95 约 1,078 ms、trends 201 ms、blocked reasons 286 ms、blocked events 571 ms。
- 已新增 migration 0025 生命周期事件部分索引、0026 阻塞事件时间范围与任务末态部分索引；metrics/trends/blocked-events 使用按事件类型过滤的索引，当前阻塞龄与阻塞原因采用每任务索引点查，避免对全部历史记录执行 ROW_NUMBER 排名。
- 优化后 Product Core Run [#51889032491](https://github.com/yitao2/tasks-manager/actions/runs/51889032491) success，包含完整 Core、SQL/EXPLAIN 回归和三档 benchmark。压力规模（25k tasks / 1.5m events / 300k updates，SQLite 约 259 MiB）各查询类型跨个人/Team/Project 的最慢 P95：metrics 239.1 ms、trends 91.05 ms、blocked reasons 5.67 ms、blocked events 353.48 ms。目标规模（10k/500k/100k）最慢 P95 分别约 63.35 / 34.24 / 1.88 / 108.18 ms。相对首轮压力规模，metrics 降约 78%、trends 降约 55%、blocked reasons 降约 98%、blocked events 降约 38%。
- 以上均为本地 SQLite/CI runner 的查询耗时，不等于 Cloudflare D1 rows_read、D1 duration、Worker CPU 或远程并发队列。压力数据库 259 MiB 也不能直接视为 D1 生产占用率；D1 schema、索引和实际数据编码会改变存储量。
- Product Worker Run [#51889128946](https://github.com/yitao2/tasks-manager/actions/runs/51889128946) 正在对 migration 0025/0026 和最终 SQL 执行正式 Wasm、D1、SSR/Chromium 与 API smoke，最终结论以该 Run 完成为准。
- Product Worker Run [#51889815957](https://github.com/yitao2/tasks-manager/actions/runs/51889815957) success：20/50/100 用户 × 5 只读 API × 3 轮（Session、个人统计、完整 30 天个人时间统计报表、任务列表、未读通知），每轮 100/250/500 请求。
- Product Worker Run [#51895002467](https://github.com/yitao2/tasks-manager/actions/runs/51895002467) success：20/50/100 用户 × 5 只读 API + 1 次 `POST /api/tasks/progress` × 3 轮，每轮 120/300/600 个并发请求；写入通过 expected_version 逐轮递增，覆盖任务写入与报表并发。各档最慢写接口 P95 上限约 503.0 ms / 1,503.5 ms / 3,229.3 ms；100 用户三轮整体耗时 3,191 / 3,272 / 3,153 ms。仅为本地 Wrangler D1/Worker 基线，不代表 Cloudflare 远程延迟、CPU 或 rows_read 额度。
- 阻塞事件 SQL 已在 D1 内配对、聚合，压力规模查询结果由约 345k 行降至 1 行；但 SQLite 本地聚合 SQL P95 约 1.02–1.11 秒，高于旧版约 353 ms。当前优化已降低 Worker 响应载荷/堆内存，不代表 SQL 执行耗时或 D1 rows_read 已下降；后续需优化临时排序，并评估 interval projection 降低读取量。
- 仍需在 BLK-005 单次授权下完成隔离远程 D1 rows_read/duration/p95/并发队列测量；未取得远程证据前不宣称 100 用户生产容量已通过，部署门禁保持关闭。


## 2026-12-26 最新容量校准：blocked interval projection

- 压力数据集：25,000 tasks、1,500,000 task_events、300,000 task_updates；SQLite 文件 283,004,928 bytes（约 270 MiB）。
- migration 0027 引入 `task_blocked_intervals` 投影表，由 `task_events` 触发器维护；查询按可见 task_id 使用 `idx_task_blocked_intervals_closed_overlap` 与 `idx_task_blocked_intervals_open_task`。
- 最新 Product Core #51898214242：Personal blocked-events P95 90.06 ms、Team 45.46 ms、Project 47.82 ms，均只返回单行聚合结果。
- 相较前一版直接对事件做窗口配对聚合的约 1.02–1.11 秒本地 P95，当前本地压力 P95 下降约 91%–96%；投影表/索引使压力数据库体积增加，当前测得约 270 MiB。
- 以上均为本地 SQLite/CI runner 数据。不能据此推断 Cloudflare D1 rows_read、duration、Worker CPU 或 Free 额度；BLK-005 远程隔离测量仍待单次授权。
- 下一项增加 365 天历史跨度 profile，验证 closed interval 索引对历史数据的窗口裁剪；随后在隔离 D1 环境采集 rows_read/duration/p95/队列。


## 2026-12-26 最新容量校准：365 天历史跨度

- 追加 `history` profile：10,000 tasks、500,000 task_events、100,000 task_updates，事件历史跨 365 天，查询窗口保持 30 天。
- Product Core #51898991293：blocked-events P95 — Personal 20.43 ms、Personal selective 8.06 ms、Team 6.85 ms、Team selective 3.74 ms、Project 7.26 ms；SQLite 文件 93,773,824 bytes（约 89.4 MiB）。
- 30 天 stress profile 仍为 25k tasks / 1.5m events / 300k updates，blocked-events P95 — Personal 90.06 ms、Team 45.46 ms、Project 47.82 ms；SQLite 文件 283,004,928 bytes（约 270 MiB）。
- 365 天数据表明 closed interval 的 `ended_at > window_start` overlap 索引能把窗口外历史排除在查询范围之外；open interval 仍按窗口起点裁剪。
- 以上为本地 SQLite/CI runner 数据，不代表 Cloudflare D1 rows_read、duration、Worker CPU 或 Free 配额。BLK-005 远程隔离测量仍待单次授权。


## 2026-12-26 Product Worker 混合负载复验

- Product Worker #51899349888 全量成功；20/50/100 用户 × 3 轮 × 6 路 API（Session、个人统计、个人时间统计、任务列表、通知未读数、任务进度写入），共 3,060 个请求全部成功。
- 100 用户档 progress-write P95 各轮约 4,411.3 / 4,576.8 / 4,210.1 ms；task-list P95 各轮约 4,257.1 / 4,085.2 / 3,735.9 ms。该值是本地 Wrangler D1/Worker 端到端耗时，包含 runner、Worker、D1 本地队列与请求调度，不能直接映射 Cloudflare 生产 API latency。
- migration 0027 已在 Worker 本地 D1 完整应用；Age/Wrangler 本地备份恢复、SSR/Chromium、认证 HTTP 和 API smoke 通过。
- 下一项保留现有 100 用户负载，拆分 request duration、D1 `meta.duration/rows_read/rows_written` 与 SQL 查询计划，优先调查 task_list 权限 EXISTS 查询和 progress-write 的事务/乐观锁路径。
- BLK-005 的远程 D1 隔离测量仍需单次授权；本地成功不等于 Cloudflare Free 生产容量验收。


## 2026-12-26 migration 0028 任务列表索引容量校准

- 新索引：`idx_tasks_active_updated_id(updated_at DESC, id DESC) WHERE archived_at IS NULL`，用于全局未归档任务倒序列表。
- Product Core #51901037487 success。EXPLAIN 断言确认新索引被选中，且无 `USE TEMP B-TREE FOR ORDER BY`。
- 2k/10k/25k 任务 profile 的 task-list.mine_only P95 从 2.28/10.72/26.92 ms 降至 0.09/0.09/0.10 ms；25k 任务 profile 文件增加约 0.52 MiB。
- 当前基准测试用户有较高任务可见率；稀疏用户（只拥有少量任务，匹配项位于倒序索引尾部）仍需单独 profile。不得将当前 0.10 ms 当作所有真实用户查询上界。
- Product Worker #51901037421 正在验收 migration 0028 和新增 D1 meta 日志；远程 D1 rows_read/duration/queue 仍受 BLK-005 单次授权约束。


## 2026-12-26 task-list dense/sparse 容量结果

- Product Core #51901782291 success，覆盖 migration 0028 与 task-list 执行计划。
- Dense-user（能较快命中 51 条可见任务）P95：2k/10k/25k/history = 0.09/0.10/0.09/0.09 ms。
- Sparse-user（仅 1 条可见任务，且排序时间位于最旧端）P95：2k/10k/25k/history = 0.46/2.75/9.79/2.83 ms，均返回 1 行。
- 两类查询都使用 `idx_tasks_active_updated_id`，不再执行临时排序；sparse-user 仍需扫描索引前部直到找到匹配项，25k 本地 P95 约 9.79 ms。
- 当前证据不支持继续堆叠 assignee/creator 索引；应先取得 Worker D1 meta 与远程 D1 rows_read/duration，再决定是否需要独立 mine-only 查询。


## 2026-12-26 用户级并发模型校准与 D1 元数据复验

- Product Worker Run [#51901782190](https://github.com/yitao2/tasks-manager/actions/runs/51901782190) 在 100 用户第 3 轮出现 task-list 与 progress-write 200/600 请求失败，响应均为 Miniflare `Network connection lost`；第 1、2 轮通过。该轮脚本为每用户同时发起 6 个请求，形成 600 个峰值 HTTP 并发，不能将其简单等同于 100 个用户的交互并发。
- 已改为 20/50/100 个用户并发，每个用户依次执行 Session、个人统计、个人时间统计、任务列表、通知未读数和进度写入；每档 3 轮。每轮总请求数仍为 120/300/600，但峰值并发请求数为 20/50/100。
- 新 Worker Run [#51905962967](https://github.com/yitao2/tasks-manager/actions/runs/51905962967) 正在执行。此项若通过，证据范围为本地 Wrangler Worker/D1 的 100 用户交互序列；不替代 600 API 同时并发，也不替代隔离 Cloudflare D1 真实 rows_read/duration/queue 测量。
- D1 meta 汇总器必须在完整 Worker smoke 成功后实际输出 `list`、`progress_update_task`、`progress_insert_update`、`progress_insert_event` 四组数据；若缺组或日志采集失败，继续定位，不得移除断言。


## 2026-12-26 最新 Worker 混合负载与 D1 元数据验收

Product Worker Run [#51916148729](https://github.com/yitao2/tasks-manager/actions/runs/51916148729) 对 main SHA `bc3f21e584452c4d3297e858eb7e9d47c3ce8bab` 全量通过。容量 smoke 使用 20/50/100 个合成用户，每个用户在每轮执行 5 个只读 API（Session、个人统计、个人时间统计、任务列表、未读通知）和 1 次带 expected_version 的任务进度写入，每档 3 轮：

| 用户数 | 每轮请求数 | 三轮端到端耗时 | 各接口跨轮最差 P95 |
|---:|---:|---:|---|
| 20 | 120 | 867 / 795 / 758 ms | Session 130.8 ms；个人统计 138.7 ms；时间统计 241.8 ms；任务列表 182.6 ms；通知 145.5 ms；进度写入 258.0 ms |
| 50 | 300 | 2,057 / 1,919 / 1,938 ms | Session 287.5 ms；个人统计 433.8 ms；时间统计 663.5 ms；任务列表 538.4 ms；通知 367.7 ms；进度写入 574.7 ms |
| 100 | 600 | 4,272 / 3,959 / 4,035 ms | Session 524.1 ms；个人统计 901.7 ms；时间统计 1,431.5 ms；任务列表 1,001.3 ms；通知 529.2 ms；进度写入 968.2 ms |

同一轮实际输出的 D1 meta 聚合：
- `list`: n=515，duration P95 1 ms，rows_read P95 184，rows_written P95 0。
- `progress_update_task`: n=513，duration P95 0 ms，rows_read P95 1，rows_written P95 4。
- `progress_insert_update`: n=513，duration P95 0 ms，rows_read P95 2，rows_written P95 4。
- `progress_insert_event`: n=513，duration P95 1 ms，rows_read P95 11，rows_written P95 9。

本轮 20/50/100 用户 × 5 读 1 写全部通过，端到端 P95 相较前轮有所下降；但 D1 meta 的 0–1 ms 是本地 Wrangler D1 的查询执行元数据，不能直接解释端到端排队/网络/Worker 时间，也不能据此认定 Cloudflare 远程 D1 容量已通过。100 用户档是用户级并发、每用户顺序请求，不是 600 个 API 同时并发。BLK-005 远程 D1 证据和授权门禁保持开放。


## 2026-12-26 Worker #519193 最新混合负载复验

Product Worker Run [#51919367186](https://github.com/yitao2/tasks-manager/actions/runs/51919367186)，代码 SHA `5508d7668cbae62c09a890ea0f91c8714ed9e926`，全量 47/47 步骤成功。20/50/100 用户各执行 3 轮，每用户顺序执行 Session、个人统计、个人时间统计、任务列表、未读通知 5 个只读 API 和 1 次进度写入：

| 用户数 | 三轮总耗时 | 各接口跨轮最差 P95（ms） |
|---:|---|---|
| 20 | 884 / 746 / 748 ms | Session 131.8；个人统计 192.4；时间统计 228.5；任务列表 243.7；通知 160.4；进度写入 214.4 |
| 50 | 1,929 / 1,850 / 1,823 ms | Session 331.1；个人统计 356.9；时间统计 624.2；任务列表 496.2；通知 420.4；进度写入 570.9 |
| 100 | 4,262 / 3,889 / 3,968 ms | Session 628.8；个人统计 1,308.1；时间统计 1,011.2；任务列表 944.3；通知 1,125.1；进度写入 1,013.4 |

D1 meta 聚合：list n=515，duration P95 1 ms、rows_read P95 184、rows_written P95 0；progress_update_task n=513，P95 0 ms、rows_read 1、rows_written 4；progress_insert_update n=513，P95 0 ms、rows_read 2、rows_written 4；progress_insert_event n=513，P95 1 ms、rows_read 11、rows_written 9。

这些数据仍是本地 Wrangler D1/Worker 合成负载。100 用户是 100 个用户级流程并发、每个用户按顺序请求 6 个 API，不是 600 个 API 同时并发；不能据此推断 Cloudflare 生产 CPU、远程 D1 排队或 Free 额度余量。远程容量门禁 BLK-005 保持开放。


## 2026-12-26 Worker #519203 最新混合负载复验

Product Worker Run [#51920376856](https://github.com/yitao2/tasks-manager/actions/runs/51920376856)，代码 SHA `91f9fbdf8511b2896f1e62f416ab59d4db2909a4`，全量 47/47 步骤成功。20/50/100 用户各执行 3 轮，每用户顺序执行 5 个只读 API 和 1 次任务进度写入：

| 用户数 | 三轮总耗时 | 各接口跨轮最差 P95（ms） |
|---:|---|---|
| 20 | 1,023 / 948 / 922 ms | Session 214.2；个人统计 266.9；时间统计 266.9；任务列表 216.1；通知 224.0；进度写入 259.8 |
| 50 | 2,417 / 2,396 / 2,297 ms | Session 331.4；个人统计 682.2；时间统计 626.8；任务列表 655.6；通知 524.1；进度写入 494.7 |
| 100 | 5,164 / 4,866 / 4,909 ms | Session 719.6；个人统计 1,103.1；时间统计 1,332.0；任务列表 1,245.7；通知 621.0；进度写入 1,257.9 |

D1 meta 聚合：list n=515，duration P95 0 ms、rows_read P95 184、rows_written P95 0；progress_update_task n=513，P95 1 ms、rows_read 1、rows_written 4；progress_insert_update n=513，P95 0 ms、rows_read 2、rows_written 4；progress_insert_event n=513，P95 1 ms、rows_read 11、rows_written 9。

本轮端到端延迟高于前两轮的部分指标，体现本地共享 Runner/Worker 测试环境波动；查询执行 meta 仍为 0–1 ms。此结果只作为本地 Wrangler D1/Worker 基线，100 用户仍为用户级流程并发（每用户顺序请求），不能外推 Cloudflare 生产 CPU、远程 D1 排队或 Free 额度容量。远程容量门禁 BLK-005 保持开放。


## 2026-12-29 当前主线容量制品基线（Core #644）

- Product Core #644 [Run 52425737111](https://github.com/yitao2/tasks-manager/actions/runs/52425737111) 对 SHA `1f91fff238fceab52070a4c6ee4100ce986d7f03` 成功执行 `analytics_capacity_benchmark.py --profile all --repeats 3`，artifact：[`analytics-capacity-baseline`](https://github.com/yitao2/tasks-manager/actions/runs/52425737111/artifacts/18103539088)（Artifact ID `18103539088`）。
- 制品包括 small/target/stress/history 四档 SQLite 数据集、个人/Team/Project 与 selective Scope 查询、EXPLAIN 和 P50/P95/P99/max。该制品仅作本地 SQLite 查询计划/退化基线，不是 Cloudflare D1 真实 rows_read、duration、CPU、远程并发或 Free 额度证据。
- 本轮 C 线增加报告完整性守卫：每条查询必须具有 EXPLAIN 步骤，重复测量的 rows_returned 必须稳定，sample_count 真实记录，P50≤P95≤P99≤max；最终以新 SHA Core CI 与 artifact 为准。


## 2026-12-29 A/B/C 集中补测：Core #648 容量报告完整性

- Product Core #648 [Run 52428949187](https://github.com/yitao2/tasks-manager/actions/runs/52428949187) 对 SHA `76961599695c5d90fedb8bf689c8905537f6d6df` 以 `analytics_capacity_benchmark.py --profile all --repeats 3` 完成 small/target/stress/history 四档基准。
- Artifact：[`analytics-capacity-baseline`](https://github.com/yitao2/tasks-manager/actions/runs/52428949187/artifacts/18106396196)，ID `18106396196`。
- 新报告完整性守卫已在真实四档运行中通过：所有查询的 `EXPLAIN QUERY PLAN` 非空；同一查询重复测量的 `rows_returned` 稳定；输出真实 `sample_count`；P50 ≤ P95 ≤ P99 ≤ max。
- Core #648 的身份域迁移专项共运行 178 项测试，新增 disabled manager、unassigned Team、archived Team 原子回滚和 direct-report cross-Team Scope 负向用例均通过。
- 本地 SQLite 报告只用于查询计划/容量趋势回归，不能替代 Cloudflare D1 真实 `rows_read` / `duration` / Worker CPU / 远程队列测量。Remote D1/KDF 仍由独立授权门禁控制。

## 2026-12-29 Worker #852 本地 20/50/100 用户混合负载证据（复用，不重复测试）

- Worker #852 [Run 52425737012](https://github.com/yitao2/tasks-manager/actions/runs/52425737012) 已在 SHA `1f91fff238fceab52070a4c6ee4100ce986d7f03` 完成 20/50/100 个合成用户，每档 3 轮；每个用户执行 5 个只读 API（Session、personal analytics、temporal analytics、task list、unread notification）和 1 次带 `expected_version` 的进度写入。
- 100 用户档每轮 600 个请求（每用户顺序完成 5 读 1 写），全部成功；跨三轮各路 P95 约：Session 272–642 ms、personal analytics 508–764 ms、temporal analytics 568–765 ms、task list 434–694 ms、unread count 325–803 ms、progress write 508–759 ms。
- 同轮 D1 meta 示例：`list` rows_read P95 191；`progress_update_task` rows_read P95 1 / rows_written P95 4；`progress_insert_update` rows_read P95 2 / rows_written P95 4；`progress_insert_event` rows_read P95 11 / rows_written P95 9；统计 queries 的 rows_read P95 20–380。
- 该混合负载为本地 Wrangler Worker/D1 合成测试，100 用户是用户级流程并发（不是 600 个 API 同时并发）；不能推断 Cloudflare 生产端到端延迟、CPU 或 Free 额度余量。无需为本轮 A/B/C 重复执行，除非负载代码或数据模型发生变化。


## 2026-12-29 Worker #856 / Core #648 同 SHA A/B/C 验收收敛

- 产品代码 SHA：`76961599695c5d90fedb8bf689c8905537f6d6df`。Product Core #648 [Run 52428949187](https://github.com/yitao2/tasks-manager/actions/runs/52428949187) 和 Product Worker #856 [Run 52428949147](https://github.com/yitao2/tasks-manager/actions/runs/52428949147) 均终态 success。
- Core #648 上传四档容量制品 ID `18106396196`；Worker #856 通过本地 20/50/100 user mixed-load（复用此前 #852 基线）、上海时区/Scope analytics SQL 和完整 D1 analytics smoke。
- Worker #856 全量 56 个实际步骤成功、0 failure；`Install cargo-audit` 因工具缓存命中 skipped，Rust audit 主体已成功。该状态不增加 Cloudflare 远程 D1 / Free 资源测量证据。


## 2026-12-29 Core #650 四档容量复核（本地 SQLite）

- Product Core #650 [Run 52430753074](https://github.com/yitao2/tasks-manager/actions/runs/52430753074) 对 SHA `5c5ee40ac9f9549299d5e659e44975613ce3bc0f` 完成 `--profile all --repeats 3`；artifact ID `18106701819`（`analytics-capacity-baseline`）。
- 四档数据集：small 2,000 tasks / 50,000 events / 20,000 updates；target 10,000 / 500,000 / 100,000；stress 25,000 / 1,500,000 / 300,000；history 10,000 / 500,000 / 100,000（365 天历史）。
- stress profile metrics P95：personal 357.69 ms、team 412.02 ms、project 418.62 ms；target profile 分别 120.53 / 128.27 / 126.87 ms；small profile 分别 16.19 / 17.11 / 17.77 ms。每查询 3 个样本，因此 P95/P99 在此报告主要用于同机同数据回归对比，不作为严格尾延迟估计。
- EXPLAIN 显示 Team/Project metrics 的默认可见任务路径重复使用 `idx_tasks_active_updated_id` 扫描任务索引；这解释了本地 stress 指标随数据规模增长的信号，但还不足以认定 Cloudflare D1 的实际耗时/rows_read。
- 此 artifact 是 SQLite 本地容量/查询计划证据，不是 Cloudflare D1 真实 `rows_read`、`duration`、Worker CPU、D1 队列等待或 Free 额度数据。

## 2026-12-29 C 线对照实验（Core CI 待验收）

- 在测试基准中增加 Team、Team-selective、Project 三种 Scope metrics 的 `visible_tasks AS MATERIALIZED` 对照探针；不改生产 SQL 和 API。
- 先逐列比较默认查询和探针结果，任何数据差异立即 fail；再采集探针 EXPLAIN、样本数、P50/P95/P99/max 及相对默认 P95 变化。
- 只有所有 profile 结果一致且收益稳定，才考虑是否需要新的生产 SQL 变更；无收益或回退则保留现状，不新增生产索引、不承担不必要的 D1 写放大。
- 本次只改变 Core 容量 benchmark 脚本，因此只触发 Product Core；Worker runtime/API/SQL/migrations 均未修改，不重复跑 Worker 全量。


## 2026-12-29 C 线 Scope metrics CTE 物化对照（Core #651）

- Product Core #651 [Run 52432017016](https://github.com/yitao2/tasks-manager/actions/runs/52432017016) 对 SHA `bed63b3c63ccf534aa355c52d1ac61edae10e5bd` 16/16 success；artifact `analytics-capacity-baseline` ID `18106349028`。
- 同一数据库、相同参数和 3 次采样，对照 Scope metrics 原 inline CTE 与 `visible_tasks AS MATERIALIZED`。Team、Team-selective、Project 在 small/target/stress/history 四档共 12 组查询，返回结果逐列完全相同。
- 12 组 P95 均改善，区间 13.62%–60.34%；每条 Scope metrics 查询计划中的 `SCAN task USING INDEX idx_tasks_active_updated_id` 从 8 次降为 1 次，物化版本计划明确包含 `MATERIALIZE visible_tasks`。

| Profile | Team P95 inline → materialized (ms) | Team-selective (ms) | Project (ms) |
|---|---:|---:|---:|
| small | 33.44 → 21.11 (-36.87%) | 13.92 → 5.52 (-60.34%) | 25.37 → 21.71 (-14.43%) |
| target | 159.63 → 131.40 (-17.68%) | 61.39 → 33.25 (-45.84%) | 159.54 → 128.32 (-19.57%) |
| stress | 437.78 → 366.31 (-16.33%) | 210.29 → 95.64 (-54.52%) | 448.32 → 378.60 (-15.55%) |
| history | 143.03 → 123.55 (-13.62%) | 51.57 → 29.65 (-42.51%) | 150.64 → 126.67 (-15.91%) |

- P95/P99 每个查询仅有 3 个样本，应视为同机同数据回归指标而非严格尾延迟估计。
- 据此将 `AS MATERIALIZED` 应用到生产 `scope_task_time_metrics.sql`，并增加 EXPLAIN 单次 active task index scan 回归。此代码改动仍需 Core/Worker 双轨验收。
- SQLite 官方文档说明 `AS MATERIALIZED` 语法自 SQLite 3.35.0 起支持；Cloudflare 文档说明 D1 基于 SQLite。当前尚无远程 D1 执行计划或 rows_read/duration 证据；Worker 本地 Wrangler/D1 smoke 将验证项目实际运行环境接受该语法，远程 D1 仍需单独授权。
- 参考：<https://www.sqlite.org/lang_with.html>；<https://developers.cloudflare.com/workers/databases/connecting-to-databases/>。

## 2026-12-30 远程 D1 容量与生产 Schema 工作流

- 已新增独立 GitHub Actions 工作流 `.github/workflows/d1-remote-capacity.yml` 和 `crates/task-worker/scripts/d1-remote-capacity-benchmark.mjs`。
- 工作流使用独立 GitHub Secret `CLOUDFLARE_D1_API_TOKEN` 与现有 `CLOUDFLARE_ACCOUNT_ID`。它先检查生产数据库是否为空或有 Wrangler migration ledger，再创建/复用 `teamwork-production` 并应用正式 migrations；未知非空 schema 且无 ledger 时 fail closed。
- 另建 Run/Attempt 唯一的临时 D1 容量库，注入纯合成数据，测量 20/50/100 用户的任务列表、个人统计和 Team 统计 SQL，并采集 D1 REST meta 的 `duration`、`rows_read`、`rows_written`、`size_after` 以及 API 调用耗时。**本节原始阈值 4,000,000 rows read / 80,000 rows written 已被后续更严格的账户级预检和 2,500,000 / 40,000 测试预算取代。** 当前门禁以 `crates/task-worker/scripts/d1-capacity-budget.mjs` 和 `docs/PROJECT-STATUS.md` 的最新状态为准。
- 仅删除本次运行创建的临时容量库；`teamwork-production` 只初始化 schema，不写合成业务数据。流程不部署 Worker、不开放公网 URL。
- **证据状态：** 工作流代码已提交，但在出现实际远程 Actions 结果之前，不宣称生产 D1 migrations 或 Cloudflare D1 容量验收已通过。该测试测量 D1 REST query-plane，不等同 Worker HTTP 端到端延迟。

## 2026-12-30 远程 D1 首轮预检安全修正

- D1 REST API 认证与只读数据库查询已成功；首轮工作流发现已有 `teamwork-production` 非空数据库且缺少 `d1_migrations` ledger，因此没有执行生产迁移。原始错误是项目安全检查主动拒绝操作，不是 Token 权限失败。
- 工作流已改为：未知生产 DB 只读保留并记录表名，不应用生产 migrations；独立临时容量库仍继续创建、应用 schema、写入合成数据并执行负载。删除操作仅针对本次 run 确认新建的容量库。

## 2026-12-30 D1 第二轮迁移命令校准

- 远程 D1 API 识别到 `teamwork-production` 只有 Cloudflare 内部 `_cf_KV` 表；这是新建数据库可见的内部表，不是用户业务 schema。工作流现在允许仅含 `_cf_KV` 的空库初始化正式 migration。
- Wrangler 4.142.0 的 `d1 migrations apply` 没有 `--yes` 参数；CI/CD 非交互执行会自动跳过确认，因此已移除该参数。远程容量库在失败后已按精确 database UUID 成功删除，未遗留本轮测试数据。

## 2026-12-30 D1 绑定参数上限修正

- Cloudflare D1 每条 SQL 最多 100 个绑定参数。初次容量数据注入时，任务 INSERT 19 列 × 40 行、事件/进展 INSERT 8 列 × 80 行超过限制。
- `insertRows()` 已改为按列数动态分块，单条 SQL 绑定数严格不超过 100；REST query 包装器同步增加 100 参数守卫。生产库 29 个 schema migration 已成功；临时容量库在数据注入失败后已自动删除。
- 官方依据：[D1 Limits](https://developers.cloudflare.com/d1/platform/limits/)。
