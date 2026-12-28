# TeamWork 管理员操作手册（验收草稿）

> **2026-12-28 最新本地/隔离自动化状态：** Product Worker #838 [Run 52264403010](https://github.com/yitao2/tasks-manager/actions/runs/52264403010) 对产品代码 SHA `980eb730e2b312be040b08a0cf6c5ba65aacbb8a` 完整通过：56 个实际步骤成功，只有 `Install cargo-audit` 因缓存命中 skipped，依赖审计主体实际通过。Product Core #631 [Run 52266126703](https://github.com/yitao2/tasks-manager/actions/runs/52266126703) 与 Product Worker #839 [Run 52266126685](https://github.com/yitao2/tasks-manager/actions/runs/52266126685) 对最终同步 SHA `c5dc7e49c6efafce18c68d5ae90e3a9ffdbeaac8` 均终态 success；Core 16 个实际检查通过，Worker 56 个实际步骤成功、1 个缓存安装步骤 skipped、0 failure。覆盖 KDF Web Crypto/CSPRNG 候选 Runtime、管理员重置 Chromium、Session/改密 D1 Batch 回滚、组织/账号/RBAC/Analytics、Age/Wrangler 本地恢复和 fresh migrations/ledger。以上均为本地/隔离自动化，不构成人工 UAT 或生产验收。M5 22 项本地/隔离人工旅程尚待操作者逐项记录；真实 KDF/凭据成功路径、远程 D1、生产灾备、部署/访问入口和真实员工试用仍未完成或未获授权。

