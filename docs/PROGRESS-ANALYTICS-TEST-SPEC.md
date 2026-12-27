# TeamWork 进度统计独立测试 Spec

> 版本：0.1.0
> 日期：2026-12-17
> 状态（2026-12-27）：Asia/Shanghai/窗口与日周月趋势、风险指标（逾期龄/临近截止/陈旧任务）、当前阻塞原因/阻塞龄/状态事件不一致、JSON/CSV 一致性、部分失败 UI、无 Scope 空状态、migration 0025–0028、阻塞区间投影、EXPLAIN、dense/sparse 查询和 20/50/100 用户本地容量均已有 Core/Worker 通过证据；Product Worker #51976032205 完整 success。远程 D1 容量与生产数据复算仍需 BLK-005 单次授权。
> 依据：`docs/PROGRESS-ANALYTICS-SPEC.md`

## 1. 数据集

测试至少包含：
- T1、T2 两个团队。
- P1（T1 主团队）、P2（跨团队协作）。
- 用户 A、B 属于 T1；用户 C 属于 T2；用户 D 同时属于 T1/T2，但直属上级只有一个。
- 任务覆盖 todo、in_progress、blocked、review、done、cancelled、archived。
- 任务覆盖有/无 original_due_date、有/无 estimate_minutes、首次完成后重新打开再完成。

所有时间固定，禁止依赖测试运行当天的系统时间。

## 2. 当前状态统计

1. 每种状态数量与 tasks 当前状态一致。
2. review 不得计入 done。
3. cancelled 单独展示，不进入正常完成率分母。
4. archived 不进入默认工作量统计。
5. 无任务项目的完成比例返回 null/空状态，不返回 0%。
6. 当前逾期只统计 due_date 早于业务时区当前日期且状态不是 done/cancelled。
7. due_date 等于业务时区当天时不算逾期。

## 3. 新增与完成趋势

1. task.created 按事件时间计入对应日期/周/月。
2. 修改任务 updated_at 不改变历史新增时间。
3. 首次进入 done 产生唯一 task.completed_first。
4. 重新打开后再次进入 done 产生 task.completed_again，不覆盖首次完成事件。
5. 状态、完成、重新打开、阻塞、负责人、进度和截止日期变更必须生成对应事件草稿；无变化不得生成事件；更新前后任务 ID 不一致必须拒绝。
5. 首次完成量按 task.completed_first 统计；重复完成量按 task.completed_again 统计。
6. 当前 done 数量按 tasks.status 统计，与历史完成次数区分。
7. 取消任务不计入正常完成量。
8. 跨业务时区日/月边界按转换后的 UTC 窗口正确归属。

## 4. 按时完成率

1. original_due_date 为空的任务不进入分母。
2. 首次完成时间早于截止日业务时区日末 -> 按时。
3. 首次完成时间恰好等于截止日业务时区日末 -> 按时。
4. 首次完成时间晚于截止日业务时区日末 -> 逾期完成。
5. 重新打开后重复完成不改变首次按时结果。
6. 统计周期内没有符合分母的任务 -> null/无样本状态。
7. cancelled 任务不进入分子或分母。

## 5. 阻塞时长

1. blocked 事件与后续 unblocked 事件按 task_id 配对。
2. 一个任务多次阻塞时，各区间累计。
3. 统计截止时仍 blocked，区间结束时间取统计截止时刻。
4. unblocked 早于 blocked、重复 unblocked、缺少任务 ID、重复 blocked、事件乱序、混入其他任务事件或截止时间早于最后事件等异常数据标记数据质量问题。
5. 时间差按 UTC Unix 毫秒计算，服务层转换为秒/分钟，不受服务器本地时区影响。
6. 多次 blocked/unblocked 区间累计；统计截止时仍 blocked 的区间延伸到 cutoff。

## 6. 工时加权进度

1. 所有有效任务均有 estimate_minutes 时，按工时加权。
2. estimate_minutes 缺失时，显示覆盖率并标记部分估算。
3. estimate_minutes 为 0/负数时数据写入应被拒绝。
4. 所有任务均无工时估算时，加权进度返回 null；任务数进度仍可显示。
5. cancelled 任务不进入有效任务工时分母。
6. done 任务进度为 100；blocked 任务保留阻塞前进度。
7. 浮点计算的舍入规则统一，避免不同 API/页面显示不一致。

