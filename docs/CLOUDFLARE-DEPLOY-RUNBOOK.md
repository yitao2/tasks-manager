# Cloudflare 免费资源首次部署准备

当前目标是将正式产品 Worker 部署到 Cloudflare Workers Free，并连接现有 D1 `teamwork-production`。当前没有部署产品 Worker，也没有公开访问入口。

## 当前配置基线

- Worker 名称：`teamwork-task-manager`
- 配置：`crates/task-worker/wrangler.jsonc`
- D1：`teamwork-production`，数据库 UUID `73222b38-7445-4f24-bff1-be63128ec719`
- Assets：由 `npm run build` 生成到 `.topcoat-cloudflare/dist/public`
- `workers_dev=false`、`preview_urls=false`，部署不会自动开放 workers.dev 或 Preview URL。
- 2026-12-31 只读核对生产 migration ledger 为 30/30，pending/unknown 均为空。发布前仍需复核。

## 已完成准备

- 2026-12-31 在 `crates/task-worker` 执行锁定依赖安装及 `npm run build`，release Wasm 和 Topcoat Worker bundle 构建成功。
- `npx --no-install wrangler deploy --dry-run` 成功，输出约 2,774 KiB（gzip 874 KiB），识别到 D1 `teamwork-production` 和 `ASSETS` bindings，并明确在 dry-run 阶段退出。该命令没有上传 Worker。
- D1 预算/聚合测试 9/9、迁移台账测试 5/5 通过。
- 只读执行 `npx --no-install wrangler whoami`，结果为 Wrangler 未认证。Dashboard 浏览器会话不代表 CLI 或 Actions 凭据已就绪。
- 本地 D1 加密备份/恢复 round-trip 已通过。生产备份、远程恢复和回滚演练尚未完成。

## 上线前门禁

1. 确认部署凭据。使用专用、最小权限 Cloudflare API Token 或在受控终端完成 Wrangler OAuth。部署凭据不能写入仓库、命令历史、日志或聊天，且与应用 Secret 分开管理。
2. 做只读预检。确认目标账户、Worker 名称和 D1 UUID，复核 D1 当日账户级读写额度、migration ledger、现有 Worker/route 与域名。额度预检失败或窗口不完整时不进行 D1 写操作。
3. 完成恢复准备。建立 Age 加密备份，将密文与私钥分开保管，安排维护窗口。生产恢复/回滚演练需保留恢复点和成功证据。
4. 配置生产 Worker Secret。至少包括独立随机的 `AUTH_RATE_LIMIT_HMAC_KEY`（UTF-8 长度至少 32 字节）和仅用于首次管理员创建的 `AUTH_BOOTSTRAP_TOKEN`。通过受控 Wrangler 交互输入，不记录值。首次管理员创建成功后撤销 bootstrap Secret。
5. 核对认证门禁。当前实现按系统所有者决定使用带随机 salt 的 MD5，离线猜测风险已接受并需持续披露。不能仅凭本地构建成功推断生产认证可用。
6. 部署准确 SHA。构建并核对发布 SHA、Worker/D1 配置及 Secret 名称，再执行经授权的部署命令。由需求方明确批准准确 SHA 的生产部署，以及是否开放访问入口。
7. 部署后验证。核对 `/health`、静态资源、安全响应头、认证与管理员初始化、D1 连接和审计。先限制访问面，确认生产可用后再由需求方执行 M5 22 项人工验收。

## 当前明确阻塞

- Wrangler 未认证，尚无可用部署凭据。
- 访问入口尚未决定。当前配置关闭 workers.dev 与 Preview URL，账户此前未发现自定义域名绑定。
- 生产备份外部保管、恢复/回滚演练、生产 Secret、首次管理员初始化和部署后验证均未完成。
- 2026-12-31 D1 账户观测值为 899,437 reads / 40,904 writes。写入余量不满足容量复测门槛，本日不做容量写入测试。2027-01-01 UTC 重置后先重跑只读额度预检。
- 本 runbook 不授权生产 D1 写入、Secret 修改、Worker 上传、路由/域名开放或恢复操作。

## 安全边界

- 不将测试数据库、POC Worker 或合成数据导入生产库。
- 不通过临时 Preview URL 验证生产资源。
- 不在无备份/恢复证据、无额度预检或无明确访问策略时执行生产 D1 migration 或开放公网入口。
- M5 22 项需求方人工验收安排在上线后，未执行项保持未执行状态。
