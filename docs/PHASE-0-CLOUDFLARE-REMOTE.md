# Phase 0：Cloudflare 远程验证准备

> 日期：2026-12-17  
> 状态：准备工作完成；等待 Cloudflare 账户授权与远程资源创建授权  
> 目标：在不把 Cloudflare 凭据写入 GitHub、不触碰真实业务数据的前提下，完成一次隔离的远程 Worker + D1 验证。

## 1. 当前已知状态

- GitHub 仓库：`yitao2/tasks-manager`，默认分支 `main`。
- 本地 Worker POC：`poc/topcoat-worker`。
- Worker 名称：`teamwork-topcoat-poc`。
- POC 的 Rust/Wasm、SSR、D1、Session、并发隔离、浏览器、安全回归和本地备份恢复已有 GitHub Actions 通过记录。
- POC 的 D1 配置当前使用本地占位 ID（`00000000-0000-0000-0000-000000000000` 和 `11111111-1111-1111-1111-111111111111`），不能直接作为远程数据库 ID。
- 当前不包含真实账号密码认证；Session 测试使用模拟用户 ID，只验证会话生命周期与隔离。
- 尚未创建 Cloudflare Worker、D1 数据库、R2 Bucket 或任何远程资源。

## 2. 推荐部署方式：Workers Builds

采用 Cloudflare Workers Builds 的 GitHub 集成，而不是把 Cloudflare API Token 放进 GitHub Actions。

原因：

1. Cloudflare 直接监听 GitHub `main` 分支，推送后自动构建/部署。
2. Cloudflare 负责保存 Git 连接和构建配置；无需在仓库保存 Cloudflare 凭据。
3. Worker 运行时绑定仍由仓库中的 Wrangler 配置描述，部署设置由 Cloudflare Builds 管理，两者职责分离。
4. 后续可以在 GitHub 查看构建状态；Cloudflare 集成还支持 PR Preview（本项目当前先只启用 main 分支生产构建，不启用 PR 自动部署）。

官方文档：
- Workers Builds：https://developers.cloudflare.com/workers/ci-cd/builds/
- GitHub 集成：https://developers.cloudflare.com/workers/ci-cd/builds/git-integration/github-integration/
- 构建配置：https://developers.cloudflare.com/workers/ci-cd/builds/configuration/
- Builds API：https://developers.cloudflare.com/workers/ci-cd/builds/api-reference/

## 3. Cloudflare Workers Builds 配置

Cloudflare Workers Builds 官方配置允许指定 Root directory；当前首次创建向导页面未显示该字段，因此使用显式 `cd` 命令确保在 monorepo 根目录也能定位 POC。

| 配置项 | 本项目填写值 |
|---|---|
| Git repository | `yitao2/tasks-manager` |
| Production branch | `main` |
| Root directory | 留空（命令显式进入子目录）；创建后可在 Settings → Builds 设置为 `poc/topcoat-worker` |
| Build command | `cd poc/topcoat-worker && npm ci --no-audit --no-fund` |
| Deploy command | `cd poc/topcoat-worker && npm run deploy:phase0` |
| Preview builds | 暂不启用 |
| Preview command | 保留默认值；预览构建关闭时不会执行 |

设计说明：

- Workers Builds 的 Build command 与 Wrangler `build.command` 是两套不同配置。Build command 只安装锁定依赖；Deploy command 执行 `wrangler deploy`，由 Wrangler 调用项目 `build.command` 编译 Topcoat Worker，避免重复构建。
- Cloudflare 官方文档说明 Workers Builds 不会把 Wrangler `build.command` 当作 CI Build command；必须在 Dashboard 单独配置 Build command。
- `npm run deploy:phase0` 指向专用脚本，部署隔离的 `phase0` 环境并应用远程 D1 migrations；不得使用默认环境。
- 如果创建完成后能在 Settings → Builds 设置 Root directory，建议改为 `poc/topcoat-worker`，届时 Build command 可简化为 `npm ci --no-audit --no-fund`，Deploy command 可简化为 `npm run deploy:phase0`。
- 不配置 Cloudflare API Token；Workers Builds 默认管理构建部署凭据。

官方文档：
- Workers Builds 配置：https://developers.cloudflare.com/workers/ci-cd/builds/configuration/
- Wrangler 环境：https://developers.cloudflare.com/workers/wrangler/environments/
- D1 自动创建与绑定：https://developers.cloudflare.com/workers/wrangler/configuration/

## 4. 远程 D1 隔离策略

