# TeamWork 认证 KDF Workers 远程验证 Runbook

> 版本：0.1.0
> 日期：2026-12-25
> 状态：用户曾于 2026-12-18 授权一次性合成 Remote Dev 验证，但该授权不覆盖当前已变化的 main commit；执行当前 SHA 前须重新取得该 SHA 的单次授权。远程命令尚未运行。当前 Wrangler 配置、执行方式与平台限制已重新核对
> 对应 POC：poc/auth-benchmark

## 1. 安全前置条件

2026-12-18 的一次性授权范围仅为合成 KDF Remote Dev benchmark，不扩展到 Phase 0 D1 migration、生产 Worker 部署、workers.dev / 自定义域名 / routes 或付费资源。实际运行仍须在 GitHub Actions 选择当前明确提交的 `main` SHA，并保持 `confirm_deploy=false`。

当前 `poc/auth-benchmark/wrangler.toml` 仅允许以下五个根配置项：`name`、`main`、`compatibility_date`、`workers_dev=false`、`preview_urls=false`；没有任何 TOML table 或 D1/KV/R2/DO/Service 等 binding。Workflow 在远程运行前校验配置只含这五项，任何新增配置节或未知项均 fail closed。该检查防止后续有人无意添加远程资源绑定。

必须理解远程开发的实际边界：
- `wrangler dev --remote` 会将 Worker 代码上传到 Cloudflare 的临时远程开发环境并在 Cloudflare 基础设施执行；这仍然是远程代码执行，不是本地模拟。
- Wrangler 文档说明 Remote Dev 下已声明的 bindings 会连接远程资源。当前 benchmark 配置没有声明任何 bindings，所以不会通过 D1/KV/R2 等绑定访问业务数据；这不代表代码本身无法向公网发出普通网络请求，POC 路由必须继续保持纯本地计算、无外部 fetch。

每次授权运行会按算法分别把 Worker 名称临时改为 `teamwork-auth-benchmark-<GITHUB_RUN_ID>-<algorithm>`（例如 `...-argon2id`、`...-scrypt`、`...-pbkdf2-webcrypto`）。Cloudflare Analytics 只接受与当前 Run ID 和算法都完全匹配的 scriptName，避免 30 分钟窗口混入前一次运行或其他算法的数据。Wrangler 原始启动日志只保留在临时 Runner 目录，不输出到 workflow log，也不上传 artifact；因为日志可能包含临时远程 URL。
- `workers_dev=false` 关闭稳定 workers.dev route；`preview_urls=false` 关闭 Version URLs。Version URL 不是隔离 Preview，它会让上传版本使用其已有配置和资源；本流程不得运行 `wrangler versions upload`、`wrangler deploy` 或任何持久化发布命令。
- `wrangler dev --remote` 自己仍会产生临时远程开发执行环境。GitHub Actions 只通过 `127.0.0.1` 本地代理发请求，不输出或分享任何临时远程 URL；命令结束后停止所有 Wrangler 进程，不把临时 URL 当作可用/受保护的生产入口。
- 不读取、不打印、不复制任何 Secret 值；只通过环境变量存在性检查确认专用 benchmark token 与 account ID 已配置。Token 不得拥有 D1/KV/R2 权限。

验证范围严格限定：
- 只上传 poc/auth-benchmark 的合成测试代码与固定合成输入。
- 不处理真实用户密码、真实员工账号或任何生产数据。
- 不绑定 D1、KV、R2、Durable Objects、Queues、Hyperdrive、Workers AI 或其他业务资源。
- 不部署到 poc/topcoat-worker，不运行 Phase 0 deploy job。
- 不启用稳定 workers.dev URL、Version URL、自定义域名或生产 route。
- 不设置付费资源、不增加 CPU limit、不添加账单授权。
- 完成后停止 remote dev session；只有证据能确认临时执行已结束时才记录停止成功。

## 2. 推荐执行方式

首选 Wrangler Remote Dev，而不是先创建持久化 Worker 部署。Cloudflare 官方文档明确：Remote Dev 会把代码上传到临时 Cloudflare 环境并在 Cloudflare 网络执行；远程模式下所有声明的 bindings 都连接到远程资源。当前配置通过“无 TOML table、仅五个允许根键”的检查，确保没有资源 binding。

在明确授权的当前 `main` commit 上，手动运行仓库 Actions：
1. 打开 **Actions → TeamWork - Rust Worker and D1 POC → Run workflow**。
2. Branch 选 `main`；将 `confirm_remote_test=true`；`confirm_deploy=false` 必须保持 false。
3. 检查该次 Run 的 SHA 与已授权 SHA 一致；如 commit 已变化，先停止并重新取得对应 commit 的授权。
4. Workflow 在 `poc/auth-benchmark` 构建/校验后，逐个算法启动 `wrangler dev --remote --ip 127.0.0.1 --port 8787`。
5. 只通过 `http://127.0.0.1:8787` 本地代理请求 `/bench/argon2id`、`/bench/scrypt`、`/bench/pbkdf2-webcrypto`。
6. 每个算法使用独立远程会话，每次 HTTP 请求只运行一种 KDF；记录冷请求后，再运行并发度 1/2/5/10。
7. 每组测试结束立即停止该算法 Wrangler 进程；完成所有算法后查询 Cloudflare Analytics，保存合成测试报告。
8. 不运行 `deploy-phase0` job，不运行 `wrangler deploy` / `wrangler versions upload`，不在 Dashboard 中打开 Version URLs / workers.dev / routes。
9. 若启动日志输出临时远程 URL，不复制到报告、Issue 或聊天；只使用本地代理。失败诊断如必须附日志，应先检查并删除 URL/Account identifiers/凭据等敏感信息。

