# TeamWork 站内通知 Spec

> 版本：0.1.0
> 日期：2026-12-17
> 状态：已冻结（2026-12-18）；第一版仅站内通知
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

- GET /api/notifications?cursor=...：当前用户通知列表，游标分页。
- GET /api/notifications/unread-count：当前用户未读数量。
- POST /api/notifications/:id/read：将当前用户自己的通知标记已读。
- POST /api/notifications/read-all：将当前用户所有未读通知标记已读。

所有接口从认证上下文取得 user_id，SQL 查询必须带 recipient_id = current_user_id。不能信任请求体传入收件人 ID。

## 5. 并发与一致性

- 通知生成与对应任务事件同一 D1 Batch。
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

## 7. 已冻结规则与后续实现项

- 用户于 2026-12-18 选择方案 A：采用本 Spec 第 2 节的默认收件人映射。
- 第一版只做 D1 持久化站内通知、通知中心和未读数量；不实现邮件、短信、企业微信、钉钉、浏览器 Push、Webhook 或其他外部推送。
- 只通知任务直接相关人，不因 `users.manager_id` 自动通知整个管理链；不默认通知所有团队负责人或协作者。
- 同一事件按 `(event_id, recipient_id)` 去重；排除操作者；disabled/archived 用户不接收新通知。
- 通知写入与任务主体、TaskEvent 在同一 D1 Batch 原子提交。
- `read-all` 可作为站内通知 API 的基础能力实现；保留期限暂采用长期保留，具体清理策略不纳入第一版自动删除功能，未来有实际容量数据后再评估。
