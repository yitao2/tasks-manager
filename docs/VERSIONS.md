# Phase 0 版本基线

> 更新时间：2026-12-17  
> 状态：固定版本组合已在 TeamWork 本地 POC #40 完成构建与回归验证；Cloudflare 远程构建/部署尚未验证

## 已验证的版本组合（本地 POC）

根据 `kdcokenny/topcoat-cloudflare` 当前 README、兼容性矩阵和安装指南：

| 组件 | 上游测试/要求版本 | 说明 |
|---|---:|---|
| Topcoat | 0.9.0 | Adapter 0.2.0 锁定此版本，不应直接使用 Topcoat 最新版 |
| topcoat-cloudflare | 0.2.0 | Cloudflare Worker Runtime Adapter |
| worker | 0.8.7 | 启用 `http` feature |
| Rust | 1.98.1 | 上游兼容矩阵列出的版本 |
| Target | wasm32-unknown-unknown | 必须安装 |
| Wrangler | 4.142.0 | 上游锁定版本 |
| Node.js | 22.22.2 或更高兼容版本 | 上游 npm engines 为 `^22.22.2 || ^24.15.0 || >=26.0.0` |
| npm | 12.1.0 | 上游 packageManager 字段 |

**版本兼容结论：** docs.rs 上 Topcoat 当前版本为 0.12.1，但 Adapter 0.2.0 的 workspace 明确将 Topcoat 固定为 0.9.0。TeamWork 已按该组合完成本地 POC 构建与测试（POC #29）；不能单独升级 Topcoat。该结果不代表 Cloudflare 远程构建/部署已经通过。CI 显式使用 npm 12.1.0，而不是 Node 24.15.0 自带的 npm 11.x。

## D1 证据边界

Adapter 仓库包含一个标记为 Experimental 的 D1 示例。该示例：
- 使用 D1 Binding；
- 展示记录增删改查、游标分页和乐观版本冲突；
- 使用未正式发布的 Toasty D1 driver 固定 Git revision；
- 明确没有认证；
- 文档称其为实验性示例。

因此它证明上游存在 D1 集成实验和对应测试，不代表 TeamWork 的认证、事务语义或生产数据一致性已经得到验证。

## 运行时边界

- Workers 执行 Rust Wasm，不是 Linux 原生服务器。
- 所有进入 Worker Wasm 依赖图的 crate 都必须能为目标平台构建。
- 上游兼容矩阵将 SSR、routes、procedures、shards、signals、cookies 和 progressive HTML 列为已测试能力。
- Persistent `connected(cx)`、原生 Tokio WebSocket Server、内建 Tokio SSE keepalive 不受支持。
- D1、KV、R2 和部分执行上下文能力在上游矩阵中标注为本地测试；远程部署行为仍需单独验证。

## 验证来源

- Adapter 仓库：<https://github.com/kdcokenny/topcoat-cloudflare>
- Adapter 兼容矩阵：<https://github.com/kdcokenny/topcoat-cloudflare/blob/main/docs/compatibility.md>
- Adapter 安装指南：<https://github.com/kdcokenny/topcoat-cloudflare/blob/main/packages/adapter/README.md>
- D1 示例：<https://github.com/kdcokenny/topcoat-cloudflare/tree/main/examples/d1>
- Topcoat crate：<https://docs.rs/topcoat/latest/topcoat/>
- Cloudflare Rust 支持：<https://developers.cloudflare.com/workers/languages/rust/>

这些是上游资料核实，不等于 TeamWork POC 已经通过。

## Cloudflare 免费计划约束（2026-12-17 核实）

以下为 Cloudflare 官方文档当前列出的 Free 计划额度，后续应在正式部署前重新核实：

| 项目 | 免费额度 | 对 TeamWork 的影响 |
|---|---:|---|
| Worker 请求 | 100,000 次/天 | 20–100 人的内部系统初期通常有余量；需按活跃用户与页面请求量估算 |
| Worker CPU 时间 | 10 ms/请求 | **主要风险**：官方说明较重的 SSR、认证和大请求解析可能达到 10–20 ms；必须测量实际首页、列表、登录和写入请求 |
| Worker 内存 | 128 MB/Isolate | 需避免在请求中缓存大量任务或完整查询结果 |
| Worker 子请求 | 50 次/请求 | D1、KV、外部 Fetch 等均需计入；应减少每请求数据库往返 |
| D1 数据库数量 | 10 个/账户 | 单一 TeamWork 数据库足够 |
| D1 单库容量 | 500 MB | 初期足够，但需控制审计记录、附件元数据和历史数据增长 |
| D1 账户总存储 | 5 GB | 多库合计上限 |
| D1 行读取 | 5,000,000 行/天 | 未索引查询会按扫描行数计量；列表查询必须设计索引和分页 |
| D1 行写入 | 100,000 行/天 | INSERT、UPDATE、DELETE 均计入；批量更新需估算写入行数 |
| D1 每次 Worker 调用查询数 | 50 次 | `batch()` 整体计为一次查询调用；应避免 N+1 查询 |
| D1 单条 SQL 参数 | 100 个 | 单次语句参数数量上限 |
| D1 单库并发 | 单线程执行 | 同一数据库查询排队；过载时会返回错误，需测试并发写入和重试策略 |

