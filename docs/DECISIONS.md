# TeamWork 技术决策记录

## DEC-0001：Phase 0 采用 Adapter 已验证的锁定版本组合

- 日期：2026-12-17
- 状态：暂定，等待 TeamWork POC 构建
- 决策：先按 `topcoat-cloudflare 0.2.0` 上游兼容矩阵使用 Topcoat 0.9.0、worker 0.8.7、Rust 1.98.1、Wrangler 4.142.0。
- 原因：Adapter 0.2.0 的 Cargo workspace 和安装指南均锁定 Topcoat 0.9.0；不能把 Topcoat 最新 0.12.1 视为兼容版本。
- 影响：先验证兼容组合，不进行独立依赖升级。后续升级必须重新执行构建和端到端 POC。

## DEC-0002：用 GitHub Actions Runner 作为联网构建环境

- 日期：2026-12-17
- 状态：已采用
- 决策：当前 ChatGPT 云端容器缺少 Rust 工具链且无外网 DNS，Phase 0 构建验证通过 GitHub Actions Runner 执行。
- 原因：Runner 可安装 Rust/Wasm target 并从 crates.io/npm/GitHub 获取依赖；构建过程与日志保存在仓库。
- 边界：Actions 只执行构建和本地模拟，不创建 Cloudflare 资源、不部署 Worker，也不访问真实业务数据。

## DEC-0003：上游 D1 示例只作为集成参考

- 日期：2026-12-17
- 状态：已采用
- 决策：不直接把上游 D1 示例的实验性 ORM/driver 引入 TeamWork。
- 原因：上游示例依赖未正式发布的 Toasty D1 driver Git revision，且没有认证；TeamWork 应独立验证 Worker D1 Binding、SQL 参数绑定、Batch 和并发控制。

## DEC-0004：先验证最小 Topcoat Worker，再接入 D1

- 日期：2026-12-17
- 状态：执行中
- 决策：TeamWork 自身 POC 分两步验证：先验证 Wasm 构建、SSR 和 POST 服务端路由，再通过官方 `workers-rs` D1 Binding 验证 SQL 和 Batch。
- 原因：将 Adapter / 页面运行问题与数据库 Binding 问题隔离，避免直接复制上游完整示例或引入未发布的 Toasty D1 driver。
- 影响：POC 暂不引入前端框架、ORM、认证和正式业务模型；每一层通过本地 CI 后再增加下一层。

## DEC-0005：以 Cloudflare 免费计划资源额度作为 Phase 0 验收基线

- 日期：2026-12-17
- 状态：已采用
- 决策：Phase 0 以 Workers Free 与 D1 Free 的官方额度作为初期运行预算；远程实测前不认定免费部署可满足生产使用。
- 原因：Workers Free 每次请求 CPU 上限为 10 ms；D1 Free 有每日行读取/写入额度、单库容量和每次 Worker 调用查询数限制。SSR、会话验证和任务列表查询可能消耗 CPU 与 D1 额度。
- 验收要求：典型核心请求 CPU 目标不超过 8 ms，任何核心请求不得超过 10 ms；D1 查询需分页、索引化并控制 N+1；记录每日读写量估算。
- 影响：如果真实 Worker CPU 持续超过免费额度，必须优化请求路径或重新评估部署成本，不得仅凭本地构建通过判定免费方案可用。

## DEC-0006：使用 Topcoat Session Token + D1 持久化会话记录

- 日期：2026-12-17
- 状态：待 TeamWork POC 本地验证
- 决策：优先采用 Topcoat 0.9.0 的 Session 生命周期 API 与默认 Cookie Token Store；D1 只保存 SHA-256 TokenHash、用户 ID、过期时间和必要的撤销状态，不保存原始 Token。
- 原因：Topcoat Session 已实现 32 字节密码学安全随机 Token、TokenHash、Cookie 传输、start/stop/refresh/rotate 生命周期；应用仍需负责会话记录持久化、用户关联、过期检查和撤销。比自行实现随机令牌、Cookie 编码和轮换更小且更容易审计。
- 安全边界：默认 Cookie 使用 `__Host-` 前缀、Secure、HttpOnly、SameSite=Lax、Path=/；生产环境必须 HTTPS。状态变更使用 POST，依赖框架 OriginPolicy 防护。每次请求都必须在 D1 校验 TokenHash 对应记录和过期时间。
- 验证：本地 D1 测试登录/创建会话、Cookie 传递、当前用户解析、退出撤销、旧 Cookie 再次访问失败；后续再补充会话轮换、过期和多设备会话。
- 限制：当前只选定技术路径，不代表已实现公司账号认证。真正登录必须增加账号凭据校验、密码哈希、用户管理和初始管理员建立流程；不得使用“知道 URL 即可登录”的生产认证方式。

