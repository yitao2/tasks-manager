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
| task_collaborators | 任务协作者 | 每任务/用户唯一；角色白名单 |
| task_updates | 进展提交 | 进度前后值范围；内容非空；追加式不可修改/删除 |
| task_events | 任务事件历史 | 追加式不可修改/删除 |

任务主表使用乐观锁 `version`。应用更新必须执行带旧版本条件的 UPDATE，并在同一 D1 批次中写入 TaskUpdate 和 TaskEvent。

## 3. 索引

- `idx_tasks_assignee_status_due`：个人任务工作台。
- `idx_tasks_team_status_due`：团队状态与逾期视图。
- `idx_tasks_project_status`：项目任务列表。
- `idx_tasks_creator_created`：个人创建任务历史。
- `idx_task_collaborators_user`：用户参与任务查询。
- `idx_task_updates_task_created` / `idx_task_events_task_created`：任务时间线。

## 4. 不变量和服务端责任

数据库约束负责不可绕过的结构性规则，但不能代替服务端业务授权：

- creator_id、source、team_id、project_id、assignee_id 必须由认证上下文和资源授权计算；不能信任请求体。
- 同一个项目与团队的归属/协作关系必须在服务端校验。
- 任务状态转换规则由 Rust Domain 校验，不能仅靠 CHECK 约束。
- 任务更新、进展记录、事件写入必须原子提交。
- 事件和进展记录不可修改/删除；纠错通过追加更正事件。
- 任务逻辑归档，不物理删除历史。
- 用户/团队/项目前置表的完整状态与授权约束由 P0-E 迁移负责。

## 5. 尚未冻结的业务决策

- 团队负责人多负责人策略：当前迁移不创建唯一负责人索引。
- 任务 reopen 权限：由显式 RBAC 权限和资源 scope 决定，待产品规则冻结。
- 通知采用独立可重试副作用，不纳入本迁移；任务事件作为可恢复事实来源。
- 日期业务时区由公司配置；时间戳存 UTC。

## 6. 验证状态

CI 对迁移执行 SQLite in-memory 测试，覆盖：
- 合法任务创建。
- 标题、枚举、进度、预计耗时和唯一编号约束。
- task_events / task_updates 追加式约束。
- task_collaborators 唯一关系。

本地/CI SQLite 测试不等同于远程 D1 部署验收。远程应用迁移必须另行授权，并在真实 D1 的隔离测试库验证后才能考虑生产迁移。