### 工程判断

1. 免费额度对 20–100 人的内部任务管理系统在请求量和存储量上看起来可行，但这只是容量初筛，不是生产可行性结论。
2. 10 ms Worker CPU 是当前最重要的验证门槛。SSR + Session 校验 + D1 查询组合必须在真实 Worker CPU 指标中测量；不能用本地墙钟时间代替 CPU 时间。
3. 列表接口必须分页并建立匹配索引；禁止无边界全表扫描。任务统计优先使用有范围的聚合查询，必要时再考虑预计算。
4. 每个 HTTP 请求应控制 D1 查询往返次数；能安全组合的语句使用 Batch，但必须单独验证批处理失败语义。
5. 免费计划超出 D1 每日行读取或写入额度后，当天后续查询会失败，数据不会因此丢失；应用需要提供明确错误处理与运营监控。
6. 当前不建议为 20–100 人规模提前引入多数据库分片。先使用单库、索引、分页、合理查询和数据归档；只有实测出现吞吐或容量瓶颈后再评估拆分。

### 官方来源

- Workers 平台限制：<https://developers.cloudflare.com/workers/platform/limits/>
- Workers 定价与免费额度（含 D1 行读写）：<https://developers.cloudflare.com/workers/platform/pricing/>
- D1 限制与单库并发模型：<https://developers.cloudflare.com/d1/platform/limits/>
- D1 免费额度超限行为：<https://developers.cloudflare.com/changelog/post/2026-09-01-d1-free-tier-limit-enforcement/>


## D1 备份与恢复能力核实（2026-12-17）

- Wrangler 支持 `wrangler d1 export <NAME> --remote --output=<FILE>` 导出数据库 SQL。
- 可使用 `wrangler d1 execute <NAME> --remote --file=<FILE>` 将 SQL 文件导入目标数据库。
- D1 Time Travel 可按时间戳或 bookmark 恢复；Workers Free 的保留窗口为 7 天，Workers Paid 为 30 天。
- Time Travel 恢复会覆盖数据库当前状态，执行前必须先做独立备份。
- `worker 0.8.7` 虽提供 `D1Database::dump()`，但 Cloudflare 当前官方文档标注该 API 仅适用于 Alpha 期间创建的数据库，不应将其作为新建 TeamWork 数据库的备份路径。
- D1 导出期间会阻塞该数据库的其他请求；应安排在低峰期，并监控导出持续时间。
- SQL 导出/导入中的数值会受 JavaScript Number 约 52-bit 安全整数精度限制；不要把超过安全范围的高精度整数作为 D1 数值字段往返传输。需要更大范围时使用 TEXT 编码。
- TeamWork 备份基线：定期使用 Wrangler SQL export，备份文件保存到独立且受访问控制的存储；恢复演练导入隔离数据库并校验表结构、记录数及关键字段。不能把包含真实员工数据的备份提交到公开 GitHub。

官方资料：
- Wrangler D1 命令：<https://developers.cloudflare.com/workers/wrangler/commands/d1/>
- D1 导入导出：<https://developers.cloudflare.com/d1/best-practices/import-export-data/>
- D1 Time Travel：<https://developers.cloudflare.com/d1/reference/time-travel/>
- D1 Worker API（dump 限制）：<https://developers.cloudflare.com/d1/worker-api/d1-database/>


## R2 免费额度与启用条件（2026-12-17）

R2 Standard 当前包含每月免费额度：

- 存储：10 GB-month
- Class A 操作：每月 100 万次
- Class B 操作：每月 1,000 万次
- Internet egress：免费

但 R2 并非创建 Cloudflare 账号后自动可用。官方启用流程要求添加 R2 subscription 并完成 checkout；即使预期只使用免费额度，也可能需要账户具备已验证邮箱、账单资料和付款方式。因此不能把 R2 当作“无需任何账单条件”的零预算前提。

