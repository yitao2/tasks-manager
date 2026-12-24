# TeamWork 认证 KDF Workers 远程验证 Runbook

> 版本：0.1.0
> 日期：2026-12-17
> 状态：用户已于 2026-12-18 授权一次性远程验证；执行工作流已准备，远程命令尚未运行
> 对应 POC：poc/auth-benchmark

## 1. 安全前置条件

每次远程验证必须取得用户对指定 commit 的单次明确授权。

验证范围严格限定：
- 只上传 poc/auth-benchmark 的合成测试代码。
- 不绑定 D1、KV、R2、生产数据库或任何业务数据。
- 不使用真实用户密码或真实员工账号。
- 不部署到 poc/topcoat-worker。
- 不启用稳定 workers.dev URL、Preview URL、自定义域名或生产 route。
- 不设置付费资源、不增加 CPU limit、不添加账单授权。
- 验证结束后停止 remote dev session，并确认无持久化公网入口。

## 2. 推荐执行方式

优先验证 Wrangler remote development，而不是先创建持久化公网部署。

Cloudflare 文档说明 wrangler dev --remote 会将代码上传到 Cloudflare 临时 Preview 环境，并在 Cloudflare 网络上执行；本地 Wrangler 提供代理入口。该模式仍属于远程代码执行，必须先取得授权。

在授权后：
1. 核对当前 commit 与 poc/auth-benchmark/wrangler.toml。
2. 在 poc/auth-benchmark 目录执行命令：

~~~bash
npx wrangler dev --remote --port 8787
~~~

3. 只通过本地代理访问 http://127.0.0.1:8787，不分享或开放临时 URL。
4. 分别请求 /bench/argon2id、/bench/scrypt、/bench/pbkdf2-webcrypto。
5. 每次请求只运行一种算法，避免同一请求叠加多个 KDF 的 CPU/内存开销。
6. 结束后停止 Wrangler 进程，检查没有持久化部署或 route 被创建。

若 remote dev 模式在当前账户配置下无法使用，停止该次远程尝试，回到 BLK-013 评估替代方式；不得自行打开 workers.dev 或 Preview URL。

## 3. 观测指标

Cloudflare Workers Free 当前每个 HTTP 请求 CPU 上限为 10 ms；每个 isolate 内存上限为 128 MB，包含 JavaScript heap 和 Wasm allocations。

优先使用 Cloudflare Workers Logs / invocation logs 的平台指标：
- $workers.cpuTimeMs
- $workers.wallTimeMs
- $workers.outcome（重点关注 exceededCpu、exceededMemory）

不能使用 Worker 响应中的 wall_time_ms 替代平台 CPU time。墙钟时间包含等待和调度，不等同于 CPU time。

Workers Logs 的时间字段会向下取整到整数毫秒；低于 1 ms 的 CPU time 可能显示为 0。需要结合多次采样和聚合指标判断，不能只看单个请求。

内存验收：
- 每个 isolate 的 128 MB 限额包含 JS heap 与 Wasm 分配。
- 当前 POC 不把算法理论工作内存等同于 isolate 峰值内存。
- 观察并发请求是否触发内存超限、请求取消、Error 1102 或 isolate 重建。
- 若无法获得可靠的峰值内存数据，必须标记“内存峰值未直接测量”，不能声称内存验收通过。

## 4. 测试矩阵

每个算法独立执行：
- 冷启动：新 remote session / 新 isolate。
- 热运行：同一 isolate 连续请求。
- 并发：1、2、5、10。
- 每组记录请求数、成功数、失败数、CPU P50/P95/P99、wall time P50/P95/P99、错误 outcome。
- 记录 Worker 运行时版本、commit SHA、算法参数、测试日期和账户套餐。
- 任何 exceededCpu、exceededMemory、Error 1102 都视为该测试组失败。

## 5. 算法验收门槛

- Argon2id：19 MiB / t=2 / p=1，不能降参。
- scrypt：N=2^17 / r=8 / p=1，不能降参。
- PBKDF2-HMAC-SHA256：600,000 iterations，按适用的安全/合规要求评估，不得只因 Free CPU 限制而降低参数。
- 只有正确性、参数基线、CPU、内存、并发和错误率均满足要求，才可进入生产算法选型。
- 若候选均不满足，转为运行环境 / OIDC / Auth Provider 方案比较，不降低密码安全参数。

## 6. 验证结果记录表

