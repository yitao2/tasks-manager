# TeamWork PBKDF2 Workers 远程验证 Runbook

> **历史快照（2026-12-29）：** Product Worker #848 [Run 52283534331](https://github.com/yitao2/tasks-manager/actions/runs/52283534331) 与 Product Core #640 [Run 52283534326](https://github.com/yitao2/tasks-manager/actions/runs/52283534326) 对代码基线 SHA `8edfcc8d12e65ba58fb720c417549e6e7cab593e` 双轨完整通过。B 部分已完成源码级静态审查，未发现需要立即修复的认证授权或 D1 事务缺陷；PBKDF2 候选 Runtime 与异常路径已由 Worker #848 验收，但生产 Worker 仍使用 WorkerKdfGate。
> **历史本地/隔离自动化证据：** Worker #848 的 56 个实际步骤与 Core #640 的 16 项实际检查均成功；各自只有缓存命中的 cargo-audit 安装步骤 skipped，依赖审计主体均实际通过。
> **当前外部与人工门禁（2026-12-30）：** Remote KDF #133/#137 两轮 60k 均为 541/541 HTTP 200、0 请求失败；但 Remote Dev 不提供 deployed Worker identity，Preview Analytics 没有对应 invocation rows，CPU/内存无有效样本，整体 fail closed。Auth Benchmark #254、POC #136/#138/#139 本地 CI 均通过；#137 remote Analytics job 失败关闭，deploy jobs skipped。后续改用独立 `wrangler preview` 测量方案，尚处于本地 Harness 准备阶段，未创建 Preview；真实 Preview 需要新单次授权。WorkerKdfGate 继续 fail closed。M5 22 项人工 UAT、真实员工、生产 D1/DR、部署/访问入口仍分别管理。
> 对应 POC：poc/auth-benchmark

## 当前决策（2026-12-30，北京时间）

- 用户已明确放弃 Argon2id；本轮 KDF 测试参数设为 PBKDF2-HMAC-SHA256 / 60,000 iterations / 16-byte random salt / 32-byte output。
- Remote KDF #133 实测 PBKDF2 60,000 次：cold 1 次 + warm concurrency 1/2/5/10 各 30 waves，541/541 HTTP 200、0 失败；但 Analytics 没有 Preview 行，CPU P95/max、memory P999 未测量，资源门禁整体失败关闭。
- OWASP 当前对 PBKDF2-HMAC-SHA256 推荐 600,000 次；60,000 是本轮测试参数，不构成生产密码安全批准。生产准入须有独立安全审查和明确风险接受；WorkerKdfGate 保持 fail closed。
- Product Worker #868 [Run 52710350640](https://github.com/yitao2/tasks-manager/actions/runs/52710350640) 与 Auth Benchmark #248 [Run 52716309393](https://github.com/yitao2/tasks-manager/actions/runs/52716309393) 均终态 success：候选 PBKDF2 Runtime smoke、哈希格式/验证路径、故障 fail-closed、Node/Rust 向量、Wrangler local Web Crypto、完整诊断 Harness 和应用/D1/SSR 全回归均通过。
- 远程矩阵：冷请求 1 次 + 并发 1/2/5/10 各 30 波，共 541 次请求。每个成功响应必须回显 iterations=60000、output_bytes=32；不匹配即失败。
- #133 远程 60k 请求矩阵已执行且 Remote Dev session 已停止；Analytics 资源门禁失败关闭。#133 的一次性 Token/授权已消耗；不得复用旧 Token。新的托管测量必须为最新 main SHA 配置新的 Cloudflare 专用 Token 并取得新单次授权；亦不包含部署、D1、公开入口或生产凭据。

---

## 1. 安全前置条件

2026-12-18 的一次性授权范围仅为合成 KDF Remote Dev benchmark，不扩展到 Phase 0 D1 migration、生产 Worker 部署、workers.dev / 自定义域名 / routes 或付费资源。实际运行仍须在 GitHub Actions 选择当前明确提交的 `main` SHA，并保持 `confirm_deploy=false`。

旧 Remote Dev 配置 `poc/auth-benchmark/wrangler.toml` 仍保持 `workers_dev=false`、`preview_urls=false` 和严格资源绑定白名单；Preview 测试必须使用单独的 `wrangler.preview.toml`，不得为了 Preview 测量修改 Remote Dev 或产品 Worker 配置。Preview 专用配置仅允许必要的 `preview_urls=true`、`[previews.vars] BENCHMARK_REQUIRE_AUTH=true` 与 `[previews.observability] enabled=true`，其余 section、D1/KV/R2/DO/Service binding 和未知键一律拒绝。Preview URL 是公开可访问入口，必须先部署 fail-closed 代码，再设置每次随机 Bearer secret；禁止先开放无认证测试路由。

必须理解远程开发的实际边界：
- `wrangler dev --remote` 会将 Worker 代码上传到 Cloudflare 的临时远程开发环境；它与 `wrangler preview` 创建的 Preview deployment 不是同一身份/观测模型。
- Preview URL 默认公开。正式 Preview Harness 必须在缺少 `BENCHMARK_BEARER_TOKEN` 时 503；设置 secret 后，无认证/错误令牌返回 401，只有匹配本次随机令牌才执行 KDF。Cloudflare API Token 仅认证控制面，不得作为 Worker 请求令牌。

