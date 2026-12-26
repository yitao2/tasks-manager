# TeamWork 账号管理与上下级授权设计

> 文档类型：身份与组织权限专项设计（Account Management / Authorization Spec）
> 版本：0.1.0
> 日期：2026-12-17
> 状态：设计基线；实现前需完成认证技术验证与测试 Spec
> 适用范围：单公司内部，约 20–100 名员工，Cloudflare Workers + D1

## 1. 目标与非目标

### 1.1 目标

- 不开放公开注册，任何普通用户均不能自行创建登录账号。
- 系统管理员可创建全公司账号。
- 获得明确授权的团队负责人可创建自己负责团队内的直属下级账号。
- 下级获得相应团队范围管理角色与直属下级创建权限后，可以继续创建自己的直属下级；支持经理、主管、组长等任意深度层级。
- 账号创建、上下级关系、团队归属、角色授予和账号状态均由服务端校验并审计。
- 允许一个用户加入多个团队，但每个用户只有一个主要直属上级；汇报链不限制层数，必须防止形成循环。
- 支持多名团队负责人，以及有范围、权限白名单和有效期限的代理管理授权。

### 1.2 非目标

- 不提供公开注册、邀请码自助注册或邮件注册。
- 不允许项目负责人仅凭项目角色创建公司身份账号。
- 不允许团队负责人创建其他团队负责人、系统管理员或任意提升角色。
- 第一版不做矩阵汇报、多直属上级和复杂组织架构审批流；代理管理采用明确授权、到期失效和可撤销的轻量模型。
- 第一版不接入 Cloudflare Access、邮件服务或外部身份提供商。

## 2. 核心概念必须分离

| 概念 | 代表什么 | 数据表达 |
|---|---|---|
| 身份账号 | 谁可以登录系统 | users |
| 汇报关系 | 谁是某人的直属上级 | users.manager_id（单直属上级、任意深度） |
| 代理关系 | 谁在限定范围和期限内代行部分管理权限 | 独立代理授权记录（待新增迁移） |
| 团队成员关系 | 用户属于哪些团队 | team_members |
| 项目成员关系 | 用户参与哪些项目 | project_members |
| 系统权限 | 用户可以执行哪些操作 | roles / permissions / user_roles / role_permissions（已冻结采用方案 A） |
| 资源范围 | 权限可以作用于哪些团队/项目 | 服务端 scope 校验 |

一个用户可以加入多个团队，但第一版只有一个主要直属上级。加入项目不改变直属上级，也不会自动获得账号创建权。

## 3. 账号创建权限矩阵

| 操作者 | 可创建账号 | 目标范围 | 可分配身份 |
|---|---|---|---|
| 系统管理员 | 是 | 全公司 | 普通成员、团队负责人；系统管理员角色按专门的高权限流程授予 |
| 团队经理 | 是 | 自己负责的团队 | 可创建直属主管；不能创建团队经理或系统管理员 |
| 团队主管 | 是 | 自己负责的团队 | 可创建直属组长；不能创建经理、主管或系统管理员 |
| 团队组长 | 是 | 自己负责的团队 | 仅创建直属普通成员 |
| 普通成员 | 否 | 无 | 无 |
| 普通成员 | 否 | 无 | 无 |
| 项目负责人 | 否 | 无 | 无；只能邀请已有账号加入授权项目 |
| 只读成员 | 否 | 无 | 无 |

团队角色与权限必须按资源范围授予：同一用户可在 T1 是团队负责人、在 T2 是普通成员；`user:create:direct_report` 必须绑定到具体 team_id，不能仅凭用户在任意团队拥有该权限就跨团队使用。

团队管理者创建账号时必须同时满足：
1. 当前账号状态为 active。
2. 当前用户在目标团队中具有有效的 leader 角色。
3. 当前用户具有 `user:create:direct_report` 权限。
4. 目标团队处于 active 状态。
5. 新账号的团队角色只能是当前层级允许创建的下一层角色：经理→主管、主管→组长、组长→普通成员；不得跳级或创建同级/上级角色。
6. 新账号的 `manager_id` 服务端强制设置为当前操作者，不接受客户端任意指定。
7. 新账号必须加入操作者负责的目标团队。
8. 创建操作与团队成员关系写入保持一致；失败时不得留下孤立账号。