当前 Wrangler 配置显式关闭 `workers_dev` 和 `preview_urls`。Cloudflare 文档指出 Version URL 会使用已上传版本的现有配置与资源，不是隔离 Preview，因此绝不能以 Version URL 替代当前 Remote Dev 方案。若 Remote Dev 未能按上述本地代理工作，或需要添加任何 binding，立即停止该次运行，提交 BLK-013 再评估；不得擅自改成公开 URL 或部署。

## 3. 观测指标

Cloudflare 官方平台限制（文档最后更新 2026-12-22）：
- Workers Free 每个 HTTP 请求 CPU hard limit 为 10 ms；等待网络请求的时间不计入 CPU。
- Workers Free 每个 isolate 内存为 128 MB，含 JavaScript heap 与 Wasm allocations。
- Cloudflare 说明较重的认证、SSR 或大型 payload 解析工作通常需要 10–20 ms CPU；这不代表我们的 KDF 一定超限，但表明不能假定 600,000 次 PBKDF2 或 Argon2id 一定可在 Free 限额内完成。
- scrypt N=2^17/r=8/p=1 的理论工作内存约为 128 MiB，已接近/达到 isolate 上限，不能仅以 Wasm 构建成功作为可用证据。

优先用 Workers Logs invocation fields 与 Cloudflare Analytics 平台指标：
- `$workers.cpuTimeMs`：实际 Worker CPU time。
- `$workers.wallTimeMs`：执行墙钟耗时，含等待 I/O。
- `$workers.outcome`：关注 `exceededCpu`、`exceededMemory`、`canceled` 等结果。
- Analytics 自适应指标若实际返回，记录 `cpuTimeP50/P95/P99`、`wallTimeP50/P95/P99`、`max.cpuTime`、`max.memoryUsageBytes`、`max.wasmMemoryBytes`。

Workers Logs 会将 CPU / wall durations 向下取整到整数毫秒；低于 1 ms 的 CPU time 可能显示为 0。CPU time 不包含 I/O 等待，因此绝不能用 API JSON 内的 `wall_time_ms` 替代平台 CPU time。Workers Logs 数据通常在 15–60 秒内进入查询；日志保留期最长 7 天，Free 每日 ingestion 配额 0.5 GB，应只输出最小合成诊断数据。

验收目标：
- CPU P95 ≤ 7 ms，为 Workers Free 10 ms hard limit 留出至少 30% 余量。
- 每个并发组均无 `exceededCpu`、`exceededMemory`、Error 1102 或请求取消。
- 对内存峰值，只能使用平台真实返回的 `max.memoryUsageBytes` / `max.wasmMemoryBytes` 记录；若字段缺失或无法关联到 benchmark Worker，明确记为“内存峰值未测量”，不得推断通过。
- 所有采样必须能按 benchmark Worker 名称、commit SHA、算法、参数、时间窗口区分；若 Analytics 混入其他 Worker 行或无法关联本次 run，该组结果作废。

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
- 当前状态：工作流已提交；尚未启动远程会话、尚未产生 Cloudflare CPU/内存测量结果。当前 main 已变化，旧 SHA 授权不可复用；必须对准备运行的当前 main SHA 重新取得一次明确授权。


## 2026-12-24 当前执行入口与授权范围校准

- 本次一次性授权仍仅覆盖合成 KDF Remote Dev benchmark；没有授权 D1、KV、R2、生产 Worker、workers.dev、Preview URL、自定义域名、route 或付费资源。
- GitHub Actions 操作路径：打开仓库 Actions → 选择 **TeamWork - Rust Worker and D1 POC** → Run workflow → Branch 选择 `main` → `confirm_remote_test` 勾选 `true` → `confirm_deploy` 保持 `false` → Run workflow。
- 所需仓库 Actions Secrets：`CLOUDFLARE_REMOTE_TEST_API_TOKEN`、`CLOUDFLARE_ACCOUNT_ID`。Token 仅允许 Workers Scripts:Edit 与 Account Analytics:Read，不授予 D1/KV/R2；不要复用生产部署 Token。
- 工作流在远程执行前会校验 secrets、关闭 workers.dev/Preview、拒绝任何持久化资源 binding；如果校验不通过立即停止，不尝试替代部署方式。
- 当前尚未启动 workflow_dispatch；GitHub 当前连接只支持读取 Actions 状态，无法代替仓库所有者点击手动 Run workflow。实际执行仍未完成，远程 CPU/memory 结果保持“未测量”。


## 2026-12-26 本地 Web Crypto 参考向量验收扩展（进行中）

Auth Benchmark POC 新增 Worker 端参考向量检查：本地 Wrangler Worker 调用 `/bench/pbkdf2-webcrypto` 时，Workers 原生 SubtleCrypto 派生结果必须与 Node Web Crypto 的固定独立向量逐字节一致。CI 已增加 `wrangler dev --local` HTTP smoke，禁止使用远程 Worker、D1 binding 或真实用户密码。当前 Auth Benchmark #51969081825 已通过 Rust 格式/原生测试与 Wasm Clippy，等待 `worker-build` 和本地 Worker HTTP smoke；未完成前不能声称 Workers Runtime 兼容性验收通过。该本地验证不代替 Workers Free CPU/内存/并发实测与算法审批。
