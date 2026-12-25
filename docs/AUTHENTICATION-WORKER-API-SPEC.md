# TeamWork 正式 Worker 认证与账号生命周期 API Spec

> 版本：0.1.0
> 日期：2026-12-19
> 状态（2026-12-25）：正式认证/账号 API 与 UI 已接线；生产 KDF 仍由 fail-closed `WorkerKdfGate` 阻断真实凭据操作。Product Core Run `51710649767` 对 Rust SHA `90b8d7c` 13/13 全量通过。Product Worker Run `51713682995` 和仓库锁文件复验 Run `51715010758` 全量通过；Persist no-op Run `51716333639` 验证归档防循环。最新 Worker Run `51716632704` 对 SHA `0e95467` 全量通过（42 步全成功、39 项主检查无失败），并通过 Bootstrap HMAC 正反向、可信 CF-Connecting-IP 来源桶和 XFF 伪造隔离的真实本地 HTTP smoke。真实密码登录、改密与凭据发放仍受 KDF Gate 阻断。
> 适用范围：`crates/task-worker` 正式 Worker，不适用于 POC 模拟身份路由

## 1. 当前实现基线

正式 Worker 的认证与账号生命周期 API/UI 已完成主要接线，但尚未形成可供真实员工使用的认证闭环。以下为当前代码状态：

- `identity_repository.rs`：D1 Session 按唯一 `token_hash` 查询，并在同一 JOIN 读取 Session、账号状态、`auth_version` 与 `force_password_reset`；`authenticate_current_session` 使用 Topcoat Session TokenHash 解析服务端身份并调用 SessionAuthenticationService。
- Session Authentication / Lifecycle：校验 TokenHash、撤销/过期、用户状态、认证版本和接口用途；pending 或 `force_password_reset=true` 的账号只能调用 ChangePassword purpose。当前 Session 撤销、全部活跃 Session 撤销和审计原子写入已存在。
- Session Issue：Topcoat 生成 Cookie/Token，仅持久化 32 字节 TokenHash、用户 ID、auth_version 和有限到期时间；Session 与 `session.created` audit 使用 D1 Batch 原子提交，写入失败尝试清理刚创建的 Cookie。当前最大绝对有效期为 30 天。
- Login Application / D1：LoginService、可信 `CF-Connecting-IP`、独立 `AUTH_RATE_LIMIT_HMAC_KEY`、D1 共享限流、active/pending 凭据读取和 D1LoginSessionIssuer 已接入；LoginCredential 快照含成功响应所需的非敏感 username/display_name。
- 登录 API：正式 Worker `POST /api/auth/login` 已接入 LoginService 与 D1 组件；当前注入 `WorkerKdfGate`，所以即使限流和凭据查询正常，也会在密码验证前 fail closed，不会签发真实 Session。
- Session API：`GET /api/auth/session` 与 `POST /api/auth/logout` 已接入。Session 查询使用 ChangePassword purpose 以允许 pending 用户查看下一步；登出原子撤销当前 Session 并追加审计。
- 改密 API：`POST /api/auth/change-password` 已接入 PasswordChangeService 与 D1PasswordChangeRepository；服务端使用 ChangePassword Session，成功后原子更新 password_hash、激活 pending 账号、清除强制改密标记、递增 auth_version、追加审计并撤销旧 Session。当前 KDF Gate 阻止验证和哈希。
- 管理员重置 API：`POST /api/admin/users/{user_id}/reset-password` 已接入 PasswordResetService 与 D1PasswordResetRepository；全局 `user:reset_password:all` 和最后 active system_admin 保护在应用层/SQL 双重校验；明文初始密码仅成功响应返回一次。当前 KDF Gate 阻止初始凭据签发。
- 账号创建 API：`POST /api/admin/users` 与 `POST /api/manager/users` 已接入 AccountCreationService / D1AccountCreationRepository；系统管理员可创建非 system_admin 账号并选择有效上级，团队管理者只能在授权团队创建直属下一层级。账号、pending 状态、成员关系、角色和审计同一 D1 Batch。当前 KDF Gate 阻止初始凭据签发。
- 首个管理员初始化：`POST /api/auth/bootstrap` 与 `/setup` 页面已接入；Worker Secret `AUTH_BOOTSTRAP_TOKEN` 通过 HMAC Header 验证；只有 users 表为空才可原子创建 pending 首位管理员、global system_admin 和 account.created 审计。数据库出现任何用户后永久关闭。当前 KDF Gate 阻止凭据签发。
- UI：`/login`、`/change-password`、`/setup`、账号创建表单、管理员账号重置按钮、一次性凭据显示/复制、Session 驱动导航和顶部主动改密入口已接线。
- RBAC 约束：仅全局 system_admin 拥有当前开放的管理员重置权限。团队 `user:reset_password:team` 与 `user:disable:team` 目前只在权限字典注册，未授予任何团队角色，团队级 reset/disable 路由不开放。
- Origin / cache：正式 Worker 用 `OriginLayer::new(OriginPolicy::new())` 执行 Topcoat 0.9.0 默认来源策略，并将 `SecurityHeaders` 放在最外层自定义 Layer；未放宽 trusted origin，也不提供 Origin exemption。动态 HTML/API、404 和 Origin 拒绝响应要求 `Cache-Control: no-store`。重复值根因为共享 `audit_api::error_response` 先设置 `private, no-store`，外层又追加 `no-store`；`90b8d7c` 已让错误响应由最外层安全层统一设置缓存策略，保留 Topcoat 支持的 `ResponseHeaders::append`。静态 `/_topcoat/assets/*` 的六项安全头由 `public/_headers` 处理，Worker Layer 跳过该静态路径。
- 当前明确阻塞：生产 PasswordVerifier、PasswordHashGenerator 和 InitialCredentialIssuer 仍是 fail-closed `WorkerKdfGate`。BLK-001/013 的 Workers Free CPU/内存/并发证据和算法批准完成前，不得开放真实密码登录、初始凭据创建、改密或重置。
- 完整测试状态：Product Worker Run `51713682995` 已对本地合成 Session 与 D1 路径完成全量验收，实际通过 Origin/CSRF 代表性矩阵、动态响应 no-store、8 KiB BodyLimit、管理员/管理者账号详情、详情旧响应竞态、账号/Session/Bootstrap D1 专项和全部 migration ledger。该证据不覆盖真实登录、初始凭据签发、真实密码改密/重置或真实员工双用户旅程；这些继续受 `WorkerKdfGate` 阻断。锁文件版 `npm ci` 以 Worker Run `51715010758` 为独立复验项，逐项结果见 `docs/AUTHENTICATION-ACCEPTANCE-TEST-BACKLOG.md`。