系统管理员创建用户时可选择直属上级，但被指定的直属上级必须是有效用户。系统管理员可以创建无直属上级的顶层账号。

## 4. 上下级委派规则

### 4.1 直接下级原则

获得直属下级创建权限的管理者只能创建自己的直属下级，不能指定其他用户作为创建者，也不能将账号挂到任意第三人名下。

默认创建关系：

`new_user.manager_id = current_actor.id`

如果一个团队负责人 A 创建成员 B，则 B 是 A 的直属下级。B 不能因为是 A 的下级就自动创建账号。

### 4.2 多层级递归管理

组织链可以是 A（经理）→ B（主管）→ C（组长）→ D（成员），层数不固定。每个节点只记录一个直属上级；创建或调整上级关系时必须检查完整祖先链，禁止自指和环。

每一级管理者必须被显式授予对应 scope 的管理角色与权限。获得 `user:create:direct_report` 的管理者可以创建自己的直属下级；是否可创建下一层管理人员，取决于独立的管理角色授予权限，不允许通过普通创建请求自助提升。权限不会仅因 manager_id 沿汇报链自动继承。

### 4.3 代理管理

代理是临时授权，不改变 `manager_id`、永久 `user_roles` 或团队成员关系。代理记录至少包含被代理人、代理人、scope_type/scope_id、可代理权限白名单、开始时间、到期时间、撤销时间、创建者及审计信息。

- 代理权限不得超过被代理人在该 scope 内可委派的权限。
- 代理到期或撤销后立即失效；授权判断必须在服务端检查时间和状态。
- 代理人不得再次转授，不得代理 `system:admin` 或授予/撤销永久角色。
- 代理操作审计必须同时记录 actor 与 delegator，便于追溯。

### 4.4 不允许的操作

- 修改自己的 `manager_id`。
- 将直属上级设置为自己或自己的下级。
- 将账号移动到操作者无管理权限的团队。
- 将普通成员提升为团队负责人或系统管理员。
- 创建与操作者无汇报关系、无授权团队范围的账号。
- 通过项目负责人身份创建新的登录账号。
- 通过修改请求体中的 `role`、`manager_id`、`team_id` 绕过服务端授权。

### 4.5 汇报关系变更

第一版只有系统管理员可以修改已有用户的直属上级。团队经理、主管和组长可以查看自己授权范围内的直属下级，不可重设汇报关系。

修改汇报关系时必须：
- 校验新上级有效且非本人。
- 防止形成环（不能把自己或自己的祖先设置为上级）。
- 记录旧上级、新上级、操作者、原因和时间。
- 不自动改变团队成员关系。
- 不自动授予或撤销角色；角色与团队关系按各自规则独立处理。

## 5. 账号生命周期

账号状态：

- `pending`：账号已创建，等待首次登录/修改初始密码。
- `active`：正常使用。
- `disabled`：已禁用，不能登录，所有现有会话即时失效。
- `archived`：已归档，不可登录且不可恢复；终止当前成员关系与授权，但保留任务、审计及汇报历史。

创建账号流程：
1. 操作者通过认证中间件取得服务端身份。
2. 服务端校验 `user:create` 或 `user:create:direct_report` 及目标团队 scope。
3. 校验用户名唯一性、目标团队状态和角色白名单。
4. 生成高熵一次性初始密码；密码只在创建响应中显示一次，不记录日志。
5. 使用经 Workers 实测通过的密码派生算法存储密码哈希。
6. 在同一事务批次中创建用户、团队成员关系及冻结后的角色关联；管理员创建用户时授予基础员工角色，团队经理创建账号时仅可授予直属主管角色；团队主管仅可授予直属组长角色；团队组长仅可授予直属普通成员角色。角色授予必须同时通过服务端的角色白名单、直属汇报关系与团队 scope 校验。
7. 同一事务批次写入审计事件；任一必要写入失败，整个账号创建回滚。
8. 返回一次性初始凭据；关闭页面后不可再次读取。

