# 我的任务列表截止日期筛选 Spec

> 版本：0.1.0
> 日期：2026-12-19
> 状态：实现完成，Product Core / Worker CI 已在 commit `4ab255e` 验收通过；BLK-032 已关闭
> 对照：产品主计划 `/my-tasks` —— 状态/优先级/截止日期筛选与稳定分页

## 1. 实现状态与当前行为

本 Spec 定义的截止日期筛选已实现并通过产品核心与正式 Worker CI（commit `4ab255e`；Product Core Run `50453635496`、Product Worker Run `50453635477`）。

- `TaskListQueryBody` 接收 `due_date_from` / `due_date_to` 两个独立可选字段。
- Handler 在查询前校验真实公历日期、空字符串规范化和 from <= to；非法输入返回稳定 400，不执行 D1 查询。
- `task_list.sql` 使用固定参数位 `?11` / `?12` 作闭区间过滤，并保留现有 RBAC Scope、mine_only、priority、状态和复合游标条件。
- 列表工具栏有两个 date input、清除操作及 NULL 截止日期提示；日期变更清除游标并由现有 request-version/pending-refresh 机制保护。
- Rust 单元测试、SQLite/Python 组合查询测试和 UI Smoke 断言已提交；Product Core 完整工作区与迁移测试以及 Product Worker Smoke 已在 commit `4ab255e` 通过。

当前 PR head `48eef03` 后续只修改 POC Session smoke 探针与 README，没有修改本功能代码。真实员工 Session 下的全流程浏览器验收仍属于认证 E2E 发布门禁，不再作为 BLK-032 的未实现事项。

## 2. API 契约

为 `POST /api/tasks/query` 增加两个独立可选字段：

| 字段 | 类型 | 语义 |
|---|---|---|
| `due_date_from` | `Option<String>` | 截止日期下界，闭区间，格式必须为真实有效的 `YYYY-MM-DD` |
| `due_date_to` | `Option<String>` | 截止日期上界，闭区间，格式必须为真实有效的 `YYYY-MM-DD` |

两端允许独立省略：
- 两端均省略：不增加 due_date 谓词，保持现有列表查询结果。
- 仅 from：包含 `due_date >= due_date_from) 的任务。
- 仅 to：包含 `due_date <= due_date_to) 的任务。
- 两端都有：包含 `due_date_from <= due_date <= due_date_to) 的任务。

任何过滤边界生效时，`due_date IS NULL` 的任务不匹配。该语义必须在 UI 帮助提示和测试中明确，避免用户误以为无截止日期任务仍在结果中。

### 2.1 服务端验证

- 必须先校验固定长度与分隔符，再校验公历日期真实存在；不可仅用正则接受 `2026-02-31`。
- 年份采用项目日期数据既有支持范围；在范围之外使用稳定 400 `invalid_due_date_filter`。
- from/to 均存在时要求 `from <= to`；反向范围返回稳定 400 `invalid_due_date_range`。
- 字段只接受 ASCII 数字和连字符的规范表示，拒绝前后空格、时间/时区后缀、斜线和非规范格式；前端浏览器输入不构成服务端验证。
- 空字符串应规范化为 None，不能把空字符串绑定到 SQL 并产生难以预测的字典序行为。
- 所有验证应发生在数据库查询前；非法输入不触发 D1 请求。

## 3. SQL 与参数绑定

在现有 SQL 参数尾部追加两个可空 bound values，避免重排现有绑定位置：

- 现有 10 个参数顺序保持不变。
- `?11`：due_date_from。
- `?12`：due_date_to。

新增条件使用参数化 SQL：

```sql
AND (?11 IS NULL OR t.due_date >= ?11)
AND (?12 IS NULL OR t.due_date <= ?12)
```

不得拼接 SQL 或在 Worker 内存中过滤。由于存储格式固定为经过服务端验证的 ISO 日期 `YYYY-MM-DD`，其字典序与日期顺序一致。

所有现有条件继续组合：
- 当前 Session actor 必须 active。
- `mine_only` 仍为 `assignee_id = actor OR creator_id = actor)。
- team/project/assignee/status/priority 条件继续生效。
- 全局管理员、team scope、project scope 授权子句保持不变。
- 复合游标 `updated_at DESC, id DESC` 与筛选条件在同一 SQL 查询执行；改变任何筛选值时必须清空旧游标。

