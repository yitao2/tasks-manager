# TeamWork 进度统计与分析 Spec

> 版本：0.1.0
> 日期：2026-12-17
> 状态（2026-12-27）：个人/团队/项目时间统计 API、日/周/月趋势、CSV、逾期龄、临近截止、7×24h 陈旧任务、当前阻塞原因、当前阻塞龄及状态/事件不一致计数均已接入；Asia/Shanghai 与统计窗口口径已冻结。Product Core #52109823653 与 Product Worker #52109826059 对产品代码 SHA `ea13507e442ec927efb69ba852b89d3727776d4f` 双轨通过，包含统计窗口解析器边界单测、Core SQL/EXPLAIN、Chromium、CSV/JSON、部分失败 UI、无 Scope 空状态和本地 D1 专项。个人/Team/Project Scope 的 19 项时间统计结果已有独立 Python 参考计算对照产品 SQL。真实业务数据人工复算、远程 D1 容量仍未完成。
> 依据：`docs/TASK-PROJECT-DOMAIN-SPEC.md`

## 1. 统计原则

1. 统计服务端按用户权限 scope 过滤，不允许前端提交任意 team_id/project_id 读取数据。
2. 当前状态指标读取 tasks 当前值；历史趋势和周期完成指标读取追加式 task_events。
3. cancelled 与 archived 任务不计入正常工作量/完成率；必要时可单独展示取消数量。
4. 不使用任务数量直接推导员工绩效或生成默认排名。
5. 所有统计周期统一使用已冻结的业务时区 Asia/Shanghai；事件时间统一存储 UTC instant。
6. 不以未验证的估算值冒充精确指标；工时覆盖率必须同时展示。

## 2. 个人工作台

给定当前用户 U，默认统计范围为 U 有权查看且作为 assignee 或 collaborator 的任务。

| 指标 | 定义 |
|---|---|
| 待处理 | status=todo 的任务数 |
| 进行中 | status=in_progress 的任务数 |
| 阻塞中 | status=blocked 的任务数 |
| 待验收 | status=review 的任务数 |
| 已完成 | 当前 status=done 的任务数 |
| 已逾期 | due_date 早于业务时区当前日期，且 status 不属于 done/cancelled 的任务数 |
| 近期完成 | 选定周期内首次进入 done 的任务数；另行显示重复完成事件数 |

任务详情仍显示当前 due_date 与 original_due_date，避免只给统计数字。

## 3. 团队视图

在授权 team scope 内展示：
- 各状态任务数量。
- 当前逾期数及逾期天数分布。
- 本周/月新增任务数（按 task.created 事件）。
- 本周/月首次完成任务数（按首次 task.completed 事件）。
- 阻塞任务数、阻塞持续时间分布。
- 每位成员当前负责任务数量和预计工时总量。

成员工作负载只作为资源协调信息，不构成绩效评分。默认不按完成数量排名。

## 4. 项目进度

项目任务范围必须同时满足项目成员/项目权限与团队数据 scope 规则。

### 4.1 当前任务数进度

`当前完成比例 = 当前 done 任务数 / (todo + in_progress + blocked + review + done 任务数)`

- cancelled 不进入分母。
- 分母为 0 时返回 null/“暂无任务”，不能显示 0%。
- 该指标按任务数量计算，标签必须注明“任务数口径”。

### 4.2 工时加权进度

当任务均有 estimate_minutes：

`工时加权进度 = Σ(estimate_minutes × progress) / Σ(estimate_minutes)`

- estimate_minutes 必须为正整数。
- 工时加权分母为 0 时返回 null；有效任务数为 0 时任务数完成比例和工时覆盖率均返回 null。
- 显示估算工时覆盖率：有 estimate_minutes 的有效任务数 / 全部有效任务数。
- 只要有有效任务缺少估算工时，必须标记“部分工时估算”；不能把已估算任务加权值包装成完整项目精确进度。领域汇总结果同时返回有效任务数、已完成数、已估算数、任务数完成百分比、工时覆盖率、工时加权进度和部分估算标记。
- 可同时展示任务数口径，避免两种指标被混淆。

### 4.3 项目风险

