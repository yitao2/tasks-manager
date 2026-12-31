# Cloudflare 免费资源首次部署准备

当前目标是将正式产品 Worker 部署到 Cloudflare Workers Free，并连接现有 D1 `teamwork-production`。当前没有部署产品 Worker，也没有公开访问入口。

## 当前配置基线

- Worker 名称：`teamwork-task-manager`
- 配置：`crates/task-worker/wrangler.jsonc`
- D1：`teamwork-production`，数据库 UUID `73222b38-7445-4f24-bff1-be63128ec719`
- Assets：由 `npm run build` 生成到 `.topcoat-cloudflare/dist/public`
- `workers_dev=true`、`preview_urls=false`。首次部署使用 Cloudflare 分配的 workers.dev 地址作为公开入口，不创建 Preview URL、自定义域名或 route。
- 2026-12-31 只读核对生产 migration ledger 为 30/30，pending/unknown 均为空。发布前仍需复核。

## 已完成准备

- 2026-12-31 在 `crates/task-worker` 执行锁定依赖安装及 `npm run build`，release Wasm 和 Topcoat Worker bundle 构建成功。
- `npx --no-install wrangler deploy --dry-run` 成功，输出约 2,774 KiB（gzip 874 KiB），识别到 D1 `teamwork-production` 和 `ASSETS` bindings，并明确在 dry-run 阶段退出。该命令没有上传 Worker。
- D1 预算/聚合测试 9/9、迁移台账测试 5/5 通过。
- 只读执行 `npx --no-install wrangler whoami`，结果为 Wrangler 未认证。Dashboard 浏览器会话不代表 CLI 或 Actions 凭据已就绪。
- 本地 D1 加密备份/恢复 round-trip 已通过。生产备份、远程恢复和回滚演练尚未完成。

## 手动发布工作流

- `.github/workflows/deploy-production-worker.yml` 提供手动、提交级的首次生产 Worker 发布流程。只接受从 `main` dispatch 且输入 SHA 与当前 dispatch SHA 完全相同、并勾选单次部署确认的运行。
- 工作流检查 Worker 名称、production D1 UUID，并要求 `workers_dev=true`、`preview_urls=false`，不接受 route 或 custom domain。部署 token 使用独立 Secret `CLOUDFLARE_WORKERS_DEPLOY_TOKEN`，不会复用 D1 token。
- 发布前工作流要求 Product Worker 和 Product Core 在同一 SHA 均有成功 GitHub Actions 记录，并执行锁定依赖安装、npm audit、D1 预算和 migration-ledger 单测、正式 build 与 Wrangler dry-run。随后只运行 `wrangler deploy`，再写入 `AUTH_RATE_LIMIT_HMAC_KEY` 与 `AUTH_BOOTSTRAP_TOKEN` Worker Secrets。它不会运行远程 D1 migration 或生产 D1 数据写入。
- 生产上传与启用 workers.dev 已由需求方对本轮完整上线流程一次性授权。触发仍限定在 main 的准确 SHA、同 SHA 产品 CI 成功和手动发布门禁。workers.dev 是公开入口，部署后需立即验证健康、静态资源、安全响应头、认证与 D1 连接。自定义域名、DNS、route 和 Preview URL 均不在授权范围内。
- 当前发布候选必须是 `main` 上准确 SHA，且 Product Worker、Product Core 均需在该 SHA 成功。本轮完整授权覆盖满足这些发布门禁后的部署，无需再逐项确认。
- GitHub 仓库尚未配置 `CLOUDFLARE_WORKERS_DEPLOY_TOKEN`，因此生产上传暂时受凭据阻塞。`AUTH_RATE_LIMIT_HMAC_KEY` 与 `AUTH_BOOTSTRAP_TOKEN` 已生成并配置为 GitHub Actions Secrets。生产上传和 workers.dev 入口已获一次性完整上线授权。

## 上线前门禁

