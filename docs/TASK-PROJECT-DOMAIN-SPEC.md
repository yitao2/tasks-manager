# TeamWork 任务与项目领域 Spec

> 文档类型：领域行为与独立测试规范
> 版本：0.1.0
> 日期：2026-12-17
> 状态：产品规则已冻结（2026-12-24）；实现与验收持续补齐
> 依据：`docs/TEAMWORK-SYSTEM-DESIGN.md`、`docs/ACCOUNT-MANAGEMENT-DESIGN.md`

## 1. 目标与边界

第一版围绕任务执行、项目协作和进度可追溯构建。系统同时支持主管分配任务和员工自主创建任务。任务当前状态用于工作台，追加式事件用于历史与统计。

第一版不包含：复杂甘特图、强制工时填报、绩效排名、附件上传、实时聊天、自定义工作流、多负责人共同承担同一任务。

## 2. 核心实体与关系

- `Task`：任务主体，具有唯一任务编号、所属团队、可选项目、创建者、唯一主要负责人、来源、状态、进度、优先级、日期、预计工时和乐观锁版本。
- `TaskCollaborator`：任务协作者，不改变主要负责人归属。角色分为 `collaborator`（可查看任务并提交进展/执行普通状态流转）和 `observer`（只读查看任务与历史）；两者均不得修改任务字段、改派负责人、执行验收或重新打开终态任务。协作者必须保持有效团队成员关系；项目任务还必须保持有效项目成员关系。成员移出对应 Scope 时，协作关系和授权必须在同一数据库事务中撤销并审计，重新加入不得自动恢复。
- `TaskUpdate`：一次工作进展提交，记录进度前后值、内容、阻塞原因、下一步计划和作者。
- `TaskEvent`：任务关键变化的追加式历史，记录操作者、事件类型、字段、旧值、新值和事件时间。
- `Project`：项目目标和生命周期，归属一个主要团队。
- `ProjectMember`：已有用户与项目之间的参与关系及项目角色。
- `Team` / `TeamMember`：任务授权和团队参与范围；不替代用户的直属汇报关系。

任务可以没有项目。第一版一个任务只有一个主要负责人；多人协作通过协作者关联表达。

## 3. 字段约束

### 3.1 Task

| 字段 | 规则 |
|---|---|
| id | 内部主键 |
| task_no | 必填、全局唯一、服务端生成 |
| title | 必填，去除首尾空白后非空 |
| description | 可空 |
| team_id | 必填，操作者具有该团队任务创建权限 |
| project_id | 可空；非空时项目必须 active 且属于同一授权协作范围 |
| creator_id | 服务端从认证上下文写入，不接受客户端指定 |
| assignee_id | 必填；目标用户必须 active 且有权加入该团队/项目 |
| source | 仅 manager_assigned / self_created，由服务端按操作语义决定 |
| status | todo / in_progress / blocked / review / done / cancelled |
| priority | urgent / high / normal / low |
| progress | 整数 0..100 |
| start_date | 可空，必须为真实存在的 YYYY-MM-DD 公历日期 |
| due_date | 可空，必须为真实存在的 YYYY-MM-DD 公历日期；同时存在 start_date 时不得早于 start_date |
| original_due_date | 创建时复制 due_date；后续延期不可覆盖 |
| estimate_minutes | 可空正整数 |
| requires_review | 主管分配默认 true，自主创建默认 false；服务端默认策略 |
| started_at | 首次进入 in_progress 时设置且保留 |
| completed_at | 每次进入 done 时记录最近完成时间 |
| version | 正整数，每次成功修改递增 |
| created_at / updated_at | UTC Unix 毫秒 |
| archived_at | 逻辑归档时间，可空 |

### 3.2 TaskUpdate / TaskEvent

- 进展提交与任务当前字段更新必须原子成功或原子失败。
- 每次有效进度更新记录作者、进度前后值、内容和事件时间。
- 任务事件为追加式；普通业务 API 不得修改或删除历史事件。服务层在完成授权与状态校验后，根据更新前后快照生成事件草稿：状态变化必有 task.status_changed；进入/离开 blocked 分别增加 task.blocked/task.unblocked；包括 blocked -> cancelled，必须先记录解除阻塞事件再记录取消事件；进入 done 根据是否存在历史首次完成事件生成 task.completed_first/task.completed_again；从 done/cancelled 重新打开生成 task.reopened；负责人、进度、截止日期变化分别生成对应字段事件。事件生成不负责授权和持久化，任务主体与事件必须同批次提交。
- 不把密码、Session Token、Cookie 或其他认证秘密写入事件或审计。

## 4. 授权模型

所有权限必须由服务端根据认证身份、RBAC 和资源 scope 决定；前端隐藏控件不构成授权。

