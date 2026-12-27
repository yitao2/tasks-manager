# TeamWork 团队与项目资源生命周期 Spec

> 版本：0.1.0
> 日期：2026-12-22
> 状态：归档方案 A 已由用户确认（2026-12-23）；Team/Project CRUD/API/UI 已接入；本地 Worker/Chromium 与 D1 migration 自动化已通过，人工 UAT 和生产验收仍未完成
> 对应产品 WBS：ORG-03、TASK-01
> 目标运行环境：Cloudflare Workers + D1；当前自动化证据仅来自本地 Wrangler、隔离 D1 和合成账号

## 1. 目标与当前缺口

本 Spec 定义团队和项目资源本身的创建、元数据维护、归档与恢复。它与成员关系管理、账号汇报关系及 RBAC 角色分开：

- 团队资源：teams。
- 项目资源：projects，必须属于一个团队。
- 成员资格：team_members / project_members。
- 直属汇报关系：users.manager_id。
- 永久授权：user_roles。
- 临时代理：permission_delegations。

Team/Project 资源 CRUD/API/UI 已实现：Team 创建、编辑、归档、恢复；Project 创建、编辑、归档、恢复；页面入口为 /teams 与 /projects。正式 Worker 路由位于 /api/teams、/api/projects 及对应子资源路径。Product Worker #52128217461 对 main SHA 173fa9217e76abbe24dcdad5023b0872ff80f691 完整通过，其中包含资源生命周期 Chromium、D1 migration/ledger 和备份恢复回归。此处的“已实现/自动化通过”不表示已经部署到生产 Worker。

已有 D1 Schema 已具备：
- teams.status 与 projects.status：active | archived。
- teams.team_key 全局唯一；projects(team_id, project_key) 组合唯一。
- teams.created_by/created_at/updated_at 与 projects.created_by/created_at/updated_at。
- 权限目录已有 team-scope team:manage、project-scope project:manage / project:manage_members。
- team_manager 具备 team:manage；project_leader 具备项目管理权限；当前永久授予 team_manager 和 project_leader 由系统管理员专门授权。

## 2. 产品边界与资源不变量

1. 团队和项目均采用软归档，禁止物理删除。
2. team_key、project_key、项目的 team_id 创建后不可修改；资源主键不复用。
3. 团队可以有多名有效管理者；不能新增“唯一团队负责人”约束。
4. 项目始终属于一个团队；不能通过 PATCH 将项目迁移到另一个团队。跨团队迁移应作为单独的数据迁移/权限重建流程，不属于 V1。
5. manager_id 不会自动授予团队或项目管理权限；角色必须是同 Scope 的显式 RBAC 授权。
6. 创建、编辑、归档、恢复及其审计记录必须原子提交；失败不得留下部分写入。
7. 资源归档不物理删除任务、进展、事件、通知或历史审计。
8. 正常目录、任务列表与统计不得把 archived 资源作为可操作资源返回；管理员可以通过明确的 archived 筛选查看归档资源。
9. 所有更新使用服务端 Session 身份、权限 Scope 和乐观锁；客户端不能提交 actor_id、created_by、status、version 或权限作为可信事实。

## 3. 管理权限建议

### 3.1 团队

| 操作 | 推荐授权 | 约束 |
|---|---|---|
| 创建团队 | 仅 system:admin | 创建时必须指定一名 active 初始团队经理 |
| 编辑团队名称/说明 | system:admin 或该团队 Scope 的 team:manage | 当前实现中 team:manage 仅授予 team_manager；team_key 不可修改 |
| 归档/恢复团队 | 仅 system:admin | 高影响操作会级联处理所有子项目及其授权 |
| 查看 active 团队 | 现有团队目录 RBAC | 只返回当前用户有效成员/权限范围 |
| 查看 archived 团队 | 仅 system:admin | 必须显式指定状态筛选 |

团队创建时的初始经理由系统管理员指定。创建事务必须同时建立：
- teams 资源；
- 初始经理的 team_members active 成员关系；
- 初始经理在该 Team Scope 的 team_manager 角色；
- team.created、成员加入及角色授予审计。

初始经理必须是 active 账号；不得在请求体中指定 created_by 或 granted_by。团队经理角色授予继续遵循现有“只有系统管理员可授予 team_manager”的 RBAC 规则。

### 3.2 项目