## DEC-0007：Phase 0 不启用 R2

- 日期：2026-12-17
- 状态：已采用
- 决策：Phase 0 和第一版核心任务管理不依赖 R2；附件功能延后。
- 原因：R2 虽有每月免费额度，但官方启用流程需要添加订阅并完成 checkout，账户可能需要已验证邮箱、账单资料和付款方式；这不符合当前“零预算优先、尽量不增加账户开通条件”的验证目标。
- 影响：先验证 Workers + D1 核心业务；备份恢复先验证 Wrangler SQL export/import 流程。未来确需附件或自动异地备份时，再由用户授权启用 R2。

## DEC-0008：在 D1 边界使用 Worker 官方 SendWrapper

- 日期：2026-12-17
- 状态：已采用，Rust/Wasm 编译通过
- 决策：D1 Binding 使用 `worker::send::SendWrapper` 包装；`run/all/first/batch` 等包含 JS Future 的异步操作使用 `worker::send::IntoSendFuture::into_send()`。
- 原因：Worker D1 API 内部使用 `wasm_bindgen_futures::JsFuture`，该 Future 不是 `Send`；Topcoat 路由处理器要求 Future 满足 `Send`。上游 Toasty D1 Driver 使用同一模式处理 D1 Binding 和异步执行。
- 约束：禁止在 TeamWork 业务代码中自行编写 `unsafe impl Send`；D1 访问必须集中在基础设施层，通过 Worker SDK 官方包装处理单线程约束。
- 验证：由 TeamWork POC 专用 CI 编译并执行本地 D1 CRUD/Batch smoke test。

## DEC-0009：Session 只在 D1 持久化 TokenHash

- 日期：2026-12-17
- 状态：已采用，POC #19 本地行为测试通过
- 决策：浏览器通过 Topcoat 默认安全 Cookie 携带原始 Session Token；D1 只存储 SHA-256 TokenHash、user_id、expires_at_ms 和 created_at_ms。
- 原因：原始 Token 属于 Bearer Credential，不应写入数据库或日志；TokenHash 可用于服务端查找会话，但不能直接作为有效 Token 提交。
- 验证要求：检查 Cookie 的 Host 前缀、Secure、HttpOnly、SameSite=Lax、Path=/；验证用户隔离、Token 轮换、退出撤销和过期拒绝。
- 范围限制：当前 /test/session/start 使用模拟 user_id，不执行真实密码认证；不能视为完整登录实现。

## DEC-0010（已被 DEC-0018 取代）：远程 Phase 0 必须验证既有 D1，私有部署 Worker，再启用 Access

- 日期：2026-12-17
- 状态：已废弃；本项目不采用 Cloudflare Access，参见 DEC-0018
- 决策：Phase 0 D1 由用户在 Cloudflare Dashboard 创建，UUID 已写入 `env.phase0.d1_databases[0].database_id`。TeamWork 部署脚本必须校验 UUID、执行 `wrangler d1 info` 和远程 migrations；禁止自动创建 D1。首次 Worker 部署使用 `workers_dev=false`、`preview_urls=false`，不生成公开 URL。
- 后续顺序：用户明确批准 Worker 创建后，先验证 D1 和 migrations，再部署私有 Worker；随后在 Dashboard 启用 Worker-level Access 并限制测试邮箱；确认 Access 生效后才允许开启 workers.dev。
- 安全门禁：`TEAMWORK_REMOTE_DEPLOY_APPROVED=YES` 才允许远程部署；当 `workers_dev` 或 `preview_urls` 开启时，还必须设置 `TEAMWORK_ACCESS_PROTECTION_CONFIRMED=YES`。CI 已验证缺少部署批准标记时脚本返回 64，且在调用 Wrangler 前退出。
- 原因：POC 仍包含模拟用户 ID、未认证 CRUD 和 Batch 路由。不能将这些路由直接公开；D1 也不能在未明确授权时由部署流程隐式创建。
- 生产边界：Phase 0 Access 门禁不等于正式应用认证。正式系统上线前必须移除 POC 测试路由，接入真实身份认证和本地 UserId 映射，并对所有数据读写执行服务端授权。
- 验收：D1 存在且 ID 匹配；首次 Worker 部署没有公开 URL；Access 生效后才出现 workers.dev；未授权请求在 Worker 执行前被拒绝；正式生产构建不存在可匿名调用的 POC 测试入口。

## DEC-0011：Session Token 轮换必须使用条件原子更新

