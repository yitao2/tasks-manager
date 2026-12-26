# TeamWork：内部团队任务管理系统设计方案

> 文档类型：产品与技术总体设计（Architecture / Product Design）  
> 版本：0.1.0  
> 日期：2026-12-17  
> 状态：方案候选；通过 Phase 0 技术验证后冻结  
> 目标：个人零预算开发，优先使用 Cloudflare 免费资源

---

## 1. 项目概述

### 1.1 产品定位

TeamWork 是一个面向单一公司的内部团队任务管理与工作进度分析系统，供约 20～100 名员工使用。

系统支持两种任务来源：

- 主管分配：主管创建任务并指定负责人，员工执行，必要时由主管验收。
- 员工自主创建：员工主动创建工作任务并更新进展，管理者可以在授权范围内查看。

系统的核心目标：

1. 让员工清楚知道自己当前需要完成什么工作。
2. 让管理者掌握个人、团队和项目的任务进展。
3. 记录任务进展及关键变更，保证过程可追溯。
4. 基于日常任务数据形成统计，不让员工重复填写大量日报。
5. 在不购买 VPS 的前提下，尽可能使用免费云服务运行。

### 1.2 设计原则

- **任务为中心**：任务是工作安排、执行、进度跟踪和统计分析的核心对象。
- **过程留痕**：任务当前状态、进展记录和操作事件分开保存。
- **数据自动汇总**：正常使用任务功能即可形成大部分管理统计。
- **先简单、后扩展**：第一版不引入微服务、Redis、消息队列和复杂实时通信。
- **业务与平台隔离**：业务规则不直接依赖 Cloudflare API，平台能力集中在适配层。
- **零预算优先**：使用免费额度，但不以免费为由牺牲必要的数据安全。
- **技术风险先验证**：Topcoat Cloudflare Adapter 属于第三方集成，先完成 POC，再开发完整业务。

### 1.3 第一版范围

**包含：**

- 用户登录；系统管理员创建非 system_admin 账号，团队经理→主管→组长→普通成员按团队 Scope 逐级创建直属下一层账号；用户禁用。
- 团队、团队成员和角色管理。
- 项目及项目成员管理。
- 任务创建、分配、自主创建、状态流转、进度更新。
- 任务进展记录和操作历史。
- 任务列表、个人工作台、团队任务视图。
- 基础个人、团队和项目统计。
- 站内通知。
- 数据导出和人工备份流程。

**暂不包含：**

- 多公司、多租户 SaaS。
- 即时聊天、WebSocket 实时协作、在线状态。
- 复杂甘特图和高级项目排期。
- 强制工时填报和绩效评分。
- 邮件、短信、企业微信、钉钉推送。
- AI 自动生成报告。
- 附件上传（后续可接入 R2）。
- 复杂审批流和自定义工作流。

---

## 2. 目标用户与组织模型

### 2.1 规模与使用范围

| 项目 | 决策 |
|---|---|
| 使用范围 | 单一公司内部 |
| 目标人数 | 20～100 人 |
| 组织结构 | 一个公司、多个团队 |
| 用户归属 | 一个用户可以加入多个团队 |
| 项目归属 | 一个主要所属团队，可跨团队协作 |
| 任务来源 | 主管分配、员工自主创建 |
| 部署方式 | Cloudflare Workers + D1，免费额度优先 |

### 2.2 组织关系

```text
公司
├── 系统管理员
├── 研发团队
│   ├── 团队负责人
│   └── 团队成员
├── 运营团队
│   ├── 团队负责人
│   └── 团队成员
└── 产品团队
    ├── 团队负责人
    └── 团队成员

项目可以关联一个主要所属团队，并邀请其他团队成员参与。
```

第一版不建立 `organizations` 表。组织唯一性由应用配置和权限模型保证，不引入多租户复杂度。

---

## 3. 产品功能设计

### 3.1 功能模块

| 模块 | 功能 |
|---|---|
| 任务中心 | 创建、分配、执行、进度、状态、历史、筛选 |
| 项目管理 | 项目、项目成员、项目任务、项目进度 |
| 团队管理 | 团队、成员、负责人、团队角色 |
| 工作记录 | 任务进展更新、阻塞原因、下一步计划 |
| 数据分析 | 个人、团队、项目及时间趋势 |
| 系统管理 | 账号、权限、配置、审计、数据导出 |

### 3.2 页面与路由

| 页面 | 路由 | 说明 |
|---|---|---|
| 登录 | `/login` | 用户登录 |
| 工作台 | `/dashboard` | 个人待办和概况 |
| 我的任务 | `/my-tasks` | 当前用户负责或参与的任务 |
| 团队任务 | `/teams` | 授权团队任务视图 |
| 项目列表 | `/projects` | 项目列表及筛选 |
| 项目详情 | `/projects/{id}` | 项目成员、任务和进度 |
| 任务详情 | `/tasks/{id}` | 任务主体、进展、历史 |
| 工作记录 | `/work-logs` | 第一版以任务进展记录为主 |
| 个人统计 | `/reports/me` | 当前用户工作情况 |
| 团队统计 | `/reports/team` | 授权团队数据分析 |
| 用户管理 | `/admin/users` | 系统管理员全局管理；团队负责人按团队范围创建直属成员账号 |
| 团队管理 | `/admin/teams` | 团队及成员管理 |
| 系统配置 | `/admin/settings` | 基础配置与数据导出 |

### 3.3 页面交互原则

