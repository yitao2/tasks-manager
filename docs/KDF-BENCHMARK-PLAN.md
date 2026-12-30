## 当前活动决策（2026-12-30，北京时间）

- 用户已明确决定放弃 Argon2id；本轮 PBKDF2-HMAC-SHA256 参数改为 60,000 iterations / random 16-byte salt / 32-byte output，不测试 600,000 次。
- Remote KDF #133 实测 60,000 次在托管 Worker cold + 540 warm 请求矩阵全部成功（541/541 HTTP 200、0 失败），但 Preview Analytics/fallback 为空，CPU/内存门禁 fail closed。现已启用严格 Preview Observability 配置；本地修复经 Auth Benchmark #253 [Run 52734215953](https://github.com/yitao2/tasks-manager/actions/runs/52734215953) 20/20 步骤验证通过。新一轮远程测量仅绑定当前 main marker push 的单次授权，缺少 Cloudflare Analytics 样本仍判失败关闭。
- 安全基线提醒：OWASP 当前 PBKDF2-HMAC-SHA256 推荐 600,000 次；60,000 是其十分之一。本轮 60k 结果只证明兼容性/资源表现，不批准生产密码存储；生产准入需要独立安全审查和明确风险批准。
- 60k 代码提交 `089d4984`；Product Worker #868、Auth Benchmark #248 和最新 Auth Benchmark #253 均终态 success。POC Rust 参考字节数组修复提交 `c037b93d644f1e017df52e62a4e3e0656a4ba993`；重复根键测试夹具提交 `b1a68c3b082685c94d7dee72af859bbc4dbd9442`；#253 20/20 实际步骤全通过。
- 原计划矩阵保持：1 次 cold request + 并发 1/2/5/10 各 30 波，总计 541 请求；冷请求失败立即停止 warm matrix，记录响应片段并尝试 Analytics。
- Analytics 必须匹配唯一 Worker 名称、Run ID/Attempt 和精确时间窗；要求请求数完整、errors=0、sampleInterval=1、CPU P95/max 和 memory P999 均有数据。目标 CPU P95 ≤7,000 μs，max ≤10,000 μs，memory P999 ≤128 MiB。
- Remote KDF #130 是 600,000 次历史测试：因为运行时上限 100,000 被拒绝，541 矩阵未启动、Analytics 为空。该结果不代表 60,000 次测试失败，也不能当作 60,000 次通过。
- #133 的一次性 Token/授权已消耗，不得 rerun 或复用。当前新一轮测量已获用户单次授权，绑定本次 main marker push 的准确 SHA，并要求新专用 Token；该授权仅限隔离 Remote Dev，不包含部署、生产 D1 或公开 URL。WorkerKdfGate 继续 fail closed。

---

## 历史记录：2026-12-30 Remote KDF Run #129