> 状态：内部验收草稿，**不是生产操作手册**。
> 适用对象：系统管理员、获授权的团队/项目管理者。
> 版本基线：`main`；状态校准日期：2026-12-27。
>
> 产品代码验收基线：Product Core [#52134545218](https://github.com/yitao2/tasks-manager/actions/runs/52134545218) 与 Product Worker [#52134545226](https://github.com/yitao2/tasks-manager/actions/runs/52134545226) 对产品代码 SHA `ab692c1131aa38d990eb7018755a459465b8bff4` 均完整 success。Worker 包含 Rustfmt/Wasm/Clippy、local D1 备份恢复、SSR/Chromium、账号生命周期、Project Leader 归档恢复负向旅程、代理审计触发器与有效状态列表回归。两者均使用本地/隔离环境，不代表人工 UAT 或生产验收。生产 KDF/真实登录、远程 D1、生产灾备、部署和员工 UAT 未完成/未获授权；`WorkerKdfGate` 继续 fail closed。本文仍为验收草稿，不得用于生产账号发放或生产数据操作。

> **最新自动化验收状态（2026-12-27）：** 最新 Core/Worker 证据分别见 #52128217485 和 #52128217461；具体 SHA 见上方基线和 `docs/EXECUTION-PLAN.md`。自动化不代表人工 UAT 或生产验收。

> **历史验收记录：** 早期 Worker/Core 结果仅保留作历史追溯；当前唯一有效验收基线以 `docs/EXECUTION-ROADMAP-2026-12-28.md` 和 `docs/PRODUCT-DEVELOPMENT-PLAN.md` 顶部状态为准。
> **当前交付/授权边界：** 本地 KDF candidate Runtime 已通过，但只在隔离 Worker 里验证 Web Crypto/CSPRNG 正确性和故障 fail-closed；`WorkerKdfGate` 继续 fail closed，真实成功登录、Session 签发、初始凭据、改密和管理员重置仍不可用于真实员工。Remote KDF #126 在 Remote Dev 启动前失败，没有 Cloudflare 资源样本，旧 SHA 授权失效。远程 D1、生产灾备、正式部署/访问入口和真实员工试用仍须分别单独授权。本文所引 CI 均不构成人工 UAT 或生产验收。
> **当前交付/授权边界：** 本地 KDF candidate Runtime 已通过，但只在隔离 Worker 里验证 Web Crypto/CSPRNG 正确性和故障 fail-closed；`WorkerKdfGate` 继续 fail closed，真实成功登录、Session 签发、初始凭据、改密和管理员重置仍不可用于真实员工。Remote KDF #126 在 Remote Dev 启动前失败，没有 Cloudflare 资源样本，旧 SHA 授权失效。远程 D1、生产灾备、正式部署/访问入口和真实员工试用仍须分别单独授权。本文所引 CI 均不构成人工 UAT 或生产验收。

## 1. 管理职责与授权原则

系统以服务端 Session、RBAC 角色和资源 Scope 决定操作权限。页面隐藏按钮只是交互提示，不能替代服务端校验。

- **系统管理员**：负责全公司账号目录、全局账号资料、账号禁用/启用、系统只读状态、审计和运维说明。
- **团队管理者**：在被授予的 Team Scope 内管理团队成员、任务和授权范围；经理、主管、组长只能按既定逐级授权规则管理直属下一层级。
- **项目管理者**：在被授予的 Project Scope 内管理项目成员，并按该 Scope 的权限处理项目任务验收/重新打开；项目验收权限不自动授予任务字段编辑或负责人改派权限，也不因此获得团队级或全局账号管理权。
- **代理人**：只在指定 Scope、权限白名单和有效时间内代行权限；代理不改变直属上级、永久角色或成员关系，不得转授。

不要因某人是直属上级就推断其自动拥有团队/项目权限；不要通过客户端请求体传入的 user ID、role 或 scope 推断授权成功。

## 2. 用户目录与账号资料

管理入口：`/admin/users`。

当前已接入的能力包括全公司账号目录、授权团队/直属下级目录、状态与账号/显示名称筛选、游标分页、账号资料编辑，以及按权限展示的禁用/启用操作。
具有全局 `user:read:all` 的管理员还可通过“查看详情”展开账号资料、团队/项目成员关系和角色授予/撤销历史；详情不包含密码哈希、认证版本、Session 或一次性初始密码。
具有团队 `user:read:team` 权限的管理者也可在所选团队目录查看自己的直属下级详情；详情仅限当前团队及其项目关系，不显示邮箱、其他团队或全局角色。

### 2.1 账号状态

| 状态 | 含义 | 当前操作边界 |
|---|---|---|
| `pending` | 已创建，等待首次设置密码 | 创建/改密 API 与 UI 已接线；生产 KDF Gate 未关闭前无法签发/修改真实凭据 |
| `active` | 正常账号 | 可按授权使用系统 |
| `disabled` | 已禁用 | 不能登录；已有 Session 会被撤销 |
| `archived` | 已归档 | 不可登录、不可恢复；终态归档会撤销 Session、成员关系、Team/Project Scope 角色及双向代理授权，保留任务/审计/汇报历史 |

首次安装入口为 `/setup`，由运维人员预先在 Worker Secret 中配置 `AUTH_BOOTSTRAP_TOKEN`，再使用一次性令牌创建首个系统管理员。该入口目前已接入代码，但因生产 KDF 门禁尚未通过，当前仍会 fail closed，不会写入管理员账号。数据库只要存在任意用户就永久关闭 bootstrap；成功后必须删除 Worker Secret。

账号创建和重置密码依赖生产 KDF 与认证闭环，目前尚不能供真实员工使用。若 API 返回 503 `password_kdf_unavailable`，代表安全门禁主动关闭；本次不会创建账号记录或返回一次性初始密码。不得反复提交同一请求、通过 D1 手工写入账号或使用明文、弱哈希初始密码。

### 2.2 创建账号与直属下级账号

账号创建入口按当前权限显示在全公司账号目录或团队账号目录；服务端对应 API 为 `POST /api/admin/users` 和 `POST /api/manager/users`。

**系统管理员创建账号：**

1. 在全公司账号目录打开创建账号表单。
2. 可创建普通成员（团队可留空）或团队组长/主管/经理（必须选择有效团队）。
3. 可选择一个有效直属上级；留空表示创建顶层账号。系统管理员不能通过普通账号创建接口创建 `system_admin`。
4. 提交后以服务端响应为准；初始密码设计为仅在创建成功响应中展示一次，必须通过公司批准的安全渠道交付，不得写入工单、日志或任务描述。

**团队管理者创建直属下一层账号：**

| 当前角色 | 可创建的下一层账号 |
|---|---|
| `team_manager` | `team_supervisor` |
| `team_supervisor` | `team_leader` |
| `team_leader` | `member` |

1. 在自己有账号管理权限的团队目录中打开创建账号表单。
2. 选择授权团队；界面只展示当前操作者可授予的直属下一层角色。
3. 填写用户名、显示名称和可选邮箱；直属上级由服务端固定为当前操作者，团队管理者不能指定其他 manager_id。
4. 服务端会重新校验操作者 active 状态、当前团队成员关系、`user:create:direct_report` 与对应 `role:assign` 权限、目标团队和下一层角色。前端隐藏选项不能代替服务端授权。

**汇报关系后续调整：** 账号创建后的直属上级调整仅允许持有全局 `user:change_manager` 权限的系统管理员通过管理界面执行（API：`PATCH /api/users/{user_id}/manager`）。每次实际变更必须填写 1–500 字节的非空原因；服务端检查用户和新上级存在、禁止自指及汇报环，并在写入时再次校验旧关系，冲突时返回 409 `manager_relation_conflict`。团队经理、主管和组长不能自行修改直属上级，也不能通过创建账号接口把直属上级指定为其他人。

**当前安全限制：** 账号创建需要生产 KDF 签发一次性初始凭据。当前 `WorkerKdfGate` 保持 fail closed，管理员和团队管理者的创建请求均会返回 HTTP 503 `password_kdf_unavailable`；请求不会创建账号/成员/角色/审计半成品，也不会返回初始密码或 Session Cookie。该状态不是普通表单错误，不要反复盲目提交、手工写 D1、使用固定密码或绕过 KDF Gate。首个系统管理员只能通过受控 `/setup` bootstrap 流程创建；普通账号创建接口不接受 `system_admin` 角色。

### 2.3 编辑账号资料

系统管理员可以编辑目标账号的显示名称和邮箱：

1. 在全公司目录中搜索目标账号。
2. 打开该账号的资料编辑表单。
3. 只填写需要变更的字段；未提交的字段保持原值。
4. 如需清除邮箱，使用表单中的明确清除操作；不要将空字段误认为“保持不变”。
5. 保存后以服务端响应为准，重新读取目录确认结果。

该接口只允许修改 `display_name` 和 `email`，不允许修改用户名、密码、状态、直属上级、角色、团队/项目成员关系。更新与 `account.updated` 审计在同一 D1 Batch 内完成；审计 metadata 只记录变更字段，不保存邮箱或显示名称等 PII。

### 2.4 禁用与启用账号

只有持有全局 `user:disable:all` 权限的 active 系统管理员可以操作。服务端会重新检查该权限，并保护最后一个 active system_admin：

1. 确认目标账号与操作原因。
2. 执行禁用或启用。
3. 对禁用操作，确认旧 Session 已失效；不能仅根据页面状态判断。禁用会使账号的直接 Scope 角色和双向代理授权暂时不可生效，但不会撤销成员关系、角色或代理记录。
4. 启用后必须重新登录；旧 Session 不会恢复。仍未撤销、未过期且成员/Scope 条件仍满足的原授权会随账号重新 active 而恢复生效。如不应恢复旧授权，应在启用前通过正式成员、角色或代理撤销流程处理。
5. 如操作返回冲突或服务不可用，先重新读取账号状态，不要重复盲目提交。

状态接口错误码：400 `invalid_user_id`；401 `unauthenticated`；403 `permission_denied`；404 `user_not_found`；409 `archived_account_immutable`、`last_system_admin`、`account_auth_version_exhausted` 或 `account_state_conflict`；503 `authentication_unavailable` 或 `account_status_unavailable`。

团队级 `user:disable:team` 权限目前只在权限目录中定义，没有授予团队角色，也没有开放团队管理者禁用账号的入口。

### 2.5 账号归档

BLK-035 已按方案 A 冻结，账号终态归档 API/UI 已接入：

- 只能归档已禁用账号；pending/active 账号必须先按正常流程禁用。
- 归档操作由具备全局 `user:archive:all` 直接权限的系统管理员发起。
- 归档前必须先为该账号仍 active 的直属下级重新指定有效直属上级；服务端会在写入事务前再次检查，防止并发变更绕过前置条件。
- 单个 D1 Batch 原子完成：设置 `archived`、递增 auth_version、撤销全部 Session、终止 Team/Project 成员关系、撤销该账号作为 delegator/delegatee 的全部代理授权，并写入相应审计/代理事件。
- 不得归档最后一名 active system_admin。
- `archived` 是不可逆终态，不提供恢复 API；任务、任务事件、进展记录和审计历史保留，但归档账号不再具有登录、成员、角色或代理身份。

操作步骤：
1. 在全局账号目录确认目标账号为 `disabled`。
2. 检查直属下级；如仍有 active direct reports，先逐个调整汇报关系。
3. 复核账号、历史保留和授权撤销影响，确认最后一名有效系统管理员保护条件。
4. 使用“归档账号”操作并确认不可逆提示。
5. 重新读取目录，确认状态为 `archived`；核对相关 Session/成员/角色/代理已撤销。遇到冲突时先刷新详情，不要重复盲目提交。

不得通过手工 SQL 修改 `users.status` 或删除用户来替代归档 API。

归档接口错误码：400 `invalid_user_id`；401 `unauthenticated`；403 `permission_denied`；404 `user_not_found`；409 `archived_account_immutable`、`account_must_be_disabled`、`active_direct_reports_must_be_reassigned`、`active_system_admin_required`、`account_auth_version_exhausted` 或 `account_state_conflict`；503 `authentication_unavailable` 或 `account_archive_unavailable`。

## 3. 团队与项目管理

入口：`/teams`、`/projects`。

团队/项目的成员资格与角色授权是两类独立关系。加入资源不自动取得管理角色；移除成员会按已冻结规则撤销相应 Scope 授权与代理。

### 3.1 团队/项目归档规则（已冻结方案 A）

- 归档项目：停用项目成员关系，并永久撤销该 Project Scope 下角色和代理。
- 归档团队：级联归档其所有子项目；停用团队/项目成员关系，并撤销相关 Team/Project Scope 角色和代理。
- 恢复资源：只恢复资源状态，不恢复历史成员、角色或代理。
- 恢复团队：系统管理员必须指定一名新的 active 初始经理，并在同一事务中建立新的团队成员关系与 team_manager 角色。
- 恢复团队不会自动恢复子项目；每个子项目分别恢复并重新建立成员和授权。

归档前应确认影响范围；恢复后需要重新配置成员和授权，不能依赖历史授权自动复活。


### 3.2 Team / Project 操作权限与并发冲突

以下权限由服务端 `OrganizationResourceService` 强制检查；页面按钮是否显示不能替代服务端授权。

| 操作 | 允许主体 | 关键限制 |
|---|---|---|
| 创建 Team | 系统管理员 | 必须指定有效的初始经理；团队管理者不能创建 Team。 |
| 修改 Team 名称/说明 | 系统管理员，或持有该 Team Scope `team:manage` 的管理者 | `team_key` 创建后不可修改。 |
| 归档 / 恢复 Team | 系统管理员 | 归档会级联子 Project；恢复必须指定新的 active 初始经理。 |
| 创建 Project | 系统管理员，或持有所属 Team Scope `team:manage` 的管理者 | 初始项目负责人只能由系统管理员指定；团队管理者不能借创建 Project 授予他人项目管理权。 |
| 修改 Project 名称/说明 | 系统管理员、持有该 Project Scope `project:manage` 的管理者，或所属 Team Scope `team:manage` 的管理者 | `project_key` 和所属 `team_id` 创建后不可修改。 |
| 归档 Project | 系统管理员、持有该 Project Scope `project:manage` 的管理者，或所属 Team Scope `team:manage` 的管理者 | 归档会永久撤销该 Project 的成员、角色和代理。 |
| 恢复 Project | 系统管理员，或所属 active Team Scope `team:manage` 的管理者 | Project 归档已撤销历史 `project:manage` 角色；恢复只激活资源，不恢复成员、角色或代理。历史项目负责人不能凭归档前角色恢复 Project。 |

**提交与冲突处理：** 修改、归档和恢复请求必须携带页面读取时的 `expected_version`。服务端返回 409 `resource_state_conflict` 时，重新读取资源及当前版本，核对其他管理者的变更后再操作；不要重复提交旧版本。常见错误：400 `invalid_resource_input` / `invalid_team_id` / `invalid_project_id` 表示输入或路径无效；401 `unauthenticated` 表示当前 Session 不可用；403 `permission_denied` 表示缺少对应 Scope 权限；404 `resource_not_found` 表示资源不存在或不在可见范围；409 `resource_state_conflict` 表示版本/状态冲突；503 `organization_resource_unavailable` 表示存储或授权依赖不可用，应停止重复写操作并检查脱敏日志。

上述矩阵已对照 `crates/identity-application/src/organization_resource_lifecycle.rs` 的 `create_team`、`update_team`、`archive_team`、`restore_team`、`create_project`、`update_project`、`archive_project`、`restore_project` 实现，以及 Worker API 的错误码映射；本次为源码审查，尚非生产人工操作演练。
## 4. 角色、成员关系与代理授权

### 4.1 成员关系与角色授权分开管理

加入 Team/Project 只建立成员关系，不会自动授予对应管理角色；授予角色也不能替代成员关系。两者必须分别检查并分别操作。

| 操作 | 必需权限 | 关键约束 |
|---|---|---|
| 添加/移除 Team 成员 | 目标 Team Scope `team:manage_members` | 移出 Team 会同步终止其 Project 成员关系及相关 Team/Project Scope 授权、代理；重新加入不恢复旧 Project 成员关系或角色。 |
| 添加/移除 Project 成员 | 目标 Project Scope `project:manage_members` | 添加时目标用户必须已是所属 Team 的有效成员；移出 Project 会终止该 Project Scope 的角色与代理。 |
| 授予/撤销 Team 角色 | 对应 Team Scope 的 `role:assign:*` 权限 | 角色目标必须是有效成员；团队角色按逐级管理权限授予。 |
| 授予/撤销 Project 成员角色 | 目标 Project Scope `project:manage_members` | 只能管理该 Project 的成员角色；`project_leader` 仅由系统管理员授予。 |

成员关系 API 常见错误：400 `invalid_membership_request` / `invalid_team_id` / `invalid_project_id` 表示标识或请求无效；401 `unauthenticated` 表示 Session 不可用；403 `permission_denied` 表示缺少对应成员管理权限；404 `membership_not_found` 表示目标成员关系不存在或并发状态已改变；503 `organization_service_unavailable` 表示授权或存储不可用。Project 成员添加返回 404 时，先确认目标用户是否仍是所属 Team 的有效成员。

### 4.2 团队角色逐级授予

本文统一代理术语：**委派人（delegator）** 是原本直接持有并授出权限的操作者；**代理人（delegatee）** 是临时取得该权限的用户。以下“委派人可撤销”均指授权创建者/原权限持有人，不是代理人。

角色授予应遵循逐级链：

| 当前角色 | 可授予的下一层团队角色 |
|---|---|
| `team_manager` | `team_supervisor` |
| `team_supervisor` | `team_leader` |
| `team_leader` | `team_member` |

系统管理员可以在有效成员关系和目标 Scope 约束下授予/撤销团队角色；团队管理者只能在自己有效的 Team Scope 内，凭对应的直接 `role:assign:team_supervisor`、`role:assign:team_leader` 或 `role:assign:team_member` 权限，为自己的直属下一层级授予相应角色。不能跳级、不能跨 Team、不能将 `team_manager` 授予他人；`project_leader` 仅系统管理员可授予。代理取得的权限不等同于直接授予角色，不能用于绕过角色授予规则。

角色变更接口为 `POST /api/roles/grant` 和 `POST /api/roles/revoke`。常见错误：400 `invalid_role_request` / `invalid_scope` 表示角色或 Scope 输入不支持；401 `unauthenticated` 表示 Session 不可用；403 `permission_denied` 表示缺少对应角色授予权限或目标不在允许范围；409 `role_assignment_conflict` 表示成员/角色状态已变化；503 `authorization_unavailable` 表示授权或存储依赖不可用。

代理授权至少核对：委派人、代理人、资源 Scope、可代理权限、开始时间、到期时间和撤销状态。代理权限不能超过委派人当前直接持有且允许委派的权限；不能代理 system_admin，不能跨 Scope、二次转授。委派人失去直接权限、任一方账号禁用/归档、任一方成员关系失效、资源 Scope 归档、授权到期或被撤销时，代理应立即失效。授权列表的“生效中”状态按上述全部条件计算；若记录未撤销但显示“当前无效”，先核对账号、Scope 成员关系和委派人的直接角色，不要手工删除授权历史。

**代理授权操作（管理员目录 `/admin/users`）：**

1. 在“临时代理授权”区域选择 Team/Project 及具体资源范围；代理人候选列表仅从该 Scope 的有效成员中加载。
2. 权限下拉框只显示操作者在同一 Scope 直接持有、且属于可委派白名单的权限；同时必须具有对应的 `permission:delegate` 或 `permission:delegate:project`。
3. 设置开始与到期时间。浏览器将本地 `datetime-local` 转换为 Unix 毫秒，服务端按 UTC 时间戳校验；有效区间为左闭右开 `[starts_at, expires_at)`。
4. 创建后在授权列表核对委派人、代理人、权限、Scope、有效期和状态。列表只返回当前用户作为委派人或代理人的记录。
5. 委派人（创建授权的一方）可撤销自己创建的授权；系统管理员也可撤销。代理人不能撤销授予自己的授权，尝试撤销应得到 403 `delegation_revoke_denied`。撤销后刷新代理人权限快照，确认对应权限立即消失。

接口契约：`GET /api/delegations` 查询当前用户相关记录；`POST /api/delegations` 创建授权（委派人身份由当前 Session 决定，不能由请求体伪造）；`POST /api/delegations/revoke` 撤销指定记录。创建请求字段为 `delegatee_id`、`permission_key`、`scope_type`、`scope_id`、`starts_at`、`expires_at`；撤销请求只传 `delegation_id`。

稳定错误码：创建时 400 `invalid_scope`、401 `unauthenticated`、403 `delegation_not_allowed`、409 `delegation_conflict`、503 `delegation_unavailable`；撤销时 400 `invalid_delegation_id`、401 `unauthenticated`、403 `delegation_revoke_denied`、503 `delegation_unavailable`。遇到 409 时重新加载列表，不要重复提交旧请求；503 时停止重复写操作并保留请求上下文。

> Product Worker [#52134545226](https://github.com/yitao2/tasks-manager/actions/runs/52134545226) 已通过 local Worker HTTP 对照回归：仅当 D1 cause 包含 migration 0007 的固定重叠 marker 时映射为 409 `delegation_conflict`；普通 D1 审计事件触发器写入失败仍映射为 503 `delegation_unavailable`，且授权行与审计事件原子回滚。创建请求收到 503 时应停止重复写操作并保留请求上下文；503 仍可能代表真实存储故障。

同一代理人、权限和 Scope 的未撤销授权不允许时间窗重叠，即使由不同管理者创建也一样；前一授权到期的同一时刻可以开始下一条授权。代理记录及创建/撤销事件不可物理删除或覆盖。

### 4.3 汇报关系与代理授权边界

直属上级调整不是团队角色管理的一部分。仅持有全局 `user:change_manager` 的系统管理员可以调整；必须提供非空原因（最多 500 字节），并由服务端验证新旧关系、防止汇报环。团队管理者不能自行调整组织汇报链。常见错误：400 `invalid_manager_change` / `invalid_manager_change_reason` 表示目标/原因无效；401 `unauthenticated` 表示 Session 不可用；403 `permission_denied` 表示缺少全局汇报关系调整权限；404 `user_or_manager_not_found` 表示用户不存在；409 `manager_relation_conflict` 表示汇报链并发变化或关系冲突；503 `organization_service_unavailable` 表示授权或存储不可用。代理授权仍只允许在指定 Scope、权限白名单和有效时间内代行权限；不能代理 `system_admin`、不能跨 Scope、不能二次转授。委派人失去直接权限、成员关系失效、授权到期或被撤销时，代理应立即失效。

### 4.4 成员关系、角色与汇报关系故障处理

- 成员操作失败时，先核对操作者是否持有目标 Scope 的 `team:manage_members` 或 `project:manage_members`，以及目标账号是否 active。Project 成员必须先属于所属 Team；移出 Team 会终止其 Project 成员关系与相关 Scope 授权。
- 角色授予失败时，核对目标用户是否为有效资源成员、当前角色是否具备逐级授予权限、目标是否为操作者直属下一层级。不要通过代理权限绕过角色授予约束。
- 汇报关系变更只允许全局 `user:change_manager`；必须提供 1–500 字节非空原因。出现 `manager_relation_conflict` 时重新读取组织关系图，核对是否有并发调整；不得重复提交旧关系或手工更新 `manager_id`。
- 成员关系、角色和汇报关系操作均不得通过手工 SQL 修复。先保留请求 ID、目标 Scope、目标用户和错误码，再核对对应审计事件与当前关系快照。

## 5. 任务管理与验收

入口：`/my-tasks`、`/tasks/{task_id}`、团队/项目页面。

任务状态：

| 状态 | 含义 |
|---|---|
| `todo` | 待处理 |
| `in_progress` | 进行中 |
| `blocked` | 阻塞 |
| `review` | 待验收 |
| `done` | 已完成 |
| `cancelled` | 已取消 |

具备对应 Team/Project Scope `task:assign` 权限且目标成员关系有效的管理者可以分配任务；任务分配不要求目标负责人必须是操作者的直属汇报下级。管理者分配的任务默认需要验收；员工自主创建的任务默认不需要验收。提交验收不等于已完成；验收退回必须填写原因。完成或取消后的 reopen 需要相应 Scope 权限和原因。写操作使用版本号进行并发控制，遇到冲突应重新加载后再操作。

### 5.1 任务协作者与观察者

在任务详情的协作者区域，由具备相应任务管理权限的管理者选择同一有效团队/项目内的成员，并授予以下任务级角色：

- **协作者**：可读取任务和历史、提交进度、执行普通状态流转；不能编辑任务字段、改派负责人、取消任务、提交验收或重新打开终态任务。
- **观察者**：只读读取任务和历史，不能提交进度或改变状态。
- 任务级参与角色不会创建或提升团队/项目 RBAC 角色，也不会改变任务负责人。
- 成员失去对应团队/项目成员资格时，相关任务协作关系在同一数据库事务中撤销并写入审计；重新加入资源不会恢复旧协作关系。

执行协作者添加、角色变更或移除后，应重新读取任务详情和协作者列表，确认最终状态。不能只凭按钮点击或前端提示认定变更成功。

## 6. 通知、统计与审计

- **通知**：第一版只有 D1 站内通知。管理员不能假设管理链上的所有上级都会收到任务通知；收件人由通知 Spec 决定。
- **统计**：`/reports` 提供个人、团队和项目汇总、日/周/月趋势及 CSV 导出。BLK-016 已冻结：业务时区为 Asia/Shanghai，默认最近 30 天，快捷 7/30/90 天，最大 365 天，周一为周起始，统计区间左闭右开；不使用操作者浏览器时区。若页面提示“部分统计数据加载失败”，代表至少一个统计查询未成功；页面会尽量保留其他成功维度，不得把缺失维度解释为 0，应刷新重试并核对 Worker/D1 状态。团队成员工作量与团队时间统计、项目进度与项目时间统计是独立维度，一项失败不应隐藏另一项成功结果。
- **风险指标**：报表包含未来 3 个上海自然日内到期数量、逾期龄分布（1–3/4–7/8–14/15–30/31+ 天）、超过 7×24 小时未更新任务数、当前阻塞原因和当前阻塞龄（不足 1 天/1–3/4–7/8–14/15+ 天），以及任务状态与末态阻塞事件不一致计数。风险指标用于工作跟进，不是绩效评分；状态/事件不一致必须作为数据质量异常调查。
- **本人进展记录**：员工可在 `/work-logs` 查看本人提交且当前仍有权限读取的进度记录。该页面按 author + active resource membership + Scope 授权过滤；系统管理员也不会仅因具有全局管理身份而查看其他用户的本人进展。需要核对其他成员情况时，使用有权限的任务详情、统计或审计视图，不要通过伪造 user ID 查询。
- **审计**：管理员可按时间、操作者、目标对象和事件类型筛选审计记录并导出 CSV。导出文件应按公司数据安全要求保管，不得公开分享。

## 7. 系统设置、备份与恢复

入口：`/admin/settings`。当前页面和对应 API 为只读：读取系统状态、备份登记状态与 Runbook；不会执行备份、恢复、远程 migration、Time Travel restore 或部署。

备份与恢复必须遵循 `ADMIN-SETTINGS-AND-BACKUP-RESTORE-SPEC.md`：

- 远程 D1 导出、导入、Time Travel restore、创建/切换数据库、Worker 部署和公网开放均需要针对具体目标和操作的单次授权。
- 不在浏览器里执行远程数据库操作；不要把 Cloudflare API Token、Age 私钥、明文 SQL、Cookie 或 Session Token 写入仓库、日志或工单。
- 密文备份和解密密钥必须分离存放；生产备份必须位于 Cloudflare 账户/数据库之外的受控介质。
- 本地 Age + Wrangler `--local` 恢复测试通过，不等同于生产/异地灾备已验收。

### 7.1 本地合成数据恢复演练

以下命令只用于本地/隔离环境，不连接 Cloudflare 远程 D1。先在仓库根目录确认依赖已安装，再执行：

```bash
cd crates/task-worker
bash scripts/test-backup-d1-wrangler-age.sh
bash scripts/test-restore-d1-wrangler-local.sh
```

第一条使用真实 Age 密钥与真实 Wrangler local D1，在独立临时 Worker/D1 store 中验证合成多表数据的加密、解密、导出、导入和关系快照一致性。注意：测试会用严格的 npx/Wrangler shim 模拟远程 D1 的 info、Time Travel bookmark、migration ledger 和 export 调用；shim 会拒绝非预期命令，并把实际 SQL export/import/query 映射到真实 Wrangler --local 操作。因此该测试不连接远程 D1，也不验证 Cloudflare 远程 export 的真实行为。当前 main 还会分别在源库/恢复库检查 SQLite integrity_check、foreign_key_check 和 10 项业务不变量（团队 Scope、成员关系、事件/通知引用、Session auth_version、汇报历史、进度事实与 Scope 角色）。该新增检查已由 Product Worker #51976032205 的真实 Age + Wrangler local D1 步骤通过；该 Run 整轮亦已 success。第二条验证隔离本地恢复脚本，Age 解密由测试 mock 提供，D1 导入/查询使用真实 Wrangler --local。测试结束会清理临时目录。

若需核验一份已存在的密文备份，先将密文、manifest 和 Age 私钥放在仓库外且相互分离的位置，再执行：

```bash
AGE_IDENTITY_FILE="$HOME/.config/age/tasks-manager-backup.key" \
  bash scripts/verify-d1-backup.sh "$BACKUP_FILE" "$MANIFEST_FILE"

AGE_IDENTITY_FILE="$HOME/.config/age/tasks-manager-backup.key" \
RESTORE_TMPDIR="$HOME/tmp" \
KEEP_LOCAL_RESTORE=yes \
  bash scripts/restore-d1-local.sh <database-name> "$BACKUP_FILE" "$MANIFEST_FILE"
```

其中 `BACKUP_FILE`、`MANIFEST_FILE` 必须指向实际密文和 manifest；`database-name` 必须与 manifest 中的数据库名一致。恢复脚本固定使用 Wrangler `--local` 并新建隔离 store；`KEEP_LOCAL_RESTORE=yes` 仅用于检查成功恢复的本地数据目录。检查完成后，应按受控机器的数据清理要求删除该目录。不要将这些命令改成 `--remote`。

生产备份脚本 `backup-d1.sh` 会先读取目标 D1 backend、Time Travel bookmark 和 migration ledger，再执行 `wrangler d1 export --remote`；SQL export 可能短时影响数据库可用性。只有获得针对目标数据库、维护窗口和该次导出的明确授权后才可运行。脚本默认要求交互输入 `yes` 确认；`CONFIRM_D1_EXPORT_DOWNTIME=yes` 仅跳过交互提示，不构成授权，也不能替代操作人与复核人的批准。脚本只导出并加密，不执行导入、恢复、迁移、Worker 部署或绑定切换。此处的本地测试命令不会访问远程 D1。


## 8. 当前未完成事项与常见问题

| 问题 | 当前处理 |
|---|---|
| 无法登录或没有员工账号 | 登录/创建 API 已接线，但生产 KDF Gate 阻止真实凭据验证/签发；不要手工插入生产账号 |
| 需要首次改密或重置密码 | API/页面已接线，但 KDF Gate 阻止生产验证/派生；当前不可用于真实员工 |
| 需要归档员工账号 | 先禁用账号并调整仍在职直属下级，再由持有 `user:archive:all` 的系统管理员执行不可逆终态归档；最后一名有效系统管理员受保护 |
| 统计日期与趋势口径 | BLK-016 已冻结为 Asia/Shanghai、周一为周起点、左闭右开区间；仍应以页面展示的统计窗口为准 |
| 需要恢复生产数据库 | 必须执行独立授权、备份核验、恢复审批与数据核对；不能通过设置页按钮处理 |
| 普通成员看不到管理操作 | 这是预期的权限隔离；不要通过修改浏览器请求绕过 |

## 9. 管理员上线前检查清单

- [ ] 公司批准将业务数据存储在目标 Cloudflare 账户和地区。
- [ ] 生产登录、Session、首次改密、密码重置和账号创建全链路通过。
- [ ] 最后一个 active system_admin 保护与跨 Scope 权限矩阵通过。
- [ ] 团队/项目成员、角色、代理和归档恢复流程通过浏览器 E2E。
- [ ] 统计口径、公司时区和导出范围已确认。
- [ ] 生产 D1 备份介质、密钥分离、恢复演练与 RPO/RTO 有实测记录。
- [ ] 20–100 人场景负载、Worker CPU、D1 读写和错误率有测量证据。
- [ ] 用户已明确批准指定 commit 的生产部署与内部访问开放。

在以上检查未完成前，本手册保持验收草稿状态，不代表系统可以供员工正式使用。


## 2026-12-27 当前本地验收状态（覆盖下方历史记录）

Product Worker #51987697197 对 SHA `7901c13627dcdd2aaa8eb983879b5b1d8630065f` 完整 success；Team/Project 生命周期 Chromium 10 项断言通过，文档静态检查覆盖 README + docs 下全部 39 份文档（共 40 份 Markdown 文档）、62 个本地链接及全部 code fence。此前 Product Worker #51978743802 对 SHA `8314153fe7dbd9c1be7f7bbe756a7955f0fa6a88` 完整 success，40/40 原生测试通过，包含 Session Cookie 适配器级失败清理；Age + Wrangler D1 恢复、SQLite integrity/foreign_key、15 类关系快照、10 项业务不变量、SSR/Chromium、账号/组织/Session D1 专项及 migration ledger 全部通过。Product Core #51979925456 success，个人/Team/Project 统计独立 Python 参考复算通过；Auth Benchmark #51978746392 success。本文仍是验收草稿；真实 KDF 资源测量/审批、真实凭据操作、远程/生产 D1、Time Travel、外部备份介质和生产部署未获验收/授权。


## 2026-12-26 统计导出验收补充

个人、团队、项目统计 CSV summary 与 JSON summary 的逐字段一致性检查已由 Product Worker #51947711299 完整通过。百分比比较的两位小数容差修订等待 #51948408552 复验。该证据使用本地隔离 D1 合成数据，不代替真实业务数据人工复算。

- Product Worker #51948408552 已通过统计 CSV 百分比两位小数容差复验；本地合成数据 CSV/JSON 一致性验收关闭。


## 2026-12-26 晚间验收状态更新

Product Worker #51957023660 对 SHA `7578a07722ac0e936510fdc2e0df2d0e93337cef` 完整成功（46/47 success、0 failure、1 cargo-audit cache-hit skipped）。本地登录限流 D1 Batch 两种故障注入、PBKDF2 候选格式解析单测、`/setup` 拒绝路径、管理员账号表单角色/Team 约束和 OriginPolicy 默认例外认证授权矩阵均通过。手册仍为验收草稿：KDF 真实资源/算法审批、真实凭据登录、生产 D1/Time Travel、外部备份介质、部署和员工 UAT 未完成。


## 2026-12-27 文档静态校验纳入 CI

- 新增 `scripts/check-docs.py`，覆盖 15 份核心文档的本地 Markdown 链接与 fenced code block 检查。
- Product Worker #52051460796 完整 success，真实 Worker HTTP D1 Batch Cookie 清理故障注入已通过：Session INSERT 与 `session.created` audit INSERT 失败均返回 503，且无 Session/审计残留或未持久化 Cookie。该证据不覆盖真实密码登录，因为生产 KDF Gate 仍 fail closed。
- 该静态校验不替代管理员/员工在真实部署环境中的人工操作演练；所有手册继续保持验收草稿。


## 2026-12-27 组织资源生命周期最新验收状态

Product Worker [#51987697197](https://github.com/yitao2/tasks-manager/actions/runs/51987697197) 对 SHA `7901c13627dcdd2aaa8eb983879b5b1d8630065f` 完整 success；同轮文档检查覆盖 40 份 Markdown 文档、62 个本地链接及全部 code fence。Chromium 已验证管理员创建 Team 并指定初始经理、团队经理编辑授权 Team/Project、团队经理无权创建/归档 Team、Project 创建/编辑/归档/筛选/恢复、归档 Project 跨 Team Scope 隔离、Team 归档级联 Project、Team 恢复指定新经理且不恢复子 Project，以及恢复 Project 不复活历史成员/Scope 角色。团队经理在 Team 恢复后可以恢复其授权 Team 内的 Project。

同一 Worker Run 的 Rustfmt、Wasm build/Clippy、原生测试、依赖审计、Age + Wrangler local D1 备份恢复、SSR/Chromium、D1 专项和 migration ledger 均通过。cargo-audit 安装步骤命中缓存而跳过，依赖审计步骤实际执行成功。

**操作边界没有改变：** 以上是本地 Wrangler + 隔离 D1 + 合成身份验收。生产 KDF/真实登录和账号凭据签发、远程 D1、生产 Time Travel/异地介质、远程恢复、Worker 部署及员工 UAT 仍未完成/未获授权。本手册继续保持验收草稿，不能用于生产账号发放、生产数据操作或作为正式上线依据。


## 2026-12-27 当前主线状态

Product Worker [#52051460796](https://github.com/yitao2/tasks-manager/actions/runs/52051460796) 对验收 SHA `aaa8071346d74cc9306017530f5f36f2fbe45960` 完整 success；Session HTTP Cookie 清理隔离故障注入通过，默认测试路由 404。本文仍为验收草稿，不得用于生产账号发放或生产数据操作。

## 2026-12-27 Product Worker 全量验收通过：多层任务分配与 Scope 生命周期断言（#52067735725）

- Product Worker [#52067735725](https://github.com/yitao2/tasks-manager/actions/runs/52067735725) 对精确 SHA `e06b1d2562e2ea651b1f62813fff38f36d8a6747` 完整 success。Job `check` 的所有实际执行步骤均成功；`Install cargo-audit` 因工具缓存命中 skipped，但 Rust 依赖审计步骤实际执行并成功。
- 通过范围包括核心 Markdown 检查、Rustfmt、正式/隔离 Feature Wasm 构建、Clippy、Worker 原生测试、Rust/npm 依赖审计、Age + Wrangler local D1 备份恢复、Topcoat Worker artifact、SSR/Chromium、Session Cookie 失败清理故障注入、Team/Project 生命周期、账号/权限/统计 D1 专项、fresh D1 migrations 与 migration ledger。
- Chromium 任务生命周期日志明确通过管理员、team-manager、team-supervisor、team-leader 四类角色的任务分配旅程；并通过成员进度、阻塞/解除阻塞、验收退回/重提/通过、完成任务重开、取消任务重开与历史记录检查。
- 成员恢复后的审计断言按实际 Team/Project Scope 限定：只要求本次离队涉及的 Team `910000201` 与 Project `910000203` 授权/审计事件被撤销或记录，同时验证无关 Team `910000101` 的独立有效角色保留。该修复只调整测试快照范围，没有放宽产品权限或审计行为。
- 本轮提交涉及测试脚本与 CI 触发标记，不修改产品运行时代码。证据来自本地 Wrangler、隔离 D1、合成 Session 和 Chromium，不代表人工 UAT、真实认证或生产验收。
- 仍未执行远程/生产 D1、真实 Workers Free KDF 资源测量与算法审批、生产备份介质/Time Travel/远程恢复、部署、公网/内部访问开放或真实员工 UAT；相关门禁继续关闭。