第一版采用传统管理后台布局：左侧导航、顶部栏、右侧内容区。

优先使用 Topcoat UI 中已有的表格、表单、按钮、卡片、弹窗、标签、进度条和分页组件。缺少的组件再封装。

第一版视图：

- 列表视图：任务筛选、排序、分页和批量查看。
- 看板视图：按任务状态分组；允许简单状态操作，不要求复杂拖拽。
- 任务详情：任务信息、进展时间线、操作历史。
- 个人工作台：待办、逾期、阻塞和近期完成任务。
- 团队工作台：任务分布、风险任务和人员工作负载。

不以复杂前端动效为目标。常见交互尽量使用 Topcoat Signals / Expressions；需要服务端数据时使用 Topcoat 的服务端交互机制。输入框不应每次按键都触发数据库请求。

---

## 4. 核心业务规则

### 4.1 任务字段

| 字段 | 含义 | 规则 |
|---|---|---|
| `id` | 内部主键 | D1 整数主键 |
| `task_no` | 可读任务编号 | 唯一，例如 `T-2026-0001` |
| `title` | 标题 | 必填 |
| `description` | 任务描述 | 可选；建议包含目标和验收要求 |
| `team_id` | 所属团队 | 必填 |
| `project_id` | 所属项目 | 可空 |
| `creator_id` | 创建人 | 服务端从当前会话取得 |
| `assignee_id` | 主要负责人 | 第一版必填，一个任务一个主要负责人 |
| `source` | 任务来源 | `manager_assigned` / `self_created` |
| `status` | 当前状态 | 由状态机约束 |
| `priority` | 优先级 | `urgent` / `high` / `normal` / `low` |
| `progress` | 当前进度 | 0～100 |
| `start_date` | 计划开始日期 | 可空 |
| `due_date` | 当前截止日期 | 可空 |
| `original_due_date` | 最初截止日期 | 创建时记录，不因延期覆盖 |
| `estimate_minutes` | 预计工时 | 可空，正整数 |
| `requires_review` | 是否需要验收 | 主管分配默认 true，自主创建默认 false |
| `started_at` | 实际开始时间 | 首次进入进行中时记录 |
| `completed_at` | 最近完成时间 | 进入已完成时写入 |
| `completed_by` | 完成人/验收操作人 | 根据完成流程记录 |
| `version` | 乐观锁版本 | 每次修改递增 |
| `created_at` / `updated_at` | 创建、更新时间 | UTC 时间戳 |
| `archived_at` | 归档时间 | 逻辑归档，不物理删除 |

一个任务只有一个主要负责人。其他参与者通过 `task_collaborators` 关联，避免多负责人导致归属和统计口径不清。

任务参与者通过 `task_collaborators` 获得任务级参与角色，不改变主要负责人归属，也不授予团队/项目 RBAC 角色：

- `collaborator`：可读取任务与历史，并提交进展、执行开始/阻塞/解除阻塞等普通状态流转；不能编辑任务字段、改派负责人、取消、提交验收或 reopen。
- `observer`：只读查看任务与历史。
- 两种参与角色都必须满足有效团队成员关系；项目任务还必须满足有效项目成员关系。被移出对应 Scope 后，协作关系与审计在同一事务撤销；重新加入不会恢复旧协作权限。
- 前端按角色显示操作只是交互约束；所有写请求仍由服务端 TaskPolicy/RBAC 再次授权。

任务允许不属于项目。日常工作和临时事务不必为了创建任务而新建项目。

### 4.2 任务来源

- `manager_assigned`：由主管或有权限的人员创建并分配。
- `self_created`：由员工主动创建。

两种来源共用同一套任务结构和状态机，不开发两套任务流程。

### 4.3 任务状态

第一版状态：

| 状态 | 枚举值 | 说明 |
|---|---|---|
| 待处理 | `todo` | 尚未开始 |
| 进行中 | `in_progress` | 正在执行 |
| 阻塞中 | `blocked` | 因依赖或问题无法继续 |
| 待验收 | `review` | 已提交完成，等待验收 |
| 已完成 | `done` | 已完成或验收通过 |
| 已取消 | `cancelled` | 不再执行 |

基本状态转换：

```text
todo -> in_progress
in_progress -> blocked
blocked -> in_progress
in_progress -> review      (requires_review = true)
in_progress -> done        (requires_review = false)
review -> done
review -> in_progress      (验收不通过，必须记录原因)
todo -> cancelled
in_progress -> cancelled
blocked -> cancelled
```

已完成、已取消为终态。重新打开必须由授权人员操作，并写入 `task_events`。

状态和进度是两个独立维度：

- `done` 必须为 100%。
- `todo` 默认 0%。
- `blocked` 保留阻塞前进度。
- `in_progress` 的进度由负责人更新。
- 不能仅根据进度推导状态。

### 4.4 主管分配任务流程

1. 主管创建任务，填写目标、负责人、优先级和截止日期。
2. 系统记录创建人、任务来源和原始截止日期。
3. 负责人在个人工作台查看任务。
4. 负责人开始执行并持续提交进展。
5. 遇到阻塞时切换为阻塞状态并填写原因。
6. 执行完成后提交验收。
7. 主管验收通过，任务完成；不通过则退回进行中并记录原因。

### 4.5 员工自主创建任务流程

1. 员工创建任务，选择团队和可选项目。
2. 系统自动设置创建人和任务来源。
3. 默认由创建人负责，默认不需要主管验收。
4. 员工更新进度并完成任务。
5. 团队负责人可在有权限的数据范围内查看任务。

