## 2026-12-31 当前上线状态（覆盖下方历史快照）

**目标是部署到 Cloudflare 免费资源上并达到可供需求方使用的状态。** M5 的 22 项人工旅程安排在生产上线后，由需求方验收和反馈，不作为项目方上线前置条件；自动化、安全和生产运维门禁仍须通过。

- MD5 认证与依赖修复已推送到 `main`。2026-12-31 在 `crates/task-worker` 执行锁定依赖安装和 `npm run build` 成功，release Wasm 与 Topcoat Worker bundle 均生成。此项不代表 Cloudflare 远程部署验证。
- **认证实现已按系统所有者决定切换为带随机 16-byte salt 的 MD5。** 使用版本化哈希编码与固定长度常量时间比较；MD5 易受离线密码猜测攻击，系统所有者已明确接受该风险。本地 Worker 单测 47/47、release Wasm、隔离 Runtime 与认证链路回归已通过。以上不代表正式 Worker 已部署。
- 本轮重跑前恢复了本机缓存 Playwright 的临时模块解析；该模块没有加入产品依赖。Wrangler 与 Topcoat adapter 版本未升级。
- **npm 依赖审计已清零。** 将锁定覆盖 `ws` 更新至 `8.23.4`，`npm audit --omit=optional --audit-level=high` 报告 0 项漏洞。Wrangler 与 Topcoat adapter 版本未升级。
- **D1 当日账户用量已在 Cloudflare Dashboard 只读核验。** 2026-12-31 页面显示账户总读取 899.44k / 5M、总写入 40.9k / 100k rows/day。[Run #15](https://github.com/yitao2/tasks-manager/actions/runs/52889301404) artifact 的 `d1-capacity-report.json` 明确记录 Harness `total_rows_written=39,910`，不是此前台账误记的 79,820；Artifact `18298624188` 的保留报告现已复核。Dashboard 汇总还包括临时库 migration / schema 操作，且 D1 会计入关联索引写入，因此约 990 rows 与 Run #15 已记录操作相符；旧 artifact 没有逐 migration 写入明细，无法精确拆分该部分。临时容量库已删除。
- **生产 migration ledger 已核对一致。** Run #15 只读确认生产库 `d1_migrations` 存在，仓库 30 项 migration 与生产已应用的 30 项相符，pending/unknown 均为空。此前的 29 项记录已过时。
- **D1 写入额度保护已实现，远程复测当前仍被门禁挡住。** 只读预检 Run [#52913949469](https://github.com/yitao2/tasks-manager/actions/runs/52913949469) 观测账户共 899,437 reads / 40,904 writes；临时容量库 899,230 / 40,904，生产库 207 / 0。完整窗口空结果按零用量处理，9 项预算/汇总测试通过。预测为 4,149,437 reads / 95,904 writes，剩余 4,096 writes，超过测试准入上限，因此后续建库、迁移、seed 均跳过。Run #15 Harness 实际 seed 写入 39,910；另约 994 writes 与建库和 30 项 migration 准备相符，但旧 artifact 无逐迁移写入明细，不能精确拆分。复测已日期限定到 **2027-01-01 00:15 UTC**，先只读预检，只有门禁通过才继续一次容量测量。
- Dashboard 当前 production 数据库行显示 207 reads / 0 writes，POC 数据库显示 0 / 0；已删除临时容量库不在数据库列表中。Cloudflare Insights 文档说明删除的数据库仍计入账户汇总，所以单库列表不能与账户汇总一一对应。Run #15 account-wide 预检在写入开始前返回空窗口，是当时零用量的有效记录。当前同日 40.9k writes 超过 5k 准入门槛，容量测试暂停到下一 UTC 日并重新只读预检。
- **备份恢复本地集成回归已通过。** 真实 Age 加密与 Wrangler 本地 D1 导出/恢复 round-trip、恢复后业务不变量校验均通过；仅使用合成数据和临时本地 store。生产加密备份外部保管、生产恢复演练与回滚仍未完成。
- **正式 Worker 和公开入口尚不存在。** Dashboard 只列出 `teamwork-topcoat-poc-phase0`，没有产品 Worker；账户没有挂载的自定义域名。项目 `wrangler.jsonc` 仍设 `workers_dev=false`、`preview_urls=false`，按 DEC-0018 保持无公网入口。
- **Cloudflare 登录状态已区分核验。** Dashboard 浏览器会话已登录，但 `wrangler whoami` 显示本机 CLI 未认证。Wrangler OAuth 登录申请多产品读写权限；本轮在授权完成前中止登录。部署凭据尚未就绪。
- **部署准备已启动，尚未部署。** 新增 [Cloudflare 首次部署准备 Runbook](CLOUDFLARE-DEPLOY-RUNBOOK.md)，明确目标配置、Secret、D1 额度、备份/恢复、发布与部署后检查门禁。本地 build 与 `wrangler deploy --dry-run` 通过，dry-run 显示 2,774 KiB 发布包和预期 D1/Assets bindings；D1 预算测试 9/9、migration ledger 测试 5/5 通过。Product Worker [Run #52915643431](https://github.com/yitao2/tasks-manager/actions/runs/52915643431) 在 SHA `853d5546` 上 55 项检查全部成功；更新后的 Node 24 action Product Worker [Run #52917165122](https://github.com/yitao2/tasks-manager/actions/runs/52917165122) 在 SHA `eda5cf73` 上终态 success、0 failure、0 annotations。GitHub Secrets 名称只看到 `CLOUDFLARE_ACCOUNT_ID` 和 `CLOUDFLARE_D1_API_TOKEN`，没有 Worker 发布 token；本机 Wrangler 也未认证。Runbook 不授权生产写入、Secret 变更、Worker 上传或入口开放。
- **提交级手动发布门禁已推送但尚未执行部署。** [Runbook](CLOUDFLARE-DEPLOY-RUNBOOK.md) 与 `.github/workflows/deploy-production-worker.yml` 在 SHA `0f10f2ebbbabf9de4d0e043e049b1a8e16f68947`。该工作流要求 main 上精确 SHA、显式单次确认、Product Worker/Core 在同一 SHA 成功、目标 Worker/D1 配置匹配，保持 workers.dev 和 Preview 关闭；只跑 `wrangler deploy`，不运行生产 D1 migrations 或写数据。Product Core [Run #52922540120](https://github.com/yitao2/tasks-manager/actions/runs/52922540120) 16 项检查成功；Product Worker [Run #52922540076](https://github.com/yitao2/tasks-manager/actions/runs/52922540076) 58 项检查成功。默认未确认流程 [Run #52923785521](https://github.com/yitao2/tasks-manager/actions/runs/52923785521) 按预期 skipped，0 steps。发布 token、精确 SHA 的生产部署授权以及后续入口授权仍未就绪。
- **KDF Preview 清理已完成。** [Cleanup Run #3](https://github.com/yitao2/tasks-manager/actions/runs/52889394694) 只针对 Run `52781516662` / Attempt `1`，定向删除步骤和唯一 Worker 不存在验证均成功。
- 上线前还需完成生产备份/恢复及回滚证据、部署配置与必要 Secret、首次管理员初始化、访问入口安全检查和部署后健康/冒烟检查。当前正式 Worker 未部署，公网入口未开放。
- M5 矩阵保留给上线后的需求方试用；未执行项明确保持未执行，不列为当前项目方上线阻塞，也不标记成通过。

## 2026-12-30 D1 Free 额度保护设计（已由 2026-12-31 Run #15 验证）

- Cloudflare Workers Free D1 读取额度为账户级 5,000,000 rows/day，超额后该账户 D1 查询会失败直至次日 UTC 00:00 重置。
- 原 4.2M 单次测试阈值距离 5M 过近，且未纳入账户其他数据库当日用量与 Analytics 延迟；不再沿用。
- 新流程先调用 D1 Insights account-wide databases usage API，检查当天 00:00 UTC 至执行前 5 分钟的全账户 rows_read / rows_written；窗口缺失、API 失败、返回达到 1,000 数据库上限或已观测 rows_read >250,000 / rows_written >5,000 时 fail closed。Cloudflare 仅返回窗口内有用量的数据库，因此完整窗口的空列表按 0 用量计算；最近 5 分钟另有预算预留。Runs 可先使用 workflow_dispatch 的 `quota_preflight_only` 输入只读检查，不创建数据库或写入数据。
- 单次容量 SQL 测试预算降为 2,500,000 rows；额外预留 500,000 rows 覆盖最近 5 分钟 Analytics 延迟及其他并发活动、250,000 rows 覆盖临时库 provision/migration，预估总占用上限 3.5M，至少留 1.5M 账户余量。
- Workflow 同组并发串行；20/50/100 档仍按实际 rows_read + 下一档保守预留准入，无法容纳的档位安全跳过。若账户有其他远程 D1 活动，不得与本轮测试并发。
- 该设计显著降低风险，但 Cloudflare 额度是账户级共享资源，外部并发用量和 Analytics 延迟无法由本仓库完全锁定；不作“绝对零风险”承诺。若预检异常，宁可不测，也不冒险消耗额度。
- 实现已提交 main：预算模块 `fdb879d`、远程预检脚本 `a17fe97`、预算单测 `bb08c42`、Workflow 调整 `0796e67`；Workflow artifact 路径缩进修复 `1f710b1`。Product Worker #873（SHA `bb08c42`）历史上已通过，Run #15 的 D1 budget test 及远程容量运行均通过。
- 中间提交曾触发 D1 Workflow #11–#14；均未创建 Job（jobs 列表为空），没有执行 Cloudflare D1 API 操作。原因是当时 workflow artifact 路径缩进错误，已在 `1f710b1` 修复；当前 D1 workflow 状态为 active。

## 2026-12-31 D1 复测与 Preview 清理终态

- D1 [Run #15](https://github.com/yitao2/tasks-manager/actions/runs/52889301404) 于 2026-12-31 执行并 success。账户级预检检查 UTC 00:00 至 02:45 的窗口，返回 0 个有用量数据库和 0 rows_read，额度日上限按 5,000,000 rows 计算，测试投影预算 3,250,000 rows，预留 1,750,000 rows。
- 预检后 production D1 ledger 只读比较通过：本地 migration SQL 30 项，生产已应用 30 项，pending/unknown 均为空。没有对 production 执行迁移或合成写入。
- 隔离容量测试实读 884,600 rows、Harness 报告 `total_rows_written=39,910` rows，其中合成数据 seed 写入 39,910 rows，20/50 并发档查询均报告 0 writes。20/50 并发档完成且 0 errors。100 并发档因预计再读 3,152,000 rows，会令本次测试投影达到 4,036,600 rows，超出测试自身 2,500,000 rows 预算而跳过。测试报告剩余读取预算 1,615,400 rows。临时 D1 已由 workflow 清理，Artifact `18298624188` 已上传。
- Run #15 版本的账户级预检只聚合读取量，预检在容量库创建和 migrations 运行之前返回空列表。后续当前代码同时检查账户级读写量。Cloudflare Free 写入日限为 100,000 rows；当日 Dashboard 累计 40.9k，高于项目预检 5k 准入阈值。远程 D1 操作暂停到下一 UTC 日重新执行只读预检；若 API 返回完整窗口空列表，则按 0 observed usage 评估，并保留 40k 测试写入预算与 15k 预留。
- KDF Preview 清理 [Run #3](https://github.com/yitao2/tasks-manager/actions/runs/52889394694) 针对 Preview Run `52781516662` / Attempt `1` success。精确 Preview 和 Worker 删除后，Worker 查询返回 404，日志记为 `worker_deleted=verified`。
- 系统所有者明确决定使用 MD5 密码派生。当前工作区已接入带随机盐、版本化格式的实现；Worker 单测、release Wasm、isolated Worker Runtime、认证 HTTP 与完整本地 UI smoke 已通过。MD5 离线猜测风险已记录为所有者接受的风险，正式 Worker 尚未部署。

## 2026-12-30 交付策略变更：取消 M5 人工前置门禁

- **用户明确决定：M5 的 22 项隔离人工验收不再作为交付前置条件，不要求项目方逐项执行；由需求方在交付/试用时直接检查并反馈。** 10 个本地角色窗口不再需要为交付验收保持开启。
- M5 矩阵保留为需求方试用时的参考清单/问题定位材料；状态改为“需求方验收阶段”，不能继续列为项目方交付阻塞，也不能把未执行写成通过。
- 这项调整不豁免自动化 CI、认证安全门禁、D1 远程容量/迁移核验、生产备份恢复与回滚准备、部署授权和部署后冒烟检查。
- 因此当前不能简化为“只剩 KDF Secret 和 D1 两项”：两项是当前明确的远程验证事项；发布前还必须核实生产密码方案是否获准、D1/schema 状态、备份恢复、部署/初始化管理员、访问入口和部署后健康检查。完成状态须有证据后再关闭。

> 本节由 2026-12-30 晚间续做复核写入；旧快照中的 KDF Run、M5 环境状态和“运行中”描述均以本节及后续终态记录为准。

| 项目 | 最新事实 | 当前结论 / 下一动作 |
|---|---|---|
| 主分支 | 产品代码基线为 `e97095cf5e3598756d93b240cdb9e0e48298410a`；其后新增提交均为文档状态同步，未更改运行时代码 | 后续文档/代码修改从该 SHA 继续；每次提交后按改动范围触发 CI。 |
| Product Worker | [Run #870](https://github.com/yitao2/tasks-manager/actions/runs/52769819313)，SHA `afa326151327bc0e051c4a0be0e792446bb366bf`，终态 success；56 个实际步骤成功、0 failure；cargo-audit 安装步骤因缓存 skipped，审计主体实际通过 | 当前产品自动化基线成功；不因纯文档状态同步重复全量产品 CI。 |
| Auth Benchmark POC | [Run #315](https://github.com/yitao2/tasks-manager/actions/runs/52772905807)，SHA `e97095cf5e3598756d93b240cdb9e0e48298410a`，终态 success | 本地/隔离 Harness 通过；不能替代真实 Cloudflare Preview 的 CPU/内存测量。 |
| PBKDF2 Preview | [Run #8](https://github.com/yitao2/tasks-manager/actions/runs/52774547485)，终态 failure；Job 在 `Verify Cloudflare credentials and Preview config` 失败，缺少 Secret `CLOUDFLARE_PREVIEW_TEST_API_TOKEN` | Preview 未创建、541 请求矩阵和 Analytics 均未执行。需用户在 GitHub Actions Secrets 配置该名称的新专用 Token 后，才可重新执行已授权的一次性 Preview 测量；不得复用旧 `CLOUDFLARE_REMOTE_TEST_API_TOKEN`。 |
| D1 远程容量 | [Run #9](https://github.com/yitao2/tasks-manager/actions/runs/52769819400) 与 [Run #10](https://github.com/yitao2/tasks-manager/actions/runs/52771405970) 均由 push 触发且 Job skipped；工作流条件要求专用 marker、显式 workflow_dispatch 确认或 2026-12-31 指定 schedule | 这是安全触发条件正常拦截，不是 D1 harness 失败。改为 2026-12-31 08:15（北京时间）先做账户级 D1 Insights 预检；单次测试硬预算 2.5M rows，失败即不创建临时库。 |
| M5 环境 | 用户已报告 WSL Ubuntu 26.04.1、Rust/Cargo 1.98.1、Node 24.15.0/npm 12.1.0、Playwright 1.66.0、Chromium 1259、Wrangler 4.142.0；Worker build 成功，M5 smoke 已应用本地迁移并启动角色浏览器窗口 | 环境准备基本关闭；22 项人工旅程仍需逐项操作和留证。先确认本地仓库同步最新 main，再从已启动的本地会话按矩阵批量执行。 |

### 当前并行执行队列

- **A（认证非 KDF）**：保持已通过的 Session Cookie、账号枚举、禁用/归档、改密事务和 fail-closed 自动化基线；只补 backlog 中尚未有证据的非 KDF 用例，不重跑已关闭项。真实密码成功路径继续受 KDF 门禁阻塞。
- **B（组织/RBAC）**：自动化主干已通过；将经理/主管/组长/成员、跨 Team/Project 正负向操作并入 M5 的 22 项人工矩阵，不重复跑已通过的 RBAC 自动化。
- **C（统计/数据）**：本地 SQL/时区/Scope 与输出一致性已通过；整理远程容量预算和结果复核材料，等待 12 月 31 日 08:15 定时运行。真实匿名样本双人复算继续列为授权阻塞。
- **D（M5）**：将 22 项本地隔离用例按 UI/认证、组织/账号、任务/协作/通知、报表/管理员/运维四组批量执行；每个 ID 单独记状态和证据。3 项真实员工/样本/生产灾备不混入本地验收。
- **交付文档**：并行检查管理员指南、员工快速开始、部署/回滚、FAQ/事故手册与当前实际能力的一致性；不得把未部署、KDF fail-closed 或未演练的生产 DR 写成已可用。

### 真实阻塞（2026-12-30 历史快照）

1. KDF Preview 清理与任何新测量均需核实专用 Secret 和准确 run-scoped 操作授权；不要在聊天中发送 Token 明文。
2. D1 原定 schedule 已过且无可见 run；不得复用旧单次授权。

# TeamWork 项目状态历史快照（2026-12-30）

> 最后更新：2026-12-30 21:43（北京时间，UTC+8）。后续每次续做先读本文件和下方列出的最新 Actions，不再从头扫描长计划。发生新的提交、Run 终态或验收结果时，必须同步更新本文件与对应专项台账。

## 当前主线

- Repository：`yitao2/tasks-manager`
- Branch：`main`
- PBKDF2 60,000 次候选参数：Product Worker #868 [Run 52710350640](https://github.com/yitao2/tasks-manager/actions/runs/52710350640)、Auth Benchmark #248 [Run 52716309393](https://github.com/yitao2/tasks-manager/actions/runs/52716309393) 与最新本地门禁 Auth Benchmark #253 [Run 52734215953](https://github.com/yitao2/tasks-manager/actions/runs/52734215953) 均终态 success；#253 在 SHA `b1a68c3b082685c94d7dee72af859bbc4dbd9442` 上 20 个实际步骤全部通过，含配置白名单/重复根键、Analytics validator、失败 Harness、Wasm 构建和本地 Web Crypto Smoke。Cloudflare Remote KDF #133 [Run 52726361370](https://github.com/yitao2/tasks-manager/actions/runs/52726361370) 仍只有 541/541 HTTP 200；Analytics 空样本使 CPU/内存门禁未通过。新一轮 60k 隔离测量已由本轮用户答复单次授权，随本次 main push 运行；旧 #133 不得重跑或复用 Token。WorkerKdfGate 保持 fail closed。
- 当前目标：尽快完成 V1 生产门禁，部署给需求方小范围试用；不在第一版阶段继续扩大 UI/功能范围。

## A/B/C/D 进度

| 工作线 | 当前判断 | 已有证据 | 未完成事项 |
|---|---|---|---|
| A — 认证与账号 | 非 KDF 自动化主干通过；PBKDF2 60k 本地验证通过，托管 HTTP 请求成功但资源指标尚未测得 | Product Worker #868、Auth Benchmark #248/#253、Remote KDF #133 请求矩阵 541/541 HTTP 200 | 新一轮单次 Remote Dev 测量已获得授权并由本次 main push 触发；OWASP 600k 安全基线差异仍需独立评审；WorkerKdfGate fail closed |
| B — 组织与 RBAC | 自动化实现/验收主干已通过 | Product Worker #863 覆盖逐级账号、Team/Project 生命周期、Scope 角色、代理、禁用/归档与原子回滚 | M5 手工检查移至生产上线后需求方试用；冻结的 BLK-035/037 不重开 |
| C — 统计与数据 | 本地验收通过；本轮远程容量 schedule 未见运行记录 | Product Core #654 统计 SQL 物化优化通过；历史生产 D1 状态记载 29 项迁移 | 新授权后做账户额度预检和生产 ledger 只读对照；仓库当前 30 个迁移文件 |
| D — 需求方验收 | M5 22 项人工验收不再阻塞项目方上线 | 矩阵保留为生产上线后需求方试用检查参考；未执行项保持未执行 | 上线后收集需求方反馈并分类处理 |

**口径：** CI、自动化浏览器 smoke、一次性浏览器窗口启动均不能替代人工 UAT；项目方不再将 22 项人工 UAT 作为上线前置条件。

## 当前运行中的远程/专项工作

| 工作 | 最新 Run | 当前状态 | 已通过步骤 / 失败情况 | 下一动作 |
|---|---|---|---|---|
| 远程 D1 Schema + 容量 | [Run #6](https://github.com/yitao2/tasks-manager/actions/runs/52674947238)，SHA `5bf50c09` | 历史 schema 运行成功、容量因读取额度超限失败；2026-12-31 08:15 schedule 无可见 run | 历史记录称生产迁移 29 项；当前仓库有 30 个 migration SQL 文件 | 取得新的单次授权后再次预检；只读对照生产 ledger，临时库单独测量并清理 |
| PBKDF2 60k Cloudflare 兼容性与性能测试 | 历史 #133/#137 请求矩阵完成但 Analytics 无样本；生产门禁仍关闭 | 最新 Auth Benchmark #52875170300 本地/隔离成功；Preview `52781516662` / Attempt `1` 清理仍待准确核实 | 新远程 Preview 测量需要新授权/Secret，60k 不构成生产安全批准 |
| 历史 Remote KDF #129 | [TeamWork POC #129](https://github.com/yitao2/tasks-manager/actions/runs/52676195741)，旧 SHA `fb9f8901` | 历史失败记录 | Argon2id 并发 10 出现 46/300 HTTP 503；PBKDF2 旧冷请求 500 无响应体 | 仅作为历史证据，不再重跑 Argon2id |
| 产品主干自动化基线 | [Product Core #654](https://github.com/yitao2/tasks-manager/actions/runs/52676502311) / [Product Worker #863](https://github.com/yitao2/tasks-manager/actions/runs/52677470912) | 已通过 | Core 16/16；Worker 56 个实际步骤成功、0 失败；本地 D1 restore、SSR/Chromium、PBKDF2 runtime、RBAC/归档、fresh migrations/ledger 均通过 | 不重复全量 CI；仅对受影响代码跑定向回归 |
## 远程 D1 当前事实

- Cloudflare D1 专用 Secret：`CLOUDFLARE_D1_API_TOKEN`；Account ID 复用 `CLOUDFLARE_ACCOUNT_ID`。D1 凭据与 KDF 凭据独立。Remote KDF #133 的一次性专用 Token 已完成远程请求并随 session 结束；Cloudflare Token 撤销和 GitHub Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 删除尚未取得完成证据，须人工清理；不影响 D1 Token。
- `teamwork-production` 预检发现原先只有 Cloudflare 内部表 `_cf_KV`，没有用户业务表；当前 #52674947238 已成功应用产品正式 29 项 migrations。
- 容量数据库按 Run ID + Attempt 唯一命名，只写合成数据；本轮写入按列数动态分块，单条 SQL 绑定参数不超过 D1 100 参数限制。
- 当前容量测试是 D1 REST SQL query-plane 基准，不等同 Worker HTTP 端到端延迟；最终必须与 Workers CPU/内存和 API 端到端指标结合分析。
- 远程容量验证完成后只清理本轮创建的临时容量库；生产库不注入合成业务数据。

## 生产部署剩余门禁

1. **KDF 与认证：** #133 的 541/541 请求成功但 Analytics 无样本；Preview Observability、previewSlug validator 与 Worker-name 重复根键夹具现已由 Auth Benchmark #253 全绿验证。新一轮 60k 单次远程测量已对当前 main marker push 授权，等待 workflow preflight、请求矩阵和资源 Analytics；任何缺样仍 fail closed。60k 低于 OWASP 600k 基线，未获生产批准，WorkerKdfGate 继续 fail closed。
2. **D1：** 远程容量和 Free 额度分析；生产 Schema ledger/数据完整性核对；生产导出与恢复路径验证。
3. **DR：** D1 Time Travel、独立 Age 加密备份介质、远程恢复演练和 RPO/RTO 证据。当前只完成本地 Age/Wrangler 恢复，未完成生产灾备。
4. **部署/入口：** 指定准确 SHA、Worker 环境绑定/Secrets、部署和回滚检查、HTTPS 外网入口与访问安全验证。当前正式产品 Worker 尚未部署，公网入口未开放。
5. **试用：** 真实员工试用必须等待认证、数据、灾备、部署和入口门禁通过；真实匿名统计样本需业务负责人授权并由第二人复算。

## 本轮授权边界

D1：用户已明确授权本轮隔离合成容量复测，使用独立 `CLOUDFLARE_D1_API_TOKEN`，计划时间为北京时间 2026-12-31 08:15；该授权不包含部署或生产写入。KDF：#133 一次性授权和旧 Token 已消耗，不得重跑/复用；用户在本轮对话中再次明确回复“可以了，继续持续执行”，已授权当前 main marker push 对应的一次 PBKDF2 60k 隔离 Remote Dev 测量。该次仅使用新 `CLOUDFLARE_REMOTE_TEST_API_TOKEN` Secret，workflow preflight 必须验证 Secret、Account ID 和 Analytics 权限；本次远程授权不包含部署、公网开放、真实数据写入、灾备或 UAT。

## 接下来按此顺序执行

1. **KDF 本地门禁与诊断：** Auth Benchmark #253、#254 均 success；POC #136 build-and-test success，remote/deploy skipped。新授权 POC #137（Run 52745699870，SHA `489f70bfe2d35a816880807cfc0cf88893216251`）已终态：541/541 HTTP 200、0 失败，Remote Dev session stopped；Preview 与 fallback Analytics 仍为空，资源验收 fail closed；deploy skipped。
2. **并行人工项：** 操作者按 `docs/M5-ISOLATED-UAT-MATRIX.md` 将 22 项本地隔离旅程分组执行；每项单独记录角色、步骤、预期/实际、通过/失败和脱敏证据。10 个窗口已启动不等于 22 项通过。
3. **定时远程项：** 北京时间 2026-12-31 08:15 先执行 D1 账户级额度预检，通过后才启动一次性容量复测；只对 Run/Attempt 临时数据库写入合成数据，生产库只核对 migration ledger；2.5M rows 测试硬上限 + 账户级预检。
4. **KDF 60k 资源指标：** #133、#137 两轮 541/541 HTTP 200 均无 Analytics invocation rows。#137 已启用 Preview Observability 仍为空；不能继续推断是开关遗漏。Remote Dev 临时会话与 Workers Preview Metrics 的关联机制待查；改用 `wrangler preview` 可能创建持久化 Preview deployment，不在已消耗授权范围内，须另行批准。CPU/内存资源门禁仍未通过。
5. **之后的发布门禁：** 完成生产备份/恢复和 RPO/RTO 准备、部署 Secret 预检、准确 SHA 发布评审；全部必要门禁通过后再部署给需求方试用。
## 后续状态维护规则

- 只把本文件视为“现在做到哪里”的快速事实入口；完整需求/WBS 以 `PRODUCT-DEVELOPMENT-PLAN.md` 为准，授权/技术阻塞以 `EXECUTION-BLOCKERS.md` 为准，具体测试矩阵以各专项文档为准。
- 每完成一项、每次 Run 进入终态、每次发现失败或用户完成本地人工验收，都更新本文件及对应专项文档，并记录准确 SHA、Run URL、结论和下一动作。
- 后续会话先读取本文件，再只读取它指向的当前 Run/专项段落。除非有代码/计划冲突、状态缺失或新失败，不全量扫描历史长文档。

## 2026-12-30 远程门禁最新结果

- D1 Run [#52674947238](https://github.com/yitao2/tasks-manager/actions/runs/52674947238) 已完成：生产库 `teamwork-production` 29 项 Migration 成功，Schema 已在 Cloudflare 远程 D1 建立；容量库测试报告 Artifact `18208298722`。20/50 并发样本已取得，100 并发未执行；本轮累计读取 5,147,660 rows，超过 Workers Free 日限额。临时容量数据库已删除，生产库数据保留。下一轮不早于 2026-12-31 00:00 UTC。
- 远程 D1 新 harness 改为 800 tasks、每虚拟用户每档只执行一条查询，三类 SQL 均衡分配，每档启动前预留读取预算，保护阈值 4.2M rows。普通 push 不再触发 D1 远程工作流。
- Auth Benchmark #234 [Run 52674549704](https://github.com/yitao2/tasks-manager/actions/runs/52674549704) 和后续本地诊断回归 #236 均已通过；真实 Remote KDF #129 已终态失败，具体 CPU / HTTP / Analytics 证据见下方终态记录。用户已删除 KDF Token，不得复用旧授权。
- Cloudflare Workers Free D1 本次核验额度：5M rows read/day、100k rows written/day；每日 00:00 UTC（北京时间 08:00）重置。官方说明超额后 D1 查询会被拒绝，直到重置；已存储数据不受影响。

## 2026-12-30 生产 D1 binding 与 C 线优化

- 正式生产库 `teamwork-production` UUID `73222b38-7445-4f24-bff1-be63128ec719` 的 29 项 migrations 已通过；`crates/task-worker/wrangler.jsonc` 已将 DB binding 从本地占位 ID 对齐到该生产库。仅准备部署配置，不代表 Worker 已部署；`workers_dev=false` / `preview_urls=false` 仍关闭。
- 首轮 D1 统计查询每次 rows_read：personal metrics 38,586，team metrics 34,593（1,000 合成任务）。已对重复引用的统计 CTE 加 `AS MATERIALIZED`；下一轮 Core/Worker CI 验证结果一致性，本地容量结果与下一 UTC 窗口远程 D1 复测共同判断是否保留优化。

## 2026-12-30 统计 SQL 物化优化实测（Product Core #52676502311）

- 当前优化代码 SHA：`f72272cb74228b79ffcb335da5fc382245231fc6`；Product Core Run [#52676502311](https://github.com/yitao2/tasks-manager/actions/runs/52676502311) 终态 success。Analytics Artifact `18209873399`。
- 相对上一份 Core baseline Artifact `18107268004`（优化前），新 Artifact `18209873399` 的统计 P95：
  - Small：personal -45.6%，Team -46.9%，Project -43.7%。
  - Target：personal -51.1%，Team -52.4%，Project -52.8%。
  - Stress：personal -58.1%，Team -61.2%，Project -64.4%。
  - History：personal -60.5%，Team -66.0%，Project -66.9%。
- 新 EXPLAIN 显示 personal/Team/Project metrics 的 `visible_tasks`、`period_events`、`latest_block_events`、`current_blocked` 进入 MATERIALIZE 路径；查询输出与 Core 容量/Workspace 检查通过。
- 该结果是本地合成 SQLite，不能替代 Cloudflare D1 `rows_read`/Worker CPU 证据。下一次远程 D1 复测需在 2026-12-31 00:00 UTC 额度重置后完成，使用已修复的一请求/虚拟用户预算模型。

## 2026-12-30 最新同 SHA 产品回归

- Product Core [#52676502311](https://github.com/yitao2/tasks-manager/actions/runs/52676502311)，SHA `f72272cb`：终态 success；Rust fmt、workspace tests、Clippy、SQL transaction tests 和 analytics benchmark 均通过，上传 Artifact `18209873399`。
- Product Worker #863 [Run 52677470912](https://github.com/yitao2/tasks-manager/actions/runs/52677470912)，SHA `6d0cba1e`：终态 success，56 个实际步骤成功、0 失败。
- Auth Benchmark #236 [Run 52680782543](https://github.com/yitao2/tasks-manager/actions/runs/52680782543)，SHA `46b935d4`：16 个实际检查步骤全部成功、0 失败，包括 Worker Wasm build 和本地 Wrangler PBKDF2 smoke。
- Remote KDF #129 [Run 52676195741](https://github.com/yitao2/tasks-manager/actions/runs/52676195741)，SHA `fb9f8901`：终态 failure；Argon2id concurrency=10 有 46 次 CPU time limit 相关 HTTP 503，PBKDF2 cold request HTTP 500，Analytics Preview 未取得指标。用户已删除 KDF Token，未部署。
- 正式 Worker Wrangler binding 已指向 `teamwork-production` 的 UUID `73222b38-7445-4f24-bff1-be63128ec719`；`workers_dev=false`、`preview_urls=false` 保持不变，未部署。

## 2026-12-30 Worker CI 恢复测试兼容性修复

- Product Worker [#52676502386](https://github.com/yitao2/tasks-manager/actions/runs/52676502386)，SHA `f72272cb`：正式 Wasm/隔离 feature build、Clippy、native tests 和真实 Age 主备份恢复已通过；在第二条 local restore fixture 失败。
- 根因：`test-restore-d1-wrangler-local.sh` 将 `teamwork-local` 写死，但正式 `wrangler.jsonc` 的 DB binding 现为 `teamwork-production`。不是生产 D1 故障，也没有远程写入。
- 已改为从 `wrangler.jsonc` 动态读取 DB binding 名称，用在本地 manifest / restore / query；Wrangler D1 命令仍全部带 `--local`。触发 Worker-only 回归；不重复 Core，也不执行远程 D1。

## 2026-12-30 部署 Secret 预检

- 当前已源码确认的正式 Worker Secret：`AUTH_RATE_LIMIT_HMAC_KEY`，用于登录限流身份的 HMAC-SHA256 摘要。生产代码要求 UTF-8 bytes 长度至少 32；缺失或过短会返回不可用并 fail closed。
- 正式部署准备阶段需为生产 Worker 单独生成至少 32 字节随机值，并通过 `wrangler secret put AUTH_RATE_LIMIT_HMAC_KEY`（在受控终端交互输入或安全 stdin）配置。不得把值写入 Git、日志、聊天，也不得复用 Cloudflare 管理 API Token。
- 当前不创建/修改该生产 Secret；生产 Worker 尚未部署，需等准确 SHA 的部署授权与发布门禁。其他认证成功路径仍受 WorkerKdfGate 阻断。

## 2026-12-30 Product Worker #863 终态

- Product Worker [#52677470912](https://github.com/yitao2/tasks-manager/actions/runs/52677470912)，SHA `6d0cba1e03024243e8e2857fae146a451cc41e08`：终态 success，56 个实际步骤成功、0 失败。包括正式 Worker Wasm/Clippy/native tests、KDF diagnostics/helper、真实 Age + Wrangler local D1 备份恢复、修复后的 `test-restore-d1-wrangler-local.sh`、Topcoat SSR/assets、PBKDF2 candidate runtime、Team/Project 归档回滚、改密审计、上海日期/Scope analytics、fresh D1 migrations 和 ledger。
- 修复的恢复用例现在从 `wrangler.jsonc` 动态读取 `DB` binding 的 `database_name`；restore/import/query 全部使用 `--local`。因此生产 binding 指向 `teamwork-production` 不再让本地恢复夹具引用过期的 `teamwork-local` 名称。
- 生产 Worker 仍未部署；`workers_dev=false` 和 `preview_urls=false` 仍保持关闭。

- KDF TeamWork POC [#129 / Run 52676195741](https://github.com/yitao2/tasks-manager/actions/runs/52676195741)，授权 SHA `fb9f8901ca1d113a6919757a0859b373c2ab0e2a`：前置 build-and-test 23 个实际步骤全部 success；remote-auth-benchmark 的 Secret/授权/隔离配置检查、Analytics Run 过滤及 Linux/Rust prerequisites、worker-build 安装均通过；当前在 Build isolated benchmark Worker。实际 Remote Dev 请求矩阵和 Workers Analytics 尚未启动。deploy-phase0 明确 skipped。


## 2026-12-30 续做状态复核（旧快照说明）

- 本节此前记录的 main `5a247b5a` 状态已被当前文件顶部的 A/B/C/D 快照、Auth Benchmark #236 终态、D1 北京时间排期和 KDF #129 终态诊断取代。后续续做以顶部当前状态为准；本节不再保留旧的“Analytics 收尾中”或“Worker CI 运行中”状态。

## D1 容量复测已安排

- 当前 D1 日读取额度已超 5M，2026-12-30 00:00 UTC 前停止远程查询。
- 已配置日期限定 GitHub Actions schedule：2026-12-31 08:05（北京时间，UTC+8；对应 00:05 UTC）启动本轮已授权的容量复测；只在 2026-12-31 事件放行。工作流第一步仍检查 quota reset 已发生，D1 harness 保护阈值 4.2M rows。
- 此 commit 本身不会触发远程 D1；常规 push 也不会触发。容量库仍为一次性隔离合成数据，生产库仅核查 Migration Ledger。


## 2026-12-30 KDF #129 终态诊断与后续处理

- [Run #52676195741](https://github.com/yitao2/tasks-manager/actions/runs/52676195741) 已终态 failure。Token、权限、isolated Worker build、Analytics schema/read preflight 均通过，问题发生在真实 Remote Dev 请求。
- Argon2id：19 MiB / t=2 / p=1，共 541 次请求；concurrency=1 为 30/30 成功，2 为 60/60 成功，5 为 150/150 成功，10 为 254/300 成功（46 次 HTTP 503）。Wrangler 日志明确记录 `Worker exceeded CPU time limit`。此参数不能直接放行到 Workers Free 生产环境。
- PBKDF2-WebCrypto：cold request HTTP 500（约 522 ms），没有进入并发矩阵。该次 runner 没有归档 response body，根因未证实。独立 Node WebCrypto 参考向量正确，不等于 Remote Worker 路径通过。
- Analytics：`isPreview=1` 精确查询连续未找到本次 Worker 行，因此没有 CPU P95 / memory P999 证据。后续同一 KDF Workflow 已增加精确 `scriptName` + 时间窗的无 Preview 过滤回退，并给 GraphQL curl 添加连接/总超时和有限重试。
- 后续 runner 将在 cold HTTP 非 200 时，把响应体前 240 个可打印字符写入合成报告。不会降低 KDF 参数或关闭 fail-closed。
- 单独创建的只读 Analytics reconciliation workflow 两次均未生成任何 Job（Run #52680317124 / #52680427593），未执行 Cloudflare API 请求；该实验 workflow、marker 和脚本已从 main 清除，后续复核统一纳入正式 KDF workflow。
- 本次 Run 已结束；完成临时 Preview 资源核查后，撤销本轮 KDF Token 并删除 GitHub Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN`。下一次真正 Remote Dev 需要新的、绑定新 SHA 的单次授权。


## 2026-12-30 统一时区与 KDF 凭据状态

- 本项目之后所有排期、用户可见时间、验收窗口统一使用**北京时间（UTC+8）**。Cloudflare D1 quota reset 的 UTC 原始时刻为 00:00，对应北京时间 08:00。
- 远程 D1 一次性容量复测的 Cron 是 2026-12-31 00:05 UTC，对应 **2026-12-31 08:05 北京时间**。
- 用户已确认删除 KDF 一次性 Token / GitHub Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN`。Auth Benchmark #236 只运行本地 CI，不会调用 Cloudflare Remote Dev。


## 2026-12-30 Auth Benchmark #236 终态

- [Run #52680782543](https://github.com/yitao2/tasks-manager/actions/runs/52680782543)，执行 SHA `46b935d4c268d44d341801164149a3c20ccca9d9`：16 个实际检查步骤全部 success、0 failure。
- Rust fmt/native tests、Wasm Clippy、Rust/npm audit、PBKDF2 Node 参考向量、Remote Dev 失败/进程清理 harness、Worker Wasm build、本地 Wrangler Workers Web Crypto PBKDF2 smoke 均通过。
- 本轮只验证本地构建与本地 Worker Runtime，不读取 Cloudflare Remote Dev，不需要 KDF Token；生产 KDF 仍未批准，WorkerKdfGate 继续 fail closed。


## 2026-12-30 KDF 候选决策更新（当前有效）

- 用户明确决定放弃 Argon2id；本轮测试工作因子为 PBKDF2-HMAC-SHA256 60,000 iterations、独立随机 16-byte salt、32-byte output。OWASP 600,000 次仍是安全基线；60,000 次仅用于兼容性/性能测试，不因 Product Worker Candidate Runtime 通过而批准生产。
- PBKDF2-only 代码改造已完成本地原始验收；远程 Remote KDF #130 已证实 100,000 次迭代上限，原计划 541 请求矩阵被冷请求失败保护正确阻止。#239/#240 补充上限错误分类和回归断言。
- 本次改造后的 Auth Benchmark CI 尚待运行。它仅为本地/隔离验证，不需要 KDF Token；CI 通过前不启动 Remote Dev。
- 旧 Remote Run #129 的 PBKDF2 cold HTTP 500 根因仍未证实；新 runner 将采集响应体片段。Analytics exact-scriptName fallback 已有实现，但必须在新远程运行验证。
- 旧 KDF Token 已删除。远程 PBKDF2 测试需要新的准确 main SHA、单次明确授权和新专用 Token；不包含部署、D1、公开 URL、真实账号或生产凭据。
- WorkerKdfGate 继续 fail closed；Argon2id 历史 CPU 超限只保留审计，不再作为当前工作队列任务。


## 2026-12-30 PBKDF2-only Auth Benchmark #238 终态

- [Auth Benchmark #238](https://github.com/yitao2/tasks-manager/actions/runs/52695403743)，代码 SHA `0f6cb45c2719556b0a0ef07be49fa3b4f51de0c1`：终态 success，17 个实际检查步骤全部通过、0 失败。
- 通过项：Cargo locked metadata、Argon2id/scrypt 活动依赖/路由清除断言、Rustfmt/native tests、Wasm Clippy、Rust/npm dependency audit、PBKDF2 固定向量、Worker-name allowlist、Analytics 严格指标 validator、541 请求 Remote Dev 失败 harness、Worker Wasm build、本地 Wrangler Workers Web Crypto PBKDF2 smoke。
- #237 [Run 52694982970](https://github.com/yitao2/tasks-manager/actions/runs/52694982970) 对 PBKDF2-only 首轮代码也全量 success；#238 是加入旧算法清理与 Worker-name/Analytics 单测后的扩展验收。
- 最新 main 在启动前实时核验 GitHub `main` HEAD，并将完整 SHA 写入当次授权信息 在 #238 之后只追加文档校准，未改变 POC、远程 workflow 或 Auth Benchmark 代码。
- 本地/隔离回归不调用 Cloudflare Remote Dev；#130 已取得根因证据但没有 CPU/内存资源样本。此次 KDF 授权已消耗，一次性 Token 需要撤销并删除 Secret；不得再次尝试相同的 Web Crypto 600,000 路径。WorkerKdfGate 保持 fail closed。


## 2026-12-30 Auth Benchmark #239 诊断回归终态

- [Run #239](https://github.com/yitao2/tasks-manager/actions/runs/52702705230)，SHA `8e7e2a80120d708cc5bbc25630d461dc88892ef4`：终态 success，所有 17 个实际步骤成功。
- Rust lock graph / retired candidate absence / fmt + native tests / Wasm Clippy / worker-build / npm install / cargo-audit / Rust+NPM audit / PBKDF2 vector / Worker-name + Analytics tests / Remote Dev diagnostics / Wasm build / local Workers Web Crypto smoke 均通过。
- 新增错误模拟确认：Cloudflare 响应 `iteration counts above 100000 are not supported (requested 600000)` 时只发起一条 cold request，报告分类为 `workers_pbkdf2_iteration_cap`，记载 max=100000/requested=600000/warm_matrix=not_started，并验证 Remote Dev 进程组清理。
- 原有 541 请求成功 Stub、HTTP 503 warm failures、Wrangler exit 37、启动超时、日志脱敏和进程组清理均通过。
- [Run #240](https://github.com/yitao2/tasks-manager/actions/runs/52702787166) 对修正后的换行格式在执行中；该 Run 通过后再关闭本轮回归。



## 2026-12-30 Remote PBKDF2 #130 根因确认

- [TeamWork - Rust Worker and D1 POC #130](https://github.com/yitao2/tasks-manager/actions/runs/52698985563)，Run ID `52698985563`，main SHA `2840ed37f6b5155ccd5748cb0af8067462edaad3`，终态 failure。
- `build-and-test` 全部步骤 success；远程 token/账户校验、Analytics schema/read preflight、PBKDF2 Wasm build 均通过；`deploy-phase0` skipped。
- Remote Dev 冷请求 HTTP 500 的归档响应正文：`NotSupportedError: Pbkdf2 failed: iteration counts above 100000 are not supported (requested 600000)`。确认根因为 Cloudflare Workers 运行时 PBKDF2 iteration cap，而非 Secret 缺失或 10ms CPU 超限。541 请求矩阵未启动。
- Analytics 精确 Worker 查询返回空数组；本轮没有可用于 CPU/内存验收的样本。Runner 归档显示本地 Wrangler 进程组已停止。Artifact: `auth-benchmark-remote-dev-report`（ID `18220437024`）。
- 历史决策（已被用户 2026-12-30 明确覆盖）：当时坚持 PBKDF2-HMAC-SHA256 600,000 iterations、不降工作因子。当前本轮测试参数已调整为 60,000；该值低于 OWASP 600,000 次安全基线，仍须独立生产安全评估/风险批准。
- 本地 Wrangler smoke 只能证明本地运行时；不能代替托管 Workers 的真实兼容性检查。WorkerKdfGate 继续 fail closed。
- 本次一次性测试已结束，不再复用 Token/授权。撤销 Cloudflare 专用 API Token，并从 GitHub Actions 删除 `CLOUDFLARE_REMOTE_TEST_API_TOKEN`；保留独立的 `CLOUDFLARE_D1_API_TOKEN` 与部署 Secret。


## 2026-12-30 Remote KDF #133 终态

- [TeamWork POC #133](https://github.com/yitao2/tasks-manager/actions/runs/52726361370)，触发 SHA afaeefac757acaf396b9d7cccd08494e8a9f212e，终态 failure；build-and-test success、remote-auth-benchmark failure、deploy-phase0 skipped。
- PBKDF2-HMAC-SHA256 / 60,000 iterations / output 32 bytes：cold request 1/1 成功；warm concurrency 1/2/5/10 各 30 waves，540/540 成功；累计 541/541 HTTP 200，失败 0。Artifact 18230759538。
- Preview Analytics 精确 Worker 查询与 fallback 查询均返回 workersInvocationsAdaptive: []，无 CPU P95/max、memory P999 和 sampleInterval 证据；因此资源验收失败关闭，不代表已证实 CPU/内存超限。Remote Dev session 已停止，产品部署未执行。
- 高概率配置原因：当时 POC Wrangler 文件未显式启用 Preview Observability。Cloudflare 文档说明 Preview Observability 在 previews 配置中独立启用；Preview Metrics 通过 workersInvocationsAdaptive 与 isPreview: 1 查询，并提供 scriptName、previewSlug、status 维度。该原因仍待下一次授权运行验证。
- 修复已提交 653927236587c0886a59da93103340f73ee3506c：只增加 [previews.observability] enabled=true，严格限制其它 section/bindings；GraphQL 和 validator 增加必需 previewSlug 字段。测试断言修正提交 80dc2682c860cde13b13c666737092f0f9dd1c5a。Auth Benchmark #249/#250 本地验证中。
- 本轮一次性授权已消耗；不可 rerun，也不可复用当前 Cloudflare Token 或 GitHub Secret。复测需新的单次授权、新 Token、最新 SHA。WorkerKdfGate 继续 fail closed。


## 2026-12-30 Auth Benchmark #253 与新一轮单次远程授权

- Auth Benchmark #253 [Run 52734215953](https://github.com/yitao2/tasks-manager/actions/runs/52734215953)，SHA `b1a68c3b082685c94d7dee72af859bbc4dbd9442`：20 个实际步骤全部 success。Rust 锁图、旧候选移除检查、fmt/native tests、Wasm Clippy/build、Rust/npm audit、PBKDF2 固定向量、Worker-name/Preview 配置白名单、Analytics validator、Remote Dev 诊断失败 Harness 和本地 Wrangler Web Crypto smoke 均通过。
- #249/#250 失败原因为测试夹具把重复 `name` 放在 `[previews.observability]` section 内，先触发了 Preview 配置校验；#251 是中间修复提交产生的 JS SyntaxError。最终通过在 TOML 根 section 复制 `name` 键修复，#253 已验证。它们不是 PBKDF2 Runtime 或产品认证代码失败。
- 最新 main 当前已包含后续 M5 文档提交；#253 的本地 KDF 代码基线保持一致。本轮用户最新明确答复“可以了，继续持续执行”授权一轮新的 60k Remote Dev 合成测量。授权绑定本次 `REMOTE-KDF-ONE-TIME-AUTHORIZATION` marker push 的精确 commit SHA；只允许一个 `remote-auth-benchmark` Job，不允许 rerun。
- 运行前检查新专用 `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 和 `CLOUDFLARE_ACCOUNT_ID`；权限/API preflight 不通过则必须在 Remote Dev 启动前退出。该次不部署 Worker、不运行生产 D1 migration、不开放公网 URL/Route、不写真实数据。`deploy-phase0` 应 skipped。
- #133 的旧 541/541 请求与空 Analytics 保留为历史证据，禁止重跑/复用旧 Token。当前生产 KDF 未批准，`WorkerKdfGate` 保持 fail closed。


## 2026-12-30 Remote KDF #137 终态

- [POC #137 / Run 52745699870](https://github.com/yitao2/tasks-manager/actions/runs/52745699870)，触发 SHA `489f70bfe2d35a816880807cfc0cf88893216251`；build-and-test success，remote-auth-benchmark failure，deploy-phase0 skipped。
- Artifact 18241150470：PBKDF2-HMAC-SHA256 60,000 iterations，cold 1 + warm concurrency 1/2/5/10 各 30 waves；总计 541/541 HTTP 200、0 失败；Remote Dev session stopped=true。
- Preview Analytics 查询（isPreview=1）与 exact-scriptName/time-window fallback 均返回 `workersInvocationsAdaptive: []`。CPU P95/max、memory P999、sampleInterval 均无样本；整体 fail closed。请求成功不能替代资源门禁。
- Preview Observability 已在 Wrangler config 显式开启，但仍无 Preview Metrics 行；不再将“未开启开关”作为已证实根因。
- Cloudflare 文档区分 `wrangler dev --remote` 临时 Remote Dev 与 `wrangler preview` 创建/更新 Worker Preview deployment。后者可能创建持久化 Preview 资源；本轮授权只覆盖 Remote Dev，禁止未经新授权切换模式。
- Auth Benchmark #254 success；POC #136 build-and-test success，remote/deploy skipped。WorkerKdfGate 继续 fail closed。


### Remote KDF Analytics 根因校准（2026-12-30）

Cloudflare 官方 Local Development 文档将 `wrangler dev --remote` 描述为临时远程开发会话；Workers Previews 官方文档则明确 Metrics 属于 Preview deployment。官方 Local Development 当前文档还说明 Remote development 不提供 deployed Worker identity。因此 #133/#137 的空 `workersInvocationsAdaptive` 与 Remote Dev 无已部署 Worker identity 相符，不能只靠 `[previews.observability]` 修复。若要取得 Preview Metrics，需转为 `wrangler preview` 创建正式的 Preview deployment；这会创建持久化 Preview 资源并可能暴露 URL，必须先取得新的明确授权及确定 URL/清理边界。参考：https://developers.cloudflare.com/workers/local-development/、https://developers.cloudflare.com/workers/previews/test-and-debug/、https://developers.cloudflare.com/workers/previews/。


## 2026-12-30 Worker Preview Harness 本地实现进展

- Remote KDF #133/#137 两轮 Remote Dev 请求矩阵均 541/541 HTTP 200、0 请求失败，但 Preview Analytics 没有 invocation rows；CPU P95/max、memory P999、sampleInterval 均无样本，资源门禁仍 fail closed。
- 已进一步明确测量模式：Remote Dev 临时开发会话无法提供本轮所需 deployed Worker identity；Preview Metrics 需要 Worker Preview deployment。
- 已在 main 加入 Preview 专用配置 `poc/auth-benchmark/wrangler.preview.toml`，启用 Preview Observability，Worker 路由支持 `BENCHMARK_REQUIRE_AUTH=true` + Secret `BENCHMARK_BEARER_TOKEN`；缺 secret 返回 503，无/错误 Bearer 返回 401。
- 已加入 Preview 配置严格白名单校验、生命周期 Harness（唯一 Worker/Preview name、随机 256-bit Bearer、541 请求、Preview delete + URL 不可访问验证）、精确 Preview Analytics 查询/slug 校验，以及手动 workflow `.github/workflows/preview-kdf-benchmark.yml`。该 workflow 的 `confirm_preview_test` 默认 false；不会因 push 自动创建 Preview。
- 旧 Remote Dev KDF Job 和 marker push trigger 已从 `.github/workflows/teamwork-poc.yml` 退役，避免重复运行错误测量模式。
- Auth Benchmark #281 [Run 52764672933](https://github.com/yitao2/tasks-manager/actions/runs/52764672933) 正在等待 Runner；本地测试覆盖配置、创建/secret 失败清理、Bearer、541 请求、Analytics 空数据/精确 slug。
- 尚未创建真实 Preview，也没有新的 Cloudflare 远程动作。真实 Preview 会产生临时公开 workers.dev Preview URL（Worker 端由随机 Bearer 保护），需用户对准确 SHA 另行明确单次授权。
- 第二轮 Remote KDF 专用 Token/Secret 仍需用户手动撤销/删除；保留 D1 Token 和 Account ID。WorkerKdfGate 继续 fail closed。


## 2026-12-30 Preview URL 删除残留风险补充

Cloudflare issue #15945（closed as duplicate）及关联 open issue #73 报告 Preview delete 成功后部分 workers.dev alias 仍服务旧 deployment。Preview Harness 因此增加 1-hour Bearer hard expiry、secret delete、Preview delete、唯一 Worker delete 和 URL 404/410 验证。若仍有 URL 残留，Job 失败；旧 deployment 到期返回 503。真实 Preview 尚未获本轮授权，不会自动创建。


### Preview 凭据隔离

新手动 Preview 工作流只读取 `CLOUDFLARE_PREVIEW_TEST_API_TOKEN`，不读取旧 Remote Dev Secret。#137 Token/Secret 不得复用；真实 Preview 运行前需新建专用 Token。

## 2026-12-30 21:43（北京时间）Preview Harness 与 KDF 当前终态校准

- Remote KDF #133/#137：各自 541/541 HTTP 200、0 请求失败；Preview Analytics 均为空，CPU P95/max、memory P999、sampleInterval 没有有效数据，资源门禁 fail closed。两轮授权已消耗，禁止 rerun/复用 Token。
- Preview Harness 已实现：独立 wrangler.preview.toml、严格配置白名单、无 Secret 503、错误 Bearer 401、随机 256-bit Secret、1 小时硬过期、541 请求矩阵、Preview slug Analytics、Secret revoke、Preview/唯一 Worker 删除和 URL 验证。真实 Preview 尚未创建。
- Analytics query 已从 dimensions { datetime scriptName previewSlug status } 改为 dimensions { scriptName previewSlug status }，避免时间桶拆分导致 validator 无法聚合；修复提交 9e8ee0007e24be34c99e46c2aaef2defa79b0796。
- Auth Benchmark #295 Run 52766091160 在旧 SHA 失败：Preview config test 对含注释配置做了 no-op 字符串替换。fixture 修复提交 d9270c2847e698bcc121c0b4d2a7076b5c3f8d0a。#305 Run 52767008494（SHA 3fc1fdb7）确认仍在该旧 fixture 失败；当前 SHA bc344661bc09b197836d16c65db0b468c56ee64e 的 #311 Run 52768084039 正在执行，包含修复后的 fixture、Analytics 聚合和 Preview cleanup 修复。
- 旧 Remote KDF 专用 Token 与 GitHub Secret CLOUDFLARE_REMOTE_TEST_API_TOKEN 仍需用户手动撤销/删除；新 Preview Token CLOUDFLARE_PREVIEW_TEST_API_TOKEN 尚未创建。保留独立 D1 Token 和 Account ID。
- 没有创建真实 Preview、没有公开临时 URL、没有执行 Preview 远程请求。真实 Preview 需要单独明确授权，授权必须覆盖公开 workers.dev URL、1 小时有效期、Secret/Preview/Worker 清理和残留风险。
- WorkerKdfGate 继续 fail closed。PBKDF2 60k 是测试参数，低于 OWASP 600k 基线，不是生产批准。


## 2026-12-30 D1 容量复测生产库权限收紧

- 明早北京时间 08:05 的 D1 容量工作流已进一步收紧：production D1 仅只读检查 sqlite_schema 与 d1_migrations 完整文件名集合；不再创建 production 数据库、不运行 production migrations、不写入生产数据。
- 只有 Run ID + Attempt 唯一的临时容量库执行 migrations、合成数据注入和 20/50/100 用户查询；预算仍为 4.2M rows_read，失败后只删除本轮创建的容量库。
- 新增 migration ledger 比较器和单测，覆盖完全一致、缺失、未知及重复 migration 名称；CI 需通过后才允许定时容量工作流执行。


## 2026-12-30（北京时间，UTC+8） 最新 CI 与权限边界回写

- 当前 main SHA：04bd828cdea6fa170629f0a9c9da267a330bc7df。
- Auth Benchmark #311/#312 为历史失败：#311 是旧 Preview config fixture no-op；#312 是旧 Preview cleanup 测试的命令断言未匹配 Wrangler 版本字符串。#313（Run 52770045382，SHA 2a79fb7de9512213cafa557713bd6e48b57739a6）正在执行，包含 fixture、Analytics 聚合、Preview cleanup 断言修复，以及 Preview auth config 缺失/false 时 fail-closed 的 Rust 代码和单测。尚未终态，不得写为通过。
- Product Worker #870（Run 52769819313，SHA afa326151327bc0e051c4a0be0e792446bb366bf）正在执行；已通过 Rust fmt、Wasm check、Clippy、native tests、D1 rows_read budget test、production migration ledger 比较器 5 项单测、KDF harness 前置项，当前在 Playwright Chromium 安装步骤。
- D1 容量复测代码已改为：production DB 只读查询 schema 和 d1_migrations 文件名集合，不创建 production DB、不运行 production migrations、不写生产数据；只有本轮唯一临时容量库执行 migrations、合成数据和清理。提交 afa32615；移除 production migrations 工作流步骤提交 6003026b；手动 workflow_dispatch 需 main + confirm_capacity_test=true 提交 04bd828c。
- D1 workflow push 事件 #9 因无 [remote-d1-once] 标记而 skipped，没有远程 D1 操作。定时任务仍为 2026-12-31 00:05 UTC / 北京时间 08:05；4.2M rows_read 预算不变。
- Preview 真实 deployment 尚未创建，未创建新 Preview Token，未产生公开临时 URL。真实运行必须另行明确授权；Remote Dev 两轮旧授权不得复用。
- WorkerKdfGate 继续 fail closed；PBKDF2 60k 仍为测试参数，不是生产安全批准。旧 CLOUDFLARE_REMOTE_TEST_API_TOKEN 撤销与 GitHub Secret 删除仍待用户留证；新 CLOUDFLARE_PREVIEW_TEST_API_TOKEN 尚未创建。
