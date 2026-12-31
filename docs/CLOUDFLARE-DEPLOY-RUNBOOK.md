# Cloudflare 免费资源上线 Runbook

状态更新于 2026-12-31。正式 Worker 已部署，后续工作集中在首个管理员初始化、生产端到端验证和低负载 D1 容量复测。

## 已部署基线

- Worker：`teamwork-task-manager`
- 入口：<https://teamwork-task-manager.960441337.workers.dev>
- 发布 SHA：`2f986a9da189f512f6740c0b1f52f0bf36457bfa`
- 发布工作流：[Run #52938250608](https://github.com/yitao2/tasks-manager/actions/runs/52938250608)，success。
- Product Worker [Run #52936311650](https://github.com/yitao2/tasks-manager/actions/runs/52936311650) 和 Product Core [Run #52936228672](https://github.com/yitao2/tasks-manager/actions/runs/52936228672) 均对发布 SHA 成功。
- D1 binding：`teamwork-production`，UUID `73222b38-7445-4f24-bff1-be63128ec719`。
- `workers_dev=true`，`preview_urls=false`，没有 route、自定义域名或 DNS。
- 本次发布未运行生产 D1 migration、恢复或合成数据写入。
- Worker Secrets `AUTH_RATE_LIMIT_HMAC_KEY` 与 `AUTH_BOOTSTRAP_TOKEN` 已配置。管理员初始化成功后，必须删除 Worker 上的 `AUTH_BOOTSTRAP_TOKEN`。

## 已完成验证

- `/health` 和 `/` 返回 HTTP 200。
- 静态 CSS 资源返回 HTTP 200。
- 匿名 `GET /api/auth/session` 返回 HTTP 401 `unauthenticated`，未暴露账号或 Session 数据。
- 已观察到 `X-Content-Type-Options: nosniff`、`X-Frame-Options: DENY`、COOP/CORP、Permissions Policy 和 `Cache-Control: no-store`。
- 这些匿名探测没有验证登录会话、管理员初始化或业务 D1 查询。生产真实认证路径仍待管理员初始化后验收。

## 首个管理员初始化

1. 需求方已选择自行打开 [`/setup`](https://teamwork-task-manager.960441337.workers.dev/setup) 完成首个管理员初始化。
2. 使用保存在 `/home/xiaoyi/.config/tasks-manager/bootstrap-token.txt` 的本机初始化 Token。文件权限为 0600。不要在聊天、提交、日志或工单中贴出 Token 或返回的初始密码。
3. 管理员成功创建后，立即运行 GitHub Actions 中的 **TeamWork - Remove production bootstrap secret** workflow。选择 `main`，勾选 `confirm_secret_removal` 后运行。该 workflow 只删除 Worker Secret `AUTH_BOOTSTRAP_TOKEN`，随后核对 Secret 名称列表，不部署代码、不运行 D1 migration，也不显示 Secret 值。workflow 定义见 [`remove-bootstrap-secret.yml`](../.github/workflows/remove-bootstrap-secret.yml)。数据库出现任何用户后，bootstrap 入口永久关闭。
4. 使用管理员账号验证登录、Session、管理员页面、代表性业务 API、D1 查询和审计记录。不要通过直连 SQL 或手工写生产 D1 完成初始化。

## D1 免费额度策略

代码按 D1 Workers Free 账户级每日 5,000,000 rows_read、100,000 rows_written 做保护。配额会被该账户内所有 D1 活动共享。生产库只允许按已授权流程执行只读检查、加密导出；当前没有生产迁移或写入授权。

此前完成的 D1 生产备份 Run [#52936233304](https://github.com/yitao2/tasks-manager/actions/runs/52936233304) 在导出前通过只读额度预检，随后加密备份成功并通过本地解密与隔离恢复演练。备份前账户观测为 899,437 reads / 40,904 writes。预检当时预留 2.5M reads 和 500k 未观测 reads，投影 3,899,437 reads，余量 1,100,563；写入预留 10k，投影 50,904 writes，余量 49,096。这是备份前数据，不能当作导出后的精确累计值。

低负载远端容量复测安排于 **2027-01-01 00:15 UTC**，先读 Cloudflare Insights 当日账户用量，覆盖 UTC 00:00 到执行前 5 分钟。API 异常、窗口不完整、指标非法或预算不满足均 fail closed。账户观测用量门槛为 reads 不高于 250k、writes 不高于 5k。

通过预检后，测试只操作由本轮 workflow 标识的隔离 D1，不访问生产业务数据。测试负载已下调为 100 个合成任务、5 与 10 并发两档，最多 500k rows_read 和 12k rows_written。账户级估算还为 500k 未观测 reads、250k provision/migration reads、10k 未观测 writes、5k provision/migration writes留出空间。生产 migration ledger 只读核对。没有足够额度时应跳过远端压测，保留额度给正常业务并依赖 Product Worker 的本地/CI 业务逻辑测试。

Cloudflare Analytics 约 5 分钟延迟与外部并发活动仍是额度估算边界，预留值降低风险但不构成绝对保证。脚本遇到同名隔离容量库会 fail closed，拒绝复用。检查容量 workflow 的真实终态、artifact 和临时库 cleanup 状态。

## 尚未完成

- 首个管理员创建及成功后的 bootstrap Secret 删除。
- 管理员登录后真实 Session、业务 API、D1 查询、权限和审计端到端 smoke。
- 2027-01-01 UTC 额度预检和低负载隔离容量复测。100 用户档已从计划中移除，旧有压测结果不代表当前低负载复测完成。
- 需求方上线后执行 M5 22 项人工验收。未执行项保持未执行，不宣称通过。

## 发布和提交约定

发布 workflow `.github/workflows/deploy-production-worker.yml` 要求从 `main` dispatch，`target_sha` 与本次 workflow SHA 完全一致，且 Product Worker 和 Product Core 都在该 SHA 成功。首次部署已使用该流程；日后代码发布仍需重新满足门禁。

Git commit message 遵循 README 的格式 `<type>: <中文说明>`。已部署提交 `2f986a9` 的提交说明不合约定，后续提交会遵循仓库要求，不重写已部署提交。
