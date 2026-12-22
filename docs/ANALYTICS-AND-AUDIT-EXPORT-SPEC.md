# TeamWork 统计与审计 CSV 导出 Spec

> 版本：0.1.0
> 日期：2026-12-19
> 状态：统计 CSV / 审计 API 与 UI 已实现；个人/团队/项目 CSV 与审计 CSV 的真实 Chromium 下载 E2E 在 Worker Run 50787088635 通过
> 对照：产品主计划 ANA-06、ORG-08、API 能力矩阵 Analytics / Audit

## 1. 当前实现基线

正式 Worker 当前已有三个 JSON 统计 API：

- `GET /api/analytics/personal`：当前用户负责/参与且有权读取任务的状态汇总。
- `GET /api/teams/{team_id}/analytics/workload`：授权团队成员当前未完成任务数、预计工时和状态分布。
- `GET /api/projects/{project_id}/analytics/progress`：授权项目任务总量、完成数量、取消数量、预计工时覆盖率及工时加权进度。

底层 SQL 在查询前通过 actor_id、用户状态、团队/项目成员关系与 RBAC Scope 过滤。当前代码已实现：

- 三类统计 CSV：个人、团队工作量、项目进度；与对应 JSON API 复用授权 Scope 和查询语义。
- 审计 JSON 列表与 CSV 导出：使用独立 `audit:read` / `audit:export` 权限、过滤白名单和复合游标。
- 受限 CSV 编码器：UTF-8 BOM、CRLF、RFC 4180 转义、公式注入防护、5,000 行和 10 MiB 上限。
- UI：`/reports` 的个人/团队/项目 CSV 下载入口，以及 `/admin/users` 中的审计列表、筛选和导出入口。

commit `4ab255e` 的 Product Core Run `50453635496` 和 Product Worker Run `50453635477` 已通过：覆盖 workspace/CSV 单测、SQLite 与 RBAC migration、Worker/Wasm/Clippy、Topcoat SSR/API Smoke 和全量本地 D1 migration/ledger。CSV 单测包含 5,000 行与 10 MiB 上限、公式注入和 RFC 4180 转义边界。仍需真实 BusinessApi Session 下的跨 Scope 下载、审计权限隔离和浏览器文件下载 E2E；当前 PR head `48eef03` 后续仅调整 POC smoke，不更改统计/审计实现。

## 2. API 契约

### 2.1 统计 CSV

| 方法 | 路径 | 授权与过滤 | CSV 内容 |
|---|---|---|---|
| GET | `/api/analytics/personal.csv` | BusinessApi Session；复用 personal analytics 相同可见任务范围 | 当前用户个人任务状态汇总，一行 |
| GET | `/api/teams/{team_id}/analytics/workload.csv` | BusinessApi Session；复用 team workload SQL 的 team Scope | 每个有效团队成员一行，含未完成任务数、估算工时和状态分布 |
| GET | `/api/projects/{project_id}/analytics/progress.csv` | BusinessApi Session；复用 project progress SQL 的 Project/Team Scope | 项目当前进度汇总，一行 |

导出与对应页面必须使用同一个查询/授权条件，不得在导出 handler 中重新实现一套较宽松的 RBAC 判断。路径中的 team_id/project_id 是待验证资源标识，不是授权凭据。

### 2.2 审计 JSON 列表与 CSV

| 方法 | 路径 | 授权 | 说明 |
|---|---|---|---|
| GET | `/api/admin/audit` | 全局 `audit:read`（第一版仅 system_admin） | 审计列表，服务端分页、过滤和白名单排序 |
| GET | `/api/admin/audit.csv` | 全局 `audit:export`（第一版仅 system_admin） | 与 JSON 列表相同过滤语义的 CSV 导出 |

`audit:read` 与 `audit:export` 必须是独立权限键，不从 `user:read:all`、`system:admin` 页面可见性或创建账号能力隐式推导；第一版可将它们映射到 system_admin role，但必须在 RBAC migration 中显式写入。

支持的过滤参数：

- `from` / `to`：UTC Unix 毫秒闭开区间 `[from, to)`，必须同时提供或同时省略；`from < to`，最大时间跨度 366 天。
- `actor_id`：审计操作者 ID，正整数。
- `target_type`：固定枚举 `user|session|team|project|task`。
- `target_id`：正整数。
- `action`：从后端允许列表中选择，不能将用户任意字符串直接拼入 SQL。
- `cursor`：稳定复合游标 `created_at + id`，顺序为 `created_at DESC, id DESC`。
- `limit`：默认 100，最大 200；排序字段固定，不接受任意 order-by。

审计列表 JSON 和 CSV 必须复用同一过滤器/查询函数。审计不得支持普通 team manager/project leader 读取跨 Scope 的全局审计数据；以后若产品决定开放 scoped audit，必须单独定义哪些 action、target 和 metadata 对其可见，不能直接放宽到整张 audit_logs。

