# 2026-12-30 Cloudflare Remote KDF 单次授权记录（本轮）

> **状态：已消耗；本轮远程请求已完成，但 Analytics 资源门禁失败关闭。不得 rerun 或复用本次授权/凭据。**

## 授权与绑定

- 用户于 2026-12-30 17:57（北京时间，UTC+8）回复“可以了，继续持续执行”，作为对本轮新 Token / 单次远程测试准备要求的确认。
- 本授权通过当前文件的唯一一次 main push 与提交标记 [remote-kdf-once] 触发；GitHub Actions 使用该 push event 的准确 commit SHA 执行。授权只覆盖该次 push 对应的 remote-auth-benchmark Job，不覆盖后续重跑、其他 SHA、其他算法或生产使用。
- Workflow：.github/workflows/teamwork-poc.yml；Job：remote-auth-benchmark。
- 参数：PBKDF2-HMAC-SHA256，60,000 iterations；每次独立随机 16-byte salt；32-byte derived key。
- 只使用固定合成输入和临时隔离的 Remote Dev Worker；不读取员工真实密码、真实用户数据或生产业务数据。

## 明确排除范围

- 不运行 deploy-phase0；不执行产品 Worker 部署、D1 生产迁移或生产 D1 写入。
- 不绑定生产 D1、KV、R2；不开放 workers.dev、Version Preview URL、自定义域名或产品 Route。
- 不创建真实账号，不修改认证生产配置；WorkerKdfGate 始终 fail closed。
- 仅本次主线 push 标记触发一次。失败后不得自动重跑远程 Job；需要重新测试时必须重新取得用户授权、创建新 Token 并更新授权记录。

## 请求矩阵与通过门槛

- 1 次 cold request；warm requests 为 concurrency 1 / 2 / 5 / 10，每档 30 waves，合计 540 次；总请求数至少 541。
- 所有请求必须成功，HTTP errors = 0；Analytics 必须精确匹配本次临时 Worker、时间窗，sampleInterval = 1。
- CPU P95 ≤ 7,000 μs；CPU max ≤ 10,000 μs；memory P999 ≤ 134,217,728 bytes。
- 任一请求失败、请求数不足、缺失/抽样 Analytics、CPU 或内存超限，均判定失败关闭；不得降低参数或放宽阈值来追求通过。
- 本轮远程测试只评估 Workers 托管环境兼容性、并发行为和资源指标，不构成生产密码存储安全批准。OWASP 的 PBKDF2-HMAC-SHA256 基线为 600,000 iterations；60,000 仅为本轮测试参数，生产仍需独立安全评审和风险接受。

## 凭据处置

- 仅使用新建的专用 Cloudflare Remote Test API Token，通过 GitHub Actions Secret CLOUDFLARE_REMOTE_TEST_API_TOKEN 注入；绝不输出或记录 Token 值。
- Workflow 前置步骤必须确认 Token、Account ID、isolated Wrangler 配置均符合约束；缺失或不合规即 fail closed，不发起 Remote Dev 请求。
- 终态后撤销本轮专用 Cloudflare Token，并删除 GitHub Secret CLOUDFLARE_REMOTE_TEST_API_TOKEN；不得保留供后续复用。

## 本轮执行记录

