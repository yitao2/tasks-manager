# TeamWork 多层级组织与代理管理 Spec

> 版本：0.1.0
> 日期：2026-12-18
> 状态：多层级角色、角色授予/撤销与代理授权已实现；最新 Product Core #52128217485 与 Product Worker #52128217461 对产品/测试 SHA `173fa9217e76abbe24dcdad5023b0872ff80f691` 双轨验收通过（本地/隔离环境）；后续代理授权事件幂等修复正在等待 Worker 验收
> 适用范围：单公司内部，20–100 名用户，Cloudflare Workers + D1

## 1. 目标

支持经理 → 主管 → 组长 → 成员等多层级组织关系；同一团队允许多个负责人；在负责人缺席或临时分工时，支持有范围、有期限、可撤销的代理管理。

## 2. 四类独立关系

1. **汇报关系**：每个用户最多一个直属上级，由 `users.manager_id` 表达；允许任意深度，不允许环。
2. **成员关系**：`team_members` / `project_members` 表达成员资格，不表达管理层级。
3. **永久角色**：`user_roles` 表达 global/team/project scope 下长期有效的角色与权限。
4. **代理授权**：独立记录临时代理人、被代理人、scope、权限白名单、开始/到期时间和撤销信息；不修改上述三类关系。

## 3. 多层级规则

- 不限制汇报链层数，但每个用户只有一个主要直属上级。
- 同一团队允许多个有效负责人。
- 每一级管理者必须显式获得相应 scope 的角色和权限；manager_id 不产生权限继承。
- 获得 `user:create:direct_report` 的管理者可在授权范围创建直属下级。
- 创建普通成员与授予管理角色分离。创建请求不能通过 role 参数自行创建主管/组长/团队负责人。
- 管理角色授予必须由有权主体通过独立用例完成，并写审计。
- 系统管理员可调整直属上级；任何变更必须检查祖先链并防止环。

## 4. 代理管理规则

代理授权至少包含：
- `delegator_id`：被代理的管理者；
- `delegatee_id`：代理执行者；
- `scope_type` / `scope_id`：global/team/project 范围（第一版禁止代理 global/system_admin 权限）；
- `permission_key`：逐项白名单，不能使用隐式通配符；
- `starts_at` / `expires_at`：有效时间窗口；
- `revoked_at` / `revoked_by`：撤销信息；
- `created_by` / `created_at`：创建审计。

约束：
- 代理权限不得超过被代理人在相同 scope 下当前有效的可委派权限。
- 代理不能转授、不能授予永久角色、不能执行系统管理员专属操作。
- 到期或撤销立即失效；每次授权判断均校验有效期和当前用户状态。
- 被代理人或代理执行者失去对应 Scope 的永久权限/成员资格时，相关代理记录必须永久撤销并保留事件；不能只依赖查询时过滤，否则其重新加入后可能重新生效。成员移除与级联撤销规则见 `ORGANIZATION-MEMBERSHIP-MANAGEMENT-SPEC.md`。
- 代理执行的审计事件必须记录实际操作者与被代理主体。
- 不自动向代理人发送其无权查看的任务或账号数据；代理权限必须经过资源 scope 过滤。

## 5. 任务 reopen 权限

- 全局系统管理员拥有跨资源 reopen 能力。
- 团队 scope 的 `task:reopen` 可重新打开该团队内的任务，包括归属该团队的项目任务；要求当前用户仍是该团队有效成员。
- 项目 scope 的 `task:reopen:project` 可重新打开该项目内的任务；要求当前用户同时是团队和项目有效成员。
- 两种授权同时存在时，优先记录更具体的 project scope 代理来源；团队 scope 权限不能跨团队使用。
- 代理人只有在代理授权明确包含对应 reopen permission 且 scope 匹配时才可执行。
- 所有路径仍须校验用户 active、资源 active、成员关系有效、任务状态允许 reopen。
- 缺少权限时 fail closed；不得只检查角色名称或 manager_id。

## 6. 必测场景

- 经理→主管→组长→成员任意深度链路可建立、读取和分页查询。
- 自指、把祖先设为下级、形成环的汇报关系变更全部拒绝。
- 同一团队可存在多名有效负责人。
- manager_id 不会自动授予任何 team/project 权限。
- 有权限的管理人员只能创建自己直属下级，不能通过请求体伪造 manager_id。
- 普通账号不能创建/授予管理角色；管理角色授予必须走独立授权流程。
- 代理权限仅在 starts_at ≤ now < expires_at 且未撤销时生效。
- 代理过期、撤销、被代理人失去原权限/成员资格后立即失效。
- 代理不能二次转授、不能跨 scope、不能代理 system_admin。
- 代理执行的审计同时记录 delegatee 与 delegator。
- team/project reopen 必须分别匹配对应 scope permission；跨团队/项目访问拒绝。