本 Spec 定义的是 API 契约和当前实现边界。路由已注册不代表其密码路径可用，也不代表完整安全验收通过；不得把 KDF Gate、CI 旧 SHA 或静态 UI 当作真实员工认证。


## 2. 路由与用途

所有写接口均受全局 Topcoat OriginPolicy / CSRF 保护；必须使用 same-origin JSON，不提供跨域豁免。除登录外，身份均来自服务端验证的 Session；任何请求体中的 `user_id`、`actor_id`、`role`、`manager_id` 或 `auth_version` 都不能改变当前用户身份/授权结果。

| 方法 | 路径 | Session Purpose | 用途 |
|---|---|---|---|
| POST | `/api/auth/bootstrap` | 空数据库 + 一次性 Worker Secret | 初始化首个系统管理员；仅允许创建一次 |
| POST | `/api/auth/login` | 匿名入口 | 校验账号凭据并签发 Session |
| GET | `/api/auth/session` | BusinessApi 或 ChangePassword | 返回当前 Session 对应的非敏感账号状态 |
| POST | `/api/auth/logout` | ChangePassword | 撤销当前 Session，允许 pending 用户退出 |
| POST | `/api/auth/change-password` | ChangePassword | 首次登录/重置后改密 |
| POST | `/api/admin/users` | BusinessApi + user:create | 系统管理员创建账号 |
| PATCH | `/api/admin/users/{id}` | BusinessApi + user:update:all | 系统管理员修改账号显示名称/邮箱 |
| GET | `/api/admin/users` | BusinessApi + user:read:all | 全公司账号分页 |
| GET | `/api/admin/users/{id}` | BusinessApi + user:read:all | 管理员读取单账号资料、成员关系和角色历史 |
| POST | `/api/manager/users` | BusinessApi + user:create:direct_report | 在授权团队创建直属下一层级账号 |
| GET | `/api/manager/users` | BusinessApi + user:read:team | 当前管理范围内的账号分页 |
| GET | `/api/manager/users/{id}?team_id=...` | BusinessApi + user:read:team + 直属下级/团队成员约束 | 读取当前团队直属下级受限详情 |
| POST | `/api/admin/users/{id}/reset-password` | BusinessApi + 管理员授权 | 管理员重置密码 |
| POST | `/api/manager/users/{id}/reset-password`（未开放） | BusinessApi + user:reset_password:team | 仅在未来显式授予团队重置权限后开放 |
| POST | `/api/admin/users/{id}/disable` | BusinessApi + 管理员授权 | 禁用/启用账号 |
| POST | `/api/manager/users/{id}/disable`（未开放） | BusinessApi + user:disable:team | 仅在未来显式授予团队禁用权限后开放 |
| POST | `/api/admin/users/{id}/change-manager` | BusinessApi + user:change_manager | 系统管理员调整直属上级 |

管理类 API 复用现有领域/应用服务，不允许通过不同 URL 绕过 Scope 权限。具体的 admin lifecycle permissions（禁用、重置、读取）须作为明确的 permission keys 冻结并写入 RBAC migration；不能把 `user:create` 或 `user:read:all` 自动推导为禁用/重置权限。

Migration `0017_account_lifecycle_permissions.sql` 已建立以下独立权限键：
Migration `0018_global_account_update_permission.sql` 补充 `user:update:all`，仅授予 `system_admin`，与读取、创建、禁用、重置保持独立。
- 全局：`user:disable:all`、`user:reset_password:all`，均授予 `system_admin`。
- 团队 Scope：`user:update:team`、`user:disable:team`、`user:reset_password:team`，目前只注册字典，不授予任何团队角色。

当前正式 Worker 禁用/启用路由仍由 `system:admin` 管理门禁保护；新增全局权限键暂用于明确权限目录及后续细粒度校验，不表示已有 handler 已改为逐项检查这些键。团队级禁用/重置路由仍未开放，直到管理层级授权矩阵和对应 Application/D1 adapters 完成。

## 3. 登录与 Session 签发

### 3.1 请求契约

`POST /api/auth/login`：

```json
{
  "username": "normalized-at-server",
  "password": "provided-by-user"
}
```

服务端必须：

1. 规范化用户名（trim + 明确的大小写策略），按 `username_normalized` 唯一索引查询；不得在错误信息中区分“账号不存在”和“密码错误”。
   - 当前新增 `auth_login_credential_lookup.sql`：仅返回 active/pending 账号的内部凭据快照；disabled/archived/未知账号均无记录，不能将查询结果或账号状态透传客户端。缺少记录时由认证服务执行与真实哈希验证等成本的 dummy verifier，再返回统一认证失败；来源/账号限流仍必须先于本查询和 KDF。
2. 在执行昂贵 KDF 验证前执行共享、可并发正确的账号/来源限流。不能只使用 Worker isolate 内存计数。
3. 对 active / pending 用户按存储哈希中的算法标识和参数验证密码；disabled / archived 账号直接拒绝，但对外返回与错误密码相同的认证失败响应。
4. 校验 KDF 编码格式、参数上限和密码字节长度；损坏或超限的哈希按安全错误拒绝，不能按数据库参数执行无限资源消耗。
5. 使用平台 CSPRNG 生成高熵随机 Session Token；原始 Token 仅写入 HttpOnly Cookie，不写入 D1、日志、审计或响应 JSON。
6. 将 TokenHash、user_id、当前 auth_version、expires_at、created_at 插入 `sessions`。Session 持久化和审计事件应处于同一个 D1 原子批次；失败时不签发 Cookie。
7. active 且无需改密的账号获得 BusinessApi Session；pending 或强制改密账号获得仅允许 ChangePassword 的 Session。前端导航由服务端返回的 `next_action` 控制，不能让 pending 用户短暂调用普通业务 API。
8. Cookie 至少设置 `HttpOnly`、`Secure`、`SameSite=Lax`、`Path=/` 和有限有效期；实际 Topcoat cookie/session adapter 的 API 和响应头须在实现时按锁定依赖版本核验。