- 日期：2026-12-17
- 状态：已实现并通过 TeamWork POC #24 并发回归
- 发现：原实现使用 D1 Batch 先删除旧 TokenHash，再无条件插入新 TokenHash。两个并发请求若都在删除前通过旧会话校验，第二个 DELETE 即使影响 0 行，后续 INSERT 仍可能成功，造成同一个旧 Token 派生多个有效新会话。
- 决策：已改为单条条件 UPDATE，在同一 SQL 语句中将旧 TokenHash 原子替换为新 TokenHash，并同时约束旧 TokenHash、user_id、expires_at_ms > now；检查 changes == 1。零行更新视为会话已失效或已被其他请求轮换。更新失败时清除本次响应中刚生成的新 Cookie，并尝试撤销旧 Token。
- 原因：D1 单条 SQL 是原子执行边界；条件更新可将“验证旧会话”和“消费旧 Token”合并为数据库条件，避免 TOCTOU 窗口。
- 验收：TeamWork POC #24 使用同一个旧 Cookie 发起 20 个并发轮换请求，必须恰好一个成功；旧 Token 和竞争失败 Token 不得建立有效会话；成功的新 Token 可用。

## DEC-0012：从 Cargo 锁文件中移除已撤回的依赖版本

- 日期：2026-12-17
- 状态：已定位来源；TeamWork POC 锁文件本身不含这些版本
- 发现：POC #21 日志中的 yanked 警告发生在 Adapter 安装 `worker-build 0.8.7` 时，来自 `worker-build` 工具包自己的 Cargo.lock，不是 `poc/topcoat-worker/Cargo.lock`。TeamWork POC 锁文件当前使用 `serde/serde_core/serde_derive 1.0.230`、`pin-project-lite 0.2.19`、`yoke-derive 0.8.4`。
- 风险判断：`pin-project-lite` 旧版本撤回涉及 Pin/Drop 宏检查缺陷；`serde 1.0.229` 与 `yoke-derive 0.8.3` 也已撤回。警告来自仅在构建阶段运行的上游 `worker-build` 安装依赖，不进入 TeamWork Worker 运行时依赖图；但仍需记录和处理工具链供应链风险。
- 决策：不为消除上游工具安装警告而擅自修改 TeamWork 业务依赖。后续评估升级 `worker-build` 或维护 Adapter fork 时，更新工具链锁文件并重新验证。TeamWork POC 锁文件保持当前非 yanked 版本。
- 目标版本：serde 系列 1.0.230、pin-project-lite 0.2.19、yoke-derive 0.8.4（以 crates.io 当前兼容版本及实际解析结果为准）。
- 验收：锁文件不再包含上述已撤回版本；完整 CI 通过；cargo audit 不报告未处理的安全漏洞。

## DEC-0013：Topcoat Cloudflare Adapter 的维护风险必须单独评估

- 日期：2026-12-17
- 状态：风险已识别；Phase 0 继续验证，生产选型待决策
- 发现：
  - Topcoat 官方仓库将项目标记为 early-stage / experimental；截至当前已发布 v0.12.1。
  - 当前 Cloudflare Adapter 仓库仍为 0.2.0，仓库最后一次 push 为 2026-09-28；固定兼容矩阵只测试 Topcoat 0.9.0。
  - Topcoat 0.12.0 有基础 API 重构，当前 Adapter 未声明兼容新版本。
  - Adapter 文档明确不支持 persistent connected rendering、原生 Topcoat WebSocket server 和内建 Tokio SSE keepalive；D1/KV/R2 仅标记 local-tested。
- 方案：
  1. **短期继续固定 0.2.0 + Topcoat 0.9.0，并 fork Adapter 到 TeamWork 组织/账号下维护。** 最少改动，当前 POC 结果可复用；代价是需要自行跟进 Topcoat 和 Workers SDK 变更。
  2. **升级 Adapter 以适配 Topcoat 0.12.1。** 保留 Topcoat 方向，但需要维护 Adapter fork、修复 breaking changes，并重跑完整浏览器/Worker 测试；当前不应直接升级依赖。
  3. **放弃 Adapter，改用官方 workers-rs + Rust SSR 模板/HTMX。** 运行时边界更直接，减少第三方适配层风险；代价是失去 Topcoat 的 Rust reactive UI 体验，需要自己维护少量前端交互。
- 当前行动：不因该风险中断 Phase 0；完成本地并发、备份恢复和真实浏览器验证后，再决定是否 fork 或替换。远程部署前必须完成此项选型，不把当前 POC PASS 等同于 Adapter 具备长期维护保障。