若未来业务要求自主任务也必须审批，通过 `requires_review` 控制，不改变任务模型。

### 4.6 进展更新

每次有效进展更新至少保存：

- 任务 ID。
- 更新人。
- 更新前后进度。
- 本次完成内容。
- 当前阻塞问题（可空）。
- 下一步计划（可空）。
- 创建时间。

每次进展更新应在同一事务批次中更新任务当前值、写入 `task_updates`，并写入对应 `task_events`。

第一版不强制员工每天重复填写独立日报。`task_updates` 是主要工作过程记录。任务之外的工时或临时事项记录以后再增加 `work_logs`。

### 4.7 并发修改

`tasks.version` 用于乐观并发控制。更新时必须带上读取到的旧版本号：

```sql
UPDATE tasks
SET progress = ?, version = version + 1, updated_at = ?
WHERE id = ? AND version = ?;
```

若受影响行数为 0，说明记录已被其他请求修改，提示用户刷新，而不是静默覆盖。

### 4.8 截止日期和延期

- `original_due_date` 保存创建时的截止日期。
- `due_date` 保存当前生效的截止日期。
- 修改截止日期必须写入事件历史，并可要求填写修改原因。
- 当前逾期：当前日期晚于 `due_date`，且状态不是 `done` 或 `cancelled`。
- 按时完成：实际完成日期不晚于 `original_due_date`。
- 没有截止日期的任务不参与按时完成率分母。

---

## 5. 组织、角色与权限

### 5.1 角色

| 角色 | 范围 | 主要权限 |
|---|---|---|
| 系统管理员 | 全公司 | 全局用户、团队、角色、系统配置和审计管理 |
| 团队负责人 | 自己负责的团队 | 团队任务、成员管理；可在授权团队内创建普通成员账号 |
| 项目负责人 | 授权项目 | 项目范围内任务和已有用户的项目成员关系管理；不能创建公司登录账号 |
| 普通成员 | 自身及授权资源 | 创建任务、更新自己负责的任务、参与协作；默认不能创建账号 |

### 5.2 权限模型

采用 RBAC + Resource Scope：

- RBAC 判断用户可以执行什么动作。
- Resource Scope 判断用户可以对哪些团队、项目或任务执行动作。

权限必须在服务端校验，不能依靠隐藏前端按钮实现。

基本规则：

1. 系统管理员具有全局管理权限，可创建、禁用、归档全公司账号并管理角色。
2. 团队负责人只能管理自己负责的团队，不自动获得其他团队权限；拥有 `user:create:direct_report` 权限时，可在其负责的团队内创建普通成员账号。
3. 团队负责人创建的账号默认将创建者设为直属上级，并加入创建者负责且明确选择的团队。
4. 团队负责人只能创建普通成员，不能创建系统管理员、团队负责人或授予管理权限；不能修改自己的上级、角色或授权范围。
5. 下级只有在被正式授予团队负责人角色及账号创建权限后，才可创建自己的直属下级；不能越过直属层级创建其他管理链路中的账号。
6. 项目负责人只能管理明确授权项目中的已有用户成员关系，不能仅凭项目负责人身份创建公司登录账号。
7. 普通成员默认不能创建账号；如未来需要临时授权，必须由系统管理员明确授予带范围的权限并记录审计。
8. 项目跨团队协作不自动授予账号管理权或其他团队数据权限。
9. 账号禁用后，相关会话立即失效。

账号创建属于独立的身份管理能力，不等同于团队成员管理或项目成员邀请。所有创建操作必须由服务端校验创建者权限、目标团队范围和可分配角色；前端隐藏按钮不构成授权。

所有数据查询应在 SQL 查询条件中加入授权范围，避免先读取全部数据再在应用层过滤。

---

## 6. 数据模型

### 6.1 第一版核心表

| 表 | 作用 |
|---|---|
| `users` | 用户账号、直属上级和状态 |
| `roles` / `permissions` | 角色与权限定义，唯一授权事实来源 |
| `role_permissions` / `user_roles` | 角色权限映射、用户在 global/team/project scope 下的角色授予 |
| `user_roles` / `role_permissions` | 用户角色、角色权限关联 |
| `audit_logs` | 账号、权限和敏感操作审计 |
| `teams` | 团队 |
| `team_members` | 用户与团队成员关系 |
| `projects` | 项目 |
| `project_members` | 用户与项目成员关系 |
| `tasks` | 任务主体和当前状态 |
| `task_collaborators` | 任务协作人 |
| `task_updates` | 工作进展记录 |
| `task_events` | 任务字段变化和操作历史 |
| `sessions` | 登录会话 |
| `notifications` | 站内通知 |

附件、评论、单独工时记录、日报快照可以后续增加，不属于第一版强制表。

### 6.2 主要字段建议

**users**