TeamWork 决策：
1. Phase 0 不启用 R2，不创建 Bucket。
2. 第一版附件功能暂缓，避免引入额外账单开通条件。
3. 若未来需要附件或自动异地备份，再由用户确认账户能否启用 R2，并在明确授权后创建 Bucket。
4. 不能把备份文件存入公开 GitHub 仓库。

官方资料：
- R2 定价与免费额度：<https://developers.cloudflare.com/r2/pricing/>
- R2 启用流程：<https://developers.cloudflare.com/r2/get-started/>
- Cloudflare 订阅激活条件：<https://developers.cloudflare.com/changelog/post/2026-11-25-activate-pay-as-you-go-cli-mcp/>

## 2026-12-17 Adapter 维护状态补充

- Topcoat 官方仓库当前最新 Release：v0.12.1（2026-11-10）；README 仍标记 early-stage / experimental。
- Topcoat Cloudflare Adapter：0.2.0；GitHub 仓库创建于 2026-09-28，最后一次 push 为 2026-09-28；当前固定 commit 为 `6aa6b0f6c5a9ab989af8818d7cc2d4586388abc3`。
- Adapter 兼容矩阵只验证 Topcoat 0.9.0；Topcoat 0.12.0 存在基础 API 重构，不能直接升级。
- Adapter 明确不支持 persistent connected rendering、原生 Topcoat WebSocket server 和内建 Tokio SSE keepalive；D1/KV/R2 标记为 local-tested。
- 工程判断：当前组合已通过 TeamWork 本地 CI 的 Rust/Wasm、SSR、D1、Session 测试，但 Adapter 维护活跃度和远程行为仍是生产风险。不得将 POC 通过视为长期兼容承诺。

参考：
- Topcoat Releases：<https://github.com/tokio-rs/topcoat/releases>
- Adapter Repository：<https://github.com/kdcokenny/topcoat-cloudflare>
- Adapter Compatibility：<https://github.com/kdcokenny/topcoat-cloudflare/blob/6aa6b0f6c5a9ab989af8818d7cc2d4586388abc3/docs/compatibility.md>

### Adapter 固定 commit 的上游 CI 证据

固定 commit `6aa6b0f6c5a9ab989af8818d7cc2d4586388abc3` 的 GitHub Checks 均为 success（2026-09-28）：

- `check`：通过；上游工作流执行 format/lint/typecheck、单元测试、Playwright HTTP/浏览器集成测试、smoke tests、starter dry-run 和 `npm audit --audit-level=high`。
- `consumer (22.23.3)`：通过。
- `consumer (24.21.0)`：通过。
- `Workers Builds: topcoat-cloudflare-starter`：通过。

这证明固定版本在上游当时的 CI 环境中通过了其测试集；不代表 TeamWork 的业务代码、D1 远程行为或之后的 Topcoat 新版本兼容性已经验证。

## TeamWork 浏览器验收工具

- Playwright：`1.66.0`（仅 CI 开发依赖，不进入 Worker 运行时）。
- 浏览器：Playwright 管理的 Chromium，由 CI 执行 `npx playwright install --with-deps chromium` 安装。
- 用途：验证真实浏览器表单交互、Cookie 安全属性及 Session 用户隔离；不引入 Vue、React 等前端框架。

## CI 工具链安全与运行时基线（2026-12-17）