每次授权运行只为 PBKDF2 创建唯一临时 Worker：teamwork-auth-benchmark-<GITHUB_RUN_ID>-<GITHUB_RUN_ATTEMPT>-pbkdf2-webcrypto。Cloudflare Analytics 只接受与当前 Run ID、Run Attempt 和 PBKDF2 算法完全匹配的 scriptName，避免同一 Workflow rerun 混入前一次 Attempt 的数据。Wrangler 原始启动日志只保留在临时 Runner 目录，不输出到 workflow log，也不上传原始日志；因为日志可能包含临时远程 URL。
- `workers_dev=false` 关闭稳定 workers.dev route；`preview_urls=false` 关闭 Version URLs。Version URL 不是隔离 Preview，它会让上传版本使用其已有配置和资源；本流程不得运行 `wrangler versions upload`、`wrangler deploy` 或任何持久化发布命令。
- `wrangler dev --remote` 自己仍会产生临时远程开发执行环境。GitHub Actions 只通过 `127.0.0.1` 本地代理发请求，不输出或分享任何临时远程 URL；命令结束后停止所有 Wrangler 进程，不把临时 URL 当作可用/受保护的生产入口。
- **旧 Remote Dev Worker 没有独立的 `BENCH_TOKEN` 请求级校验。** 该实现只允许 loopback 代理访问；不得复用到 Preview/public URL。新 Preview Harness 必须加入应用层随机 Bearer secret，并通过无 secret 时 fail closed 的首次部署保护窗口。
- 不读取、不打印、不复制任何 Secret 值；只通过环境变量存在性检查确认专用 benchmark API token 与 account ID 已配置。该 Token 不得拥有 D1/KV/R2 权限。

验证范围严格限定：
- 只上传 poc/auth-benchmark 的合成测试代码与固定合成输入。
- 不处理真实用户密码、真实员工账号或任何生产数据。
- 不绑定 D1、KV、R2、Durable Objects、Queues、Hyperdrive、Workers AI 或其他业务资源。
- 不部署到 poc/topcoat-worker，不运行 Phase 0 deploy job。
- 不启用稳定 workers.dev URL、Version URL、自定义域名或生产 route。
- 不设置付费资源、不增加 CPU limit、不添加账单授权。
- 完成后停止 remote dev session；只有证据能确认临时执行已结束时才记录停止成功。

## 2. 推荐执行方式

后续资源验收采用 Worker Previews，而不是 `wrangler dev --remote`。Cloudflare 官方文档区分两种身份：Remote Dev 是临时开发会话，不能提供 deployed Worker identity；`wrangler preview` 创建有独立 Preview slug、URL 和 Observability 的 Preview deployment，Preview Metrics 使用 `workersInvocationsAdaptive` + `isPreview: 1`。Preview URL 默认公开，因此正式运行前必须先让 Worker 在缺少 `BENCHMARK_BEARER_TOKEN` 时 fail closed，再通过 `wrangler preview secret put` 注入本次随机请求令牌；未通过令牌认证的请求不得执行 PBKDF2。Harness 必须只用独立合成 Worker、无业务 bindings、唯一 Preview name，并在任何成功/失败/超时路径都执行 `wrangler preview delete`。当前仅准备代码和本地 mocks，不创建真实 Preview；真实运行需对准确 SHA 重新单次授权。

在明确授权的当前 `main` commit 上，手动运行仓库 Actions：
1. 打开 **Actions → TeamWork - Rust Worker and D1 POC → Run workflow**。
2. Branch 选 `main`；将 `confirm_remote_test=true`；`confirm_deploy=false` 必须保持 false。
3. 检查该次 Run 的 SHA 与已授权 SHA 一致；如 commit 已变化，先停止并重新取得对应 commit 的授权。
4. 未来 Preview Harness 在唯一 Worker name + Preview slug 下执行 `wrangler preview --json`；创建后立即写入本轮随机 `BENCHMARK_BEARER_TOKEN` secret，未写入前路由必须 fail closed。
5. 只对返回的 HTTPS Preview URL 发请求；无 Authorization 或错误 Bearer 必须 401/503，不得执行 KDF。
6. 仅 PBKDF2 使用一个远程会话；先记录冷请求，再运行并发度 1/2/5/10。
7. PBKDF2 采样结束或任一失败后，立即 `wrangler preview delete` 并验证 URL 不再可访问；Analytics 查询精确过滤 Worker name + Preview slug + isPreview=1 + 本轮时间窗。
8. 不运行 `deploy-phase0` job，不运行 `wrangler deploy` / `wrangler versions upload`，不在 Dashboard 中打开 Version URLs / workers.dev / routes。
9. 若启动日志输出临时远程 URL，不复制到报告、Issue 或聊天；只使用本地代理。失败诊断如必须附日志，应先检查并删除 URL/Account identifiers/凭据等敏感信息。

旧 Remote Dev 配置继续显式关闭 `workers_dev` 和 `preview_urls`。新 Preview 使用独立 Worker 名称和单独配置，不得指向产品 Worker、生产资源或自定义域名。Preview URL 默认公开，必须有随机 Bearer 校验；不允许通过 Cloudflare Access 替代应用层校验。若创建、secret 注入、请求认证或删除验证任何一步失败，Harness 必须失败关闭。