| 操作 | 推荐授权 | 约束 |
|---|---|---|
| 创建项目 | system:admin 或所属团队 Scope 的 team:manage | 团队必须 active；操作者必须是该团队有效成员或系统管理员 |
| 编辑项目名称/说明 | system:admin、所属团队的 team:manage 或项目 Scope 的 project:manage | project_key/team_id 不可修改 |
| 归档/恢复项目 | system:admin、所属团队的 team:manage 或项目 Scope 的 project:manage | 只影响该项目，不影响同团队其他项目 |
| 查看 archived 项目 | system_admin 或所属 active Team 的 team:manage | 必须显式指定状态筛选；归档后项目角色已撤销，项目负责人不能凭历史角色恢复 |

项目可选指定 initial_project_leader_id：
- 若指定，必须由 system_admin 操作；目标账号必须 active 且是项目所属团队的 active 成员。
- 同一原子事务建立项目、project_members、project_leader 角色和审计。
- team_manager 创建项目时可以不指定项目负责人；此时项目保留为有效项目，但在系统管理员显式授予 project_leader 之前，不能由普通项目成员执行 project-scope 成员管理。
- 不允许通过创建项目请求体绕过现有角色授予白名单；不得在此 Spec 中放宽 RoleManagementService 的角色授予边界。

## 4. API 契约建议

所有写 API 使用 BusinessApi Session；身份必须来自已验证 Session。

| 方法 | 路径 | 语义 |
|---|---|---|
| POST | /api/teams | 创建团队并指定初始团队经理 |
| PATCH | /api/teams/{team_id} | 更新团队名称/说明，要求 expected_version |
| POST | /api/teams/{team_id}/archive | 归档团队 |
| POST | /api/teams/{team_id}/restore | 恢复团队资源 |
| POST | /api/teams/{team_id}/projects | 在指定团队创建项目 |
| PATCH | /api/projects/{project_id} | 更新项目名称/说明，要求 expected_version |
| POST | /api/projects/{project_id}/archive | 归档项目 |
| POST | /api/projects/{project_id}/restore | 恢复项目资源 |

创建请求只允许业务字段：
- Team：team_key、name、description、initial_manager_id。
- Project：project_key、name、description、可选 initial_project_leader_id。

更新请求只允许 expected_version、name、description。

字段建议约束：
- key：trim 后 1–48 个字符；采用小写字母、数字和连字符；首尾必须为字母或数字。
- name：trim 后 1–120 个字符。
- description：可空，最多 2,000 个字符；空白字符串规范化为 null。
- 所有文本长度按 Unicode 字符而非 UTF-8 字节数校验；SQL 使用参数绑定。

当前 API 错误映射：401 `unauthenticated`；403 `permission_denied`；404 `resource_not_found`；400 `invalid_resource_input` 或无效路径 ID；409 `resource_state_conflict`（包括 key/状态/expected_version 冲突）；503 `organization_resource_unavailable` 或 `authentication_unavailable`。不要通过不同错误暴露跨团队资源是否存在。

列表 API 扩展：
- 普通请求仍只返回 active、当前用户可见的资源。
- system_admin 可以明确请求 status=archived 或 status=all。
- 普通管理者不能通过查询参数枚举无权团队/项目或 archived 资源。

## 5. 归档与恢复语义——已决策采用方案 A

归档必须对资源操作立即生效；资源 archived 后不能创建新任务、更新归属、授予新 Scope 角色或建立新成员关系。历史任务、进展、事件和通知保留，不能物理删除。

两种语义：

### 方案 A：永久终止旧成员授权（推荐，最小权限原则）

归档相当于结束该资源下的所有成员关系：
- 归档项目：将 active project_members 标记 inactive，并在同一 D1 原子批次中通过既有成员生命周期触发器撤销该 Project Scope 下所有角色，以及目标用户作为 delegator/delegatee 的代理；追加不可变代理事件和审计。
- 归档团队：归档所有 active 子项目；将该团队 active team_members 标记 inactive。复用现有 team_members 级联触发器，终止全部下属 project_members，并永久撤销团队及其所有子项目 Scope 的角色和代理。
- 恢复项目/团队只把资源状态改为 active，不恢复任何旧成员关系、角色或代理。用户必须被重新加入并重新授予角色。
- 恢复团队不会自动恢复其子项目；子项目需要逐个显式恢复。
- 团队恢复时需指定一名新的 active 初始经理，并在同一批次重建其 team membership + team_manager 角色。

优点：与已冻结的“成员移除后重新加入不恢复历史授权”规则一致；避免数月后恢复资源时旧权限突然复活。缺点：归档/恢复会导致管理者重新建立成员和角色关系，操作成本较高。

