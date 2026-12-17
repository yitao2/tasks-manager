# Phase 0：Cloudflare 远程验证准备

> 日期：2026-12-17  
> 文档性质：远程部署配置与操作流程；实时状态以 [PHASE-0-CURRENT-STATUS.md](PHASE-0-CURRENT-STATUS.md) 为准。  
> 当前事实：Worker 已私有部署且 Production Ready；Zero Trust Free 激活因要求付款方式及超额月度扣费授权而暂停；workers.dev 与 Preview URLs 仍关闭。  
> 目标：在不把 Cloudflare 凭据写入 GitHub、不触碰真实业务数据、未经授权不承担潜在费用的前提下，完成隔离的远程 Worker + D1 验证。

## 1. 当前已知状态

- GitHub 仓库：`yitao2/tasks-manager`，默认分支 `main`。
- 本地 Worker POC：`poc/topcoat-worker`。
- Worker 名称：`teamwork-topcoat-poc-phase0`。
- TeamWork POC 的本地 Rust/Wasm、D1、Session、并发隔离、Token 竞争、SQL/XSS/CSRF、npm/RustSec 审计、Chromium、D1 导出恢复，以及 Cloudflare Workers Builds 构建准备脚本，已在 GitHub Actions Run #48 全部通过。
- Wrangler 默认环境使用本地占位 D1 ID；远程 `phase0` 环境使用独立 D1 名称 `teamwork-phase0-poc`。
- 当前不包含真实账号密码认证；Session 测试使用模拟用户 ID，只验证会话生命周期与隔离。
- 用户已在 Cloudflare Dashboard 创建 D1 `teamwork-phase0-poc`；Worker `teamwork-topcoat-poc-phase0` 已部署且 Ready。未创建 R2 Bucket。Zero Trust Access 尚未启用。

## 2. 推荐部署方式：Workers Builds

采用 Cloudflare Workers Builds 的 GitHub 集成，而不是把 Cloudflare API Token 放进 GitHub Actions。

原因：

1. Cloudflare 直接监听 GitHub `main` 分支，推送后自动构建/部署。
2. Cloudflare 负责保存 Git 连接和构建配置；无需在仓库保存 Cloudflare 凭据。
3. Worker 运行时绑定仍由仓库中的 Wrangler 配置描述，部署设置由 Cloudflare Builds 管理。
4. 当前只启用 main 分支构建，不启用 PR Preview。

官方文档：

- Workers Builds：https://developers.cloudflare.com/workers/ci-cd/builds/
- GitHub 集成：https://developers.cloudflare.com/workers/ci-cd/builds/git-integration/github-integration/
- 构建配置：https://developers.cloudflare.com/workers/ci-cd/builds/configuration/
- Builds API：https://developers.cloudflare.com/workers/ci-cd/builds/api-reference/

## 3. Cloudflare Workers Builds 配置

| 配置项 | 本项目填写值 |
|---|---|
| Git repository | `yitao2/tasks-manager` |
| Production branch | `main` |
| Root directory | `poc/topcoat-worker`（必须在 Settings → Build 中设置） |
| Build command | `bash scripts/cloudflare-build.sh` |
| Deploy command | `npm run deploy:phase0` |
| Preview builds | 暂不启用 |
| Build watch paths - Include | `poc/topcoat-worker/*`（建议设置，当前 Dashboard 仍为 `*`） |
| Build watch paths - Exclude | 留空 |
| Preview command | 保留默认值；预览构建关闭时不会执行 |

### 必须配置的 Build 环境变量

| 变量 | 初始值 | 何时设置 |
|---|---|---|
| `TEAMWORK_REMOTE_DEPLOY_APPROVED` | 不设置 | 用户确认首次创建远程 Worker 后，才设置为 `YES` |
| `TEAMWORK_ACCESS_PROTECTION_CONFIRMED` | 不设置 | 只有准备启用公网 URL 时，且已在 Dashboard 成功启用该 Worker 的 Worker-level Access 后，才设置为 `YES` |

另外设置 `SKIP_DEPENDENCY_INSTALL=1`，由项目脚本执行锁定版本的依赖安装，避免 Cloudflare 自动安装与显式安装重复。`.node-version` 固定 Node.js 24.15.0，`package.json` 的 `packageManager` 固定 npm 12.1.0。

这两个变量是部署许可标记，不是 Cloudflare API Token。缺少远程部署许可时，脚本会在调用 Wrangler 前退出；启用公开 URL 但没有 Access 确认时，脚本也会拒绝部署。

设计说明：