## 3. 观测指标

Cloudflare 官方平台限制（文档最后更新 2026-12-22）：
- Workers Free 每个 HTTP 请求 CPU hard limit 为 10 ms；等待网络请求的时间不计入 CPU。
- Workers Free 每个 isolate 内存为 128 MB，含 JavaScript heap 与 Wasm allocations。
- Cloudflare 说明较重的认证、SSR 或大型 payload 解析工作通常需要 10–20 ms CPU；这不代表我们的 KDF 一定超限，但表明不能假定 60,000 次 PBKDF2 一定可在 Free 10ms 限额内完成，必须实测。
- Argon2id 与 scrypt 已从活动候选和 POC 中移除，不再安排构建或远程测试。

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

## 4. 测试矩阵（Run #130 前的原定方案，当前暂停）

远程只运行 PBKDF2-HMAC-SHA256 一个候选：

| 算法 | 参数 | 执行路径 |
|---|---|---|
| PBKDF2-HMAC-SHA256 | 60,000 iterations；16-byte random salt；32-byte output | Workers 原生 Web Crypto；低于 100,000 cap，待远程 CPU/内存/并发实测；仅测试参数 |

单个 PBKDF2 Worker 使用唯一 Run ID + Attempt 名称。测试执行：

- 冷请求 1 次。
- 热请求并发档位 1、2、5、10；每档 30 轮，合计 540 次热请求。
- 单次 Remote Dev 合计 541 次请求。冷请求如果不是 HTTP 200 或响应体不正确，立即保留响应体前 240 个可打印字符并停止请求矩阵；Analytics 步骤仍尝试执行。
- 每次成功请求都必须返回 HTTP 200，且响应以 ok, output_bytes=32, wall_time_ms= 开头。
- 结束后停止 PBKDF2 Wrangler 进程；原始日志只保留在 GitHub Runner 临时目录，不上传、不输出临时 Preview URL。

Analytics 必须按本次 workflow run ID 生成的精确 PBKDF2 Worker 名称过滤。先尝试 isPreview=1；无匹配行时只允许使用同一时间窗 + 精确 scriptName 回退，不能扩大到其他 Worker。必须取得唯一 success 状态组、至少 541 requests、0 errors、sampleInterval=1、CPU P95、最大 CPU 和 isolate memory P999。CPU P95 目标不超过 7,000 μs，最大 CPU 不超过 10,000 μs，isolate memory 不超过 128 MiB。任何指标缺失、采样不完整、状态分组不唯一或超阈值都失败关闭；无数据不等于通过。
## 5. 算法验收门槛

- 本轮 PBKDF2-HMAC-SHA256 测试参数为 60,000 iterations、32-byte 输出、独立随机 16-byte Salt。OWASP 推荐 600,000 次；60k 不构成生产安全批准。
- 只有 PBKDF2 正确性、参数基线、CPU、内存、并发和错误率均满足要求，且通过安全评审，才可进入生产接入。
- 若 PBKDF2 在 Free 环境不满足要求，评估更换认证运行环境 / OIDC / Auth Provider；不退回 MD5 或快速哈希，也不降低参数。

## 6. 验证结果记录表

| 字段 | 记录 |
|---|---|
| Commit SHA | 待远程授权后填写 |
| Workers Runtime / Compatibility Date | 待填写 |
| 算法与参数 | 待填写 |
| 冷启动 CPU / wall time | 待填写 |
| 热运行 CPU P50/P95/P99 | 待填写 |
| 并发 1/2/5/10 结果 | 待填写 |
| isolate memory P999 / 是否直接测量 | 待填写 |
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
- 当前工作流只为 PBKDF2-WebCrypto 启动一个临时 Remote Dev 会话。每个算法以首个 KDF 请求作为 cold sample，再执行并发度 1/2/5/10 的请求采样，然后查询 Cloudflare Analytics。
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


## 2026-12-26 本地 Web Crypto 参考向量验收（已通过）

Auth Benchmark POC 的 Worker 端参考向量检查已由 Auth Benchmark #51978746392 完整通过：本地 Wrangler Worker 调用 `/bench/pbkdf2-webcrypto` 时，Workers 原生 SubtleCrypto 派生结果与 Node Web Crypto 固定独立向量逐字节一致。该流程使用 `wrangler dev --local`，不使用远程 Worker、D1 binding 或真实用户密码。此结果仅证明本地 Worker Runtime 算法输出兼容性，不代替 Workers Free CPU/内存/并发实测与算法审批；2026-12-18 一次性 Remote Dev 授权不覆盖当前 main SHA，新的远程 benchmark 仍需针对准确 SHA 单次授权。

## 2026-12-28 当前远程验证边界