成功响应仅返回非敏感字段，例如：

```json
{
  "ok": true,
  "user": {
    "id": 7,
    "username": "worker-07",
    "display_name": "成员"
  },
  "next_action": "change_password"
}
```

对于已激活且无需改密的账号，`next_action` 为 `continue`。初始密码/当前密码、密码哈希、TokenHash、Session Token 均不得出现在 JSON、日志、错误和审计字段中。

### 3.2 登录错误与限流

- 所有未知用户名、错误密码、disabled、archived 账号统一为同一外部认证失败语义。
- 限流必须在 KDF 前执行，并同时覆盖账号规范化键与请求来源键；不能依赖 Worker isolate 内存。
- 当前已提交 D1 共享固定窗口预留方案：auth_login_rate_limits 以 (dimension, key_digest) 为主键，key_digest 为 HMAC-SHA-256；不保存原始用户名或 IP。单条 UPSERT + RETURNING 原子完成额度检查与递增，无返回行表示额度耗尽；窗口到期时在同一语句内重置。
- 必须先预留来源额度，再预留账号额度；来源额度耗尽时不触碰账号桶。D1 不可用、摘要密钥缺失/格式错误时 fail closed，返回通用服务不可用。
- HMAC 使用独立 Worker Secret AUTH_RATE_LIMIT_HMAC_KEY（至少 32 字节随机材料），采用版本域分离 teamwork-auth-rate-limit:v1。缺失时不得退化为明文、普通 SHA-256 或进程内计数；密钥不得进入 Vars、日志、审计或响应。
- 来源地址只从 Cloudflare 提供的可信 CF-Connecting-IP 获取，不采信客户端自行提交的 X-Forwarded-For。账号键使用与 username_normalized 相同的 trim + lowercase 规范化。 空白用户名经规范化后为空值：来源限流仍必须先执行；随后在不创建空账号限流桶的情况下运行 dummy verification，并返回统一认证失败，不能因为空键摘要失败而泄露为 HTTP 503。该边界已由 BLK-036 应用层回归覆盖。
- 初始限额暂定为 account：8 次 / 15 分钟；source：200 次 / 5 分钟。它们是待负载/误伤验证的起始参数；成功与失败登录尝试都消耗额度。
- D1 限流仓储在预留来源额度时执行同一 Batch 清理：删除 `updated_at` 早于当前时间 7 天的 source/account HMAC 桶；7 天保留期高于当前最大 15 分钟窗口。清理使用 `updated_at` 索引，不运行常驻 Worker/cron；清理或预留失败统一 fail closed。清理边界、批次顺序和 D1 并发仍待集中验收。
- D1 / KDF 不可用返回一般服务不可用，不泄露账号是否存在。
- 不记录密码、请求体原文、Cookie、Token、派生哈希或 KDF 中间值。
- Workers Free CPU 验收前不允许启用生产密码验证路径。

## 4. Session 读写生命周期

### 4.1 Session 创建

当前仓库已新增 Session 签发 application port（`SessionIssueService` / `SessionIssueRepository`）和 D1 adapter（`D1SessionRepository`）。`start_and_persist_session` 使用 Topcoat 生成 Token/Cookie，再执行 Session 与审计原子持久化。签发步骤必须：

- Token 使用密码学安全随机源，至少 256 bit 熵；TokenHash 格式与当前 `topcoat::session::token_hash` 一致，须通过依赖 API/集成测试确认。
- D1 只存固定 32 字节 TokenHash；不能把原始 Token 保存在数据库或审计。
- Session.auth_version 与创建时 users.auth_version 一致；后续 auth_version 改变立即使 Session 失效。
- Session insert 和相应审计原子提交；Batch 任一语句失败不设置 Cookie。
- D1 primitives 已新增：`auth_session_issue_insert.sql` 校验账号状态、expected auth_version、32-byte TokenHash 与配置提供的最大有效期；`auth_session_issue_audit.sql` 仅在前一条 insert 实际插入一行后写入 `session.created`。
- Migration `0019_session_created_audit.sql` 已允许 `session.created` 并将其纳入 append-only 保护；SessionIssue Application Port、D1 Batch adapter 和 `D1LoginSessionIssuer` 已接入。仍缺正式 HTTP login route、生产密码验证器及登录浏览器旅程。
- Session 生命周期必须有限，并由单一配置定义绝对过期/可选空闲过期；不得创建永不过期会话。具体时间值在实现阶段以统一配置冻结，不能散落在 handler 中。

### 4.2 当前会话查询

`GET /api/auth/session` 已接入正式 Worker。返回当前用户非敏感信息：user id、username、display name、status、force_password_reset、session expires_at、next_action。成功响应 `ok=true`、`error=null`；无有效 Session 返回 HTTP 401 和 `error=unauthenticated`；身份服务/D1 不可用返回 HTTP 503 和稳定错误码。禁止返回 permission grant 全量明细、credential fields、token/hash 或内部认证异常。该路由不签发、刷新或撤销 Session。

### 4.3 登出

`POST /api/auth/logout` 使用当前 Cookie 解析 TokenHash，认证用途为 ChangePassword（因此 pending 用户也能登出），按服务端解析出的 user_id/session_id 调用现有 `SessionLifecycleService::revoke_current`。重复调用保持幂等；清除 Session Cookie。客户端不能传 user_id/session_id。

正式 Worker 已接入该路由：先以 ChangePassword purpose 验证当前 Cookie，再通过 `D1SessionRepository` / `SessionLifecycleService` 原子撤销当前 Session 并追加 `session.revoked` 审计，成功后调用 Topcoat `session::stop` 清理 Cookie；无效/缺失 Session 按幂等成功处理，身份存储不可用返回 503。Wrangler 本地 smoke 已加入匿名登出、有效登出、重复登出、旧 Cookie 立即失效及审计验证，等待最新 CI 结果。