## 3. CSV 字段定义

### 3.1 个人统计

表头固定：

`user_id,display_name,generated_at,total_task_count,todo_count,in_progress_count,blocked_count,review_count,done_count`

- user_id / display_name 来自当前 Session 对应账号，不接受请求参数指定导出用户。
- generated_at 为导出生成时的 UTC ISO-8601 时间。
- 各状态字段与 `PersonalTaskSummary` 语义完全一致。
- 空结果也输出表头和一行数值为 0 的汇总。

### 3.2 团队工作量

表头固定：

`team_id,team_name,user_id,display_name,generated_at,active_task_count,estimated_minutes,estimated_task_count,todo_count,in_progress_count,blocked_count,review_count`

- 一行对应一个 active team member；没有任务的成员仍输出一行，各计数与预计工时为 0。
- 不导出用户邮箱、账号状态、直属上级、角色、代理授权或无权查看的个人资料。
- 不包含 done/cancelled/archived task 的 active_task_count/estimated_minutes，与当前 SQL 统计口径一致。
- team_name 通过 team_id 的 active team 读取；不得按客户端传入名称写入。

### 3.3 项目进度

表头固定：

`project_id,project_name,team_id,team_name,generated_at,active_task_count,completed_task_count,cancelled_task_count,estimated_task_count,estimated_minutes_total,task_completion_percent,estimate_coverage_percent,weighted_progress_percent,is_partial_estimate`

- 指标公式及 nullable 语义与 `ProjectProgressSummary` 完全一致。
- 百分比保留 2 位小数；无有效分母的 NULL 字段输出空单元格，不转换成 0。
- project/team 名称由服务端在授权查询中读取，不使用客户端名称。

### 3.4 审计记录

表头固定：

`audit_id,created_at,actor_id,actor_name,action,target_type,target_id,summary,metadata_json`

- 只导出 `audit_logs` 记录及经过白名单脱敏的 metadata。
- 允许输出 summary 和 metadata 中必要的业务字段；必须剔除 credential、password、password_hash、token、token_hash、cookie、authorization、secret 等敏感键，即使历史错误代码曾将其写入 metadata。
- 当前 schema 禁止日志记录密码/Token；导出脱敏仍作为纵深防御，不能代替写入侧禁止记录。
- 不导出数据库内部路径、运行环境变量、原始请求头或任意请求体。
- actor_name 通过 users 外键 join 读取；若历史 actor 已不可用，保留 actor_id，名称为空。

## 4. CSV 编码与内容安全

所有导出统一采用：

- UTF-8 with BOM，兼容常用桌面表格软件的中文显示。
- CRLF 行结束符。
- 固定表头、固定列顺序、固定字段类型，不由客户端决定字段名或 SQL 列。
- RFC 4180 风格转义：包含逗号、双引号、CR 或 LF 的字段必须整体加双引号；字段内部双引号写成两个双引号。
- 对来自用户或数据库文本的字符串单元格执行 CSV Formula Injection 防护：跳过开头 ASCII 空白/控制字符后，第一个有效字符为 `=`、`+`、`-`、`@` 时，在字段最前添加单引号作为文本标记，再执行 CSV 引号转义。仅对文本字段执行；可信数值字段不能误处理负数。
- Unicode 采用 UTF-8 原样输出；禁止截断 UTF-8 code point。
- 日期时间以 UTC ISO-8601 输出；百分比固定精度；布尔输出 `true/false`。

禁止使用字符串拼接构造 SQL；过滤条件必须参数化。CSV 编码器必须将 formula neutralization 与 CSV quote escaping 作为两个独立步骤，并对包含首尾空白、制表符、换行、双引号和中文的值建立表驱动测试。

## 5. 文件响应与资源限制

- Content-Type：`text/csv; charset=utf-8; header=present`。
- Content-Disposition 使用服务端生成的固定安全文件名，例如 `team-workload-42-20261219.csv`；RFC 5987 filename* 与 ASCII fallback 均不得拼入未经清洗的用户输入。
- `Cache-Control: private, no-store`；`X-Content-Type-Options: nosniff`。
- 文件名不包含用户名、邮箱、任务标题或其他不必要个人信息。
- 第一版同步导出上限：每次最多 5,000 条明细记录，序列化后最多 10 MiB；超过任一上限应返回稳定 `export_too_large`（HTTP 413），不返回看似完整的部分文件。
- 个人/项目汇总记录固定为 1 行；团队导出按成员记录计数；审计导出按审计行计数。
- 任何查询都必须在数据库层应用 Scope、过滤、排序与 limit；禁止先读取全表、再由 Worker 或浏览器内存过滤。
- 预估结果超过上限时，使用 `MAX+1` 行检查或等价的受控查询判断超限；不得无限读取 D1 结果。
- 第一版不创建 R2 文件、后台导出队列或付费资源；如将来需要超大导出，需单独设计异步任务、过期下载链接、访问审计和文件清理。