## 7. 资源范围与查询隔离

1. T1 团队负责人不能查询 T2 独立任务统计。
2. D 属于 T1/T2 时，仅按当前授权 scope 返回数据。
3. P2 跨团队项目成员不能借项目身份读取无授权团队的非项目任务。
4. 所有统计 SQL 在数据库查询层应用 scope。
5. 用户不能通过篡改 team_id/project_id 参数扩大统计范围。

## 8. 性能与边界

- 固定数据集下统计结果可重复。
- 空结果、单条记录、大批量分页边界正确。
- 日期边界覆盖闰年、跨月、跨年和适用的夏令时变化。
- 趋势查询限制最大时间范围，避免全表无界扫描。
- 查询计划验证常用过滤条件命中预期索引；对个人/Team/Project 的 metrics、trends、blocked-events 六条正式 SQL 执行 SQLite `EXPLAIN QUERY PLAN`：时间窗口 metrics/trends 使用 `idx_task_events_created_task_type`，blocked-events 使用 `idx_task_events_task_created`，并记录查询计划而不是只检查索引存在。


## 9. 当前正式查询回归测试补充（2026-12-18）

- 个人统计：仅统计当前用户负责或协作且有权读取的任务；无可见任务时所有计数返回 0。
- 团队工作量：按 team scope 限制；列出团队内所有 active 用户，包括当前没有未完成任务的成员；排除 done/cancelled/archived 任务。
- 项目进度：要求团队/项目成员与 RBAC scope 授权；取消任务不进入有效任务分母；工时覆盖率和加权进度分别计算；无权限或不存在项目返回空结果。
- 以上 SQL 使用正式 Worker migrations 的空库测试链，CI 覆盖隔离和边界数据。

## 2026-12-25 Asia/Shanghai 与统计窗口独立测试矩阵（BLK-016）

测试统一使用注入的固定 UTC clock 和固定事件时间戳，不依赖 runner 的本地时区或当天日期。

1. 时区跨日：UTC 日期与 Asia/Shanghai 日期不一致时，任务应归入正确的上海业务日期。
2. 当地零点：在上海 00:00 前 1 ms、恰好 00:00、后 1 ms 验证逾期和 bucket 归属。
3. 周边界：周日 23:59:59.999 与周一 00:00:00.000 进入不同自然周；周起始为星期一。
4. 月/年边界：覆盖月末、跨年和闰日；月/年 bucket 按上海本地日历划分。
5. 区间语义：[start,end) 包含 start、不包含 end；相邻窗口共享边界时同一事件只进入后一个窗口，不重复统计。
6. UI 日期范围：结束自然日包含于用户选择，服务端查询结束点转换为下一自然日上海 00:00 的 UTC instant。
7. 窗口范围：默认 30 天；快捷 7/30/90 天；365 天边界允许；超过 365 天返回稳定校验错误，不静默截断。
8. API/页面/CSV 一致性：同一查询条件使用相同业务窗口解析器，bucket 与计数一致。
9. 不受运行环境影响：相同测试分别在 UTC 与非 UTC TZ 环境运行，输出必须一致。



## 2026-12-25 已实现查询回归与当前验收状态

### Core 已执行的独立查询回归
- 个人时间指标：窗口创建、首次完成/重复完成、按时样本与完成率、逾期和阻塞时长相关 SQL。
- 团队时间指标：统计范围内所有有效任务，同时验证无授权用户返回零访问范围。
- 项目时间指标：验证 Project membership/Team scope 权限，未授权用户不返回范围数据。
- 阻塞事件序列：验证起始窗口前仍处于 blocked 的任务会在窗口起点裁切；返回 event ID 以匹配 Worker DTO；验证其他 Scope 事件不泄漏。
- 个人日趋势：返回窗口内完整自然日序列，包含无事件零值桶；事件日期按上海自然日归档。
- 周趋势：周一为 bucket 起始，跨周事件归入正确周桶，空周保留零值。
- 月趋势：自然月第一天为 bucket 起始，跨月事件按上海当地日期归档。
- Team/Project 趋势：验证 Scope 过滤与无授权时空结果。