### 方案 B：可逆暂停并原样恢复成员授权

归档只切换资源 status，不改变 team_members/project_members/user_roles/permission_delegations；资源 archived 期间通过查询和授权解析统一拒绝所有 Scope 权限。恢复后自动恢复原有成员、角色和代理。

优点：恢复简单、保留原组织关系；缺点：恢复时可能重新激活长期未复核的旧授权，与成员移除永久撤权规则不一致；必须确保授权解析器的每一个直接/代理查询都同时验证资源状态，不能只验证其中一条路径。

### 已决策

用户于 2026-12-23 明确选择方案 A。方案 B 已排除，不再等待额外确认。归档/恢复必须按本节方案 A 实现，不能降级为仅更新 status。团队恢复需由系统管理员指定新的 active 初始经理，并在同一 Batch 创建新的 team_members 关系与 team_manager 角色；这是创建新授权，不是恢复历史授权。团队恢复不自动恢复子项目。

## 6. D1 迁移与事务要求

建议新增 0013_organization_resource_lifecycle.sql，只在本地/CI 首次验证：
1. 为 teams/projects 增加正整数 version，初始为 1；metadata update 使用 WHERE id=? AND status='active' AND version=? 并递增版本。
2. 扩展 audit_logs.action 检查约束，新增 team.updated、team.archived、team.restored、project.updated、project.archived、project.restored；按既有 0012 模式重建表时完整保留 ID/历史行、索引和 append-only triggers。
3. 不允许改变团队/项目主键、key 或 team_id；不删除已有任务和事件。
4. 迁移必须检查旧审计行计数/ID 集合一致，且新的 action Check 只允许明确白名单。
5. 如果采用方案 A，归档/恢复写入的资源状态、成员状态、授权撤销、delegation events、审计写入必须同一 D1 Batch。
6. 任何 Batch 中间语句失败（特别是 audit_logs / permission_delegation_events 写入失败）必须回滚资源状态和全部子操作。

现有迁移 0010 的成员撤权触发器会在 active → inactive 时撤销 Scope user_roles 与相关 permission_delegations，写代理撤销事件和成员审计；可以作为方案 A 的基础，但必须验证团队归档级联所有子项目、重复请求幂等与失败整体回滚，不能仅凭现有成员移除测试推断归档安全。

## 7. UI 交付要求

沿用现有 /teams、/projects 页面，按 API 授权能力显示操作：
- 团队：系统管理员创建团队；系统管理员/该团队 team_manager 编辑名称、说明；归档/恢复只显示给系统管理员。
- 项目：system_admin 或同团队 team_manager 创建；授权的项目负责人和团队经理编辑；项目负责人/团队经理可归档；恢复仅 system_admin 或所属 active Team 的 team_manager 可执行，因为归档会撤销项目 Scope 角色。
- 表单包含 key、名称、说明、初始负责人（按权限显示）；key 创建后只读。
- 归档与恢复必须二次确认，展示影响范围（团队归档包含多少子项目、成员/权限将被终止）。
- 列表提供 active/archived 筛选；非管理员不可枚举 archived 资源。
- 显示加载、成功、校验失败、权限拒绝、冲突重试和服务端失败状态；不使用静态演示数据。

## 8. 独立验收矩阵

### 创建与更新
- 匿名创建/编辑 -> 401。
- 非 system_admin 创建团队 -> 403；系统管理员创建团队必须指定 active 初始经理。
- 创建团队时 team、初始成员、team_manager 角色、审计原子成功/失败。
- 系统管理员或正确 team_manager 修改团队名称/说明成功；跨 Scope 管理者拒绝。
- 团队 key 更新被拒绝；同名/重复 key 行为稳定且唯一冲突 -> 409。
- 系统管理员/同团队 team_manager 创建项目成功；跨团队、inactive team、越权操作者拒绝。
- 项目初始负责人必须 active 且是所属团队成员；仅 system_admin 可以同时授予 project_leader。
- 项目 team_id/project_key 创建后不可修改。
- stale expected_version 的并发修改只允许一个成功，其余 409；失败不写审计。
- 输入空白、超长、非法 key、NUL/control 字符和 Unicode 边界均有测试。

