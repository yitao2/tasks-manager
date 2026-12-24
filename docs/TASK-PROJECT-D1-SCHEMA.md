# TeamWork 任务与项目 D1 Schema 设计

> 版本：0.1.0
> 日期：2026-12-17
> 状态：本地/CI 验证中；未应用到远程 D1
> 对应领域 Spec：`docs/TASK-PROJECT-DOMAIN-SPEC.md`

## 1. 迁移边界

当前迁移位于 `poc/task-domain/migrations/0001_task_domain.sql`，属于独立领域验证目录，不是生产 D1 migration。它依赖账号/组织迁移先创建：

- `users(id)`
- `teams(id)`
- `projects(id)`

CI 测试会建立最小前置表，再执行任务迁移。该验证证明 SQL 语法和约束可在 SQLite 执行，不代表已验证 Cloudflare 远程 D1 或生产数据兼容。

## 2. 表结构

| 表 | 职责 | 关键约束 |
|---|---|---|
| tasks | 任务当前状态 | task_no 唯一；状态/优先级枚举；progress 0..100；done=100；todo=0；version 正数 |
| task_collaborators | 任务协作者/观察者 | 每任务/用户唯一；角色仅 `collaborator` / `observer` |
| task_updates | 进展提交 | 进度前后值范围；内容非空；追加式不可修改/删除 |
| task_events | 任务事件历史 | 追加式不可修改/删除 |
| notifications | 站内通知 | 收件人/事件唯一；通知类型白名单；用户仅更新自己的 read_at |

任务主表使用乐观锁 `version`。应用更新必须执行带旧版本条件的 UPDATE，并在同一 D1 批次中写入 TaskUpdate 和 TaskEvent。

### 2.1 任务参与角色

- `collaborator`：可读取任务详情、事件和进展历史；在任务保持可执行状态且本人仍是有效团队成员（项目任务还需有效项目成员）时，可提交进度、开始任务、标记阻塞和解除阻塞。
- `observer`：仅可读取任务详情、事件和进展历史，不得提交进度或变更状态。
- 两种角色都不能仅凭 `task_collaborators` 关系编辑任务字段或改派负责人；协作者另外不得取消任务、提交验收或重新打开终态任务。服务端 RBAC 和 TaskPolicy 是最终授权点，前端隐藏表单不能替代服务端检查。
- 任务协作关系受有效团队/项目成员关系约束。用户被移出项目时撤销该项目任务的协作；被移出团队时撤销该团队内所有任务协作。migration 0022 在同一事务中删除关系并写入 append-only 审计；审计失败则成员关系变更整体回滚；重新加入不得恢复旧关系。

项目进度样本查询位于 `poc/task-domain/queries/project_progress.sql`；事件趋势查询位于 `poc/task-domain/queries/project_event_trends.sql`。调用方必须先从认证/RBAC 上下文取得授权 team_id，并同时传入 project_id；禁止仅按 project_id 查询后再在内存过滤。事件趋势使用 UTC 半开时间窗口 `[start, end)`，并排除已归档任务。

`poc/topcoat-worker/src/task_repository.rs` 已实现 async `D1TaskRepository`：按 ID 读取任务、查询首次完成历史，并通过 D1 Batch 提交状态更新与事件。UPDATE 使用 `WHERE id=? AND version=? AND archived_at IS NULL`；每条事件使用 `INSERT ... SELECT ... WHERE changes()=1`，确保只有前一条写入实际影响一行时才追加事件，避免并发旧版本请求仅凭 version+1 条件误写事件。事件写入失败必须使 Batch 整体回滚。该适配器已通过 Worker Wasm cargo check 与 Clippy（Run `50203953388`），并通过 SQLite 版本守卫/回滚语义测试（Run `50203953266`）；尚未在本地 Wrangler D1/真实 Workers 运行时执行端到端验证。

通知列表/未读数量/标记已读查询分别位于 `poc/task-domain/queries/notification_list.sql`、`notification_unread_count.sql` 和 `notification_mark_read.sql`。所有查询从认证上下文取得 recipient_id；标记已读同时限制 notification id、recipient_id 和 read_at IS NULL，零行统一表示已读或不属于当前用户。通知列表与未读数分别使用 recipient-created、recipient-read-created 索引；Run `50205181872` 已通过收件人隔离、分页、幂等已读和 EXPLAIN 查询计划测试。

团队成员工作量查询位于 `poc/task-domain/queries/team_member_workload.sql`，必须传入已授权 team_id；仅统计未归档且未完成/未取消任务，按 assignee 汇总估算工时与状态分布。索引 `idx_tasks_team_assignee_status` 支持团队过滤和成员分组。

