# TeamWork 多层级组织与代理管理 Spec

> 版本：0.1.0
> 日期：2026-12-18
> 状态：产品规则已冻结；代理授权与管理角色授予待实现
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
- 被代理人失去对应永久权限或成员资格时，代理授权随之失效。
- 代理执行的审计事件必须记录实际操作者与被代理主体。
- 第一版可代理权限采用显式白名单：`task:manage`、`task:assign`、`task:reopen`、`task:review`、`task:reopen:project`；账号创建、角色授予、团队管理和系统管理员权限不可委派。
- 创建代理授权要求被代理人本人在同一 scope 直接持有该权限，并拥有该 scope 的 `permission:delegate` 权限；被代理人失去原始权限或成员资格后，代理立即失效。
- 不自动向代理人发送其无权查看的任务或账号数据；代理权限必须经过资源 scope 过滤。

## 5. 任务 reopen 权限

- 全局系统管理员拥有跨资源 reopen 能力。
- 团队任务：要求当前用户在任务团队 scope 下拥有 `task:reopen`。
- 项目任务：要求当前用户在项目 scope 下拥有 `task:reopen:project`。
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

1. 已完成代理授权表设计、`0005_permission_delegations.sql` 迁移及 SQLite 约束测试（CI 待验）。
2. 完成授权解析器，将永久授权与有效代理授权合并为明确的 effective grants，并保留来源信息。
3. 完成逐级管理角色授予用例与审计。
4. 扩展直属下级创建规则和账号管理 API。
5. 补齐 team/project reopen 权限目录、角色映射和任务策略测试。
6. 完成 D1 Batch 原子性、撤销/过期并发和跨 scope 安全验收。

远程 D1 migration、部署和公网开放仍受单独授权门禁约束。
