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

## 3. Cloudflare Workers Builds 配置草案

连接仓库后，在 Worker 的 **Settings → Builds** 配置：

| 配置项 | 建议值 |
|---|---|
| Git repository | `yitao2/tasks-manager` |
| Production branch | `main` |
| Root directory | `poc/topcoat-worker` |
| Build command | `npm ci --no-audit --no-fund` |
| Deploy command | `npx wrangler deploy --env production` |
| Preview builds | 暂不启用 |
| Build watch paths | `poc/topcoat-worker/**`、`.github/workflows/teamwork-poc.yml` |

说明：

- Root directory 指向 POC 子目录，避免把仓库根目录当作 Node/Rust 项目。
- `npm ci` 只负责安装锁定依赖；Wrangler deploy 会读取项目 Wrangler 配置，并运行其 `build.command`（当前为 `npx --no-install topcoat-cloudflare build`）。
- 部署前必须增加独立的 production D1 配置，不能复用本地占位 database_id，也不能把本地恢复库 `DB_RESTORE` 发布到远程 Worker。
- Worker Dashboard 中注册的 Worker 名称必须与 Wrangler production 配置的 `name` 一致。
- 不设置任何构建时密钥；本阶段不需要 Cloudflare API Token。运行时如需密钥，使用 Cloudflare Worker Secrets 单独管理，不能提交到仓库。

以上是待应用的配置草案，不表示 Cloudflare Dashboard 已经配置。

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