- 当前活动远程测试只测 PBKDF2；Argon2id 与 scrypt 已退出候选范围。
- 保持 wrangler.toml 只有五个根配置项，无任何 binding；workers_dev=false、preview_urls=false。工作流不运行 wrangler deploy、versions upload、D1 migration 或 routes/custom domains 操作。
- Remote Dev 会将代码上传并在 Cloudflare 临时 Preview 环境中执行，因此属于真实远程代码执行，不是本地模拟。它不代表生产部署，但仍需对当前准确 main SHA 作单次明确授权。
- 用户已明确不使用 TinyFish、不购买 Cloudflare 付费计划。测试限于当前 Free 计划；如果最小 Token 权限不够，停止，不自动扩大为 Workers Admin。
- Cloudflare API Token 先尝试 account-scoped Workers Scripts Edit 与 Account Analytics Read；如 Remote Dev 返回明确权限不足，保留错误证据并停止，不添加 D1/KV/R2/Routes/DNS 权限。


## 2026-12-28 Analytics 内存字段校准

- Cloudflare Workers GraphQL `workersInvocationsAdaptive` 公开提供 `quantiles.memoryUsageBytesP50` 至 `memoryUsageBytesP999`。当前工作流采用 `memoryUsageBytesP999`，而不是依赖非文档化的 Wasm 单独内存字段。
- Cloudflare isolate 128 MB 上限包括 JavaScript heap 与 WebAssembly allocations，因此整体 isolate memory P999 可用于检查 KDF Wasm 的内存预算；单独 Wasm memory 指标不再作为必需项。
- 内存分位缺失时仍判未测量/失败关闭。即使 P999 小于 128 MB，也只表示这批 invocation 的采样分位值，不意味着可忽略并发、隔离实例共享状态和突发峰值风险。

## 2026-12-28 TeamWork 远程 KDF Workflow 失败与修复验收

- **Run #126：** [Run 52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) checkout SHA `143549856d273cb7c097f2dcee984f20d3fd6773`。`build-and-test`、授权/Secret/config 检查、Rustfmt、worker-build 和 benchmark Worker 构建成功；唯一失败步骤 `Run one-time remote development benchmark`。原始 Bash 日志为 here-document 未找到 `NODE` 结束标记、随后 `unexpected end of file`。根因是 inline Node heredoc 关闭标记多缩进两个空格。
- **失败影响：** 错误发生在 `wrangler dev --remote` 启动之前；没有 Cloudflare KDF 请求，没有 Analytics 数据，`deploy-phase0` skipped。
- **代码修复：** Worker name helper 与远程请求矩阵拆分为独立 `.mjs/.sh`；Run ID + Run Attempt + algorithm 形成唯一临时 Worker name；Analytics 严格校验指标类型、样本数量、状态和资源上限；本地 harness 运行 1,082 个合成请求，并注入 HTTP 503 验证 fail-closed 与 Wrangler 进程组清理。
- **代码验收：** Product Worker #807 [Run 52223523144](https://github.com/yitao2/tasks-manager/actions/runs/52223523144) 对 SHA `c0246dd796c698832005d0bffdb5c3da28eb31e2` success（54 success、1 cached cargo-audit install skipped、0 failure）；Auth Benchmark POC #228 [Run 52223523091](https://github.com/yitao2/tasks-manager/actions/runs/52223523091) 同 SHA 18/18 success。Product Worker #808 [Run 52224833554](https://github.com/yitao2/tasks-manager/actions/runs/52224833554) 对文档基线 `a5bafa7` 再次完成 Worker/Chromium/D1 全量验收，54 success、1 cached install skipped、0 failure。
- **尚未完成：** 真实 Cloudflare Remote Dev 尚未运行；没有 Workers Free CPU、memory P999、concurrency、error-rate 或 Token 实际 API 权限结果。旧授权只覆盖 SHA `143549856...`，不得复用。最终 main SHA 仍需用户单次授权。
- **触发方式：** 在授权后手动运行 `TeamWork - Rust Worker and D1 POC`，branch `main`，`confirm_remote_test=true`、`confirm_deploy=false`；不得选择部署。
  


## 9. 一次性远程测试凭据清理

本节适用于 KDF Remote Dev 工作流使用的专用账户 API Token；不适用于生产/Phase 0 部署 Token。