- Pending/强制改密边界：本地 D1 smoke 还覆盖 pending Session 的 `GET /api/auth/session` 返回 `next_action=change_password`、BusinessApi 请求返回 401、`POST /api/auth/logout` 返回成功，以及登出后的旧 Token 再次查询返回 401。该路径不得要求用户先进入或完成首次改密才能退出。

- 账号禁用事务失败回滚：本地 smoke 临时创建阻断 `account.disabled` 审计插入的 SQLite trigger，要求禁用 API 返回 503，并核对 users.status、auth_version、目标活跃 Session 与审计行全部保持原状；随后移除 trigger 并继续正常禁用/启用流程。该测试证明审计失败不会留下半提交的账号状态。

### 4.4 Session 生命周期策略

- Session 过期、撤销、用户 disabled/archived、auth_version 不匹配均拒绝。
- 登出后请求立即拒绝；撤销并发时须通过 D1 集成测试定义线性化行为。
- 密码重置和账号禁用必须原子增加 auth_version 并撤销旧 Session；不能只调用独立 revoke helper 后再更新用户状态。
- 重新启用账号不恢复历史 Session。
- pending/force_password_reset 用户只允许 ChangePassword purpose；其他 API 一律 BusinessApi。

## 5. 首次改密与密码重置

### 5.1 首次改密

`POST /api/auth/change-password` 必须使用 ChangePassword Session；请求至少包含 `current_password` 与 `new_password`。服务端重新验证当前密码，并校验新密码长度/输入上限和密码策略，然后：

1. 新密码至少 12 字节且不超过 1,024 字节；Application Service 和 Worker HTTP Handler 必须使用相同边界，不依赖前端限制。
2. 只有在 BLK-001/013 关闭并批准算法后，才使用批准 KDF 和新随机 salt 派生新哈希。
3. 以用户当前 auth_version/status/force_password_reset 为条件执行更新，防止并发重置覆盖。
4. 将用户状态设为 active、`force_password_reset=0`，更新 password_hash 并递增 auth_version。
5. 撤销该用户全部旧 Session；当前实现采用撤销全部旧 Session 并要求用户重新登录。
6. 写入 `password.changed` 密码变更审计。migration `0016_password_changed_audit.sql` 已扩展 audit_logs action CHECK，并将 `password.changed` / `password.reset` 设为 append-only；不得把两类事件静默混用或绕过约束。
7. 所有状态、Session 撤销、审计必须在一个 D1 Batch 中完成。当前 D1 SQL 顺序为 `auth_password_change_update.sql` → `auth_password_change_audit.sql` → `auth_revoke_all_sessions_after_credential_change.sql`；前一步未更新恰好一行时，后续 audit/revoke 通过 `changes()=1` 不执行。

### 5.2 管理员密码重置

- 操作者由 BusinessApi Session 确定；当前仅开放全局 system_admin + `user:reset_password:all`，team-scope `user:reset_password:team` 尚未授予角色，也没有开放团队重置路由。
- 生成一次性高熵初始密码，按批准 KDF 生成哈希。
- 在事务内更新 password_hash、设置 force_password_reset=true、递增 auth_version、撤销全部旧 Session、追加审计。
- 当前正式 Worker 已接入 `POST /api/admin/users/{user_id}/reset-password`、`PasswordResetService` 和 `D1PasswordResetRepository`；SQL 层再次检查 active system_admin 与 `user:reset_password:all`，并阻止重置最后一个 active system_admin。D1 update、`password.reset` audit 和旧 Session 撤销在同一 D1 Batch；本轮 Worker/Chromium/D1 全链路尚待集中验收，生产 KDF Gate 阻止实际签发。
- 仅在持久化和审计成功后，将初始密码一次性返回给有权操作者；不得在后续列表或详情中再次展示。
- 必须保护最后一个 active system_admin；普通管理者不能因具有账号创建权限就自动获得重置权限。

## 6. 账号创建、目录和状态管理

### 6.1 账号创建

沿用现有 `AccountCreationService` 和 `D1AccountCreationRepository`：
- `POST /api/admin/users` 的请求不接收可信 actor_id/manager_id/created_by/密码哈希。
- `POST /api/manager/users` 已接入，只允许创建操作者在有效团队 Scope 内的直属下一层级账号；team_id、目标角色、manager_id 与角色授予均由服务端授权策略和 D1 写入守卫重复校验。
- 初始密码签发端口当前由 fail-closed `WorkerKdfGate` 实现；HTTP 路由和 UI 虽已接线，但 BLK-001/013 未关闭前不能生成初始凭据、不能创建真实员工账号。
- 用户、team_members、初始 user_roles 与 account.created audit 在同一 D1 Batch；审计失败回滚。
- 初始密码仅在创建响应显示一次；日志中不得输出。

### 6.2 账号目录

- 已实现只读目录：系统管理员使用 `GET /api/admin/users` 并持有全局 `user:read:all`；团队管理者使用 `GET /api/manager/users?team_id=...` 并持有指定团队 `user:read:team`。
- 管理者目录只返回指定有效团队中 `manager_id` 等于当前 Session 用户的直属下级；不返回间接下级、同团队非直属成员或其他团队成员。
- 状态筛选只允许 `pending|active|disabled|archived`；关键词、状态、游标和 limit 在 D1 SQL 中应用，固定按用户 ID 倒序并使用 limit+1 生成下一页游标。
- 分页、筛选、排序都在 SQL 中先应用授权条件，再应用 cursor/limit；禁止读取全表后在 Worker/浏览器内过滤。
- 响应只包含 ID、登录账号、显示名称、生命周期状态、直属上级 ID 和创建时间；不包含 email、password_hash、auth_version、Session TokenHash、原始 Token、初始密码或内部 KDF 参数。
- 账号目录 UI 只在当前权限快照含相应直接权限时展示；这只是交互体验，服务端和 SQL 每次仍重新校验 Session 与 Scope。
- 账号创建、密码重置、禁用/启用仍等待 KDF/Session 签发、安全原子性及最后一个 system_admin 保护验收；列表读取完成不表示写管理闭环已开放。

