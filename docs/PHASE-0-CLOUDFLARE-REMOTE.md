# Phase 0：Cloudflare 远程验证准备

> 日期：2026-12-17  
> 状态：仓库部署配置已提交；等待 Workers Builds Dashboard 配置及用户确认首次远程部署  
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
- `npm run deploy:phase0` 指向专用脚本，先应用远程 D1 migrations，成功后才部署隔离的 `phase0` Worker；不得使用默认环境。
- 如果创建完成后能在 Settings → Builds 设置 Root directory，建议改为 `poc/topcoat-worker`，届时 Build command 可简化为 `npm ci --no-audit --no-fund`，Deploy command 可简化为 `npm run deploy:phase0`。
- 不配置 Cloudflare API Token；Workers Builds 默认管理构建部署凭据。

官方文档：
- Workers Builds 配置：https://developers.cloudflare.com/workers/ci-cd/builds/configuration/
- Wrangler 环境：https://developers.cloudflare.com/workers/wrangler/environments/
- D1 创建与绑定：https://developers.cloudflare.com/d1/get-started/
- D1 Wrangler 配置：https://developers.cloudflare.com/workers/wrangler/configuration/

## 4. 远程 D1 隔离策略

必须先通过 Cloudflare Dashboard → Storage & databases → D1 SQL Database → Create 创建数据库 `teamwork-phase0-poc`。创建完成后复制其 UUID，填入 `poc/topcoat-worker/wrangler.jsonc` 的 `env.phase0.d1_databases[0].database_id`，替换占位值 `SET_AFTER_CREATING_PHASE0_D1`，再提交 GitHub。

本项目在 Wrangler `env.phase0` 中定义独立远程绑定：

- Worker：`teamwork-topcoat-poc-phase0`
- Database：`teamwork-phase0-poc`
- Binding：`DB`
- Migration directory：`migrations`

`database_id` 是 Wrangler D1 绑定的必填字段。当前配置使用明确的占位值 `SET_AFTER_CREATING_PHASE0_D1`，部署脚本会在执行前拒绝该占位值。必须先在 Cloudflare Dashboard 手动创建 `teamwork-phase0-poc` 数据库，再将 Cloudflare 返回的 UUID 写入 `env.phase0.d1_databases[0].database_id`。D1 database_id 不是密码，可以保存在仓库配置中。

重要隔离点：

- Wrangler 环境的 bindings 不继承顶层配置；`phase0` 只定义 `DB`，不会继承本地 `DB_RESTORE`。
- 顶层默认环境继续保留本地占位 D1 ID 和恢复库，原有本地 CI 不变。
- 不导入真实员工、公司或生产数据，只使用合成验证数据。
- 不启用 R2，不创建附件 Bucket，不配置自定义域名。
- 该 POC 当前存在模拟用户 Session 测试入口，不包含真实账号认证；远程 Worker 仅用于短期技术验证，不得作为生产服务或录入真实个人数据。验证完成后由用户决定保留或删除。

## 5. 远程验证顺序

1. 用户在 Cloudflare Dashboard 授权 GitHub App 访问 `yitao2/tasks-manager`。
2. 用户在创建向导中确认项目名称为 `teamwork-topcoat-poc`；本仓库配置会部署独立的 `teamwork-topcoat-poc-phase0` Worker。
3. 用户确认 Cloudflare 账户处于 Free 计划且没有启用付费资源；不启用 R2，不绑定自定义域名。
4. 在 Workers Builds 中填写本文件第 3 节的 Build command 和 Deploy command。首次创建向导没有 Root directory 字段时，命令中的 `cd poc/topcoat-worker` 会定位到项目目录。
5. 在 Cloudflare Dashboard 手动创建 `teamwork-phase0-poc` D1，将数据库 UUID 写入 Wrangler `phase0` 环境并提交；确认 GitHub Actions 通过后，部署脚本会先应用远程 migrations，再发布 Worker。
6. 从浏览器验证 SSR、POST、CRUD、Session 生命周期和双用户隔离；只使用合成测试数据。
7. 通过 Cloudflare Observability / Workers Logs 记录各典型请求 CPU 时间；本地耗时不能替代 CPU 指标。
8. 在隔离测试库中执行并发读写、Token 轮换竞争、SQL 导出和恢复演练。
9. 对照 Phase 0 测试矩阵记录远程证据；远程 CPU、D1 额度或兼容性不满足门槛时，不进入业务开发。

注意：部署脚本采用先迁移、后发布顺序。迁移失败时不会发布新 Worker，避免新版本运行时访问尚未创建的表。

## 6. 必须人工授权的卡点

以下动作涉及用户 Cloudflare 账户或远程资源，当前没有执行：

- Cloudflare Dashboard 登录及 GitHub App 授权。
- 创建 Cloudflare Worker。
- 在 Cloudflare Dashboard 创建隔离的 Phase 0 D1 数据库，并将 UUID 配置到 Wrangler。
- 首次远程部署。

**当前需要用户完成的动作：** 先在 Cloudflare Dashboard 创建 `teamwork-phase0-poc` D1 数据库，并将其 UUID 提供给我（或自行按上述路径写入仓库）。然后在 Workers Builds 创建向导中配置 Build command 和 Deploy command。点击部署前确认账户处于 Free 计划，且页面没有要求启用付费订阅或添加付费资源；若出现付款、升级套餐或不明确的资源费用提示，先暂停并截图。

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