- 2026-12-17 上游复核补充：
  - Adapter GitHub 仓库最后 push 仍为 2026-09-28；仓库当前 2 stars、0 forks、0 open issues，仓库未归档。这些只是维护活跃度弱信号。
  - Topcoat 最新 v0.12.1 发布于 2026-11-10，且 2026-12-08 仍有上游提交；Topcoat 本体仍在活跃开发。v0.12.0 已重构基础 API，Adapter 仍固定 0.9.0。
  - workers-rs v0.9.0 发布于 2026-11-11；Adapter workspace 仍固定 worker 0.8.7，npm peerDependencies 也精确固定 Wrangler 4.142.0。升级任一依赖都需要连同 Adapter 构建器和 Worker 类型边界一起验证，不能只改 TeamWork Cargo.toml 或 package.json。
  - Run #29 已证明固定旧组合在当前本地 POC 中可用，但不能消除上游维护停滞和版本兼容风险。
  - 建议下一步做独立兼容性分支：Adapter fork + Topcoat 0.12.1 + worker 0.9.0，先验证编译、SSR、D1、Session 和浏览器测试；未通过前保留当前锁定组合，不升级生产依赖。

## DEC-0010：Session Token 轮换使用单条条件 UPDATE

- 日期：2026-12-17
- 状态：已采用，POC #24 的 20 路并发竞争测试通过
- 决策：Token 轮换不使用“DELETE 旧 Token + INSERT 新 Token”的两条 Batch 语句；改用单条条件 UPDATE，同时匹配旧 TokenHash、user_id 和未过期条件，并要求受影响行数严格等于 1。
- 原因：两个并发请求可能同时读到同一旧 Token；仅靠事务 Batch 的 DELETE + INSERT，第二个请求可能在删除 0 行后仍成功插入另一新 Token，导致同一旧 Token 被消费多次。
- 验证要求：20 个请求并发提交同一旧 Token，必须恰好一个成功；其余请求失败并清除各自新 Cookie；旧 Token 随后必须失效。

## DEC-0014（已被 DEC-0018 取代）：内部访问控制必须按 50 人免费席位边界选型

- 日期：2026-12-17
- 状态：已废弃；本项目不采用 Cloudflare Access，参见 DEC-0018
- 发现：Cloudflare Zero Trust / Access Free 计划最多 50 个用户；Pay-as-you-go 标价为 $7/用户/月（按年付费），没有用户数上限。TeamWork 目标规模为 20–100 人，因此不能假设 Access 对全部目标用户永久免费。官方页面的文案对超过 50 人后的计费口径仍需在实际开通前核实，不能直接据此估算总账单。
- 方案：
  1. **Cloudflare Access Free**：适合不超过 50 名实际使用者；由边缘 Access 处理身份认证，应用验证 Access JWT。实施成本低，但超过 50 人就不满足零预算。
  2. **接入公司已有 OIDC 身份提供商**：如果公司已有 Microsoft Entra ID、Google Workspace 等身份服务，可由应用实现 OIDC 登录，避免新增 Cloudflare Access 席位费用；需验证现有租户是否允许应用注册及回调。
  3. **应用内账号认证**：Rust + D1 保存账号和密码哈希，Topcoat Session 管理会话；不产生按用户计费的身份服务费用，但必须自行实现密码重置、账号邀请、权限管理、审计和防暴力破解，并测量密码哈希在 Workers 10 ms CPU 限额下的表现。
  4. **Cloudflare Access 付费计划**：可覆盖 51–100 人，但不符合当前零预算优先原则，除非用户明确接受费用。
- 当前建议：先确认公司是否已有可复用 OIDC。若有，优先复用；若没有且实际用户不超过 50，再评估 Access Free，但必须先通过 Rust/WebCrypto 或 Adapter JS 层的 Access JWT 验证 POC；若用户超过 50 且无现成 OIDC，再比较 Access 付费与应用内认证的总成本。不得在未选定身份方案前远程部署。
- 参考：<https://www.cloudflare.com/plans/zero-trust-services/>

- 官方定价复核（2026-12-17）：Cloudflare 页面将 Free 描述为最多 50 用户，Pay-as-you-go 显示 $7/用户/月、按年付费。详见 <https://www.cloudflare.com/plans/zero-trust-services/>。本项目按最保守口径把 50 人作为免费上限；超过后先确认实际计费人数和账单，不预设“只对第 51 人之后收费”。