- `id` INTEGER PRIMARY KEY
- `username` TEXT UNIQUE NOT NULL（规范化后唯一）
- `email` TEXT NULL（可选公司邮箱）
- `display_name` TEXT NOT NULL
- `password_hash` TEXT NOT NULL（PHC/等价编码必须包含算法、参数、salt 和派生结果）
- `status` TEXT NOT NULL（`pending` / `active` / `disabled` / `archived`）
- `force_password_reset` INTEGER NOT NULL DEFAULT 1
- `manager_id` INTEGER NULL REFERENCES users(id)（直属上级；系统管理员创建的顶层账号可为空）
- `created_by` INTEGER NULL REFERENCES users(id)（账号创建者）
- `auth_version` INTEGER NOT NULL DEFAULT 0（禁用、重置密码或安全变更时递增）
- `created_at`, `updated_at` INTEGER NOT NULL
- 对规范化后的 `username` 建唯一约束；`email` 为空时允许缺省，非空时使用部分唯一索引。
- 建立 `users(manager_id, status)` 索引，支持直属下级查询。
- 第一版只使用应用内密码凭据；未来接入 OIDC 时另建 `external_identities` 关联表，不改变内部 `users.id`。
- `manager_id` 表示公司汇报关系；`team_members` 表示团队参与关系，两者不得混用。

### 6.3 RBAC 数据事实来源（已冻结，DEC-0020）

用户已明确选择方案 A：`roles / permissions / role_permissions / user_roles` 是唯一角色/权限事实来源；`user_roles` 按 global/team/project scope 授权；`team_members` 和 `project_members` 只表示成员关系；`users` 不持久化 `global_role`，成员表不持久化 role 字段。禁止同时启用两套角色事实来源。

正式本地迁移为 `crates/task-worker/migrations/0002_organization_rbac.sql`，由 SQLite/CI 测试验证角色 Scope、资源存在性、有效成员关系、权限 Scope 一致性和授权历史保留。Wrangler 本地迁移与 Worker CI 已使用统一目录完成自动化验证；远程 D1 尚未应用迁移，仍受单次授权门禁约束。

**teams**

- `id`, `name`, `description`, `status`, `created_at`, `updated_at`

**team_members**

- `id`, `team_id`, `user_id`, `status`, `joined_at`
- 对 `(team_id, user_id)` 建唯一约束。
- 团队负责人/成员角色按 RBAC scope 方案表达，不在成员关系表中重复存储角色。

**projects**

- `id`, `project_key`, `name`, `description`, `team_id`, `status`
- `start_date`, `due_date`, `created_at`, `updated_at`

**project_members**

- `id`, `project_id`, `user_id`, `joined_at`
- 对 `(project_id, user_id)` 建唯一约束。
- 项目角色按 RBAC project scope 表达，不在成员关系表中重复存储角色。

**tasks**

- 按第 4.1 节字段定义。
- `task_no` 唯一。
- 对常用筛选字段建立索引。

**task_collaborators**

- `id`, `task_id`, `user_id`, `role`, `created_at`
- `role` 仅允许 `collaborator` / `observer`；对 `(task_id, user_id)` 建唯一约束。
- 团队/项目成员关系失效时，migration 0022 在同事务撤销关联并追加不可变审计。

**task_updates**

- `id`, `task_id`, `author_id`
- `progress_before`, `progress_after`
- `content`, `blocker`, `next_step`, `created_at`

**task_events**

- `id`, `task_id`, `actor_id`, `event_type`, `field_name`
- `old_value`, `new_value`, `created_at`
- 采用追加式记录；普通业务流程不更新或删除历史事件。

**sessions**

- `id`, `user_id`, `token_hash`, `expires_at`, `revoked_at`, `created_at`, `last_seen_at`
- 数据库只保存 Token Hash，不保存原始会话 Token。

**notifications**

- `id`, `user_id`, `type`, `title`, `content`
- `related_task_id`, `read_at`, `created_at`

### 6.3 时间与 ID 约定

- 内部主键第一版使用 D1 SQLite `INTEGER PRIMARY KEY`。
- 面向用户展示的任务编号单独生成并唯一约束。
- 时间戳统一存 UTC Unix 毫秒整数。
- 计划开始、截止等纯日期字段使用 `YYYY-MM-DD` 文本，不存时区时间。
- 公司业务时区通过系统配置维护，不假设所有使用者都在同一时区。

### 6.4 索引

至少建立：

- `tasks(assignee_id, status, due_date)`
- `tasks(team_id, status, due_date)`
- `tasks(project_id, status)`
- `tasks(updated_at)`
- `task_updates(task_id, created_at)`
- `task_events(task_id, created_at)`
- `team_members(user_id, team_id)`
- `project_members(user_id, project_id)`
- `sessions(token_hash)` UNIQUE
- `notifications(user_id, read_at, created_at)`

根据实际查询计划和 D1 负载再添加索引，不对所有字段盲目建索引。

### 6.5 D1 事务与一致性

任务更新、进展记录、事件记录和通知之间有一致性要求。尽量使用 D1 `batch()` 将相关 SQL 放在同一原子批次中执行。

批次执行后仍需检查各语句结果。对于依赖前一步插入结果的操作，要确认 D1 API 能否在同一个 batch 中安全传递结果；不能依赖未验证的 ORM 行为。必要时调整 SQL 设计或使用可验证的条件更新。

所有 SQL 使用预编译语句和参数绑定，禁止拼接用户输入。

### 6.6 Repository 边界

业务层只依赖 Repository 接口，不直接调用 Cloudflare D1 API。

```text
Page / Procedure
      ↓
Application Service
      ↓
Repository Interface
      ↓
Cloudflare D1 Repository
      ↓
D1 Binding
```

D1 Repository 是平台适配实现。将来迁移到 PostgreSQL 时，优先替换 Repository，不重写 Domain 和业务规则。

---

## 7. 统计分析指标

### 7.1 个人维度