1. 确认部署凭据。Cloudflare 当前文档说明，创建一个尚不存在的 Worker 需要 Workers 产品级 Admin；Worker 创建后，后续更新可使用针对该 Worker 的 Editor。将 Worker 绑定到现有 D1 本身不要求该 token 具有 D1 数据访问权限。此发布配置没有 route/custom domain，所以不需要 Workers Routes Write。建议首发用专用、限账户的 token 完成 Worker 创建，随后收敛为 Worker-scoped Editor token。部署凭据不能写入仓库、命令历史、日志或聊天，且与 D1 专用 token、应用 Secret 分开管理。Wrangler OAuth 当前不提供细粒度授权。
2. 做只读预检。确认目标账户、Worker 名称和 D1 UUID，复核 D1 当日账户级读写额度、migration ledger、现有 Worker/route 与域名。额度预检失败或窗口不完整时不进行 D1 写操作。
3. 完成恢复准备。建立 Age 加密备份，将密文与私钥分开保管，安排维护窗口。生产恢复/回滚演练需保留恢复点和成功证据。
4. 配置生产 Worker Secret。发布工作流从 GitHub Actions Secrets 安全注入独立随机的 `AUTH_RATE_LIMIT_HMAC_KEY`（UTF-8 长度至少 32 字节）和仅用于首次管理员创建的 `AUTH_BOOTSTRAP_TOKEN`。首次管理员创建成功后删除 Worker 上的 bootstrap Secret。Token 的本机交付文件权限为 0600，路径为 `/home/xiaoyi/.config/tasks-manager/bootstrap-token.txt`。
5. 核对认证门禁。当前实现按系统所有者决定使用带随机 salt 的 MD5，离线猜测风险已接受并需持续披露。不能仅凭本地构建成功推断生产认证可用。
6. 部署准确 SHA。构建并核对发布 SHA、Worker/D1 配置及 Secret 名称，再执行本轮授权覆盖的准确 SHA 生产部署。入口仅使用 workers.dev，不添加 route 或自定义域名。
7. 部署后验证。核对 `/health`、静态资源、安全响应头、认证与管理员初始化、D1 连接和审计。先限制访问面，确认生产可用后再由需求方执行 M5 22 项人工验收。

## 当前明确阻塞

- GitHub 仓库当前未配置 `CLOUDFLARE_WORKERS_DEPLOY_TOKEN`。需要用户创建账户范围的 Workers Admin Token 并添加到该 GitHub Secret 后才能继续上传。D1 预检/备份/隔离演练继续使用已配置的独立 `CLOUDFLARE_D1_API_TOKEN`。
- 公开入口策略已确定为 workers.dev；Preview URL、自定义域名、DNS 和 route 保持关闭。
- 生产备份外部保管、恢复/回滚演练、生产 Secret、首次管理员初始化和部署后验证均未完成。
- 2026-12-31 D1 账户观测值为 899,437 reads / 40,904 writes。写入余量不满足容量复测门槛，本日不做容量写入测试。2027-01-01 UTC 重置后先重跑只读额度预检。
- 本轮授权允许 Worker 上传、配置所需 Worker Secrets、加密导出生产 D1、隔离临时库恢复演练及启用 workers.dev。它不允许生产 D1 migration、生产恢复、生产合成数据写入、自定义域名/DNS/route 或 Preview URL。

权限依据可查 Cloudflare 官方 [Workers roles and permissions](https://developers.cloudflare.com/workers/authorization/workers/) 与 [Workers authorization](https://developers.cloudflare.com/workers/authorization/)。

## 安全边界

- 不将测试数据库、POC Worker 或合成数据导入生产库。
- 不通过临时 Preview URL 验证生产资源。
- 不在无备份/恢复证据、无额度预检或无明确访问策略时执行生产 D1 migration 或开放公网入口。
- M5 22 项需求方人工验收安排在上线后，未执行项保持未执行状态。