- Workers 原生 Access 能力复核（2026-12-17）：
  - Cloudflare 已支持直接对单个 Worker 启用 Access，覆盖该 Worker 的生产 URL、预览 URL、workers.dev hostname 和其他关联域名；因此不必先购买自定义域名才能验证 Access。
  - Worker-level Access 可在 Worker 执行前拒绝未授权请求，并保护 workers.dev、预览 URL 和静态资源。Phase 0 只把它作为远程门禁，不依赖应用读取 Access 身份。
  - Topcoat Adapter 启用了 Static Assets；Cloudflare 明确说明 Static Assets 内部 Router Worker 不会把 ctx.access 传递到用户 Worker。因此生产阶段若需把 Access 身份映射到本地 user_id，必须验证 Cf-Access-Jwt-Assertion 的 RS256 签名、issuer、audience、exp/nbf 和 JWKS key rotation，不能只信任未签名 email 请求头。
  - Worker 级 Access 不支持 WebSocket；TeamWork 第一版不依赖 WebSocket，因此不是当前阻断项。
  - workers.dev 官方建议用于个人/爱好项目，不建议作为业务关键生产站点；它可以用于零成本技术验证，但生产上线前需评估自定义域名与业务连续性要求。
  - 官方文档：https://developers.cloudflare.com/workers/configuration/cloudflare-access/；https://developers.cloudflare.com/workers/configuration/routing/workers-dev/。
  - Topcoat Adapter 的 Wrangler 配置启用了 Static Assets（`assets` binding）。Cloudflare 文档明确说明：启用 Static Assets 时，内部 Router Worker 不会把 `ctx.access` 传递到用户 Worker；TeamWork 当前启用了 assets binding，因此不能使用 `ctx.access` 读取身份。
  - Access 路线必须验证 `Cf-Access-Jwt-Assertion`：RS256 签名、issuer、应用 audience、exp/nbf，并按 `kid` 从 JWKS 取公钥；Cloudflare Access 默认约每 6 周轮换签名密钥。禁止只信任未签名的 email 请求头。应验证 Web Crypto 实现或适配器 JS 层验证方案，再从已验证 JWT claims 读取用户身份。
  - 官方资料：https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/authorization-cookie/validating-json/；https://developers.cloudflare.com/workers/configuration/cloudflare-access/。

## DEC-0015：在不破坏 Adapter 精确 Wrangler peer 约束的前提下修复 npm 高危传递依赖

- 日期：2026-12-17
- 状态：npm audit 已通过；全量 POC #27 回归通过
- 发现：POC #26 的 npm audit 报告 6 项 High，依赖链来自 Wrangler 4.142.0 → Miniflare → sharp / undici / ws。Adapter 0.2.0 的 peerDependencies 将 Wrangler 精确锁定为 4.142.0，因此直接升级 Wrangler 会违反 Adapter 声明的兼容约束。
- 上游修复版本：
  - sharp：0.35.5（修复 librsvg CVE-2026-96889）。
  - undici：7.30.4（包含 2026-12-04 的多项安全修复）。
  - ws：8.23.0（修复自动 Pong 缓冲导致的内存耗尽）。
- 决策：已在 TeamWork POC 的 npm `overrides` 中对这三个传递依赖固定到修复版本，保留 Wrangler 4.142.0 与 Adapter 0.2.0 的精确 peer 约束。POC #27 的 `npm audit --audit-level=high`、Wasm 构建、Clippy、D1 Migration、SQL 特殊字符、XSS、CSRF、Session 并发轮换和 Playwright 浏览器测试均已通过；D1 schema/data restore 比较仍在执行。
- 失败退路：
  1. 若 overrides 造成兼容问题，升级/维护 Adapter fork，将 peerDependencies 更新到经过验证的 Wrangler 版本。
  2. 若 Adapter 与新版 Wrangler 无法稳定兼容，重新评估 workers-rs + Rust SSR/HTMX 替代路线。
- 说明：这些漏洞位于本地构建/模拟器工具链，不等同于 TeamWork Worker 运行时依赖漏洞；但开发工具会处理本地请求和资产，不能直接忽略。未经审计通过，不将此工具链用于生产部署。

## DEC-0016：接受 POC 阶段 workers-rs 引入的 chrono 未维护警告，持续跟踪

- 日期：2026-12-17
- 状态：POC 阶段接受；生产选型前复核
- 发现：TeamWork POC #28 的 cargo-audit 扫描 210 个 crate，没有报告漏洞；有 1 条允许的维护状态警告：`RUSTSEC-2026-0543`，`chrono 0.4.46` 被标记为 unmaintained，且 advisory 当前没有 fixed upgrade。
- 依赖路径：`worker 0.8.7 -> chrono 0.4.46`。该依赖由固定版本的 Cloudflare workers-rs SDK 引入，不是 TeamWork 业务代码直接依赖。
- 决策：保留 cargo-audit 检查，不将该警告伪装为漏洞，也不在没有可用修复版本时盲目 patch。POC 阶段允许该 warning，但必须在生产选型时重新检查 workers-rs/Adapter 是否已有替代实现。
- 风险边界：这是维护状态风险，不是已知可利用漏洞；仍然意味着上游时间 API 的长期维护保障不足。
- 参考：<https://rustsec.org/advisories/RUSTSEC-2026-0543>

