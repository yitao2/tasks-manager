# 我的任务列表截止日期筛选 Spec

> 版本：0.1.0
> 日期：2026-12-19
> 状态：实现已提交，待 Product Core / Worker CI 验收（BLK-032）
> 对照：产品主计划 `/my-tasks` —— 状态/优先级/截止日期筛选与稳定分页

## 1. 当前缺口

当前 `TaskListQueryBody` 有 team_id、project_id、assignee_id、mine_only、status、priority 和稳定复合游标字段；没有 due_date 范围参数。当前 `task_list.sql` 返回 `due_date` 供展示，但没有依据它过滤。现有 `tasks.js` 的 `due_date` input 是任务创建表单字段，不是列表筛选控件。因此列表不能按截止日期筛选。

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

## 6. 实施门禁

1. 修改 DTO、handler 验证与 SQL 参数绑定。
2. 增加纯函数真实公历日期校验单测。
3. 增加 SQLite 查询测试并保留现有 mine_only/priority/Scope/游标矩阵。
4. 更新 `tasks.js` date range controls 与请求状态管理。
5. 更新 `ui-smoke.sh` 静态/路由探针。
6. Rust 文件提交前运行 `cargo fmt --all`、workspace tests、Clippy；随后以最新 SHA 运行 Product Core、Worker/Wasm 和完整 Wrangler smoke。

本 Spec 定义的 DTO、真实公历日期验证、参数化 SQL、截止日期 UI、防抖与游标重置、SQLite 组合筛选测试和 UI Smoke 已实现并提交。仍须由最新 SHA 的 Rustfmt、Workspace 测试、Clippy、Worker Wasm 与 Wrangler Smoke 完成验收；任何 CI 失败均按具体步骤修复，不以代码存在代替验收。