## 6. 权限与数据泄露边界

- 统计 CSV 与页面一一对应：同一个 Session、同一个资源 scope、同一条授权 SQL；越权资源按页面既有语义返回拒绝/404，不允许导出空文件以外的跨 scope 内容。
- 对 project workload 不能只校验 project membership；必须延续当前任务查询要求的 team + project membership 和 project role。
- 个人报表只能导出当前 Session 用户的数据；忽略/拒绝 `user_id`、`actor_id` 等客户端尝试指定其他主体的参数。
- 审计 list/export 第一版仅系统管理员；普通团队/项目角色不能浏览公司级用户、Session 和管理操作审计。
- 所有导出必须通过 BusinessApi Session 和 Origin/CSRF 规则（GET 不得触发服务端状态变更），记录 `audit.exported` 审计事件；导出审计记录时应在查询快照之外记录新的 export event，避免将当前事件写入和查询放在一个循环中导致重复自包含。
- 导出事件只记录 actor、export_type、scope、过滤器摘要、record_count、created_at；不得保存完整 CSV 内容或敏感查询数据。

## 7. 测试门禁

1. 三类统计 CSV 与对应 JSON API 返回相同指标与统计口径。
2. personal 导出忽略伪造 user_id；team/project 导出覆盖管理员、有效团队/项目成员、跨 Scope 用户、失效成员、inactive resource。
3. 不可通过 query 参数扩大 Scope；导出结果中不得含授权范围外 user/task/project。
4. 审计 list/export 必须验证仅显式 `audit:read` / `audit:export`；普通用户与非全局管理员拒绝。
5. from/to 的缺失配对、反向范围、366 天边界、非法 action/target_type、cursor 不匹配和 limit 上限。
6. CSV 公式注入：`=1+1`、`+cmd`、`-cmd`、`@SUM(...)`、前置空格/Tab/CR/LF 的 payload 必须作为文本打开。
7. RFC CSV 转义：逗号、双引号、换行、CRLF、中文、空字符串、NULL、负数可信 numeric 值。
8. 最大 5,000 条和 10 MiB 边界；超过时 HTTP 413 且不返回部分文件。
9. Content-Type、BOM、CRLF、Content-Disposition 安全文件名、Cache-Control、nosniff。
10. 导出失败不产生成功审计；成功导出有 audit.exported，审计写失败时按定义不得返回成功状态。
11. 大结果集查询确认在 SQL 端限制，不能出现无界 `all()` 拉全表。
12. 导出 endpoint 完成浏览器 E2E：下载文件可打开、非管理员不能导出、跨团队/项目数据不泄露。

## 8. 实施拆分与当前实现映射

1. [x] 新增显式 `audit:read`、`audit:export` permissions 和 RBAC role mapping。
2. [x] 复用 Analytics 查询和资源 Scope 过滤，JSON 与 CSV handler 保持相同授权语义。
3. [x] 新增 typed CSV encoder：公式防护、RFC 4180 quoting、UTF-8 BOM、CRLF 和字段白名单。
4. [x] 新增 3 个 Analytics CSV route，输入经过校验后执行参数化 SQL。
5. [x] 新增 Audit list query/API 与 Audit CSV route，支持复合游标和 filter allowlist。
6. [x] 在导出成功路径追加 `audit.exported` 事件，并扩展 `audit_logs` action CHECK migration。
7. [x] Rust CSV encoder 单测、SQLite Scope/migration tests、Worker HTTP/SSR Smoke 和 5,000/10 MiB 容量边界已在 commit `4ab255e` 的 Product Core / Worker CI 通过；真实 Session E2E 继续单独跟踪。
8. [x] commit `4ab255e` 的 Rustfmt、workspace tests、Clippy 和 Worker Wasm 门禁已通过；后续 Rust 变更仍必须重复执行，远程部署另行授权。

## 9. 当前验收边界

BLK-030 的核心实现、自动化测试、Product Core / Worker CI 和本地 D1 migration 已在 commit `4ab255e` 通过；剩余真实 Session 权限隔离与浏览器文件下载 E2E。当前 PR head `48eef03` 尚无新 Actions run，但未修改统计/审计实现。系统设置与备份恢复由 BLK-031 单独跟踪；真实 Age 密码学、完整业务数据恢复及异地密文存储不由本地合成恢复测试替代。


## 10. 当前验收状态校准（2026-12-22）

本节覆盖此前“真实 Session 权限隔离与浏览器文件下载 E2E 待完成”的历史状态。Product Worker Run 50787088635 已通过个人/团队/项目 CSV 和管理员审计 CSV 的本地真实 Chromium 下载旅程，校验文件名、UTF-8 BOM、列顺序、数据行、敏感字段脱敏及 audit.exported 事件。该验收使用本地 Wrangler + 合成 Session，不等于生产员工数据或 20–100 人远程容量测试。