- 授权时间：2026-12-30 17:57（北京时间）。
- 触发提交 SHA：afaeefac757acaf396b9d7cccd08494e8a9f212e。
- GitHub Actions：[TeamWork POC #133 / Run 52726361370](https://github.com/yitao2/tasks-manager/actions/runs/52726361370)，终态 failure；build-and-test success，remote-auth-benchmark failure，deploy-phase0 skipped。
- Artifact：18230759538。冷请求 1/1 成功；warm concurrency 1/2/5/10 各 30 waves，541/541 HTTP 200、0 失败。
- Analytics Preview query 与 exact-scriptName fallback 均返回空数组。CPU P95/max、memory P999、sampleInterval 无有效样本；整体资源门禁 fail closed。不能据此认定资源超限或资源达标。
- Remote Dev session 已停止。临时 Worker 没有持久化部署，产品部署和 D1 migration 均未运行。
- 本次授权已消耗；旧授权和旧 Token 不可复用。新一轮远程测量必须重新取得单次授权并配置新 Token。


## 新一轮单次授权（2026-12-30，北京时间）

> **状态：已由用户明确授权；仅绑定本节触发的这一次 main push 和一个 `remote-auth-benchmark` Job。不得 rerun。**

### 本轮授权确认

- 用户在本轮对话中明确回复：“可以了，继续持续执行”。本确认作为对一轮新 PBKDF2 60k Cloudflare Remote Dev 合成测量的单次授权；旧 #133 授权和旧 Token 均不复用。
- 本地代码基线：`b1a68c3b082685c94d7dee72af859bbc4dbd9442`，Auth Benchmark #253 [Run 52734215953](https://github.com/yitao2/tasks-manager/actions/runs/52734215953) 20/20 实际步骤 success。触发本节的 marker commit 将把文档授权和这份已通过代码基线一起固定到 GitHub Actions 的 checkout SHA；实际 trigger SHA 以该 Run 的 `head_sha` 为准并在终态补录。
- 唯一触发方式：更新本授权文件并 push 到 `main`，commit message 含 `[remote-kdf-once]`；仅触发 `.github/workflows/teamwork-poc.yml` 的 `remote-auth-benchmark` 条件。`deploy-phase0` 不满足条件，应为 skipped。
- 参数严格固定：PBKDF2-HMAC-SHA256，60,000 iterations，随机 16-byte salt，32-byte output；1 cold + 并发 1/2/5/10 各 30 waves，共 541 次请求。

### 授权范围与禁止事项

- 仅固定合成输入、隔离 Wrangler Remote Dev Worker 和本次 Analytics 查询；不读取真实密码/用户数据，不绑定 D1/KV/R2，不写入生产数据。
- 不部署正式 Worker，不运行 D1 migrations，不开放 workers.dev、Version URL、自定义域名或产品 routes，不创建账号、不改变认证生产配置。
- 资源门槛不变：请求 541/541、0 errors、唯一精确 Worker 行、`sampleInterval=1`、CPU P95 ≤ 7,000 μs、max CPU ≤ 10,000 μs、memory P999 ≤ 134,217,728 bytes。缺样、非唯一维度、错误或超限即 fail closed。
- 使用新的专用 GitHub Actions Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 与 `CLOUDFLARE_ACCOUNT_ID`。Workflow 必须先校验非空、isolated Wrangler 配置、Cloudflare Analytics API 权限；任一不满足则在 Remote Dev 启动前退出。不得读取/输出 Token 明文。
- 本次授权只允许一次 Run，不允许自动重试或人工 rerun。若 preflight、构建或 Remote Dev 发生失败，保留诊断并停止；后续尝试必须再次获得明确单次授权并重新签发 Token。
- 终态后撤销本轮新 Cloudflare Token、删除 GitHub Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN`；不得影响独立 `CLOUDFLARE_D1_API_TOKEN`。该操作需用户在 Cloudflare/GitHub UI 完成，连接器无法管理 Secret。
- 无论本次资源指标如何，60k 低于 OWASP 600k 安全基线，不自动批准生产；`WorkerKdfGate` 始终 fail closed。部署、公网开放、真实员工 UAT、生产 DR 和生产数据写入均不在授权范围内。


## 本地断言修正记录（不构成新远程授权）

- 2026-12-30：Preview Observability 校验器在非法配置下返回 `Preview Observability 只允许 enabled = true`；测试断言已按真实错误契约修正，提交 `aa2dcfab8d956a4b348f28cefc64483e0062143c`。
- 该文档更新只触发本地 `build-and-test`；本次授权已消耗，禁止启动 `remote-auth-benchmark`，禁止复用任何旧 Token/Secret。


## 第二轮单次授权（2026-12-30，北京时间）

> 状态：已消耗，绑定 SHA `489f70bfe2d35a816880807cfc0cf88893216251` 和 POC #137。不得 rerun 或复用本次 Token/Secret。

- 目标 SHA：由本节所在的 `[remote-kdf-once]` commit 固定；不得 rerun 或将授权转移到其它 SHA。
- 使用新建的 GitHub Actions Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 与现有 `CLOUDFLARE_ACCOUNT_ID`；不得复用 #133 旧 Token。工作流 preflight 验证 Token、Account ID、Preview Analytics schema/read 权限与隔离 Wrangler 配置。
- 测试参数：PBKDF2-HMAC-SHA256，60,000 iterations，16-byte CSPRNG salt，32-byte output；cold 1 次 + concurrency 1/2/5/10 各 30 waves，共 541 次。
- Analytics 必须包含唯一 Worker `scriptName`、当前 `previewSlug`、`isPreview=1`、精确时间窗；CPU P95/max、memory P999、sampleInterval 与请求/错误数缺一则 fail closed。
- 本次测试终态后必须撤销新建 Cloudflare Token 并删除 GitHub Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN`；保留独立 D1 Token 与 Account ID。

## 第二轮授权终态回填（POC #137）

- Run [52745699870](https://github.com/yitao2/tasks-manager/actions/runs/52745699870)，触发 SHA `489f70bfe2d35a816880807cfc0cf88893216251`，Artifact 18241150470。
- 541/541 HTTP 200、0 失败；Remote Dev session stopped=true；deploy-phase0 skipped。
- Analytics `workersInvocationsAdaptive` 为空，Preview 与 fallback 均无行；CPU P95/max、memory P999、sampleInterval 无有效数据，资源验收 fail closed。
- Auth Benchmark #254 success；POC #136 本地构建 success，remote/deploy skipped。
- 本轮一次性授权已消耗，不得 rerun。切换到 `wrangler preview` 可能创建持久化 Preview deployment，必须另行授权，不包含在本轮 Remote Dev 授权内。
- 本轮新 Cloudflare Token 需在 Cloudflare Dashboard 撤销，GitHub Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 需删除；保留独立 D1 Token 与 Account ID。用户尚需完成 UI 清理。


## #137 后的官方根因证据与授权边界

Cloudflare 官方文档区分 Remote Dev 临时会话与 Worker Preview deployment：当前 Local Development 文档说明 `wrangler dev --remote` 不提供 deployed Worker identity；Preview Metrics 则由 `wrangler preview` 创建的 Preview deployment 暴露。因此 #137 Analytics 空行与 Remote Dev 的身份模型不匹配相符，不能据此认定 Preview Observability 配置无效。

任何 `wrangler preview` 方案都会创建/更新持久化 Preview deployment，可能生成 workers.dev Preview URL。它不在本次 Remote Dev 单次授权范围内。后续必须另行明确授权，且需先实现并本地验证自动清理脚本；不得复用本轮 Token 或授权。
