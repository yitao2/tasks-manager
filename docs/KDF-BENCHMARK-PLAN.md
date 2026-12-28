# Workers Free 密码 KDF Benchmark 计划

> 日期：2026-12-28
> 状态：Product Worker #52211357713 已通过生产 PBKDF2 候选适配器的本地/隔离 Wasm + Worker Runtime 正确性验收；Remote KDF Run #52215952173 正在执行 build-and-test 前置 Job，尚未产生 Cloudflare CPU/内存/并发数据。生产 KDF 仍未选型，WorkerKdfGate 保持 fail closed。
> 目的：判断自建账号密码认证能否在 Cloudflare Workers Free 的资源限制内满足合理密码存储安全基线。

## 1. 约束与证据

- Workers Free：每次 HTTP 请求 CPU 10 ms、内存 128 MB；网络等待不计入 CPU 时间。
- Cloudflare Workers Web Crypto 支持 PBKDF2 的 deriveBits；官方文档指出 Web Crypto 比纯 JavaScript 密码运算快，适合 CPU 密集型密码操作。
- Workers 的 Node.js crypto 不支持 argon2 / argon2Sync；Argon2id 若验证，需采用兼容 Workers 的 Rust/Wasm 实现或其他可验证实现。
- OWASP Password Storage Cheat Sheet 基线：
  - Argon2id：m=19 MiB、t=2、p=1。
  - scrypt：N=2^17、r=8、p=1。
  - PBKDF2-HMAC-SHA256：600,000 iterations（OWASP 在 FIPS 需求下列为推荐配置）。
- scrypt 的 N=2^17/r=8 约需 128 MiB，等于 Workers Free 128 MB 内存上限，尚未包含 Worker runtime 和其他业务对象，不能假定可安全运行。

## 2. 现有 POC 与候选算法

仓库已有独立的 poc/auth-benchmark：Rust/Wasm Argon2id 与 scrypt、Workers 原生 Web Crypto PBKDF2、独立路由、合成测试向量和 GitHub Actions 本地构建/测试。远程执行步骤见 docs/AUTH-KDF-WORKERS-RUNBOOK.md。本计划不重复创建 benchmark harness。

## 3. 候选算法与测试矩阵

| 候选 | 参数 | 实现路径 | 目的 |
|---|---|---|---|
| PBKDF2-HMAC-SHA256 | 100k / 200k / 400k / 600k；16-byte salt；32-byte output | Workers Web Crypto crypto.subtle.deriveBits | 测试原生 Web Crypto 性能与 10 ms CPU 门槛 |
| Argon2id | m=19 MiB、t=2、p=1 | Rust argon2 编译为 Wasm | 测试 OWASP 首选方案能否在 Free 限制内运行 |
| scrypt | N=2^17、r=8、p=1 | 仅作资源边界验证 | 预计 128 MiB 基线无可用余量，不作为默认候选 |

不能把 PBKDF2 低于 600k 的测试参数直接当作生产选型；它们只用于测量性能曲线。

## 4. 测量方式

1. 使用现有 poc/auth-benchmark Wrangler remote development，不创建持久化 Worker，不绑定正式 D1，不访问真实用户数据。
2. 请求必须校验 BENCH_TOKEN；只允许预设算法和参数白名单，拒绝任意迭代次数/内存参数。
3. 每个参数先 warm-up 5 次，再运行 30 次；记录 p50/p95 wall time、成功/失败、Worker CPU limit 1102 和内存错误。
4. 以 Cloudflare 实际 Worker 执行结果为准；本地 Node/Wasm wall time 只作预筛选，不能替代 Workers Free CPU 验证。
5. 目标是 p95 不超过 7 ms，给 10 ms CPU 上限保留至少 30% 余量；任何 1102、内存错误或参数无法稳定复现均判失败。
6. 端点只用于短期验证，完成后删除临时 Worker 和密钥。

## 5. 生产安全约束