### Worker 浏览器验收（2026-12-26 更新）
Product Worker Run [#51875602489](https://github.com/yitao2/tasks-manager/actions/runs/51875602489) 对统计 D1 Batch、D1 元数据遥测、完整 D1 migrations、SSR/Chromium、CSV 和现有任务/账号/权限/备份恢复 smoke 全量成功。

### 已完成的独立测试与剩余边界
1. 逾期龄分桶、未来 3 个上海自然日临近截止、超过 7×24 小时未更新：已加入 SQL/API/JSON/CSV/UI；Core #51874368551 与 Worker #51875602489 通过，后续 Worker #51931656713、#51976032205 全量回归继续通过。
2. 当前阻塞原因、阻塞龄分布与状态/事件不一致计数：已通过 Core #51874368551、Worker #51875602489；Rust 单测覆盖重复 blocked、无前置 blocked 的 unblocked、跨任务、乱序、cutoff 和开放区间；浏览器 smoke 校验个人/Team/Project JSON/CSV 字段。
3. due-soon 当前仅提供统计，不触发站内通知；自动提醒属于 M6，不进入 V1。
4. 真实 Worker API smoke 已覆盖首次完成、重新打开、重复完成、协作者阻塞和主管解除阻塞，并按 `(created_at,id)` 校验 blocked/unblocked 配对；Product Worker #51905962967 及后续 #51976032205 全量 success。
5. 本地 D1 索引/EXPLAIN、30/365 天 profile、dense/sparse task-list 和 20/50/100 用户容量已通过 Core/Worker（包括 #51901782291、#51939514837、#51976032205）。这些数据只代表本地 Wrangler/D1，不替代远程 Cloudflare D1 rows_read/duration/CPU/队列测量。

仍开放：BLK-005 授权后的远程 D1 容量/扫描量测量；使用真实业务样本进行独立人工复算（当前自动化均为合成数据）；生产员工 UAT。



## 2026-12-25 最新增补：真实业务事件写入集成验收

Worker 本地 D1 smoke 通过真实 API 请求执行以下序列，并在 D1 中逐项断言：
1. 自主任务 Todo → InProgress → 进度 100 → Done，验证 `task.completed_first`。
2. Done → InProgress（提供重新打开原因）→ Done，验证 `task.reopened` 与 `task.completed_again`。
3. 已阻塞的团队任务由主管转为 InProgress，验证 `task.unblocked`。
4. 验证最终自主任务仍为 Done、progress=100、version=6；团队任务解除阻塞后版本和状态同步更新。

当前 smoke 已由 Worker Run [#51875602489](https://github.com/yitao2/tasks-manager/actions/runs/51875602489) 全量通过；新增真实业务链路 `blocked → unblocked → blocked → unblocked` 多段区间断言，按 `(created_at,id)` 检查事件序列必须严格交替、两段均成功配对，Product Worker Run [#51879046862](https://github.com/yitao2/tasks-manager/actions/runs/51879046862) 已全量 success。不得将测试代码提交等同于测试结果。


## 2026-12-25 最新 CI 结果：真实事件 smoke 已纳入待执行验收

- 新增真实生命周期 smoke 的代码基线：`7e006b1c870de9f3e613c097bf057e8ba5eaa351`；文档/CI 触发提交：`83a9bd2c0c87521080f831ed4bb632341ef1f0fb`。
- Product Core Run [#51805349342](https://github.com/yitao2/tasks-manager/actions/runs/51805349342)：success。覆盖当前主线 Rustfmt、Core tests、Clippy 与相关检查。
- Product Worker Run [#51805349360](https://github.com/yitao2/tasks-manager/actions/runs/51805349360)：仍在执行；最后观测停在 `Install cargo-audit`，尚未进入新增生命周期 API/D1 smoke。不得提前标记 Worker 通过。
- 上一完整 Worker 通过证据 Run [#51765470186](https://github.com/yitao2/tasks-manager/actions/runs/51765470186) 对 SHA `37234b2` 有效，但不覆盖本轮新增的生命周期测试。


## 2026-12-26 EXPLAIN QUERY PLAN 回归增补（已通过后续 Core/Worker 验收）

- `test_analytics_queries.py` 新增对个人/团队/项目时间指标、趋势和阻塞事件六条正式 SQL 的 `EXPLAIN QUERY PLAN` 检查。
- 当前验收要求时间范围查询实际使用 `idx_task_events_created_task_type`，阻塞区间查询使用 `idx_task_events_task_created`，当前阻塞原因查询使用 `idx_task_updates_task_created_id`；仅确认索引定义存在不算通过。
- 首轮 EXPLAIN 回归发现个人/范围 metrics 与范围 trends 在旧索引下全表扫描 task_events；已据此新增 migration `0024_task_event_analytics_range_idx.sql`，并在对应 SQL 使用显式索引约束，避免小样本 fixture 的成本估算掩盖真实范围扫描路径。
- Product Core Run [#51871244964](https://github.com/yitao2/tasks-manager/actions/runs/51871244964) 和 Product Worker Run [#51871251477](https://github.com/yitao2/tasks-manager/actions/runs/51871251477) 正在执行对应提交；结果出来前保持待验收。


## 2026-12-26 当前阻塞原因聚合测试增补（已通过后续 Worker 验收）

- SQLite 独立测试验证每个阻塞任务只取最新 task_updates.blocker，空值/缺失归类为“未填写”。
- Team/Project 查询必须继续执行授权 Scope，跨团队/未授权范围返回空结果。
- 复用 migration 0003 的 `idx_task_updates_task_created_id`，EXPLAIN 回归检查最新进展查询选择该索引。
- Worker 浏览器 smoke 检查个人/团队/项目 JSON 响应、CSV blocked_reason 行和个人报表阻塞原因表格。


## 2026-12-26 当前阻塞龄分布测试（已通过后续 Worker 验收）

- 固定 now_ms，验证不足 1 天、恰好 1 天、3 天、4 天、7 天、8 天、14 天、15 天边界。
- 验证按任务最后一条 task.blocked/task.unblocked 事件判定当前阻塞状态，按 (created_at,id) 确定同毫秒顺序。
- 验证 task.status=blocked 但无 task.blocked 末态事件、或 task.status!=blocked 但末态事件为 task.blocked 时，进入数据异常计数而不是龄桶。
- 当前阻塞龄不受历史报表窗口裁切；历史累计阻塞时长仍按 [start,end) 进行窗口裁切。


## 2026-12-26 当前阻塞龄测试增补（已通过后续 Worker 验收）

- 固定 now_ms，验证不足 1 天、恰好 1 天、4 天、8 天、15 天五个分桶边界。
- 验证 blocked 状态但没有 task.blocked 末态事件、非 blocked 状态但末态事件为 task.blocked、blocked 状态但末态事件为 task.unblocked，均进入状态/事件不一致计数。
- metrics 查询使用 `idx_task_events_task_created_id` 读取每个可见任务最后一条阻塞状态事件；个人/Team/Project 继续按当前 Scope 过滤。
- Worker smoke 将验证 JSON 字段、CSV summary 列及个人报表 20 个统计卡片。


## 2026-12-26 Worker 负载回归：20/50/100 用户分层通过

- `session-load-smoke.mjs` 已改为 20、50、100 用户三档，每档 3 轮，每用户并发访问 Session、个人统计、任务列表、未读通知 4 个只读 API；每个 endpoint 记录 P50/P95/P99/max。
- Product Worker #51879046862 全量通过。三档最慢接口 P95 上限：20 用户约 427 ms、50 用户约 1,102 ms、100 用户约 2,389 ms。该结果仅为本地 Wrangler D1/Worker 基线。


## 2026-12-26 大规模查询扫描基准与索引优化验收

- Product Core Run [#51887409819](https://github.com/yitao2/tasks-manager/actions/runs/51887409819) 首轮基准成功：2k/50k/20k、10k/500k/100k、25k/1.5m/300k（tasks/events/updates）三档，个人/Team/Project metrics、trends、blocked reasons、blocked events 各重复 3 次并输出 P50/P95/P99/max、EXPLAIN JSON artifact。
- 首轮压力规模 P95 暴露全历史窗口扫描：metrics 约 1,078 ms、trends 201 ms、blocked reasons 286 ms、blocked events 571 ms。
- 已把最新 blocked/unblocked 与最新 task_updates 查询改为按 visible task 的相关子查询 + 对应复合索引点查，去除 ROW_NUMBER 对所有历史行排名；新增 migration 0025（创建/首次完成/重复完成事件部分索引）与 0026（blocked/unblocked 时间范围及 per-task latest 部分索引）。
- Product Core Run [#51889032491](https://github.com/yitao2/tasks-manager/actions/runs/51889032491) success：Rustfmt、workspace tests、Clippy、cargo-audit、全部 D1/SQLite analytics tests、索引查询计划断言及三档容量基准通过。
- 优化后压力规模最慢 P95：metrics 239.1 ms、trends 91.05 ms、blocked reasons 5.67 ms、blocked events 353.48 ms；目标规模最慢 P95 分别约 63.35 / 34.24 / 1.88 / 108.18 ms。上述为本地 SQLite 耗时，不可代替 Cloudflare D1 rows_read/duration/CPU/队列指标。
- Worker Run [#51889815957](https://github.com/yitao2/tasks-manager/actions/runs/51889815957) success：0025/0026 fresh D1 migration、Wasm、SSR/Chromium、API/CSV 与 20/50/100 用户 × 5 API × 3 轮并发矩阵均通过。

## 追加验收：migration 0027

- 验证有效历史序列回填 closed/open intervals。
- 验证首事件 unblocked、重复事件及时间倒序导致 migration fail closed。
- 验证数据库触发器拒绝重复 blocked、无 open interval 的 unblocked，以及时间倒序事件。
- 验证 personal/team/project 统计只读取窗口重叠的 closed intervals，并将 open interval 从窗口起点裁剪。


## 2026-12-26 Worker 复验与容量性能观察（本地通过，远程仍待授权）

- Product Worker #51899349888 全量通过：20/50/100 用户 × 3 轮 × 6 API，共 3,060 请求；100 用户档 progress-write P95 最高 4,576.8 ms，task-list P95 最高 4,085.2 ms。
- migration 0027 后前一轮 100 用户 progress-write HTTP 500 未复现，Worker 全量测试现已通过。
- 当前不是成功率阻塞，而是本地 Wrangler D1/Worker 高并发端到端延迟偏高。下一步拆分 D1 `meta.duration/rows_read/rows_written`、SQL 执行和请求调度耗时，并对 task-list 授权 EXISTS 查询、progress-write 乐观锁事务做 EXPLAIN/索引审查。
- 该本地结果不等于 Cloudflare 生产容量；BLK-005 远程 D1 rows_read/duration/queue 仍需一次性授权。


## 2026-12-26 task-list 查询计划与容量基准

- 新增 task-list.mine_only 基准，并由 Product Core #51901037487 验证 migration 0028。
- migration 0028 前 2k/10k/25k tasks P95 为 2.28/10.72/26.92 ms，EXPLAIN 为全表扫描并建立临时排序；迁移后 P95 为 0.09/0.09/0.10 ms，EXPLAIN 命中 `idx_tasks_active_updated_id` 且不再有临时排序。
- 25k tasks profile DB 文件增加约 0.52 MiB。该结果适用于当前高可见率合成数据；低选择性 sparse-user 查询仍待补测。
- Worker 对 migration 0028 与 D1 meta 观测的完整验收仍在 Run #51901037421 中。


## 2026-12-26 dense/sparse task-list benchmark

- Product Core #51901782291 success，验证 migration 0028 的 active updated index。
- Dense-user P95：2k/10k/25k/history = 0.09/0.10/0.09/0.09 ms。
- Sparse-user（仅一条、位于最旧端）P95：0.46/2.75/9.79/2.83 ms，返回 1 行。
- EXPLAIN 均使用 `idx_tasks_active_updated_id`，没有 `USE TEMP B-TREE FOR ORDER BY`。
- 25k sparse-user 本地 P95 约 9.79 ms，暂不新增额外索引；Worker D1 meta 汇总随后由 #51905962967、#51939514837 全量验收通过。


## 2026-12-26 Worker 全量验收：生命周期事件、容量与 D1 meta 关闭

- Product Worker Run [#51905962967](https://github.com/yitao2/tasks-manager/actions/runs/51905962967) 对 SHA `3a0f665da27c240a5a4cad2379d6e3697bc435cc` 全量 success（47/47 步骤）。
- 本地 20/50/100 用户各 3 轮，每个用户顺序执行 Session、个人统计、个人时间统计、任务列表、通知未读数和进度写入。100 用户每轮 600 请求全部通过；第三轮 P95：task-list 2507.0ms、progress-write 2146.8ms、personal temporal analytics 2033.1ms。只代表 Wrangler/Miniflare local D1 合成负载。
- D1 meta 四组：list n=515 / duration P95 1ms / rows_read P95 184 / rows_written P95 0；progress_update_task n=513 / 0ms / 1 / 4；progress_insert_update n=513 / 0ms / 2 / 4；progress_insert_event n=513 / 1ms / 11 / 9。
- Worker API 真实事件链路通过：自主任务首次完成、重新打开、重复完成；另一任务 blocked→unblocked→blocked→unblocked，两段严格配对；最终状态、progress=100、version=6 断言通过。此项不是 SQL fixture。
- 历史记录中 Run #51805349360、#51901782190 等“仍在执行/待复验”状态均为当时快照；本节结果覆盖本轮容量与 D1 meta 测试，不改变远程 D1、生产 KDF、生产灾备和 UAT 门禁。

## 2026-12-26 统计部分失败 UI 故障注入回归（已通过 Worker #51931656713）

- 在管理员真实 Chromium 报表旅程中，对单个 Team 时间统计 API 注入 HTTP 503。
- 时间统计失败：断言报表总状态显示部分失败警告；该团队的成员工作量摘要仍保留，并显示时间统计不可用提示；个人状态统计和个人时间统计仍正常渲染。
- 反向失败：同时将一个 Team workload 与一个 Project progress API 注入 HTTP 503；断言团队/项目时间统计仍分别显示，且页面明确提示工作量/项目进度不可用而时间统计仍可查看。
- 两个方向均验证单一查询失败不会因提前 continue 丢弃同一 Scope 内另一条成功查询，也不会清空其他成功维度。
- 该用例验证 Promise.allSettled 的 UI 降级行为，不模拟或掩盖数据库故障；Product Worker #51931656713 对对应产品/测试 SHA 全量成功，故该项关闭。

## 2026-12-26 统计查询双向部分失败隔离修复（已通过 Worker #51931656713）

- 代码审查发现 Team workload 失败会提前 continue，隐藏已成功的 Team time 结果；Project progress 失败或返回空 summary 也会隐藏已成功的 Project time 结果。
- 已将两条统计维度独立渲染：各自成功时展示各自数据，各自失败时展示独立错误提示；不再因一条查询失败跳过同 Scope 的另一条结果。
- 浏览器 smoke 增加反向故障注入：Team workload 与 Project progress 分别返回 HTTP 503，断言 Team/Project 时间统计表仍然展示；另将 Project progress 的成功响应改为 summary=null，验证页面显示正常空状态、仍展示项目时间统计且不出现全局失败警告。
- 修复及新增用例已由 Product Worker #51931656713 全量验收通过；该项关闭。

## 2026-12-26 项目可选 summary 缺失的 UI 防御性回归（已通过 Worker #51931656713）

- 对一个有效项目的 progress API 使用 Playwright route.fulfill 将成功响应中的顶层 summary 置为 null，保持 HTTP 200。
- 断言当成功响应的可选 summary 为 null 时，项目卡片显示“当前项目暂无可用任务统计。”，独立项目时间统计仍显示，页面全局状态保持 success 而不是 warning/error。该用例验证可选字段缺失时的 UI 防御性回退，不代表当前 SQL 对无任务项目返回 null；真实无 Scope 空状态由独立用例验证。
- 此用例区分“成功响应中可选摘要缺失”与“服务端失败”，验证 UI 不把可选字段缺失误报成服务故障；真实无 Scope 空状态由独立用例覆盖。

## 2026-12-26 修正项目可选 summary 故障注入夹具（已通过 Worker #51931656713）

- 上一轮 Worker Chromium smoke 在项目空数据注入处失败，原因是测试错误读取 `body.result.summary`。
- 正式 `ProjectProgressResponse` JSON 契约为顶层 `ok`、`error`、`summary`；测试现校验 `body.ok === true` 与顶层 `summary` 字段，再将 `body.summary` 置为 null。
- 该失败属于测试夹具契约错误；修正后的用例已由 Product Worker #51931656713 的 Chromium smoke 通过。

## 2026-12-26 Product Worker #51931656713 最终验收结果

- Run [#51931656713](https://github.com/yitao2/tasks-manager/actions/runs/51931656713) 对产品/测试 SHA `f79a5cf3b3c24b6449ed99843090a4d72e59e368` 最终 success：46/47 success、0 failure、1 skipped（`Install cargo-audit` 因工具缓存命中而跳过；后续 Rust 依赖审计步骤已执行成功）。
- Chromium 日志明确输出：`Personal/team/project time analytics scope and empty-state browser smoke passed.`
- 因此统计时间窗口/粒度联动、无 Team/Project Scope 空状态、Team time 失败保留 workload、Team workload + Project progress 失败仍保留各自时间统计、可选 summary=null 的防御性 UI 回退均通过本地 Chromium/隔离 D1 验收。
- 测试 SHA 后仅有测试注释和文档更新；无产品行为代码变更。真实业务数据复算、远程 D1、Workers Free KDF、生产灾备和真实员工 UAT 仍保持开放。

- 同一 Run 的 `ui-smoke.sh` 在统计 Chromium smoke 后读取隔离 D1 的 `audit_logs`，断言被拒绝的 Team/Project CSV 导出没有产生 `audit.exported` 记录；完整 Worker Run 成功，故该断言通过。


## 2026-12-27 统计指标独立 Python 参考复算（个人/Team/Project Scope 已通过）

- 在 `test_analytics_queries.py` 新增独立 Python 参考计算器：仅读取原始 tasks/task_events 事实，不调用产品统计 SQL；分别按个人 assignee、Team team_id、Project project_id 形成基础事实集，独立计算逾期总量、创建/首次完成/重复完成事件、按时完成样本、临近截止、逾期龄分桶、陈旧任务、当前阻塞龄和状态/事件不一致数。
- 个人时间统计及 Team/Project Scope 时间统计 fixture 的 19 个业务结果字段均与独立 Python 计算值逐项比较；另在阻塞龄状态/事件夹具中对个人、Team、Project 三个 Scope 完整结果进行复算。上海自然日截止时间使用 `zoneinfo.ZoneInfo("Asia/Shanghai")` 计算。
- Product Core #51978166802 对个人 Scope 初版 success；扩展后的个人/Team/Project 参考复算由 Product Core #51979925456 对 SHA `416b49f943ce45761f772b72a8fe8de666b030b5` 完整 success。日志确认个人、团队、项目时间统计和当前阻塞龄测试均通过。
- 关闭个人/Team/Project Scope 合成 fixture 的独立复算子项；真实业务数据人工复算仍待完成，远程 D1/生产容量仍受 BLK-005 授权门禁。


## 2026-12-27 统计 API 窗口解析器边界单测（Product Core / Worker 双轨通过）

- 产品代码 SHA：`ea13507e442ec927efb69ba852b89d3727776d4f`。
- Product Core [#52109823653](https://github.com/yitao2/tasks-manager/actions/runs/52109823653) 与 Product Worker [#52109826059](https://github.com/yitao2/tasks-manager/actions/runs/52109826059) 均完整 success。
- API 窗口解析器新增单测覆盖：默认最近 30 天；快捷 7/30/90 天；自定义 365 天接受、366 天拒绝；开始/结束日期缺失；自定义日期与快捷天数混用；不支持的快捷值；无效公历日期。
- 本轮只补齐请求参数解析边界测试，不改变统计 SQL、业务时区或指标公式。BLK-016 实现与自动化验收关闭；真实匿名业务样本双人复算和远程 D1 容量仍分别等待样本审批/单次远程授权。