员工首次登录后必须修改初始密码。密码重置由有权限的管理员/上级按其管理范围执行；重置后旧 Session 全部失效，用户下次登录必须改密。

注意：密码算法尚未通过 Workers CPU 限制验证前，不得把此流程作为生产认证开放。

## 6. 权限标识与范围

账号生命周期权限字典由 migration `0017_account_lifecycle_permissions.sql` 与 `0018_global_account_update_permission.sql` 建立。权限键与 Scope 必须同时匹配，权限存在不代表角色已获得该权限。

| Permission | Scope | 用途 | 默认授权 |
|---|---|---|---|
| `user:read:all` | global | 读取全公司账号 | system_admin |
| `user:update:all` | global | 修改全公司账号资料 | system_admin |
| `user:read:team` | team | 读取授权团队账号 | 按现有团队管理角色策略 |
| `user:create` | global | 系统级创建账号 | system_admin |
| `user:create:direct_report` | team | 创建直属下一层级账号 | 按现有经理/主管/组长逐级策略 |
| `user:update:team` | team | 修改授权管理范围内的普通账号资料 | 暂不授予任何团队角色 |
| `user:disable:all` | global | 禁用/启用全公司账号 | system_admin |
| `user:reset_password:all` | global | 重置全公司账号密码 | system_admin |
| `user:disable:team` | team | 禁用/启用授权管理范围内的直属下级账号 | 暂不授予任何团队角色 |
| `user:reset_password:team` | team | 重置授权管理范围内的直属下级账号密码 | 暂不授予任何团队角色 |
| `user:change_manager` | global | 修改直属上级 | system_admin |
| `role:assign:team_supervisor` | team | 授予直属主管角色 | team_manager |
| `role:assign:team_leader` | team | 授予直属组长角色 | team_supervisor |
| `role:assign:team_member` | team | 授予普通成员角色 | team_leader |

`user:update:team`、`user:disable:team`、`user:reset_password:team` 当前仅进入权限字典，未授予 team_manager、team_supervisor 或 team_leader。 角色授予权限则沿用既有逐级链：team_manager 仅授予 team_supervisor，team_supervisor 仅授予 team_leader，team_leader 仅授予 team_member；不得跨层级授予。不得从账号创建权限或账号读取权限推导出资料修改、禁用或重置权。后续如需开放团队级账号管理，必须先冻结管理层级矩阵，再显式写入 role_permissions 并补充跨团队/非直属/最后管理员保护测试。

权限检查必须同时检查动作和资源范围。例如，拥有 `user:create:direct_report` 并不意味着可以在任意团队创建用户。路由仍须从服务端 Session 解析 actor，并在 D1 查询/事务中重新检查 Scope 与关系状态。

## 7. D1 数据模型补充

### users

在现有 users 表增加/确认：

- `manager_id INTEGER NULL REFERENCES users(id)`：直属上级。
- `created_by INTEGER NULL REFERENCES users(id)`：创建者。
- `auth_version INTEGER NOT NULL DEFAULT 0`：认证版本。
- `status`：`pending` / `active` / `disabled` / `archived`。
- `force_password_reset INTEGER NOT NULL DEFAULT 1`：首次登录或重置后强制改密。

约束：
- `manager_id` 可空，仅用于顶层账号。
- 普通创建接口不允许客户端传入任意 `manager_id`。
- `manager_id != id`。
- SQLite 自身无法简单约束整条汇报链无环，创建/变更服务必须在事务中检查祖先链；系统管理员变更关系时必须同样检查。

索引：

```sql
CREATE INDEX idx_users_manager_status
ON users(manager_id, status);
```

### team_members 与 RBAC 角色关系

RBAC 表结构已冻结采用方案 A，详见 `docs/ACCOUNT-D1-SCHEMA-DRAFT.md` 与 DEC-0020。