| 字段 | 记录 |
|---|---|
| Commit SHA | 待远程授权后填写 |
| Workers Runtime / Compatibility Date | 待填写 |
| 算法与参数 | 待填写 |
| 冷启动 CPU / wall time | 待填写 |
| 热运行 CPU P50/P95/P99 | 待填写 |
| 并发 1/2/5/10 结果 | 待填写 |
| 最大观测内存 / 是否直接测量 | 待填写 |
| Error 1102 / exceededCpu / exceededMemory | 待填写 |
| 结论 | 未执行，不得选型 |

## 7. 官方资料

- Workers Free CPU / isolate memory limits: https://developers.cloudflare.com/workers/platform/limits/
- Workers Logs CPU and wall time fields: https://developers.cloudflare.com/workers/observability/logs/workers-logs/
- Wrangler remote development: https://developers.cloudflare.com/workers/local-development/
- workers.dev public URL behavior: https://developers.cloudflare.com/workers/configuration/routing/workers-dev/
## 8. 本次授权执行准备（2026-12-18）

- 用户已于 2026-12-18 明确授权一次性认证 Benchmark POC Wrangler Remote Dev 验证。原 `feature/task-lifecycle-api` 已合入 `main`；当前执行必须选择 `main`，不得使用已收敛旧分支。
- 已将远程验证任务并入现有手动工作流 `.github/workflows/teamwork-poc.yml`。远程任务已并入现有 `.github/workflows/teamwork-poc.yml` 的手动工作流；只有显式设置 `confirm_remote_test=true` 才会运行，且必须保持 `confirm_deploy=false`。
- 工作流先检查 `workers_dev=false`、`preview_urls=false`，并拒绝任何 D1/KV/R2/Durable Objects 绑定；只构建 `poc/auth-benchmark`，只使用源码内合成密码与 salt。
- 工作流启动 `wrangler dev --remote`，分别为 Argon2id、scrypt、PBKDF2-WebCrypto 启动独立临时 Remote Dev 会话，以首个 KDF 请求作为冷启动样本，再执行并发度 1/2/5/10 的请求采样，停止 Wrangler 进程后再查询 Cloudflare Analytics。
- Cloudflare Analytics 查询包含 CPU P50/P95/P99、Wall P50/P95/P99、最大 CPU、V8 isolate memory 和 Wasm memory。若未返回匹配的临时 Worker 记录，必须将对应指标标记为未测量。
- Wrangler 所需 Secret：`CLOUDFLARE_REMOTE_TEST_API_TOKEN`、`CLOUDFLARE_ACCOUNT_ID`。必须单独创建 `CLOUDFLARE_REMOTE_TEST_API_TOKEN` Secret，Token 只授予 `Workers Scripts:Edit` 与 `Account Analytics:Read`，分别供 Wrangler Remote Dev 和 GraphQL Analytics 查询使用。不要复用已有生产/Phase 0 部署 Token；不得授予 D1/KV/R2 权限。
- 远程执行前仍需在 GitHub Actions 手动启动本工作流并勾选 `confirm_remote_test`。此步骤仅启动已获授权的一次性测试，不代表生产部署授权。
- 当前状态：工作流已提交；尚未启动远程会话、尚未产生 Cloudflare CPU/内存测量结果。


## 2026-12-24 当前执行入口与授权范围校准

- 本次一次性授权仍仅覆盖合成 KDF Remote Dev benchmark；没有授权 D1、KV、R2、生产 Worker、workers.dev、Preview URL、自定义域名、route 或付费资源。
- GitHub Actions 操作路径：打开仓库 Actions → 选择 **TeamWork - Rust Worker and D1 POC** → Run workflow → Branch 选择 `main` → `confirm_remote_test` 勾选 `true` → `confirm_deploy` 保持 `false` → Run workflow。
- 所需仓库 Actions Secrets：`CLOUDFLARE_REMOTE_TEST_API_TOKEN`、`CLOUDFLARE_ACCOUNT_ID`。Token 仅允许 Workers Scripts:Edit 与 Account Analytics:Read，不授予 D1/KV/R2；不要复用生产部署 Token。
- 工作流在远程执行前会校验 secrets、关闭 workers.dev/Preview、拒绝任何持久化资源 binding；如果校验不通过立即停止，不尝试替代部署方式。
- 当前尚未启动 workflow_dispatch；GitHub 当前连接只支持读取 Actions 状态，无法代替仓库所有者点击手动 Run workflow。实际执行仍未完成，远程 CPU/memory 结果保持“未测量”。