任务进展历史查询位于 `poc/task-domain/queries/task_update_history.sql`，按 created_at DESC、id DESC 稳定游标分页，通过 tasks 关联校验 team_id，保留已归档任务的进展记录；新增 `idx_task_updates_task_created_id` 支持该排序。任务详情查询位于 `poc/task-domain/queries/task_detail.sql`，同时限制 task_id 与 team_id；已归档任务仍允许在授权范围内查看，以保留历史可追溯性。事件历史查询位于 `poc/task-domain/queries/task_event_history.sql`，通过 tasks 关联再次应用 team_id scope，按 created_at DESC、id DESC 稳定游标分页；归档任务的历史事件不隐藏。新增 `idx_task_events_task_created_id` 支持该排序。SQLite 测试覆盖跨团队拒绝、归档历史可读、同一时间戳下的分页稳定性和 EXPLAIN 索引选择。

团队任务列表查询位于 `poc/task-domain/queries/team_task_list.sql`，固定使用 `updated_at DESC, id DESC` 游标排序；调用方只能传入已授权 team_id 和经过白名单验证的 status。不同排序方式必须选择独立静态 SQL，不得拼接用户输入作为 ORDER BY。

个人工作台列表查询位于 `poc/task-domain/queries/personal_task_list.sql`，状态统计查询位于 `poc/task-domain/queries/personal_task_summary.sql`。两者只接受认证上下文中的 user_id，并合并负责人/协作者任务 ID 后去重；不接受客户端指定 user_id。逾期统计由服务层传入公司业务时区的当前日期，done/cancelled 和 archived 任务不计入逾期。项目任务列表查询位于 `poc/task-domain/queries/project_task_list.sql`，强制同时传入已授权 team_id 和 project_id。查询计划测试使用 SQLite `EXPLAIN QUERY PLAN` 验证项目、事件趋势、团队列表、个人工作台和项目列表查询选择预期索引；Run `50202086972` 全部通过。这属于 SQLite 兼容性和索引选择证据，不等同于 Cloudflare D1 线上性能压测。

## 3. 索引

- `idx_tasks_assignee_status_due`：个人任务工作台。
- `idx_tasks_team_status_due`：团队状态与逾期视图。
- `idx_tasks_team_updated_id`：团队任务列表的稳定游标排序。
- `idx_tasks_team_project`：项目进度、项目事件趋势和项目任务列表的团队/项目过滤与更新时间游标排序。
- `idx_tasks_team_assignee_status`：团队成员当前工作量按 assignee 分组统计。

团队成员工作量和个人工作台统计查询已通过 SQLite migration/query/EXPLAIN CI（Run `50204615757`）；该结果验证查询逻辑和索引选择，不替代 D1 真实数据量下的性能测试。
- `idx_tasks_project_status`：项目任务列表。
- `idx_tasks_creator_created`：个人创建任务历史。
- `idx_task_collaborators_user`：用户参与任务查询。
- `idx_task_updates_task_created_id` / `idx_task_events_task_created_id`：任务进展和事件历史的双字段稳定游标分页。
- `idx_notifications_recipient_read_created`：个人通知列表和未读数量。
- `idx_notifications_task_created`：任务通知历史。

## 4. 不变量和服务端责任

数据库约束负责不可绕过的结构性规则，但不能代替服务端业务授权：

- creator_id、source、team_id、project_id、assignee_id 必须由认证上下文和资源授权计算；不能信任请求体。
- 同一个项目与团队的归属/协作关系必须在服务端校验。
- 任务状态转换规则由 Rust Domain 校验，不能仅靠 CHECK 约束。
- 任务更新、进展记录、事件和对应站内通知写入必须在同一 D1 Batch 原子提交。
- 事件和进展记录不可修改/删除；纠错通过追加更正事件。
- 任务逻辑归档，不物理删除历史。
- 用户/团队/项目前置表的完整状态与授权约束由 P0-E 迁移负责。

## 5. 尚未冻结的业务决策

- 团队负责人策略已冻结：允许多个有效团队负责人；团队成员关系与角色授权分别存储。
- 任务 reopen 权限已冻结：按 team/project scope 的显式授权控制；普通协作者不能 reopen。
- 第一版仅提供 D1 站内通知；任务主体、TaskEvent 与通知记录在同一 D1 Batch 原子提交，任一写入失败则整个业务操作回滚。邮件/IM 等外部推送不在第一版范围，未来增加时再引入 outbox/重试机制。
- 日期业务时区由公司配置；时间戳存 UTC。

## 6. 验证状态

CI 对迁移执行 SQLite in-memory 测试，覆盖：
- 合法任务创建。
- 标题、枚举、进度、预计耗时和唯一编号约束。
- task_events / task_updates 追加式约束。
- task_collaborators 唯一关系。
- notifications 收件人/事件唯一、类型白名单、写入失败回滚和 read_at 更新。
- 项目进度与事件趋势查询同时应用 team_id/project_id scope，跨团队项目任务不会因共享 project_id 而泄露；趋势统计严格使用 UTC 半开时间窗口。团队任务列表在 SQL 层应用 team_id、status 白名单过滤、归档排除和稳定游标分页。

本地/CI SQLite 测试不等同于远程 D1 部署验收。远程应用迁移必须另行授权，并在真实 D1 的隔离测试库验证后才能考虑生产迁移。