- 2026-12-17 上游复核：
  - RustSec RUSTSEC-2026-0543 是 INFO / unmaintained 提醒，不是已知可利用漏洞；Chrono 所有版本均受影响，没有 patched version，建议替换为 jiff 或 time。
  - workers-rs 已有 PR #1149（2026-11-17 创建）计划移除 Chrono/Chrono-TZ，并以 opt-in Jiff 1.0 支持替代；截至本次复核仍为 open，尚未合并。
  - TeamWork 当前 worker 0.8.7 和候选 0.9.0 仍依赖 Chrono。当前不自行 fork workers-rs 改时间 API，避免在 POC 阶段扩大维护面；保留审计 warning，并在 Adapter/worker 升级评估时重新检查 PR #1149 是否已合并及对应正式 Release。
  - 上游 PR：https://github.com/cloudflare/workers-rs/pull/1149；RustSec：https://rustsec.org/advisories/RUSTSEC-2026-0543.html。

## DEC-0017：D1 64 位整数主键必须绕开 D1Type::Integer 的 i32 限制

- 日期：2026-12-17
- 状态：实现已修正；Run #32 验证中
- 发现：SQLite 的 INTEGER PRIMARY KEY 是有符号 64 位整数；workers-rs 0.8.7 和 0.9.0 的 D1Type::Integer 都只接受 i32。当前 POC 查询结果用 i64，但更新/删除表单仍用 i32，造成读写 ID 类型范围不一致。
- 决策：业务 ID 与 user_id 在 Rust 层统一使用 i64；向 D1 绑定 ID 时使用十进制字符串参数，让 SQLite INTEGER 列的数值亲和性完成转换，禁止 `as i32` 截断。版本号等明确限制为 i32 的字段仍可使用 D1Type::Integer。
- 验证：下一轮本地 Wrangler D1 测试插入 ID=2147483648（超过 i32::MAX），经 Rust Worker 更新和删除；验证索引查找和 changes 元数据正确。
- 上游源码：<https://github.com/cloudflare/workers-rs/blob/v0.8.7/worker/src/d1/mod.rs>、<https://github.com/cloudflare/workers-rs/blob/v0.9.0/worker/src/d1/mod.rs>。


## DEC-0018：第一版采用应用内账号认证，不使用 Cloudflare Access

- 日期：2026-12-17
- 状态：已采用
- 决策：第一版使用 TeamWork 自身用户名/密码认证和 D1 Session；不依赖 Cloudflare Access / Zero Trust，不开放公开注册。
- 账号创建：系统管理员可创建全公司账号并为顶层账号留空直属上级；有效团队内按 `经理 → 直属主管 → 直属组长 → 直属普通成员` 逐级创建下一层直属下级，服务端固定 `manager_id` 为创建者，不接受调用方指定其他上级。项目负责人不能仅凭项目角色创建登录账号。
- 初始凭据：管理员/授权上级创建账号时生成一次性初始凭据；首次登录强制修改；第一版忘记密码由管理员/授权人员重置，不做邮件自助找回。
- 安全边界：Session Token 高熵随机生成，D1 只保存 TokenHash；Cookie 使用 HttpOnly、Secure、SameSite=Lax；禁用用户和密码重置必须使旧 Session 失效；CSRF、Origin、限流、审计和资源 scope 为发布门禁。
- 原因：目标用户 20–100 人，Access Free 50 用户限制不满足全部规模，Access 对外使用流程也增加员工使用成本；第一版优先无新增席位费用的应用内认证。
- 风险：应用内认证增加密码存储、防暴力破解、会话安全和账号生命周期维护责任。必须先完成 Workers KDF 实测与独立安全测试；如果 Free 资源无法满足安全参数，评估公司已有 OIDC、外部身份服务或运行环境调整，不降低密码安全参数。
- 远程发布：认证安全验收完成前维持 Worker 无公网入口；每次远程部署仍需针对指定 commit 单独授权。


## DEC-0019：关键业务写入必须与审计记录原子提交

