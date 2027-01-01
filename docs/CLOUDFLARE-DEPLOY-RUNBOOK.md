# Cloudflare 免费资源上线 Runbook

状态更新于 2027-01-01。正式 Worker 已部署，首个管理员已初始化并关闭 bootstrap Secret，低负载 D1 隔离复测已通过。后续工作集中在不接触管理员密码的生产会话/业务路径验收，以及 M5 需求方验收。

## 已部署基线

- Worker：`teamwork-task-manager`
- 入口：<https://teamwork-task-manager.960441337.workers.dev>
- 发布 SHA：`2f986a9da189f512f6740c0b1f52f0bf36457bfa`
- 发布工作流：[Run #52938250608](https://github.com/yitao2/tasks-manager/actions/runs/52938250608)，success。
- Product Worker [Run #52936311650](https://github.com/yitao2/tasks-manager/actions/runs/52936311650) 和 Product Core [Run #52936228672](https://github.com/yitao2/tasks-manager/actions/runs/52936228672) 均对发布 SHA 成功。
- D1 binding：`teamwork-production`，UUID `73222b38-7445-4f24-bff1-be63128ec719`。
- `workers_dev=true`，`preview_urls=false`，没有 route、自定义域名或 DNS。
- 本次发布未运行生产 D1 migration、恢复或合成数据写入。
- Worker Secret `AUTH_RATE_LIMIT_HMAC_KEY` 保留用于限流。首个管理员初始化后，`AUTH_BOOTSTRAP_TOKEN` 已由 workflow [Run #52946696355](https://github.com/yitao2/tasks-manager/actions/runs/52946696355) 从 Worker 删除并核对不存在；同名 GitHub Actions repository secret 也已删除。发布 workflow 已改为不再要求或写入 bootstrap Secret，未来部署不会重新添加。

## 已完成验证

- `/health` 和 `/` 返回 HTTP 200。
- 静态 CSS 资源返回 HTTP 200。
- 匿名 `GET /api/auth/session` 返回 HTTP 401 `unauthenticated`，未暴露账号或 Session 数据。
- 已观察到 `X-Content-Type-Options: nosniff`、`X-Frame-Options: DENY`、COOP/CORP、Permissions Policy 和 `Cache-Control: no-store`。
- 匿名探测没有验证登录会话或真实用户业务路径。首个管理员初始化已由只读汇总核验 [Run #52947209616](https://github.com/yitao2/tasks-manager/actions/runs/52947209616)，真实管理员会话及业务路径仍待验收。

## 首个管理员初始化

1. 需求方已在 [`/setup`](https://teamwork-task-manager.960441337.workers.dev/setup) 完成首个管理员初始化。
2. Worker Secret `AUTH_BOOTSTRAP_TOKEN` 已由 GitHub Actions **TeamWork - Remove production bootstrap secret** Run [#52946696355](https://github.com/yitao2/tasks-manager/actions/runs/52946696355) 删除并核对不存在。
3. 同名 GitHub Actions repository secret 也已删除，后续发布 workflow 不会恢复它。
4. 只读验证 workflow Run [#52947209616](https://github.com/yitao2/tasks-manager/actions/runs/52947209616) 核实生产 D1 汇总值为 1 个账号、1 个未归档全局 system_admin 授权和 1 条 bootstrap 审计。查询没有读取 PII、密码或行 ID。
5. 后续真实管理员登录、首次改密、Session 和业务页面/API 由需求方在自己的浏览器验收；项目方不会索取密码或 Session Cookie。M5 矩阵逐项留证，未执行项不能记为通过。

## D1 免费额度策略

代码按 D1 Workers Free 账户级每日 5,000,000 rows_read、100,000 rows_written 做保护。配额会被该账户内所有 D1 活动共享。生产库只允许按已授权流程执行只读检查、加密导出；当前没有生产迁移或写入授权。

此前完成的 D1 生产备份 Run [#52936233304](https://github.com/yitao2/tasks-manager/actions/runs/52936233304) 在导出前通过只读额度预检，随后加密备份成功并通过本地解密与隔离恢复演练。备份前账户观测为 899,437 reads / 40,904 writes。预检当时预留 2.5M reads 和 500k 未观测 reads，投影 3,899,437 reads，余量 1,100,563；写入预留 10k，投影 50,904 writes，余量 49,096。这是备份前数据，不能当作导出后的精确累计值。

低负载远端容量复测已于 2027-01-01 UTC 执行。00:11 只读预检 Run [#53060231181](https://github.com/yitao2/tasks-manager/actions/runs/53060231181) 和容量 workflow 内的即时预检均通过。第二次预检检查 UTC 00:00 至 00:15:25 的窗口，观测值为 0 reads / 0 writes，投影上界 1.25M reads / 27k writes，分别保留 3.75M / 73k 的免费额度余量。00:15 schedule 没有生成 run，因此在重新预检后由同一 workflow 显式 dispatch 单次复测。

复测 Run [#53061317805](https://github.com/yitao2/tasks-manager/actions/runs/53061317805) 在隔离 D1 上应用迁移并 seed 100 个合成任务及关联数据，在 5 与 10 并发档各发起每虚拟用户 1 条 task list、personal metrics 或 team metrics 查询。所有查询成功，0 errors，实测 23,632 rows_read 和 3,330 rows_written。5 并发 tier 约 313 ms，10 并发 tier 约 351 ms。最大查询级 network p95 为 350.165 ms，D1 duration p95 最高为 4.408 ms。因为每档只有 5/10 个总样本且这是 REST SQL query-plane 测量，这些延迟只作为低负载 D1 参考，不代表 Worker HTTP 端到端或生产用户体验。生产 migration ledger 只读核对 30/30 匹配，pending/unknown 为空；workflow 已删除它创建的临时容量库。没有足够额度时应跳过远端压测，保留额度给正常业务并依赖 Product Worker 的本地/CI 业务逻辑测试。

Cloudflare Analytics 约 5 分钟延迟与外部并发活动仍是额度估算边界，预留值降低风险但不构成绝对保证。脚本遇到同名隔离容量库会 fail closed，拒绝复用。检查容量 workflow 的真实终态、artifact 和临时库 cleanup 状态。

## 尚未完成

- 由需求方在自己的浏览器验证管理员真实登录、首次改密、Session、管理员界面和代表性业务 API。项目方不会获取密码或 Cookie。
- M5 22 项人工验收由需求方上线后逐项执行并留证。未执行项保持未验收。
- 生产灾备恢复和回滚演练仍未完成。现有证据是加密备份已成功且本地隔离恢复演练通过，不能等同于生产恢复或回滚演练。

## 发布和提交约定

发布 workflow `.github/workflows/deploy-production-worker.yml` 要求从 `main` dispatch，`target_sha` 与本次 workflow SHA 完全一致，且 Product Worker 和 Product Core 都在该 SHA 成功。首次部署已使用该流程；日后代码发布仍需重新满足门禁。

Git commit message 遵循 README 的格式 `<type>: <中文说明>`。已部署提交 `2f986a9` 的提交说明不合约定，后续提交会遵循仓库要求，不重写已部署提交。