- 逾期未完成任务及逾期龄分布。
- 临近截止日期且未完成任务。
- 阻塞中的任务及阻塞时长。
- 任务截止日期被修改的次数与最近延期事件。
- 项目整体截止日期与任务 due_date 的偏差。

第一版不计算预测完成日期，也不自动推断项目失败风险等级。

### 4.4 V1 风险统计默认窗口

- **临近截止：** 从上海业务日期“今天”起，至未来第 2 个自然日结束（共 3 个自然日，包含今天）；仅统计未完成且有 due_date 的任务。API/页面必须显示该窗口，不得只显示“即将到期”而隐藏阈值。
- **逾期龄：** 按当前上海业务日期减去 due_date 的自然日差分桶：1–3 天、4–7 天、8–14 天、15–30 天、31 天及以上。仅统计未完成且 due_date 早于今天的任务。
- **已完成/已取消/已归档：** 不进入临近截止和当前逾期龄分布。
- **指标语义：** 这些是任务风险清单/分布，不是员工绩效分数；不得据此自动排名或推断个人绩效。
- 上述值是 V1 展示默认值，不改变任务状态机，也不自动触发站内通知；自动提醒属于 M6。

### 4.5 长期未更新任务

- V1 默认将超过 7×24 小时没有任务更新的未完成任务标记为“超过 7 天未更新”。
- 使用当前 UTC Unix 毫秒时钟与 tasks.updated_at 比较精确时长，不以自然日/浏览器时区计算。
- 只统计未归档且状态不是 done/cancelled 的任务；更新任务进度、状态、负责人、截止日期等正式字段后 updated_at 应刷新。
- 该指标是工作跟进提示，不代表员工绩效或任务质量判断；V1 不自动发送通知。

### 4.6 当前阻塞原因分布

- 只统计当前 status=blocked 且未归档的任务。
- 每个任务取 task_updates 中按 created_at DESC、id DESC 排序的最新进展记录；blocker 为空或没有进展记录时归入“未填写”。
- 按阻塞原因文本聚合任务数，最多返回前 10 个原因；Team/Project 必须在 SQL 层重新应用当前 Scope。
- 该分布描述当前阻塞状态，不代表历史所有阻塞区间；历史阻塞时长仍由 task.blocked/task.unblocked 事件配对计算。

### 4.7 当前阻塞龄分布

- 以每个未归档且 status=blocked 的任务最近一次 task.blocked 事件为起点，使用当前 UTC Unix 毫秒时钟计算持续时长。
- V1 分桶：不足 1 天、1–3 天、4–7 天、8–14 天、15 天及以上。
- 只将最近状态事件为 task.blocked 的任务纳入分布；任务表 status 与事件末态不一致、缺少对应事件时计入独立数据异常计数，不静默归入任一龄桶。
- 该指标是当前阻塞快照，不受所选历史统计窗口裁切；历史阻塞累计时长仍按所选窗口 [start,end) 配对计算。




## 5. 时间趋势与完成口径

### 5.1 新增任务

按 task.created 事件的 created_at 统计；使用事件时间而不是当前任务 created_at 的可变副本。

### 5.2 首次完成

- 每个 task 第一次进入 done 时写入 `task.completed_first` 事件。
- 周期首次完成量按该事件时间统计，每个 task 在生命周期内最多一条。
- 重新打开后再次进入 done，写入 `task.completed_again`，不覆盖首次完成事件。
- 当前完成数仍以 tasks.status=done 计算。

### 5.3 按时完成率

分母：统计周期内首次进入 done 且创建时存在 original_due_date 的任务数。

分子：上述任务中，首次完成时间不晚于 original_due_date 当日业务时区结束时间的任务数。

`按时完成率 = 分子 / 分母`

- 无 original_due_date 的任务不进入分母。
- cancelled 不进入分子/分母。
- 重新打开后再次完成不改变首次按时完成结果；重复完成次数另行统计。
- 分母为 0 时返回 null/“暂无可计算样本”，不能返回 0%。

## 6. 阻塞时长