- 推荐方案 A：`team_members(team_id, user_id, status, joined_at)` 只表达成员关系；团队负责人/成员角色统一通过 `user_roles` 的 team scope 表达，避免 `team_members.role` 与 RBAC 角色表形成双重事实来源。账号领域 POC 已按此方式使用 `team_leader_team_ids` 和带 team_id 的 PermissionGrant 进行验证，但这不等于生产 D1 Schema 已冻结。
- 备选方案 B：不使用 roles/permissions 关联表，直接由 `team_members.role`、`project_members.role` 和 `users.global_role` 表达角色，并由代码内固定权限映射决定授权。
- 在 A/B 冻结前，不生成正式账号/组织 migration，也不同时保留两套角色来源。
- 团队允许多个有效负责人；不创建唯一负责人索引。

### audit_logs

账号管理审计至少包含：
- `user.created`
- `user.manager_changed`
- `user.team_membership_added`
- `user.disabled`
- `user.archived`
- `user.password_reset`
- `user.role_changed`

审计中不得包含密码、初始密码、Token、Cookie 或密码哈希。

## 8. API 设计

| 方法 | 路径 | 权限 | 说明 |
|---|---|---|---|
| GET | `/api/admin/users` | `user:read:all` | 全公司用户列表 |
| GET | `/api/admin/users/:id` | `user:read:all` | 查看单个账号资料、团队/项目成员关系和角色授予历史；不返回凭据或 Session |
| GET | `/api/manager/users` | `user:read:team` | 当前负责人管理范围内的用户 |
| GET | `/api/manager/users/:id?team_id=...` | `user:read:team` + 直属下级 + 同团队成员 | 读取当前团队直属下级的受限详情，不返回邮箱、全局角色或其他团队关系 |
| POST | `/api/manager/users` | `user:create:direct_report` + 层级角色授予权限 | 在授权团队创建直属下一层级账号 |
| POST | `/api/admin/users` | `user:create` | 系统管理员创建账号 |
| POST | `/api/admin/users/:id/change-manager` | `user:change_manager` | 修改直属上级 |
| POST | `/api/manager/users/:id/reset-password` | `user:reset_password:team` | 仅在明确授予该权限后允许 |
| POST | `/api/manager/users/:id/disable` | `user:disable:team` | 仅在明确授予该权限后允许 |

API 路由前缀不是授权边界。每个请求仍须执行权限和目标用户范围校验。系统管理员和团队负责人可复用同一应用服务，但必须传入服务端计算的授权上下文。

## 9. 安全与并发约束

- 创建账号、团队成员关系、RBAC 角色关联和审计使用同一 D1 原子批次；失败不能留下部分数据。
- 并发创建相同用户名依靠唯一约束兜底，返回明确冲突。
- 并发禁用/重置账号必须递增 `auth_version` 并撤销 Session。
- 角色授予采用允许列表；客户端不能提交任意角色字符串。
- 禁止普通管理员通过修改自己的角色获得系统管理员权限。
- 最后一个有效系统管理员不得被禁用或降权。
- 账号管理操作必须写入审计；审计失败时高风险操作不得静默成功。
- 所有管理请求必须有 CSRF/Origin 保护和限流。
- 用户列表、直属下级查询必须分页，并按当前操作者的团队 scope 在 SQL 中过滤。

## 10. 测试验收矩阵

| 场景 | 预期 |
|---|---|
| 匿名用户创建账号 | 401 |
| 普通成员创建账号 | 403 |
| 项目负责人创建登录账号 | 403 |
| 团队经理创建直属主管 | 成功 |
| 团队主管创建直属组长 | 成功 |
| 团队组长创建直属普通成员 | 成功 |
| 任一层级跳过中间层级创建下级 | 403 |
| 团队经理创建团队经理或系统管理员 | 403 |
| 团队主管创建团队主管或团队经理 | 403 |
| 团队组长创建组长或管理角色 | 403 |
| 团队负责人向其他团队创建账号 | 403 |
| 团队负责人创建系统管理员/团队负责人 | 403 |
| 团队负责人伪造 manager_id | 服务端忽略或拒绝，最终直属上级必须为操作者 |
| 普通成员伪造 role=admin | 403 |
| 新成员查询直属上级 | 只返回授权范围允许的基本资料 |
| 新成员尝试创建自己的下级 | 403 |
| 管理者获得更高层级管理角色与直属下级创建权限 | 只能在自己负责团队创建角色链中的直属下一层，不能跳级 |
| 管理员修改直属上级形成环 | 拒绝 |
| 两个并发请求创建同一用户名 | 仅一个成功 |
| 创建账号时团队成员写入失败 | 用户记录也不应残留 |
| 被禁用用户使用旧 Session | 立即拒绝 |
| 密码重置后旧 Session | 全部失效 |
| 所有账号创建/重置/禁用/角色变更 | 有审计记录 |