### 归档/恢复（方案 A）
- 归档项目后成员变 inactive；Project Scope 角色和所有涉及目标成员的代理永久撤销；任务历史保留。
- 归档团队后所有子项目 archived；团队及各项目成员 inactive；所有对应 Team/Project Scope 角色、代理永久撤销。
- 归档事件、成员移除事件、代理撤销事件和审计 actor/scope/target 正确且 append-only。
- 恢复仅恢复资源 active，不恢复成员、角色或代理；恢复团队不自动恢复子项目。
- 恢复后必须重新加入用户、重新授予角色；旧代理永不恢复。
- D1 Batch 的每个关键语句注入失败，资源状态、成员、角色、代理、审计和 delegation events 全部回滚。
- 重复归档/恢复使用幂等或稳定 409 语义；并发归档和成员增删不能留下孤立授权。
- archived 资源不能被新任务、任务改属或成员/角色/代理新增操作引用；历史任务/事件仍保留并遵守管理员可审计边界。

### 安全与 UI
- team_manager 只能管理自己的 team；project_leader 只能管理自己的 project；不能横向或向上访问。
- manager_id 不能替代 RBAC；代理人不能凭过期或已撤销代理执行资源管理。
- 所有接口匿名 401、越权 403/404、D1 故障 503、无数据不泄露资源存在性。
- 浏览器真实 Session E2E 覆盖 team/project create/edit/archive/restore、冲突和失败回滚。
- Rust 改动通过 cargo fmt --all -- --check、workspace tests、Clippy、Wasm 构建与完整 Worker smoke。

## 9. 实施顺序与发布边界

1. 归档方案 A 已决策关闭；按已冻结语义完成实现。
2. 新增 Application/domain 对团队/项目生命周期用例，不把 D1 SQL 填进 UI。
3. 增加 repository ports、D1 adapters 与 0013 migration。
4. 实现 API，统一 Session/authorization/error/optimistic-lock 契约。
5. 实现 /teams、/projects 管理 UI。
6. 运行 Rustfmt、workspace tests、Clippy、Wasm build、migration/ledger、Worker SSR/API、真实 Chromium CRUD E2E。
7. PR 继续 Draft；不远程迁移、不部署、不打开公网。以上操作仍受 BLK-005 独立授权门禁约束。


## 10. 决策落地状态（2026-12-23）

- 归档/恢复采用方案 A，决策来源为用户明确指示。
- 归档涉及的资源状态、成员状态、永久角色撤销、代理撤销、不可变代理事件与资源/成员审计必须同一 D1 Batch。
- 恢复不恢复原成员、角色、代理。Team restore 必须由 system_admin 指定新 active team_manager，创建新 membership/role；Project restore 只恢复资源状态，不恢复 project_members。
- Team restore 不自动恢复子项目；每个项目必须单独恢复。
- 实施前置决策已全部关闭；剩余工作是实现与验证，不应再把本 Spec 标注为“待用户确认”。


## 11. 当前实现与浏览器验收状态（2026-12-27）

- Team 资源已接入创建、编辑、归档、恢复；Project 资源已接入创建、编辑、归档、恢复。正式 Worker API 分别位于 `/api/teams`、`/api/projects` 及对应子资源路由；Topcoat 页面入口为 `/teams` 和 `/projects`。
- Team archive 通过 D1 trigger 级联归档所有子 Project，并撤销成员关系、Scope 角色和代理；Team restore 必须指定新的 active 初始经理，只重建该经理的 Team membership 与 `team_manager` 角色，不恢复子 Project。
- Project restore 只恢复资源状态，不自动恢复历史 Project membership、角色或代理。
- 修复团队经理项目目录的状态筛选权限：具有授权 Team `team:manage` 的团队经理可以筛选本 Team 的 archived Project 并执行恢复；其他角色不会因此获得恢复权限，服务端仍按 Team Scope 过滤。
- `crates/task-worker/scripts/organization-resource-lifecycle-browser-smoke.mjs` 已接入 `ui-smoke.sh`；Chromium 旅程覆盖 Team/Project 创建、编辑、归档、恢复、Team 级联归档、Team 恢复不恢复 Project、Project 恢复不复活成员/角色，以及 archived Project 跨 Team 隔离。最新 Product Worker #52128217461 已完整通过。
- `test-organization-resource-lifecycle.py` 继续覆盖 D1 事务回滚、恢复时重新指定经理、历史角色/成员不复活和级联关系；Product Worker #51980436988 已通过 Age/Wrangler local D1 round-trip、SQLite integrity/foreign_key 与 15 类关系快照。
- 以上均为本地 Wrangler/D1 和合成账号证据；生产远程 D1、生产 Time Travel/异地介质、正式部署和员工 UAT 仍未验收。