| 指标 | 定义 |
|---|---|
| 当前进行中 | 当前状态为 `in_progress` 的负责任务数 |
| 当前阻塞 | 当前状态为 `blocked` 的负责任务数 |
| 当前逾期 | 超过当前截止日期且未完成/未取消的任务数 |
| 周期内完成量 | 周期内发生完成状态转换的任务数 |
| 新增任务量 | 周期内创建的任务数 |
| 按时完成率 | 按时完成数 / 有原始截止日期的周期内完成任务数 |
| 平均完成周期 | 完成时间减去首次开始时间；无开始时间的任务不参与 |
| 当前工作负载 | 当前未完成任务预计工时总和；缺少工时的任务单独统计 |

### 7.2 团队维度

- 新增任务量和完成任务量趋势。
- 当前任务积压。
- 逾期任务及逾期天数。
- 阻塞任务数量和持续时间。
- 长时间未更新的任务。
- 团队成员当前负责的任务数和预计工作量。
- 不同任务来源的分布。

### 7.3 项目维度

项目进度优先采用预计工时加权：

`project_progress = sum(estimate_minutes * progress) / sum(estimate_minutes)`

当任务预计工时覆盖不足时，应明确显示覆盖率。没有预计工时的任务可以采用任务数量加权作为估算值，但必须标注为估算，不能与工时加权结果混淆。

### 7.4 统计口径约束

- 当前状态统计使用 `tasks` 当前值。
- 周期内新增、完成、状态变化使用 `task_events` 中的事件时间。
- 任务被重新打开后，历史完成事件仍然保留。
- 按时完成比较实际完成日期与 `original_due_date`。
- 已取消任务不计入正常完成量。
- 没有截止日期的任务不进入按时完成率分母。
- 不使用任务数量直接计算员工绩效或排名。

第一版统计优先通过带索引的 SQL 聚合完成，不建立冗余统计表。后续查询确实变慢时再增加每日快照。

---

## 8. 技术架构

### 8.1 技术栈

| 层次 | 技术 | 职责 |
|---|---|---|
| 编程语言 | Rust | 业务逻辑和页面组件 |
| Web 框架 | Topcoat | SSR、页面、组件、路由和交互 |
| Workers 适配器 | topcoat-cloudflare | Topcoat Router 接入 Worker Runtime |
| 执行平台 | Cloudflare Workers | HTTP 请求处理 |
| 数据库 | Cloudflare D1 | SQLite 关系型业务数据 |
| 数据访问 | Cloudflare Worker SDK 的 D1 Binding | SQL 执行和参数绑定 |
| 静态资源 | Topcoat/适配器资源机制 | CSS、浏览器 JS 等 |
| 文件存储 | Cloudflare R2 | 后续附件和导出文件 |
| 部署工具 | Wrangler | 本地开发、迁移、发布 |
| 定时任务 | Cloudflare Cron Triggers | 后续提醒和日常汇总 |

### 8.2 运行架构

```text
Browser
  │ HTTPS
  ▼
Cloudflare Workers
  │
  ├── Topcoat Router / Pages / Components
  │      ├── SSR
  │      ├── Browser Signals / Expressions
  │      └── Server Procedures
  │
  ├── Application Services
  │      ├── Auth Service
  │      ├── Permission Service
  │      ├── Task Service
  │      ├── Project Service
  │      └── Analytics Service
  │
  └── Infrastructure
         ├── D1 Repositories
         ├── Session Storage
         └── Cloudflare Bindings
                │
                ├── D1
                └── (Later) R2
```

第一版使用一个 Web Worker 承载 Topcoat 应用。无需单独部署 Vue/React 前端、Pages 项目或 Hono API。

### 8.3 平台约束

Workers 不是 VPS，不提供普通 Linux 进程环境。

不得假设以下能力可直接使用：

- 常驻 Tokio Runtime 或无限期后台循环。
- 原生线程和进程管理。
- 普通 Linux 持久文件系统。
- 任意 TCP/UDP Socket。
- 普通 SQLite 文件连接池。
- 原生 Chromium/Playwright 运行环境。

Rust 项目目标通常为 `wasm32-unknown-unknown`，使用 Workers Runtime 提供的 HTTP、存储和平台 API。

Rust `async/await` 可以用于 Worker 支持的异步操作，但不意味着完整 Tokio Runtime 可用。不得将 `tokio::spawn` 常驻后台任务作为架构基础。

### 8.4 Topcoat 版本策略

本方案采用的调研基线：

| 组件 | 调研版本基线 |
|---|---|
| Topcoat | 0.9.0（适配器测试依赖版本） |
| topcoat-cloudflare | 0.2.0 |
| worker SDK | 0.8.7（适配器文档所列基线） |
| Wrangler | 4.142.0（适配器文档所列基线） |
| Rust | 1.98.1（适配器测试环境所列基线） |
| Target | `wasm32-unknown-unknown` |

重要说明：这是调研时的兼容性基线，不是永久有效的最新版本声明。Topcoat 已有比 0.9.0 更新的版本，而适配器依赖仍固定在 0.9.0。实施时必须以适配器 `Cargo.toml`、锁文件和真实构建结果为准，不得直接将 Topcoat 升级到最新版本后假设兼容。

所有依赖版本写入 `Cargo.lock`、`package-lock.json` 和工具链配置。升级前先运行完整 POC 与回归测试。

### 8.5 Topcoat 使用边界

