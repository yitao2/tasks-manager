# Workers Free 密码 KDF Benchmark 计划

## 当前活动决策（2026-12-30，北京时间）

- 用户已明确决定：放弃 Argon2id，当前只测试 PBKDF2-HMAC-SHA256。Argon2id 不再进入构建、远程 Worker、Analytics 或验收矩阵；Run #129 的 CPU 超限数据只保留历史记录。
- PBKDF2 安全目标保持 HMAC-SHA256 / 600,000 iterations / 随机 16-byte salt / 32-byte 输出；但 TeamWork POC #130 已证实托管 Workers Web Crypto 拒绝超过 100,000 次迭代。Workers 原生 Web Crypto 不再是可用实现路径；不得降低工作因子。
- 原计划远程矩阵为 1 次 cold request + 并发 1/2/5/10 各 30 波（541 请求）；Run #130 冷请求已在首个样本确认平台能力限制，因此 warm matrix 未执行。只有更换经批准的认证执行环境后才重新设计测量矩阵。
- Analytics 先按精确 Worker 名称 + isPreview=1 查询；无数据再按同一时间窗 + 精确 scriptName 回退。必须取得 CPU P95/max、memory P999、完整样本数、0 errors 和 sampleInterval=1。
- PBKDF2-only 本地验收：Auth Benchmark #237/#238 通过（#238 17/17）。诊断 harness [#239](https://github.com/yitao2/tasks-manager/actions/runs/52702705230) 终态 success（17/17），已回归验证 100,000 iteration cap 分类、cold failure 后停止 warm matrix 和进程清理；格式修正 [#240](https://github.com/yitao2/tasks-manager/actions/runs/52702787166) 运行中。Remote KDF #130 已终态 failure，Analytics 返回空数组，无 CPU/内存样本；WorkerKdfGate 保持 fail closed。
- Run #130 的一次性 Token 已完成其运行范围；必须撤销 Cloudflare 专用 API Token 并删除 GitHub Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN`。不在同一授权下再次 Remote Dev。新一轮远程工作只有在认证执行环境方案重定后、重新取得针对最新 main SHA 的单次授权后才可进行。

---

## 当前阻塞结论：Cloudflare Workers 拒绝 600,000 次 PBKDF2（2026-12-30）

- Remote Run [#130](https://github.com/yitao2/tasks-manager/actions/runs/52698985563) 已结束 failure；冷请求 HTTP 500 正文：`NotSupportedError: Pbkdf2 failed: iteration counts above 100000 are not supported (requested 600000)`。
- 本轮本地构建、依赖审计、Wasm build、Analytics schema/read 预检均通过；仅托管 Worker 运行时在 PBKDF2 调用处拒绝参数。541 请求压力矩阵没有开始。
- 归档 Analytics 为 `workersInvocationsAdaptive: []`，故无 CPU/memory 样本。Runner 报告证明远程 Wrangler 进程组已停止。Artifact ID：`18220437024`。
- Cloudflare `workerd` Issue #1346 当前仍为 Open：https://github.com/cloudflare/workerd/issues/1346 。Workers Free CPU 为 10 ms/HTTP request：https://developers.cloudflare.com/workers/platform/limits/ （Last updated 2026-12-22）。
- 不把参数下调至 100,000；不声称纯 JS/Wasm 替代已满足 Free CPU。若不能在 Cloudflare Free 实现 600,000 次标准，产品必须改为托管认证服务或其他执行环境，且保留 WorkerKdfGate fail closed。
- **下一步不是再触发相同 Remote Dev**，而是确认合规且零新增预算的认证执行环境，并据此重新设计登录、密码改密/重置和密钥存储。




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

仓库独立 POC poc/auth-benchmark 已收敛为单一 PBKDF2 Web Crypto 路由、固定合成向量、Analytics validator 和 Remote Dev 诊断 harness。Argon2id / scrypt 路由、Rust/Wasm 实现与依赖已从活动 POC 移除。注意：Remote KDF #130 已证明托管 Workers Web Crypto 将超过 100,000 次的 PBKDF2 请求拒绝；本地 Wrangler 不具备相同托管限制，因此本 POC 的 Web Crypto 路由只保留本地向量与诊断回归，不再作为可用的 600,000 次远程实现。

## 3. 候选算法与测试矩阵

| 候选 | 参数 | 实现路径 | 目的 |
|---|---|---|---|
| PBKDF2-HMAC-SHA256 | 600,000 iterations；生产随机 16-byte salt；32-byte output | Workers 原生 Web Crypto（托管运行时 100,000 次上限，600,000 不可执行） | 安全目标保留；此执行路径 blocked；转向外部 Auth Provider/其他后端 |

Argon2id 已由用户明确放弃，scrypt 不再作为测试候选；本轮不测试其他参数工作因子，不以低于 600,000 iterations 的结果作为生产选型依据。

当前活动基准固定为 600,000 iterations；不测试低迭代参数曲线，不以降低工作因子绕过 Workers Free CPU 限制。若固定参数不能满足运行限制，应评估认证运行环境，而不是降低参数。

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
- PBKDF2 维持 600,000 iterations；不为了适配 10 ms 降低到未经安全评审的参数。

## 6. 决策门槛

- PBKDF2-HMAC-SHA256 600k 稳定达到 CPU P95 ≤ 7 ms、max CPU ≤ 10 ms、内存 P999 ≤ 128 MiB、并发无失败，且安全评审通过：允许进入生产接入评估。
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

- 远程唯一候选：PBKDF2-HMAC-SHA256 600,000 iterations。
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

Wrangler 4.142.0 生命周期源码核查（仓库锁定版本）：

- `RemoteRuntimeController.teardown()` 在 [Wrangler 4.142.0 源码](https://github.com/cloudflare/workers-sdk/blob/wrangler%404.142.0/packages/wrangler/src/api/startDevWorker/RemoteRuntimeController.ts#L498-L511) 中调用父类 teardown、清除 refresh timer、abort 当前操作并终止 active tail WebSocket；该方法没有显式调用删除 Preview session 的 HTTP API。
- `DevEnv.teardown()` 会调用各 runtime 的 teardown，见 [DevEnv.ts](https://github.com/cloudflare/workers-sdk/blob/wrangler%404.142.0/packages/wrangler/src/api/startDevWorker/DevEnv.ts#L236-L250)。
- `createPreviewSession()` 会向 `/accounts/{accountId}/workers/scripts/{name}/subdomain/edge-preview` 发起 Preview session 初始化请求，见 [create-worker-preview.ts](https://github.com/cloudflare/workers-sdk/blob/wrangler%404.142.0/packages/wrangler/src/dev/create-worker-preview.ts#L202-L267)。当前检查到的 SDK 客户端代码没有提供足以证明服务端 Preview session 删除/保留时限的证据。

**结论边界：** 工作流杀掉 Wrangler 进程并验证本地进程退出，只能证明 Runner 端会话/代理停止；不能单凭此项声称 Cloudflare 端 Preview session 已删除，也不能反过来断言它会永久残留。每次真实 Remote Dev 运行终态后，必须在 Cloudflare Dashboard → Workers & Pages 对照本次唯一名称 `teamwork-auth-benchmark-<Run ID>-<Run Attempt>-pbkdf2-webcrypto` 做一次存在性核查。若列表中确实出现该精确命名的临时 Worker，只删除本次 Run 的对应项并记录结果；不得用模糊匹配删除其他 Worker。若列表中未显示，记录“Dashboard 未发现对应命名资源”，不要将其包装为平台删除 API 的直接证据。