- [Run 52676195741](https://github.com/yitao2/tasks-manager/actions/runs/52676195741)，授权 SHA `fb9f8901ca1d113a6919757a0859b373c2ab0e2a`。前置 build-and-test 23 个实际步骤完整 success；Remote Auth Job 已通过 token/授权/隔离 Wrangler 配置校验和 Analytics Run 过滤，worker-build 工具准备完成，目前隔离 benchmark Worker 构建中。
- 仍未执行 Remote Dev KDF 请求，也未得到 CPU/Memory Analytics；不得将 Job 已启动判为测量通过。Phase0 deploy job skipped。任何 503/缺样仍保持 fail closed。

## 历史记录：2026-12-30 Remote KDF 本地回归和重跑

- Auth Benchmark POC #234 [Run `52674549704`](https://github.com/yitao2/tasks-manager/actions/runs/52674549704)，SHA `3d986113` 全部成功：Rust fmt/native tests、Wasm Clippy、Rust/npm audit、PBKDF2 固定向量、Remote Dev diagnostics/failure harness、Worker Wasm build、本地 Worker Web Crypto smoke。
- 旧 Remote KDF #128 [Run `52441630275`](https://github.com/yitao2/tasks-manager/actions/runs/52441630275) 的 Argon2id 并发 5 采样出现 HTTP 503，PBKDF2/Analytics 未完成，不批准生产 KDF。
- 用户 2026-12-30 已重新确认新 KDF 专用 Token 和 workers.dev 子域名；本轮专用 marker push 将触发一次 Remote Dev 合成测量，不部署 Worker、不绑定生产 D1、不开放产品 URL。
> 历史快照：以下保留旧候选和旧授权的执行记录，仅供追溯；当前活动测试范围以本文顶部 PBKDF2-only 决策为准。


> 日期：2026-12-28
> **最新本地/隔离自动化证据（2026-12-28）：** Product Core #621 [Run 52249575799](https://github.com/yitao2/tasks-manager/actions/runs/52249575799) 与 Product Worker #826 [Run 52249575794](https://github.com/yitao2/tasks-manager/actions/runs/52249575794) 对 SHA `d21daac2159562fef3adf7f0a5ef9c075530c542` 双轨完整通过（Core 17/17；Worker 56 个实际步骤通过、1 个缓存安装步骤 skipped、0 failure）。Worker 实测覆盖 Topcoat SSR/Chromium、认证导航、Session Cookie 和改密 D1 Batch 故障回滚、PBKDF2 候选正常 Web Crypto Runtime、账号/组织/RBAC、统计、本地 Age/Wrangler 备份恢复与完整 migrations/ledger。
> **当前 HEAD 与未验收变更：** main 当前包含管理员密码重置 503 fail-closed 浏览器旅程（`41649c2`、`1bec903`）以及 KDF 候选 CSPRNG/importKey/deriveBits 异常注入实现（`348ea55`）；这些新增代码必须由最新 SHA 的 Worker/Core CI 实测通过后才能标记完成。
> **外部与人工门禁：** Remote KDF #126 在 Wrangler Remote Dev 启动前失败，无 Cloudflare 请求或 CPU/内存/并发/Analytics 样本；旧 SHA 授权失效，当前无新的 Remote Dev 授权。`WorkerKdfGate` 继续 fail closed。M5 22 项人工 UAT 尚未开始，3 项真实员工/匿名真实样本/生产灾备场景仍需分别授权。本文所引 CI 都是本地/隔离自动化，不构成生产或人工验收。
> 目的：判断自建账号密码认证能否在 Cloudflare Workers Free 的资源限制内满足合理密码存储安全基线。

## 1. 约束与证据

- Workers Free：每次 HTTP 请求 CPU 10 ms、内存 128 MB；网络等待不计入 CPU 时间。官方依据：[Workers Limits](https://developers.cloudflare.com/workers/platform/limits/)（2026-12-22 更新）。
- Cloudflare Workers Web Crypto 支持 PBKDF2 的 deriveBits；官方依据：[Workers Web Crypto API](https://developers.cloudflare.com/workers/runtime-apis/web-crypto/)（2026-11-21 更新）。
- 历史实现背景：Argon2id 需要兼容 Workers 的 Rust/Wasm 实现；本项目已正式放弃该候选，当前不再编译或测试 Argon2id。
- OWASP Password Storage Cheat Sheet 基线：
  - Argon2id：m=19 MiB、t=2、p=1。
  - scrypt：N=2^17、r=8、p=1。
  - PBKDF2-HMAC-SHA256：600,000 iterations（OWASP 在 FIPS 需求下列为推荐配置）。
- scrypt 的 N=2^17/r=8 约需 128 MiB，等于 Workers Free 128 MB 内存上限，尚未包含 Worker runtime 和其他业务对象，不能假定可安全运行。

## 2. 现有 POC 与候选算法

仓库独立 POC poc/auth-benchmark 已收敛为单一 PBKDF2 Web Crypto 路由、固定合成向量、Analytics validator 和 Remote Dev 诊断 harness。Argon2id / scrypt 路由、Rust/Wasm 实现与依赖已从活动 POC 移除。Remote KDF #130 已证明托管 Workers Web Crypto 拒绝 600,000 次（超过 100,000 cap）；本轮 60,000 次低于该上限，但本地 Wrangler 向量目前仍在 #247 诊断实际输出，不得将 Candidate Adapter smoke 通过等同于独立 POC vector 通过。

## 3. 候选算法与测试矩阵

| 候选 | 参数 | 实现路径 | 目的 |
|---|---|---|---|
| PBKDF2-HMAC-SHA256 | 60,000 iterations；随机 16-byte salt；32-byte output | Workers 原生 Web Crypto；已由 Product Worker Candidate Runtime smoke 验证候选应用适配器；独立 POC vector 仍待 #247 查清 | 本轮兼容性/性能测试；不是生产安全批准 |

Argon2id 已由用户明确放弃，scrypt 不再作为测试候选；本轮只测试用户指定的 60,000 次参数。该测试参数低于 OWASP 600,000 次 PBKDF2-HMAC-SHA256 基线，不作为生产参数批准。

当前活动兼容性/性能基准固定为 60,000 iterations；不测试其他参数曲线。该值用于用户指定的测试，不改变生产安全基线；生产接入需单独审批。

## 4. 测量方式（原定方案；Run #130 后暂停）

1. 使用现有 poc/auth-benchmark Wrangler Remote Dev；不创建持久化部署，不绑定 D1/KV/R2 等资源，不访问真实用户数据。Worker 仅按固定路径选择算法，参数、密码和 salt 均为源码固定值；不读取请求体或查询参数。
2. **当前没有 Worker 层 `BENCH_TOKEN` 请求校验。** 运行边界依赖专用 Cloudflare API Token 建立 Wrangler Remote Dev 控制会话，以及 GitHub Runner 内绑定到 `127.0.0.1` 的本地代理；工作流只从同一 Runner 通过该代理发送固定 GET 请求。该 API Token 用于 Cloudflare 控制面，不是每个 Worker 请求携带的应用层凭据。不得输出/分享临时远程 URL，不得开放 workers.dev、Version URL、自定义域名或 route。若未来改成任何可公开访问的部署/Preview，必须先实现并测试独立请求级认证（包括 BENCH_TOKEN 或等效机制），不得沿用当前无请求级 Token 的实现。
3. 原计划 PBKDF2 Remote KDF 矩阵为：1 个 cold sample；之后并发度 1、2、5、10 各 30 波，合计 541 请求。Run #130 已在 cold request 被托管 Worker 的 100,000 iteration cap 拒绝，因此 warm matrix 未执行、Analytics 无样本；只有认证执行环境重新选定并单次授权后，才设计新的目标环境矩阵。
4. 以 Cloudflare 实际 Worker Analytics 为准；记录请求数、错误数、sampleInterval、CPU P50/P95/P99/max、墙钟 P50/P95/P99 和 memoryUsageBytes P999。本地 Node/Wasm wall time 只作预筛选，不能替代 Workers Free CPU/内存验证。
5. 目标是 CPU P95 不超过 7,000 μs、单次最大 CPU 不超过 10,000 μs、memoryUsageBytes P999 不超过 134,217,728 bytes；Analytics 样本不唯一、不完整或缺字段均判未通过，不用墙钟时间代替 CPU 时间。
6. PBKDF2 完成采样后停止其 Wrangler Remote Dev 进程；只记录可由 Runner 进程退出和日志确认的停止证据。不创建需另行删除的持久化 Worker、密钥或 route。

## 5. 生产安全约束

- 每个用户使用独立、随机且至少 16 bytes 的 salt。
- 密码哈希记录必须携带算法标识、参数版本、salt 和输出；为未来升级保留 rehash 路径。
- 不使用 SHA-256 单次/少量迭代直接存储密码。
- 密码比较必须常量时间；登录接口需限速/防暴力破解；不在日志中记录明文密码或完整哈希。
- 如使用 pepper，必须放在 Worker Secret，不得存入 D1 或公开仓库。
- 本轮测试使用 60,000 iterations；OWASP 600,000 次安全基线仍保留，未经独立风险评估不得将测试值作为生产参数。

## 6. 决策门槛

- PBKDF2-HMAC-SHA256 60k 在托管 Workers 稳定达到 CPU P95 ≤ 7 ms、max CPU ≤ 10 ms、内存 P999 ≤ 128 MiB、并发无失败：仅表示本轮资源/兼容性测试通过；生产使用仍需满足 OWASP 安全基线或有独立书面风险接受。
- 若 PBKDF2 在 Workers Free 不满足门槛：保持 WorkerKdfGate fail closed，比较免费 OIDC/Auth Provider 或其他运行环境；不退回 MD5/SHA 快速哈希，也不降低工作因子。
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

- 远程唯一测试候选：PBKDF2-HMAC-SHA256 60,000 iterations（仅限本轮兼容性/性能验证；远程授权尚未取得）。
- scrypt N=2^17/r=8/p=1 理论工作内存约 128 MiB，等于 Workers Free isolate 上限，不再安排远程 OOM 测试；本地算法参考向量和编译检查保留。
- 每算法 1 次冷请求 + 并发 1/2/5/10 各 30 轮，541 次请求；每个响应都必须经过 HTTP 状态和正文断言。
- Analytics 精确匹配 Preview Worker 名称，要求唯一 success 状态组、至少 541 requests、0 errors、sampleInterval=1、CPU P95/max CPU/isolate memory P999。isolate memory 统计包括 Wasm allocations。
- 任何 CPU P95 > 7 ms、max CPU > 10 ms、memory > 128 MiB、指标缺失或抽样都判定为失败/未测量，不降低参数。
- 不升级付费计划。若 Free 无法满足候选安全基线，保持 WorkerKdfGate fail closed，再评估免费身份提供方或暂停自建密码登录。候选测试成功也不自动等于生产算法获批。

## 2026-12-28 Analytics 内存指标定义修订

- 使用 Cloudflare Workers GraphQL `workersInvocationsAdaptive.quantiles.memoryUsageBytesP999` 作为 isolate 内存尾部分位指标；Cloudflare 文档指出 128 MB isolate 内存包括 JavaScript heap 和 WebAssembly allocations。
- 不再依赖单独 Wasm memory analytics 字段。指标缺失即未测量/失败关闭；P999 不超过 128 MiB 也不代表生产部署获批。

## 2026-12-28 Candidate / Local CI / Remote KDF Evidence

- Product Worker #807 [Run 52223523144](https://github.com/yitao2/tasks-manager/actions/runs/52223523144) 对 SHA `c0246dd796c698832005d0bffdb5c3da28eb31e2` 完整 success：54 success、1 个 cargo-audit 安装步骤因缓存命中 skipped、0 failure。隔离 KDF Candidate Wasm/本地 Worker Web Crypto smoke、严格 Analytics validator、Run Attempt Worker name、Bash syntax、1,082 request stub、HTTP 503 failure cleanup 均通过。
- Auth Benchmark POC #228 [Run 52223523091](https://github.com/yitao2/tasks-manager/actions/runs/52223523091) 对同一 SHA 18/18 success，PBKDF2 Worker Web Crypto 输出与固定参考向量一致。
- Product Worker #808 [Run 52224833554](https://github.com/yitao2/tasks-manager/actions/runs/52224833554) 对文档基线 `a5bafa7` 完整 success（54 success、1 cache skip、0 failure）；当前最新文档 SHA `bb6d2b1` 由下一次 Product Worker 文档校验继续覆盖。
- Remote KDF #126 [Run 52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 在 inline Node heredoc 结束标记缩进错误处失败，未启动 Wrangler Remote Dev；没有真实 Cloudflare 请求或 Analytics。后续已将 helper 和远程请求矩阵拆成独立脚本，并由 #807/#228 验收本地失败路径。
- **尚无 Cloudflare Free 实测结果：** CPU P95/max、memoryUsageBytesP999、并发请求错误率、Analytics sample completeness 与 Token 实际 API 权限均未取得。旧 #126 authorization 只覆盖其原始 checkout SHA `143549856...`，不能复用；必须对最新 main SHA 再取得单次明确授权。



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

**结论边界：** 工作流杀掉 Wrangler 进程并验证本地进程退出，只能证明 Runner 端会话/代理停止；不能单凭此项声称 Cloudflare 端 Preview session 已删除，也不能反过来断言它会永久残留。每次真实 Remote Dev 运行终态后，必须在 Cloudflare Dashboard → Workers & Pages 对照本次唯一名称 `teamwork-auth-benchmark-<Run ID>-<Run Attempt>-pbkdf2-webcrypto` 做一次存在性核查。若列表中确实出现该精确命名的临时 Worker，只删除本次 Run 的对应项并记录结果；不得用模糊匹配删除其他 Worker。若列表中未显示，记录“Dashboard 未发现对应命名资源”，不要将其包装为平台删除 API 的直接证据。



## 2026-12-30 Remote KDF #133 终态与诊断修复

- Run [52726361370](https://github.com/yitao2/tasks-manager/actions/runs/52726361370)，触发 SHA afaeefac757acaf396b9d7cccd08494e8a9f212e。Remote Dev cold request 1/1 与 warm concurrency 1/2/5/10 各 30 waves 合计 541/541 HTTP 200，0 失败；Remote Dev session 已停止。
- Cloudflare Analytics Preview 查询与 exact-scriptName fallback 均返回空数组。没有 CPU P95/max、memory P999 或 sampleInterval 证据；最终资源门禁 failure，不代表 CPU/内存已超限，也不代表资源达标。
- 高概率原因是 benchmark Wrangler 未启用 Preview 专属 Observability。Cloudflare 官方文档明确 Preview Observability 在 previews 配置中独立开启，Preview Metrics 通过 workersInvocationsAdaptive + isPreview: 1 查询，并提供 scriptName、previewSlug、status 维度。
- main 已提交修复 653927236587c0886a59da93103340f73ee3506c：仅允许 [previews.observability] enabled = true；拒绝其他 TOML section、未知键和任何资源 binding；Analytics schema/validator 增加 previewSlug 维度和必需字段校验。测试断言修正提交 80dc2682c860cde13b13c666737092f0f9dd1c5a。
- Auth Benchmark #249/#250/#251 是历史测试夹具修复失败；最新 #253 [Run 52734215953](https://github.com/yitao2/tasks-manager/actions/runs/52734215953) 对 SHA `b1a68c3b` 20/20 实际步骤终态 success。新远程测量绑定本次 marker push 的单次授权；不得复跑 #133。WorkerKdfGate 继续 fail closed。


## 2026-12-30 Preview Observability 修复与 #253 本地验收终态

- Preview Observability 已通过显式 `[previews.observability] enabled = true` 启用；Wrangler 配置解析器仍严格拒绝未知根键、额外 section、资源 binding 和重复配置。Analytics validator 要求精确 scriptName、非空 previewSlug、唯一 success 状态组、至少 541 requests、0 errors、sampleInterval=1、CPU P95/max 与 memory P999。
- 测试夹具修复 `b1a68c3b082685c94d7dee72af859bbc4dbd9442` 将重复 `name` 键放回 TOML 根 section。Auth Benchmark #253 [Run 52734215953](https://github.com/yitao2/tasks-manager/actions/runs/52734215953) 20/20 实际步骤 success，含两项依赖审计、失败清理 Harness、Wasm build 和本地 Web Crypto smoke。
- 当前唯一有意义的下一步是新的、明确单次授权的 Cloudflare Remote Dev 测量；不得再次使用 #133 token/授权。预检若缺少新 Token、Account ID 或 Analytics 权限，应在 Remote Dev 启动前 fail closed。
- 生产安全边界不变：60k 低于 OWASP 600k 基线；它是测试参数，不是生产批准；WorkerKdfGate 继续 fail closed。


## 第二轮 Remote KDF #137 终态（2026-12-30）

- Run [52745699870](https://github.com/yitao2/tasks-manager/actions/runs/52745699870)，SHA `489f70bfe2d35a816880807cfc0cf88893216251`，Artifact 18241150470。
- PBKDF2 60k cold + warm 541/541 HTTP 200、0 失败；Remote Dev session stopped=true。
- Preview Metrics 与 exact-scriptName fallback 均返回空数组，CPU P95/max、memory P999、sampleInterval 缺失，资源门禁 fail closed。Preview Observability 已启用仍无行。
- Remote Dev 与 Worker Preview deployment 的 Analytics identity/ingestion 关系需要先查明。切换 `wrangler preview` 可能创建持久化 Preview deployment，不能在无新授权时执行。
- 不再重复 541 请求；先完成官方数据模型/CLI identity 研究与本地 mock。后续如需新托管模式，先明确资源生命周期和授权范围。
- 本轮专用 Cloudflare Token / GitHub Secret 尚需用户手动撤销/删除；WorkerKdfGate 继续 fail closed。


## Remote Dev Analytics 数据模型根因（2026-12-30）

Cloudflare 官方文档对两种模式有明确区分：

- `wrangler dev --remote`：上传代码到临时远程开发环境；当前官方 Local Development 文档说明该模式没有 deployed Worker identity。
- `wrangler preview`：创建或更新 Worker Preview deployment；Preview Metrics 通过 GraphQL `workersInvocationsAdaptive` + `isPreview: 1` 查询，Preview 有自己的 Metrics/Observability。

因此 #133/#137 的 541/541 HTTP 200 只能证明远程开发运行时兼容；Analytics 空行在当前模式下很可能是身份/数据集模型不匹配。Preview Observability 已启用仍为空，不能继续将问题归因于配置缺失。下一阶段应准备一个独立的 `wrangler preview` benchmark harness 并先做本地 mock 验收；真实 Preview deployment、临时 URL 和删除操作均需新的明确单次授权。不得复用已消耗授权/Token。官方资料：
- https://developers.cloudflare.com/workers/local-development/
- https://developers.cloudflare.com/workers/previews/
- https://developers.cloudflare.com/workers/previews/test-and-debug/


## #137 后的下一阶段：Worker Preview，而非 Remote Dev 复跑

- #133/#137 Remote Dev 请求矩阵均 541/541 HTTP 200、0 失败，但 Analytics 无 invocation rows，CPU/内存未测量；不可声称资源达标。
- Cloudflare Preview Metrics 通过 `workersInvocationsAdaptive` + `isPreview: 1` 查询，要求真实 Worker Preview deployment。当前 Wrangler 4.177.0（Preview CLI 固定版本；Previews 最低要求 4.135.0） 满足 Preview 最低版本 4.135.0。
- Preview URL 默认公开。正式 Harness 必须使用 fail-closed Worker route：缺少随机 `BENCHMARK_BEARER_TOKEN` 返回 503，错误/缺失请求头返回 401；仅正确 token 可执行 KDF。先部署缺 secret 的拒绝态，再用 `wrangler preview secret put` 注入 token（该命令会创建新 deployment）。
- 测试后必须 `wrangler preview delete` 并验证 URL 不再可访问；create、secret、request、Analytics、delete 任一失败都 fail closed。
- 现阶段只准备 Harness 和本地 mocks；不得实际创建 Preview。真实 Preview 需要用户对准确 SHA 新的单次授权。


## 2026-12-30 21:43（北京时间）Preview Harness 当前状态

- #133/#137 Remote Dev 541/541 HTTP 200，但 Analytics 空样本；资源门禁未通过，旧授权失效。
- Preview Harness 使用 wrangler preview 创建独立 Preview deployment。代码/本地 mock 已覆盖 fail-closed auth、短时 Bearer、541 请求、Analytics Preview slug、清理和 URL 验证。
- Query 改为 dimensions { scriptName previewSlug status }，避免时间桶拆分造成 validator 无法聚合。修复提交 9e8ee0007e24be34c99e46c2aaef2defa79b0796。
- #305 旧 SHA 因 Preview config 测试夹具 no-op 失败；修复提交 d9270c2847e698bcc121c0b4d2a7076b5c3f8d0a。当前 #311 Run 52768084039 在 SHA bc344661 验证全部修复。
- 尚未创建真实 Preview，也未执行 Preview 请求矩阵；workers.dev URL 默认公开。真实运行需要新专用 Token/Secret 和用户针对准确 SHA 的单次授权。
- WorkerKdfGate 继续 fail closed；60k 仍低于 OWASP 600k 基线。


## 2026-12-30（北京时间，UTC+8） 最新 CI 与权限边界回写

- 当前 main SHA：04bd828cdea6fa170629f0a9c9da267a330bc7df。
- Auth Benchmark #311/#312 为历史失败：#311 是旧 Preview config fixture no-op；#312 是旧 Preview cleanup 测试的命令断言未匹配 Wrangler 版本字符串。#313（Run 52770045382，SHA 2a79fb7de9512213cafa557713bd6e48b57739a6）正在执行，包含 fixture、Analytics 聚合、Preview cleanup 断言修复，以及 Preview auth config 缺失/false 时 fail-closed 的 Rust 代码和单测。尚未终态，不得写为通过。
- Product Worker #870（Run 52769819313，SHA afa326151327bc0e051c4a0be0e792446bb366bf）正在执行；已通过 Rust fmt、Wasm check、Clippy、native tests、D1 rows_read budget test、production migration ledger 比较器 5 项单测、KDF harness 前置项，当前在 Playwright Chromium 安装步骤。
- D1 容量复测代码已改为：production DB 只读查询 schema 和 d1_migrations 文件名集合，不创建 production DB、不运行 production migrations、不写生产数据；只有本轮唯一临时容量库执行 migrations、合成数据和清理。提交 afa32615；移除 production migrations 工作流步骤提交 6003026b；手动 workflow_dispatch 需 main + confirm_capacity_test=true 提交 04bd828c。
- D1 workflow push 事件 #9 因无 [remote-d1-once] 标记而 skipped，没有远程 D1 操作。定时任务仍为 2026-12-31 00:05 UTC / 北京时间 08:05；4.2M rows_read 预算不变。
- Preview 真实 deployment 尚未创建，未创建新 Preview Token，未产生公开临时 URL。真实运行必须另行明确授权；Remote Dev 两轮旧授权不得复用。
- WorkerKdfGate 继续 fail closed；PBKDF2 60k 仍为测试参数，不是生产安全批准。旧 CLOUDFLARE_REMOTE_TEST_API_TOKEN 撤销与 GitHub Secret 删除仍待用户留证；新 CLOUDFLARE_PREVIEW_TEST_API_TOKEN 尚未创建。