### 6.3 禁用/启用

- 禁用必须验证目标管理 Scope 和最后一个系统管理员保护。
- 禁用、归档、重置密码均须递增 auth_version 并撤销所有旧 Session；更新 users 和 audit_logs 同一 Batch 原子提交。
- 启用不恢复旧 Session；是否自动清除 `force_password_reset` 必须由明确管理操作决定，不能默认跳过首次改密。

### 6.4 系统管理员账号资料更新

- `PATCH /api/admin/users/{id}` 只允许修改 `display_name` 与可选 `email`，必须使用 BusinessApi Session 并持有全局 `user:update:all`。
- D1 SQL 在同一语句中重新校验 active system_admin、权限 grant、目标非 archived、显示名称非空；邮箱唯一约束由 D1 index 强制。 字段缺省表示不修改；`email: ""` 表示清除邮箱。
- 成功后追加 `account.updated` 审计，metadata 仅记录变更字段名，不复制邮箱等个人资料；更新与审计必须处于同一 Batch。
- 不允许该端点改变 username/password_hash/status/manager_id/auth_version/user_roles/team_members/project_members；账号状态和汇报关系必须走各自专用用例。
- Migration `0020_account_updated_audit.sql` 新增 append-only 的 `account.updated` action；SQL primitives 已有 SQLite 回归，正式 Worker 已接入 `PATCH /api/admin/users/{user_id}`，管理员账号目录也已接入资料编辑表单。服务端仅允许 `display_name/email` PATCH，字段缺省保持原值，显式 NULL/空邮箱表示清除；更新与审计同一 D1 Batch。当前最新 Worker 完整 E2E 仍以对应 Actions 结果为准。

## 7. 路由中间件与 UI 行为

- 所有业务页面和业务 API 必须用 BusinessApi Session；不能通过 Cookie 存在与否推导身份。
- `/login`、`/change-password`、`/setup` 和业务页面已分别接入；前端通过 `GET /api/auth/session` 导航，pending/强制改密状态只能进入改密流程。服务端 Session purpose 仍是最终访问控制。
- POC 模拟 Session 路由只能由显式测试 feature 控制，正式默认构建不得编译。
- 登录成功的导航应根据 `next_action` 决定跳转；BusinessApi API 的 401/403 不得由前端伪造身份重试。
- 管理页面按真实 Session 和 API 响应控制模块展示，但按钮隐藏不是授权机制。
- 站内所有写请求都需 OriginPolicy/CSRF，登录也需抵抗跨站登录 CSRF。

## 8. 实施拆分与验收门禁

1. **KDF 先决门禁（BLK-001/013）**：完成 Argon2id/scrypt/PBKDF2 候选安全评估、真实 Workers CPU/内存指标与并发/失败率；确定算法、参数和版本化 hash 格式。没有可用的官方 CPU 观测值时明确登记，不能用本地耗时替代。
2. **Session 签发基础**：新增认证凭据查询/验证 port、Session issue port、D1 Session create adapter、TokenHash/Topcoat Cookie 对接测试和登录限流；确保签发和 audit 原子性。
3. **认证 HTTP API**：接入 login/session/logout/change-password 路由，完成匿名、错误凭据、pending、disabled、expired/revoked、auth_version、Origin/CSRF、Cookie 属性和并发撤销测试。
4. **账号管理 API**：接入现有 AccountCreationService；补充目录读取、密码重置、禁用/启用 application ports 和 D1 adapters；完成授权 Scope、直属下级、最后一个管理员、审计回滚和分页隔离测试。
5. **认证 UI**：登录页、首次改密/重置改密页、管理员账号列表/创建/一次性凭据展示/禁用/重置交互；无模拟用户和静态凭据。
6. **真实浏览器 E2E**：至少两名用户 + 管理员，验证跨用户隔离、会话撤销、改密、重置、禁用、OriginPolicy 和 20–100 用户目标下的并发登录限流。
7. **发布门禁**：当前 PR head 的 Worker/Wasm CI、完整 Wrangler 本地 D1 migration/smoke、真实 KDF 证据、浏览器 E2E、安全审计、备份恢复验证全部通过；远程部署、公网开放和远程 D1 migration 仍需单独授权。

## 9. 当前明确未完成项

- BLK-001 / BLK-013：Workers Free 生产 KDF 的 CPU/内存/并发验证和批准。
- BLK-001 / BLK-013：Workers Free 生产 KDF 的 CPU/内存/并发验证和算法批准仍未完成。
- 登录、首次/主动改密、管理员重置密码、管理员/团队管理者账号创建的正式 Worker API 路由和页面表单已接入 main；真实生产 KDF 仍由 fail-closed `WorkerKdfGate` 阻断，因此不是可用认证闭环。
- Session 签发、Session 查询/登出、D1 账号创建/改密/重置仓储已有实现；本轮新增的 Worker 路由、UI 导航和一次性密码展示尚未完成统一 Worker/Chromium/D1 集成验收。
- 团队级 `user:reset_password:team` 仍只是权限目录项，尚未授予团队角色；不得开放团队级密码重置。
- 统一待测项和逐项关闭规则见 `docs/AUTHENTICATION-ACCEPTANCE-TEST-BACKLOG.md`。当前不开放真实登录、账号凭据签发或公网访问。
- 当前无远程 KDF、远程 D1 migration、Cloudflare 部署、公网访问验收。



## 10. 登录应用服务接入前置审查（BLK-036）

正式登录路由接入前还必须覆盖以下应用层错误边界：

