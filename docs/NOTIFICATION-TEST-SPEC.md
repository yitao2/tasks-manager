# TeamWork 站内通知独立测试 Spec

> 版本：0.1.0
> 日期：2026-12-17
> 状态：待评审冻结
> 依据：`docs/NOTIFICATION-SPEC.md`

## 1. 测试数据

构造 actor A、任务创建者 B、负责人 C、协作者 D、直属上级 E，以及 disabled 用户 F。所有用户、团队、项目均使用合成数据。

## 2. 通知生成规则

1. 主管分配任务给 C：C 收到 task_assigned，A 不收到自己的操作通知。
2. C 更新进度：若 creator=B 且 C != B，B 收到 task_progress_updated。
3. 任务进入 blocked：仅按 Spec 通知 creator，不自动通知 manager_id 链。
4. 任务提交 review 且 requires_review=true：通知 creator/验收方。
5. review 被退回：通知 assignee。
6. 任务完成：actor != creator 时通知 creator。
7. 修改截止日期：creator 与 assignee 收到通知，排除 actor 并去重。
8. 重新打开：creator 与 assignee 收到 `task_reopened` 通知，排除 actor 并去重。
9. 普通描述或优先级修改不生成通知。
10. self_created 创建任务不通知创建者本人。
11. collaborator 默认不因普通进展更新收到通知。
12. disabled/archived 用户不接收新通知。

## 3. 事务一致性

1. 创建任务、写入 task.created 事件和通知必须同批次成功。
2. 更新任务、写入 TaskUpdate、TaskEvent 和通知必须同批次成功。
3. 故意让通知插入违反外键/约束时，任务状态、版本、TaskUpdate、TaskEvent 必须全部回滚。
4. 同一 event_id + recipient_id 并发写入，只允许一条通知。
5. 任务事件存在但通知缺失属于数据不一致，不能由 API 静默吞掉。

## 4. 通知查询授权

1. 用户只能查询 recipient_id=当前认证用户的通知。
2. 篡改通知 ID 读取其他用户通知，返回统一 404/无权限语义，不泄露存在性。
3. 标记已读必须同时约束 id 与 recipient_id。
4. read-all 只能更新当前用户的未读通知。
5. 并发重复标记已读幂等。
6. disabled/archived 用户不能查询通知。
7. 分页游标不能跨用户复用以扩大数据范围。

## 5. 统计与性能

- 未读数量与列表 read_at IS NULL 结果一致。
- 收件人分页查询命中 recipient/read/created 组合索引。
- 同一任务同一事件向多个不同收件人通知时，唯一约束不误伤。
- 大量已读记录不会影响未读数量准确性。