- 进入 blocked 时写入 `task.blocked` 事件。
- 离开 blocked 时写入 `task.unblocked` 事件。
- 每个 blocked 事件必须与后续 unblocked 事件按 task_id 和时间顺序配对。
- 当前仍处于 blocked 的任务以统计截止时刻作为区间结束。
- 累计阻塞时长为所有区间秒数之和。领域层计算函数以 UTC Unix 毫秒输入并返回毫秒，服务层展示时再按统一规则转换为秒/分钟。
- 无法配对、同一任务重复进入 blocked、事件乱序、混入其他任务事件或统计截止时间早于最后事件的数据应标记为数据质量异常，不静默忽略。

## 7. 事件契约

最少事件类型：
- task.created
- task.assigned
- task.status_changed
- task.progress_updated
- task.due_date_changed
- task.completed_first
- task.completed_again
- task.reopened
- task.blocked
- task.unblocked
- task.archived
- task.cancelled

事件写入应包含 actor_id、task_id、created_at；字段变化事件还应包含 field_name、old_value、new_value 和必要 reason。事件追加写入，不允许修改/删除。

## 8. 查询与性能

- 默认按团队/项目和时间窗口过滤，避免全表扫描。
- 当前状态视图使用 tasks(team_id,status,due_date)、tasks(assignee_id,status,due_date)、tasks(project_id,status) 索引。
- 时间线使用 task_events(task_id,created_at)。
- 时间窗口统计/趋势使用 `task_events(created_at, task_id, event_type)` 覆盖索引；阻塞区间按任务读取仍使用 `task_events(task_id, created_at)`。两者均通过 SQLite `EXPLAIN QUERY PLAN` 回归验证。
- 所有查询都要带授权 scope；不能先读取全公司事件再在应用层过滤。
- 第一版先用 D1 SQL 聚合，不创建快照表或后台统计任务；实际查询瓶颈出现后再考虑缓存/快照。
- Cloudflare D1 Free 有每日 rows_read/rows_written 限额，且单个数据库单线程执行；性能验收必须记录 D1 meta.duration、meta.rows_read、meta.rows_written，不能只看 Worker 响应时间。当前限额与容量矩阵见 `docs/CLOUDFLARE-FREE-CAPACITY-PLAN.md`。
- metrics、trend、blocked reasons、blocked events 四条只读查询已合并为一次 D1 `batch()`，每个统计 API 的 D1 invocation query 从 4 次降为 1 次；结果按 batch statement 顺序解析，并保留每条 statement 的 D1 meta。

## 9. 独立测试验收

- 状态数量按当前状态计算，review 不算 done。
- cancelled/archived 不计入正常完成率。
- 分母为 0 返回 null。
- 新增量按 task.created 事件时间计算。
- 首次完成与重复完成分开统计。
- 重新打开不覆盖首次完成时间。
- 无截止日期任务不进入按时完成率分母。
- 按时边界按业务时区日末精确判断。
- 阻塞区间配对、仍阻塞区间、异常事件顺序均有测试。
- 工时加权值、估算覆盖率、部分估算标签正确。
- 跨团队/项目权限过滤在 SQL 层生效。
- 日/月边界与夏令时切换（若公司时区适用）测试。

## 10. 已冻结口径与剩余产品定义

- BLK-016 的业务时区、日期边界、自然周起点、趋势默认窗口和最大查询范围已于 2026-12-25 冻结，具体规则见本文末尾“业务时区与趋势窗口规范”。这些规则不再是用户决策阻塞。
- 临近截止默认窗口、逾期龄分桶和长期未更新阈值已在 2026-12-26 的 V1 风险统计规范中冻结，分别为未来 3 个上海自然日（含今天）、逾期龄 1–3/4–7/8–14/15–30/31+ 天、超过 7×24 小时未更新。
- task.completed_first / task.completed_again 的事件生成规则由服务层保证，并由唯一约束防重复；实现及数据回归仍需覆盖。


## 11. 正式 Worker 当前实现状态（2026-12-18）

已接入正式 Worker 的三个统计入口：
- `GET /api/analytics/personal`：当前用户负责或参与且有权读取的任务状态汇总。
- `GET /api/teams/{team_id}/analytics/workload`：授权团队成员的未完成任务数量、状态分布和预计工时。
- `GET /api/projects/{project_id}/analytics/progress`：项目任务数量完成比例、工时覆盖率和工时加权进度。