本项目已在 Wrangler `env.phase0` 中定义独立远程绑定：

- Worker：`teamwork-topcoat-poc-phase0`
- Database：`teamwork-phase0-poc`
- Binding：`DB`
- Migration directory：`migrations`

该环境省略 `database_id`，使用 Wrangler 支持的远程资源自动创建机制。部署时 Cloudflare 会创建对应 D1；资源 ID 由 Cloudflare 管理，不会自动写回 GitHub 仓库。

重要隔离点：

- Wrangler 环境的 bindings 不继承顶层配置；`phase0` 只定义 `DB`，不会继承本地 `DB_RESTORE`。
- 顶层默认环境继续保留本地占位 D1 ID 和恢复库，原有本地 CI 不变。
- 不导入真实员工、公司或生产数据，只使用合成验证数据。
- 不启用 R2，不创建附件 Bucket，不配置自定义域名。
- 该 POC 当前存在模拟用户 Session 测试入口，不包含真实账号认证；远程 Worker 仅用于短期技术验证，不得作为生产服务或录入真实个人数据。验证完成后由用户决定保留或删除。

## 4. 远程 D1 隔离策略

只创建一个专用于 Phase 0 的测试数据库，例如：

- Database name：`teamwork-phase0-poc`
- Binding name：`DB`
- Migration directory：`migrations`

约束：

- 不导入真实员工、公司或生产数据。
- 不启用 R2，不创建附件 Bucket。
- 不配置自定义域名；先使用 `workers.dev` 测试地址。
- 远程数据库只存合成测试数据。
- 远程验证结束后保留或删除测试资源，由用户决定；不得擅自删除远程资源。

## 5. 远程验证顺序

1. 用户在 Cloudflare Dashboard 授权 GitHub App 访问 `yitao2/tasks-manager`。
2. 用户授权创建一个测试 Worker 和一个独立 D1 测试数据库。
3. 核实 Cloudflare 账户当前 Workers/D1 免费计划额度和账单状态；不启用付费产品。
4. 在 Wrangler 配置中增加 production 环境，使用真实远程 D1 database_id；本地默认环境继续保留占位 ID 和 DB_RESTORE。
5. 配置 Workers Builds，先执行一次构建和部署。
6. 执行远程 D1 migration。
7. 从浏览器验证 SSR、POST、CRUD、Session 生命周期和双用户隔离。
8. 通过 Cloudflare Observability / Workers Logs 记录各典型请求 CPU 时间；本地耗时不能替代 CPU 指标。
9. 在隔离测试库中执行并发读写、Token 轮换竞争、SQL 导出和恢复演练。
10. 对照 Phase 0 测试矩阵记录远程证据；远程 CPU、D1 额度或兼容性不满足门槛时，不进入业务开发。

## 6. 必须人工授权的卡点

以下动作涉及用户 Cloudflare 账户或远程资源，当前没有执行：

- Cloudflare Dashboard 登录及 GitHub App 授权。
- 创建 Cloudflare Worker。
- 创建远程 D1 数据库。
- 将远程 D1 database_id 写入 production 配置。
- 首次远程部署。

**当前需要用户完成的最小动作：** 在 Cloudflare Dashboard 中打开 Workers & Pages，开始创建/连接 Worker，并授权 GitHub App 访问 `yitao2/tasks-manager`。到出现 Worker 创建和 D1 资源配置确认时先不要继续提交付费或超出免费额度的操作；将页面显示的免费计划/账单状态和可选项告诉我，再继续执行。

若 Cloudflare 账户尚未启用 Workers Builds GitHub 集成，替代方案是 GitHub Actions + Cloudflare API Token；但该方案需要在 Cloudflare 创建具备最小权限的 Token，并将其保存为 GitHub Actions Secret。当前优先采用 Workers Builds，避免在 GitHub 保存 Cloudflare Token。

## 7. 验收边界

远程验证通过必须同时具备：

- Workers Builds 从 GitHub `main` 成功构建和部署。
- 远程 Worker 可通过 `workers.dev` 访问。
- 远程 D1 migration 和 CRUD 成功。
- Session 与双用户隔离在远程环境通过。
- 典型请求 CPU 时间有真实平台证据，核心请求目标不超过 8 ms，任何核心请求不得超过 Free 计划 10 ms 上限。
- 远程并发和导出恢复有记录。
- 未使用真实业务数据，未产生未经批准的付费资源。

仅本地 POC 通过，不能把 Phase 0 标记为完成。