Topcoat 负责页面、组件和浏览器交互；业务规则放在独立 Domain / Service 层。

- 浏览器本地交互：使用 Topcoat Signals / Expressions。
- 需要读取或修改数据库的操作：通过服务端 Procedure / 对应服务端机制执行。
- 页面组件不得直接操作 D1。
- 页面组件不得自行决定权限。
- 业务 Service 不应依赖具体 UI 组件。

---

## 9. 认证与安全

### 9.1 身份认证与账号策略

**第一版决策：采用 TeamWork 应用内账号认证，不依赖 Cloudflare Access / Zero Trust。**

原因：
- 目标用户是 20～100 名内部员工，要求浏览器直接访问，不希望每位员工先经过 Cloudflare Access 再登录 TeamWork。
- 不要求公司先配置 Zero Trust 组织、认证域名或绑定潜在超额扣费的付款方式。
- 应用自身需要完整的用户、角色、禁用和审计模型；由应用统一管理身份更直接。
- 第一版不引入外部身份提供商和邮件服务，降低配置和运行成本。

账号策略：
- 不开放公开注册。系统管理员可创建全公司账号；获得 `user:create:direct_report` 权限的团队负责人，只能在自己负责的有效团队内创建直属普通成员账号。创建者由服务端设置为新账号的 `manager_id`，客户端不能指定任意上级或管理角色。
- 登录标识使用公司邮箱或管理员分配的用户名；邮箱作为联系/登录属性，不作为内部 UserId。
- 用户使用密码登录；密码忘记后由管理员重置，第一版不提供邮件自助找回。
- 新账号首次登录应要求修改管理员设置的初始密码；禁用用户立即无法建立新会话，已有会话也必须被拒绝。
- 账号认证成功后映射到内部 UserId，再由 TeamWork 的 RBAC 和资源范围授权决定可执行操作。
- 将来若公司已有可用 OIDC（如 Microsoft Entra ID / Google Workspace），可以增加 OIDC Provider，但不作为第一版前置条件。

Cloudflare Worker 入口可以通过 HTTPS 对外提供服务，但在真实账号认证、授权、CSRF 和限流完成前，不得开放远程 POC 的公网入口。Cloudflare Access 不作为第一版依赖；它可以作为未来可选的额外边界防护，而不是业务身份系统。

### 9.2 Session 与身份上下文

不要在认证路线未定时默认同时维护 Access Session 和 Topcoat Session，避免重复登录态。

- Cloudflare Access 路线优先复用 Access 的边缘认证会话；Worker 必须验证/可信地读取 Access 身份，再映射到本地 UserId。
- OIDC 或应用内账号路线可使用 Topcoat Session：密码学安全随机 Token、数据库只存 Token Hash、Cookie 使用 `HttpOnly`、`Secure`、`SameSite=Lax`，支持过期、撤销和轮换。
- 每个请求都从可信身份映射得到内部 UserId；禁止从表单、URL 或客户端状态直接接受 user_id。
- 每个请求检查本地用户状态和权限，不能只检查外部 Token 或 Cookie 是否存在。

Topcoat Session 只解决会话 Token 管理，不等于完整身份认证系统。

### 9.3 密码存储（仅应用内账号路线）

第一版采用应用内账号，因此 TeamWork 需要安全存储密码派生结果。

第一版应用内账号必须满足：

- 禁止明文密码、普通 SHA-256 或无盐哈希。
- 在 Workers 环境中验证密码哈希算法的 Wasm/Runtime 兼容性和 CPU 用量；优先评估 Web Crypto 支持的密码派生算法，也可评估 Argon2id Wasm。
- 必须同时满足 OWASP 安全参数和 Cloudflare CPU 限额；不能为了满足 10ms CPU 限制而降到不安全参数。
- 在选择该路线前，先完成算法、参数、盐格式、密码重置和登录速率限制的独立 POC。

### 9.4 Web 安全

- 所有 SQL 使用参数绑定。
- 所有写操作进行服务端授权。
- Cookie 认证的写操作进行 Origin/CSRF 防护。
- 登录接口进行速率限制和失败审计。
- 错误响应不泄漏密码、Token、SQL 或内部堆栈。
- 日志不记录原始 Session Token 或密码。
- 用户数据导出必须进行权限检查。
- 管理员敏感操作写入审计事件。

---

## 10. 通知、实时性与定时任务

### 10.1 第一版实时性策略

第一版不实现 WebSocket、Persistent Connected Rendering 或 SSE 长连接。

采用请求/响应和按需刷新：

- 用户提交成功后，当前页面立即显示服务端返回结果。
- 任务列表按需重新查询。
- 管理者手动刷新或在合适的页面触发轻量轮询。
- 不要求其他用户页面即时同步。

### 10.2 站内通知

| 事件 | 通知对象 |
|---|---|
| 新任务分配 | 任务负责人 |
| 截止日期调整 | 负责人和协作人 |
| 任务阻塞 | 团队负责人（在授权范围内） |
| 提交验收 | 任务创建人或验收人 |
| 验收不通过 | 任务负责人 |
| 任务完成 | 创建人及相关人员 |

任务事件和站内通知可在同一个 D1 批次中写入。

### 10.3 定时任务

第一版不依赖定时 Worker。统计先由页面请求执行查询。

后续需要以下功能时再增加独立定时 Worker：

- 每日检查逾期任务。
- 检查长期未更新任务。
- 生成每日/每周统计快照。
- 生成站内提醒。