- 每个用户使用独立、随机且至少 16 bytes 的 salt。
- 密码哈希记录必须携带算法标识、参数版本、salt 和输出；为未来升级保留 rehash 路径。
- 不使用 SHA-256 单次/少量迭代直接存储密码。
- 密码比较必须常量时间；登录接口需限速/防暴力破解；不在日志中记录明文密码或完整哈希。
- 如使用 pepper，必须放在 Worker Secret，不得存入 D1 或公开仓库。
- 不允许为了适配 10 ms 将 Argon2id/scrypt/PBKDF2 参数降低到未通过安全评审的水平。

## 6. 决策门槛

- Argon2id 达到基线且 p95 CPU 低于 7 ms：优先选 Argon2id。
- Argon2id 不可行，但 PBKDF2-HMAC-SHA256 600k 稳定达到门槛：提交安全评审后再决定是否采用。
- 两者都不满足：停止自建密码登录，比较 OIDC/Auth Provider 与 Workers 付费资源；不以弱哈希作为免费方案的折中。
- 实际远程 benchmark Worker 部署前必须取得用户单独授权；GitHub/TinyFish 授权不等于 Cloudflare 部署授权。

## 7. 官方参考

- Cloudflare Workers Limits：https://developers.cloudflare.com/workers/platform/limits/
- Cloudflare Workers Web Crypto：https://developers.cloudflare.com/workers/runtime-apis/web-crypto/
- Cloudflare Node.js crypto compatibility：https://developers.cloudflare.com/workers/runtime-apis/nodejs/crypto/
- OWASP Password Storage Cheat Sheet：https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html


## 2026-12-24 授权状态校准