以上查询在 SQL 层执行当前用户、成员关系和 RBAC scope 过滤。逾期统计、业务日历窗口、完成趋势、按时完成率和阻塞时长 API 仍属于待实现范围；现在必须按本文已冻结的 Asia/Shanghai 与窗口规则实现，不得使用服务器 UTC 日期、浏览器本地时区或操作者所在地代替公司业务时区。


## 12. 最新 CI 证据（2026-12-18）

- Product Core Run `50259830379`：success。
- Rustfmt Auto Fix Run `50259830455`：success。
- Product Worker Run `50259830469`：success，包含正式 Worker Wasm、Clippy、Topcoat artifact、0001–0009 D1 migrations 与 ledger。
- 本记录形成于口径冻结之前，仅作为当时的历史 CI 快照；自 2026-12-25 起，时间敏感指标应按本文冻结规则继续实现，不再等待时区/窗口决策。


## 13. 当前统计与导出验收状态（历史快照，2026-12-22）

> 本节记录 2026-12-22 时的状态；其中“业务时区尚未冻结”的描述已被 2026-12-25 的用户决策覆盖。

- 当时产品统计 API 已接入个人状态汇总、团队成员工作量和项目进度；个人/团队/项目 CSV 导出入口已在 /reports 实现。
- Product Core Run 50783188081 成功；Product Worker Run 50787088635 22/22 步骤成功。
- Playwright 浏览器在本地 Worker Session 下实际下载个人、团队、项目三类 CSV，校验文件名、UTF-8 BOM、稳定列顺序和数据行；审计 CSV 下载另由 BLK-030 验收。
- 100 个合成用户并发 Session 本地 smoke 通过；这不是 Workers Free 远程容量、CPU 或 KDF 测试。
- 当时逾期、完成趋势、按时完成率、阻塞时长仍未实现；不得以运行环境 UTC、操作者所在地或浏览器本地时区代替公司业务时区。

## 2026-12-25 业务时区与趋势窗口规范（BLK-016，用户确认）

### 统计时间基准

- 唯一业务时区：IANA Asia/Shanghai。
- 数据库事件时间戳继续存储 UTC instants；禁止持久化无时区本地时间。
- “今日”从上海当地 00:00 开始；日期归属、按时完成截止日、逾期判断均使用上海自然日。
- 自然周从星期一开始；月/年按上海本地日历周期划分。
- 区间查询统一为左闭右开 [start_instant, end_instant)。若用户选择包含结束日期的日期范围，排他结束点为结束日期下一天的上海当地 00:00，再转换为 UTC。
- 每个日/周/月 bucket 先确定上海本地日历边界，再转换为 UTC instants；不得使用 Worker isolate、浏览器或 CI runner 的本地时区。

### 默认窗口与限制

- 默认窗口：最近 30 个上海自然日（包含当前业务日期）。
- 快捷窗口：最近 7、30、90 个上海自然日。
- 最大查询跨度：365 个上海自然日；超过必须以稳定错误码拒绝，不得静默截断。
- API、页面和 CSV 必须复用同一窗口解析器，避免指标之间使用不同时间口径。

### 指标计算要求

- 当前逾期：due_date 早于上海当前日期且任务状态不是 done/cancelled。
- 按时完成：首次完成事件时间早于下一自然日上海 00:00 的排他边界；禁止使用数据库服务器本地时区拼接时间。
- 新增/首次完成趋势按 event timestamp 归入上海本地日历 bucket；重新打开后的重复完成单独统计。
- 阻塞时长仍以 UTC instant 计算差值，显示分组可按上海自然日归属。



## 2026-12-25 当前实现校准（覆盖 2026-12-22 以前的待实现快照）

### 已接入的 API
- `GET /api/analytics/personal/time`
- `GET /api/teams/{team_id}/analytics/time`
- `GET /api/projects/{project_id}/analytics/time`
- `GET /api/analytics/personal/time.csv`
- `GET /api/teams/{team_id}/analytics/time.csv`
- `GET /api/projects/{project_id}/analytics/time.csv`