由于 Topcoat Cloudflare Adapter 当前没有充分验证 `scheduled()` 入口，定时任务建议使用独立的 `workers-rs` Worker 实现，共享 D1 Binding。不要把常驻 Tokio 循环或不可靠的请求结束后台任务用于关键定时工作。

---

## 11. Cloudflare 免费资源与预算

> 额度会随 Cloudflare 政策变化。实际开发和上线前必须重新核对官方定价页面，不应将本节数字视为永久保证。

调研基线：

| 产品 | 免费额度参考 | 用途 |
|---|---:|---|
| Workers | 100,000 requests/day | 页面和业务请求 |
| Workers CPU | 10ms CPU/request | Rust 业务执行 |
| Workers memory | 128MB | Worker 执行内存 |
| D1 storage | 500MB/database，账户总计 5GB | 业务数据 |
| D1 reads | 5 million rows/day | 查询和统计 |
| D1 writes | 100,000 rows/day | 任务和进展更新 |
| D1 Time Travel | 7 days | 短期恢复 |
| R2 storage | 10GB/month | 后续附件 |
| R2 Class A | 1 million operations/month | 上传/列举等 |
| R2 Class B | 10 million operations/month | 下载/读取等 |
| Cron Triggers | 5 schedules/account | 后续定时任务 |

### 11.1 免费额度可行性判断

假设 100 人，每人每天产生 50 次动态 Worker 请求：

`100 × 50 = 5,000 requests/day`

相较于 100,000 次/天的调研额度，基础任务管理场景有较大余量。真正需要重点验证的是 Worker CPU、D1 并发写入和统计查询效率。

### 11.2 D1 约束

- 单个 D1 数据库有单库空间限制。
- 单数据库写操作可能因单线程执行产生排队。
- 每次 Worker 请求可执行的 D1 查询次数有限。
- 超出免费额度后请求可能失败或无法继续执行，不能假设自动无限扩容。
- 复杂统计必须建立索引、分页并减少重复查询。

### 11.3 不引入的服务

第一版不需要：

- Cloudflare KV：D1 已满足第一版持久化需求。
- Durable Objects：没有实时协作需求。
- Queues：没有大规模异步处理需求。
- Workers AI：第一版不做 AI 功能。
- Pages：Topcoat Worker 可以承载完整应用。
- R2：无附件需求时暂不启用。

---

## 12. 备份与数据安全

### 12.1 备份策略

D1 Time Travel 仅作为短期恢复手段，不是长期独立备份。

建议：

| 方式 | 频率 | 说明 |
|---|---|---|
| D1 Time Travel | 平台自动 | 恢复最近时间范围内的误操作 |
| Wrangler D1 Export | 每周 | 导出独立 SQL 备份 |
| 备份下载 | 每周 | 保存在个人受控设备或独立存储 |
| 恢复演练 | 每月 | 在独立数据库验证恢复流程 |

示例命令（按实际 Wrangler 版本核对参数）：

```bash
npx wrangler d1 export teamwork \
  --remote \
  --output=./backups/teamwork.sql
```

备份文件必须加密保存，不得提交到公开 Git 仓库。备份应至少保留多个历史周期。

### 12.2 数据保留

- 用户禁用而不物理删除。
- 任务取消或归档而不物理删除。
- 任务事件采用追加式记录。
- 进展记录保留。
- 通知可制定保留周期。
- 导出和恢复操作必须受控并留痕。

### 12.3 公司数据授权

系统由个人开发和承担费用，不代表可以未经许可将公司工作信息存入个人云账户。正式邀请同事使用前，应确认公司允许使用外部云服务，并避免收集不必要的员工个人信息、客户资料、公司机密和访问凭据。

若团队主要位于中国大陆，应在上线前实测 `workers.dev` 的访问可用性和延迟，并确认数据存储和使用符合公司要求。不能仅凭 Cloudflare 全球网络就假定所有公司网络均可稳定访问。

---

## 13. 项目目录建议

第一版采用单 Cargo Package、模块化单体，不提前拆多个 Crate。

```text
teamwork/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── package.json
├── package-lock.json
├── wrangler.jsonc
├── migrations/
│   ├── 0001_initial_schema.sql
│   ├── 0002_task_events.sql
│   └── 0003_notifications.sql
├── src/
│   ├── lib.rs
│   ├── app.rs
│   ├── pages/
│   ├── components/
│   ├── domain/
│   ├── services/
│   ├── repositories/
│   ├── auth/
│   ├── permissions/
│   └── platform/
│       └── cloudflare/
│           ├── context.rs
│           ├── d1.rs
│           └── error.rs
└── tests/
    ├── task_lifecycle.rs
    ├── permission_tests.rs
    └── metrics_tests.rs
```

模块职责：

- `pages`：Topcoat 页面和路由。
- `components`：可复用 UI 组件。
- `domain`：实体、状态机、业务规则和领域错误。
- `services`：业务用例、权限检查编排和事务用例。
- `repositories`：数据库访问抽象。
- `auth`：密码、登录和会话。
- `permissions`：角色和资源范围校验。
- `platform/cloudflare`：D1、Worker Context 和平台错误转换。

业务 Domain 不依赖 Topcoat、Worker SDK 或 D1 类型。平台专用类型不得泄漏到业务核心。

---

## 14. 测试策略

### 14.1 测试层次

