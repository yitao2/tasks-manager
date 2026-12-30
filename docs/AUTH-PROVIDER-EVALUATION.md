# TeamWork 外部认证服务评估（非约束性方案）

> 日期：2026-12-30（北京时间，UTC+8）  
> 状态：技术评估初稿；**没有切换认证方案，也没有创建任何第三方项目、密钥或账号**。最终方案须由产品负责人明确确认后才能实施。

## 1. 背景与硬约束

TeamWork 当前使用 Cloudflare Workers + D1，目标用户约 20–100 人，无新增服务预算。用户明确保留 PBKDF2-HMAC-SHA256 600,000 次作为密码安全目标，禁止为了适配 Workers CPU 限制而降低迭代数。

Remote KDF #130 的真实托管响应为：

`NotSupportedError: Pbkdf2 failed: iteration counts above 100000 are not supported (requested 600000)`

该响应证明 Cloudflare 托管 Workers Web Crypto 当前无法执行项目要求的 600,000 次 PBKDF2。Analytics 没有匹配 invocation，因此没有 CPU/内存实测样本。当前 `WorkerKdfGate` 必须 fail closed。不能把本地 Wrangler 成功、本地 Node/Wasm wall time 或 100,000 次参数当成替代验收。

因此评估方向调整为：密码派生与密码凭据交给托管身份服务；TeamWork 保留账号业务属性、组织层级、角色、代理、任务数据、内部 D1 映射和应用自己的授权边界。

## 2. 候选对比

| 维度 | Firebase Authentication Spark | Supabase Auth Free |
|---|---|---|
| 标价 | Spark 无成本档；大多数邮件/社交登录方式 3,000 DAU/日 | Free $0；50,000 MAU |
| 账号总数/容量 | Registered users 不限总量 | Total users unlimited，50,000 MAU 免费额度 |
| 管理员创建/维护账号 | Identity Platform 管理 REST API 支持 Google OAuth 2.0 管理员凭据创建、更新/禁用、删除 | Auth Admin API 支持服务端邀请/管理；需要项目 secret key |
| 禁止自助注册 | Firebase Auth 设置可禁用终端用户创建和删除账号 | Auth General Configuration 的 “Allow new users to sign up” 可关闭 |
| 密码重置邮件 | Spark 150 封/天；重置链接 1,500 个/天 | 可配置 Auth 邮件模板和 SMTP；具体邮件速率受项目限额/SMTP 提供商影响，需 PoC 核对 |
| 运行连续性 | 官方免费额度文档未列出因 7 天低活跃自动暂停 | Free 项目若 7 天数据库活动不足可能暂停；“每天少量请求通常足够”但不保证 |
| 数据/备份 | Auth 仅保存身份凭据；TeamWork D1 仍保留业务数据 | Free 项目 500MB Postgres；Free 不含自动备份；本项目不打算迁移任务数据 |
| Cloudflare Worker 集成 | 推荐直接使用 Identity Toolkit REST API；管理接口需要短时 Google OAuth 2.0 access token。管理 SDK/Worker 兼容性须独立 PoC | 可以服务端调用 Auth REST/Admin API；`sb_secret_...` 只能保存在 Worker Secret，不能暴露浏览器 |

## 3. 证据与平台限制

### 3.1 Firebase Authentication Spark

- Firebase Auth 免费 Spark 档对大多数认证方式的每日活跃用户上限为 3,000；注册用户总数上限为 Unlimited。新账户创建频率限制文档列出每 IP 每小时 100 个账户。密码重置邮件 Spark 限额为 150 封/日，重置链接为 1,500 个/日。
- Firebase Auth 设置允许关闭用户自助创建/删除；关闭后，终端用户无法自行注册或删除账号，管理员仍可通过 Admin SDK/控制台管理。
- Identity Platform 的 `projects.accounts` Admin REST API 接受具备适当权限的 Google OAuth 2.0 凭据，可由可信服务端创建账号；`projects.accounts.update` 可更新密码或禁用账号；`projects.accounts.delete` 可删除账号。管理调用需要相应 IAM 权限和 `identitytoolkit` OAuth scope。
- Firebase Auth REST API 提供邮件/密码登录和用户令牌流程。建议 Rust Worker 直接调用 HTTPS REST API，而不是默认把 Firebase Admin Node SDK 打包进 Worker。Node Admin SDK 的运行环境要求与 Cloudflare Worker 运行时并不相同，直接 REST 方案仍须用真实 Worker 构建与 Emulator/测试项目验证。
- 管理 API 需要服务账号 OAuth 凭据。初步方案是使用最小权限服务账号，仅允许所需的创建/更新/禁用/删除权限，私钥只放 Cloudflare Worker Secret；在 Worker 内通过 Web Crypto 签署短时 JWT、向 Google OAuth token endpoint 换取短期 access token。该 JWT 签署、密钥轮换与 IAM 配置尚未实现/验证，属于 PoC 必测项。

### 3.2 Supabase Auth Free

- 官方 Free 套餐标示 $0、50,000 MAU、500MB 数据库、5GB egress、1GB storage；Auth 支持用户管理，套餐也包含 Custom SMTP。
- Auth General Configuration 允许关闭 “Allow new users to sign up”；关闭后只允许已存在用户登录。Admin 邀请用户必须从可信服务端或 Dashboard 执行，API 使用项目 secret key。
- 官方明确 Free 项目低数据库活动超过约 7 天时可能被暂停；活动通知并不保证项目不会暂停。官方生产清单还指出 Free 不提供自动备份下载/自动备份能力。即使 TeamWork 日常使用可能满足活动要求，仍有服务中断风险。
- Supabase 项目 Secret Key `sb_secret_...` 绕过 RLS，必须只留在可信服务端；不得写入浏览器或公开环境。

