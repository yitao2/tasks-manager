# TeamWork 站内通知 Spec

> 版本：0.1.0
> 日期：2026-12-17
> 状态：任务事件触发器、通知 API 与通知中心 UI 已实现；Product Core / Worker CI 在 commit `4ab255e` 通过；真实 Session 浏览器 E2E 待完成
> 依据：`docs/TASK-PROJECT-DOMAIN-SPEC.md`

## 1. 目标与边界

第一版仅提供系统内通知中心和未读数量，不提供邮件、短信、企业微信、钉钉或浏览器 Push。

通知是 D1 持久化记录。任务主体、TaskEvent 和对应通知记录在同一 D1 Batch 中原子写入；任何一项失败，整个业务操作回滚。外部推送若未来加入，再通过 outbox/重试机制扩展。

## 2. 通知收件人规则

| 事件 | 默认收件人 | 规则 |
|---|---|---|
| 任务分配给新负责人 | 新 assignee | 操作者本人不通知 |
| 进展更新 | creator | author != creator 时通知 |
| 进入 blocked | creator | actor != creator 时通知 |
| 提交 review | creator（验收方） | requires_review=true 且 actor != creator |
| review 退回 | assignee | actor != assignee 时通知 |
| 任务完成 | creator | actor != creator 时通知 |
| 截止日期变更 | creator、assignee | 排除 actor；同一人去重 |
| 任务重新打开 | creator、assignee | 使用 `task_reopened`；排除 actor；同一人去重 |
| 普通描述/优先级变更 | 默认不通知 | 避免低价值通知噪音 |

补充规则：
- self_created 任务创建时不通知创建者本人。
- 仅凭 users.manager_id 汇报关系不自动向上通知；必须同时满足资源授权和明确的通知策略。
- 第一版不自动通知所有团队负责人或所有 task_collaborators。
- 用户同时是 creator 和 assignee 时，通知收件人去重。
- disabled/archived 用户不接收新通知；已有通知保留历史。

## 3. 通知数据模型

notifications:
- id
- recipient_id
- actor_id
- task_id
- event_id
- notification_type
- read_at
- created_at

约束：
- (event_id, recipient_id) 唯一，防止同一事件重复通知同一用户。
- recipient_id、actor_id、task_id、event_id 均为外键。
- notification_type 使用稳定白名单，包含 `task_reopened`。
- 用户只能查询和更新自己的通知。
- read_at 只允许从 NULL 更新为已读时间；不允许通过请求体指定 recipient_id 或 actor_id。
- 普通用户不能物理删除通知记录；后续如需清理，采用保留期策略。

## 4. API 行为草案

- GET /api/notifications?cursor_created_at=...&cursor_id=...&limit=...：当前用户通知列表，使用 `created_at/id` 复合倒序游标。
- GET /api/notifications/unread-count：当前用户未读数量。
- POST /api/notifications/read，JSON body `{ "notification_id": 123 }`：将当前用户自己的通知标记已读；对已读或不属于当前用户的通知均返回幂等结果，不泄露通知是否存在。
- POST /api/notifications/read-all：将当前用户所有未读通知标记已读。

所有接口从认证上下文取得 user_id，SQL 查询必须带 recipient_id = current_user_id。不能信任请求体传入收件人 ID。

## 5. 并发与一致性

- 通知由 task_events AFTER INSERT 触发器生成；触发器执行失败会使事件插入失败，并由外层 D1 Batch 原子回滚任务主体、TaskEvent 与通知。
- (event_id, recipient_id) 唯一约束兜底重复请求。
- 标记已读使用条件更新：WHERE id=? AND recipient_id=? AND read_at IS NULL。
- 并发标记已读保持幂等；受影响行数为 0 时返回“已读或不存在”，不泄露其他用户通知是否存在。
- 未读数量按 recipient_id、read_at 查询，并建立组合索引。

## 6. 独立测试验收

- 任务分配只通知新负责人，不通知操作者本人。
- progress/status/review/due_date/reopen 按收件人规则生成通知。
- creator 与 assignee 相同不产生重复通知。
- manager_id 不会导致自动通知整个汇报链。
- collaborator 默认不因普通进展收到通知。
- disabled/archived 用户不接收新通知。
- 通知写入失败时任务主体和 TaskEvent 同时回滚。
- 同一事件/收件人并发创建只保留一条通知。
- 用户不能查询、标记其他人的通知。
- read-all 只作用于当前用户。
- 未读数与列表过滤结果一致。

## 7. 已冻结决策与实现边界

- 2026-12-18 用户确认：第一版仅提供 D1 持久化站内通知，不做邮件、IM、短信或浏览器 Push。
- 采用本 Spec 第 2 节的直接相关人收件人映射；不因 `manager_id` 自动通知整个管理链，不默认通知所有团队负责人或协作者。
- 采用第 3–5 节的通知数据模型、事件/通知同批次原子写入、`(event_id, recipient_id)` 去重、收件人隔离和幂等已读规则。
- `read-all` 保留为第一版 API 能力；通知保留期限暂不自动清理，后续基于实际 D1 容量和合规要求单独制定策略。
- 本 Spec 冻结产品语义，不代表任务事件到通知的全部生产代码、Worker API 或 UI 已完成。


## 8. 实施状态（2026-12-18）

- 已实现：通过 `0008_task_event_notifications.sql` 的 `AFTER INSERT` 触发器映射任务分配、进度、阻塞、验收提交/退回、完成、截止日期变更和 reopen 通知；触发器与 TaskEvent 同事务执行。
- 已实现：通知列表复合游标分页、未读数量、单条已读、全部已读 API；查询和更新均由认证 Session 提供 recipient_id，单条已读对“已读/非本人通知”采用相同幂等响应。
- 已新增 SQLite 回归测试覆盖通知接收人映射、creator/assignee 去重、actor 排除、disabled 用户排除、通知失败回滚、收件人隔离、游标分页和 read-all 幂等。
- 验收更新（2026-12-19）：通知中心 UI 与写操作交互已接入；Product Core Run `50453635496`、Product Worker Run `50453635477` 在 commit `4ab255e` 全部通过，覆盖 task-domain 事务/通知 SQLite 回归、identity/RBAC migration 和正式 Worker SSR/API Smoke。真实员工 Session 下的浏览器 E2E、权限隔离和端到端批次失败回滚仍待认证路由开放后验收。

## 9. 浏览器收件人隔离与读状态验收补充（2026-12-19）

- `browser-logout-smoke.mjs` 增加独立管理员与普通成员两个 BrowserContext，分别使用独立合成 BusinessApi Session；两者不共享 Cookie 或页面上下文。
- 管理员通过真实 D1 任务事件触发的通知列表读取两条通知；成员打开 `/notifications` 后，列表必须为空且未读数必须为 0。
- 成员尝试将管理员通知标记为已读，Worker 必须返回稳定的幂等结果 `updated=false`，不能通过响应泄露通知是否存在；之后成员未读数仍为 0，管理员未读数必须仍为 2。
- Run #331（SHA `6c5dd0e`）已运行通知双 Session 断言并推进到登出步骤；整体 run 后续因旧登出导航响应体测试竞态失败，不将其记为全量 Worker 通过。Run #332（SHA `5ec647b`）包含登出时序修正，当前仍在执行，完整通过后再关闭此浏览器验收子项。