## 11. 实施顺序

1. [已完成基础层] 完成账号层级领域策略与授权上下文，覆盖经理→主管、主管→组长、组长→普通成员逐级规则。
2. [已完成基础层] 冻结并实现 users、team_members、permissions、audit_logs、RBAC 角色与组织成员关系迁移。
3. [已完成基础层] 实现 `AccountCreationService`，固定创建者直属上级，并在签发初始凭据前执行角色/团队/直属关系授权。
4. [已完成基础层] 实现 `D1AccountCreationRepository`，同一 D1 Batch 写入 pending user、team membership、employee 基础角色、team scoped 角色和 `account.created` audit，并在写入时再次校验授权状态。
5. [已接入/凭据门禁阻断] 管理员与团队直属下级目录 API、`POST /api/admin/users`、`POST /api/manager/users` 及 Topcoat 表单已接入；生产初始凭据签发、真实登录/首次改密仍受 KDF Gate 阻断。
6. [已接入/成功凭据路径受门禁] 禁用/启用、管理员密码重置、首次改密 application ports 与 D1 adapters 已接入；auth_version、Session 撤销和审计有原子性/回归测试。真实密码变更成功路径仍受 KDF Gate 阻断。
7. [部分验收] 用户名冲突、成员/角色/审计 Batch 失败回滚与 KDF fail-closed HTTP/D1 测试已通过；真实账号创建成功响应必须等待生产 KDF 审批后再验收，不能用测试专用凭据旁路。
8. [本地自动化主要通过] 逐级角色、越权/跨团队、manager_id 伪造、并发用户名、汇报关系环、双用户隔离和账号归档等 Core/Worker/Chromium 回归已接入；生产认证闭环仍未开放。
9. 安全验收通过前保持 Worker 公网入口关闭。

## 12. 设计决定摘要

- 不开放自助注册。
- 系统管理员拥有全公司账号管理权。
- 团队经理、主管、组长分别创建直属主管、组长、普通成员；按经理→主管→组长→成员逐级创建，不允许跳级。
- 创建者默认成为新账号直属上级。
- 账号管理权限不沿组织链自动继承；代理权限独立记录、限时、可撤销且不可转授。
- 项目负责人不能仅凭项目角色创建登录账号。
- 一个用户第一版只有一个主要直属上级，可加入多个团队。
- 直属关系、团队成员关系、项目成员关系和 RBAC 权限分别建模。


## 直属上级调整 API（2026-12-18）

- 系统管理员可通过 `PATCH /api/users/{user_id}/manager` 调整直属上级；设置新上级时提供正整数 `manager_id`，明确清空上级时必须提供 `clear_manager: true` 且 `manager_id: null`，避免字段缺失被误解为清空。
- 服务端从 Session 解析操作者，并要求全局 `user:change_manager` 权限；客户端不能指定操作者或绕过权限。
- 服务层加载有效用户汇报关系，调用领域层环检测；D1 写入再次通过触发器校验经理必须 active、不能指向自身后代。
- 直属上级更新与 `manager_change_events` 不可变审计记录在同一 D1 Batch 中原子提交。
- 同一用户设置相同直属上级为幂等成功，不重复写审计。


## 多层级账号创建规则校准（2026-12-18）

本节对齐已冻结的组织角色模型与 D1 RBAC 实现，替代本文早期“团队负责人只能创建普通成员”的过时表述：