## 7. 实施顺序

1. 完成代理授权表设计、迁移和 SQLite 约束测试。
2. 完成授权解析器，将永久授权与有效代理授权合并为明确的 effective grants，并保留来源信息。
3. 完成逐级管理角色授予用例与审计。
4. 扩展直属下级创建规则和账号管理 API。
5. 补齐 team/project reopen 权限目录、角色映射和任务策略测试。
6. 完成 D1 Batch 原子性、撤销/过期并发和跨 scope 安全验收。

远程 D1 migration、部署和公网开放仍受单独授权门禁约束。


## 8.1 代理授权来源唯一性补充

同一代理人、同一资源范围、同一权限在任意时间窗口内只允许一条未撤销的有效授权记录；即使两名不同管理者试图在重叠窗口委派相同权限，也必须拒绝。这样可以保证一次代理操作只有一个明确的 delegator 来源，任务事件审计不会因多条相同权限来源而出现不确定归属。前一授权到期后允许续期，历史记录保留。


## 9. 历史验收快照（2026-12-22；当前状态见下节）

- 多层级角色（team_manager → team_supervisor → team_leader → team_member）的授予/撤销、直属下级约束和越权拒绝已在 Product Worker Run 50787088635 的真实 Chromium + 本地 D1 Session smoke 通过。
- Team/Project Scope 代理权限来源快照、代理撤销后有效权限立即失效、代理事件 actor/delegator/delegatee 记录通过同一 Worker smoke。
- 任务 reopen 的 Team/Project Scope 权限、原因、事件和站内通知浏览器旅程通过。
- 以上属于本地 Wrangler/合成账号验收，不等于生产登录、Workers Free KDF 或远程部署。
- 当时团队/项目资源 CRUD 与 archive/restore 尚未实现；该历史状态已被后续 ORGANIZATION-RESOURCE-LIFECYCLE-SPEC.md 的实现与验收取代。


## 10. 当前验收状态（2026-12-27）

- 多层级汇报关系、Team/Project Scope 成员关系、RBAC 角色与代理授权已接入正式 Worker；逐级账号创建规则由 AccountCreationService 和 D1 repository 执行，当前凭据签发仍受 KDF Gate 阻断。
- Product Core [#52109823653](https://github.com/yitao2/tasks-manager/actions/runs/52109823653) 与 Product Worker [#52109826059](https://github.com/yitao2/tasks-manager/actions/runs/52109826059) 对产品代码 SHA `ea13507e442ec927efb69ba852b89d3727776d4f` 均完整 success；Core workspace tests/Clippy、统计窗口解析器边界测试和分析容量基准通过，Worker Rustfmt、Wasm/Clippy、原生测试、依赖审计、Age/Wrangler 本地备份恢复、SSR/Chromium、Session 故障注入、账号/组织/RBAC/统计 D1 专项及 migrations/ledger 通过。
- Team/Project 资源 CRUD、归档、恢复与级联规则已由 ORGANIZATION-RESOURCE-LIFECYCLE-SPEC.md 跟踪并接入；恢复资源不自动恢复历史成员/角色/代理。
- 上述均为本地 Wrangler/D1 与合成账号证据，不等于生产登录、Workers Free KDF 或远程部署验收。


## 2026-12-27 角色授予 API 层级与 Scope 负向矩阵更新

- 自动化新增并由 Product Worker [#520816](https://github.com/yitao2/tasks-manager/actions/runs/52081628773) 通过：经理越级授予 `team_leader`（403）、经理向非直属用户授予 `team_supervisor`（409 / Repository Guard）、经理跨 Team Scope 授予（403）、项目负责人在自身 Project Scope 授予 `project_member`（200）、跨 Project Scope 授予（403）。请求由经理/项目负责人各自的真实隔离 Worker Session 发出。
- M5 人工矩阵状态不变：自动化成功不能代替 M5-TASK-002 等人工逐角色操作；真实员工 UAT 仍受发布门禁约束。


## 2026-12-27 逐级角色授予 API 测试通过（Product Worker #52108002406）

- 在经理既有角色授予 API 测试之外，主管与组长独立 Session 的正式 Worker API 测试已通过：主管向直属下级授予 `team_leader` 成功，向末级成员越级授予由 D1 Repository Guard 返回 409，授予同级 `team_supervisor` 被应用授权拒绝；组长向直属下级授予 `team_member` 成功，向非直属用户授予由 D1 Repository Guard 返回 409，授予 `team_leader` 被应用授权拒绝。
- Product Worker #52108002406 对 SHA `cf2465db7f38033070ad3458b0ed225ba5756ff7` 完整 success；M5-ORG-003 人工逐角色操作仍待执行。