- Workers Builds 的 Build command 与 Wrangler `build.command` 是两套配置。Cloudflare Build image 不预装 Rust，因此 `scripts/cloudflare-build.sh` 会安装锁定的 Rust 1.98.1 和 `wasm32-unknown-unknown` target，再安装 npm 依赖。Deploy command 执行部署脚本，由 Wrangler 调用项目 `build.command` 编译 Topcoat Worker。部署脚本显式恢复 `$HOME/.cargo/bin` 到 PATH，因为 Build 与 Deploy 命令可能运行于不同 shell。
- Node.js 固定为 24.15.0（`.node-version`），npm 固定为 12.1.0（`packageManager` 字段）；构建脚本仍显式执行 `npx --yes npm@12.1.0 ci`，确保与 GitHub Actions 安装方式一致。
- 不配置 Cloudflare API Token；Workers Builds 管理部署凭据。
- 首次部署阶段 `workers_dev=false`、`preview_urls=false`，Worker 不创建公网 URL；不需要提前配置 Access。用户确认首次创建远程 Worker 后，才设置 `TEAMWORK_REMOTE_DEPLOY_APPROVED=YES`。
- 首次 Worker 部署成功后，在 Dashboard 的 Worker → Access 中选择 Protect this Worker behind Access，并确认策略只允许用户本人/指定邮箱。启用成功后，才将 `TEAMWORK_ACCESS_PROTECTION_CONFIRMED=YES`，并在 Wrangler `env.phase0` 中显式开启 `workers_dev=true`（Preview URL 仍保持关闭），再触发下一次部署。这样公网 URL 从首次出现时就受到 Worker-level Access 保护。
- Cloudflare 官方说明：Worker-level Access 可覆盖该 Worker 的全部域名、路由、`workers.dev` 和 Preview URL；启用前需要 Zero Trust。当前 POC 不使用 WebSocket，因此 Worker-level Access 的 WebSocket 限制不影响本轮 HTTP 验证。

官方文档：

- Workers Builds 配置：https://developers.cloudflare.com/workers/ci-cd/builds/configuration/
- Wrangler 环境：https://developers.cloudflare.com/workers/wrangler/environments/
- D1 Wrangler 命令：https://developers.cloudflare.com/d1/wrangler-commands/

### Build watch paths 建议

Cloudflare Dashboard 当前 Include Paths 为 `*`、Exclude 为空。这意味着仓库任何文件变更（包括仅修改 docs）都会触发构建。Root directory 仅控制构建命令的工作目录，不会缩小触发路径。

建议在 **Settings → Build → Build watch paths** 将 Include Paths 设置为 `poc/topcoat-worker/*`，Exclude 留空。该配置尚未应用。应用后必须通过一次 Worker 目录内变更确认会触发构建，并通过一次仓库其他目录的 docs-only 变更确认会跳过；若匹配行为不符合预期，恢复 `*`，避免漏部署。

## 4. 远程 D1 与环境隔离

Wrangler `env.phase0` 定义独立远程绑定：

- Worker：`teamwork-topcoat-poc-phase0`
- Database：`teamwork-phase0-poc`
- Binding：`DB`
- Migration directory：`migrations`

Wrangler 4.142.0 的 D1 binding 必须包含 `database_id`。Cloudflare 官方配置文档将 `database_id` 标记为必填；因此不能依赖部署时自动创建数据库，也不能省略该字段。用户已创建数据库并提供 UUID，现已写入 `env.phase0.d1_databases[0].database_id`。

部署脚本会先校验部署授权、Worker 环境名、D1 名称与 UUID 格式，再执行 `wrangler d1 info` 和远程 migrations；只有数据库检查与迁移成功后才执行 `wrangler deploy`。数据库不存在、权限不足或迁移失败都会中止部署，不会发布 Worker。

官方依据：https://developers.cloudflare.com/workers/wrangler/configuration/（D1 `database_id` required）；https://developers.cloudflare.com/d1/get-started/（创建 D1 后复制 UUID 并配置 binding）。

隔离要求：

- Wrangler 环境 bindings 不继承顶层配置；`phase0` 只定义远程 `DB`，不会继承本地 `DB_RESTORE`。
- Phase 0 D1 UUID：`5037e2a9-0ecf-43cf-a875-dc982a7607c9`（数据库 ID 不是访问凭据；不需要作为 Secret 保存）。
- 顶层默认环境继续保留本地占位 D1 ID 和恢复库，原有本地 CI 不变。
- 不导入真实员工、公司或生产数据，只使用合成验证数据。
- 不启用 R2，不创建附件 Bucket，不配置自定义域名。
- `phase0` 初始配置必须设置 `workers_dev=false` 和 `preview_urls=false`，防止首次部署生成公开 URL。

## 5. 远程部署安全顺序

**阶段 A：私有初始化**

1. 用户确认 Cloudflare 账户处于 Free 计划，不启用付费资源。
2. 用户授权 Cloudflare Workers Builds GitHub App 访问 `yitao2/tasks-manager`。
3. D1 已由用户创建。用户确认允许创建隔离 Worker 后，在 Workers Builds → Settings → Builds → Build variables and secrets 设置 `TEAMWORK_REMOTE_DEPLOY_APPROVED=YES`。
4. 首次部署使用 `workers_dev=false`、`preview_urls=false`。Wrangler 检查已存在的独立 D1、应用 migrations，然后创建 Worker；不生成 workers.dev 或 Preview URL。
5. 此时 Worker 资源已存在，但没有公开访问入口。