## 4. UI 交互

在 `/my-tasks` 工具栏中，位于状态和优先级筛选旁增加：
- “截止日期从” date input。
- “截止日期至” date input。
- “清除日期”操作，清空两个值。

行为：
1. 控件初始为空，默认不限制截止日期。
2. 单个边界可独立设置，允许只选开始或结束日期。
3. 输入任一边界后，以防抖后的当前值从第一页重新请求；若请求中再次变更，使用现有 pending refresh/request version 机制，旧请求不能覆盖新条件。
4. 请求必须提交 `due_date_from`、`due_date_to`；未设置边界传 null 或省略，不得发送客户端 actor_id。
5. 用户更改日期、状态、优先级、团队或项目时，清除旧游标；后续页必须使用完全相同的筛选条件。
6. 显示无截止日期任务不在生效日期范围结果中的说明。
7. 维持现有空状态、请求失败、部分模块加载失败和手动刷新行为；不能因一个 selector 初始化失败导致整个任务列表不可用。

## 5. 测试矩阵

### 5.1 Handler / validation

- from/to 均省略。
- 仅 from、仅 to、两端闭区间。
- from == to 的单日范围。
- from > to 拒绝。
- 闰年有效日期（如 2024-02-29）通过；非闰年 2025-02-29、2026-02-29 拒绝。
- 2 月 30/31、4 月 31、月份 00/13、日期 00/32 拒绝。
- 空字符串规范化；空格、时间后缀、时区后缀和斜线格式拒绝。
- 非法日期不得调用 repository/D1。

### 5.2 SQLite query

- 下界、上界、闭区间精确命中边界。
- `due_date IS NULL` 在任何有效日期过滤下不返回；无过滤时仍正常返回。
- 同时匹配 mine_only、priority、status、team_id、project_id 和 assignee_id。
- 过滤条件不能扩大 actor 的 team/project Scope；跨团队/项目任务仍拒绝。
- 使用同一筛选条件的游标分页不重复、不遗漏；更改日期边界后旧 cursor 不得复用。
- SQL 使用参数绑定，不允许拼接用户输入。

### 5.3 UI / Worker smoke

- 页面有两个 date input 和清除操作。
- 请求 body 包含对应字段；清除后两个字段为空。
- 更改筛选重新从第一页查询；快速连续修改时旧响应不能覆盖新结果。
- 无截止日期结果说明可见。
- 同源无 Session 仍返回 401；恶意 Origin 写入拒绝仍保持 403。

## 6. 实施与验收证据

1. [x] DTO 与 handler 验证真实公历日期、空值规范化和 from <= to。
2. [x] SQL 参数位 `?11` / `?12` 使用参数绑定，不拼接用户输入。
3. [x] SQLite/Python 查询回归覆盖日期边界、NULL、mine_only、priority、Scope 与复合游标。
4. [x] UI 双日期控件、清除按钮、筛选变化重置 cursor 与旧响应防覆盖。
5. [x] Worker UI Smoke 静态断言覆盖日期控件和请求参数。
6. [x] commit `4ab255e` 的 Product Core Run `50453635496` 与 Product Worker Run `50453635477` 全部通过。

本功能实现和相应 CI 门禁已通过，BLK-032 关闭。当前 PR head `48eef03` 尚未获得新的 POC Actions run，但该 head 未更改本功能代码。真实业务用户登录后的浏览器全流程验证仍由认证与发布级 E2E 门禁跟踪。