## 4. 初步判断

**建议将 Firebase Authentication Spark 作为第一候选，做小范围独立 PoC；Supabase Auth Free 保留为备选，不建议直接把 Supabase Free 当作长期生产依赖。**

理由：
1. 20–100 人内部系统远低于 Firebase Spark 的 3,000 DAU 免费额度；150 封/天密码重置邮件也有较大余量。
2. Firebase 能关闭用户自助注册，并提供管理员创建、密码设置/重置、禁用/删除用户的管理能力，与“管理员/主管建号”的既定产品规则更贴合。
3. Supabase REST/Admin 集成更直接，但 Free 项目低活跃暂停和没有自动备份的运营风险更明显。

这只是候选顺序，不是切换决定。Firebase Worker 集成复杂性高于 Supabase，尤其是 Google OAuth service-account JWT、最小 IAM 权限、ID token 验证、token refresh/revocation 与本地 Emulator 集成；PoC 若不能用 Rust/Workers Web Crypto 安全可靠地完成，就应重新比较 Supabase 或其他身份服务，不应继续加大自建 KDF 范围。

## 5. 建议的目标架构（仅供 PoC）

1. Firebase 负责密码存储、邮件/密码登录、验证邮件、密码重置和外部身份生命周期。
2. D1 继续作为 TeamWork 业务用户、组织层级、状态、角色/Scope、代理和任务授权的数据源。新增不可变映射 `external_auth_provider + external_subject_id`；不得把外部 JWT 中未经服务端验证的自定义字段当作 RBAC 权限。
3. 登录流程由 Worker 调用认证提供商，严格验证 ID token 的签名、issuer、audience、subject、expiry 和撤销/禁用状态，再映射到 D1 内部用户；通过后才签发现有 `__Host-session` / 应用 Session。外部认证成功不自动意味着 TeamWork 账号激活。
4. 管理员建号必须先通过现有系统 RBAC；认证服务创建用户和 D1 用户/组织关系是跨系统操作，不存在同一数据库事务。实现必须使用明确的 pending/provisioned/failed 状态、幂等 operation ID、补偿删除/重试和审计日志，不能只依赖“先写一个再写另一个”的乐观流程。
5. 禁用/归档时，先撤销 TeamWork 内部 Session/权限，再调用身份服务禁用外部凭据；任何失败必须记录可重试状态，不能把部分成功报告成完整归档。
6. 生产密钥均通过 Worker Secret 配置；服务账号权限最小化，不使用浏览器持有管理员凭据。密码、临时重置码、服务账号私钥和 access token 不得记入日志或 D1。

## 6. PoC 验收清单

- [ ] 建立无新增费用的 Firebase Spark 测试项目；确认仅使用 Email/Password，不开启电话/SMS、付费 Identity Platform 或额外付费 Google Cloud 资源。
- [ ] 关闭用户自助注册与自助删除；验证普通 Web API signup 被拒绝。
- [ ] Rust Worker 从 Secret 加载服务账号凭据，签署最小 scope 的短时 OAuth assertion 并换取 access token；验证 token 缓存、过期刷新、密钥轮换与失败关闭。
- [ ] 通过 Identity Toolkit REST 登录合成用户，并验证 ID token 的签名、issuer/audience/expiry 与账户状态。
- [ ] 管理员在现有 TeamWork RBAC 授权后创建用户、重设密码、禁用/启用、删除用户；普通用户和低权限管理者不能调用越权操作。
- [ ] 验证外部身份与 D1 用户映射的一致性；模拟网络超时、重复请求、外部成功而 D1 失败、D1 成功而外部失败，并验证幂等/补偿。
- [ ] 验证密码重置邮件配额和可达性；确保内部通知仍保持 in-app only，不将外部服务通知扩张为产品通知。
- [ ] 验证禁用用户的旧 Session 立即失效，外部 token 过期/撤销行为符合设计。
- [ ] 在本地 Firebase Emulator 完成隔离集成测试，再对无真实用户数据的测试项目完成端到端测试；留存准确配置与运行限制。
- [ ] 完成独立安全审查后，再提出是否切换认证架构的决策；未经明确批准，不修改生产认证数据/Secret/Worker。

## 7. 官方参考

- Firebase Authentication limits: https://firebase.google.com/docs/auth/limits
- Firebase user management / disable end-user signup: https://firebase.google.com/docs/auth/users
- Identity Toolkit Admin create account: https://docs.cloud.google.com/identity-platform/docs/reference/rest/v1/projects/accounts
- Identity Toolkit Admin update/disable account: https://docs.cloud.google.com/identity-platform/docs/reference/rest/v1/projects/accounts/update
- Identity Toolkit Admin delete account: https://docs.cloud.google.com/identity-platform/docs/reference/rest/v1/projects/accounts/delete
- Firebase Auth REST API: https://firebase.google.com/docs/reference/rest/auth
- Supabase Free pricing/quotas: https://supabase.com/pricing
- Supabase inactivity pause: https://supabase.com/kb/faqs/platform/free-project-pausing
- Supabase Auth configuration: https://supabase.com/docs/guides/auth/general-configuration
- Supabase Auth Admin users: https://supabase.com/docs/guides/auth/users
- Firebase Admin SDK setup: https://firebase.google.com/docs/admin/setup