**阶段 B：启用 Worker-level Access**

6. 在 Cloudflare Dashboard → Workers & Pages → 选择 `teamwork-topcoat-poc-phase0` → Access 中启用 **Protect this Worker behind Access**。
7. Access policy 只允许指定测试邮箱；不要默认放行整个公司域名。
8. 确认 Worker-level Access 已生效后，在 Workers Builds 设置 `TEAMWORK_ACCESS_PROTECTION_CONFIRMED=YES`。
9. 将 `wrangler.jsonc` 的 `env.phase0.workers_dev` 改为 `true`；`preview_urls` 保持 `false`。提交后 Workers Builds 才会发布受 Access 保护的 workers.dev 地址。

Worker-level Access 在 Worker 执行前检查请求，并覆盖该 Worker 的 workers.dev 和关联域名。即使 POC 路由没有应用层认证，未通过 Access 的请求也不会进入 Worker。Access 配置不由 Wrangler 部署覆盖。

官方说明：https://developers.cloudflare.com/workers/configuration/cloudflare-access/

### Access 与应用身份的边界

- Phase 0 只需要 Worker-level Access 作为远程访问门禁；不需要把模拟 Session 当作真实登录。
- Topcoat Adapter 使用 Static Assets。Cloudflare 文档明确说明 Static Assets 内部 Router Worker 不会把 `ctx.access` 传递到用户 Worker。因此后续若要从 Access 身份映射内部 user_id，必须单独验证 `Cf-Access-Jwt-Assertion` 的 RS256 签名、issuer、audience、exp/nbf 和 JWKS key rotation，不能只读取未签名的 email 请求头。
- 当前 Access Free 最多 50 用户；Phase 0 只允许少数测试邮箱。20–100 人正式使用的身份路线仍需根据 DEC-0014 决策。
- Worker-level Access 不支持 WebSocket；TeamWork 第一版不依赖 WebSocket。
- workers.dev 仅用于 Phase 0 技术验证，不作为业务关键生产域名。

## 6. 远程验证顺序

1. 完成上面的私有初始化和 Access 配置。
2. 从受 Access 保护的 workers.dev 地址验证 SSR、POST、CRUD、Session 生命周期和双用户隔离；只使用合成测试数据。
3. 通过 Cloudflare Observability / Workers Logs 记录典型请求 CPU 时间；本地耗时不能替代平台 CPU 指标。
4. 在隔离测试库中执行并发读写、Token 轮换竞争、SQL 导出和恢复演练。
5. 对照 Phase 0 测试矩阵记录远程证据；CPU、D1 额度或兼容性不满足门槛时，不进入业务开发。

## 7. 必须人工授权的卡点

以下动作涉及用户 Cloudflare 账户或财务授权：

- Zero Trust Free 激活要求付款方式及授权超免费额度后的月度扣费；未经用户明确批准不提交。
- Worker-level Access 尚未配置；唯一允许测试邮箱已由用户确认是 `960441337@qq.com`。
- workers.dev 和 Preview URLs 保持关闭，直到 Access 策略配置并完成未授权拒绝验证。

**当前状态：** D1 已创建并写入仓库；Worker 已私有部署。Workers Builds 设置了 `TEAMWORK_REMOTE_DEPLOY_APPROVED=YES`，部署脚本仍在 Access/公网开放条件上 fail closed。Zero Trust Free 激活页要求付款方式、账单地址及超免费额度月度扣费授权；本轮未提交付款资料或勾选扣费授权。用户已确认 `960441337@qq.com` 是唯一允许的测试邮箱，但 Access 策略尚未创建。workers.dev 和 Preview URLs 均保持关闭。实时状态见 [PHASE-0-CURRENT-STATUS.md](PHASE-0-CURRENT-STATUS.md)。

若用户不希望使用 Worker-level Access，替代方案是在 Worker 应用层增加独立的 POC Bearer Token 门禁，并将 Token 保存为 Cloudflare Secret；在其中一种门禁方案完成前，不开放任何公开 URL。

## 8. 验收边界

远程验证通过必须同时具备：

- Workers Builds 从 GitHub `main` 成功构建和部署。
- workers.dev URL 受 Worker-level Access 保护；未授权请求在 Worker 执行前被拒绝。
- 远程 D1 migration 和 CRUD 成功。
- Session 与双用户隔离在远程环境通过。
- 典型请求 CPU 有真实平台证据；核心请求目标不超过 8 ms，任何核心请求不得超过 Free 计划 10 ms 上限。
- 远程并发和导出恢复有记录。
- 未使用真实业务数据，未产生未经批准的付费资源。

仅本地 POC 通过，不能把 Phase 0 标记为完成。