| 当前操作者团队角色 | 允许创建的直属下级团队角色 | 禁止事项 |
|---|---|---|
| 团队经理 `team_manager` | 团队主管 `team_supervisor` | 不得创建同级经理、系统管理员或越级创建组长/成员 |
| 团队主管 `team_supervisor` | 团队组长 `team_leader` | 不得创建经理、主管或越级创建普通成员 |
| 团队组长 `team_leader` | 普通成员 `team_member` | 不得创建管理角色 |

账号创建服务必须将新用户的 `manager_id` 固定为当前 Session 用户；客户端不得指定创建者、直属上级或更高角色。创建角色必须同时校验当前操作者在同一团队 scope 的有效角色/权限、目标账号 active 状态、目标用户是当前操作者的直属下级以及团队成员关系。角色授予和账号创建不能由客户端拆开调用以绕过逐级授权。

注意：`role_repository.rs` 的角色授予 guard 与 `AccountCreationService` 已共同实现 manager→supervisor、supervisor→leader、leader→member 的逐级规则；正式 Worker 已接入 `POST /api/admin/users` 与 `POST /api/manager/users`，Topcoat 管理员/团队账号目录也已接线。当前 `WorkerKdfGate` 阻断真实凭据签发，授权请求会 fail closed 503；不能把策略/表单测试或 fail-closed 结果误记为真实账号创建成功。


## 13. 历史代码交付状态快照（2026-12-19；当前状态见下节）

- 已存在 `crates/identity-domain/src/account.rs` 的多层级直属下级账号创建策略、`crates/identity-application/src/account_creation.rs` 的 `AccountCreationService` 与凭据签发端口，以及 `crates/task-worker/src/account_repository.rs` 的 `D1AccountCreationRepository`。
- D1 仓储的原子写入包含 pending user、team_members、global employee role、team scoped role、account.created audit；D1 guard 会再次校验 actor active、目标 team active、manager active、当前角色/权限及直接上级关系。团队经理/主管角色 ID 与逐级授予权限来自 migration 0005，基础 team_leader/team_member 角色来自 migration 0002。
- 现有应用层单测使用 FakeRepository/FakeCredentialIssuer，不等于真实 D1 事务集成测试。正式 Worker 尚未把 `AccountCreationService` 注册为 `POST /api/admin/users` / `POST /api/manager/users`；生产 `InitialCredentialIssuer` 也必须等待 BLK-001/013 的 KDF/Workers CPU 证据，因此账号创建入口继续 fail-closed。
- 只读管理员/直属下级目录 API 已连接正式 Worker；重置密码、禁用/启用 application ports 与仓储尚未实现。目录完成不等于完整账号生命周期完成。


## 2026-12-24 账号资料 API/UI 与状态权限实现更新

- 管理员账号资料更新不再停留在 SQL primitive 阶段：正式 `PATCH /api/admin/users/{user_id}` handler 已注册到 Worker；账号目录 UI 已加入管理员资料编辑表单，支持 display_name 修改、邮箱设置和显式清除邮箱。
- PATCH 不允许更新 username、密码、状态、manager、RBAC 或成员关系；缺省字段保持不变，成功写入与 `account.updated` 审计使用同一 D1 Batch，审计不保存 PII。普通成员无 `user:update:all` 权限。
- 真实浏览器 E2E、审计元数据与本地 D1 read-back 已加入 Worker smoke；截至本次记录，最新 Worker #493 尚待完整执行，不提前标记端到端验收通过。
- 账号禁用/启用仓储现在在上下文读取和原子 UPDATE 两处均要求 active `system_admin` + 专用全局 `user:disable:all`；不可仅凭旧 `system:admin` grant 通过。对应 SQL 文件和 SQLite 回归已加入。
- 账号创建、首次/强制改密和密码重置入口仍未开放，生产初始凭据/KDF 必须先通过 Workers Free KDF 门禁；不因目录、资料更新或状态管理入口已经接入而放宽。
## 2026-12-24 账号资料 PATCH 409 根因和修复

