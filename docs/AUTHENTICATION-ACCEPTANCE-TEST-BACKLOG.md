## 2026-12-30 晚间 KDF 远程门禁校准（覆盖下方旧授权快照）

- Auth Benchmark POC #315 [Run 52772905807](https://github.com/yitao2/tasks-manager/actions/runs/52772905807) 成功，只证明本地/隔离 Harness。
- 真实 Preview Benchmark #8 [Run 52774547485](https://github.com/yitao2/tasks-manager/actions/runs/52774547485) 在 `Verify Cloudflare credentials and Preview config` 步骤失败；缺少 GitHub Actions Secret `CLOUDFLARE_PREVIEW_TEST_API_TOKEN`。Preview 尚未创建，请求矩阵未执行，CPU P95/max、memory P999 和 sampleInterval 均无真实样本。
- 此次 Preview Token 与此前 Remote Dev Token 是不同 Secret；不得把旧 `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 当成已配置，也不得复用已消耗的旧 Token。用户在 GitHub Actions Secrets 配置新的专用 Token 后，才可继续已授权的单次 Preview 测量。
- 60,000 次参数仅是兼容性/性能测试候选，低于 OWASP 600,000 次参考基线；即使远程资源测量通过，也仍需独立安全评审。WorkerKdfGate 保持 fail closed。

---

## 2026-12-30 Remote KDF #133 托管测试终态补充

- [Run 52726361370](https://github.com/yitao2/tasks-manager/actions/runs/52726361370)，授权触发 SHA afaeefac757acaf396b9d7cccd08494e8a9f212e。PBKDF2 60k 请求矩阵 541/541 HTTP 200、0 失败（cold 1 次；warm 并发 1/2/5/10 各 30 waves）。
- Analytics Preview 精确查询和 exact-scriptName fallback 均为空；CPU P95/max、memory P999、sampleInterval 均无数据，所以资源验收未关闭。不得将缺失样本视为通过。
- 临时 Remote Dev session 已停止；build-and-test success、deploy-phase0 skipped。Artifact 18230759538 保留请求矩阵、空 Analytics 结果和脱敏 Wrangler 日志。
- 原因修复已完成：benchmark Wrangler 显式启用 `[previews.observability].enabled=true`，配置解析器仅允许该 Preview 开关，Analytics validator 要求 previewSlug。#249/#250 的失败来自重复根键测试夹具；修复提交 `b1a68c3b` 后 Auth Benchmark #253 [Run 52734215953](https://github.com/yitao2/tasks-manager/actions/runs/52734215953) 20/20 实际步骤终态 success。
- #133 授权和旧 Token 已消耗，不得重跑/复用。本轮用户再次明确授权一轮新的 60k 隔离 Remote Dev 测量，绑定本次 main marker push 的准确 SHA，要求新专用 Token；WorkerKdfGate 持续 fail closed。60k 不等于 OWASP 600k，不构成生产安全批准。

---

## 2026-12-30 PBKDF2 参数调整：60,000 次测试基线

- 用户明确要求本轮不再测试 600,000 次，改测 PBKDF2-HMAC-SHA256 / 60,000 iterations / 16-byte random salt / 32-byte derived key。
- 应用候选适配器参数、哈希编码前缀 `i=60000`、Node Web Crypto 固定向量、独立 POC Worker 固定向量和远程 runner 响应断言均已更新。Product Worker #868 [Run 52710350640](https://github.com/yitao2/tasks-manager/actions/runs/52710350640) 已全绿；候选适配器 Runtime 的十项检查均通过。
- 新参考向量（synthetic-password-for-benchmark-only / teamwork-benchmark-salt）为 `81c342fee79f9fb0d356c57bad684f1817f1111f0e8ffe51df4a5515e6f9403e`。Auth Benchmark #248 [Run 52716309393](https://github.com/yitao2/tasks-manager/actions/runs/52716309393) 终态 success，Rust 参考字节数组修复后，Node、Python 与 Workers Web Crypto 输出一致。
- 60,000 次低于 Cloudflare Workers Web Crypto 100,000 次迭代上限；Product Worker Candidate Runtime 与 Auth Benchmark POC 本地 Wrangler smoke 均通过；远程 CPU 10 ms / 内存 / 并发仍未测量。
- OWASP 当前 PBKDF2-HMAC-SHA256 推荐 600,000 次；60,000 是本轮兼容性/性能测试参数，不构成生产密码安全批准。WorkerKdfGate 继续 fail closed。

---

# 认证与账号生命周期集中验收清单

## 2026-12-29 最新认证验收增量（Product Worker #861）

- Product Core Run `52433770620` 对 SHA `39c61d4ecf7ddcbaa88f108ecefbcf4d38ea737c` 16/16 success；Product Worker #861 [Run `52435187208`](https://github.com/yitao2/tasks-manager/actions/runs/52435187208) 对 main SHA `c7933559a6caf9086bc0a1927bd325df629dcaed` 的 56 个实际步骤全部 success、0 failure。唯一 skipped 为缓存命中的 `Install cargo-audit`，正式 Rust dependency audit 步骤已实际成功。
- A-SESSION-COOKIE：Worker #861 Step 33 完整通过。两个 D1 Batch 故障场景返回 503；成功调用生产 `start_and_persist_session()` 返回 200；验证 32-byte padded base64url Token、`__Host-session`、Path/Secure/HttpOnly/SameSite=Lax、无 Domain、Max-Age=2592000、JSON 不含明文 Token；原始 `%3D` Cookie 可成功 GET `/api/auth/session`；D1 仅有一条 Session、一条 `session.created` 且只存 32-byte TokenHash，Session lifetime 不超过 30 天。
- 账号凭据枚举查询：Worker #861 Step 40 通过，active/pending 返回内部凭据快照，disabled/archived/unknown 返回一致空结果；LoginService 的 dummy verification / generic `AuthenticationFailed` / no-Session 应用层路径已有 Core 测试证据。真实 KDF 成本相等仍未测量。
- Worker #861 Step 34 改密 D1 Batch 失败回滚、Step 38 Bootstrap 并发/回滚、Step 39 限流并发、Step 41 账号资料审计、Step 42 改密审计、Step 47 密码变更/管理员重置 SQL、Step 48 Session D1 原子性均实际通过。
- PBKDF2 候选 Worker Runtime（Step 35）仅为隔离测试；不代表生产算法获批，不解除 `WorkerKdfGate`。真实密码登录、初始化凭据、首次/主动改密与管理员重置成功路径仍不可用。

## 2026-12-29 认证验收当前基线（Core #650 + Worker #861）

- Core #650 对产品 Rust/SQL 源码 SHA `39c61d4ecf7ddcbaa88f108ecefbcf4d38ea737c` 16/16 success；Worker #861 在 `c7933559` 对 Worker smoke 与文档更新执行 56 个实际步骤并全部 success。`c7933559` 未更改 Core/Rust/SQL 产品实现，故 Core 证据继续适用。
- 认证 HTTP error mapping、账号状态/权限重验、登录限流、Session purpose/撤销、改密/重置 D1 事务、账号归档 dummy verification、Session 成功/失败 Cookie 与审计原子性均具备自动化证据。
- 自动化来自本地 Wrangler、隔离 D1、合成账号与 Session；PBKDF2 candidate、SQL 与错误映射测试不得当成真实 KDF 资源数据或生产认证批准。
- 2026-12-29 源码静态复核未发现立即修复的认证授权或 D1 事务缺陷；真实认证成功路径仍受独立 KDF 门禁限制。

## 2026-12-29 认证验收当前基线（对齐 Product Worker #857 / Core #650）

- 当前同 SHA 产品自动化基线为 `5c5ee40ac9f9549299d5e659e44975613ce3bc0f`：Product Core #650 [Run 52430753074](https://github.com/yitao2/tasks-manager/actions/runs/52430753074) 16/16 success；Product Worker #857 [Run 52430753091](https://github.com/yitao2/tasks-manager/actions/runs/52430753091) 56 个实际步骤 success、0 failure，只有 cargo-audit 安装因缓存命中 skipped，审计主体通过。
- 登录 HTTP error mapping、archived account dummy verification/no-Session、Session Cookie D1 Batch failure cleanup、改密 Batch rollback、Session issuance atomicity，以及既有登录限流/凭据查询、Session Purpose 与账号状态/权限重验均有实际 Worker/应用层测试证据。
- Worker #857 完整覆盖正式/隔离 Wasm、Clippy、原生适配器、HTTP/Chromium、Age/Wrangler 本地备份恢复、账号/组织生命周期、Scope/代理授权、统计 SQL 和 fresh migrations/ledger。改密并发 HTTP 200/409 另有 Worker #847 本地 D1 HTTP 证据。
- PBKDF2 候选本地 Worker Runtime、Web Crypto 固定向量、故障映射和 Remote Dev 诊断 harness 已有本地/隔离 CI 证据；这些仅证明候选/脚本本地行为，不批准生产算法/参数。
- 2026-12-29 源码静态审查未发现立即修复的认证授权或 D1 事务缺陷；这不等于真实认证成功路径已可用。

### 2026-12-29 已关闭的非 KDF 验收项

- [x] A-SESSION-COOKIE：隔离 `poc-session-tests` 直接调用生产 `start_and_persist_session()`；Worker #861 Step 33 验证两类 D1 Batch 故障 503、成功签发 200、Cookie 属性与 30 天上限、原始编码 Cookie 的 Session API 往返，以及唯一 Session/审计记录和 32-byte hash-only 持久化。证据：SHA `c7933559a6caf9086bc0a1927bd325df629dcaed`，Run `52435187208`。此项不执行真实密码/KDF。
- [x] 账号枚举查询与应用层拒绝语义：Worker #861 Step 40 通过 disabled/archived/unknown 查询返回同样空结果；Core LoginService 测试覆盖 dummy verification、错误凭据统一 `AuthenticationFailed` 和不签发 Session。该项不证明生产 KDF 的真实计算成本相等。

### 当前仍未关闭的认证项

- [x] 应用层归档账号登录路径：`UserStatus::Archived` 使用 dummy verification，返回统一 `AuthenticationFailed` 且不签发 Session；Core #650 workspace tests 与 Worker #857 native Worker adapter tests 均通过，SHA `5c5ee40ac9f9549299d5e659e44975613ce3bc0f`。该项只关闭归档账号拒绝路径，不启用生产 KDF。

### A-LOGIN-HTTP-MAPPING：登录 HTTP 错误映射稳定性
- [x] `LoginError` 的 InvalidConfiguration/InvalidRequest、AuthenticationFailed、RateLimited、KdfUnavailable、StorageUnavailable 分别映射到稳定 HTTP 状态与错误码；新增 `crates/task-worker/src/auth_login_api.rs` 单测已由 Product Worker #856 [Run 52428949147](https://github.com/yitao2/tasks-manager/actions/runs/52428949147) 的 `Run native Worker adapter unit tests` 步骤通过（SHA `76961599695c5d90fedb8bf689c8905537f6d6df`）。这只关闭错误映射单测，不代表完整 Worker run 完成，也不解锁真实 KDF 成功路径。

1. **非 KDF 待测项：** Session Cookie 契约和账号枚举查询/应用层拒绝语义已关闭；继续核对其余未勾选项及 M5 人工旅程。真实密码成功路径继续留在 KDF 门禁之后。
2. **KDF 授权门禁：** Workers Free CPU、memory P999、并发、P95、错误率和 1102 的真实远程样本尚不存在；Remote KDF #127 启动失败。需要准确新 SHA 单次授权和完整平台指标。WorkerKdfGate 继续 fail closed。
3. **真实成功路径：** 密码登录、正常 Session 签发、首位管理员/初始凭据、首次/主动改密和管理员重置成功流程，等 KDF 选型与生产适配器批准后验收。
4. **独立发布门禁：** 远程 D1、生产 DR、部署/访问入口、真实员工试用和真实匿名样本复算，不包含在 KDF 授权内。

> 以下复选框继续保留历史证据；新增关闭项必须对应准确 SHA、实际执行步骤和可复核运行记录。静态审查、候选 KDF 或 CI 前置步骤不得替代真实认证验收。



## 1. 当前实现边界

| 功能 | 当前代码状态 | 完整可用状态 |
|---|---|---|
| 登录应用服务、HMAC 共享限流、D1 凭据读取 | 应用服务、D1 适配器、限流清理和登录 HTTP 路由已接入；登录限流 D1 并发检查已通过 Worker | 生产 PasswordVerifier 仍为 fail-closed KDF Gate；真实登录不可用 |
| Session 签发 | Topcoat Token/Cookie、TokenHash D1 Batch 与创建审计已接线；Session 原子签发 SQL 和 migration ledger 已通过 Worker | 真实登录仍受 KDF Gate 阻断；Session 固定 30 天绝对期限，不滑动续期、不做原地 rotation（BLK-037 已按 DEC-0023 关闭） |
| 当前 Session / 登出 | GET/POST 路由、D1 撤销/审计、业务浏览器 Session smoke 已通过 | 真实密码登录签发 Session 仍受 KDF Gate 阻断 |
| 账号禁用 / 启用 / 终态归档 | API/D1 事务、审计、Session 撤销和 Chromium 管理员目录操作均已接入 | 本地/隔离 Worker 端到端已通过；真实员工账号操作仍须等生产认证、部署和数据授权 |
| 账号创建 KDF fail-closed | 管理员与团队经理账号创建 API 复用同一凭据签发门禁；有效 Session 下的 HTTP 503、响应字段白名单、无 Cookie 和 D1 无部分写入断言均已通过 | 本地/隔离 Worker HTTP + D1 验收已通过；真实凭据签发仍受 KDF Gate 阻断 |
| 首次 / 强制 / 主动改密 | Application、D1 Repository、POST 路由和页面已接线；改密 D1 transaction query、审计和 Session revoke 检查已通过 | KDF Gate 阻止生产验证与派生；真实密码旅程待 KDF 批准后执行 |
| 管理员密码重置 | Application、D1 Repository、POST 路由、目录操作与一次性密码展示已接线；D1 guarded update/audit/session revoke 查询已通过 | KDF Gate 阻止凭据签发；真实一次性密码签发和浏览器重置旅程待 KDF 批准后执行 |
| 管理员创建账号 | AccountCreationService、D1 原子创建、POST 路由、创建表单和上级选择已接线；pending 团队成员关系和 D1 创建 Batch 检查已通过 | KDF Gate 阻止初始凭据生成；真实初始密码签发与全角色浏览器创建旅程待 KDF 批准后执行 |
| 团队管理者创建直属下级 | POST 路由、服务端层级授权、团队选择和直属上级强制策略已接线；scope 与创建 Batch 检查已通过 Worker | KDF Gate 阻止初始凭据生成；完整浏览器创建旅程待 KDF 批准后执行 |
| 登录 / 改密页面导航 | 登录页、改密页、Session 驱动导航和管理界面相关 Worker Chromium smoke 已通过 | 成功密码登录/改密/重置旅程受 KDF Gate 阻断，需算法批准后验收 |

- [x] Workers Web Crypto PBKDF2-HMAC-SHA256 固定参考向量：Wrangler 本地 Worker Runtime 输出与独立 Node Web Crypto 参考向量逐字节一致；Auth Benchmark #51969081825 对 SHA `f25d47c09f438da62d144bd6c04fa2279c5c4fa1` success。该项仅证明实现输出正确，不批准算法/参数，也不证明真实 Workers Free CPU/内存/并发预算。
- [x] Worker Wasm build 与 Wrangler 本地 Runtime HTTP smoke：Auth Benchmark #51969081825 已实际构建 Worker Wasm 并请求本地 Worker Runtime；不连接 D1/Remote Dev/生产资源。

**KDF 安全门禁不是普通测试欠账。** `WorkerKdfGate` 当前对验证、哈希和初始凭据签发均返回 unavailable。此门禁用于阻止在真实 Workers Free CPU/内存/并发数据和算法批准前开放生产密码操作。不得以弱哈希、模拟验证或固定测试密码替代。

## 2. 集中测试执行清单

### ACCOUNT-ARCHIVE：账号禁用与终态归档

- [x] 只能从 disabled 状态归档；active/pending 账号直接归档必须拒绝。
- [x] 全局 `user:archive:all` 直接权限检查、最后一名 active system_admin 保护、直属 active 下级前置调整要求。
- [x] 归档 D1 Batch 原子级联：status=archived、auth_version 递增、Session 撤销、Team/Project 成员关系终止、Team/Project Scope 角色及双向代理授权撤销、append-only 审计写入。
- [x] D1 事务失败回滚、审计失败回滚、不可重放与归档不可恢复边界。
- [x] Chromium 管理员目录 E2E：筛选 disabled 账号、实际点击“归档账号”、POST 200、切换 archived 目录、状态显示“已归档”、归档按钮消失。
- [x] 在管理员 Session 仍有效时重放归档请求，返回 409 `archived_account_immutable`；使用目标账号独立浏览器上下文验证旧 Session 返回 401 `unauthenticated`。
- 验收证据：Product Worker Run [#51916148729](https://github.com/yitao2/tasks-manager/actions/runs/51916148729)，main SHA `bc3f21e584452c4d3297e858eb7e9d47c3ce8bab`，47/47 步骤成功；代码修复提交 `1900d4e`、`bd0c06c`、`2bbafee`，触发提交 `bc3f21e`。
- 说明：以上是本地 Wrangler + 隔离 D1 + 合成账号验收，不代表已授权操作真实员工账号或生产数据库。

### ACCOUNT-CREATE-KDF-GATE：管理员与团队经理账号创建 fail-closed

- [x] 应用服务先完成输入/授权上下文与层级规则校验，再调用初始凭据签发端口；凭据签发失败时不得调用原子持久化仓储（既有 Application 单测已覆盖）。
- [x] 管理员有效 Session 调用 `POST /api/admin/users`：KDF Gate 返回 HTTP 503 / `password_kdf_unavailable`，响应中的 user_id、username、display_name、manager_id、team_id、role、initial_password 全部为 null，不签发 Cookie。
- [x] 团队经理有效 Session 调用 `POST /api/manager/users` 创建直属下一层级账号：同样返回 503 / `password_kdf_unavailable`，不得签发初始密码或 Cookie。
- [x] 两条 HTTP 路径失败后直接查询 D1，目标 username 不存在，证明没有 users / membership / role / audit 部分写入。
- 验收证据：Product Worker Run [#51919367186](https://github.com/yitao2/tasks-manager/actions/runs/51919367186)，代码 SHA `5508d7668cbae62c09a890ea0f91c8714ed9e926`，47/47 步骤成功；新增代码位于 `crates/task-worker/scripts/ui-smoke.sh`。此测试只证明安全失败行为，不证明真实账号创建可用。

### AUTH-KDF-HTTP-GATE：管理员重置与首次改密的 fail-closed 回归

- [x] 有效系统管理员 Session 调用 `POST /api/admin/users/{id}/reset-password`：KDF Gate 返回 503 / `password_kdf_unavailable`，不返回一次性密码、不签发 Cookie；目标用户 password_hash、auth_version、Session 和 password.reset 审计均保持不变。
- [x] 有效 pending ChangePassword Session 调用 `POST /api/auth/change-password`：KDF Gate 返回 503 / `password_change_unavailable`，不签发 Cookie；目标用户 password_hash、auth_version、Session 和 password.changed 审计均保持不变。
- 验收证据：Product Worker Run [#51920376856](https://github.com/yitao2/tasks-manager/actions/runs/51920376856)，代码 SHA `91f9fbdf8511b2896f1e62f416ab59d4db2909a4`，47/47 步骤成功。管理员重置与 pending 改密 HTTP/D1 快照回归位于 `crates/task-worker/scripts/ui-smoke.sh`。该测试只证明 KDF 安全失败路径，不代表真实密码重置或改密可用。

### AUTH-BOOTSTRAP：首个系统管理员初始化
- [x] Worker 本地 HTTP 对未配置/未提供 `AUTH_BOOTSTRAP_TOKEN` 的 Bootstrap 请求 fail closed：Worker `51710652443` 对 SHA `90b8d7c` 实测 503，错误码 `bootstrap_secret_unavailable`，响应未返回 user_id/username/initial_password 且 Cache-Control 为单一 no-store；该子测试在后续竞态测试脚本错误前已通过。

- [x] Bootstrap HTTP Header HMAC 正反向矩阵：本地 CSPRNG 临时 Secret 下，缺失/过短/错误/513 字节 Header 均返回 401 `bootstrap_unauthorized`；正确 HMAC 返回 409 `already_initialized`，证明请求通过 HMAC 后进入应用服务，而本地 D1 已有合成用户时不能重复初始化。各路径均返回单一 `Cache-Control: no-store`，无 user_id/username/initial_password、无 Session Cookie、无 Secret/Token 回显。Product Worker Run `51716632704`（SHA `0e95467538079475f82797757a8efc065c8c2ba0`）综合 HTTP smoke 通过。
- [x] 缺失配置 Secret 的 Bootstrap 路由安全边界：Worker `51710652443` 的前置 smoke 实测缺失 Secret 返回 503、无凭据字段、单一 no-store；该轮后续因无关测试脚本 ReferenceError 失败。当前新矩阵用于补齐配置 Secret 时的 Header/HMAC 正反向验证。
- [x] Bootstrap HMAC 使用 Rust `Mac::verify_slice()` 验证标签；Worker HTTP smoke 覆盖正确/错误/缺失/越界 Header、响应无 Secret 回显及 no-store。另将 Secret 在日志、审计、D1 中的全路径审查作为单独安全检查继续保留。
- [x] D1 bootstrap adapter 独立拒绝 username/normalized_username 不一致、trim/control 字符异常、lowercase 后超长以及未规范化 email/display_name；纯输入守卫 `validate_bootstrap_account` 的 Worker 原生单测覆盖 normalized username 不一致、Unicode lowercase 扩展、trim/control 字符、显示名/邮箱/密码哈希长度和时间边界。Product Worker `51727069526` Step 7 `cargo test --locked --lib` 34/34 通过。
- [x] 空数据库正确创建首位管理员：`pending`、`force_password_reset=1`、global `system_admin` role、`account.created` 审计。（Product Worker `51727069526` Step 27 Bootstrap D1 Batch/并发/回滚验收通过；Core SQL 回归 `51704561156` 6/6 通过。）
- [x] 只允许空 `users` 表初始化；即使数据库已有普通用户但不存在管理员，也不能通过 bootstrap 接管。（Product Worker `51727069526` Step 27 Bootstrap D1 Batch/并发/回滚验收通过；Core SQL 回归 `51704561156` 6/6 通过。）
- [x] 两个并发 bootstrap 请求只能有一个成功；失败请求不能留下额外 users/user_roles/audit 记录。（Product Worker `51727069526` Step 27 Bootstrap D1 Batch/并发/回滚验收通过；Core SQL 回归 `51704561156` 6/6 通过。）
- [x] user INSERT、system_admin role grant 或 audit 写入任一失败时，整批回滚，空库状态保持不变。（Product Worker `51727069526` Step 27 Bootstrap D1 Batch/并发/回滚验收通过；Core SQL 回归 `51704561156` 6/6 通过。）
- [x] 初始化成功后的重复请求返回稳定 `already_initialized`；清除或重新设置 Worker Secret 不能重置数据库初始化状态。（Product Worker `51727069526` Step 27 Bootstrap D1 Batch/并发/回滚验收通过；Core SQL 回归 `51704561156` 6/6 通过。）
- [x] `/setup` 匿名页面与 Bootstrap API 拒绝路径：本地 Worker HTTP smoke 验证 `/setup` 返回 200、`no-store` 与安全响应头、无 Session Cookie/Secret 回显；Bootstrap API 对缺失、过短、错误、超长令牌拒绝，正确令牌在已初始化数据库上返回 `already_initialized`。Product Worker [#51952667299](https://github.com/yitao2/tasks-manager/actions/runs/51952667299) 对 SHA `78331c920ec7ad73bb5f5195e68815a2a2c51d48` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。
- [ ] 首个管理员初始化成功路径：仅空库 + 正确 Secret 创建首个管理员；一次性初始密码只在成功响应展示一次且可复制，后续请求不能重取。当前生产 KDF Gate 仍 fail closed，真实成功路径未验收。
- [ ] 首个管理员登录后只能进入改密流程；首次改密后可访问 BusinessApi，旧 Session 撤销。
- [ ] 初始化成功后按运维手册删除 `AUTH_BOOTSTRAP_TOKEN` Worker Secret；KDF Gate 未关闭前此流程必须返回 503 且不得写库。
- [x] D1 Bootstrap Repository 原子批次/并发回归：直接提取正式 Rust 仓储 SQL 并应用全部正式 migration，覆盖空库创建、既有普通用户阻止接管、重复执行无第二组记录、角色写入失败回滚、审计写入失败回滚及两个并发初始化只有一个成功。Product Core Run `51704561156`（SHA `81a19545b20ac53abb255012469fe75e7e3aaccc`）通过 6/6；当前 Worker Run `51727069526` Step 27 再次通过 D1 Batch/并发/回滚测试。HTTP Secret/HMAC 由 Step 24 单独验收，真实凭据签发仍受 KDF Gate 阻断。

### AUTH-LOGIN：真实登录与 Session 签发

**Worker PBKDF2 候选适配器（未启用、未选型）**

- [x] `WorkerPbkdf2Candidate` 固定版本哈希解析与十六进制 codec：拒绝错误算法/版本/迭代次数、salt/digest 长度、大小写/非法十六进制及尾随字段；3 项 Worker 原生单测已通过 Product Worker #51952667299。此项仅证明编码解析，不证明 PBKDF2 派生正确性或生产算法已获批准。
- [x] 候选密码哈希生成与完整验证闭环（隔离 Worker Runtime）：Product Worker #809 实际启动仅启用非默认 `poc-kdf-tests` feature 的本地 Wrangler Worker，验证 16-byte CSPRNG salt、同密码不同 salt、正确/错误密码、固定版本化哈希格式和存储往返。证据：[Product Worker #809](https://github.com/yitao2/tasks-manager/actions/runs/52226599245)，SHA `dfa3ca79f0f1bd0619c7ee8562617d46035ce6b6`，`kdf-candidate-smoke.sh` 输出 `Production PBKDF2 candidate Worker Runtime round-trip smoke passed.` 仅关闭候选适配器本地正确性；生产 PasswordVerifier 正式路由集成仍受远程资源测量和算法审批门禁约束。
- [x] Workers Web Crypto PBKDF2-HMAC-SHA256 固定参考向量：本地 Wrangler Worker Runtime 输出与独立 Node Web Crypto 参考向量逐字节一致；Auth Benchmark #51969081825 对 SHA `f25d47c09f438da62d144bd6c04fa2279c5c4fa1` success。仅关闭固定向量正确性子项，不代表生产算法/参数获批。
- [x] 同密码不同 salt 得到不同哈希；同一 hash 正确密码验证成功、错误密码失败；覆盖候选存储格式完整 round-trip。Product Worker #809 的隔离 Worker Runtime 端到端 smoke 全部通过；不代表候选已注入正式认证路由。
- [x] 候选验证比较使用 `subtle::ConstantTimeEq` 对 32-byte 派生值进行常量时间比较；隔离 Worker Runtime smoke 分别验证正确/错误密码分支（Product Worker #812，Run `52229898676`）。该证据为调用路径/实现审查，不是计时侧信道测量。
- [x] 未知/不可用账号使用 `verify_password(&[], None)` 运行固定工作因子的 dummy KDF，且返回 false；候选 Worker Runtime smoke 已通过（Product Worker #812，Run `52229898676`）。
- [x] 损坏存储哈希在 Worker Runtime 中返回 `InvalidEncoding`；LoginService 对损坏哈希再执行 dummy verification，失败时映射为 `StorageUnavailable`，不签发 Session（应用层单测由既有 Product Core 验收覆盖）。
- [x] 候选适配器级 Worker Runtime 故障注入：使用编译期 Closure 分别使 `getRandomValues`、`SubtleCrypto.importKey`、`SubtleCrypto.deriveBits` 失败，验证 PasswordVerifier/PasswordHashGenerator/InitialCredentialIssuer 对应路径统一映射为 `Unavailable`；隔离 smoke 返回的仅为非敏感布尔状态，不发 Session Cookie、不暴露密码/哈希。Product Worker #838 [Run 52264403010](https://github.com/yitao2/tasks-manager/actions/runs/52264403010) 与 #840 [Run 52268949620](https://github.com/yitao2/tasks-manager/actions/runs/52268949620) Step 35 通过。
- [ ] 将上述候选适配器异常注入接到业务 HTTP 入口，验证生产 API 响应映射 503、无 Cookie/初始凭据且 D1 不留半成品；目前候选尚未接入正式认证 API，`WorkerKdfGate` 继续 fail closed。
- [x] CSPRNG 候选路径：适配器使用 Workers `crypto.getRandomValues` 生成 16-byte salt 与 24-byte 初始随机字节；隔离 Worker Runtime 验证 salt 随机化、初始凭据 48 位小写十六进制长度及哈希往返。证据：Product Worker #809。此处验证的是 API 使用与格式/往返，不是统计熵证明；明文不入 D1/日志/审计仍按下方正式认证和数据路径专项单独验收。
- [x] Worker Wasm target 下 `js-sys` / Web Crypto ImportKey / deriveBits 的本地 Wrangler Runtime 固定向量兼容性；Auth Benchmark #51969081825 已通过。该测试只证明运行时调用和输出正确，不得把墙钟时间冒充 CPU time。
- [ ] Workers Free 真实 CPU/内存/并发资源测量与算法参数审批；仍需单次授权。
- [ ] 只有获得明确授权后才执行 Workers Free 远程 benchmark；记录平台 CPU time、峰值内存、冷/热请求、1/2/5/10 并发、P95、失败率和 1102 事件。真实指标达到安全余量并经算法批准之前，不得把候选注入 API。

- [ ] 在 KDF 选型获批后实现生产 PasswordVerifier / PasswordHashGenerator / InitialCredentialIssuer，并使用平台 CSPRNG 生成 salt 和一次性密码。
- [ ] 使用真实 Workers Free 资源证据完成算法正确性、参数上限、冷/热请求、1/2/5/10 并发、CPU、内存、P95 和失败率验收。
- [x] 应用层 BLK-036 回归（非真实登录 API E2E）：空白用户名在来源限流后执行 dummy verification；损坏 stored hash 走 dummy verification 且不签发 Session；Session 冲突统一为认证失败，存储故障映射为 unavailable。Product Core Run `51568058982` 中对应 5 项 login 单测通过。
- [x] 空密码应用层路径：`empty_password_runs_dummy_verification_after_both_rate_limits` 与 `empty_password_dummy_runtime_failure_fails_closed_without_session` 验证来源/账号限流后执行 dummy KDF、不读取凭据、不签发 Session，dummy KDF 不可用时 fail closed。Product Core #628（Run `52259176334`，SHA `8c025f4`）Workspace tests 通过；此项仅关闭应用层单测，不代表真实登录成功路径获批。
- [ ] 登录成功 API 路径：有效 active 用户、pending 用户、正确/错误密码、未知用户、disabled、archived、损坏哈希及成功 Session 浏览器旅程；当前生产 KDF Gate 未解除，不能伪造成功。
- [x] 登录 API KDF fail-closed 路径：本地 Wrangler 使用合成账号请求 `/api/auth/login`，返回 503、no-store，不签发 Cookie、不回显测试密码或 Secret；登录限流来源摘要仍按可信 `CF-Connecting-IP` 而非 `X-Forwarded-For` 分桶。Product Worker #812 [Run `52229898676`](https://github.com/yitao2/tasks-manager/actions/runs/52229898676) 完整通过。
- [x] 请求体大小：当前 HTTP smoke 对 `/api/auth/bootstrap`、`/api/admin/users`、`/api/manager/users` 验证恰好 8192 字节的 JSON 可进入认证处理（匿名 401）；对 `/api/auth/login`、`/api/admin/users`、`/api/manager/users` 验证 8193 字节返回 413；对未配置窄范围 BodyLimit 的 `/api/notifications/read` 发送 8193 字节仍到达认证层返回 401。所有响应同时验证 no-store、安全响应头、无 Cookie 与无凭据回显。Product Worker Run `51721299824`（SHA `3507536cb592ea55fa2dee5eceb94f8b17b2abd4`）Step 23 实际通过。
- [x] 账号枚举应用层/查询语义：D1 查询对 disabled、archived、unknown 返回统一空结果；LoginService 对未知/禁用/归档用户、错误密码与损坏哈希执行 dummy verification，统一拒绝且不签发 Session。Worker #861 Step 40 + Core #650 LoginService 测试通过。
- [ ] 真实 KDF 启用后，进一步测量未知/禁用/归档/错误密码与正常账号的 KDF 计算成本与时序边界；该项依赖 Remote KDF 测量和算法审批。
- [x] 登录限流 HTTP 来源隔离：两次本地合成登录请求携带不同 `X-Forwarded-For`，但 D1 只有一个可信 `CF-Connecting-IP` 来源摘要桶（attempt_count=2）；两个规范化账号产生独立 account 摘要桶（各 1 次）。KDF Gate 返回 503，未签发 Cookie、未回显密码/Secret。Product Worker Run `51716632704`（SHA `0e95467538079475f82797757a8efc065c8c2ba0`）综合 HTTP smoke 通过。
- [x] 限流 Secret 缺失/过短的 HTTP 路由响应边界：独立 Wrangler 本地 Worker 分别省略 `AUTH_RATE_LIMIT_HMAC_KEY`、配置短值；两个场景均返回 503 `authentication_unavailable`、no-store、无 Cookie/用户名/密码回显，且请求前后 D1 全部限流 HMAC 摘要桶完全不变。Product Worker Run `51721299824` Step 23 日志分别输出 `Login HTTP with missing AUTH_RATE_LIMIT_HMAC_KEY failed closed...` 与 `Login HTTP with short AUTH_RATE_LIMIT_HMAC_KEY failed closed...`。
- [x] 限流清理与来源额度预留的事务原子性模型：模拟清理成功但 source INSERT 失败、以及清理本身失败，两种情况下均回滚删除且不得产生来源额度桶。Product Core [#51949383244](https://github.com/yitao2/tasks-manager/actions/runs/51949383244) 对 SHA `f984f30ff9b50f82126addb89453909cc3433586` success；新增两个 `test_auth_login_rate_limit` 回归通过。
- [x] Worker D1 Batch 运行时故障注入：本地 Wrangler 登录 HTTP 分别注入 cleanup DELETE 失败、source reservation INSERT 失败；两种情况均返回 503 `authentication_unavailable`、无 Session Cookie/凭据回显，且请求前后完整 D1 限流摘要桶快照一致。Product Worker [#51950036349](https://github.com/yitao2/tasks-manager/actions/runs/51950036349) 对 SHA `cb584a5cf577190ceee388db6c5df65b52970b14` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。
- [x] D1 登录限流仓储回归：覆盖额度边界/重置、source/account 桶独立、时间回拨、7 天过期清理、HMAC 域分离、存储摘要脱敏、参数拒绝和并发不超发。Product Core Run `51704561156` 全量 `test_*.py` 回归通过；该组测试不等同于 Worker HTTP 层对 `CF-Connecting-IP` 与伪造 `X-Forwarded-For` 的真实请求验收。
- [x] Session D1 查询契约（SQLite migrations + 实际 Worker SQL）：active/pending 用户仅存 TokenHash；disabled/archived/stale auth_version 拒绝；固定 30 天上限、重复 TokenHash 拒绝、Session 与 `session.created` 审计回滚及 append-only 均通过 Product Worker #810（Run 52228322263）。这是隔离 SQLite SQL 回归，不是正式登录 HTTP E2E。
- [x] 隔离 Session 成功签发 Cookie 契约：Worker #861 Step 33 验证 256-bit Token 编码形态、`__Host-session`、HttpOnly/Secure/SameSite=Lax/Path=/、无 Domain、30 天 Max-Age、无 JSON Token、真实 Session API 往返和 D1 hash-only。该测试证明尺寸/格式与 Cookie 契约，不构成统计熵证明。
- [ ] Session Token CSPRNG 熵的正式安全评估，以及真实密码登录后浏览器完整 Session 旅程；后者须等生产 KDF 获批后执行。
- [x] Session 生命周期决策已按 DEC-0023 冻结：固定 30 天绝对有效期；无空闲超时、无滑动续期、无静默 refresh、无原地 Token/Cookie rotation、无 last_seen_at；到期重新登录签发新 Session。
- [x] D1 Session 签发 SQL 回归：覆盖 active/pending 用户 hash-only Session、disabled/archived/stale auth_version 拒绝、非法 Hash/无界 expiry 拒绝、重复 TokenHash、Session 与审计原子回滚及 append-only 审计。Product Core Run `51704561156` 的 146 项 migration/query 回归全部通过；真实登录 Cookie/Token 旅程仍受 KDF Gate 阻断。
- [x] D1 签发竞态守卫：模拟读取凭据后账号被禁用或 auth_version 递增，旧凭据快照不得创建 Session，也不得写入 `session.created` 审计。Product Core Run [#51947534636](https://github.com/yitao2/tasks-manager/actions/runs/51947534636) 对 SHA `42197b6e4d14b7d57bed76a3c4f924dadfdf7587` success；测试 `test_account_status_or_auth_version_change_after_credential_read_blocks_session_issue` 通过。
- [x] Topcoat CookieJar 适配器级失败清理：测试通过真实 `CxTestBuilder`、`SessionConfig`、`CookieTokenStore` 和生产 `clear_failed_session_cookie()`；模拟 `StorageUnavailable` 后断言 Session token state 清空、`__Host-session` 不在 CookieJar、`write_cookies` 最终响应头不含未持久化原始 Token。Product Worker #51978743802 的 `Run native Worker adapter unit tests` 步骤 success。
- [x] Worker HTTP/运行时 Session 签发失败故障注入：隔离 `poc-session-tests` Worker 直接调用生产 `start_and_persist_session()`，由 local D1 trigger 分别注入 Session INSERT 与 `session.created` audit INSERT 失败；HTTP 503、无 Session/审计残留、Set-Cookie 不含未持久化 Token，默认构建测试路由 404。Product Worker #52032040106 已关闭该项；Product Worker #838 Step 33 与 #840 Step 33 对当前代码再次复验通过；Product Worker [#52211357713](https://github.com/yitao2/tasks-manager/actions/runs/52211357713) 对 SHA `b4d82c3cb2b967d6f30bff07b0491a2d676d7cf3` 再次通过。该项不代表真实密码登录成功。
- [x] pending 用户强制改密导航：合成 pending Session 访问 `/my-tasks` 必须跳转 `/change-password`，访问 `/login` 不得绕过改密页；Chromium 同时核对 pending 状态和 ChangePassword 页面。Product Worker #838/#839/#840 Step 32 均实际执行成功。
- [ ] 浏览器真实登录成功跳转、无效密码提示、限流提示、服务不可用提示的完整正反向旅程；成功凭据路径仍受生产 KDF Gate 阻断。
- [x] D1 首次/主动改密查询回归：覆盖 pending 激活、强制改密标记清除、auth_version 竞争、旧 Session 撤销，以及 disabled/archived/过期/撤销/跨用户 Session 拒绝；Product Core Run `51704561156` 通过。此项不代表真实密码 KDF/HTTP 改密旅程通过。

### AUTH-CHANGE：首次、强制与主动改密

- [ ] 当前 ChangePassword Session 可访问；匿名、过期、撤销、auth_version 不匹配和 disabled 账号拒绝。
- [ ] 当前密码正确/错误；pending、force_password_reset、active 普通账号的状态迁移。
- [ ] 新密码至少 12 字节且最多 1,024 字节；Application Service 与 HTTP handler 采用同一限制，不能只由浏览器校验。
- [ ] 空白/控制字符策略和两次确认校验；边界按冻结密码策略验证。
- [ ] 新 salt 不重复；哈希格式可解析、参数超限拒绝；错误密码不改变用户/Session。
- [x] 改密 SQL 状态迁移契约（SQLite migrations + 实际 Worker SQL）：首次改密使 pending 用户转为 active、清除 force_password_reset、更新哈希并递增 auth_version，追加 `password.changed` 审计并撤销全部旧 Session；旧 auth_version 不得写入。Product Worker #810（Run 52228322263）的 `test_auth_password_mutation_queries.py` 通过。
- [x] Worker D1 Batch 运行时原子性：本地 Wrangler D1 分别注入 `password.changed` audit INSERT 与 Session revoke UPDATE 失败，验证用户更新/审计/Session 撤销整批回滚；另验证成功路径写入哈希、激活 pending 账号、递增 auth_version、撤销全部旧 Session 并追加单条审计。Product Worker #838 [Run 52264403010](https://github.com/yitao2/tasks-manager/actions/runs/52264403010) 与 #840 [Run 52268949620](https://github.com/yitao2/tasks-manager/actions/runs/52268949620) Step 34 均通过。
- [x] 改密更新/审计/Session 撤销批次的 audit failure 和 revoke failure 整批回滚，以及成功提交路径：Worker #840 Step 34 通过。
- [x] SQLite SQL 并发模型：`test_concurrent_password_change_same_auth_version_has_exactly_one_winner` 使用两个独立 SQLite 连接/线程执行生产 Worker SQL，验证同 expected auth_version 仅一个事务更新/审计/撤销成功、另一个全零变更，版本只递增一次且全部旧 Session 撤销。Product Core #634（Run `52274019341`，SHA `5590724`）Workspace tests 实际通过。此证据只关闭 SQL 模型子项，不代表 Worker D1 HTTP E2E。
- [x] Worker D1 HTTP 并发改密：Worker #847（Run 52279587023，SHA 28727c0）实际通过两个请求读取同一旧 auth_version 后竞争生产 D1 Batch；断言恰好一个 200、一个 409、版本只递增一次、仅追加一条审计、全部旧 Session 撤销。测试屏障使用 Worker Delay + SendFuture 保证事件循环让出与路由 Future Send；生产 D1 Batch/冲突分类未改变。
- [x] `PasswordChangeService` 按 UTF-8 字节数的应用层边界：`invalid_requests_fail_before_any_credential_or_storage_access` 覆盖当前密码空/1025、新密码空/11/1025、非法 user/session/time 在任何仓储/KDF/D1 写入前拒绝；`password_byte_length_boundaries_are_inclusive` 覆盖新密码 12/1024、当前密码 1024 字节及多字节字符。Product Core #628（Run `52259176334`，SHA `8c025f4`）Workspace tests success；HTTP 边界与真实 KDF 改密仍独立验收。
- [x] Worker HTTP 改密字节边界：`ui-smoke.sh` 使用 pending 合成 Session 对新密码空/11/12/1024/1025 字节、当前密码空/1024/1025 字节逐项请求；非法输入预期 400，合法长度在 KDF Gate 下预期 503；每项检查 no-store、无 Set-Cookie/密码回显，且账号/Session/审计 D1 快照不变。Product Worker #817 [Run 52241091132](https://github.com/yitao2/tasks-manager/actions/runs/52241091132) 日志证明脚本已执行完 8 个请求并越过该循环到达后续 rate-limit D1 Batch 汇总提示；8 组 payload/response/header 文件全部生成，未触发该循环中的断言失败。整条 `ui-smoke.sh` 随后因本地 Worker 被 `stop_wrangler` 关闭后未重启，pending Session 后续请求连接失败（curl exit 7），所以本项只关闭 HTTP byte-boundary 子测试，不代表整条 UI smoke 通过。脚本缺少 Worker 重启点已在 `343d81bde219f056222581392e7d498170d4c406` 修复，等待下一轮完整 Worker 验收。
- [x] KDF Gate 下首次/强制改密 HTTP 失败路径：pending 合成 Session 的 `/api/auth/change-password` 返回 503 `password_change_unavailable`、no-store、无 Set-Cookie；前后密码哈希、auth_version、Session、审计快照完全一致。pending Session 可访问 ChangePassword 能力但 BusinessApi 仍 401，且可正常登出。Product Worker #810 [Run `52228322263`](https://github.com/yitao2/tasks-manager/actions/runs/52228322263) 与 #812 [Run `52229898676`](https://github.com/yitao2/tasks-manager/actions/runs/52229898676) 通过。
- [ ] 成功后 Cookie 清理；旧 Session 立即失效；重新登录后获得 BusinessApi Session。
- [ ] Chromium：首次登录必须改密、管理员重置后必须改密、已登录用户主动改密、成功后重新登录。

### AUTH-RESET：管理员密码重置

- [ ] 只有 active system_admin 且持有全局 `user:reset_password:all` 才可重置；普通成员、团队经理、主管、组长和代理权限均不能越权。
- [ ] 目标不存在、归档账号、禁用账号、pending/active 账号及最后一个 active system_admin 边界。
- [ ] 重置凭据为高熵一次性随机密码；哈希按批准算法签发；响应只返回一次明文密码。
- [ ] guarded UPDATE 重验操作者权限、目标 status/auth_version 和最后管理员保护；更新、`password.reset` 审计、Session 撤销同一 Batch。
- [ ] 无活跃 Session、存在多个 Session、并发重置、审计触发器故障和 Batch 中途故障回滚。
- [ ] API 不返回密码哈希、Token、TokenHash、auth_version；目录和刷新页面后不能再次获取初始密码。
- [ ] Chromium：重置按钮权限显隐、确认对话框、一次性密码显示/复制、重置后旧浏览器 Session 失效、目标用户首次改密。
- [ ] 团队 Scope 的 `user:reset_password:team` 目前仅在权限目录注册、没有授予任何角色；在角色政策经产品 Spec/迁移明确批准前，不开放团队级重置接口。
- [x] D1 管理员重置 SQL 回归：覆盖全局权限要求、非管理员拒绝、最后一个 active system_admin 保护，以及审计失败时密码更新与 Session 撤销整体回滚。Product Core Run `51704561156` 通过；一次性明文密码签发仍受 KDF Gate 阻断。
- [x] KDF Gate 下管理员重置 HTTP 失败路径：`/api/admin/users/{id}/reset-password` 返回 503 `password_kdf_unavailable`、no-store、无 Set-Cookie/一次性密码；前后目标账号 password_hash、auth_version、活跃 Session 和 credential audit 快照不变。Product Worker #810 [Run `52228322263`](https://github.com/yitao2/tasks-manager/actions/runs/52228322263) 与 #812 [Run `52229898676`](https://github.com/yitao2/tasks-manager/actions/runs/52229898676) 通过。
- [x] KDF Gate 下管理员重置 Chromium 浏览器路径：管理员在目录中筛选并精确选中合成目标账号，实际点击重置后 POST 返回 503 `password_kdf_unavailable`，no-store、无 Set-Cookie、无一次性密码面板/敏感字段，目标账号 password_hash/auth_version/Session/审计快照不变；无未处理 JavaScript 异常。Product Worker #838 与 #840 Step 32 通过。


### ACCOUNT-DETAIL：管理员账号详情

- [ ] 只有 active BusinessApi Session 且持有全局 `user:read:all` 的 system_admin 可读取 `GET /api/admin/users/{user_id}`；匿名 401、普通成员/团队管理者 403、非法 ID 400、不存在账号 404。
- [ ] 详情包含 username/display_name/email/status/manager_id/created_by/created_at，以及团队成员关系、项目成员关系、角色授予和撤销记录。
- [x] 管理员详情基础资料 SELECT 在同一 SQL 内重新检查 actor active、global system_admin 与 user:read:all，覆盖权限读取后被撤销的竞争窗口。Product Core Run `51706628922` 与 Product Worker Run `51713682995` 对相应权限 SQL 回归均通过。
- [x] 管理员团队/项目/角色关联读取完成后、响应返回前再次检查 actor active、global system_admin 与 user:read:all；读取过程中权限被撤销时不得返回已读取的关联资料。Product Worker Run `51713682995` 的管理员详情权限撤销专项 SQL 回归通过。
- [x] 管理者详情基础 SELECT 必须拒绝 disabled/archived target；团队/项目/角色关联读取完成后、响应返回前通过同一 SQL 再验证 actor/target active、直属上级、双方团队成员关系和 team Scope user:read:team。Product Worker Run `51713682995` 的 manager detail scope 专项查询回归通过。
- [ ] 管理者目录中 disabled/pending/archived 账号不得显示“查看详情”按钮；详情 SQL 与 UI 对 active target 约束保持一致。
- [x] SQLite 回归直接执行 Worker 使用的 `manager_user_detail_scope.sql`，覆盖有效直属下级、非直属、target disabled、双方成员关系失效、actor disabled、权限撤销和团队归档。已由 Product Core Run `51567606945`（SHA `a296ebc55c8a20079ee7e78d63aa3b428407b24f`）实际执行并通过，共 8 项用例。
- [x] 管理员详情最终响应权限复核 SQL 回归：从 `audit_api.rs` 提取正式 `has_global_audit_permission` SQL（管理员详情通过该函数复核），覆盖全局角色被撤销、actor 被禁用，以及仅持有 Team Scope `user:read:team` 的团队经理仍不能通过全局 `user:read:all` 查询。Product Core Run `51706628922`（SHA `0549cea2ed1567bdda03436e845e00f41ed65299`）通过 3/3 项；这是 SQL 回归，不是跨多次 D1 请求的完整 HTTP 竞态 E2E。
- [x] 管理员与管理者账号详情响应字段白名单已由 Worker Chromium 验证：不包含 password_hash、auth_version、Session ID/Token/TokenHash、KDF 参数或一次性初始密码；管理员邮箱按预期返回，管理者邮箱为 null。
- [ ] D1 多表关联不存在重复行、历史 inactive 成员关系/已撤销角色能正确展示；账号不属于任何团队/项目时返回空数组。
- [ ] 管理员目录“查看详情”展开/收起、切换不同账号详情、并发请求失败恢复和页面刷新后不缓存敏感资料。
- [x] D1 管理员账号资料更新与账号状态回归：覆盖最小化响应/不审计 PII、重复邮箱冲突原子性、审计失败回滚、仅允许管理员权限、禁用/归档目标边界、显式禁用权限和最后一个管理员保护。Product Core Run `51704561156` 通过；UI/HTTP 旅程与新加的权限撤销并发响应测试另行验收。
- [ ] 团队管理者的 team Scope `user:read:team` 不得因此读取全公司账号详情或邮箱。
- [ ] 管理者 `GET /api/manager/users/{id}?team_id=...`：只能读取操作者在该团队的直属 active 下级；同团队但非直属、其他团队下级、inactive/archived target、已移除 actor membership 或撤销权限均拒绝。
- [ ] 管理者详情只返回当前团队/该团队项目的成员关系和角色，不返回 email、global role、其他团队/项目关系；篡改 team_id 不得扩大范围。
- [x] 管理者目录切换 Team Scope、展开/收起和快速切换账号时，详情请求使用当前 team_id，旧请求完成不能覆盖新 Scope 内容。Chromium 通过延迟旧详情请求、收起并重新打开、确认新请求先完成，随后释放旧响应，验证旧结果不会覆盖新详情；Product Worker Run `51713682995`（SHA `82f87958b7cf4bfe53d77cf7d11836cee839225a`）完整通过。
- [x] Worker Chromium：管理员对真实合成账号点击“查看详情”，验证详情 API 200、团队/项目/角色三段 UI、收起后 DOM 移除、邮箱清除后显示 null。Worker Run `51570030067`（SHA `722715d624440ba2cc92fa30fff8815abec7fc72`）通过。
- [x] 账号目录渲染函数显式接收 `admin/manager` Scope 类型；管理员与管理者点击“查看详情”均由 Worker Chromium 验证，未再出现未定义变量，且分别请求对应 API。Worker Run `51570030067` 通过。
- [x] 成员通知隔离用例以成员自己的通知列表与 unread-count API 建立动态基线；验证成员列表不含管理员专用 notification_id/task_id，读取管理员通知返回 `updated:false`，双方未读数量均不变化。Worker Run `51570030067` 的 Chromium smoke 通过。
- [x] Worker Chromium：普通成员直接 GET 管理员详情返回 403 且 user=null；管理员/管理者详情字段白名单不包含密码哈希、auth_version、Session/Token 或 KDF 信息。Worker Run `51570030067` 通过。
- [x] Worker Chromium：管理者选择当前授权团队后对直属 active 下级显示详情入口；有效详情 API/UI 返回当前团队关系，邮箱为 null，角色只包含 team/project Scope。Worker Run `51570030067` 通过。
- [x] Worker Chromium：同团队非直属下级详情返回 404、未授权团队 team_id 返回 403、缺少 team_id 返回 400；越权响应不返回账号资料。Worker Run `51570030067` 通过。

### ACCOUNT-CREATE：完整账号创建与首次登录

- [ ] 系统管理员创建 member/team_leader/team_supervisor/team_manager；拒绝 system_admin 普通创建。
- [ ] 管理员可选择 active 直属上级；拒绝不存在、disabled、archived 上级；验证汇报关系不能形成环。
- [ ] 管理员团队角色创建要求 active team；顶层 member 可按规则不绑定团队。
- [ ] team_manager 只能创建直属 team_supervisor；team_supervisor 只能创建直属 team_leader；team_leader 只能创建直属 member。
- [ ] 管理者必须是目标团队 active 成员，并持有同 scope 的 create 与 role-assignment grants；不能跨团队、越级、改写 manager_id 或自我提权。
- [x] AccountRepository 创建 SQL 事务契约：创建 pending/force_password_reset 用户、初始 team membership、Scope role 和 `account.created` 审计；审计失败时用户/成员/角色全部回滚。Product Worker #810（Run 52228322263）的 `test_account_creation_repository.py` 直接提取 Rust 仓储 prepared SQL，并在 SQLite migration 数据库验证事务模型。此项是 SQL/事务回归，不等于 Cloudflare D1 Worker HTTP 账号创建成功旅程。
- [ ] 并发相同 username/email 唯一性、规范化用户名大小写、空白输入、事务审计失败回滚、pending 团队成员关系。
- [x] 直接调用 AccountCreationService 时同样拒绝用户名空白/超 128 字节/控制字符、lowercase 扩展后超 128 字节、显示名空白/超 120 Unicode 字符/控制字符、邮箱超 320 字节或控制字符；不依赖浏览器 maxlength。Product Core Run `51727066674` 对 SHA `1b9b32d` 全量 Workspace Tests 通过（13/13），无效输入在凭据签发前拒绝。
- [x] D1 AccountRepository 二次拒绝未 trim 的 username/display_name/email，并拒绝 lowercase 规范化后超过 128 字节的用户名；仓储返回 `InvalidInput`，Application 映射为 `InvalidIdentifier`。Product Worker `51727069526` Step 7 原生单测实际执行 `account_repository::tests` 与 `admin_bootstrap_repository::tests`，34/34 全部通过。
- [ ] 初始密码仅在本次创建成功响应展示一次；日志、审计、后续目录/详情均无明文密码或哈希。
- [ ] Chromium：管理员创建、直属管理者创建、无权限用户拒绝、团队/角色选项随授权变化、一次性密码复制、安全交付指引。
  - [x] KDF Gate 关闭时账号创建 HTTP 失败路径：系统管理员与团队管理者分别通过本地合成 Session 请求创建账号，均返回 503 `password_kdf_unavailable`、不返回 user_id/初始密码、不签发 Cookie，且 D1 不留下用户/成员/角色/审计半成品。Product Worker #810 [Run `52228322263`](https://github.com/yitao2/tasks-manager/actions/runs/52228322263) 与 #812 [Run `52229898676`](https://github.com/yitao2/tasks-manager/actions/runs/52229898676) 的 `ui-smoke.sh` 通过。此项不代表真实 KDF 成功创建/凭据签发/首次登录已验收。
- [x] KDF Gate 关闭时管理员账号创建浏览器 UX：Playwright 验证 503 `password_kdf_unavailable`、无账号 ID/一次性密码、不显示凭据面板、提示完成异步渲染且表单恢复可操作；Product Worker #51933737120（SHA `00d95af8fd409b404dc8ec4b3fe74e415139d5d1`）通过。
- [x] 管理员选择 member 时允许不选团队；选择 team_leader/team_supervisor/team_manager 时团队字段必须变为 required；表单 reset 并按成功路径派发 team change 后 required 状态恢复正确。Playwright 本地合成管理员 Session 回归由 Product Worker [#51954507518](https://github.com/yitao2/tasks-manager/actions/runs/51954507518) 对 SHA `b761d0f908d160fbe342e0d697d42968cd93d3c7` 完整通过（46/47 success、0 failure、1 cache-hit skipped）。该测试不创建真实账号，真实初始凭据签发仍受 KDF Gate 阻断。
- [ ] 首次登录后只能访问 ChangePassword API；完成改密后账号 active、force_password_reset=0、旧 Session 失效并重新登录。
- [x] D1 账号创建仓储回归：覆盖系统管理员创建顶层经理、经理/主管/组长只能创建直属下一层、组长不能创建主管、创建者不能被请求体替换为直属上级、审计失败回滚，以及 pending 成员关系不能提前重新激活。Product Core Run `51704561156` 通过；真实凭据签发/首次登录仍受 KDF Gate 阻断。

### UI / SECURITY：路由、导航与安全边界

- [ ] 未登录访问所有业务页面及 API；页面导航重定向不能替代服务端 401/403。
- [ ] 已登录用户访问 /login、pending 用户访问业务页、普通用户直接访问 /change-password 的导航行为。
- [x] Origin/CSRF（HTTP 代表性矩阵）：Worker Chromium smoke 验证同源 POST 不被拒绝、无 Origin/Fetch Metadata 的非浏览器请求按默认策略进入路由；跨站登录 POST、账号资料 PATCH、项目成员 DELETE 均返回 403，拒绝响应通过 no-store 检查，并使用 `Sec-Fetch-Site: cross-site`。Product Worker Run `51713682995`（SHA `82f87958b7cf4bfe53d77cf7d11836cee839225a`）完整通过。其他敏感写路由仍受全局 `OriginPolicy::new()` 保护，但还未逐路由穷举。
- [x] WebSocket Origin 握手：V1 不适用；产品主计划 1.3 明确排除 WebSocket/SSE 实时协作，当前正式 Worker 没有 WebSocket 路由。未来若产品范围加入 WebSocket，再补握手来源矩阵；当前 HTTP 写请求 Origin/CSRF 验收仍是必测。
- [x] OriginPolicy 的默认例外边界：无 Origin 且无 Fetch Metadata 的非浏览器 POST 按 Topcoat 默认策略进入路由；本地 Worker HTTP smoke 分别验证匿名 `401 unauthenticated`、普通成员 `403 permission_denied`、系统管理员 `503 password_kdf_unavailable`，说明默认例外不绕过 Session/RBAC/KDF Gate；三种响应均无 Cookie/凭据泄露，D1 不留下账号记录。Product Worker [#51956259000](https://github.com/yitao2/tasks-manager/actions/runs/51956259000) 对 SHA `812115be8c0585cbe9da412069f15f0aa7c0aa8b` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。
- [x] 动态响应 no-store 代表性矩阵：Worker local Wrangler/Chromium smoke 精确检查管理员 SSR 200、认证 Session API 200、404、Bootstrap 未授权、跨站登录拒绝、管理员账号详情，以及新增匿名 Session/管理员目录/任务详情 401、跨站通知写入 403、同源未认证通知写入 401；每项校验单一 `Cache-Control: no-store`、六项安全响应头、无 Cookie/Secret/合成密码回显。Product Worker Run `51727069526`（SHA `1b9b32d`）Step 24 通过。
- [x] Worker 动态响应 no-store 补强：`ui-smoke.sh` 对管理员密码重置和首次改密的 KDF fail-closed 503 响应检查恰好一个 `Cache-Control: no-store`、无 Set-Cookie；Product Worker [#52107025836](https://github.com/yitao2/tasks-manager/actions/runs/52107025836) 完整通过（49 success、1 cache-hit skipped、0 failure）。真实初始凭据成功响应仍受 KDF Gate 阻断，不能伪造成功路径。
- [ ] Cloudflare Assets/CDN 实际边缘响应策略仍需在获批部署环境核对；本地 Wrangler 静态资源 smoke 只证明本地构建输出与安全响应头，不代表 CDN 边缘缓存行为。
- [ ] 页面无 SSR 私有数据泄露；错误响应不包含内部异常、SQL、密码、Token 或 KDF 参数。
- [ ] Session 缺失、D1 unavailable、KDF unavailable、限流、重复提交、快速导航和 JS 加载失败行为。
- [ ] 双用户 + 管理员 BrowserContext：账号创建、登录、改密、重置、禁用、旧 Session 撤销和跨用户隔离。
- [x] 当前 Rust 基线 Product Core Run `51727066674`（SHA `1b9b32d`）13/13 通过；当前 Worker Run `51727069526`（同一 SHA）43/43 执行步骤通过，包含 Rustfmt、Wasm/Clippy、`cargo test --locked --lib`（34/34 native Worker 单测）、Rust/npm audit、Age + Wrangler 本地 D1 备份恢复、Topcoat artifact、SSR/Chromium、认证/组织专项、100 用户 × 4 API 本地并发、fresh D1 migrations 与 ledger。本项仅表示当前本地/CI 验收基线通过，不表示生产 KDF/远程部署/真实员工试用已通过。

## 3. 测试结果记录

| 批次 | 代码 SHA | CI / Run | 覆盖范围 | 结果 | 关闭提交 |
|---|---|---|---|---|---|
| Bootstrap D1 Repository 原子性/并发回归 | `81a19545b20ac53abb255012469fe75e7e3aaccc` | Product Core `51704561156` | 正式 Rust 仓储 SQL、全量正式 migrations、空库/已有用户/重复调用、角色失败回滚、审计失败回滚、并发唯一胜出 | **6/6 项通过**；不覆盖 HTTP Secret/HMAC 和生产 KDF | `81a1954` |
| Core 最新主线回归（含管理员详情权限撤销） | `0549cea2ed1567bdda03436e845e00f41ed65299` | Product Core `51706628922` | Rustfmt、Workspace Tests、Clippy、cargo-audit、任务事务、身份/Session Schema、全部 D1 migration/query 回归、Bootstrap 6 项、管理员详情响应前权限复核 3 项 | **全量通过，149 项 SQL/SQLite 回归** | `0549cea` |
| Product Core 最新主线验收 | `45012816d0362915db6d16bed9f7247e9d89a608` | Product Core `51568058982` | Rustfmt、Workspace Tests、Clippy、cargo-audit、任务事务、身份/Session Schema、组织/RBAC/审计 migrations（含 manager detail scope 8 项测试） | **全量通过，13/13 步骤成功；迁移测试 140 项通过** | `4501281` |
| Product Worker 认证/账号集中验收 | `722715d624440ba2cc92fa30fff8815abec7fc72` | Product Worker `51570030067` | Rustfmt、Wasm/Clippy、Rust/npm audit、Age 加密备份恢复、Topcoat build、SSR/Chromium、账号/权限 D1、fresh D1 migrations/ledger | **全量通过，40/40 主验收步骤成功；Chromium 与 fresh D1 migration ledger 通过** | `722715d` |
| BLK-036 登录应用层错误边界回归 | `45012816d0362915db6d16bed9f7247e9d89a608` | Product Core `51568058982` + Worker `51570030067` | 空白用户名/损坏哈希 dummy verification、Session Conflict/Unavailable 分类；Worker Wasm、Chromium、D1 migrations/ledger | **实现边界和 Worker 运行时验收通过；BLK-036 已关闭**（不解除 KDF Gate） | `4501281` / `722715d` |
| Product Core 账号详情 Scope 回归（前序独立证据） | `a296ebc55c8a20079ee7e78d63aa3b428407b24f` | Product Core `51567606945` | Rustfmt、Workspace Tests、Clippy、cargo-audit、任务事务、身份/Session Schema、组织/RBAC/审计迁移（含 manager detail scope 8 项用例） | **全量通过；D1 migration 测试 140 项通过** | `a296ebc` |
| Worker 成员通知隔离 smoke 失败记录 | `45012816d0362915db6d16bed9f7247e9d89a608` | Worker `51568059003` | Rustfmt/Wasm/Clippy、Rust/npm audit、Age/Wrangler 本地备份恢复、SSR/Chromium smoke | **第 23 步失败**：成员通知页误假设未读数量必须为 0；成员 API 返回 200。此记录保留作为已修复的测试失败历史，不代表当前状态。 | `722715d`（修复并通过） |
| Worker 旧通知 fixture 范围错误 | `f44fc430f4ece25bed6aac1748e19441746ab9da` | Worker `51561245929` | 通知列表与未读数量 API/UI 一致性 | **发现旧断言错误**：管理员通知列表包含多个真实前置任务事件；生产通知数据正确。后续由 `b47561d` 和 `722715d` 修正测试基线。 | `b47561d` / `722715d` |
| 密码改密迁移测试 fixture 修复 | `9f52271c17c1c5d1cab6ffe2fdcc0fd020a64287`（已包含于 Core SHA） | Core `51558550910` | Session ID fixture 冲突修复 | **已由 Core 全量迁移测试验证通过** | `9f52271` |
| AccountCreation / Bootstrap 字段边界与 Worker native adapter tests | `1b9b32d86f382954a75da9477c176d3928049a1a` | Product Core `51727066674` + Product Worker `51727069526` | Application 字段边界与错误映射；D1 AccountRepository / Bootstrap Repository 纯输入守卫；统计 CSV 百分比格式；Rustfmt/Wasm/Clippy/native Worker tests | **Core 13/13；Worker 43/43；`cargo test --locked --lib` 34/34（34 passed, 0 failed）** | `1b9b32d` |

| Product Worker M4 全量本地验收 | `82f87958b7cf4bfe53d77cf7d11836cee839225a` | Product Worker `51713682995` | Rustfmt、Wasm、Clippy、cargo-audit、npm audit、Age + Wrangler 本地 D1 备份/恢复、Topcoat artifact、SSR/Chromium（Origin/no-store/8 KiB、账号详情并发竞态、跨站 DELETE）、组织/账号/Session/Bootstrap D1 专项、100 用户 × 4 只读 API 本地并发测试、全量 migration ledger | **42/42 执行步骤成功（包含 setup/cleanup）；39 项主检查无失败**。容量数据仅为本地合成数据，不代表线上 Workers 资源或 20–100 人生产负载 | `82f8795` |
| npm lockfile 首次归档 | `652352637e0fb81fded9415f4e35b782315b519c` | Persist workflow `51714862517` | 从 Worker 成功 artifact 下载并校验 lockfileVersion/name/root devDependencies，提交 `crates/task-worker/package-lock.json` | **归档任务全步骤成功**；锁文件已提交 | `6523526` |
| 已提交 npm lockfile 可复现安装 | `cdf32481fe5d6a76d813cd4e2c3b4bb7fd61b8bc` | Product Worker `51715010758` | 从 main checkout 锁文件执行 npm 12.1.0 `npm ci`、npm audit、Topcoat build、Chromium、全部 D1/migration smoke | **42/42 执行步骤成功；npm ci、npm audit、全量 Worker 检查均通过** | `cdf3248` |
| lockfile 归档防循环分支 | `e75633ca64f02717f6bb331acf081937d22d1de2` | Persist workflow `51716333639` | 检查成功 Worker artifact；与仓库 lockfile 完全一致时不再 commit/dispatch | **成功；changed=false 分支触发，未产生重复 Worker 派发** | `05e7bf5` |
| Bootstrap HMAC 与登录可信来源 HTTP 回归 | `0e95467538079475f82797757a8efc065c8c2ba0` | Product Worker `51716632704` | 本地临时 HMAC Secret；Bootstrap Header 缺失/短/错/超长/正确；登录伪造 XFF、D1 source/account digest 分桶、KDF fail-closed 与 no-store/无 Cookie | **HTTP 矩阵通过；日志明确输出 `Bootstrap Header HMAC matrix and trusted CF-Connecting-IP/X-Forwarded-For isolation smoke passed.`；Worker 全量 42 步成功、39 项主检查无失败** | `0e95467` |
| Origin 拒绝响应 Cache-Control 重复值复现 | `ce37f02df51cb0b431faa62e86c69e6769276e05` | Worker `51708573784` | Origin/CSRF 浏览器 smoke 第 23 步 | **失败已定位**：403 响应实际为 `private, no-store, no-store`；原因是业务错误响应和外层安全层重复设置。 | `90b8d7c`（修复后待验） |
| 旧方案误用 ResponseHeaders::insert | `91722b98f98b41c63fc024f904ca54b85c472f82` | Worker `51709883348` | 正式 Worker Wasm 编译 | **失败**：Topcoat ResponseHeaders 不提供 insert；已撤销该错误实现，保留为失败历史。 | `90b8d7c` |
| 当前 SecurityHeaders / error_response Cache-Control 收敛 | `90b8d7c81fcbfce8077f7173edd369172c712fcf` | Rustfmt `51710587532`；Core `51710649767`；Worker `51710652443` | 正式错误响应 Cache-Control 唯一来源、Wasm/Chromium 精确值 | Rustfmt handoff **成功**；Core 13/13 **通过**；Worker smoke 在后续 fixture 冲突处失败，前置 no-store 子断言运行未报错；完整矩阵仍待新 run。 | `90b8d7c` |
| Bootstrap 缺失 Secret HTTP 安全边界 | `90b8d7c81fcbfce8077f7173edd369172c712fcf` | Worker `51710652443` SSR/Chromium smoke | 无 Secret/无 Header、401/503、无初始凭据泄露、no-store | **子用例通过**：实测 503、无凭据字段泄露、单一 no-store；该运行后续因独立竞态脚本错误失败。 | `90b8d7c` |

| 管理者账号详情旧请求竞态浏览器回归 | `90b8d7c81fcbfce8077f7173edd369172c712fcf` | Worker `51710652443` 第 23 步 | 延迟旧请求、关闭/重开详情、新响应先到、旧响应晚到不得覆盖 | **失败**：测试脚本引用未声明的 `staleDetailRequest`（ReferenceError）。提交 `44a2c6a` 捕获首个 route.request()；Worker `51712187937` 正在复验。 | `44ec51e` 待验 |
| Origin/no-store/BodyLimit HTTP 子矩阵 | `90b8d7c81fcbfce8077f7173edd369172c712fcf` | Worker `51710652443` 第 23 步前 | 同源/跨站登录/非浏览器请求、no-store、8 KiB over/at limit、普通业务 API 隔离 | **前置子用例通过**；跨站项目成员 DELETE 位于失败点之后，尚待当前 Worker 运行。 | `44ec51e` 待验 |

| 100 用户本地容量 fixture 重复调用 | `44ec51e4c66150401605f56659eb2b25a29a5f1b` | Worker `51712187937` 第 23 步 | `session-load-smoke.mjs` fixture users/team/tasks 插入 | **失败已定位**：`ui-smoke.sh` 在同一 Wrangler local D1 persist 目录调用容量 fixture 两次，第二次重复插入 users 主键；提交 `08d25cb` 删除前置重复调用，保留末尾唯一一次 100 用户 × 4 API 测试。Worker `51713682995` 待复验。 | `82f8795` 待验 |
## 4. 关闭规则

1. 只有相关测试在对应代码 SHA 上成功，才允许将条目标记为通过。
2. 测试运行后又修改了相关实现，原测试证据对新 SHA 失效；必须重新执行受影响测试。
3. KDF 真实资源门禁、远程测试授权和生产部署授权分别记录，不得以本地 CI 替代。
4. 发现失败时先修复并补回归，再继续下一项；未完成项一直留在本文，不得因文档整理或阶段切换删除。


## 2026-12-25 锁文件后续复验与发布边界

- `.github/workflows/persist-worker-lockfile.yml` 已修复：首次成功归档锁文件后显式 dispatch 一次 Worker 检查；若归档文件与仓库版本一致则不重复 dispatch，防止循环。修复提交 `05e7bf5ef09bfd07e316c5bb6f25da754962616e`。
- Product Worker Run `51715010758` 对 marker SHA `cdf32481fe5d6a76d813cd4e2c3b4bb7fd61b8bc` 正在执行，目的是让 `npm ci` 使用已提交的 `package-lock.json`。该 run 完成前，不将锁文件可复现安装门禁标记为通过。
- 完整 Worker Run `51713682995` 只证明本地合成数据、Wrangler local D1、Chromium 与本地 Age/Wrangler 备份恢复；不代表真实密码 KDF、真实员工登录、远程 D1、生产部署、外部备份介质或生产灾备通过。


## 2026-12-25 Bootstrap HMAC 与登录来源 HTTP 验收（已通过）

- 提交 `0e95467538079475f82797757a8efc065c8c2ba0` 新增 `auth-http-security-smoke.mjs` 并接入 `ui-smoke.sh`。
- 每轮 CI 使用 Node CSPRNG 生成两个独立 32-byte 临时 Secret，通过权限 0600 的临时 env 文件注入 Wrangler local Worker；Secret 文件和 env 文件均位于 mktemp state_dir，退出时清理，不进入 Git/Artifact/日志。
- Bootstrap 测试预期：缺失、短、错误、513 字节 Header → 401 `bootstrap_unauthorized`；正确 HMAC → 因 D1 已含合成用户返回 409 `already_initialized`。各路径要求 no-store、无初始凭据、无 Session Cookie、无 Secret 回显。
- 登录来源测试预期：两次请求分别使用不同 `X-Forwarded-For`，真实来源只取 Worker 提供的 `CF-Connecting-IP`；D1 应只出现一个 source 摘要桶且 attempt_count=2，两个 account 摘要桶各为 1；KDF Gate 仍返回 503 且不签发 Cookie。
- Worker Run `51716632704` 后续全量通过；当前 SHA 的复验由 Worker #51931656713 再次覆盖。


## 2026-12-25 Bootstrap HMAC 与登录可信来源 HTTP 验收（通过）

- Product Worker Run `51716632704` 对 SHA `0e95467538079475f82797757a8efc065c8c2ba0` 最终 `success`；42 个执行步骤（含 setup/post/cleanup）全部成功，39 项主检查没有失败。
- Step 23 的真实 Wrangler/Chromium smoke 日志明确输出：`Bootstrap Header HMAC matrix and trusted CF-Connecting-IP/X-Forwarded-For isolation smoke passed.` 随后 Topcoat SSR、浏览器 Session E2E、成员生命周期、代理授权和 100 用户 × 4 只读 API 本地负载也通过。
- Fresh D1 migrations apply 和 migration ledger（步骤 38、39）均成功；Age + Wrangler 本地 D1 备份/恢复与完整 Worker build 通过。
- Bootstrap Header 正反向、登录来源隔离、限流 Secret 缺失/过短 HTTP 配置矩阵均已由后续 Worker 验收覆盖。账号枚举的应用层 dummy KDF/统一 AuthenticationFailed 语义已有 `unknown_account_uses_dummy_verification_and_returns_generic_failure` 与 disabled/mismatched credential 单测；真实密码登录、真实 KDF 执行与凭据交付仍受 BLK-001/013 门禁约束。
- 本轮 Secret 由 CI 本地 CSPRNG 临时生成，权限 0600，仅注入 Wrangler local Worker 临时 env 文件，测试后随 state_dir 清理；未进入仓库、artifact 或远程 Cloudflare。


## 2026-12-25 限流 Secret 缺失/过短 HTTP 测试（已通过 Worker #51931656713）

- 新增 `auth-rate-limit-secret-fail-closed-smoke.mjs`，只向本地 Worker 登录 API 发送合成凭据，预期两个配置场景均返回 503 `authentication_unavailable`、`Cache-Control: no-store`、无 Session Cookie、无用户名/密码回显。
- `ui-smoke.sh` 在完成正常 HMAC/来源矩阵、浏览器和 100 用户本地负载后，停止主 Worker，复用同一隔离 local D1，分别用“缺失 key”与“短 key”env 文件启动新的本地 Wrangler Worker。
- 每个场景请求前后分别读取整个 `auth_login_rate_limits` HMAC 摘要表，比较 dimension、key_digest、window_started_at、attempt_count、updated_at；任何写入/更新摘要桶均失败。
- 所有 env 文件仅在 mktemp state_dir 生成，权限 0600，cleanup 删除。当前 Worker Run 待提交后补记。


## 2026-12-25 限流 Secret 缺失/过短用例首次运行诊断

- 首轮 Worker Run `51718471441` 在 step 23 的 Node 临时 env 文件构造处失败：新加入 `missingEnvPath` / `shortEnvPath`，但 heredoc 命令没有传入这两个参数。错误为 `ERR_INVALID_ARG_TYPE: path argument ... Received undefined`，发生在新 Worker 启动前，未执行两种配置请求。
- 修复提交 `4b3dca6e72a574f760f6ec74f408651e0bf343b5` 补齐 Node 命令行参数并断言所有临时路径非空。Product Worker Run `51719465117` 正在重新执行完整验收。项目项保持未关闭。


## 2026-12-25 动态 API no-store 与安全响应头统一错误矩阵（已通过 Worker #51931656713）

- 在 Bootstrap/登录 HTTP smoke 后增加动态响应验收：匿名 Session 查询、匿名管理员目录、匿名任务详情应返回 401；跨站通知写入应返回 403；同源但未认证的通知写入应返回 401。
- 上述每个动态错误响应均要求精确 Cache-Control: no-store、六项安全响应头、无 Set-Cookie，且不得回显 Bootstrap Secret、登录限流 Secret 或合成密码。
- 本矩阵只访问 127.0.0.1 Wrangler local Worker，使用隔离 D1 和合成输入，不触发远程 Cloudflare 操作。
- 只有最新 Product Worker Run 对相同代码 SHA 全量成功后才关闭；当前状态为待 CI。


## 2026-12-25 动态错误响应矩阵的验收触发校准

- 首次测试提交包含 smoke 新断言，但 Worker push workflow 只监听专用触发标记，单独修改脚本不会生成 Worker run；因此不能把之前运行中的 Run `51719465117` 计作本矩阵证据。
- 已补齐顶层合成密码常量引用，并在同一提交加入 Worker 专用触发标记。后续只以触发标记提交对应的 Worker Run 对准确 HEAD 的结果关闭此项。


## 2026-12-25 身份接口 8 KiB 请求体边界矩阵补回（已通过 Worker #51931656713）

- 复核发现历史 SHA `51710652443` 曾有 8 KiB / 413 验收记录，但当前 main 的 `ui-smoke.sh` 与认证 HTTP smoke 已不包含请求体边界断言；旧 SHA 结果不能代替当前代码证据。
- 已在当前 `auth-http-security-smoke.mjs` 加入三类受限路由：`/api/auth`、`/api/admin/users`、`/api/manager/users`。各自恰好 8192 字节的合法 JSON 必须进入 Handler 并被匿名认证拒绝（401），8193 字节请求必须由 BodyLimit 拒绝（413）。
- 对未配置身份路由 BodyLimit 的 `/api/notifications/read` 发送 8193 字节合法 JSON，预期到达认证层返回 401，而不是错误地返回 413，以验证限制仅作用于指定前缀。
- 所有边界/超限响应均校验 no-store、六项安全响应头、无 Set-Cookie 和无 Secret/密码回显；当前等待本次 SHA 的完整 Worker CI。

## 2026-12-25 当前 Worker HTTP 安全与认证配置矩阵验收通过

- Product Worker Run `51721299824` 对测试 SHA `3507536cb592ea55fa2dee5eceb94f8b17b2abd4` 最终 `success`：42/42 执行步骤全部成功，0 项失败。
- Step 23 的 Wrangler local Worker 日志明确输出：`Bootstrap HMAC, trusted login source, dynamic no-store security and 8 KiB scoped body-limit smoke passed.` 动态 401/403 响应矩阵、六项安全响应头、单一 no-store、无 Cookie/Secret/合成密码回显及 8192/8193 字节 path-scoped BodyLimit 边界均在该测试步骤内执行通过。
- 同一 Step 23 分别输出缺失与过短 `AUTH_RATE_LIMIT_HMAC_KEY` 登录 HTTP fail-closed 通过标记；脚本对请求前后的 `auth_login_rate_limits` 全表 HMAC 摘要快照进行相等性断言，验证配置缺失/错误时不写限流桶。
- Worker 后续步骤全部通过：Topcoat Worker artifact、真实 Wrangler 本地恢复、团队/项目归档恢复和原子回滚、pending 账号成员关系与创建 Batch、Bootstrap 并发/回滚、登录限流并发、凭据查询、账号资料/状态权限、Session 签发审计、账号详情 Scope/权限撤销、全量 fresh D1 migrations 和 migration ledger。
- 该证据只覆盖本地 Wrangler/合成数据和当前 Worker 测试树；不解除生产 KDF Gate，不表示 Workers Free 真实 CPU/内存/并发、生产 D1、异地灾备、正式部署或员工试用已完成。

## 2026-12-25 AccountCreation / Bootstrap 原生仓储测试与完整 Worker 验收通过

- Product Core Run `51727066674` 对 SHA `1b9b32d86f382954a75da9477c176d3928049a1a` 全量通过（13/13）：Rustfmt、Workspace Tests、Clippy、RustSec audit、任务事务、身份/Session Schema、组织/RBAC/审计 migrations。
- Product Worker Run `51727069526` 对同一 SHA 全量通过（43/43 执行步骤，0 失败）。在 Wasm Clippy 后新增 `cargo test --locked --lib`，真实执行 Worker crate 原生测试：34 passed、0 failed。
- 原生测试覆盖 `account_repository::tests` 的规范化用户名、输入边界、scope/凭据/audit metadata 检查；`admin_bootstrap_repository::tests` 的有效输入、normalized username 和字段边界检查；统计 CSV 百分比固定两位小数测试也通过。
- Product Core 同时通过 AccountCreationService 无效输入在凭据签发前拒绝、仓储错误 `InvalidInput -> InvalidIdentifier` 映射及 Bootstrap 无效输入不读取数据库/不签发凭据等应用层回归。
- Worker Step 24 再次通过 Bootstrap HMAC、可信登录来源、动态 401/403 no-store/六项安全响应头、8 KiB BodyLimit、限流 Secret 缺失/过短 fail-closed HTTP 矩阵；后续账号/组织/Session D1 专项、fresh migrations 和 ledger 通过。
- 该结果只证明本地 Worker / 合成数据 / CI 代码验收；真实 Workers Free KDF CPU/内存/并发、生产凭据操作、远程 D1、生产灾备和部署/公网发布仍未完成。


## 2026-12-26 当前 Worker 认证安全矩阵复验通过

- Product Worker Run [#51905962967](https://github.com/yitao2/tasks-manager/actions/runs/51905962967) 对 SHA `3a0f665da27c240a5a4cad2379d6e3697bc435cc` 全量成功（47/47 步骤）。其中 Step 25 的 Topcoat SSR/Chromium smoke 覆盖 Bootstrap HMAC、可信登录来源、动态 401/403 no-store、安全响应头、8 KiB BodyLimit、缺失/过短 `AUTH_RATE_LIMIT_HMAC_KEY` fail-closed HTTP 矩阵、真实浏览器 Session E2E 和 20/50/100 用户本地负载。
- 缺失/过短限流 Secret 均返回 fail-closed 结果；不签发 Session Cookie、不泄露凭据/Secret，也不修改限流摘要桶。该测试证明安全失败行为，不证明真实密码登录可用。
- 组织成员/代理授权生命周期、账号创建 Batch、Bootstrap 并发与回滚、登录限流并发、凭据查询、管理员账号资料审计、密码改密审计、账号状态权限、终态归档 D1 Batch、Session 签发审计和管理员详情权限复验均在后续 D1 专项步骤通过。
- 仍未关闭：Workers Free 真实 KDF CPU/内存/并发与算法审批、真实密码验证及凭据签发、首次/强制改密完整浏览器旅程、管理员重置和账号创建真实凭据交付。WorkerKdfGate 继续 fail closed；不得把安全矩阵通过写成真实登录可用。

## 2026-12-26 Product Worker #51931656713 认证 HTTP 与账号安全回归复验

- Product Worker Run [#51931656713](https://github.com/yitao2/tasks-manager/actions/runs/51931656713) 对产品/测试 SHA `f79a5cf3b3c24b6449ed99843090a4d72e59e368` 全量成功（46/47 success、0 failure、1 skipped 为 cargo-audit 安装工具缓存命中；依赖审计本身执行成功）。
- Step 23 日志明确输出：`Bootstrap HMAC, trusted login source, archive endpoint authentication, route-wide dynamic no-store security and 8 KiB scoped body-limit smoke passed.` 当前 Worker 复验覆盖 Bootstrap HMAC、可信登录来源、账号归档端点认证、动态响应 no-store/安全头与身份路由 8 KiB BodyLimit。
- Step 23 后续日志确认：`Playwright authenticated logout UI, Cookie clearing and immediate Session revocation passed.` 验证浏览器登出清 Cookie 与 Session 即时撤销。
- Step 38/后续 HTTP 独立配置矩阵确认：缺失及过短 `AUTH_RATE_LIMIT_HMAC_KEY` 均 fail closed，不输出凭据或 Cookie；完整 smoke 日志确认 Topcoat SSR、账号创建/重置/改密 KDF fail-closed、D1 analytics meta、浏览器 Session E2E、成员生命周期、Scope 代理生命周期及 20/50/100 用户本地 5-read/1-write 负载通过。
- 以上均为本地 Wrangler、隔离 D1、合成凭据/Session。它们证明拒绝路径和身份边界，不解除 Workers Free 真实 KDF CPU/内存/并发测量及算法审批；真实密码验证、真实初始凭据交付和员工登录仍保持 fail closed。

## 2026-12-26 当前 SHA 认证安全门禁状态校准

- Product Worker #51931656713 对产品/测试 SHA `f79a5cf3b3c24b6449ed99843090a4d72e59e368` 全量 success（46/47 success、0 failure、1 cache-hit skipped）。
- 当前 SHA 的 Chromium/HTTP smoke 已复验 Bootstrap HMAC、可信登录来源、账号归档端点认证、动态 no-store/安全头、8 KiB 身份路由 BodyLimit、缺失/过短 `AUTH_RATE_LIMIT_HMAC_KEY` fail-closed、登出清 Cookie 与 Session 即时撤销。
- 应用层未知账号 dummy KDF 和通用认证失败语义已有单测；Worker 登录 HTTP 当前因 `WorkerKdfGate` fail closed 返回 503 是预期安全状态，不应把它误判为真实密码登录成功或失败。
- 仍未关闭：Workers Free 真实 KDF CPU/内存/并发测量、算法审批、真实凭据验证/签发、首次/强制改密真实浏览器旅程和员工账号凭据交付。以上属于发布门禁，不能用本地模拟 Session 或合成密码绕过。

## 2026-12-26 管理员账号创建 KDF fail-closed 浏览器交互回归（已通过 Worker #51932910376）

- 新增 `admin-account-kdf-gate-browser-smoke.mjs`，使用本地合成管理员 Session 打开 `/admin/users`，通过真实 Chromium 表单提交创建普通成员账号。
- 预期 POST `/api/admin/users` 返回 503 `password_kdf_unavailable`；页面展示清晰的 KDF 门禁提示，恢复提交按钮，不展示一次性凭据，不产生未处理 JavaScript 异常。
- `ui-smoke.sh` 随后查询隔离 D1，断言该测试用户名的 users 行数仍为 0，防止凭据不可用时写入半成品账号。
- Product Worker #51932910376 日志明确输出 `Playwright admin account creation KDF fail-closed UX, no credential disclosure and form recovery passed.`；随后隔离 D1 检查和完整 Worker 流程通过。该用例只验证安全门禁关闭时的 UI/事务失败行为，不执行真实 KDF、不创建账号、不解除生产认证门禁。

## 2026-12-26 KDF 门禁提示渲染等待断言稳定化（待 Worker #51933737120）

- 首轮浏览器回归 #51932910376 已通过；复核发现提示元素可见性本身不能保证异步错误文案已完成渲染。
- 已将断言改为等待 DOM 文案实际包含 KDF fail-closed 提示后再读取，避免依赖响应与 UI 更新之间的调度顺序。
- 该改动不改变产品逻辑，只增强测试确定性；Worker #51933737120 需对当前 SHA 重新完整验收后关闭。


## 2026-12-26 Session 签发凭据快照竞态回归

- 新增 SQL 回归：先读取 active/pending 用户凭据快照，再模拟密码校验期间用户被禁用，或 `auth_version` 因凭据变更递增；随后使用旧版本签发 Session 必须插入 0 行，`session.created` 审计也必须插入 0 行。
- Product Core Run [#51947534636](https://github.com/yitao2/tasks-manager/actions/runs/51947534636) 对 SHA `42197b6e4d14b7d57bed76a3c4f924dadfdf7587` success，完整 Core 检查通过。
- 关闭范围仅为 D1 签发 SQL 的当前状态/版本二次校验。真实 Worker HTTP 交错、Cookie 行为和真实 KDF 登录仍未验收。


## 2026-12-26 Worker 统计导出一致性回归

- Product Worker #51947711299 完整成功，个人/团队/项目 CSV summary 与对应 JSON summary 逐字段一致性检查通过。
- CSV 百分比断言已改为两位小数容差，避免浮点格式边界导致误报；最新 Worker #51948408552 正在复验。

- Product Worker #51948408552 最终通过 CSV 百分比两位小数容差回归；统计 CSV/JSON 汇总一致性项关闭。


## 2026-12-26 登录限流清理/预留原子性补强

- 新增两个 SQLite 事务模型测试：清理旧 HMAC 桶后来源额度 INSERT 失败，必须整体回滚；清理语句本身失败时，不得继续预留来源额度。
- Product Core #51949383244 对 SHA `f984f30ff9b50f82126addb89453909cc3433586` 完整 success，两个新增测试均通过。
- Worker D1 Batch 真实运行时故障注入仍待补齐；这两个测试只证明数据库事务原子性模型，不冒充 Cloudflare D1 Batch 故障注入。


## 2026-12-26 Worker D1 Batch 故障注入验收关闭

- 在本地隔离 D1 注入两种失败：过期桶 DELETE trigger abort；source quota INSERT trigger abort。
- 登录 HTTP 两个场景都返回 503 `authentication_unavailable`，无 Cookie、无用户名/密码回显；完整 `auth_login_rate_limits` 快照在请求前后保持一致，证明 cleanup/reservation 没有部分提交。
- Product Worker #51950036349 对 SHA `cb584a5cf577190ceee388db6c5df65b52970b14` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。该项仅是本地 Wrangler D1 故障注入，不代表远程/生产 D1。

## 2026-12-26 PBKDF2 哈希解析与管理员初始化页面匿名验收

- Product Core [#51952004876](https://github.com/yitao2/tasks-manager/actions/runs/51952004876) 对 SHA `a657c236bea7af84aa8537d2ad84fa86803adae5` success；Rustfmt、workspace tests、Clippy 与 Core 容量/事务检查通过。
- Product Worker [#51952667299](https://github.com/yitao2/tasks-manager/actions/runs/51952667299) 对 SHA `78331c920ec7ad73bb5f5195e68815a2a2c51d48` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。
- Worker 原生测试中新增的 3 项 PBKDF2 固定格式解析/十六进制 codec 测试通过；Wasm build、Wasm Clippy、Worker 原生单测和完整 SSR/Chromium/D1/migration smoke 均通过。
- `/setup` 已加入匿名动态页面 HTTP smoke，验证安全响应头、`no-store`、无 Session Cookie 和无 Secret 回显；Bootstrap API 缺失/错误/过长令牌拒绝测试同轮通过。
- 不得将上述结果解释为真实 KDF 已批准、首个管理员凭据已可签发或真实登录已可用。Web Crypto 正确性、真实 Workers Free CPU/内存/并发、初始化成功路径和真实员工登录仍保持未验收。


## 2026-12-26 管理员账号创建角色/团队必填状态验收通过

- Playwright 覆盖管理员创建 `member` 时团队可留空；`team_leader`、`team_supervisor`、`team_manager` 均要求团队；模拟成功创建后的 form reset + team change 后，角色恢复 `member` 且团队不再 required。
- Product Worker #51954507518 对 SHA `b761d0f908d160fbe342e0d697d42968cd93d3c7` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。
- 只验收前端表单状态；未调用成功账号创建 API，真实初始凭据签发仍受 KDF Gate 阻断。


## 2026-12-26 OriginPolicy 默认例外认证/授权边界通过

- 使用本地合成管理员与普通成员 Session，向 `POST /api/admin/users` 发送完全不带 Origin 和 Fetch Metadata 的请求。
- 匿名、普通成员、系统管理员分别得到 401、403、503 `password_kdf_unavailable`；证明无来源头例外只允许请求进入应用路由，不能绕过身份认证、RBAC 或 KDF Gate。
- 所有响应均 `no-store`、无 Set-Cookie/凭据回显；请求前后 D1 均不存在测试账号。
- Product Worker #51956259000 对 SHA `812115be8c0585cbe9da412069f15f0aa7c0aa8b` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。首次测试失败仅因测试夹具错误地拒绝了带 `=` 填充的 base64url Session Token，修正为现有 token 编码格式后重跑通过；产品代码未因该夹具错误修改。


## 2026-12-26 晚间认证安全回归

- Product Worker #51957023660 对 SHA `7578a07722ac0e936510fdc2e0df2d0e93337cef` 完整成功（46/47 success、0 failure、1 cargo-audit cache-hit skipped），Rust 单测 39/39 通过。
- PBKDF2 候选实现新增并通过 3 项本地 Rust 单测：小写 hex 编解码、拒绝大写/非法/长度错误输入、严格限制算法/版本/迭代参数/salt/derived-key 长度及额外字段。此为纯解析测试，不是 Web Crypto KDF 正确性、资源测量或算法批准。
- Worker HTTP smoke 新增登录限流 D1 Batch cleanup 与 source reservation 两种故障注入，均 fail closed 503、无 Cookie/凭据回显、D1 限流桶快照不变。
- 当前尚未关闭：Session 签发失败后真实 Cookie 清理的 Worker Runtime 旅程；KDF Gate 仍阻断真实密码登录，相关测试需保持真实边界，不可用合成 Session 替代。


## 2026-12-26 Workers Web Crypto 本地 Runtime 参考向量（进行中）

- `poc/auth-benchmark/src/runtime.rs` 的 `/bench/pbkdf2-webcrypto` 现在将 Workers 原生 Web Crypto 输出与 Node Web Crypto 独立参考向量逐字节比较；不匹配返回 500，不再只验证输出长度。
- `.github/workflows/auth-benchmark.yml` 增加 `wrangler dev --local` HTTP smoke，运行固定合成密码/salt，断言 32-byte 输出且参考向量匹配。此流程不执行远程 KDF、Cloudflare CPU/内存测量或生产认证。
- Rustfmt handoff [#51969025173](https://github.com/yitao2/tasks-manager/actions/runs/51969025173) 成功，Rust 变更已格式化并提交 SHA `f25d47c09f438da62d144bd6c04fa2279c5c4fa1`。
- Product Core #51969076044 已 success；Product Worker #51969079038 仍运行；Auth Benchmark #51969081825 已通过格式/原生测试和 Wasm Clippy，当前在安装 `worker-build`。本地 Wrangler Runtime smoke 尚待执行，故此项保持进行中。


## 2026-12-27 Session Cookie 失败清理验收边界复核

- Product Worker #51978743802 已通过 `identity_repository::tests::failed_d1_session_persistence_clears_the_new_cookie`：使用 Topcoat `CxTestBuilder`、真实 `SessionConfig` / `CookieTokenStore` 与生产 `clear_failed_session_cookie()`，确认 Session token state 清空、CookieJar 无 `__Host-session`，最终 `Set-Cookie` 不含未持久化原始 Token。
- 当前正式登录路由 `POST /api/auth/login` 固定构造 `LoginService` 并注入 `WorkerKdfGate`；该 Gate 在真实 Workers Free CPU/内存/并发测量与算法审批前对密码验证 fail closed。因此正常生产路由无法到达 `start_and_persist_session()` 的 D1 Batch 失败分支。
- 不新增生产登录路由参数、环境变量或测试专用认证旁路来关闭 KDF Gate，也不使用伪造成功验证的身份声称完成真实登录旅程。已改为使用显式非默认 Cargo feature `poc-session-tests` 编译隔离测试路由，直接调用生产 helper；正式登录路由与 KDF Gate 不变。默认 Worker 预期对测试路由返回 404，隔离 Worker 使用 local D1 trigger 注入 Session INSERT/audit INSERT 失败。此方案的代码与 smoke 已提交，等待完整 Product Worker CI 验收；CI 未通过前不得关闭。
- Product Worker #51987697197 对 SHA `7901c13627dcdd2aaa8eb983879b5b1d8630065f` 完整 success，组织资源生命周期 Chromium 旅程通过；该轮没有新增或关闭 Session HTTP Cookie 清理验收项。



## 2026-12-27 Session HTTP 故障注入方案审查

- 生产登录路由 `POST /api/auth/login` 固定注入 `WorkerKdfGate`，其 `verify_password` 总是返回 `Unavailable`；不得通过登录 API 测试密码、环境变量或可部署 feature 绕过 Gate。
- 生产 Session helper `start_and_persist_session()` 在 Topcoat Cookie 已创建后，遇到时间转换失败或 SessionIssueService/D1 Batch 失败时调用 `clear_failed_session_cookie()`。现有适配器测试覆盖 CookieJar、SessionState 与 Set-Cookie，但不覆盖 Worker Runtime HTTP。
- 后续可在隔离测试构建中直接调用生产 helper，利用 local D1 trigger 让 Session INSERT/audit Batch 失败，断言 HTTP 错误、无活动 Session、无原始 Token Set-Cookie；测试入口必须编译期隔离并证明默认生产 artifact 不含该路由。该方案尚未实现，相关检查仍为 `[ ]`，不得提前关闭。

## 2026-12-27 隔离 Worker Session HTTP Cookie 清理故障注入实现（待 CI）

- 新增 `poc-session-tests` 非默认 Cargo feature 和 feature-gated `POST /__test/session-issue`，测试路由直接调用生产 `start_and_persist_session()`，不调用正式登录路由、不绕过 `WorkerKdfGate`。
- 默认 Worker 的 SSR smoke 断言该路由返回 404；独立隔离 Worker smoke 通过专用 build wrapper 启用 feature，并由 local D1 trigger 分别注入 Session INSERT 与 `session.created` audit INSERT 失败。
- 两种失败均应断言 HTTP 503、无 Session 数据/创建审计残留、Set-Cookie 不含未持久化 Token。完整 Worker CI 尚待执行；CI 未通过前本项仍为待验收。


## 2026-12-27 Session HTTP Cookie 清理隔离故障注入验收通过（Product Worker #52032040106）

- Product Worker [#52032040106](https://github.com/yitao2/tasks-manager/actions/runs/52032040106) 对精确 SHA `5b4c83cab8a0ddfea613f933e0685b9f02c40437` 完整 success；Job `check` 所有执行步骤成功，0 failure。
- Rustfmt、正式 Worker Wasm build、`poc-session-tests` feature Wasm build、正式 Worker Wasm Clippy、Worker 原生 adapter tests、Rust/npm 依赖审计、Topcoat Worker artifact、SSR/Chromium、Age/Wrangler local D1 备份恢复、Team/Project 归档恢复与 D1 原子回滚、账号/权限/统计 D1 专项、fresh migrations 和 migration ledger 均通过。
- Step 28 `Test isolated Worker HTTP Session Cookie cleanup after D1 Batch failures` 成功；默认 Worker SSR smoke 中测试路由 404 断言通过。隔离 Worker 使用 local D1 trigger 分别制造 Session INSERT 与 `session.created` audit INSERT 失败，两种场景均通过 HTTP 503、无 Session 行、无 Session 创建审计残留、Set-Cookie 不含未持久化 Token 的断言。
- 该项关闭范围为生产 `start_and_persist_session()` helper 在隔离 Worker Runtime HTTP 中的 D1 Batch 失败 Cookie 清理路径。测试没有调用正式登录路由，没有修改或绕过 `WorkerKdfGate`，不证明真实密码登录可用，也不解除 Workers Free KDF CPU/内存/并发测量与算法审批。
- 当前 `main` HEAD 为上述 SHA；该轮没有执行远程 D1、Remote Dev、生产迁移、部署、公网开放或真实员工操作。


## 2026-12-27 Product Worker 全量复验通过（#52042966945）

- Product Worker [#52042966945](https://github.com/yitao2/tasks-manager/actions/runs/52042966945) 对精确 SHA `27e6748fd49e9c4322017fbd1e89c3bf3a780b39` 完整 success：49 项成功、0 失败、1 项跳过（`Install cargo-audit` 命中缓存；Rust 依赖审计步骤实际执行并成功）。
- 通过项包括：核心 Markdown 静态检查、Rustfmt、正式与隔离 Feature Wasm 构建、Clippy、Worker 原生测试、Rust/npm 依赖审计、真实 Age + Wrangler local D1 备份恢复、Topcoat Worker artifact、SSR/Chromium、Session HTTP Cookie 失败清理故障注入、Team/Project 生命周期、账号/权限/统计 D1 专项、fresh migrations 与 migration ledger。
- 本轮处理的是自动化测试夹具问题，不是放宽产品权限：本人进展页断言改为按合成作者记录隔离；任务生命周期夹具先建立 Team 成员关系再授予 Team Scope 角色；员工自主创建任务的浏览器身份补齐对应 Team 的 `team_member` Scope 角色。服务端原有成员关系与 RBAC 检查保持不变。
- 上述测试修复均在 `main`，本轮没有修改生产业务运行时代码。自动化结果仍来自本地 Wrangler、隔离 D1、合成 Session 和 Chromium，不代表人工 UAT 或生产环境验收。
- 未执行 Remote Dev、远程/生产 D1、生产备份恢复、Worker 部署、公网开放、真实账号数据操作或真实员工 UAT；KDF、真实认证、远程容量和生产灾备门禁继续保持关闭。


## 2026-12-27 当前 main 全量 Worker 复验（#52050555864）

- Product Worker [#52048580624](https://github.com/yitao2/tasks-manager/actions/runs/52048580624) 对精确 SHA `75b10336daa5f6b5c13adcac7c8f93b8e80f8c12` 完整 success：49 项成功、0 失败、1 项 `Install cargo-audit` 因缓存命中跳过，Rust 依赖审计实际成功。文档静态检查、Rustfmt、正式/隔离 Feature Wasm build、Clippy、原生 Worker tests、Rust/npm audit、Age/Wrangler local D1 备份恢复、Topcoat artifact、SSR/Chromium、Session HTTP 故障注入、Team/Project 生命周期、账号/权限/统计 D1 专项和 fresh migrations/ledger 全部通过。
- Session 签发失败清理、账号状态/权限事务、管理员详情权限撤销、Team/Project Scope 与归档隔离、统计 SQL 均随本轮完整复验通过。
- 本轮未执行真实登录、真实凭据签发、远程 KDF、远程 D1 或生产账号操作。


## 2026-12-27 KDF fail-closed 响应缓存边界验收通过

- Product Worker [#52107025836](https://github.com/yitao2/tasks-manager/actions/runs/52107025836) 对 SHA `82f23509763e1593bf381420036d4677f1c329c7` 完整成功：49 项成功、1 项缓存命中的安装步骤跳过、0 失败。
- 管理员密码重置与首次改密 KDF fail-closed 503 响应现通过 Worker HTTP smoke 校验：响应头中恰好一个 `Cache-Control: no-store`，不签发 Cookie；原密码 hash、auth_version、Session 和审计状态不变。
- 动态页面/API 的 no-store 代表性矩阵、Bootstrap、账号创建、跨站写入与安全响应头检查同轮通过。
- 真实 KDF 成功路径/初始凭据响应仍因 KDF Gate 关闭而不可测试；Cloudflare Assets/CDN 实际边缘路径仍需获批部署后核对，不以 local Wrangler 结果替代。


## 2026-12-27 账号生命周期端到端覆盖缺口复核

- 已复核 test-organization-resource-lifecycle.py：它覆盖的是 Team/Project 资源归档与恢复，能够断言成员终止、Scope 角色/代理撤销、撤销事件，以及资源恢复/成员重新加入不复活旧授权；它不是账号用户归档测试。
- 已复核 account_archive_repository.rs：账号归档的原子 D1 Batch 包含 10 条语句，涵盖归档状态/审计、Session 撤销、Task collaborator 清理、Team/Project membership 终止、双向 Team/Project 代理撤销事件和记录、Scope role 撤销。当前账号归档 Chromium smoke 对 archived 状态、旧 Session 401 和审计有断言，但未在该旅程后直接读取并断言目标用户全部 Team/Project membership、Scope roles、delegations 的最终快照。
- 已复核账号 disable/enable smoke：状态、auth_version、Session 撤销、旧 Session 不恢复、审计和 D1 Batch 回滚均有断言；但测试目标没有配置 Team/Project membership、Scope role 或 delegation，因此没有证明禁用期间有效权限为空、重新启用后原未过期授权恢复。
- **新增待补测试项（本地隔离可执行，不受生产 KDF 门禁阻断）：**
  1. Disable/enable：为目标账号配置 Team/Project memberships、直接角色、双向 delegation 和有效 Session；禁用时断言有效权限不可用，启用后断言旧 Session 仍失效、未过期且未撤销授权按设计恢复。
  2. Account archive：对具备双向 Team/Project delegation、角色和成员关系的目标账号执行正式管理员归档；归档后 D1 快照断言 membership inactive、Scope roles revoked、delegations revoked、每条相关 delegation 有 delegation.revoked 事件、Session 失效且任务历史保留。
  3. Account archive rollback：分别注入 delegation event、membership cleanup、role revoke 阶段失败，断言账号状态/auth_version、Session、成员、角色、代理和审计全部回滚。
- 以上属于自动化覆盖缺口，不代表当前 SQL 撤销实现缺失。补测前不得把账号归档 SQL 源码审查写成端到端全量验收通过；也不得把 Team/Project 资源归档测试误引用为用户账号归档测试。


## 2026-12-27 账号归档事务失败注入补测（等待 CI 结果）

- 在 `crates/identity-domain/tests/test_account_archive_queries.py` 新增 3 个独立 SQLite migration 回归：
  - delegation.revoked 事件插入失败；
  - Team membership cleanup 失败；
  - Team/Project Scope role revoke 失败。
- 三项测试均在独立原子事务中注入失败，并统一断言账号状态/auth_version、Session、Team/Project membership、Scope roles、双向 delegations、代理撤销事件、Task collaborator、归档审计和任务历史全部回滚到事务前状态。
- 这是 D1 SQL/migration 语义层的事务回滚回归，不等同于真实 Worker HTTP Batch 故障注入；本次提交的 CI 未通过前，状态保持“待验收”。
- disable/enable 授权实际失效与重新启用恢复、账号归档 Chromium 后 D1 全量快照仍是独立待补项，不因本组测试关闭。


## 2026-12-27 账号生命周期 Worker smoke 授权夹具与快照（等待 CI）

- `ui-smoke.sh` 新增两套隔离 Team/Project fixture，分别覆盖账号禁用/启用与终态归档；每套均为目标账号与同 Scope 代理人建立成员关系、Team Manager/Project Leader 直接角色和双向 Team/Project delegation。
- 禁用期间检查有效 Scope 角色/有效代理授权归零，原成员和代理记录保留；启用后检查原授权恢复、旧 Session 仍不可用。
- 归档后检查成员关系终止、Scope 角色撤销、4 条双向 Team/Project delegation 撤销及 4 条 `delegation.revoked` 事件，同时检查任务和任务事件仍存在。
- 这些是 Worker local D1/HTTP/Chromium smoke 的新增断言，等待 Product Worker 精确 SHA 通过；不得提前关闭对应待测项。


## 2026-12-27 代理冲突与普通 D1 故障 HTTP 对照验收（等待 CI）

- 新增 Worker HTTP 对照：D1 overlap marker 必须 409；普通 D1 Batch 中代理事件写入失败必须 503，且 Batch 回滚后不存在代理记录。
- 该对照直接验证锁定的 worker 0.8.7 D1 cause 载荷及错误分类，不以 SQLite trigger 错误文本单测代替运行时证据。
- 测试仅使用 Wrangler local、合成 Session 和临时 D1 trigger；不访问远程 D1，不绕过真实 KDF。


## 2026-12-27 Worker #775 失败项登记

- #775 在账号禁用后的 D1 快照断言失败，原因是新增测试把通知 smoke 的额外 Team membership 纳入计数，并且有效角色统计未过滤用户 active 状态。
- 已将 membership/role 计数限制在账号生命周期专用 Team/Project Scope，并将 active user 条件纳入角色有效性判断；禁用/启用预期分别为有效角色 0/2、有效代理 0/4、专用成员关系 2、未撤销代理记录 4。
- #775 不得标记通过；修正后的后续 Worker Run 通过后，才能关闭此项。


## 2026-12-27 Worker #777 运行时证据与归档前快照修正

- 已从 #777 的 local Worker HTTP 日志确认：重叠代理创建 409、普通 D1 Batch 失败 503；两种错误分类正确。
- 禁用/启用授权状态快照通过。Chromium 归档前快照因 expected 对象未跟随扩展查询增加字段而失败；实际状态值正确，已补齐 expected 字段，待后续 Worker CI 复验。


## 2026-12-27 归档前后快照查询对齐

- 归档前快照已验证目标账号含 2 条成员关系、2 个 Scope 角色、4 条双向代理和 1 条任务历史。
- 归档后查询现同步包含相同授权关系计数及撤销事件、任务历史字段；待下一轮 Worker CI 验证归档后断言。


## 2026-12-27 自动化缺口关闭：账号生命周期与代理冲突分类（Product Worker #52128217461）

- Product Worker [#52128217461](https://github.com/yitao2/tasks-manager/actions/runs/52128217461) 对 main SHA `173fa9217e76abbe24dcdad5023b0872ff80f691` 完整 success；账号生命周期与代理错误分类回归在该双轨复算提交中再次通过。
- disable/enable smoke 现在配置专用 Team/Project membership、Team Manager/Project Leader 直接角色和双向代理授权；禁用时有效角色/代理为 0，启用后恢复，旧 Session 不恢复。
- 账号归档 Chromium smoke 现在验证归档后 memberships inactive、Scope roles revoked、双向 delegations revoked、撤销事件完整，并保留任务/任务事件历史。
- 账号归档 migration 测试新增代理事件插入、membership cleanup、Scope role revoke 三类失败注入，断言整个归档 Batch 回滚。
- Worker HTTP 验证重叠代理返回 409 `delegation_conflict`，普通 D1 Batch 事件写入失败仍为 503 `delegation_unavailable`，且无半成品 delegation。
- 对应自动化待测项已关闭；M5 隔离人工操作仍待执行，真实认证/生产数据/生产部署不在本次验收范围。


## 2026-12-27 代理授权审计触发器与有效状态列表验收（Product Worker #52134545226）

- migration 0029 在授权 INSERT 和首次 revoke UPDATE 时自动追加 append-only 事件；审计事件写入失败会回滚原始授权变更，成员退出流程已先写入的撤销事件不会重复。
- 仓储使用单条 `INSERT/UPDATE ... RETURNING id` 判断是否实际写入；代理列表 `is_active` 同步检查时间、撤销、双方账号、双方 Scope membership、Scope 状态和委派人直接权限。
- Product Core #52134545218 与 Product Worker #52134545226 对 SHA `ab692c1131aa38d990eb7018755a459465b8bff4` 均通过。以上为自动化证据，不代表 M5 人工 UAT 或生产验收。

## 2026-12-28 生产 PBKDF2 候选 Worker Runtime 验收（本地/隔离子项已关闭）

- [x] 非默认 feature poc-kdf-tests 的 Worker Wasm build 实际通过。
- [x] local Wrangler Worker Runtime HTTP smoke 实际通过：随机 salt、版本化 hash 格式、正确/错误密码、未知账号 dummy KDF、损坏哈希拒绝、一次性初始凭据 round-trip。
- [x] 默认生产 Worker 对 /__test/kdf-candidate 返回 404，证明隔离测试路由没有进入默认构建。
- Product Worker [#52211357713](https://github.com/yitao2/tasks-manager/actions/runs/52211357713) 对精确 SHA b4d82c3cb2b967d6f30bff07b0491a2d676d7cf3 完整 success；步骤 Check isolated KDF candidate HTTP test feature build、Test production PBKDF2 candidate through isolated Worker Web Crypto runtime 和正式 Worker Smoke test Topcoat SSR routes and assets with local Wrangler 均 success。后者在默认配置中验证 /__test/kdf-candidate 为 404。
- 本节只关闭候选适配器的本地 Worker/Wasm 正确性子项，不表示真实 Workers Free CPU/内存/并发、生产 KDF 审批或 BLK-004 真实凭据认证通过。
- Remote KDF Run [#52214020335](https://github.com/yitao2/tasks-manager/actions/runs/52214020335) 后续在远程 Job 的 cargo fmt 步骤失败（缺少 rustfmt），Remote Dev 尚未启动。修复提交 143549856d273cb7c097f2dcee984f20d3fd6773 已增加该组件；[Run #52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 正在重新执行本地前置检查，远程资源结果仍待本轮实际运行。
## 2026-12-29 B 部分源码审查

- 审查代码基线：`8edfcc8d12e65ba58fb720c417549e6e7cab593e`；审查范围包括 LoginService、PasswordChangeService、PasswordResetService、D1LoginRepository、D1 Session issuer/repository、D1PasswordChangeRepository、D1PasswordResetRepository、WorkerKdfGate、WorkerPbkdf2Candidate 与相关 SQL。
- 已核对可信来源 IP、HMAC 双维度限流、未知账号 dummy KDF、Session 签发失败 Cookie 清理、auth_version 并发守卫、改密/重置 D1 Batch、审计与旧 Session 撤销、PBKDF2 固定参数/随机 Salt/严格编码/constant-time 比较和 Runtime 错误映射。
- 静态审查未发现需立即修复的认证授权或事务缺陷；此结论不关闭生产 KDF/真实认证待测项。
- 待补项仍为 Remote Dev 真实资源测量与算法审批，以及批准后的真实 Worker Runtime 成功路径 E2E；WorkerKdfGate 保持 fail closed。


## 2026-12-29 Remote KDF #127 失败诊断修复状态

- Run #127 [52388455644](https://github.com/yitao2/tasks-manager/actions/runs/52388455644) 使用 SHA `58b29fbef2a9f439c78800573c70789e368efa21`。本地构建、测试和 Analytics 预检通过，但 Wrangler Remote Dev 在本地代理就绪前退出；没有 KDF 请求、CPU/内存/并发或 Analytics 有效样本，不能用于算法选型。
- 旧脚本只检查 `setsid` launcher PID，未可靠记录 session leader PID 与退出码；失败路径也没有安全保留诊断日志。因此目前不能把失败归因于 Cloudflare Token 权限或 Wrangler 兼容性。
- 新实现让 session leader 写出 PID，使用 `setsid --wait` 获取退出状态；失败时清理整个进程组并记录每个算法的 status。原始 Wrangler 日志只留在 Runner 临时目录，URL、Bearer 凭据、Token 和 Account ID 脱敏后才输出/上传。
- 回归 harness 固定验证 1,082 请求矩阵，并注入 HTTP 503、Wrangler 提前退出（退出码 37）、就绪超时、脱敏和进程清理；本地 CI 需实际通过后才能关闭脚本修复项。远程失败不改变 `WorkerKdfGate` fail closed 状态。
- 本批次不触发 Remote Dev，不部署、不迁移 D1、不开放公网入口。新 SHA 的本地 CI 通过后，仍需用户重新手动启动一次 Remote KDF workflow；Run #127 授权不延伸至新 SHA。


## 2026-12-29 远程进程树收尾补强

- 进程清理按 session/PGID 终止整个进程组，即使最初的 Wrangler leader 已退出也不会跳过仍存活的后代进程。
- 本地 stub harness 在 Wrangler 模拟启动失败时额外派生后台子进程，断言退出码保留、敏感日志脱敏且遗留子进程被回收；该回归由 Auth Benchmark POC CI 自动执行。


## 2026-12-30 Auth Benchmark #253 本地门禁关闭

- [x] 60k PBKDF2 POC 本地固定向量、严格 Wrangler 配置、Worker name、Analytics schema、Remote Dev 失败 Harness、Rust/Wasm 构建及本地 Web Crypto smoke：Auth Benchmark #253 [Run 52734215953](https://github.com/yitao2/tasks-manager/actions/runs/52734215953)，SHA `b1a68c3b082685c94d7dee72af859bbc4dbd9442`，20 个实际步骤全部 success。
- [ ] Cloudflare Remote Dev 实际请求和 CPU/内存 Analytics：本轮新单次授权已绑定当前 main marker push；必须有 541/541 请求、0 errors、sampleInterval=1、CPU P95/max 与 memory P999 真实样本，否则继续 fail closed。
- [ ] 独立生产 KDF 安全评审：60k 低于 OWASP 600k 基线；即使本次资源指标通过，也不能自动批准生产密码存储。


## 2026-12-30 KDF 远程资源验收状态更正

- Remote KDF #133/#137 均为 60k PBKDF2 cold + warm 541/541 HTTP 200、0 请求失败；两轮均未取得 Analytics invocation rows，因此 CPU P95/max、memory P999、sampleInterval 均未测量，资源门禁失败关闭。
- 根因不再记为 Preview Observability 未开启。Cloudflare 文档说明 Remote Dev 临时开发会话与 Worker Preview deployment 的身份/观测模型不同；Preview Metrics 需要 `wrangler preview` 创建的 Preview deployment。
- 新 Preview Harness 尚未创建真实 Preview。需本地覆盖 fail-closed auth、随机 Bearer secret、541 请求、精确 Preview slug Analytics、异常清理和删除验证；真实运行必须另行授权。
- KDF 生产成功路径、正常登录/Session、首次凭据、改密/重置成功仍未验收；WorkerKdfGate 继续 fail closed。60k 仍不是 OWASP 600k 基线的替代。


## 2026-12-30 Preview KDF 本地 Harness 追踪项

- [ ] Auth Benchmark #281 完成：配置白名单、Preview 生命周期 mock、541 请求、secret/auth gate、Analytics 查询与精确 slug 校验；需以实际步骤结果关闭。
- [ ] 本地 Worker Runtime 验证 Preview auth guard：缺少 secret 503、无/错误 Bearer 401、正确 Bearer 200、非目标路由 404。
- [ ] 新手动工作流 YAML/上下文检查通过；`confirm_preview_test` 默认 false，push 不触发远程 Preview。
- [ ] 真实 Worker Preview 创建与资源测量：必须等本地门禁全绿、用户对准确 SHA 重新单次授权；本轮尚未创建任何 Preview。
- [ ] 资源验收仍要求唯一 Preview slug、541+ requests、0 errors、sampleInterval=1、CPU P95/max、memory P999 全部有真实数据；缺一项即 fail closed。
- [ ] 60k 与 OWASP 600k 安全基线差异需独立安全评审，不能由资源测试替代。