- 2026-12-18 已取得一次性 Cloudflare Wrangler Remote Dev 合成 KDF benchmark 授权，范围仅限 `poc/auth-benchmark`，不连接业务 D1/KV/R2，不处理真实用户数据，不部署生产 Worker，不打开 workers.dev/Preview/自定义域名。
- 由于原长期开发分支已经合入 `main`，后续手动运行时必须选择 `main`，不得选择已收敛的旧开发分支。
- 当前尚无 Cloudflare CPU、Wall Time、V8/Wasm memory、Error 1102 或并发测量数据；本地 Node/Wasm 结果不能替代远程测量。
- GitHub Actions 远程任务由 `.github/workflows/teamwork-poc.yml` 手动触发：`confirm_remote_test=true` 且 `confirm_deploy=false`。所需 secrets 为 `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 与 `CLOUDFLARE_ACCOUNT_ID`；若 secrets 未准备齐，工作流应 fail closed。
- 本次 GitHub 连接不提供 workflow_dispatch 写操作，因此实际启动需要在 GitHub Actions 页面由仓库所有者手动点击。该界面动作是已授权的同一一次性 benchmark，不扩大为部署授权。

## 2026-12-25 Cloudflare 平台限制重新核对

- Cloudflare 官方 Workers Limits 页面最后更新于 2026-12-22：Workers Free 的单 HTTP invocation CPU hard limit 为 10 ms、每个 isolate 内存 128 MB，网络等待不计入 CPU。Cloudflare 说明较重的认证、SSR、payload parsing 工作通常落在 10–20 ms，这仅是平台背景，不是本项目 KDF 实测。
- scrypt N=2^17/r=8/p=1 的理论工作内存约 128 MiB，等于 Free isolate 内存上限，尚未计算 JavaScript heap 和 Wasm/runtime 分配，因此不能认定有余量。
- Workers Logs invocation 可提供 `$workers.cpuTimeMs`、`$workers.wallTimeMs`、`$workers.outcome`；时间值向下取整为整数毫秒，低于 1 ms CPU 可显示 0。CPU time 不含 I/O wait。Analytics 面板支持 CPU/Wall P50/P90/P99；GraphQL 若返回 max memoryUsageBytes/wasmMemoryBytes，再作为内存证据，不得用本地 wasm/Node wall time替代。
- 验收目标继续采用 CPU P95 ≤ 7 ms，且不得有 exceededCpu/exceededMemory/Error 1102/请求取消；缺少内存峰值数据时标记未测量，不得推断通过。
- Remote Dev 的安全前置条件也已重新核对：当前 `poc/auth-benchmark/wrangler.toml` 只有 5 个根配置项、无 bindings/table；Workflow 现在要求严格只允许这 5 项。Remote Dev 本身仍上传并执行 Cloudflare 临时远端环境，所有已声明 bindings 会连接远端；不得将它称为本地模拟。
- `workers_dev=false` 与 `preview_urls=false` 分别关闭稳定 workers.dev 路由和 Version URLs。Version URL 会使用上传版本的现有配置/资源，不是隔离 Preview；benchmark workflow 不运行 deploy 或 versions upload。
- 截至本次更新，未执行 Cloudflare Remote Dev benchmark；CPU/内存/并发结果仍为未测量。已有授权记录不代表本轮 main SHA 已运行，更不代表生产 KDF 已批准。

官方参考：
- https://developers.cloudflare.com/workers/platform/limits/
- https://developers.cloudflare.com/workers/local-development/
- https://developers.cloudflare.com/workers/observability/logs/workers-logs/
- https://developers.cloudflare.com/workers/observability/metrics-and-analytics/
- https://developers.cloudflare.com/workers/versions-and-deployments/version-urls/
- https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html

## 2026-12-28 远程测量矩阵校准

- 远程候选：Argon2id 19 MiB/t=2/p=1 与 PBKDF2-HMAC-SHA256 600,000 iterations。
- scrypt N=2^17/r=8/p=1 理论工作内存约 128 MiB，等于 Workers Free isolate 上限，不再安排远程 OOM 测试；本地算法参考向量和编译检查保留。
- 每算法 1 次冷请求 + 并发 1/2/5/10 各 30 轮，541 次请求；每个响应都必须经过 HTTP 状态和正文断言。
- Analytics 精确匹配 Preview Worker 名称，要求唯一 success 状态组、至少 541 requests、0 errors、sampleInterval=1、CPU P95/max CPU/isolate memory P999。isolate memory 统计包括 Wasm allocations。
- 任何 CPU P95 > 7 ms、max CPU > 10 ms、memory > 128 MiB、指标缺失或抽样都判定为失败/未测量，不降低参数。
- 不升级付费计划。若 Free 无法满足候选安全基线，保持 WorkerKdfGate fail closed，再评估免费身份提供方或暂停自建密码登录。候选测试成功也不自动等于生产算法获批。

## 2026-12-28 Analytics 内存指标定义修订

- 使用 Cloudflare Workers GraphQL `workersInvocationsAdaptive.quantiles.memoryUsageBytesP999` 作为 isolate 内存尾部分位指标；Cloudflare 文档指出 128 MB isolate 内存包括 JavaScript heap 和 WebAssembly allocations。
- 不再依赖单独 Wasm memory analytics 字段。指标缺失即未测量/失败关闭；P999 不超过 128 MiB 也不代表生产部署获批。

## 2026-12-28 候选适配器本地 CI 验收与远程执行追踪

- Product Worker [#52211357713](https://github.com/yitao2/tasks-manager/actions/runs/52211357713) 对 SHA b4d82c3cb2b967d6f30bff07b0491a2d676d7cf3 完整 success：非默认 poc-kdf-tests Wasm feature build 与本地 Wrangler Worker Runtime smoke 均通过；覆盖随机 salt、版本化哈希、正确/错误密码、未知账号 dummy verification、损坏哈希拒绝、初始凭据 round-trip；默认 Worker 对隔离路由返回 404。
- 该成功只证明候选实现的本地/隔离正确性，不证明 Cloudflare Free 的 CPU、内存、并发、错误率，也不批准算法进入正式认证链路。
- Remote Run [#52214020335](https://github.com/yitao2/tasks-manager/actions/runs/52214020335) 失败在远程 Job 的 cargo fmt，原因是 Rust 1.98.1 未安装 rustfmt；失败发生在 Wrangler Remote Dev 启动之前，故没有远程 KDF 测量数据。
- commit 143549856d273cb7c097f2dcee984f20d3fd6773 为远程 Job 加入 components: rustfmt。Run [#52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 使用该 SHA，最近一次检查仍在 build-and-test，远程 benchmark 尚未启动。
- 最终只有在两个算法各自的 HTTP 请求矩阵和匹配的 Cloudflare Analytics 样本全部通过后，才能提交 CPU/内存结果进入安全评审；指标缺失仍按未测量处理。