- 资料 PATCH 的 Worker D1 参数将 update_display_name / update_email 标志绑定为文本 "1"/"0"。SQLite 查询中裸参数与整数 1/0 比较导致条件 UPDATE 未命中；现已在更新 SQL 中显式转换为 INTEGER。
- 测试夹具已改用相同文本参数，确保不再用 Python integer 测试替代真实 Worker 绑定。审计 SQL 对标志显式转换为 INTEGER，requested_fields metadata 保留 JSON number。
- Browser smoke 会在 PATCH 失败时输出响应错误体；同时通过 account.updated 列表过滤与 CSV 下载验证资料更新事件完整可检索且不泄露 PII。
- Product Core 已对修复 SQL 测试通过；最终 Worker/Chromium 结果仍待最新主线 run 完成。

## 2026-12-24 账号资料 PATCH 最终 SQL 边界校准

- D1 资料更新字段标志由 Worker 以 Text `"1"/"0"` 绑定，SQL 必须 CAST 为 INTEGER；测试也使用相同文本绑定。
- 显式清除邮箱时 Worker 传 SQL NULL。长度保护条件已加入 `?4 IS NULL OR length(?4) <= 320`，否则 NULL 会使 WHERE 条件变为 UNKNOWN 并导致更新 0 行。
- 回归同时覆盖缺省邮箱保留、NULL 清除、空字符串清除、邮箱唯一冲突、审计失败原子回滚；审计 `requested_fields` 的 JSON 标志继续转换为 numeric values，不包含 PII。
- 当前 Worker 完整浏览器验收待 Run `51510673590`，不得把 Core SQL 回归单独视为完整 UI 通过。


## 2026-12-24 管理员账号详情接口

- 新增正式 Worker `GET /api/admin/users/{user_id}`，仅接受具有全局 `user:read:all` 的 BusinessApi Session。
- 返回字段：登录名、显示名称、邮箱、账号状态、直属上级 ID、创建者 ID、创建时间、团队/项目成员关系及角色授予/撤销记录。
- 明确不返回 password_hash、auth_version、Session/Token、KDF 参数或一次性初始密码；该详情接口不允许写入。
- 账号目录仅对全局账号读取权限显示“查看详情”；管理员可展开查看，不把管理者的团队 Scope 读取权限升级为公司级详情权限。
- API/页面已接线，当前 SHA 的 401/403/404、字段脱敏、D1 关联查询和浏览器旅程仍待集中验收。


## 2026-12-24 团队管理者直属下级详情

- 新增 `GET /api/manager/users/{user_id}?team_id=...`，要求 active BusinessApi Session、当前 team Scope 的 `user:read:team`、操作者在该团队 active membership，以及目标用户是操作者直属下级且在同一团队 active membership。
- D1 查询在读取目标用户时再次检查上述关系，不能仅凭前置权限查询结果放行。
- 返回范围仅包含当前授权团队成员关系、该团队所属项目成员关系，以及该团队/其项目 Scope 的角色授予历史。
- 不返回 email、global role、其他团队成员关系、其他团队项目关系、password_hash、auth_version、Session/Token 或初始密码。
- 管理者目录“查看详情”复用详情面板，但请求独立 manager endpoint；切换团队会重载目录，不能将一个团队的详情缓存并复用到另一个团队。
- 当前 SHA 的跨团队/非直属/撤销权限/浏览器切换 Scope 测试待集中执行。


### 管理员详情权限重查

`GET /api/admin/users/{user_id}` 在前置权限检查后，读取目标账号的 SELECT 还需重新检查 active system_admin 和全局 `user:read:all`，避免权限变更竞争窗口。团队管理者详情则在目标账号 SELECT 中重复检查 team membership、直属上级和团队读取权限。

## 2026-12-25 账号终态归档规则（用户确认 BLK-035 方案 A）

archived 是不可逆终态，不等同于禁用，也不保留任何可重新生效的当前组织授权。