- 普通成员：创建自己有权归属团队的自主任务；更新自己负责或被授予 `collaborator` 角色的任务；被授予 `observer` 角色时只可查看任务与历史；不能任意分配他人任务。
- 团队负责人：在自己负责团队范围内查看任务，并按授权创建/分配任务；不能跨团队访问。
- 项目负责人：在授权项目范围内管理项目成员关系和项目任务；通过 project scope 的 `task:review` 权限执行验收/退回，不因此获得团队级任务管理或账号管理权限。
- 团队负责人：通过 team scope 的 `task:manage` 管理授权团队任务；终态任务重新打开权限仍由 BLK-008 决策，在权限规则冻结前不授予任何普通角色。
- 系统管理员：全局管理；在任务授权时不要求其本人必须是目标团队/项目成员，但被分配负责人仍须满足目标团队/项目成员约束。
- 任务创建者不因创建者身份自动拥有无限修改权；字段修改仍按操作权限逐项判断。
- 任务负责人不能通过请求体伪造 creator_id、source、角色或超出授权范围的 team_id/project_id/assignee_id。
- 跨团队项目协作必须分别验证项目成员和团队任务范围；加入项目不等于加入团队。

## 5. 创建与分配流程

### 5.1 主管分配

1. 从认证上下文识别操作者。
2. 验证操作者有目标团队的任务创建/分配权限。
3. 验证负责人 active 且在允许的团队/项目范围内。
4. 服务端设置 creator_id、source=manager_assigned、requires_review 默认值。
5. 写入任务主体和 task.created 事件。
6. 操作成功时按事件类型在 D1 中写入站内通知记录；任务主体、TaskEvent 和通知记录必须在同一 D1 Batch 原子提交。第一版不包含邮件/短信/企业 IM 外部推送。

### 5.2 员工自主创建

1. 从认证上下文识别操作者。
2. 验证操作者是目标团队有效成员且有自主创建权限。
3. 默认 assignee_id=当前用户；source=self_created。
4. requires_review 默认 false。
5. 服务端生成 task_no、creator_id、时间戳和 version。
6. 创建主体与初始事件原子写入。

## 6. 状态机

允许的转换：

- todo -> in_progress / cancelled
- in_progress -> blocked / review（requires_review=true）/ done（requires_review=false）/ cancelled
- blocked -> in_progress / cancelled
- review -> done / in_progress
- done -> 仅经授权 reopen 操作回到 in_progress
- cancelled -> 仅经授权 reopen 操作回到 todo

约束：
- done 必须 progress=100。
- todo 默认 progress=0。
- blocked 保留阻塞前进度。
- review 不等于 done；提交验收时不能提前计入完成量。
- review -> in_progress 必须记录退回原因。
- done/cancelled 的 reopen 必须有专门权限、原因和事件。
- 不能仅凭 progress=100 自动变更状态。
- 非法状态转换返回稳定的业务错误，不修改任务或历史。

## 7. 进度、延期和并发

- progress 必须是 0..100 的整数；服务端按有符号整数解析后校验，不能用 u8 等类型在解析阶段掩盖负数输入。
- start_date / due_date 必须通过真实公历日期校验（含闰年规则），不能只用字符串正则判断；两者同时存在时 start_date 不得晚于 due_date。
- 每次更新要求客户端提交读取时的 version。
- SQL 更新必须包含 `WHERE id=? AND version=?`，成功后 version+1。
- 影响行数为 0 时返回冲突，禁止静默覆盖。
- due_date 修改必须写入事件；原始截止日期 original_due_date 保持不变。
- 当前逾期：当前日期晚于 due_date，且状态不是 done/cancelled。
- 按时完成：完成日期不晚于 original_due_date。
- 日期比较采用公司配置的业务时区；持久化事件时间统一 UTC。
- 并发更新同一版本，只允许一个请求成功，其余请求得到冲突。

## 8. 统计口径

- 当前状态数量读取 Task 当前状态。
- 周期新增量按 task.created 事件时间统计。
- 周期完成量按进入 done 的事件时间统计；重新打开后历史完成事件仍保留，需区分完成次数与当前完成状态。
- 逾期任务按当前 due_date 与当前状态判断。
- 按时完成率仅以存在 original_due_date 且在统计周期内完成的任务为分母；无截止日期任务不进入分母。
- cancelled 不计正常完成量。
- 阻塞持续时间依据进入/离开 blocked 的事件区间计算。
- 项目进度优先按 estimate_minutes 加权；必须同时显示工时覆盖率。工时覆盖不足时可显示任务数加权估算，但明确标记为估算。
- 不根据任务数量直接生成员工绩效排名。

