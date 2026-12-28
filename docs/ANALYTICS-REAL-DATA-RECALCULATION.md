# 统计真实业务数据独立复算协议

> 状态：待匿名化样本与单次数据处理授权；本文是准备模板，不代表已访问或导出公司生产数据。
> 目标：使用独立于产品 SQL/CSV 实现的人工/脚本计算，核对个人、Team、Project Scope 的统计口径和真实业务事件。

## 1. 安全边界

- 优先使用用户在受控环境内自行生成的匿名化导出样本；不要求提供生产数据库连接、账号、密码、Cookie、Token 或 Cloudflare Secret。
- 导出前必须确认公司允许处理该样本。若需要从远程 D1/生产数据库直接读取，必须对目标数据库、字段范围、时间窗口和操作取得单次明确授权。
- 不导出姓名、邮箱、手机号、用户名、任务标题/描述、工作内容、阻塞原因原文、密码哈希、Session Token、审计敏感 metadata。
- 用户/任务/团队/项目 ID 应使用稳定的随机伪名；同一实体在所有 CSV 中必须映射到同一个伪名，不能保留可逆映射表。
- 时间戳统一使用 UTC ISO-8601（带 Z）或 Unix 毫秒；业务日期仍按 Asia/Shanghai 计算。必须固定 `as_of_utc`，保证复算可重复。
- 样本只保留复算所需的最小时间窗口及必要关联行；交付后按约定删除原始临时文件。

## 2. 最小数据集

每个文件 UTF-8 CSV，第一行为列名。除下列字段外不要增加 PII 或业务文本字段。运行 `python3 scripts/validate_analytics_sample.py <sample-directory>` 可检查严格列名、伪名格式、UTC 时间戳、枚举、引用完整性和可选通知/审计关系；验证器不输出任何行值。

### 2.1 `users.csv`

| 字段 | 类型 | 说明 |
|---|---|---|
| user_key | string | 稳定伪名 |
| account_status | enum | active / disabled / archived |

个人统计 SQL 会校验用户处于 active 状态；不能只提供任务关联而省略账号状态。

### 2.2 `tasks.csv`

| 字段 | 类型 | 说明 |
|---|---|---|
| task_key | string | 稳定伪名 |
| team_key | string | Team 伪名 |
| project_key | string/null | Project 伪名；无项目为空 |
| creator_key | string | 创建者伪名 |
| assignee_key | string/null | 负责人伪名 |
| status | enum | todo / in_progress / blocked / review / done / cancelled |
| progress | integer | 0–100 |
| due_date_shanghai | date/null | 截止上海自然日 |
| original_due_date_shanghai | date/null | 首次设定的截止日期 |
| created_at_utc | timestamp | 创建时间 |
| updated_at_utc | timestamp | 最近更新时间 |
| archived_at_utc | timestamp/null | 归档时间 |
| requires_review | boolean | 是否需要验收 |
| source | enum | manager_assigned / self_created |

### 2.3 `task_events.csv`

| 字段 | 类型 | 说明 |
|---|---|---|
| event_key | string | 稳定伪名 |
| task_key | string | 关联任务伪名 |
| actor_key | string | 操作者伪名 |
| event_type | string | 至少保留 task.created、task.completed_first、task.completed_again、task.blocked、task.unblocked |
| created_at_utc | timestamp | 事件时间 |
| event_order | integer | 同一任务内稳定事件顺序，必须与数据库排序一致 |
| old_value | string/null | 仅保留复算所需状态/数值 |
| new_value | string/null | 仅保留复算所需状态/数值 |

必须保留同一任务内事件的真实先后顺序；若时间戳相同，必须保留稳定的 event_key 排序次序或另提供不可逆的顺序号。

### 2.4 `task_updates.csv`

| 字段 | 类型 | 说明 |
|---|---|---|
| update_key | string | 稳定伪名 |
| task_key | string | 关联任务伪名 |
| author_key | string | 作者伪名 |
| progress_before | integer | 更新前进度 |
| progress_after | integer | 更新后进度 |
| blocker_present | boolean | 是否填写阻塞原因，不导出原文 |
| created_at_utc | timestamp | 记录时间 |

### 2.5 `scope_memberships.csv`

| 字段 | 类型 | 说明 |
|---|---|---|
| user_key | string | 用户伪名 |
| scope_type | enum | global / team / project |
| scope_key | string/null | Team/Project 伪名；global 为空 |
| membership_status | enum/null | team/project membership 的 active / inactive；global scope 为空 |
| grant_status | enum | user_roles grant 的 active / revoked |
| permission_key | string | 当前复算所需的最小权限键；不得导出角色描述或个人资料 |