1. 账号必须先为 disabled；pending/active 账号直接归档必须拒绝。
2. 归档使用单一 D1 Batch 原子提交：设置 status=archived、递增 auth_version、撤销所有活跃 Session、结束该用户全部 active team_members/project_members。
3. 同一 Batch 撤销该用户作为 delegator 或 delegatee 的全部 active permission_delegations，并追加对应不可变 delegation events 和 account.archived audit。审计或任一关系撤销失败时整批回滚。
4. 撤销该用户全部 Team/Project Scope 的 active user_roles；不得保留可在未来自动复活的有效角色。
5. 必须先为该账号仍 active 的直属下级重新指定有效直属上级；归档仓储再次验证不存在 active direct reports，防止检查与写入之间的竞态。
6. 不得归档最后一名 active system_admin；归档完成后至少保留一名 active system_admin。
7. 保留任务、task_events、audit_logs、任务创建者/负责人 ID、原有 manager_id 等历史事实；不删除或改写历史业务数据。
8. 不提供归档撤销/恢复 API。误归档只能经独立、受审计的数据修复流程处理。
9. 管理页面需区分 disabled 与 archived；归档后用户不能登录，不能作为成员、角色持有人或代理关系任一方重新参与授权。

最低测试矩阵：状态前置与并发冲突；Session 全部失效；团队/项目成员关系终止；双向代理授权撤销和事件；直属下级未迁移拒绝；最后管理员保护；任务和审计历史保持；中途审计/关系写入故障时原子回滚。


## 14. 当前正式 Worker 账号生命周期实现状态（2026-12-26，覆盖第 13 节历史快照）

- 正式 Worker 已注册 `POST /api/admin/users` 与 `POST /api/manager/users`；创建服务和 D1 Batch 会写入 pending account、团队成员关系、基础/Scope 角色与审计。创建 API 仍受生产初始凭据/KDF Gate 约束，不代表真实凭据可以签发。
- 正式 Worker 已注册管理员账号资料 PATCH、账号禁用/启用、管理员密码重置、账号详情和终态归档 API。`WorkerKdfGate` 继续 fail closed：涉及真实密码派生/验证/初始凭据签发的路径在算法审批和 Workers Free 资源证据通过前不能供员工使用。
- BLK-035 已采用方案 A；账号归档 API 为 `POST /api/admin/users/{user_id}/archive`，只允许归档 disabled 账号，原子撤销 Session、Team/Project 成员关系、Scope 角色和双向代理授权，保留业务/审计历史，不可恢复。
- Product Worker Run [#51875602489](https://github.com/yitao2/tasks-manager/actions/runs/51875602489) 对当前账号/组织/权限/Session/归档相关代码的本地 D1、fresh migrations、SSR/Chromium 和专项 smoke 全量通过。该结果不解除 KDF Gate，也不代表远程 Cloudflare/生产凭据验收。
- 历史第 13 节中“账号创建 HTTP API 尚未注册”“禁用/启用与密码重置 ports 尚未实现”等描述仅代表 2026-12-19 当时状态，不再作为当前实现结论。


## 14. 当前代码与验收状态（2026-12-27）

- `AccountCreationService`、`D1AccountCreationRepository`、`POST /api/admin/users` 和 `POST /api/manager/users` 已接入正式 Worker；系统管理员创建非 system_admin 账号，团队经理/主管/组长只能逐级创建直属主管/组长/普通成员。
- 账号创建表单角色/团队必填矩阵由 Product Worker #51954507518 通过；账号创建管理员/团队经理 HTTP 路径的 KDF fail-closed、无 Cookie/无初始密码/无 D1 半成品由 #51919367186 与 #51920376856 通过。
- `test_account_creation_repository.py` 覆盖 system_admin 创建顶层 manager、manager/supervisor/leader 只能创建下一层、leader 不能创建 supervisor、客户端不能覆盖 manager_id、Batch 审计失败回滚等策略。
- Product Worker #51978743802 对 SHA `8314153fe7dbd9c1be7f7bbe756a7955f0fa6a88` 完整 success，40/40 Worker 原生测试通过；Product Core #51981103018 success。
- 当前 KDF Gate 仍 fail closed，因此不能发放真实初始密码、创建真实员工账号、完成首次改密或真实登录；这属于未关闭发布门禁，不代表账号创建 API/角色策略尚未实现。