| 层次 | 测试内容 |
|---|---|
| Domain 单元测试 | 状态转换、进度约束、截止日期和指标公式 |
| Service 测试 | 创建任务、分配、更新、验收、取消、权限 |
| Repository 集成测试 | D1 CRUD、分页、Batch、并发版本检查 |
| Worker 本地测试 | Workerd/Wrangler、本地 D1 Binding、Cookie |
| 线上冒烟测试 | 真实 Workers、真实 D1、登录和核心任务流程 |
| 恢复测试 | SQL Export 导入新 D1 后核对数据 |

### 14.2 核心测试场景

- 未登录用户不能访问受保护页面和 Procedure。
- 禁用用户的会话立即失效。
- 普通成员不能修改其他人的任务进度。
- 团队负责人不能操作未授权团队的数据。
- 项目成员只能访问授权项目范围。
- 已完成任务不能通过普通更新接口继续修改。
- 阻塞任务解除后回到进行中。
- 验收不通过必须记录原因。
- 任务更新与进展记录不能出现部分成功。
- 并发更新不能静默覆盖。
- 任务截止日期变更必须保留原始截止日期和事件。
- 统计结果与事件记录口径一致。

### 14.3 Worker 资源测试

真实线上环境至少测量：

- 登录请求 CPU 时间。
- 普通列表页 SSR CPU 时间。
- 任务详情页 SSR CPU 时间。
- 创建任务 CPU 时间。
- 更新进度及写入事件 CPU 时间。
- D1 查询次数、扫描行数和响应时间。
- 并发读写下的 D1 错误和排队情况。

免费计划 CPU 单次限制为 10ms，不能仅凭本地运行时间推断线上符合额度。

---

## 15. Phase 0：技术可行性验证

### 15.1 目标

在正式业务开发前，证明以下链路真实可用：

```text
Browser
  -> Topcoat SSR
  -> Rust Procedure
  -> Rust Service
  -> D1 Repository
  -> Cloudflare D1
  -> Browser receives result
```

### 15.2 版本验证

先检查并锁定：

- Topcoat 与 `topcoat-cloudflare` 的 Cargo 依赖兼容。
- Worker SDK 版本。
- Rust 工具链。
- Wasm target。
- Wrangler 版本。
- 静态资源构建和部署方式。

不要直接升级适配器锁定的 Topcoat 版本。

### 15.3 POC 功能

只实现四个页面：

1. 首页：验证 Topcoat SSR。
2. 登录页：验证 Cookie 和 Session。
3. 数据管理页：验证 D1 CRUD。
4. 任务详情页：验证表单、交互和服务端更新。

### 15.4 POC 验收清单

| 编号 | 检查项 | 通过标准 |
|---|---|---|
| POC-01 | Topcoat 初始化 | 依赖解析和构建成功 |
| POC-02 | Wasm 编译 | 生成可部署模块 |
| POC-03 | SSR | 线上浏览器能显示服务端页面 |
| POC-04 | 浏览器交互 | Signals / Expressions 正常工作 |
| POC-05 | 服务端操作 | Procedure 或等价机制能执行 |
| POC-06 | D1 CRUD | 新增、查询、修改、删除成功 |
| POC-07 | D1 Batch | 失败时不出现部分写入 |
| POC-08 | Session | 登录、刷新、注销正常 |
| POC-09 | 权限隔离 | 不同用户不能越权访问 |
| POC-10 | 线上部署 | `workers.dev` 可访问 |
| POC-11 | 并发 | 无用户状态串用和静默覆盖 |
| POC-12 | CPU | 核心请求符合免费限制 |
| POC-13 | 备份恢复 | D1 导出后可恢复到新数据库 |

### 15.5 POC 失败时的回退策略

如果 Topcoat Adapter 有不可接受的兼容问题：

1. 不开始完整业务开发。
2. 保留 Domain、Application、Repository 接口设计。
3. 评估直接使用 `workers-rs` 实现极简 HTTP/UI 层，或等待适配器修复。
4. 不为了继续开发而把业务逻辑耦合进第三方适配器。

---

## 16. 分阶段开发路线

### Phase 0：技术可行性

- 初始化兼容版本。
- Wasm 编译和 Worker 本地运行。
- SSR、交互、D1 CRUD、Session。
- 真实线上部署和资源测试。

**验收：** POC-01～POC-13 全部通过或对未通过项形成明确的替代方案。

### Phase 1：基础设施和用户体系

- 项目骨架和环境配置。
- D1 Migration。
- 用户管理和登录。
- Session 生命周期。
- 团队和成员管理。
- 角色与数据范围权限。
- 基础审计。

**验收：** 不同角色只能访问授权范围内的数据。

### Phase 2：任务和项目

- 项目管理。
- 任务创建和分配。
- 员工自主创建。
- 状态机和进度更新。
- 进展记录和操作历史。
- 任务评论或验收备注（视实际需求）。
- 任务列表、筛选、分页。

**验收：** 完整跑通主管分配和员工自主创建两条流程。

### Phase 3：统计分析

- 个人工作台。
- 团队工作台。
- 项目进度。
- 完成量和积压趋势。
- 逾期、阻塞和长期未更新任务。
- CSV 数据导出。

**验收：** 指标定义明确，统计结果可通过原始数据复算。

### Phase 4：自动化扩展

- 独立定时 Worker。
- 每日和每周汇总。
- 站内提醒增强。
- R2 附件。
- AI 总结和风险辅助分析。

**验收：** 自动任务可重复执行、失败可恢复、结果可追踪。

---