1. 空白用户名经服务端规范化后，不得由于空限流键导致 `StorageUnavailable` / HTTP 503。必须在来源限流后运行 dummy verifier，返回与其他无效凭据相同的认证失败；不要为不存在的空账号键创建 D1 限流桶。
2. 对存在但存储哈希编码损坏的账号，`PasswordVerifier::InvalidEncoding` 路径必须补做 dummy KDF，避免与未知账号的 dummy path 出现明显时序差异。dummy KDF 不可用时仍返回服务不可用。
3. Session 创建时账号状态或 `auth_version` 发生并发变化属于认证冲突，应映射为统一认证失败；D1、Token/Cookie 运行时故障才映射为服务不可用。当前 `D1LoginSessionIssuer` 将两类错误折叠为 `Unavailable`，需要保留错误分类。

历史快照（该提交时）：上述 BLK-036 修正已进入 Rust 源码；当时正式登录 HTTP route 尚未接入。当前 main 已接入 `POST /api/auth/login`、改密、管理员重置、账号创建和 bootstrap routes；生产 KDF 仍由 `WorkerKdfGate` fail closed，当前 SHA Worker/Chromium/D1 验收仍待集中执行。


## 2026-12-24 账号资料 PATCH API / UI 接入校准

- 正式 Worker 已包含 `PATCH /api/admin/users/{user_id}`，只修改 `display_name/email`；未提供的字段保持原值，`email: ""` 清除邮箱；要求 BusinessApi Session、active system_admin 与全局 `user:update:all`。
- 更新与 `account.updated` 审计在同一 D1 Batch；审计 metadata 只记录 requested field names，不写入邮箱、显示名称等 PII。
- 全公司账号目录已加入管理员“编辑资料”表单；普通成员无权限。浏览器 smoke 覆盖管理员资料更新、邮箱清除和成员 403，Worker 还需对当前 SHA 完成实际 E2E 验收。
- 生产 login/password reset/account creation 路由仍受 BLK-001/013 与 BLK-004 门禁约束，不因账号资料 PATCH 完成而开放。
## 2026-12-24 登录边界修复与账号资料 PATCH 实际 D1 binding 复核

- BLK-036 三项登录边界修正已经实现：空白用户名来源限流后 dummy verification；损坏 stored hash 执行 dummy KDF，dummy runtime unavailable fail closed；Session issue Conflict 与基础设施错误分类保留区分。Rustfmt/Core 已通过，最新 Worker 尚待完成。
- 管理员资料 PATCH 后端使用 D1 Text 字段标志 "1"/"0"。首次浏览器 E2E 发现 SQLite SQL 将文本标志与整数常量直接比较，guarded UPDATE 未命中并返回 409。SQL 现使用 CAST，D1 audit metadata 标志亦 CAST 为数值；SQLite 测试按实际 Worker 文本绑定执行。
- Product Core Run 51508251191 与最新 SHA Core Run 51509248522 成功；当前 Worker/browser E2E 仍待 Run 51508251317 和排队的 51509248517 完成。真实认证路由和生产 KDF 门禁仍未解除。

## 当前认证实现状态（2026-12-24）

- BLK-036 三项应用层边界修复已实现并通过 Rustfmt/Core：空白用户名 dummy verification、损坏哈希 dummy KDF、Session Conflict/Unavailable 分类。
- 账号资料 PATCH 另有 D1 类型修复：Worker 文本标志转整数，显式 NULL 邮箱清除允许 `?4 IS NULL`；SQLite regression 覆盖文本 flag、NULL 和空字符串绑定。
- 当前 main HEAD `2b3980215e91387c5f7b63d4240de8771a640bf4`。Product Core Run `51510450298` 成功；旧 Worker Run `51509810306` 正在做更早 SHA 的 SSR/browser smoke，最新 Worker Run `51510673590`（SHA `bb18b4e9eb4ef8ce467992b7692716a5e29c5036`）排队中。
- 历史快照（当时）：正式登录/改密/重置路由尚未接入。当前 main 已接入这些 API 和页面，但生产 PasswordVerifier/KDF 仍为 fail-closed Gate，真实登录和凭据签发不可用；当前 SHA 的统一验收尚未执行。


## 2026-12-24 当前主线 CI 及浏览器失败修复状态

- 当前文档 main HEAD：`5ba81e235cee2873eda02dd01941636cd9da1e71`；Product Core Run `51511641034`（SHA `b70f18903e9d62c3495e86e401bf87199b90a8e2`）成功。BLK-036 Rust 修复已包含在通过 Core 的代码树中。
- Product Worker Run `51511641133`（SHA `b70f18903e9d62c3495e86e401bf87199b90a8e2`）正在执行，Worker Run `51511865165` 为最新排队轮次；浏览器、SSR、本地 D1、migration 全量验收仍须等待最新 Worker 结果。
- 旧 Worker #515106 的失败是普通成员浏览器页尚未导航到同源地址时执行相对 URL `fetch`。当前 main 已先导航到页面，再执行 settings/profile 权限 403 测试；不得把旧 SHA 失败误判为当前修复后结果。
- 生产 `POST /api/auth/login`、生产 KDF、首次/强制改密、密码重置 API 和真实登录 UI 仍未闭环；登录入口保持关闭。


## 2026-12-24 主线认证与安全响应头复验状态