### 当前计算口径
- 全部时间窗使用已冻结的 `Asia/Shanghai` 自然日；时间戳以 UTC 存储/比较，窗口左闭右开。
- 默认 30 天，支持 7/30/90 天快捷，查询最大跨度受既有 365 天校验限制。
- 趋势粒度支持 day/week/month；周桶以周一开始；趋势查询会为无事件周期返回零值桶。
- 时间汇总当前包含：逾期任务数、窗口新增数、首次完成数、重复完成次数、按时完成样本数/完成数/百分比、累计阻塞时长。
- Team/Project 统计在 SQL 内重新校验有效成员和 RBAC Scope。未授权范围返回拒绝，不产生范围计数和趋势桶。
- CSV 使用与 JSON 相同的内部查询函数、窗口、授权和趋势结果，包含汇总行及趋势行；写入 `audit.exported` 审计事件，受导出行数上限保护。

### UI 与质量证据
- `/reports` 支持 7/30/90 天和 day/week/month 选择；个人、团队、项目卡片展示时间摘要与趋势；提供三种时间统计 CSV 下载。
- Product Core #51763860525 对产品代码 SHA `fcf11d5` 全量通过，包含 Rustfmt、Rust tests、Clippy、依赖审计和 D1 analytics SQL 检查。
- Product Worker Run [#51875602489](https://github.com/yitao2/tasks-manager/actions/runs/51875602489) 已全量 success，覆盖风险统计、阻塞原因/龄 JSON、CSV、报表 Chromium、D1 migrations、SSR 与相关任务/权限 smoke。

### 已完成项与仍开放的验收边界
- 逾期龄分布、临近截止风险、7×24h 陈旧任务、当前阻塞原因和阻塞龄均已进入 SQL/API/JSON/CSV/UI，并有 Core/Worker/Chromium 证据。
- created/first completion/repeated completion/block/unblock 真实 Worker API 事件链路及顺序配对已由 #51905962967、#51976032205 验收通过。
- D1 索引/EXPLAIN、30/365 天本地 profile、dense/sparse task-list 和 20/50/100 用户本地并发验收已通过；本地基准不可外推 Cloudflare 生产容量。
- 当前完整 Worker SSR/Chromium 与 D1 回归由 Product Worker #51976032205 通过。
- 仍开放：BLK-005 远程 D1 rows_read/duration/CPU/队列测量；使用真实业务数据的独立人工复算；生产员工 UAT。



## 2026-12-26 风险统计实现增补（已由后续 Worker 全量验收覆盖）

- 个人/团队/项目时间统计新增 `due_soon_task_count`，范围为今天至未来第 2 个上海自然日，含今天共 3 个自然日。
- 新增逾期龄桶：1–3、4–7、8–14、15–30、31 天及以上；done/cancelled/archived 不计入。
- 新增 `stale_task_count`：未归档且未完成任务超过 7×24 小时没有更新，按 UTC 毫秒时钟比较 tasks.updated_at。
- JSON、CSV、`/reports` 页面共用同一查询结果；Team/Project 仍在 SQL 层执行 scope 约束。
- 新增 D1 migration `0024_task_event_analytics_range_idx.sql`，时间窗口 metrics/trends 使用 `idx_task_events_created_task_type`；阻塞区间查询继续使用 `idx_task_events_task_created`。
- Product Core Run [#51872131528](https://github.com/yitao2/tasks-manager/actions/runs/51872131528) 与 Product Worker Run [#51872135934](https://github.com/yitao2/tasks-manager/actions/runs/51872135934) 正在执行当前代码的 SQL/EXPLAIN、Rustfmt/Wasm、Worker/Chromium/CSV 验收。未完成前不关闭测试状态。


## 2026-12-26 阻塞原因聚合实现增补（已由后续 Worker 全量验收覆盖）

- 新增个人/团队/项目当前阻塞原因分布查询，取每个阻塞任务最新一条进展记录的 blocker；缺失归类为“未填写”，最多返回前 10 个原因。
- 复用 migration 0003 已建立的 `idx_task_updates_task_created_id`，按 task_id + created_at DESC + id DESC 读取最新进展记录，无需重复建索引。
- JSON、CSV 新增 blocked_reason_breakdown/blocked_reason 行，个人/团队/项目报表增加阻塞原因表格。
- SQLite 测试覆盖最新记录优先、空原因归类、跨 Team/Project Scope 拒绝和查询计划索引选择；Worker Chromium smoke 验证 JSON/CSV/UI。
- Product Worker 当前仍需对这些新增查询和 UI 执行完整 D1/SSR/Chromium 验收。


## 阻塞区间投影与一致性

- `task_blocked_intervals` 是由 `task_events` 触发器在同一事务内维护的查询投影；事件仍是审计事实源。
- migration 0027 会先校验历史 blocked/unblocked 序列，发现首事件 unblocked、重复 blocked/unblocked 或时间倒序时 fail closed，不静默回填错误区间。
- 数据库触发器保证进入 blocked 时创建唯一 open interval，离开 blocked 时关闭该 interval；任务从 blocked 转到任意非 blocked 状态都会生成 `task.unblocked`。
- 统计窗口与 open interval 相交时，时长从 `MAX(started_at, window_start)` 开始计算；closed interval 按 `[window_start, window_end)` 裁剪。
- 在该数据库约束下，API 保留 `invalid_event_sequence_count` 字段并返回 0；历史异常由 migration guard 阻止进入新 schema。


## 2026-12-27 当前统计自动化验收校准

- Product Worker [#52032040106](https://github.com/yitao2/tasks-manager/actions/runs/52032040106) Step 39 `Verify time-sensitive analytics SQL, Shanghai date boundaries and scope` 对精确 SHA `5b4c83cab8a0ddfea613f933e0685b9f02c40437` 通过；该轮同时通过完整 Worker 回归、SSR/Chromium、D1 专项与 migrations/ledger。
- BLK-016 的业务时区、时间窗口、个人/Team/Project 时间指标及 SQL Scope 自动化验收已关闭。此前 Product Core #51979925456 的 19 项独立 Python 参考复算、Product Core #51981103018 的样本校验器 9 项单测，以及 Product Worker #51947711299/#51948408552 的 CSV/JSON summary 一致性/百分比容差证据继续有效。
- 仍未完成的是获批真实匿名业务样本的第二人复算与远程 D1 容量验证；二者分别由真实样本授权流程和 BLK-005 管理，不应与 BLK-016 实现验收混为一谈。


## 2026-12-27 当前时间统计验收复核

- Product Worker [#52108002406](https://github.com/yitao2/tasks-manager/actions/runs/52108002406) 的 D1 专项步骤 `Verify time-sensitive analytics SQL, Shanghai date boundaries and scope` 通过；同轮完成 fresh migrations/ledger 与 SSR/Chromium 全量验收。
- 当前 `BusinessWindow` 实现使用 Asia/Shanghai 业务日期、当地零点转换为 UTC、左闭右开区间；API 默认 30 天、快捷 7/30/90 天、自定义日期最多 365 天；趋势粒度支持 day/week/month，周桶以周一开始。
- BLK-016 决策与实现验收均已关闭。真实匿名业务样本的第二人复算和远程 D1 容量测量仍是独立待办，不应回退为“时区/窗口待决策”。


## 2026-12-27 API 窗口解析器边界单测补齐

- `analytics_api.rs` 的 `resolve_personal_temporal_window` 新增直接单测：默认 30 天、7/30/90 快捷窗口、自定义 365 天接受、366 天拒绝、日期参数不完整/混用、非支持快捷值和非法日期拒绝。
- Product Core [#52109823653](https://github.com/yitao2/tasks-manager/actions/runs/52109823653) 与 Product Worker [#52109826059](https://github.com/yitao2/tasks-manager/actions/runs/52109826059) 均对 SHA `ea13507e442ec927efb69ba852b89d3727776d4f` 完整 success；Auth Benchmark POC [#52109828206](https://github.com/yitao2/tasks-manager/actions/runs/52109828206) 的本地 PBKDF2 Web Crypto 向量/Wasm 也通过。
- 这补齐 API 参数解析边界的自动化证据，不改变已冻结的 Asia/Shanghai 业务规则。真实匿名业务样本复算仍待批准样本与第二人复核。