## 9. D1 一致性与查询

- 创建任务与初始事件必须同批次提交。
- 更新任务、TaskUpdate 和对应 TaskEvent 必须同批次提交。
- 归档任务不得物理删除历史。
- 所有 SQL 使用参数绑定。
- 列表查询必须分页；排序字段使用白名单。
- 必须在 SQL 层应用团队/项目/任务授权范围，不能先读全量再在内存过滤。
- 索引按常用查询建立：assignee/status/due_date、team/status/due_date、project/status、task_updates(task_id,created_at)、task_events(task_id,created_at)。

## 10. 独立测试验收 Spec

测试应仅根据本文件和账号管理 Spec 编写，不复制实现细节。至少覆盖：

### 创建
- 匿名创建 -> 401。
- 普通成员自主创建授权团队任务 -> 成功，creator/assignee/source 由服务端确定。
- 普通成员伪造 creator_id/source/assignee_id -> 拒绝或忽略，最终数据库值必须符合服务端规则。
- 无团队成员关系创建 -> 403。
- 团队负责人分配给有效团队成员 -> 成功。
- 分配给 disabled 用户或无权团队用户 -> 拒绝。
- 非授权团队/项目 ID -> 403，且不产生任务/事件。
- project_id 与 team_id 归属不一致 -> 拒绝。

### 状态机
- 每条允许转换成功并产生对应事件。
- 每条未允许转换失败且任务版本、状态和事件数不变。
- review 任务不能被统计为 done。
- requires_review=false 的 in_progress -> done 成功。
- requires_review=true 的 in_progress -> done 直接转换失败，应先 review。
- review 退回必须填写原因。
- done/cancelled reopen 需要权限和原因。
- done progress 必须为 100；progress=100 不自动改变状态。

### 进度与并发
- progress 小于 0、大于 100、非整数均拒绝。
- 同版本两个并发更新仅一个成功。
- 旧 version 更新返回冲突且不产生额外事件。
- 截止日期延期保留 original_due_date 并记录事件。
- start_date 晚于 due_date 的任务创建或更新必须拒绝；任一日期单独为空时允许保存。
- 任务更新、TaskUpdate、TaskEvent 任一写入失败时全部回滚。

### 隔离与查询
- 用户只能查询授权团队/项目内任务。
- 项目成员不能借项目身份读取无授权团队的其他任务。
- 分页边界、排序白名单和筛选组合正确。
- 归档后历史事件和统计仍可追溯。

### 统计
- 取消任务不计正常完成量。
- 重新打开任务不删除历史完成事件。
- 无截止日期任务不进入按时完成率分母。
- blocked 进入/离开时间可计算持续时间。
- 工时加权进度与工时覆盖率计算正确；覆盖不足时明确标记估算。
- 公司业务时区边界（跨日、跨月）测试。

## 11. 实施顺序

1. 冻结本 Spec 与独立测试 Spec。
2. 先实现纯 Rust Domain 状态机与字段校验，不依赖 D1/Workers。
3. 用表驱动单元测试覆盖状态转换和边界。
4. 定义 Repository 接口与 D1 适配层。
5. 实现任务/进展/事件的原子写入。
6. 实现服务端资源 scope 和查询过滤。
7. 实现项目、团队协作与统计 SQL。
8. 集成 Topcoat 页面。
9. 完成端到端权限、并发和统计验收。
10. 安全验收完成后才允许远程发布。

## 12. 待评审问题

- 团队是否允许多个有效负责人：账号管理 Spec 当前留有未决项；需在团队管理 Spec 冻结前统一。
- 主管分配任务的“主管”判定应使用显式权限 + team scope，不应直接以 manager_id 推导全部业务权限。
- 通知写入与任务事务的具体失败语义，需结合 D1 batch 能力验证。
- cancelled/done reopen 的具体角色范围需在 RBAC Spec 冻结时确定；未冻结前实现不得自行放宽。


## 任务详情与历史查询 API（2026-12-18）

- `GET /api/tasks/{task_id}`：返回任务详情、团队/项目名称、创建人和负责人信息；SQL 层按当前用户 active 状态、成员关系和 RBAC scope 过滤。无权限与不存在统一返回 404。
- `POST /api/tasks/events/query`：查询不可变任务事件历史，支持 `before_id` 游标与 1–100 条分页；事件包含实际操作者与代理授权人信息。
- `POST /api/tasks/updates/query`：查询进度更新内容、阻塞原因和下一步计划，支持相同的 ID 游标分页。
- 历史查询先验证任务可见性，再读取对应事件/更新；事件和进度历史均在 SQL 层重复执行 scope 过滤，不能仅依赖前置检查。