每行对应一条有效或已撤销的 user_roles grant，并携带对应 Team/Project membership 状态；同一用户/Scope 有多个 permission_key 时按权限拆成多行。若 membership active 但没有对应角色授权，permission_key 与 grant_status 留空；global scope 的 membership_status 留空。不得把角色名称替代权限键。

### 2.6 `scopes.csv`

| 字段 | 类型 | 说明 |
|---|---|---|
| scope_type | enum | team / project |
| scope_key | string | Team/Project 伪名 |
| parent_team_key | string/null | Team 为空；Project 必须指向所属 Team |
| status | enum | active / archived |

Team/Project 查询会校验资源本身处于 active 状态；不能仅凭 membership active 推断资源仍可访问。

### 2.7 `task_collaborators.csv`

个人 Scope 的可见任务可能来自负责人或协作关系；因此必须提供：`task_key`、`user_key`、`participant_role`（collaborator / observer）、`created_at_utc`。该表以关系行是否存在表达有效关系；成员移除时系统会删除对应关系，不额外提供 status 字段。不得导出参与者姓名或备注。

### 2.8 可选 `notifications.csv`

仅当需要核对事件触发通知时提供：`notification_key`、`event_key`、`recipient_key`、`created_at_utc`、`read_at_utc`。不得导出通知正文。

### 2.9 可选 `audit_logs.csv`

仅当需要核对关键操作审计关联时提供：`audit_key`、`actor_key`、`action_key`、`target_type`、`target_key`、`created_at_utc`。不得导出原始 metadata、IP、User-Agent、邮箱或其他可识别信息。

## 3. 固定复算参数

每次复算必须另行记录以下参数，不能从运行机器当前时间推断：

- `as_of_utc`：本次统计的固定当前时刻。
- `business_date_shanghai`：对应的上海自然日。
- `window_start_utc`、`window_end_exclusive_utc`：左闭右开时间窗口。
- `actor_key`：用于个人统计或权限验证的用户伪名。
- `scope_type`、`scope_key`：personal / team / project 及对应伪名。
- `dataset_version`：匿名样本版本号或 SHA-256 摘要，不记录原始文件路径。

## 4. 独立计算规则

1. **Scope 可见任务**：个人 Scope 按 active 用户作为负责人或存在 task_collaborators 关系的可见任务，并核对 team/project membership 与 user_roles permission；Team Scope 按 Team 全部非归档任务；Project Scope 按 Project 全部非归档任务。scope_memberships 必须包含有效 membership 和 permission_key。无权 Scope 必须拒绝，不能返回看似正常的零值。
2. **逾期任务**：`due_date_shanghai < business_date_shanghai` 且状态不是 done/cancelled。
3. **临近截止**：截止日期在业务日当天至未来两个上海自然日内，且状态不是 done/cancelled。
4. **陈旧任务**：未完成任务的 `updated_at_utc < as_of_utc - 7×24h`。
5. **逾期龄分桶**：按上海自然日差分为 1–3、4–7、8–14、15–30、31+ 天；各桶之和必须等于逾期任务总数。
6. **阻塞龄**：每个任务按 `(created_at_utc, event_order)` 取不晚于 as_of 的最新 blocked/unblocked 事件；最新事件为 blocked 且当前任务状态也是 blocked 时计算持续时间。状态与事件不一致单独计数，不计入正常阻塞龄。
7. **完成事件**：窗口内分别计数 task.created、task.completed_first、task.completed_again；重复完成次数不能增加首次完成任务数。
8. **按时完成**：只统计有 original_due_date 的首次完成事件；截止时刻为 original_due_date 次日 00:00 Asia/Shanghai，完成时间必须严格早于该时刻。
9. **CSV/JSON**：同一 Scope、窗口和 as_of 下，CSV summary 与 JSON summary 应逐字段一致；百分比按 API 定义的两位小数精度比较。

## 5. 交叉核对输出

每个 Scope 至少生成一行独立复算结果，包含：

- task_count、created_task_count、first_completed_task_count、repeated_completed_task_count；
- overdue_task_count、due_soon_task_count、stale_task_count；
- overdue_1_3 / 4_7 / 8_14 / 15_30 / 31_plus；
- blocked_under_1 / 1_3 / 4_7 / 8_14 / 15_plus；
- blocked_state_event_mismatch_count；
- on_time_eligible_count、on_time_completed_count、on_time_rate；
- notifications_count（仅提供 notifications.csv 时）；audit_events_count（仅提供 audit_logs.csv 时）。