- BLK-036 三项登录应用层边界问题已实现：空白用户名在来源限流后执行 dummy verification、不预留空账号桶；损坏凭据编码路径执行 dummy KDF；Session 冲突与基础设施失败保留不同错误分类。Rustfmt handoff Run \`51523454393\` 成功，形成正式 Rust commit \`a546fbf5b15295699d2da41616d03e3bd68b8141\`；该提交的 Product Core Run \`51523513877\` 已成功。
- \`SecurityHeaders\` 已调整为不重复处理 \`/_topcoat/assets/\` 静态资源；这些文件由 \`public/_headers\` 提供六项安全头，SSR、API、403、404 仍由 Worker Layer 统一处理。目的是避免浏览器观察到 \`nosniff, nosniff\` 这类重复响应头。
- 对应 Product Worker Run \`51523517570\` 已通过 Rustfmt、Worker Wasm build、Wasm Clippy；首次运行 \`cargo-audit 0.23.0\` 的安装仍在执行，尚未取得完整 Worker/SSR/Chromium/D1/migration 结论。
- 代码仍未开放正式登录路由：生产 PasswordVerifier/KDF、\`POST /api/auth/login\`、首次改密、管理员密码重置 API 和真实登录 UI 未闭环。Workers Free 的远程 CPU/内存/并发测量属于已单次授权但尚未执行的独立门禁；不得降低 KDF 参数。


## 2026-12-24 本人工作进展查询与请求身份边界

- 新增 `POST /api/work-logs/query`，仅从 BusinessApi Session 解析当前用户；请求只允许 `before_id`、`limit`，使用 `serde(deny_unknown_fields)` 拒绝任何客户端 `user_id` 字段。
- 查询 SQL 以 `author_id = actor_id` 为第一作者约束，同时要求 active 账号、任务/团队仍 active，并根据 global admin、team Scope 或 project Scope 的读取授权决定是否显示当前仍可访问的历史记录；分页按进度记录 ID 倒序。
- Rust 单测、SQLite 作者/Scope/cursor 测试和 Playwright 同任务多作者隔离旅程已接入主线。最终浏览器验证以 Product Worker 对 SHA `a5ccd63bd6403c4688c900f11bce9f6fff71ab09` 的完整运行结果为准。
- 历史快照（当时）：工作进展查询页面完成时，正式登录闭环尚未接入。当前 main 已接入登录/改密/重置 API 与 UI，但生产 KDF Gate 和完整验收仍未关闭。


## 2026-12-24 登录 / 改密 / 账号创建 / 管理员重置路由接线状态

- `POST /api/auth/login` 已接入正式 Worker，复用 LoginService、D1 共享 HMAC 限流/凭据仓储和 Topcoat SessionIssuer；LoginCredential 快照同时提供成功响应所需的 username/display_name，避免 Session 签发后增加第二次资料读取。
- `POST /api/auth/change-password` 已接入 ChangePassword Session；复用 PasswordChangeService 与 D1PasswordChangeRepository，成功后由原子 D1 Batch 递增 auth_version、追加 `password.changed`、撤销所有旧 Session，并清理当前 Cookie。
- `POST /api/admin/users/{user_id}/reset-password` 已接入 PasswordResetService / D1PasswordResetRepository；应用层和 SQL 均检查全局 `user:reset_password:all`，SQL 保护最后一个 active system_admin。成功响应只返回一次性初始密码。
- `POST /api/admin/users` 与 `POST /api/manager/users` 已接入 AccountCreationService / D1AccountCreationRepository；操作者 ID 来自 BusinessApi Session，manager/role 由服务端策略校验。管理员可选有效直属上级；团队管理者只能创建自己在目标团队中的直属下一层级账号。
- 登录页、首次/主动改密页、账号创建表单、管理员目录重置按钮、一次性密码显示/复制和 Session 驱动的前端导航已接入。
- `WorkerKdfGate` 当前对 verify/hash/initial credential issue 一律返回 unavailable。它是安全门禁占位实现，防止算法和 Workers Free 真实资源验证未批准时生成或验证生产密码；因此以上 API 已接线不等于凭据操作已经可用。
- 本轮新增 API/页面/仓储接线尚未完成统一 Rustfmt/Worker Wasm/Clippy/SQLite D1 batch/完整 migration/Wrangler smoke/Chromium E2E；不得将旧 SHA CI 结果套用到当前代码。
- 所有待测项目已逐项写入 `docs/AUTHENTICATION-ACCEPTANCE-TEST-BACKLOG.md`，后续统一验收时记录 SHA、Actions Run、失败修复和关闭提交。


## 2026-12-24 首个系统管理员初始化接线

- 新增 `POST /api/auth/bootstrap` 与 `/setup` 页面。调用方必须在 Worker Secret 配置至少 32 字节随机值 `AUTH_BOOTSTRAP_TOKEN`，并通过 `X-TeamWork-Bootstrap-Token` Header 提交；服务端使用 HMAC 验证，不将 Secret 放入 JSON、D1、审计或日志。
- 初始化仓储检查 `users` 表是否为空，并在写入时再次执行空表条件；用户、全局 `system_admin` 角色、`account.created` 审计在同一个 D1 Batch 中原子提交。首个账号为 `pending` 且 `force_password_reset=1`，其创建后首次登录必须完成改密。
- 不接受客户端指定 role、manager_id、created_by 或 password_hash；管理员角色由独立初始化流程写入，普通 `POST /api/admin/users` 不能创建 system_admin。
- 任意用户记录一旦存在，初始化服务永久返回 `already_initialized`；数据库状态是最终门禁，删除 Worker Secret 只是额外收敛步骤。初始化成功后应立即移除 `AUTH_BOOTSTRAP_TOKEN` Worker Secret。
- `WorkerKdfGate` 仍阻断初始凭据签发，故当前不会写入首个管理员。此路由已接线并不表示初始化已可执行；必须先关闭 BLK-001/013。
- 初始化路由、Header Secret、HMAC 常量时间验证、空库竞争、user-role-audit 原子回滚和 Chromium 一次性凭据展示列入 `docs/AUTHENTICATION-ACCEPTANCE-TEST-BACKLOG.md`。


## 2026-12-24 Worker OriginPolicy 与动态响应缓存约束

- 正式 Worker Router 已启用 Topcoat 0.9.0 `OriginPolicy::new()` 的默认策略，不配置第三方 trusted origin，也不对登录、改密、bootstrap、账号管理或其他写路由设置 Origin exemption。
- Topcoat Router 内置 OriginPolicy 会在应用 Layer 前执行；若跨站请求被它短路，自定义 `SecurityHeaders` 无法为拒绝响应补充缓存控制头。正式 Worker 因此将 `OriginPolicy::new()` 放入 `OriginLayer`，并把 `SecurityHeaders` 放在最外层自定义 Layer；同源、跨站拒绝、非浏览器无 Origin 请求仍由同一 Topcoat 策略处理。
- 动态页面/API、404 和中间件拒绝响应均由 `SecurityHeaders` 添加 `Cache-Control: no-store` 与其他浏览器安全头；Cloudflare Assets 静态文件继续由 `public/_headers` 提供独立安全头和缓存策略。
- 当前 Chromium smoke 已加入跨站 POST/PATCH/DELETE、same-origin POST、无 Origin/Fetch Metadata 非浏览器请求及响应 no-store 断言；WebSocket Origin 握手为 V1 N/A，因为产品主计划 1.3 排除 WebSocket/SSE 且正式 Worker 没有该类路由。若未来扩展实时协作，再补握手矩阵。代码接入不代表 HTTP 浏览器验收已通过。

## 2026-12-25 认证路由 BodyLimit 与 Origin 响应覆盖回归

- `/api/auth`、`/api/admin/users`、`/api/manager/users` 使用 `BodyLimit::max(8 * 1024)`；其他业务 API 仍按默认请求体限制处理。
- 最新 Worker Chromium smoke 会检查三个身份路由超 8 KiB 返回 413、恰好 8 KiB 不被错误拒绝，且普通业务 API 不受身份路由窄范围 BodyLimit 影响。
- 新增 Origin/缓存浏览器断言覆盖跨站登录 POST、账号资料 PATCH、项目成员 DELETE 拒绝响应 no-store；最终状态以 Worker Run `51705461159` 为准。


## 2026-12-24 认证与账号写路由请求体限制

- 正式 Worker 对 `/api/auth`、`/api/admin/users`、`/api/manager/users` 分别配置 Topcoat `BodyLimit::max(8 * 1024)`，仅覆盖对应身份/账号路由前缀；默认 2 MiB 限制仍作用于其他未覆盖路由。
- 超限请求由 Topcoat buffering extractor 拒绝并返回 413；API 自身仍执行字段长度、格式、Session 和 RBAC 校验。当前 8 KiB 选择是基于账号字段契约的应用上限，需通过集成测试验证边界。


## 2026-12-24 管理员账号详情 API

- `GET /api/admin/users/{user_id}` 只允许持有全局 `user:read:all` 的 active BusinessApi Session。
- 返回基础非敏感账号资料、团队/项目成员关系和角色授予/撤销历史，邮箱仅在该全局权限下返回。
- 不返回 password_hash、auth_version、Session/Token、KDF 参数或初始密码。
- 团队 Scope `user:read:team` 不隐式升级为全局详情权限；当前不开放团队级详情端点。
- 路由与账号目录展开 UI 已接线，当前 SHA 的权限/脱敏/D1/Chromium 回归待集中验收。


## 2026-12-24 限流桶回收实现

- 正式登录仓储在 `reserve_source` 额度预留时，在同一个 D1 Batch 中先清理 `updated_at < now - 7 days` 的所有 source/account HMAC 摘要桶，再执行来源额度 UPSERT。
- 保留期为 7 天，高于账号限流 15 分钟和来源限流 5 分钟窗口；不存在原始用户名/IP，可清理的只有摘要值和窗口元数据。
- 清理 Batch 或额度预留失败都返回基础设施不可用，登录服务 fail closed。
- 当前 SHA 的 D1 Batch 查询行为、索引命中、保留边界和并发清理待测试。


## 2026-12-24 团队管理者账号详情 API

- 新增 `GET /api/manager/users/{user_id}?team_id={team_id}`；服务端必须检查 active BusinessApi Session、team Scope `user:read:team`、操作者与目标账号在该团队的 active membership、目标账号 `manager_id = actor_id`。
- SQL 读取目标账号时再次执行全部关系守卫，不能只依赖先前 `has_team_user_read_permission` 查询。
- 响应只返回该团队成员关系、该团队项目成员关系以及 team/project Scope 角色记录；邮箱、global roles、其他团队/项目关系和凭据字段均不返回。
- 该路由不赋予任何新的写权限；`user:reset_password:team`、`user:disable:team` 仍未授予团队角色。
- 管理者目录已有详情展开 UI；当前 SHA 的 scope isolation、越权、成员关系变更和浏览器交互待集中验收。


## 2026-12-24 正式 Session 轮换状态（BLK-037）

- 正式 Worker 当前支持 Session Token/Cookie 签发、仅存 TokenHash、30 天绝对到期、Session 验证、登出撤销、密码/账号变更后的旧 Session 撤销。
- 当前没有独立原地 rotate API，也未实现 idle timeout。POC 历史并发轮换测试不代表正式 Worker 已实现该能力。
- 在确定并发标签页、Cookie 响应乱序、旧 Token 宽限期和 D1 线性化策略前，不加入简单 rotate handler。决策方案记录于 `docs/EXECUTION-BLOCKERS.md` 的 BLK-037，推荐 V1 使用固定 30 天绝对期限，到期重新登录。


### 管理员详情读取时的权限二次校验

管理员详情基础资料查询除了前置 `has_global_audit_permission` 检查，还在同一条 SELECT 中再次要求 actor active、global `system_admin` 和 `user:read:all`，降低权限快照读取后被撤销的竞争窗口。当前 SQL 竞态用例仍待集中验收。

## 2026-12-25 V1 Session 生命周期决策（BLK-037，用户确认方案 B）

- Session 的绝对有效期固定为签发时刻起 30 天；所有 session issue 路径必须使用同一期限规则。
- V1 不设置空闲超时，不滑动续期，不实现静默 refresh 或原地 Token/Cookie rotation，也不维护 last_seen_at。
- Session 到期后返回未认证状态；客户端应引导用户重新登录。重新登录是新认证、新 Session，不是旧 Session 的轮换。
- 到期判断统一为 expires_at_ms <= now_ms 即失效；时间由可注入 Clock 提供，禁止依赖系统本地时区。
- 登出、禁用/归档账号、密码变更和管理员重置必须撤销相关旧 Session；auth_version 不匹配必须拒绝。
- 多标签页共享同一 Cookie，无需执行轮换 CAS 或 grace-window 协议；请求不得因为页面访问而延长现有 Session。
- 独立验收：签发过期时间 = now + 30 天；到期前有效、边界时刻和边界后无效；普通请求不改变 expires_at_ms；重新登录创建不同 TokenHash；禁用/归档/改密/重置后旧 Cookie 不能再读取身份。
- 本决策仅冻结 Session 生命周期，不解除 BLK-001/013 生产 KDF 门禁，不代表真实密码登录或员工认证可用。
