# TeamWork Task Domain POC

独立的纯 Rust 任务领域规则验证 crate，不依赖 Workers、D1 或 Topcoat。

## 当前实现

- 任务状态机与 reopen 权限/原因校验。
- Task / TaskUpdate / TaskUpdateDraft / TaskEvent / TaskNotification 领域实体，以及状态、优先级、来源、事件、通知类型的稳定持久化标识。
- 任务进度范围及 todo/done 不变量。
- 任务草稿标题、预计工时校验。
- 计划开始日期与截止日期的真实公历校验及顺序约束。
- 根据任务更新前后快照生成状态、完成、重新打开、阻塞、负责人、进度和截止日期事件草稿。
- 根据追加式 TaskEvent 计算多段累计阻塞时长，覆盖仍在阻塞、乱序、重复进入/离开和跨任务事件拒绝。
- 计算项目任务数完成比例、工时加权进度、工时覆盖率，并明确标记部分估算。
- 按服务层提供的业务时区截止时刻判断首次完成是否按时；无原始截止日期时不纳入分母。
- 进度负数/超范围检查，真实公历日期与闰年校验。
- YYYY-MM-DD 公历日期校验（含闰年）。
- 优先级、任务来源枚举。
- D1 兼容 SQLite schema 草案：tasks、task_collaborators、task_updates、task_events、notifications。
- task_updates / task_events 追加式约束；首次完成事件唯一性和事件类型白名单；站内通知收件人/事件唯一约束。
- 项目进度样本 SQL 查询：同时按已授权 team_id 与 project_id 过滤，返回状态、进度、工时和归档标记。
- 项目新增/首次完成/重复完成事件趋势 SQL 查询：按 team_id、project_id 和 UTC 半开时间窗口过滤，排除归档任务。
- 团队任务列表 SQL 查询：固定排序键、稳定游标分页、状态过滤、团队 scope 和归档排除。
- 个人工作台 SQL 查询：按认证用户的负责人/协作者关系取数，UNION 去重，支持状态过滤和稳定游标分页。
- 个人工作台状态统计 SQL：返回各状态数量和按公司业务时区日期计算的逾期数量，归档任务排除。
- 团队成员工作量 SQL：按 assignee 汇总当前未完成任务、估算工时和状态分布，排除已完成/取消/归档任务。
- 通知列表、未读数量和标记已读 SQL：强制 recipient_id scope，支持游标分页与幂等已读更新。
- 通知查询和索引测试 Run `50205181872` 的 fmt、单测、Clippy、SQLite migration/query/EXPLAIN 全部通过。
- SQLite migration/query/EXPLAIN 验收 Run `50204615757` 全部通过。
- 项目任务列表 SQL 查询：强制同时使用 team_id/project_id 双重 scope，支持状态过滤和稳定游标分页。
- 任务详情 SQL 查询：同时限制 task_id/team_id，允许授权用户查看已归档任务的历史详情。
- 任务事件历史 SQL 查询：按 created_at/id 双键倒序游标分页，强制通过任务关联校验 team_id，保留已归档任务的审计历史。
- 任务进展历史 SQL 查询：按 created_at/id 双键倒序游标分页，强制通过任务关联校验 team_id，保留已归档任务的进展记录。
- SQLite `EXPLAIN QUERY PLAN` 验收项目、事件趋势、团队列表和个人工作台查询使用预期索引。
- 独立集成测试、SQLite migration 测试和统计查询 scope 测试。

## 本地验证

需要 Rust 1.98.1 和 Python 3。

```bash
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
python3 -m unittest discover -s tests -p 'test_*.py' -v
```

## 边界

- 此 crate 不实现身份认证、RBAC、D1 连接、HTTP API 或页面。
- SQL migration 依赖账号/组织迁移先创建 users、teams、projects 基础表。
- 该 migration 仅在 CI SQLite 内存数据库测试；未应用到 Cloudflare 远程 D1。
- 任务创建者、负责人、团队、项目和任务来源必须由服务端认证上下文与资源授权计算；数据库约束不能替代授权。
- 团队多负责人、通知失败语义和 reopen 角色范围仍需产品规则冻结。