1. **先等 GitHub Actions 整次 Run 进入终态**（completed / success、failure 或 cancelled），确认没有仍在执行的 `remote-auth-benchmark` Job。禁止在 benchmark 正常运行期间撤销 Token。
2. 打开 [Cloudflare Account API Tokens](https://dash.cloudflare.com/?to=/:account/api-tokens)，找到本次专用令牌（名称：`TeamWork KDF Remote Benchmark`），点击 **Revoke**。即使本次运行在 Remote Dev 启动前失败，也应在确认 Run 终态后撤销，不把令牌留作下一次尝试复用。
3. 打开 [GitHub Repository Actions Secrets](https://github.com/yitao2/tasks-manager/settings/secrets/actions)，删除 `CLOUDFLARE_REMOTE_TEST_API_TOKEN`。
4. **不要顺手删除 `CLOUDFLARE_ACCOUNT_ID`**：它是账户标识，不是 API 凭据，并被 Phase 0 部署工作流共用。不要删除或替换独立的 `CLOUDFLARE_API_TOKEN` 部署 Secret。
5. 记录撤销完成时间和对应 Run ID，不记录 Token 明文。若后续需要再次远程测试，必须新建最小权限、短有效期的专用 Token，并对新的准确 main SHA 重新取得单次授权。



## Wrangler Remote Dev 生命周期与云端资源核查

Wrangler 4.177.0（Preview CLI 固定版本；Previews 最低要求 4.135.0） 生命周期源码核查（仓库锁定版本）：

- `RemoteRuntimeController.teardown()` 在 [Wrangler 4.177.0（Preview CLI 固定版本；Previews 最低要求 4.135.0） 源码](https://github.com/cloudflare/workers-sdk/blob/wrangler%404.142.0/packages/wrangler/src/api/startDevWorker/RemoteRuntimeController.ts#L498-L511) 中调用父类 teardown、清除 refresh timer、abort 当前操作并终止 active tail WebSocket；该方法没有显式调用删除 Preview session 的 HTTP API。
- `DevEnv.teardown()` 会调用各 runtime 的 teardown，见 [DevEnv.ts](https://github.com/cloudflare/workers-sdk/blob/wrangler%404.142.0/packages/wrangler/src/api/startDevWorker/DevEnv.ts#L236-L250)。
- `createPreviewSession()` 会向 `/accounts/{accountId}/workers/scripts/{name}/subdomain/edge-preview` 发起 Preview session 初始化请求，见 [create-worker-preview.ts](https://github.com/cloudflare/workers-sdk/blob/wrangler%404.142.0/packages/wrangler/src/dev/create-worker-preview.ts#L202-L267)。当前检查到的 SDK 客户端代码没有提供足以证明服务端 Preview session 删除/保留时限的证据。

**结论边界：** 工作流杀掉 Wrangler 进程并验证本地进程退出，只能证明 Runner 端会话/代理停止；不能单凭此项声称 Cloudflare 端 Preview session 已删除，也不能反过来断言它会永久残留。每次真实 Remote Dev 运行终态后，必须在 Cloudflare Dashboard → Workers & Pages 只对照本次唯一名称 `teamwork-auth-benchmark-<Run ID>-<Run Attempt>-pbkdf2-webcrypto` 做一次存在性核查。若列表中确实出现该精确命名的临时 Worker，只删除本次 Run 的对应项并记录结果；不得用模糊匹配删除其他 Worker。若列表中未显示，记录“Dashboard 未发现对应命名资源”，不要将其包装为平台删除 API 的直接证据。



## 2026-12-29 B 部分：认证与 KDF 源码审查（代码基线 8edfcc8）

本轮对以下正式实现进行静态安全审查：LoginService、PasswordChangeService、PasswordResetService、D1LoginRepository、D1 Session issuer/repository、D1PasswordChangeRepository、D1PasswordResetRepository、WorkerKdfGate、WorkerPbkdf2Candidate 与相关 D1 SQL。

### 已确认的安全约束

- 登录来源只接受 Cloudflare 注入的 CF-Connecting-IP；不信任 X-Forwarded-For。来源与规范化账号使用独立维度 HMAC-SHA-256 摘要限流，限流存储或 Secret 不可用时 fail closed。
- 未知/禁用/归档账号走 dummy KDF；损坏的已存哈希触发 dummy 工作后按认证失败处理。KDF Runtime 不可用时不签发 Session。
- Session 使用高熵 Token，D1 持久化和 session.created 审计成功后才保留 Cookie；持久化失败清理新 Cookie。签发 SQL 校验账号仍 active/pending 且 auth_version 未变化。
- 改密要求已认证 ChangePassword Session；D1 guarded update 再次验证该 Session、账号状态和 auth_version。密码更新、审计和全部旧 Session 撤销位于同一 Batch；并发旧版本竞争已由 Worker #847 的 1×200 / 1×409 HTTP 测试验收。
- 管理员重置在读取阶段校验 system_admin 权限，写入 SQL 再校验操作者权限、目标状态及 auth_version；密码更新、审计和旧 Session 撤销原子执行。一次性明文只在本次成功响应返回。
- PBKDF2 测试候选固定为 HMAC-SHA256 / 60,000 iterations / 16-byte random salt / 32-byte output；哈希格式严格解析，比较使用 constant-time，未知账号使用固定 dummy 派生。Web Crypto/CSPRNG 故障映射为 Unavailable。
- 正式 Worker 仍注入 WorkerKdfGate；候选适配器不接入正式路由。不得把本地候选 Runtime 通过解释为生产算法批准。

### 审查结论与未关闭项

本轮静态审查未发现需要立即修改的认证授权或 D1 事务缺陷；这不是对 Cloudflare 生产运行时的证明，也不代表真实密码登录成功路径已验收。

仍未关闭：
1. Remote Dev 对 PBKDF2 的真实 Workers Free CPU、memoryUsageBytesP999、并发 1/2/5/10、P95、失败率及 Error 1102 实测。
2. 算法与参数安全评审；指标缺失、样本不可关联、CPU P95 超过 7 ms、最大 CPU 超过 10 ms、内存超过 128 MiB 或出现 exceededCpu/exceededMemory/1102 均判不通过。
3. 获批后生产 KDF 接入，以及真实 Worker Runtime 的管理员 Bootstrap、登录、Session 签发、首次/主动改密、管理员重置成功路径与故障回滚 E2E。
4. WorkerKdfGate 在上述条件全部通过前保持 fail closed。

本轮未运行 Remote Dev、未调用 Cloudflare API、未迁移远程 D1、未部署 Worker，也未使用真实密码或员工数据。Remote KDF 仍需用户针对届时准确 main SHA 单独授权；旧 SHA 授权不可复用。


## 2026-12-29 Remote KDF #127 失败诊断修复状态

- Run #127 [52388455644](https://github.com/yitao2/tasks-manager/actions/runs/52388455644) 使用 SHA `58b29fbef2a9f439c78800573c70789e368efa21`。本地构建、测试和 Analytics 预检通过，但 Wrangler Remote Dev 在本地代理就绪前退出；没有 KDF 请求、CPU/内存/并发或 Analytics 有效样本，不能用于算法选型。
- 旧脚本只检查 `setsid` launcher PID，未可靠记录 session leader PID 与退出码；失败路径也没有安全保留诊断日志。因此目前不能把失败归因于 Cloudflare Token 权限或 Wrangler 兼容性。
- 新实现让 session leader 写出 PID，使用 `setsid --wait` 获取退出状态；失败时清理整个进程组并记录每个算法的 status。原始 Wrangler 日志只留在 Runner 临时目录，URL、Bearer 凭据、Token 和 Account ID 脱敏后才输出/上传。
- 回归 harness 固定验证 1,082 请求矩阵，并注入 HTTP 503、Wrangler 提前退出（退出码 37）、就绪超时、脱敏和进程清理；本地 CI 需实际通过后才能关闭脚本修复项。远程失败不改变 `WorkerKdfGate` fail closed 状态。
- 本批次不触发 Remote Dev，不部署、不迁移 D1、不开放公网入口。新 SHA 的本地 CI 通过后，仍需用户重新手动启动一次 Remote KDF workflow；Run #127 授权不延伸至新 SHA。


## 2026-12-29 远程进程树收尾补强

- 进程清理按 session/PGID 终止整个进程组，即使最初的 Wrangler leader 已退出也不会跳过仍存活的后代进程。
- 本地 stub harness 在 Wrangler 模拟启动失败时额外派生后台子进程，断言退出码保留、敏感日志脱敏且遗留子进程被回收；该回归由 Auth Benchmark POC CI 自动执行。


## 2026-12-29 B / M5 阶段 A 并行推进边界

- B 阶段中非 KDF 的认证审查、Session/授权重验和 Workers Free 测量材料准备不依赖 Remote Dev，可继续并行执行。
- Remote KDF 真实测量、算法/参数审批、生产 KDF 接入和真实密码认证成功路径组成独立串行门禁；只有本地 CI 通过、测量方案与资源清理准备完成后，才向用户申请针对准确 main SHA 的一次性远程测量授权。
- M5 阶段 A 的 22 项本地/隔离人工用例可与 B 的非 KDF 工作并行，不等待 KDF 远程授权。pending/KDF-gated 身份只用于验证界面和 fail-closed 拒绝；不得将其记为密码登录成功。
- Windows 操作者使用 `docs/M5-WINDOWS-WSL2-RUNBOOK.md` 在 WSL2 Ubuntu/WSLg 中运行现有隔离入口；人工结果逐项写入 M5 矩阵，不以 CI 绿灯代替人工验收。


## Remote KDF 的一次性用户授权时点（不阻塞 M5 阶段 A）

Remote KDF 授权不是当前 B 非 KDF 审查的前置条件，也不要求先完成 M5 的 22 项本地人工验收。它是 B 内部独立的远程测量准入门：

1. **诊断脚本证据：** Auth Benchmark POC 的 Remote Dev 本地失败 harness 通过，覆盖 Wrangler 提前退出、退出码、超时、进程组后代清理、HTTP 503、脱敏日志与 no-false-success。
2. **最新代码证据：** PBKDF2-only POC 的 Auth Benchmark 在准确 `main` SHA 上终态 success；如生产 KDF 适配器或认证路由随后发生变化，再要求相关 Product Core/Worker 回归覆盖该 SHA。不能拿旧 SHA 的绿色结果替代。
3. **测量配置复核：** 仅 PBKDF2-WebCrypto；单 Worker 541 次请求；禁止 D1/KV/R2 bindings、workers.dev、Preview URL 和部署；Analytics 按 Run ID/Attempt/算法精确关联。
4. **凭据状态复核：** Run #129 使用的一次性 KDF Token / GitHub Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 已由用户删除；不得尝试复用。下一轮只创建 PBKDF2 Remote Dev 专用最小权限 Token。
5. **向用户申请一次性授权：** 我会给出当时准确的完整 main SHA、Workflow 链接、预计远程动作、资源阈值与清理步骤。用户在仓库 Actions → `TeamWork - Rust Worker and D1 POC`（`.github/workflows/teamwork-poc.yml`）选择 `main`，设置 `confirm_remote_test=true`、`confirm_deploy=false` 后手动运行。Auth Benchmark POC 是本地 CI，不是 Remote Dev 入口；本步骤不启动部署。
6. **测量结束后：** 不完整或缺少 Analytics 样本一律判失败关闭；撤销一次性 Token、删除对应 GitHub Secret、按精确 Run/Attempt 名称核查并清理临时 Worker。只有 CPU/内存/并发/错误率/1102 数据齐全且算法安全评审通过，才进入生产 KDF 适配器接入决策。

**当前状态（2026-12-30 60k 参数变更后）：** Argon2id 已正式退出；Auth Benchmark #248 与 Product Worker #868 均终态 success，60k POC 向量、Wrangler local smoke、候选适配器 Runtime 和完整应用/D1/SSR 回归全绿。托管 Cloudflare 60k CPU/内存/并发/Analytics 尚未测量；#130 Token/授权已消耗，需新 Token/本轮单次授权。OWASP 建议 600k，60k 仅为本轮测试参数，不构成生产批准；WorkerKdfGate 保持 fail closed。


## 2026-12-30 Remote KDF #129 结果与复测要求

### 结果

| 算法 | 运行结果 | 结论 |
|---|---|---|
| Argon2id 19 MiB / t=2 / p=1 | 541 请求，46 次 HTTP 503；失败全部在 concurrency=10（254/300 成功） | Wrangler 明确记录 CPU time limit exceeded，不放行 Workers Free 生产 |
| PBKDF2-HMAC-SHA256 600,000 | cold request HTTP 500（约 522 ms）；无 warm 样本 | 根因未明；需要归档响应 body 后复测 |
| Workers Analytics | `isPreview=1` 精确查询无结果 | 无 CPU P95 / memory P999 证据，不能声称性能门禁通过 |

### 后续复测

1. 下一轮在 runner 中保留 cold error response 前 240 个可打印字符；不输出 Token、认证头或用户数据。
2. Preview Analytics 无数据时，使用唯一 `scriptName` 和同一时间窗回退查询，不扩大到其他 Worker。
3. 所有 Analytics HTTP 请求必须有 10 秒连接超时、30 秒总超时和有限重试。
4. 保持当前密码安全参数与 fail-closed；不得为了通过 Free 10 ms/request 而盲目降低 KDF 强度。
5. 新一轮 Remote Dev 必须使用新 SHA 和单次授权。完成后核验临时 Preview 清理，并撤销 Token / 删除 GitHub Secret。

Cloudflare 官方限制文档：[Workers Limits](https://developers.cloudflare.com/workers/platform/limits/)。



## 2026-12-30 Remote KDF #133 终态与下一轮准备

- 远程请求矩阵：cold 1/1 + warm 540/540，合计 541/541 HTTP 200，0 失败。Artifact 18230759538；Remote Dev session stopped=true。
- Analytics Preview exact query 和精确 scriptName fallback 都返回空数组。资源门禁必须 fail closed；没有 CPU P95/max、memory P999、sampleInterval 数据，不可写为通过。
- Cloudflare Preview 官方配置用法为 [previews.observability] enabled = true；GraphQL Preview Metrics 使用 isPreview: 1，维度包含 scriptName、previewSlug、status。官方文档：https://developers.cloudflare.com/workers/previews/configuration/ 与 https://developers.cloudflare.com/workers/previews/test-and-debug/。
- main 修复提交 653927236587c0886a59da93103340f73ee3506c 仅开放 Preview Observability enabled=true，不开放任何业务 binding 或其他 observability 子项；shared validator 和 CI 前置检查保持严格白名单；Analytics validator 要求 previewSlug 非空。
- 本次授权已消耗，禁止复用旧 SHA / Token / Secret，也不允许 rerun #133。下一轮须先确认当前 SHA 的本地 CI 全绿，取得全新专用 Cloudflare Token 和新单次授权，再执行 Remote Dev。此次远程 KDF 授权不包含 deploy、D1 生产迁移、公开 URL、真实密码或员工数据。
- 60k 仍低于 OWASP PBKDF2-HMAC-SHA256 600k 基线，不是生产批准。WorkerKdfGate 始终 fail closed。


## 9. Worker Preview 测量 Harness（本地准备阶段，2026-12-30）

### 为什么更换测量模式

Cloudflare 官方文档明确，`wrangler preview` 创建/更新 Worker Preview deployment；Preview Metrics 使用 GraphQL `workersInvocationsAdaptive`，过滤 `isPreview: 1`，维度含 `scriptName`、`previewSlug`、`status`。Remote Dev #133/#137 两轮无 invocation rows，与其临时开发会话身份模型相符。不得再以 Remote Dev 重跑相同矩阵来期待 Preview Analytics 出现。

### 本地 Harness 的强制设计

1. 使用 Wrangler 4.177.0（Preview CLI 固定版本；Previews 最低要求 4.135.0）（满足 Preview 功能最低 4.135.0），专用 `wrangler.preview.toml`；唯一 Worker name、唯一 Preview name 均绑定 GITHUB_RUN_ID + RUN_ATTEMPT。
2. Preview config 显式只允许 `workers_dev=false`、`preview_urls=true`、`[previews.vars] BENCHMARK_REQUIRE_AUTH=true` 与 `[previews.observability] enabled=true`，禁止任何业务 binding 和额外配置。
3. 首次 `wrangler preview` 创建的 Worker 在缺少 `BENCHMARK_BEARER_TOKEN` 时必须 503；随后使用 `wrangler preview secret put` 注入每次随机生成的 256-bit Bearer secret（不写日志、不上传 artifact），该命令会创建新的 Preview deployment。
4. 测试前验证无令牌和错误令牌均为 401/503，只有正确令牌才返回固定向量结果；然后执行 cold 1 + warm concurrency 1/2/5/10 × 30 waves = 541 请求。
5. Analytics 必须同时过滤精确 Worker name、Preview slug、`isPreview=1` 和本轮 UTC 时间窗；validator 必须校验 Preview slug 与预期完全相同、唯一 success group、requests >=541、errors=0、sampleInterval=1、CPU P95/max、memory P999。
6. `EXIT/INT/TERM` trap 必须先尝试 `wrangler preview secret delete` 撤销 Bearer，再执行 `wrangler preview delete` 和唯一 Worker `wrangler delete`；所有失败路径都继续尽力清理。清理后轮询 URL 确认不可访问（预期 404/410），不得把“命令执行过”记作已清理。Cloudflare 已报告 Preview alias 删除后仍可能执行旧 deployment，因此每个 Preview 还必须带 1-hour 硬过期时间，到期无论旧 URL 是否残留都返回 503。
7. 所有失败场景均本地 mock：Preview create 部分失败、secret put 失败、URL 不合法、无认证/错令牌、冷请求失败、warm 503、Analytics 空/重复/混入其他 slug/超阈值、删除失败、信号中断。Harness 不得在本地测试时调用 Cloudflare。

### 授权边界

`wrangler preview` 会创建持久化 Preview 资源，且 workers.dev Preview URL 默认公开。即使 Worker 路由带有随机 Bearer 校验，这仍然是创建一个临时公开 URL 的外部资源操作。当前只允许准备代码和本地模拟；真实 Preview 创建、541 请求、Analytics 查询、删除都需要用户针对准确 main SHA 重新明确单次授权。不得复用 #133/#137 Token 或授权。


## 2026-12-30 Preview Harness 当前实现与安全边界

- 新增独立 `wrangler.preview.toml`，只允许 Preview URL、强制 Bearer 认证变量和 Preview Observability；严格拒绝业务 bindings。
- Worker Preview 请求认证已加入：`BENCHMARK_REQUIRE_AUTH=true` 时，缺失 Secret 返回 503，无/错误 Authorization 返回 401；只有正确的随机 Bearer 才执行 PBKDF2。旧 Remote Dev 配置不强制该 Preview secret。
- 新增 Preview lifecycle shell Harness：唯一 Worker/Preview name、256-bit random token、secret put、401/503 probes、541 请求矩阵、自动 `wrangler preview delete`、删除后 URL 404/410 验证。令牌通过临时 0600 header 文件传递给 curl，运行结束即删除，不输出到日志/artifact。
- 新增 Analytics 查询脚本：精确 Worker name + isPreview=1 + UTC 时间窗；validator 检查唯一成功组、精确 previewSlug、请求数、错误数、sampleInterval、CPU P95/max、memory P999。
- 本地 mock 测试已加入 Auth Benchmark workflow；Auth Benchmark #281 [Run 52764672933](https://github.com/yitao2/tasks-manager/actions/runs/52764672933) 等待 Runner。新 Preview workflow 只接受手动 workflow_dispatch + confirm_preview_test=true，默认 false。
- 本地 CI 完成前不创建真实 Preview。实际 Preview URL 默认公开，虽有 Bearer guard，仍需用户对准确 SHA 新单次授权；完成后必须删除 Preview 并验证 URL 不可访问。


### 新增风险：Cloudflare Preview URL 删除后可能仍可访问（2026-12-30）

- Cloudflare Workers SDK issue [#15945](https://github.com/cloudflare/workers-sdk/issues/15945) 已关闭为重复问题；其关联的 Cloudflare Developer Platform issue [#73](https://github.com/cloudflare/developer-platform/issues/73) 仍为 Open。报告显示 `wrangler preview delete` 成功、Preview API 记录消失后，部分 workers.dev Preview alias 仍继续执行旧 deployment；另有 immutable Deployment URL 也可能继续服务。不能把 CLI delete exit code 或 Preview list 空当成 URL 已撤销。
- 因此 Harness 增加三层保护：每个 Preview 的 Bearer secret 256-bit 随机且不写日志/artifact；Preview config 注入固定的 1-hour `BENCHMARK_AUTH_EXPIRES_AT`，所有 deployment 到期后均返回 503；cleanup 先 `wrangler preview secret delete` 撤销最新 secret，再 `wrangler preview delete`，最后删除唯一 run-scoped parent Worker。
- cleanup 必须轮询 Preview URL 得到 404/410；若仍返回 200/401/503 或 Worker 删除失败，Job 明确失败并保留脱敏诊断。即使 Cloudflare edge alias 残留，旧 deployment 也会在一小时 deadline 后 fail closed；这不等于平台 URL 已撤销。
- `preview_urls=true` 会开启 Version URLs 与 workers.dev Preview URLs；不可避免存在临时公开 hostname，且 Deployment URL 的撤销可能独立于 Preview alias。真实运行前必须用户明确接受这一已知平台风险。当前仍不创建真实 Preview。