- GitHub Actions：`actions/checkout@v7.0.1`、`actions/setup-node@v7.2.0`、`actions/upload-artifact@v7.0.2)，均使用 Node 24 runtime。
- Node.js：24.15.0；npm：12.1.0。
- npm audit：0 vulnerabilities（POC #27/#28）。
- npm overrides：`sharp 0.35.5`、`undici 7.30.4`、`ws 8.23.0)，用于修复 Wrangler 4.142.0 / Miniflare 工具链的高危传递依赖，同时保持 Adapter 0.2.0 的精确 Wrangler peer 约束。
- RustSec：`cargo-audit 0.23.0)。POC #28 扫描 210 个 crate，无漏洞；有一条 `chrono 0.4.46` 未维护 warning（RUSTSEC-2026-0543），由 `worker 0.8.7` 引入，当前无 fixed upgrade，见 DEC-0016。
- 上游 Adapter 构建仍会在安装 `worker-build 0.8.7` 时报告其自身 Cargo.lock 中的 yanked 依赖；这不属于 TeamWork POC Cargo.lock，见 DEC-0012。


## 2026-12-17 上游版本复核（Run #29 后）

- TeamWork POC 最新完整回归：Run #29，Node.js 24.15.0 环境下全部步骤成功。
- Topcoat 官方最新 Release 为 v0.12.1（2026-11-10）；仓库在 2026-12-08 仍有性能、CLI bundling 和 `view!` 列表 key 等提交，说明 Topcoat 本体仍在活跃开发。v0.12.0 对 Context、Router 和宏基础 API 进行了重构，v0.12.1 增加 OpenAPI 能力。当前 Adapter workspace 仍精确依赖 Topcoat 0.9.0，因此不能直接替换版本。
- Cloudflare workers-rs 已发布 v0.9.0（2026-11-11），而 Adapter workspace 仍精确锁定 worker 0.8.7。Adapter 内部 Runtime/Env 类型依赖 worker 0.8.7；TeamWork 不能只升级自身 worker crate，否则可能产生两套不兼容的 Worker 类型。
- Adapter 仓库 API 元数据显示：仓库创建于 2026-09-28，最后 push 为 2026-09-28；截至本次检查为 2 stars、0 forks、0 open issues，未归档。npm peerDependencies 精确要求 Wrangler 4.142.0；Rust workspace 精确要求 Topcoat 0.9.0 与 worker 0.8.7。上述指标仅作为维护活跃度的弱信号，不能单独代表代码质量。
- 当前决策：保持已验证的 Topcoat 0.9.0 + Adapter 0.2.0 + worker 0.8.7 组合；不直接升级。后续应在独立兼容性实验中验证 Adapter fork 是否可同时升级 Topcoat 0.12.1 与 worker 0.9.0，再决定生产路线。
- CI 依赖安装已改为 `npm ci`，Run #30 全量回归通过。Node.js 24.15.0 自带 npm 11.12.1；Run #31 已显式验证 npm 12.1.0，确保 Node/npm 版本基线一致。

上游资料：
- Topcoat v0.12.1：<https://github.com/tokio-rs/topcoat/releases/tag/v0.12.1>
- workers-rs v0.9.0：<https://github.com/cloudflare/workers-rs/releases/tag/v0.9.0>
- Adapter workspace Cargo.toml：<https://github.com/kdcokenny/topcoat-cloudflare/blob/6aa6b0f6c5a9ab989af8818d7cc2d4586388abc3/Cargo.toml>



## TeamWork 远程 D1 绑定策略

- Wrangler 4.142.0 的项目远程配置要求明确绑定 `database_id`；TeamWork 采用更严格的工程约束：不依赖 Wrangler 自动预配，不允许部署脚本隐式创建 D1。
- Phase 0 D1 `teamwork-phase0-poc` 已由用户创建，UUID 已配置在 `wrangler.jsonc` 的 `env.phase0.d1_databases[0].database_id`。该 UUID 是资源标识，不是访问凭据。
- 部署脚本先校验 UUID 格式，再执行 `wrangler d1 info` 和远程 migrations；数据库不存在、权限不足或迁移失败时中止，不执行 Worker 部署。
- 本地 CI 不调用远程 D1 API；当前远程 D1 的实际存在性和远程行为尚未由本地 CI 验证。
- 官方配置说明：https://developers.cloudflare.com/workers/wrangler/configuration/
- D1 创建说明：https://developers.cloudflare.com/d1/get-started/

## 2026-12-24 正式 Worker npm 依赖基线

- 正式 Worker 使用 Node.js 24.15.0、npm 12.1.0，与已验证的认证 POC 工具链保持一致。
- Wrangler 固定 4.142.0，Topcoat Cloudflare Adapter 固定 0.2.0；依赖覆盖固定为 `sharp 0.35.5`、`undici 7.30.4`、`ws 8.23.0`，对应认证 POC 已通过的高危传递依赖修复。
- 正式 Worker CI 生成 npm package-lock（首次用于 bootstrap artifact），使用 `npm ci` 安装并执行 `npm audit --audit-level=high`。首个审计成功后，将 CI artifact 中的 lockfile 提交入仓库，后续不再动态生成。


## 2026-12-24 正式产品 Rust 依赖审计

- Product Core 和正式 Worker CI 均安装锁定版本 `cargo-audit 0.23.0`，分别扫描根 Workspace `Cargo.lock` 与 `crates/task-worker/Cargo.lock`。
- RustSec 告警按漏洞/未维护/无修复版本分别记录；已知 `chrono 0.4.46` 未维护告警来自 worker 0.8.7，当前无 fixed upgrade，不因未维护提示擅自升级 Worker/Adapter 的固定兼容组合。