- 日期：2026-12-18
- 状态：已采用，SQLite 事务测试和正式 Worker Wasm CI 通过
- 决策：账号、Session、任务等关键业务变更必须在同一 D1 Batch 中写入对应 audit_logs；任何审计写入失败都必须回滚对应业务变更。任务领域的 task_events 继续承载任务历史，audit_logs 负责跨模块安全与管理审计，两者不互相替代。
- 审计结构：audit_logs 保存 actor_id、action、target_type、target_id、summary、metadata_json 和 created_at；action 与 target_type 使用白名单约束，metadata_json 必须是有效 JSON。
- 安全边界：metadata_json 只允许写入明确 allowlist 的业务元数据；禁止密码、初始凭据、原始 Session Token、TokenHash、Cookie、密码哈希和密钥进入审计记录或日志。
- 已实现：任务创建的 task.created 事件、audit_logs 和主管分配通知在同一 Batch 写入；Session 撤销与 session.revoked 审计在同一 Batch 写入。SQLite 测试验证事件/审计失败时任务或 Session 撤销整体回滚。
- 账号创建基础已实现：`AccountCreationService` 负责服务端角色层级授权与直属上级固定；`D1AccountCreationRepository` 在同一 D1 Batch 写入 pending 用户、employee 基础角色、初始团队成员关系、团队 scoped 角色和 `account.created` 审计，并在 SQL 层再次校验操作者状态、SystemAdmin 特权、团队/成员状态、直属 manager 与父级角色/授权。新增 Python SQLite 回归直接提取并执行该仓储的真实 prepared SQL，覆盖系统管理员创建无上级顶层经理、经理→主管→组长→成员逐级创建、禁止越级/改写 manager_id，以及审计失败整体回滚。当前仍缺真实 KDF 生产凭据发行器与 Worker HTTP 创建账号 API 接入；这些继续受 BLK-001/013 与 BLK-004 门禁约束，SQLite 回归不能代替真实 Wrangler/Workers E2E。


## DEC-0020：采用统一 RBAC 关联表作为唯一授权事实来源

- 日期：2026-12-18
- 状态：已采用；本地/CI migration 与约束测试已实现，远程 D1 尚未执行。
- 用户决策：采用方案 A。
- 决策内容：
  - `roles` 定义角色，`permissions` 定义操作权限，`role_permissions` 定义角色权限映射，`user_roles` 定义用户在资源 Scope 下的角色授予。
  - `user_roles.scope_type/scope_id` 支持 global/team/project；global scope 的 scope_id 必须为空，team/project scope 必须绑定有效资源。
  - `team_members` 与 `project_members` 只记录成员关系和状态，不保存 role 字段；`users` 不保存 global_role。
  - 团队/项目角色授予必须同时满足对应资源存在且用户为有效成员；权限定义的 scope 必须与角色 scope 一致。
  - 角色授予采用可撤销记录；撤销后允许重新授予，但不覆盖历史。
  - 系统管理员角色不由 migration 自动授予任何用户，必须经受保护的初始化/高权限流程。
- 初始系统角色：system_admin、employee、team_leader、team_member、project_leader、project_member。角色权限采用 migration seed；第一版不提供自定义角色 UI。
- 验证：`crates/task-worker/migrations/0002_organization_rbac.sql` 与 `test_organization_rbac_migration.py` 覆盖唯一事实来源、Scope 一致性、有效成员前置条件、唯一活动授予、撤销后重授、成员关系独立及多团队成员。
- 安全边界：远程 D1 migration 仍需单次明确授权；本决策不授权部署、公网开放或远程数据库变更。


## DEC-0021：团队与项目归档采用方案 A（永久终止旧 Scope 授权）

- 日期：2026-12-23
- 状态：用户已决策；按方案 A 实施中。
- 用户决策：选择方案 A。
- 决策内容：
  - 项目归档时，将项目标记 archived，并终止该项目所有 active project_members；通过既有成员生命周期触发器永久撤销该 Project Scope 下的 user_roles 以及涉及这些成员的 permission_delegations，追加 delegation.revoked 事件和成员移除审计。
  - 团队归档时，级联将全部 active 子项目标记 archived，再终止团队 active team_members；复用现有 team_members 级联触发器终止所有子项目成员，并永久撤销 Team/Project Scope 角色与代理。
  - 所有资源状态、成员状态、角色/代理撤销、delegation events 和审计必须在单一 D1 Batch 中原子提交；任一操作失败整体回滚。
  - 恢复只恢复资源本身，不恢复旧成员、角色、代理。Project 需单独恢复；Team restore 不自动恢复子项目。
  - Team restore 需 system_admin 指定新的 active 初始 team_manager，并在同一 Batch 新建该经理的 team_members 和 team_manager user_role；该操作是新授权，不能复活历史授权。
  - team_key、project_key 和 project.team_id 创建后不可修改；更新名称/说明使用 expected_version 乐观锁。