将独立计算结果分别与产品 JSON、CSV、页面展示比较。若提供 notifications.csv/audit_logs.csv，还要独立核对 event_key/target_key 引用完整性、收件人 Scope 和审计动作关联。差异必须记录 Scope、字段、期望值、实际值、样本版本和复核结论；不得通过调整期望值来迎合产品输出。

## 6. 验收关闭标准与当前状态

- [x] 合成 fixture：个人、Team、Project 的 19 项时间统计结果由独立 Python 参考计算对照产品 SQL；Product Core #51979925456 success。
- [x] 合成 fixture：CSV/JSON summary 一致性、上海自然日边界、逾期龄、阻塞龄和事件不一致已有 Core/Worker 自动化证据。
- [ ] 取得经批准的匿名化真实业务样本并固定 dataset_version。
- [ ] 由第二位复核人独立复算真实样本，确认公式、边界与异常样本处理。
- [ ] 记录产品 JSON/CSV/页面与独立结果的逐字段差异及处理结论。
- [ ] 真实业务样本复算不等于远程 D1/生产容量验收；后者仍受 BLK-005 授权门禁。

在匿名样本和授权未到位前，真实业务数据人工复算保持待办，不使用合成数据结果冒充真实业务验收。


## 7. 样本校验器自动化测试

- 新增 `scripts/validate_analytics_sample.py`，严格检查 required/optional CSV headers、伪名格式、UTC 时间戳、枚举、Scope 资源与成员权限关系、task/event/update/collaborator/notification/audit 引用完整性。
- 验证器拒绝额外 PII 列和无表头附加字段；输出只包含文件行数统计，不输出任何样本行值或伪名。
- Product Core #51981103018 对 SHA `7f482582e25fba78d734c3ee83ca5731541e2c68` 完整 success；新增验证器 9 项单元测试全部通过。
- 校验器通过只说明匿名样本格式/关联符合约定，不证明匿名化本身安全，也不代表已取得真实样本或完成真实业务复算。


## 2026-12-27 个人统计参考复算器 collaborator 可见集合补测

- 个人时间统计 SQL 的可见任务集合为 assignee 或 task collaborator；独立参考计算器此前只按 assignee 选择，测试夹具未覆盖 collaborator-only 任务。
- 已补充任务 ID 13：由团队经理负责，当前用户仅作为 observer；独立参考模型现从 `task_collaborators` 关系读取任务并去重。
- Product Core #52128217485 与 Product Worker #52128217461 对 main SHA `173fa9217e76abbe24dcdad5023b0872ff80f691` 均通过，新增用例的 SQL 结果与独立参考结果一致。
- 这只关闭合成数据参考计算器的可见任务集合差异；真实匿名样本、第二复核人和生产数据授权仍未完成。

## 2026-12-28 严格日期与 UTC 格式校验补强

- 样本协议要求 UTC ISO-8601 时间戳以 `Z` 结尾；验证器现在拒绝等价但不符合约定的 `+00:00` 后缀。
- 日期协议限定 `YYYY-MM-DD`；验证器在 `date.fromisoformat` 前增加完整格式正则，拒绝 ISO 周日期等额外形式。
- 新增 `test_utc_offset_without_z_suffix_is_rejected` 与 `test_iso_week_date_is_rejected`；Product Core [#52217550898](https://github.com/yitao2/tasks-manager/actions/runs/52217550898) 对 SHA `42510878a81811aac8c7525dbd4ea6cf783ecb19` success。
- 仅关闭输入格式校验子项；真实匿名样本授权、双人复算与数据正确性评估仍待执行。
## 2026-12-28 当前验证器严格格式回归

- 原 9 项单测为历史基线；本轮新增 `test_utc_offset_without_z_suffix_is_rejected` 与 `test_iso_week_date_is_rejected` 后，当前总数为 11 项。
- Product Core #611 [#52217550898](https://github.com/yitao2/tasks-manager/actions/runs/52217550898) 对 SHA `42510878a81811aac8c7525dbd4ea6cf783ecb19` 完整 success（16/16）；UTC 时间戳要求大写 `Z`，日期要求严格 `YYYY-MM-DD`。
- 仅关闭输入格式验证子项。真实匿名样本仍需公司处理授权、匿名化审查和第二复核人独立复算。