- 原因：与现有“成员移除后永久撤销 Scope 授权，重新加入不恢复旧授权”保持一致，避免归档较长时间后恢复资源时旧权限意外复活。
- 安全边界：本决策不授权远程 D1 migration、生产数据操作、Cloudflare 部署或公网开放；这些仍须按 BLK-005 单独授权。

## DEC-0022：账号归档采用终态关系撤销方案 A

- 日期：2026-12-25
- 状态：已采用；账号归档功能按该规则实现和验收。
- 用户决策：BLK-035 选择方案 A。
- 决策：账号必须先处于 disabled；归档在单一 D1 原子批次中置为 archived、递增 auth_version、撤销全部活跃 Session、终止全部 active team_members/project_members，并撤销该账号作为委派人或被委派人的所有 active Team/Project Scope delegation；追加 delegation events 和 account.archived 审计；任一写入失败整体回滚。
- 历史：保留任务、task_events、audit_logs 和原 manager_id，不物理删除或改写任务历史。
- 前置：归档前必须为仍 active 的直属下级重新指定有效直属上级；事务内再次验证不存在 active direct reports。归档后至少保留一名 active system_admin。
- 归档不可逆，不提供普通恢复 API，不复活旧成员关系、角色或代理授权。
- 验收：状态前置、Session 撤销、成员与双向代理撤销、直属下级重分配、最后管理员保护、全事务回滚和历史记录保留。
- 安全边界：本决策不授权远程 D1 migration、生产数据操作、部署或公网开放。

## DEC-0023：V1 Session 固定 30 天绝对期限，不做原地轮换

- 日期：2026-12-25
- 状态：已采用；需验证正式 Worker 行为符合此策略。
- 用户决策：BLK-037 选择方案 B。
- 决策：Session 自创建时起固定 30 天绝对有效期；不滑动续期、不设置独立空闲超时。V1 不提供同一 Session 的原地 Token/Cookie rotation 或静默 refresh；到期后重新登录并签发新 Session。
- 登出、禁用、密码变更、管理员重置和账号归档必须使相关旧 Session 失效；auth_version 不匹配或 expires_at_ms <= now 时拒绝。
- 不引入 last_seen_at 的请求级更新，不增加多标签页轮换竞争状态机。
- 验收：创建时过期时间为 now + 30 天；到期前有效、到期边界及之后拒绝；普通请求不得延长；重新登录签发新 Session；撤销/改密/禁用/归档后旧 Session 立即失效。
- 安全边界：不代表真实密码登录已可用；生产 KDF 门禁保持独立。

## DEC-0024：统计统一使用 Asia/Shanghai 业务时区与固定窗口口径

- 日期：2026-12-25
- 状态：已采用；时间敏感统计按此口径实现。
- 用户决策：BLK-016 按推荐方案冻结。
- 决策：业务时区采用 IANA Asia/Shanghai；事件时间戳以 UTC instants 持久化；本地日期边界为上海当地 00:00；自然周从星期一开始。
- 默认趋势窗口为最近 30 天，提供最近 7/30/90 天快捷选择，最大查询跨度 365 天。
- 查询区间使用左闭右开 [start, end)；UI 结束日期按下一自然日上海 00:00 的排他边界转换为 UTC instant。
- 日/周/月趋势分桶按上海本地日历边界计算，再转换为 UTC；禁止依赖运行时机器时区。
- 验收：覆盖 UTC/上海日期跨日、当地零点、周一切换、月末/年末、闰日、365 天范围、相邻窗口无重复事件及一致分桶。
- 影响：逾期、按时完成、周期趋势、阻塞时长不再等待口径决策，但实现与测试仍是开放任务。

## DEC-0025：认证使用带随机盐的 MD5 摘要

- 日期：2026-12-31
- 状态：系统所有者已明确决定，按此实施。
- 决策：登录、账号初始凭据、密码修改和管理员重置统一使用 MD5，哈希编码包含格式版本和每条凭据独立的 16-byte CSPRNG salt；验证时采用固定长度比较。算法替换时通过版本字段迁移。
- 风险接受：MD5 运算很快，弱密码可被离线高吞吐猜测，不能视为现代密码存储基线。系统所有者明确接受该风险。本项不构成安全性背书。
- 验证要求：Rust 测试、正式 Wasm 构建、Workers Runtime CSPRNG/哈希往返、认证 API 正向与负向、账号创建/改密/重置以及错误路径回归。
- 部署边界：本决策不授权远程 D1 写入、生产部署或公网开放；这些动作仍需各自明确授权和上线门禁证据。
