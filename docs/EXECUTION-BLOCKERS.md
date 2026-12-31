## 2026-12-31 上线门禁当前校准

目标为 Cloudflare 免费资源上线。项目方上线前必须关闭安全、数据和部署门禁；M5 22 项人工旅程已移到生产上线后的需求方验收阶段，不再阻塞项目方交付。

| 项目 | 当前状态 | 下一步 |
|---|---|---|
| 生产认证链路 | **代码与完整本地回归通过，尚未部署**。按系统所有者明确决定，使用带随机 16-byte salt 的版本化 MD5 摘要，离线猜测风险由所有者接受。提交基线 `b6746e76` 的 MD5 实现及本轮全量 `ui-smoke.sh` 均通过，覆盖账号创建、初始登录、重置、首次改密与浏览器 UI。 | 发布材料持续披露 MD5 风险。生产备份/恢复、部署配置与入口、管理员初始化和部署后验证仍待完成。 |
| npm 依赖审计 | **通过**。更新 `ws` 锁定覆盖至 `8.23.4`，本地 `npm audit --omit=optional --audit-level=high` 为 0 项漏洞。 | 后续依赖变更继续运行锁定安装和 audit。 |
| KDF Preview | **清理完成，性能证据仍不足**。Cleanup [Run #3](https://github.com/yitao2/tasks-manager/actions/runs/52889394694) 对 Run `52781516662` / Attempt `1` 删除精确 Preview/Worker，404 验证成功。 | 该历史资源清理关闭。任何新 Preview 测量需独立授权和专用凭据，不把旧测量计为生产认证通过。 |
| D1 容量与 Schema ledger | **Schema ledger 已核对，当前日额度门禁会拒绝容量测试**。[Run #15](https://github.com/yitao2/tasks-manager/actions/runs/52889301404) 的 SHA `2ec60439` 只预检读取量；artifact 报告 Harness `total_rows_written=39,910`，旧台账里的 79,820 是误记。容量库在 seed 前执行了 30 项 migrations；Dashboard 当日总写入 40.9k，Cloudflare 账户汇总包括 migration/索引操作和已删除数据库，数字量级与 Run #15 操作一致，但旧 artifact 无法精确拆出 migration writes。当前代码对完整窗口空结果按 0 用量处理，测试写入预算 40k、预留 15k；D1 budget/aggregation tests 9 项通过。 | 2026-12-31 当日 40.9k writes 高于 5k 准入阈值，禁止当日复测。下一 UTC 日先运行只读 quota-preflight-only，只有完整账户窗口与读写预算均通过后才运行一次容量测试。生产 ledger 无需补迁移。 |
| 生产备份/恢复 | **本地真实集成 round-trip 通过，生产灾备未完成**。真实 Age 加密、Wrangler 本地 D1 导出/恢复和恢复后业务不变量校验通过，使用合成数据与临时本地 store。 | 准备生产加密备份的独立保管、生产恢复和回滚证据，再按授权执行。 |
| 正式部署与入口 | **未部署，CLI 凭据未就绪**。Dashboard 只列出 POC Worker，无产品 Worker；自定义域名列表为空，产品配置的 `workers_dev` 与 Preview URL 均关闭。本机 `wrangler whoami` 返回未认证，`wrangler login` 默认请求多产品读写 OAuth scope，本轮未完成授权。 | 需求方需提供最小权限部署 Token，或明确批准该 Wrangler OAuth scope。发布前继续核实 Secret、管理员初始化、入口与访问策略、部署/回滚和部署后 smoke。 |
| M5 需求方验收 | **上线后进行**。22 项隔离人工旅程不再是项目方上线前置门禁。 | 上线后由需求方试用并反馈；未执行项继续标为未执行。 |

## 2026-12-31 部署准备更新

- 本地正式 Worker build 在 `crates/task-worker` 通过：`npm run build` 完成 release Wasm 与 Topcoat Worker bundle。
- `npx --no-install wrangler deploy --dry-run` 通过，报告 2,774 KiB（gzip 874 KiB），包含预期 D1 和 Assets bindings；dry-run 明确退出，没有上传 Worker。D1 预算/聚合测试 9/9、migration ledger 测试 5/5 通过。
- Wrangler 只读身份检查 `npx --no-install wrangler whoami` 返回未认证。Dashboard 登录状态不能替代 Wrangler/Actions 部署凭据。
- GitHub Actions Secret 名称只看到 `CLOUDFLARE_ACCOUNT_ID` 与 `CLOUDFLARE_D1_API_TOKEN`，没有 Worker 发布 token。Wrangler 发布到尚不存在的 Worker 需要 Workers 产品级 Admin，后续更新可收敛到 Worker-scoped Editor；绑定现有 D1 不要求直接 D1 权限。Wrangler OAuth 不提供细粒度权限。
- Product Worker 验收 [Run #52915643431](https://github.com/yitao2/tasks-manager/actions/runs/52915643431) 在精确 SHA `853d5546` 成功，55 项检查全部通过，耗时 10 分 29 秒。该次运行产生 Node 20 action runtime 弃用告警，已将 checkout/setup-node 更新为仓库内已验证使用的 Node 24 兼容 action SHA。复核 Run [#52917165122](https://github.com/yitao2/tasks-manager/actions/runs/52917165122) 在 SHA `eda5cf73` 成功，59 steps、0 failure、0 annotations，替换版本已通过完整 Worker CI。
- D1 Run [#52913949469](https://github.com/yitao2/tasks-manager/actions/runs/52913949469) 在账户级额度预检拒绝后续动作，未 provision 临时库、未运行 migration、未 seed。依据用户“先确保不耗尽每日免费额度，再重测”的范围，已把下一次日期限定 schedule 准备为 2027-01-01 00:15 UTC；额度门禁不通过时仍不会写入。范围见 `docs/D1-REMOTE-CAPACITY-ONE-TIME-AUTHORIZATION-2027-01-01.md`。
- D1 Workflow push run [#52917724614](https://github.com/yitao2/tasks-manager/actions/runs/52917724614) 的 `remote-d1` Job 按条件 skipped，0 steps；没有 D1 API 调用。下一次 D1 远程容量窗口只安排在 2027-01-01 00:15 UTC。
- 只读 D1 预检 [Run #52913949469](https://github.com/yitao2/tasks-manager/actions/runs/52913949469) 观测 899,437 reads / 40,904 writes；容量测试 gate 拒绝，数据库创建、迁移和 seed 均跳过。2027-01-01 UTC 重置后先重跑只读预检。
- 首次部署 Runbook 已建立于 `docs/CLOUDFLARE-DEPLOY-RUNBOOK.md`。当前仍待部署凭据、入口选择、生产 Secret、加密备份外部保管、生产恢复/回滚演练、首次管理员初始化和部署后 smoke。
- 当前没有实施 Cloudflare 生产写操作。正式 Worker 上传、生产 D1 migration、Secret 修改和公网入口开放均需要后续分阶段确认与对应授权。

本节覆盖下方同主题的旧时间表、待执行队列和 M5 前置验收描述。所有远程资源操作继续按准确目标和单次授权执行。

## 2026-12-31 本轮 D1 复测和 Preview 清理终态

- [D1 Run #15](https://github.com/yitao2/tasks-manager/actions/runs/52889301404) success。账户级读取预检返回空数据库列表、0 rows_read，读取预算投影 3,250,000，读取余量 1,750,000。该工作流没有账户级 rows_written 预检。
- 生产 `teamwork-production` 只读核对通过，仓库与生产均为 30 项 migration，pending/unknown 均为空。容量只在 Run/Attempt 临时 D1 上测量并清理。
- 20/50 并发档读取 884,600 rows，均 0 errors，Harness artifact 报告写入 39,910 rows（seed 写入 39,910，查询 writes 为 0）。100 并发档按读取预算保护跳过，若执行会增加保守预留 3,152,000 rows，使本轮投影读量达到 4,036,600 rows。Artifact `18298624188` 记录最终报告，剩余读取预算 1,615,400 rows。
- 预检返回空 `databases` 样本，不能单独视为账户级读写用量已完整呈现。Run #15 工作流没有查询账户 rows_written。由于 D1 Free 写入上限为 100,000 rows/day，Harness 自身报告 39,910 rows，Dashboard 显示 40.9k，约 990 rows 差额无法由现存 artifact 归属。后续远程操作暂停，等待有数据的账户级用量观测，并保留当前测试写入预算门槛。
- KDF Preview Cleanup [Run #3](https://github.com/yitao2/tasks-manager/actions/runs/52889394694) success。指定 Preview 与 Worker 删除完成，Worker API 查询 404，清理项关闭。
- 系统所有者决定使用 MD5，代码和完整本地认证回归现已通过。MD5 离线猜测风险由所有者接受并继续披露；正式 Worker 部署与生产上线验证尚未完成。

## 2026-12-30 D1 Free 额度保护加固（当前有效）

- Workers Free D1 读取额度是**账户级 5,000,000 rows/day**，并非单个数据库独享；达到上限后账户 D1 查询会失败至次日 UTC 00:00。
- 原 4.2M 测试预算过于接近账户上限，已废弃。新测试先用 D1 Insights account-wide usage API 核对当天已用读写量；API 失败、统计窗口不完整、返回数据库数达到 1,000 上限，或已观测读量超过 250,000 / 写量超过 5,000 rows 时 fail closed。Cloudflare 说明 API 列表只包括窗口内有用量的数据库，因此完整窗口的空列表按零用量计算；workflow_dispatch 支持只读预检，跳过数据库创建与写入。
- 测试 SQL 的单次运行预算降为 2,500,000 rows；另保留 500,000 rows 应对 Analytics 延迟/其他活动、250,000 rows 应对临时库创建与 migration，预计至少保留 1,500,000 rows 的账户余量。
- 单次 schedule 调整为 2026-12-31 08:15 北京时间（00:15 UTC），给每日重置和 Analytics ingestion 留出时间。预检不通过时不会创建临时库或执行容量 SQL。
- Cloudflare 账户额度是共享的，外部并发用量仍不可由 GitHub Workflow 锁定；测试窗口不得同时运行其他远程 D1 查询。任何预检不确定性均以跳过测试为准。

## 2026-12-30 交付策略变更：M5 不再阻塞交付

用户已明确决定：取消 M5 22 项隔离人工验收作为项目方交付前置门禁，交付后由需求方直接检查。故原 `BLK-M5-22` **关闭为“移出交付门禁 / 转需求方验收”**，不要求用户逐项操作角色窗口。M5 矩阵继续保留作需求方检查清单；未执行状态不标为通过。

交付仍受以下独立门禁约束：

- KDF 真实 Preview 资源测量未完成（缺少 `CLOUDFLARE_PREVIEW_TEST_API_TOKEN`），且 60,000 iterations 的生产安全适用性需明确批准；Harness success 不能代替远程指标或算法安全评审。
- D1 远程容量复测等待 2026-12-31 08:15 北京时间（账户级额度预检先行）；之后需核对结果、schema/migration 版本和读取预算。
- 生产备份恢复/回滚证据、正式部署与管理员初始化、访问入口配置、部署后 smoke/健康检查仍需按发布流程核验并获得相应授权。
- 真实员工/真实数据试用由需求方验收阶段处理，不得提前宣称已经完成。

---

## 2026-12-30 晚间阻塞纠偏（当前有效）

| 编号 | 状态 | 证据与影响 | 下一动作 |
|---|---|---|---|
| BLK-KDF-PREVIEW-SECRET | **用户配置 Secret 阻塞** | Preview Benchmark [Run #8](https://github.com/yitao2/tasks-manager/actions/runs/52774547485) 在凭据预检终止；日志确认缺少 `CLOUDFLARE_PREVIEW_TEST_API_TOKEN`。Preview 未创建、请求矩阵未执行、无 Analytics 样本。 | 用户在仓库 Actions Secrets 添加新专用 Token；之后绑定当前 main SHA 执行一次已授权 Preview 测量。禁止复用旧 Remote KDF Token。 |
| BLK-D1-CAPACITY-SCHEDULE | **等待定时窗口（非失败）** | D1 [Run #9](https://github.com/yitao2/tasks-manager/actions/runs/52769819400)、[#10](https://github.com/yitao2/tasks-manager/actions/runs/52771405970) push Job 均 skipped；workflow 的 if 条件未满足，属于保护性跳过。 | 等待 2026-12-31 08:15 北京时间 schedule，先执行账户级用量预检；先检查是否生成 Run 和 Job，再检查原始日志/Artifact。不得提前消耗 D1 Free rows-read 额度。 |
| BLK-M5-22 | **关闭：移出交付门禁，转需求方验收** | 用户明确决定不再执行项目方 22 项隔离人工验收，由需求方交付后直接检查。 | 不再安排项目方人工执行；矩阵仅保留为需求方检查参考，未执行不记为通过。 |
| BLK-A/B/C-AUTO | **已通过项保持关闭** | Product Worker [#870](https://github.com/yitao2/tasks-manager/actions/runs/52769819313) 56 个实际步骤 success、0 failure；Auth Benchmark [#315](https://github.com/yitao2/tasks-manager/actions/runs/52772905807) POC success。 | 不重复全量自动化；只针对新代码/明确缺失用例做定向测试。 |

以上为当前状态，后续历史快照仅用于追溯，不得覆盖本节。A/B/C/D 非阻塞工作继续并行；只有 Preview Secret、D1 定时窗口和真实生产授权事项各自阻塞其对应远程动作。

## 2026-12-30 当前 KDF 执行项：#253 本地修复通过；新一轮单次远程资源测量已授权

- Cloudflare Remote KDF #133 [Run 52726361370](https://github.com/yitao2/tasks-manager/actions/runs/52726361370)，触发 SHA afaeefac757acaf396b9d7cccd08494e8a9f212e：本地 build-and-test success，Remote 请求矩阵执行后 Analytics 门禁 failure，deploy-phase0 skipped。
- 参数为 PBKDF2-HMAC-SHA256 / 60,000 iterations / random 16-byte salt / 32-byte output。Artifact 18230759538 记录 cold 1/1 成功、warm concurrency 1/2/5/10 每档 30 waves，合计 541/541 HTTP 200、0 失败；Remote Dev session 已停止。
- Cloudflare Analytics Preview query 与精确 scriptName fallback 均返回空数组，故没有 sampleInterval、CPU P95/max 或 memory P999；整体必须 fail closed。它不能被解释为 CPU/内存超限，也不能被解释为资源门禁通过。
- 原配置缺口已经修复：`poc/auth-benchmark/wrangler.toml` 显式启用 `[previews.observability] enabled = true`；解析器只允许该无资源绑定 section，Analytics validator 严格校验 previewSlug/status。#249/#250 的后续失败来自重复根键测试夹具，最终由 `b1a68c3b` 修复，并由 Auth Benchmark #253 [Run 52734215953](https://github.com/yitao2/tasks-manager/actions/runs/52734215953) 20/20 步骤全绿验证。
- Preview 配置修复提交 `653927236587c0886a59da93103340f73ee3506c`，断言修正提交 `80dc2682c860cde13b13c666737092f0f9dd1c5a`，重复根键 fixture 修复提交 `b1a68c3b082685c94d7dee72af859bbc4dbd9442`。Auth Benchmark #253 [Run 52734215953](https://github.com/yitao2/tasks-manager/actions/runs/52734215953) 终态 success（20/20 实际步骤）。
- #133 一次性授权已消耗，严禁 rerun 或复用旧 Token/Secret。本轮用户已再次明确授权一次新的 PBKDF2 60k 隔离 Remote Dev 测量，绑定当前 main marker push 的准确 SHA，且使用新专用 Token；不得部署正式 Worker、D1 迁移或公开 route。
- 60k 仅为兼容性/资源测试参数，低于 OWASP PBKDF2-HMAC-SHA256 600k 基线，不是生产批准。WorkerKdfGate 始终 fail closed；真实密码登录、Session 成功路径仍未启用。
- 本轮新建 Cloudflare Token 尚需终态后撤销，GitHub Actions Secret CLOUDFLARE_REMOTE_TEST_API_TOKEN 尚需删除；不得影响独立 D1 Token 或 Account ID.
---

## 历史阻塞：PBKDF2 600,000 次超过 Workers 100,000 次上限（Remote KDF #130）

- Run [TeamWork POC #130](https://github.com/yitao2/tasks-manager/actions/runs/52698985563)，Run ID `52698985563`，SHA `2840ed37f6b5155ccd5748cb0af8067462edaad3`，终态 failure。
- 前置 `build-and-test` 全部成功；Remote Auth Job 的新 Token/账户验证、Analytics schema/read preflight、PBKDF2 Wasm build 均通过。真正冷请求返回 HTTP 500，报告原文：`NotSupportedError: Pbkdf2 failed: iteration counts above 100000 are not supported (requested 600000)`。
- 归档 Artifact `18220437024` 显示：冷请求失败；541 warm request matrix 未执行；Analytics 查询返回 `workersInvocationsAdaptive: []`；Wrangler 进程组已停止；部署 Job skipped。
- Cloudflare 官方 workerd Issue #1346 仍为 Open，描述运行时 PBKDF2 上限 100,000；2026 年 9 月 Payload 官方 D1 模板亦报告 600,000 在托管 Workers 中被拒绝。Cloudflare Workers Free 每 HTTP invocation CPU 限额为 10ms（官方 Limits 文档，2026-12-22 更新）。本次直接远程响应与平台公开资料相互印证。
- **不允许的“修复”：** 将迭代次数下调到 100,000、用本地 Wrangler smoke 替代托管运行时验证、把空 Analytics 当通过、将纯 JS/Wasm 未测实现直接接入 Free 生产。
- **当前处置：** PBKDF2 目标保持 600,000；WorkerKdfGate 保持 fail closed；不在本次一次性授权下重跑 Remote Dev。需要重新设计认证执行环境（例如外部认证服务或独立具备足够 CPU 配额的后端），并在用户明确确认新方案后再开展相关实现。
- 一次性远程运行已终态；须撤销本次 Cloudflare 专用 Token，并删除 GitHub Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN`。不影响独立 D1 Token。

---

## 2026-12-30 KDF 候选收敛：仅 PBKDF2

- 用户已明确决定放弃 Argon2id。后续不再构建、执行远程测试或维护 Argon2id 测试矩阵；Run #129 的 CPU 超限结果保留为历史证据。
- 密码 KDF 安全目标仍为 PBKDF2-HMAC-SHA256 / 600,000 iterations / CSPRNG 16-byte salt / 32-byte output；但 Remote Run #130 已确认托管 Workers Web Crypto 拒绝超过 100,000 次迭代，因此该实现路径不可用。
- PBKDF2 Remote Run #130 已归档准确错误正文：`NotSupportedError: Pbkdf2 failed: iteration counts above 100000 are not supported (requested 600000)`。Analytics exact-scriptName 查询为空；无 CPU/内存样本，541 请求矩阵未启动。
- PBKDF2-only POC 已修改算法路由、Worker-name allowlist、Analytics validator、remote runner 与 stub harness；Argon2id/scrypt Rust 依赖和活动路由已移除。Auth Benchmark #237（SHA `ffa464d9`）与扩展门禁 #238（SHA `0f6cb45c`）均终态 success；#238 的 17 个实际检查步骤全部通过，包含旧算法移除检查、Worker-name/Analytics 单测、Wasm build 和本地 Wrangler smoke。
- Auth Benchmark #237/#238 原始 PBKDF2-only 本地 CI 已通过；#239 已终态 success（17/17 实际步骤），确认 100,000 iteration cap 错误分类、停止 warm matrix 与进程清理；#240 正在验证修正后的报告换行格式。当前唯一 KDF 技术阻塞是 Workers Web Crypto 对 600,000 参数不兼容；Firebase Auth Spark 优先、Supabase Auth Free 备选仅为评估建议，尚未选型。WorkerKdfGate 继续 fail closed。

---

## 2026-12-30 续做动作校准（北京时间）

- 项目所有排期统一使用北京时间（UTC+8）。D1 Free 日额度 2026-12-31 08:00 北京时间重置；本次经授权的隔离容量复测安排为 08:05。Workflow 内部 cron 仍用 00:05 UTC，不改调度时刻。
- KDF Remote Run #129 已终态失败；用户已删除 `CLOUDFLARE_REMOTE_TEST_API_TOKEN`。不再调用旧 Token；PBKDF2-only Auth Benchmark #237/#238 是本地 CI，不会调用 Remote Dev。
- 临时 KDF Preview 资源没有使用 Cloudflare API 做独立核查；runner 的远程会话已退出。由于 Token 已删除，目前不再尝试管理账户资源；下次获得新授权时先核查旧 Preview 名称，再开展新测试。
- Auth Benchmark #236 是上一版双候选代码的本地成功记录；PBKDF2-only #237 与扩展门禁 #238 均已全量通过。并行继续执行 22 项 M5 隔离人工旅程和 D1 定时复测；下一步是 PBKDF2 Remote Dev 的新 SHA 单次授权和新专用 Token。


## 2026-12-30 D1 容量复测单次 schedule

- 用户已授权当前一次远程 D1 容量复测。GitHub Actions 仅在 2026-12-31 00:05 UTC（**北京时间 08:05**）的 schedule、且 `github.run_started_at` 日期精确为 2026-12-31 时允许 Job 启动；首步再次强制检查 00:00 UTC（北京时间 08:00）配额重置。
- 本次 commit 不会执行远程 D1，普通 push 也不会触发；20/50/100 并发每虚拟用户只发一条 query，总读取上限 4.2M rows。此授权不包括生产 Worker 部署、公网入口或 DR。
## 2026-12-30 Remote KDF #129 终态失败

- Run [#52676195741](https://github.com/yitao2/tasks-manager/actions/runs/52676195741)，授权 SHA `fb9f8901ca1d113a6919757a0859b373c2ab0e2a` 已结束 failure；Token/权限校验、Analytics schema/read preflight、isolated Worker build 均通过。
- Argon2id 19 MiB / t=2 / p=1：541 次请求失败 46 次；concurrency 1/2/5 全部成功；concurrency 10 为 254/300 成功、46/300 HTTP 503。Wrangler 日志含 `Worker exceeded CPU time limit`，当前参数不可直接用于 Workers Free 生产。
- PBKDF2-WebCrypto cold request HTTP 500（约 522 ms），未进入 warm waves；本轮 runner 未归档错误 response body，根因待下一轮诊断，不得仅凭 Node WebCrypto 测试判为通过。
- Preview Analytics 精确查询返回空数组，未取得 CPU/memory quantiles。后续正式 KDF Workflow 增加精确 scriptName 无 Preview 过滤回退和 curl 超时；runner 将归档 cold error body 摘录。
- 临时创建的只读 Analytics reconciliation workflow 两次均未生成 Job（#52680317124 / #52680427593），未调用 Cloudflare API；已从 main 清理，不作为有效验收结果。
- 用户已确认删除本轮 KDF Token / GitHub Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN`。Run #129 的 Wrangler Remote Dev 进程已由 runner 退出路径收尾；临时 Preview 资源未通过 Cloudflare API 单独核查（凭据已删除），不得声称已验证其后台资源清理。下一轮 Remote Dev 必须先完成本地诊断、获得新 SHA 的单次授权并配置新 Token；不降低参数、不绕过 fail-closed。


## 2026-12-30 远程 D1 #52674947238 配额收口

- Cloudflare 生产 D1 `teamwork-production` 的 29 项正式 Migration 已成功；数据库 UUID `73222b38-7445-4f24-bff1-be63128ec719`。生产 Schema 已建立，尚未部署 Worker。
- 隔离容量库的 20/50 用户三类 query 样本已执行；100 用户档未执行。报告 Artifact `18208298722`：累计 `rows_read=5,147,660`、`rows_written=49,870`，读取量超过 Workers Free 每日 5M rows 限额。
- 临时容量库清理步骤 success；生产库 Schema 保留。该日不再执行远程 D1 压测或额外容量查询。
- harness 已改为 800 个合成 task、每虚拟用户每档只发一条 SQL、三类查询均衡分配、每档预留 rows_read、总保护阈值 4.2M；工作流设有 2026-12-31 00:00 UTC 时间门禁。下一次复测必须在重置后执行，避免再超出配额。

## 2026-12-30 Product Worker #863 关闭本地 D1 restore regression

- Product Worker Run [#52677470912](https://github.com/yitao2/tasks-manager/actions/runs/52677470912)，实际 workflow run number `863`，SHA `6d0cba1e03024243e8e2857fae146a451cc41e08`：56 个实际步骤 success、0 failure。
- 修复后的 restore fixture 从 `wrangler.jsonc` 动态读取 DB binding 名称；本地 restore/import/query 全部使用 `--local`。关闭此前 #862 对应的恢复测试失败项；没有访问或写入远程生产 D1。


## 2026-12-30 Product Worker #862 关闭生产 DB binding 本地恢复回归

- Product Worker [#52677470912](https://github.com/yitao2/tasks-manager/actions/runs/52677470912) 对 SHA `6d0cba1e03024243e8e2857fae146a451cc41e08` 终态 success：56 实际步骤成功、0 失败。
- 上轮 #52676502386 失败点为 `test-restore-d1-wrangler-local.sh` 把 `teamwork-local` 硬编码；正式 `wrangler.jsonc` DB binding 已切换为 `teamwork-production`。修复后测试动态读取当前 DB binding，并且所有 Wrangler D1 命令显式 `--local`。本次 real Wrangler restore/query、SSR、真实 Age 本地恢复和 fresh migrations/ledger 全部通过。
- 此项关闭；未执行任何远程 D1 写入、生产恢复或 Worker 部署。

## 2026-12-30 正式 Worker 部署 Secret 待准备

- 已确认正式登录限流依赖 Worker Secret `AUTH_RATE_LIMIT_HMAC_KEY`，最短 32 bytes；缺失/短值 fail closed。该 Secret 目前未配置到生产 Worker；应在正式部署授权窗口生成随机值后配置。此项不阻塞本地开发、D1 schema 和 KDF 测量，但阻塞正常登录可用性。

## 2026-12-30 Worker CI 恢复测试兼容性修复

- Product Worker Run [#52676502386](https://github.com/yitao2/tasks-manager/actions/runs/52676502386)，SHA `f72272cb`，最终失败在 `Test local D1 restore using real Wrangler and mocked Age`。
- 原因不是生产 D1 或远程权限：该测试把 `teamwork-local` 硬编码在 synthetic manifest、`restore-d1-local.sh` 调用和 Wrangler 查询中；正式 `wrangler.jsonc` 已将 binding `DB` 的 database_name 改为 `teamwork-production`，因此 Wrangler 正确拒绝旧名称。
- 已修复 `test-restore-d1-wrangler-local.sh`：从当前 `wrangler.jsonc` 读取 `binding=DB` 的 database_name，并将该名称用于 manifest、恢复参数和查询；D1 操作明确仍使用 `--local`，不访问远程生产库。退出清理和隔离 store 规则保持不变。
- 此前同一 Run 的真实 Age 加密/解密、真实 Wrangler 主备份恢复 round-trip 和独立本地恢复通过；本次失败的只是第二条本地恢复测试夹具的 DB 名称兼容性。
- 下一步针对修复后的 main SHA 重跑 Product Worker；不重跑 Core（本次只更改 Worker 脚本/fixture），也不触碰生产 D1。

## 2026-12-30 统计 SQL 物化优化实测（Product Core #52676502311）

- 当前优化代码 SHA：`f72272cb74228b79ffcb335da5fc382245231fc6`；Product Core Run [#52676502311](https://github.com/yitao2/tasks-manager/actions/runs/52676502311) 终态 success。Analytics Artifact `18209873399`。
- 相对上一份 Core baseline Artifact `18107268004`（优化前），新 Artifact `18209873399` 的统计 P95：
  - Small：personal -45.6%，Team -46.9%，Project -43.7%。
  - Target：personal -51.1%，Team -52.4%，Project -52.8%。
  - Stress：personal -58.1%，Team -61.2%，Project -64.4%。
  - History：personal -60.5%，Team -66.0%，Project -66.9%。
- 新 EXPLAIN 显示 personal/Team/Project metrics 的 `visible_tasks`、`period_events`、`latest_block_events`、`current_blocked` 进入 MATERIALIZE 路径；查询输出与 Core 容量/Workspace 检查通过。
- 该结果是本地合成 SQLite，不能替代 Cloudflare D1 `rows_read`/Worker CPU 证据。下一次远程 D1 复测需在 2026-12-31 00:00 UTC 额度重置后完成，使用已修复的一请求/虚拟用户预算模型。

## 2026-12-30 生产 D1 binding 与统计查询 CTE

- 生产库 `teamwork-production`（UUID `73222b38-7445-4f24-bff1-be63128ec719`）29 项 migrations 已远程通过；正式 Worker `wrangler.jsonc` 的 DB binding 已指向该库，公网开关仍关闭，没有执行部署。
- 远程压测显示 personal/team metrics 单次查询分别 rows_read 38,586 / 34,593。已对重复引用的 `visible_tasks`、`period_events`、`latest_block_events`、`current_blocked` CTE 增加 `AS MATERIALIZED`；等待 Core/Worker 一致性和基准 CI，不提前关闭容量优化问题。

## 2026-12-30 D1 / KDF 并行执行状态（历史快照；KDF #129 已有终态记录）

- 远程 D1 Run [`52674947238`](https://github.com/yitao2/tasks-manager/actions/runs/52674947238)，SHA `5bf50c09`：Cloudflare API Token 校验、生产 D1 只读识别、容量库和生产库 29 项 Migration 均通过；生产库 UUID `73222b38-7445-4f24-bff1-be63128ec719`，migration ledger 存在。临时容量库失败后已成功删除。
- D1 报告 Artifact `18208298722` 记录 rows_read `5,147,660`、rows_written `49,870`；20/50 并发三类查询样本已完成，100 并发未执行。每虚拟用户执行三条 SQL 导致超过 Workers Free 每日 5M rows read 限额。Cloudflare 每日 `00:00 UTC` 重置；当日停止该账户后续远程 D1 查询。
- D1 harness 已修正为 800 个合成任务、每虚拟用户每档仅执行一条 SQL，三类查询均衡分配；并发档启动前预留估算行数，run 级保护阈值 4.2M rows。远程 D1 工作流不再由普通脚本 push 自动触发；下一次专用 D1 marker 仅计划在 2026-12-31 UTC 配额重置后提交。
- Auth Benchmark POC #234 [Run `52674549704`](https://github.com/yitao2/tasks-manager/actions/runs/52674549704)，SHA `3d986113` 已全绿；Rust/Clippy/audit、PBKDF2 向量、Remote Dev 诊断与失败注入、Worker Wasm build 和本地 Web Crypto smoke 均通过。
- 旧 Remote KDF #128 [Run `52441630275`](https://github.com/yitao2/tasks-manager/actions/runs/52441630275) 曾在 Argon2id 并发 5 出现 HTTP 503，未完成 PBKDF2/Analytics。新一轮使用用户本轮已配置的新 Token，专用 KDF marker push 仅运行 Remote Dev 合成基准，不能触发 deploy-phase0。
\n> 当前进度、在跑 Run 和下一动作以 [`PROJECT-STATUS.md`](PROJECT-STATUS.md) 为唯一快速入口。本文件保留详细证据与阻塞历史；更新状态时先同步 PROJECT-STATUS.md，再更新对应阻塞条目。\n
## 2026-12-30 D1 绑定参数上限修正

- Run `52674687488`：生产数据库 `teamwork-production` 的 29 个正式 Migration 全部成功；临时容量库 Migration 也成功。合成数据注入因单条 SQL 绑定参数超过 Cloudflare D1 的 100 个上限而失败；本轮临时容量库已自动删除，生产 Schema 保留。
- 容量脚本现按列数动态计算每条 INSERT 的最大行数 `floor(100 / column_count)`，并在 REST 查询前增加参数数量守卫，避免再次发送超限 SQL。下一轮继续 20/50/100 用户远程压测。

## 2026-12-30 D1 Wrangler 凭据映射修正

- D1 Run `52674549747` 已成功通过 REST API Token 校验、识别 `teamwork-production` 仅含 `_cf_KV` 且可迁移，并创建唯一临时容量库；在 Wrangler Migration 步骤失败，原因是 Wrangler CLI 只读取 `CLOUDFLARE_API_TOKEN`，本工作流此前仅提供了 REST 客户端变量 `CLOUDFLARE_D1_API_TOKEN`。
- 已将同一枚最小权限 D1 Token 映射到 Wrangler 所需的标准环境变量 `CLOUDFLARE_API_TOKEN`；权限范围不变，不增加 Workers/DNS/KV/R2 权限。本轮临时容量库已确认删除。下一次运行继续验证远程 migrations。

## 2026-12-30 D1 远程第二轮定位

- D1 Run `52674351437` 已通过 Token/API 预检并成功识别现有 `teamwork-production` 仅含 Cloudflare 内部表 `_cf_KV`，因此可安全进入正式迁移准入；容量数据库 `teamwork-capacity-52674351437-1` 已创建并在失败后成功删除。
- 该轮在 Wrangler 迁移步骤失败，原因是 Wrangler 4.177.0（Preview CLI 固定版本；Previews 最低要求 4.135.0） 的 `d1 migrations apply` 不支持 `--yes` 参数。已移除该无效参数；CI 非交互环境会自动跳过确认。并将 `_cf_KV` 识别为 Cloudflare 内部表，允许空库进入 schema migration。
- KDF Auth Benchmark POC #233 的正常 1,082 请求 harness 通过；warm HTTP 503 新增断言仍需修复（stub 并发计数存在竞态，改成原子 marker 后复验）。

## 2026-12-30 D1 首轮远程预检结果与隔离修正

- D1 远程工作流 Run `52674026007` 在 Token 认证、数据库列表和只读查询后，发现账户已有 `teamwork-production` 数据库，存在业务表但没有 `d1_migrations` ledger。预检按 fail-closed 规则拒绝应用生产 migrations；本轮没有创建容量库、没有写入或迁移任何生产数据。
- 已调整流程：未知生产库继续只读保留并输出实际表名；仅跳过生产 migration，不阻塞独立 Run/Attempt 唯一的临时容量库创建、合成数据写入和 20/50/100 并发测量。临时容量库只在确认由本次 run 创建后才执行删除。
- **生产迁移仍未验收**：需先基于 provisioning artifact 的表清单确认 `teamwork-production` 的来源和用途；不得把未知表删除，也不得自动迁移未知 schema。

## 2026-12-30 KDF / 远程 D1 并行执行更新

- KDF Remote Dev Run #128 Attempt 2（Run ID `52441630275`，SHA `17f9afb`）：新 Token 校验与 Analytics 预检通过；Argon2id 冷请求、并发 1/2 样本成功；并发 5 出现 HTTP 503，执行器提前停止，因此 PBKDF2 与 Analytics 指标未完成。该轮不是授权失败，不能记为 KDF 通过。必须保留 503 为失败证据。
- KDF 执行器已在 main 提交 `42b603c95fa14bfa151bdff76002f7469243a20a` 修正：warm-wave 503 不再截断剩余矩阵；继续执行两个候选算法的完整 1,082 请求并收集 Analytics，最终仍对任何请求错误 fail closed。Auth Benchmark POC #233（Run `52673592359`）正在验证该修正。
- 远程 D1 专用工作流与脚本已提交到 main：`a48d74b7033dc5794f240ea9d6ee5e33e8918d37`。目标为新建 `teamwork-production` 并只应用正式 schema migrations；另建 Run/Attempt 唯一的临时容量库，仅注入合成数据、测量 20/50/100 用户并发、rows_read/rows_written/duration/size_after，完成后删除临时容量库。该工作流不部署 Worker、不开放 URL、不导入真实员工数据。
- 本记录不代表 D1 远程工作流已实际运行；只有出现对应 Actions Run、生产库 migration ledger 和容量报告制品后才关闭远程 D1 门禁。D1 Token Secret 名称为 `CLOUDFLARE_D1_API_TOKEN`，不记录 Token 值。
# TeamWork 执行阻塞与决策台账

## 2026-12-29 最新执行增量（Worker #861 完成）

- Product Core Run `52433770620` 对产品源码 SHA `39c61d4ecf7ddcbaa88f108ecefbcf4d38ea737c` 16/16 success；Product Worker #861 [Run `52435187208`](https://github.com/yitao2/tasks-manager/actions/runs/52435187208) 对 `c7933559a6caf9086bc0a1927bd325df629dcaed` 56 个实际步骤 success、0 failure；只有缓存命中的 cargo-audit 安装步骤 skipped，审计主体已通过。
- A-SESSION-COOKIE 已关闭：Worker #861 Step 33 通过成功签发、Cookie 属性/编码、Session API 往返和 D1 hash-only/audit 快照；39c 上的 `%3D` 正则问题已修复，不再是活动阻塞。
- C MATERIALIZED Scope metrics 本地/隔离验收已关闭：Core Artifact `18107268004` 的 12 组输出一致、索引扫描 8→1；Worker #861 Step 32 本地 Wrangler/D1 analytics 浏览器 smoke 与 Step 46 上海时区/Scope SQL 回归通过。真实远程 D1 指标仍未测量。
- D WSL2/WSLg、Playwright/Chromium、Wrangler 与 `npm run build` 已准备；22 项人工旅程尚未开始。用户最后报告的本地 HEAD 为 `39c61d4`；远程 main 后续已有 Worker 验收提交及文档状态更新，启动前同步最新 `origin/main`。


## 2026-12-29 统一阻塞状态（当前唯一台账）

| 编号 | 状态 | 证据与影响 | 解除条件/下一步 |
|---|---|---|---|
| BLK-CI-CORE-WORKER | 本轮本地自动化验收已关闭 | Core Run `52433770620` 在 `39c61d4` 上 16/16 success；Worker #861 Run `52435187208` 在 `c7933559` 上 56 个实际步骤 success、0 failure。`c7933559` 相对 Core SHA 只更新 Worker smoke/文档，没有改动 Core/Rust/SQL 产品实现；唯一 skipped 为缓存命中的 cargo-audit 安装，依赖审计主体通过。 | 无；后续功能变更按影响面触发对应 CI，不为纯文档更新重复跑完整构建 |
| BLK-ABC-SUPPLEMENT | 已关闭 | A 登录 HTTP 错误映射、B 四项账号/Scope负向回归、C 四档容量自检均有准确 SHA 和通过运行；Worker #856 全部 56 个实际步骤也终态 success。Core #648 artifact ID `18106396196`。 | 无；后续发现新的具体缺口时另立待测项 |
| BLK-A-ARCHIVED-LOGIN | 已关闭 | `UserStatus::Archived` 应用层登录测试在 Core #650 workspace tests 与 Worker #857 native adapter tests 通过；验证 dummy verification、统一 `AuthenticationFailed` 和不签发 Session，代码 SHA `5c5ee40ac9f9549299d5e659e44975613ce3bc0f`。 | 无；生产 KDF 成功路径仍由独立 BLK-KDF-PRODUCTION 阻塞 |
| BLK-C-MATERIALIZED-PROBE | 本地/隔离验收已关闭；远程 D1 另行授权 | Core Run `52433770620` / Artifact `18107268004`：12 组结果完全一致、active-task index scan 从 8 次降为 1 次、SQLite P95 改善 9.1%–50.4%；Worker #861 Step 32 的本地 Wrangler/D1 个人/Team/Project analytics 浏览器 smoke 与 D1 metadata 通过，Step 46 上海日期/Scope SQL tests 通过。 | 本地 SQL/Worker 兼容性无待办；远程 D1 rows_read/duration/容量测量仍需独立授权，不将本地结果视为生产容量结论 |
| BLK-A-SESSION-COOKIE | 已关闭（非 KDF） | Worker #861 [Run `52435187208`](https://github.com/yitao2/tasks-manager/actions/runs/52435187208) Step 33：D1 Batch 两种失败均 503；成功签发 200；32-byte Token、`__Host-session` Cookie 属性与 30 天上限、原始 `%3D` Cookie 对 `/api/auth/session` 往返成功；D1 一条 Session、一条 `session.created` 且仅存 32-byte TokenHash。 | 无；真实密码登录成功路径仍受 BLK-KDF-PRODUCTION 阻塞 |
| BLK-KDF-REMOTE | 授权/远程样本阻塞 | Remote KDF #127 启动阶段失败，无 Cloudflare KDF/Analytics 有效样本；Auth Benchmark #232 与 Worker #851 的本地 harness 检查通过，但不代表远程资源测量 | 本次 main SHA 本地 Core/Worker 通过后，准备准确 SHA 单次授权；测量/评审前 WorkerKdfGate fail closed |
| BLK-KDF-PRODUCTION | 依赖远程测量和算法审批 | 生产 PasswordVerifier/HashGenerator/InitialCredentialIssuer 未获启用批准；真实密码登录、Session 签发、初始凭据、改密/重置成功路径尚未验收 | Remote 数据完整、资源有余量、算法/参数评审批准后，再实现接入并执行真实认证 E2E |
| BLK-M5-ENV | 环境准备已关闭；等待启动人工窗口 | Ubuntu 26.04.1 / WSL2 + WSLg、DISPLAY/WAYLAND/X11、Rust 1.98.1、Node 24.15.0/npm 12.1.0、Playwright 1.66.0、Chromium、Wrangler 4.177.0（Preview CLI 固定版本；Previews 最低要求 4.135.0） 已核验，`npm run build` 成功；用户最后报告 HEAD `39c61d4`；远程 main 已包含 Worker 验收提交及后续文档更新，需先同步最新 `origin/main`。 | `git pull --ff-only origin main` 后运行 `M5_MANUAL_UAT_MODE=1 PORT=8787 bash scripts/ui-smoke.sh`，确认 10 个隔离 Chromium 身份窗口并开始逐项记录 22 项 |
| BLK-M5-22 | 待人工执行 | 22 项本地/隔离 M5 没有实际操作记录；CI/Playwright/SQL fixture 不代替人工操作 | WSL2 + WSLg 就绪后按 UI/认证、组织、任务/通知、报表/管理员/运维分组执行；22 项分别记录 |
| BLK-M5-3 | 独立授权/复核阻塞 | 真实员工 UAT、真实匿名业务样本双人复算、生产灾备共 3 项，不属于本地隔离 M5 | 分别完成生产认证/部署授权、匿名样本授权与第二人复核、生产灾备范围/窗口授权 |
| BLK-PROD-D1 | 独立授权阻塞 | 远程 D1 migration/export/restore、生产数据核查和回滚未执行 | 对目标数据库、迁移、导出/恢复和回滚分别授权 |
| BLK-PROD-DR | 独立授权阻塞 | 生产 Time Travel、外部加密备份介质、远程恢复与 RPO/RTO 演练未执行 | 定义恢复目标、维护窗口、备份介质和复核人后单独授权 |
| BLK-PROD-DEPLOY | 独立授权阻塞 | 正式 Worker 部署和访问入口未开放 | 对准确 SHA、部署目标、入口保护和回滚分别授权 |
| BLK-REAL-PILOT | 独立授权阻塞 | 不得以合成 Session 或未批准 KDF 启动真实员工试用 | 生产 KDF、认证 E2E、部署、入口、D1/DR 和安全检查通过后单独批准 |

### 非阻塞并行工作
A（认证非 KDF）、B（组织/RBAC）、C（统计/数据）和 D（本地隔离 M5）继续并行。KDF 授权仅暂停 Remote Dev 和真实认证成功路径，不暂停 A/B/C 本地补测或 D 隔离 UAT。旧状态快照和历史失败记录保留作追溯，不覆盖上表。

## 历史阻塞快照（仅供追溯）

## 2026-12-28 最新已验收基线与待复验主线（优先于下方历史记录）

- Product Core #621 [Run 52249575799](https://github.com/yitao2/tasks-manager/actions/runs/52249575799) 和 Product Worker #826 [Run 52249575794](https://github.com/yitao2/tasks-manager/actions/runs/52249575794) 对 SHA `d21daac2159562fef3adf7f0a5ef9c075530c542` 均完整通过。Core 17/17；Worker 56 个实际步骤 success、1 个 `Install cargo-audit` 因缓存命中 skipped、0 failure。
- Worker #826 实际通过 SSR/Chromium 认证导航、Session Cookie D1 Batch 故障清理、改密 D1 Batch 原子回滚、PBKDF2 候选正常 Worker Web Crypto/CSPRNG Runtime、账号/组织/RBAC、统计、Age/Wrangler 本地备份恢复、fresh D1 migrations 与 ledger。
- 上述 B0 成功后，`main` 又新增两项管理员密码重置 503 fail-closed 浏览器检查（提交 `41649c2` 与 `1bec903`）。最新 `main` HEAD 为 `1bec903f5ea944e4356bf461adee6df0aaaa3f89`；这两项尚未被 #826 覆盖，需和本次 KDF 异常注入一同由新 SHA Core/Worker 验收。
- 本批次为隔离 KDF 候选新增 `getRandomValues`、`subtle.importKey`、`subtle.deriveBits` 异常注入；要求密码哈希、验证和初始凭据签发在相应 Web Crypto 故障下映射 Unavailable。入口只在 `poc-kdf-tests` feature 下，返回非敏感布尔状态，不签发 Cookie、不写业务 D1。此代码当前待 CI 实测。
- M5 22 项本地/隔离人工 UAT 仍未开始；3 项真实员工、真实匿名业务样本双人复算、生产灾备仍需分别授权。自动化成功不得记作人工 UAT 成功。

> 更新日期：2026-12-28
> 最近决策：2026-12-25 用户确认 BLK-016 统计时区/窗口、BLK-035 账号终态归档方案 A、BLK-037 Session 固定 30 天方案 B
> 对应计划：`docs/EXECUTION-PLAN.md`
> 状态：持续维护

## 2026-12-28 B0 第二轮状态（最新）

- **CI-AUTH-NAV-002 已修复、待验收：** Worker #824 的失败点不是导航，而是 `auth-navigation-smoke.mjs:169` 将未返回的 `auth_version` 错判为必须等于 null。改密 KDF 503 响应不应返回该内部字段；Commit `b772edf019a45da6ea61d0bd9b9a93e3bfd38bc3` 已改成断言字段不存在。
- **CI-B0-CORE：** Product Core #620 对 SHA `e2192edfdaa9ee63d2353d0ce686611996b1573d` 17/17 success。
- **CI-B0-WORKER：** Product Worker #824 对同一 SHA 在 Step 32 failure；其后 Session Cookie Batch、改密 Batch、KDF Runtime、组织/数据测试和 migrations/ledger 全部 skipped。
- **下一动作：** 本次台账与两条 trigger marker 合并后，对更新后的准确 main SHA 并行执行 Core/Worker；若仍失败，按原始日志逐项修复，不把跳过步骤算作通过。

## 2026-12-28 最新执行阻塞与纠偏（覆盖下方历史快照）

- **CI-NAV-001（本地测试夹具冲突）：** Product Worker #822 [Run 52246034824](https://github.com/yitao2/tasks-manager/actions/runs/52246034824) 在 `auth-navigation-smoke.mjs` pending 导航阶段超时。`ui-smoke.sh` 中 navigation pending 与 browser-member Session 复用了 `tokenFor(0x47)`，产生相同 Token/hash。状态：已定位，修复待提交/待最新 Worker 复验；不能将该失败归因于产品认证路由。
- **CI-WORKER-LATEST：** Product Worker #823 [Run 52247463772](https://github.com/yitao2/tasks-manager/actions/runs/52247463772) 针对 SHA `566d7a373d0f252068b00303e78935c4d5d36873` 处于运行中；其结果只覆盖该 SHA。提交任何测试修复后必须在新最终 SHA 重跑，不引用旧结果关闭项目。
- **CI-CORE-LATEST：** Product Core #619 已成功，但 head SHA `1856b8da89a01d65906b6da5dd5cd65baf9a7638` 早于当前 `main`。最新执行基线必须对最终 SHA 再做 Core/Worker 并行验收。
- **BLK-KDF-REMOTE（真实外部授权/资源测量）：** 旧 Remote KDF #126 于 Wrangler Remote Dev 启动前失败，无 Cloudflare 请求或 Analytics。当前没有 CPU、内存 P999、并发、P95、失败率或 1102 指标证据。需要在本地 CI 全绿后由用户对准确 SHA 重新单次授权；在性能和安全评审前 `WorkerKdfGate` 保持 fail closed。
- **BLK-M5-UAT（人工操作证据）：** 25 项中 22 项可本地/隔离执行，3 项需真实员工、匿名业务样本和生产灾备授权。当前无人工验收记录；不得以 CI 替代。
- **BLK-PRODUCTION（独立授权）：** 远程 D1/生产迁移、正式 Worker 部署、访问入口开放、生产备份/恢复/RPO/RTO、真实员工试用及真实业务样本双人复算互不包含；必须逐项取得单独授权。
- **执行原则：** 以上 KDF/生产授权只阻塞对应远程动作；认证非 KDF、本地组织/RBAC、统计与文档/M5 隔离任务继续并发推进。

## 2026-12-28 最新主线增量（优先于下方历史快照）

- Product Worker #809 [Run 52226599245](https://github.com/yitao2/tasks-manager/actions/runs/52226599245) 对 SHA `dfa3ca79f0f1bd0619c7ee8562617d46035ce6b6` 完整通过：54 success、1 cache-hit skipped、0 failure；依赖审计实际执行成功。
- Product Worker #809 已执行非默认 `poc-kdf-tests` feature 的本地 Wrangler PBKDF2 候选 Runtime smoke：随机 salt、固定哈希格式、正确/错误密码、未知账号 dummy KDF、损坏哈希拒绝、一次性初始凭据 round-trip 均通过。认证待测台账已经标记候选本地正确性通过；不得据此解除正式 Worker 的 `WorkerKdfGate`。
- Product Core #613 [Run 52228923512](https://github.com/yitao2/tasks-manager/actions/runs/52228923512) 已完整成功：Workspace tests/Clippy、依赖审计、任务 D1 事务、统计容量基准、Identity/Session schema、组织/RBAC/Audit migrations 通过；1 个 cargo-audit 安装步骤因缓存跳过。
- Product Worker #812 [Run 52229898676](https://github.com/yitao2/tasks-manager/actions/runs/52229898676) 对 SHA `f7c5b17228f0eaa310682545f620f8cda60262a8` 完整 success：54 个实际检查步骤成功、1 个 cargo-audit 安装步骤命中缓存 skipped、0 failure；最新主计划、执行队列、阻塞台账、M5 矩阵和认证待测台账均已通过文档门禁。
- Remote KDF #126 [Run 52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 在 Bash heredoc 解析失败，发生于 Wrangler Remote Dev 启动前；没有 Cloudflare 请求或 Analytics 样本。旧 SHA 授权不可复用。最新 main SHA 必须重新得到一次性明确授权。
- LoginService 已新增空密码 dummy KDF 路径与 dummy KDF runtime failure 两项单测，最终格式修复提交为 `f77341e4a47dbed1c4732b4362ae1dbed1030d0f`。Product Core #614 [Run 52236982089](https://github.com/yitao2/tasks-manager/actions/runs/52236982089) 与 Product Worker #813 [Run 52236988341](https://github.com/yitao2/tasks-manager/actions/runs/52236988341) 均只在 Check formatting 失败，原始 diff 指向同一文件同一两行（`crates/identity-application/src/login.rs`）；后续 workspace tests、Worker tests 和 D1 检查均未执行。已按 rustfmt 的精确 diff 修复，必须在最新 SHA 重跑并通过后关闭待测项。
- Product Core #615 [Run 52237268984](https://github.com/yitao2/tasks-manager/actions/runs/52237268984) 与 Product Worker #814 [Run 52237275530](https://github.com/yitao2/tasks-manager/actions/runs/52237275530) 均完整 success；Core workspace/Clippy/审计/容量与 migrations 检查通过，Worker 54 个实际步骤通过、1 个缓存安装步骤 skipped、0 failure。
- Product Worker #815 [Run 52238756859](https://github.com/yitao2/tasks-manager/actions/runs/52238756859) 仅在 Check formatting 失败；原始日志精确指出 crates/task-worker/src/password_change_test_api.rs 中 StorageUnavailable match arm 的格式差异，feature build、改密 Batch smoke 和其余测试均未执行。已按 rustfmt 原始 diff 修复，提交 `6d8bc5fc9ba508ff5b687fa2f03fe9ed855271a8`，新 SHA 待完整复验。
- Product Core #616 [Run 52239263000](https://github.com/yitao2/tasks-manager/actions/runs/52239263000) 完整 success，改密服务字节边界 Workspace 测试通过。
- Product Worker #816 [Run 52239269792](https://github.com/yitao2/tasks-manager/actions/runs/52239269792) 第 34 步失败原因是 `password-change-batch-smoke.sh` 静态 guard 要求 `db.batch` 连写，但生产仓储源码在 `db` 换行后调用 `.batch(vec![update, audit, revoke_sessions])`。guard 在 Wrangler 启动前退出；没有执行 audit 或 Session revoke 故障注入。已按真实源码修复，提交 `e7b26b2bf8c3d11ec3f573bdb8a6198218e5d23d`，新 Worker 待重验。
- `ui-smoke.sh` 的 8 项改密 HTTP 字节边界回归已清理错误插入残留循环，提交 `225407c6840ef226cc639a499fe6b7923264abc3`，尚未 CI 验收。
- 改密 D1 Batch 运行时验收已接入 worker-product-check.yml：非默认 `poc-password-change-tests` feature build 和本地 Wrangler `password-change-batch-smoke.sh`；在 `password.changed` audit INSERT / Session revoke UPDATE 故障时预期 HTTP 503、users/session/audit 快照全量回滚，并验证成功路径。#815 因前置格式检查失败，尚无该运行时验证结果。
- 改密字节边界用例提交 `8297d3d89817d64fccb255651223183f76e2d000`：覆盖当前密码空/1025 字节、新密码空/11/1025 字节、12/1024 字节有效边界、多字节 UTF-8 计数和身份/Session/时间非法前置拒绝；待 Product Core 最新 SHA 验收。
- M5 人工验收矩阵 25 项中，22 项属于本地/隔离人工演练，3 项真实员工、真实匿名样本和生产灾备用例授权阻塞。当前无人工 UAT 通过记录。
- 远程 KDF、远程 D1、生产迁移、正式部署/访问入口、生产灾备和真实员工试用是独立授权项；任何一项授权不包含其余动作。

## 2026-12-28 TeamWork KDF Workflow 跟进与当前门禁

- **失败 Run 已查明并跟进：** Remote KDF #126 [Run 52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) checkout SHA `143549856d273cb7c097f2dcee984f20d3fd6773`。`build-and-test`、remote benchmark 的授权/Secret/config 校验、Rust toolchain、worker-build 和 isolated benchmark Worker build 均通过；唯一失败步骤为 `Run one-time remote development benchmark`。原始日志为 `here-document ... wanted NODE` / `syntax error: unexpected end of file`。根因是 inline Bash Node heredoc 结束标记多缩进两个空格，Bash 无法识别关闭标记。失败发生在 Wrangler Remote Dev 启动前：没有 Cloudflare KDF 请求、没有 Analytics 数据，`deploy-phase0` skipped。
- **已完成修复：** 把 Worker 名称改写与远程调用矩阵拆到独立 `.mjs/.sh`；临时 Worker 名称和 Analytics 查询统一使用 `GITHUB_RUN_ID + GITHUB_RUN_ATTEMPT + algorithm`，隔离同一 workflow rerun。Analytics 校验严格拒绝字符串、布尔值、负值、非整数计数、非有限数和非法 Worker 名称。本地 stub 覆盖 1,082 次成功合成请求、HTTP 503 fail-closed，以及成功/失败后的 Wrangler 进程组清理。
- **Product Worker #807：** [Run 52223523144](https://github.com/yitao2/tasks-manager/actions/runs/52223523144) 对 KDF/benchmark 代码 SHA `c0246dd796c698832005d0bffdb5c3da28eb31e2` 完整 success：54 步成功、1 个 `Install cargo-audit` 因工具缓存命中 skipped、0 failure；Rust audit 步骤实际执行并通过。
- **Auth Benchmark POC #228：** [Run 52223523091](https://github.com/yitao2/tasks-manager/actions/runs/52223523091) 同一 SHA 完整 success（18/18），包括 Wasm build/Clippy、依赖审计、PBKDF2 Web Crypto reference vector 和本地 Worker Runtime smoke。
- **最新产品 Worker 基线复核：** Product Worker #808 [Run 52224833554](https://github.com/yitao2/tasks-manager/actions/runs/52224833554) 对文档归档 SHA `a5bafa73a205d9ffbc72d3af1e702f18c6a6bcb9` 完整 success：54 步成功、1 个缓存命中的 `Install cargo-audit` skipped、0 failure。当前 `main` 为 `bb6d2b1598b2f925a0088bd4177837ad6562ad8a`，仅新增认证 backlog / Runbook / KDF 计划 / M5 矩阵状态校准；本次提交会通过 Worker trigger marker 对这些文档再验收。
- **真正未关闭的 KDF 卡点：** 至今没有一次 Cloudflare Remote Dev 成功执行，因此没有 Workers Free CPU、内存 P999、并发、错误率数据，也未验证 Token 的实际 Cloudflare API 权限。Run #126 的单次授权只覆盖旧 SHA `143549856...`，不可复用。新的远程测试必须对本次最终准确 `main` SHA 重新取得单次明确授权。
- **安全边界：** `WorkerKdfGate` 继续 fail closed；真实登录、Session 成功签发、初始凭据、改密和重置不得放行。远程 KDF 测试不运行 D1 migration、Phase 0/生产部署、routes、workers.dev 或公网入口开放。

- Product Worker #807 [Run 52223523144](https://github.com/yitao2/tasks-manager/actions/runs/52223523144) 对 SHA `c0246dd796c698832005d0bffdb5c3da28eb31e2` 完整 success：54 个步骤成功、1 个 `Install cargo-audit` 因工具缓存命中跳过、0 failure；Rust 依赖审计步骤实际执行并通过。
- Auth Benchmark POC #228 [Run 52223523091](https://github.com/yitao2/tasks-manager/actions/runs/52223523091) 对同一 SHA 完整 success（18/18）。
- 两个失败 run 均已跟进修复：Product Worker #805 [52221366974](https://github.com/yitao2/tasks-manager/actions/runs/52221366974) 的 4 条缺失字段诊断断言与 #806 [52222052854](https://github.com/yitao2/tasks-manager/actions/runs/52222052854) 的 2 条旧 Worker-name fixtures 已修正；#807 在精确新 SHA 完整通过。
- 本轮本地验收包括 15 项 Analytics validator tests、Worker-name Run Attempt 隔离测试、Bash 语法、1,082 请求 stub、HTTP 503 fail-closed、Wrangler 进程组清理、正式/隔离 Wasm、Clippy、Worker Runtime smoke 和默认路由 404。它们不等于 Cloudflare 远程性能测量。
- main 当前产品代码/CI 验收 SHA 为 `c0246dd796c698832005d0bffdb5c3da28eb31e2`；之后的 `3d20b3c` 为文档校准提交。下一轮 Worker CI 用于复核当前文档基线。
- Remote KDF Run #126 [52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 在 Bash parse 阶段失败，未启动 Wrangler Remote Dev；没有 Cloudflare KDF 请求或 CPU/内存/并发 Analytics 数据。新 SHA 仍需单次用户授权。
- `WorkerKdfGate` 继续 fail closed。真实密码登录、Session 成功签发、初始凭据、改密和重置仍未放行；远程 D1、生产部署/入口、灾备与真实员工 UAT 继续各自独立授权。


## 2026-12-28 KDF 本地 CI 当前校准（已由 #807 / #228 关闭本地失败项）

- **Auth Benchmark POC #227：** [Run 52221891544](https://github.com/yitao2/tasks-manager/actions/runs/52221891544) 对代码 SHA `697cdfe5de16edd4624e425e89043f94403e2c31` 完整 success（18/18）。该轨道验证 Cargo 格式/native tests、Wasm Clippy、Worker Build、依赖审计、PBKDF2 Web Crypto reference vector 与本地 Worker smoke；不包含 Product Worker 单独运行的 Worker-name helper Node tests。
- **Product Worker #806：** [Run 52222052854](https://github.com/yitao2/tasks-manager/actions/runs/52222052854) checkout SHA `b6b5b6eca4d64ae9cd3b11efb5c03a529c869029`，失败于 `Test isolated KDF benchmark Worker name helper`。44 个 Worker native tests 已通过；失败原因是两条测试 fixture 仍使用旧命名格式：成功断言漏掉 `-2-`，重复 base name 负向用例也漏掉 Run Attempt，导致在检查重复 base name 前先被白名单拒绝。不是 Rust Worker 实现错误，没有执行 Cloudflare API 或 Remote Dev。
- **本次修复：** 成功期望改为 `teamwork-auth-benchmark-<Run ID>-<Run Attempt>-argon2id`；重复 base name fixture 使用合法 Run Attempt；新增缺少 Run Attempt 必须被白名单拒绝的负向断言。此提交同时更新 Product Worker trigger marker，并触发 Auth Benchmark POC 和 Product Worker 在相同新 SHA 上并行验收。
- **远程执行状态：** Remote KDF Run #126 [52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 在脚本解析阶段失败，未启动 Wrangler Remote Dev；没有 Cloudflare KDF 请求或 Analytics 数据。后续尚无成功的远程 KDF 测量。
- **安全门禁：** `WorkerKdfGate` 继续 fail closed；生产登录、Session 签发、初始凭据、改密、重置仍不得放行。新 SHA 的 Cloudflare Remote Dev 必须在本地 CI 全绿后由用户重新进行准确 SHA 的单次授权。不得部署、迁移远程 D1 或开放公网入口。

## 2026-12-28 KDF 远程基准代码基线（5319d86e9461；后续回归见后续增量）

- Remote KDF Run #126（[52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173)）已终态失败：本地 build-and-test 与 benchmark Worker 构建成功，但远程脚本在 Bash 解析阶段失败；Wrangler Remote Dev 未启动，没有 Cloudflare KDF 请求或 Analytics 数据，deploy-phase0 已 skipped。
- 在 #126 之后，main 已将 Worker 名称替换逻辑提取为独立 Node 模块、将远程调用矩阵提取为 Bash 脚本，并增加 stub npx/curl 的 1,082 请求本地模拟，以及独立 Cloudflare Analytics 指标校验器和负向单测。以上模拟不连接 Cloudflare，不能作为远程性能证据。
- **KDF/benchmark 代码验收 SHA：** `5319d86e9461dee8a900e37abad05a8413bc65d6`；Product Worker #802（54/54）与 Auth Benchmark POC #224（18/18）均完整 success，main 后续仅有文档校准提交。
- Run #126 的 `confirm_remote_test=true` 仅对应旧 checkout SHA `143549856d273cb7c097f2dcee984f20d3fd6773`，不得复用。KDF/benchmark 代码 SHA `5319d86e9461dee8a900e37abad05a8413bc65d6` 的 Product Worker #802（54/54）与 Auth Benchmark POC #224（18/18）现已全绿；新 main SHA 远程测试仍需重新取得单次授权。
- `WorkerKdfGate` 继续 fail closed；Workers Free CPU、并发、内存 P999 和 Cloudflare Token 实际权限均尚无远程测量证据。真实登录、改密、密码重置和初始凭据签发不得放行。


## 2026-12-28 KDF Analytics 严格类型与 Remote Dev 失败清理回归（已由 #807 / #228 通过）

- **代码提交：** `0fd662a76c5f941aaf94773d325e060bee784401`。Analytics 校验器现在拒绝数字字符串、布尔值、负值、非整数计数、非有限数、非数组 GraphQL errors，并要求固定算法与 Run ID Worker 命名后缀一致。
- **新增失败路径测试：** `test-validate-cloudflare-analytics.mjs` 扩展类型与命名负向用例；`test-remote-kdf-benchmark.sh` 增加 HTTP 503 stub 注入，验证 fail-closed 并确认成功/失败时本地 Wrangler 进程组都被回收。stub 全程不连接 Cloudflare。
- **旧基线边界：** Product Worker #802（54 个成功步骤、1 个 cargo-audit 安装步骤 skipped、0 failure）与 Auth Benchmark POC #224（18/18）只验收代码 SHA `5319d86e9461dee8a900e37abad05a8413bc65d6`，不覆盖本次 `0fd662a` 的新改动。
- **本次验收：** Auth Benchmark POC #225 已由该代码提交触发；Product Worker 会由本次同步文档与 CI trigger marker 的下一次提交触发。两者均须在各自精确 checkout SHA 上成功后才能关闭待测项。
- **授权边界：** 仅本地校验和 stub 进程清理测试。没有运行 Wrangler Remote Dev、没有 Cloudflare 请求或 Analytics；生产 `WorkerKdfGate` 继续 fail closed。后续远程测试必须对最终准确 main SHA 重新取得单次授权。


## 2026-12-28 KDF Analytics / Run Attempt 隔离回归（已由 #807 / #228 通过）

- **代码提交：** `697cdfe5de16edd4624e425e89043f94403e2c31`。修复缺失数值字段的独立错误诊断；临时 Worker 名称现在包含 GitHub `GITHUB_RUN_ID` 与 `GITHUB_RUN_ATTEMPT`，Analytics 使用相同完整名称过滤，避免同一 workflow rerun 混合前次样本。
- **失败清理 harness：** stub 进程 PID 改用 Bash `BASHPID` 记录；成功及 HTTP 503 失败路径均断言本地 Wrangler 进程已回收。此前 Linux `setsid` 最小实验验证了会话 leader 进程组按负 PGID 终止并 wait 的行为；仓库测试仍须 CI 验证。
- **上轮失败：** Product Worker #805 [#52221366974](https://github.com/yitao2/tasks-manager/actions/runs/52221366974) 在 SHA `376e1c268dcbfbc46f9b9e20736c25446fb75e61` 的 Analytics validator 15 项中 11 通过、4 失败；失败仅为 4 条“缺失字段”测试的错误文案断言未同步新校验器，新增 12 条严格类型断言全部通过。该次运行不记为通过。
- **Auth Benchmark CI：** #225 对旧 SHA `0fd662a` 仍在执行；#226 对 `376e1c2` 被更新提交取消；#227 对 `697cdfe` 排队。旧 SHA 结果不得替代当前提交验收。
- **下一步验收：** 本次文档同步同时更新 Product Worker trigger marker，令 Product Worker 在新 main SHA 上重跑完整文档、Rust/Wasm、Analytics validator、Bash stub、D1/Chromium 等检查。新旧 run 只按各自 `head_sha` 归档。
- **远程门禁：** Run #126 之前后都未完成任何 Cloudflare KDF 远程性能测量；本次提交没有触发 Remote Dev。最终主线本地 CI 全绿后，仍须对准确最新 SHA 取得新的单次授权。`WorkerKdfGate` 保持 fail closed。

## 2026-12-28 Remote Dev 云端生命周期边界

- Wrangler 4.177.0（Preview CLI 固定版本；Previews 最低要求 4.135.0） teardown 的源码证据只证明本地 runtime / tail / proxy 的关闭，不足以证明 Cloudflare 端 Preview session 删除或具体保留时限。
- 每次经单次授权的 Remote Dev Run 终态后，按 Run ID 精确核对两个临时 Worker 名称；只处理实际可见的本次资源。不得扩大删除范围，也不得声称无残留而没有 Dashboard 证据。

## 2026-12-28 CI 追踪补充（#802 启动前快照）

- Product Worker #796 [#52216718619](https://github.com/yitao2/tasks-manager/actions/runs/52216718619) success（51/51）；Product Core #611 [#52217550898](https://github.com/yitao2/tasks-manager/actions/runs/52217550898) success（16/16）。
- Product Worker #800 [#52218391106](https://github.com/yitao2/tasks-manager/actions/runs/52218391106) 后被新的 Product Worker 并发组运行取消（`cancelled`），不得作为通过证据。当前 #802/#224 的并行状态见本文顶部最新快照。

## 2026-12-28 Run #126 失败分析快照（后续脚本拆分前）

- **当前 main HEAD：** `46ce02f115ab1c2fea509612a0e7781ff6ffc173`。
- **Remote KDF #126：** [#52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 的构建成功，远程运行脚本在 Bash 解析阶段失败；原因是内联 Node heredoc terminator 缩进和 JS 模板字符串转义错误。未启动 Wrangler Remote Dev，无远程 KDF 请求或 Analytics。部署 Job skipped。
- **修复状态：** `46ce02f115ab1c2fea509612a0e7781ff6ffc173` 将名称改写逻辑提取到独立 Node 模块，增加 3 个单测；本地镜像测试 3/3 通过，GitHub CI 仍待验证。此 SHA 不属于 Run #126 授权范围；完成 CI 后仍须用户重新授权才能启动 Remote Dev。
- **Product Core #611：** [#52217550898](https://github.com/yitao2/tasks-manager/actions/runs/52217550898) success，严格样本日期/UTC 格式回归通过。真实匿名样本双人复算继续待批。
- **未关闭门禁：** Workers Free CPU/内存/并发证据、生产 KDF 审批、真实凭据认证、远程 D1/生产部署、生产灾备、M5 人工 UAT 均保持开放；`WorkerKdfGate` fail closed。

## 2026-12-28 旧状态快照（提交 143549856 时）

- **主线代码基线：** 本次台账校准开始时 main HEAD 为 143549856d273cb7c097f2dcee984f20d3fd6773；文档同步提交会推进 main，但不会改变已启动 Run #126 的 checkout SHA。
- **Product Worker KDF 候选正确性：** [#52211357713](https://github.com/yitao2/tasks-manager/actions/runs/52211357713) 对 SHA b4d82c3cb2b967d6f30bff07b0491a2d676d7cf3 完整 success。非默认 poc-kdf-tests Wasm feature build 和本地 Wrangler Runtime smoke 通过；默认 Worker 的 /__test/kdf-candidate 路由 404 检查也通过。只关闭候选适配器本地正确性项，不代表 Cloudflare Free 远程资源测量。
- **Remote KDF Run #125：** [#52214020335](https://github.com/yitao2/tasks-manager/actions/runs/52214020335) 的 build-and-test success；remote-auth-benchmark 在 cargo fmt --all -- --check 失败，根因为远程 Job Rust toolchain 未安装 rustfmt（cargo-fmt is not installed）。失败发生在 build 阶段，尚未启动 Wrangler Remote Dev，也没有 Cloudflare KDF 请求或 Analytics 数据。
- **修复与 Run #126：** commit 143549856d273cb7c097f2dcee984f20d3fd6773 已为远程 Job 增加 components: rustfmt。[Run #52215952173](https://github.com/yitao2/tasks-manager/actions/runs/52215952173) 使用该精确 SHA；最近一次检查时 build-and-test 仍在进行，尚未进入远程 KDF 执行阶段。部署确认值为 false；本次不授权任何远程 D1 migration 或正式 Worker 部署。
- **Secrets 可用性边界：** Run #125 已通过环境变量非空与隔离 Wrangler 配置检查，说明 GitHub 能向 Job 提供两个 Secret；由于失败在 KDF build 前，Cloudflare Token 的实际 API 权限/有效性尚未验证。
- 不使用 TinyFish，不购买付费计划；当前只验证 Cloudflare Free。若最小 Token 权限不足，保留失败证据并停止，不自动扩展权限。
- BLK-001/013 的 CPU、并发、错误率和内存 P999 数据尚无；WorkerKdfGate 必须继续 fail closed。BLK-004 真实密码登录/Session/初始凭据/首次改密/重置仍受生产算法审批约束。
- BLK-005 远程 D1、生产迁移、正式部署和内部/公网访问开放必须逐项授权。BLK-031 生产 Time Travel、外部加密备份介质与远程恢复/RPO/RTO 证据未完成。M5 隔离人工 UAT 及匿名真实统计样本双人复算也仍未完成。

## 2026-12-27 当前状态校准（优先于后续历史快照）
- **最新 Product Worker：** [#52109826059](https://github.com/yitao2/tasks-manager/actions/runs/52109826059) 对产品代码 SHA `ea13507e442ec927efb69ba852b89d3727776d4f` 完整 success（49 success、1 cache-hit skipped、0 failure）。通过 Rustfmt、正式/隔离 Wasm、Clippy、Worker 原生测试、Rust/npm audit、Age/Wrangler local D1 备份恢复、Topcoat、SSR/Chromium、Session Cookie 故障注入、账号/组织/RBAC/统计 D1 专项与 fresh migrations/ledger。
- **最新 Product Core：** [#52109823653](https://github.com/yitao2/tasks-manager/actions/runs/52109823653) 对同一 SHA 完整 success；新增统计 API 窗口解析器单测通过，Workspace tests/Clippy、analytics 三档 SQLite 容量基准、Identity/Session 与组织/RBAC D1 专项通过。
- **Auth Benchmark POC：** [#52109828206](https://github.com/yitao2/tasks-manager/actions/runs/52109828206) 完整 success；本地 PBKDF2 Web Crypto 参考向量、Wasm 构建和依赖审计通过。该结果不是 Workers Free 远程 KDF 资源测量，也不构成生产算法审批。
- **认证缓存边界：** Product Worker [#52107025836](https://github.com/yitao2/tasks-manager/actions/runs/52107025836) 对 SHA `82f23509763e1593bf381420036d4677f1c329c7` 完整 success；管理员密码重置和首次改密的 KDF fail-closed 503 响应均验证恰好一个 `Cache-Control: no-store`、无 Set-Cookie，且密码 hash、auth_version、Session 和审计状态不变。
- **角色授予 API：** 经理、主管、组长各自 Session 的逐级授予、越级/非直属 D1 Repository Guard 和无权角色拒绝通过；项目负责人自身 Project Scope 授予及跨 Project Scope 拒绝通过。M5 人工逐角色 UAT 仍未执行。
- **唯一产品主线：** `main`；当前产品代码 SHA `ea13507`。验收均为本地 Wrangler、隔离 D1、合成 Session/测试数据，不代表人工 UAT 或生产验收。
- **KDF 边界：** PBKDF2 本地固定向量正确性已通过，不代表 Workers Free CPU/内存/并发测量或生产算法审批；`WorkerKdfGate` 继续 fail closed。
- **灾备边界：** Age + Wrangler local D1 备份恢复与 SQLite 完整性/外键检查通过；生产 Time Travel、外部异地介质、远程恢复和 RPO/RTO 未验收。
- **仍开放 B0：** BLK-001/013（真实 Workers Free KDF 测量与审批）、BLK-004（真实凭据认证闭环）、BLK-005（远程 D1/生产容量/部署/公网入口逐次授权）、BLK-031（生产灾备/异地备份/恢复）。这些不阻塞本地实现、测试、文档与 CI。

## 2026-12-26 当前状态校准（优先于后续历史快照）

- 当前唯一产品主线：`main`；统计/权限与管理员账号创建 KDF fail-closed 浏览器验收分别由 Product Worker #51931656713、#51933737120 全量通过（后者 46/47 success、0 failure、1 cache-hit skipped）。#51933737120 已完成 KDF 提示渲染等待断言稳定化复验，不再处于排队状态。灾备增强代码 SHA `ae993087e768f0e31cd2c5ea524bca83cca69c34` 对应 Product Worker [#51939514837](https://github.com/yitao2/tasks-manager/actions/runs/51939514837) 已完整成功（46/47 success、0 failure、1 cache-hit skipped）；真实 Age/Wrangler 本地 D1 备份恢复、两端 SQLite `integrity_check`/`foreign_key_check`、15 类业务表快照、Worker artifact、SSR/Chromium、账号/组织/Session D1 专项和 28 项 migrations/ledger 全部通过。
- **最新回归补充：** Product Core #51947534636 对 SHA `42197b6e4d14b7d57bed76a3c4f924dadfdf7587` success，凭据读取后账号状态/auth_version 变化时禁止旧快照签发 Session 的 SQL 测试通过。Product Worker #51947711299 对 SHA `e9ac4ebac3e74b2b121c1ee4a33795eda0431aec` 完整成功（46/47 success、0 failure、1 cache-hit skipped），个人/团队/项目统计 CSV summary 与 JSON summary 一致性检查通过；百分比两位小数容差修订已由 Product Worker #51948408552 完整通过（46/47 success、0 failure、1 cache-hit skipped）。
- Product Core #51949383244 对 SHA `f984f30ff9b50f82126addb89453909cc3433586` success：登录来源限流清理与额度预留的两个事务失败回滚测试通过；Worker D1 Batch 运行时故障注入已由 Product Worker #51950036349 完整通过，cleanup/reservation 两种失败均 fail closed、无 Cookie 且 D1 快照不变。
- Product Core Run [#51889032491](https://github.com/yitao2/tasks-manager/actions/runs/51889032491) success：Rustfmt、workspace tests、Clippy、cargo-audit、统计 SQL/Scope/EXPLAIN 回归、migration 0024–0026 与三档容量基准通过。
- 本地 D1 阻塞区间投影已由 Product Core #51898214242 通过；25k tasks/1.5m events/300k updates 压力数据集 Personal/Team/Project blocked-events P95 分别约 90.06/45.46/47.82 ms，均返回单行聚合结果。该结果不替代远程 D1 rows_read/duration/CPU/队列证据。
- **已关闭产品决策：** BLK-016（Asia/Shanghai 与统计窗口口径）、BLK-035（账号终态归档方案 A，API/D1 与 Chromium 真实按钮旅程、重复归档 409、旧 Session 401 均通过）、BLK-037（Session 固定 30 天绝对期限方案 B，不滑动续期、不做原地 rotation）。
- **仍开放的 B0 门禁：** BLK-001/013（Workers Free KDF CPU/内存/并发证据及算法审批）、BLK-004（真实密码凭据认证闭环受 KDF Gate 约束）、BLK-005（远程 D1/部署/公网入口逐次授权）、BLK-031（生产容量、Time Travel、外部备份介质和远程恢复证据）。这些门禁不阻塞本地代码、测试、文档、CI 和隔离环境准备。
- **M3 剩余：** 最新本地 Worker #51939514837 的 20/50/100 用户 × 六 API（Session、个人统计、时间统计、任务列表、未读通知、进度写入）× 3 轮全部通过。100 用户档跨轮最差 P95 分别为 662.0/1,080.1/1,385.2/1,233.0/1,185.5/1,506.2 ms；三轮总耗时 4,439/4,899/4,679 ms。20 用户档三轮总耗时 945/1,149/876 ms，50 用户档 2,279/1,976/2,203 ms。以上是本地 Wrangler D1/Worker 端到端并发结果，不能直接等同 D1 SQL 执行时间；仍须在 BLK-005 单次授权下取得隔离 Cloudflare D1 线上容量数据，未取得远程证据前不宣称 100 用户生产容量已通过。

## 使用规则

- B0：安全、授权、付费或公网发布门禁；不可绕过。
- B1：技术路线阻塞；先验证替代路径，独立工作继续。
- B2：普通问题；自行处理，不打断用户。
- 关闭卡点时必须附验证证据和受影响文档/测试。

## 2026-12-28 代理授权冲突错误分类自动化关闭记录

- Product Worker #779 [Run 52126743471](https://github.com/yitao2/tasks-manager/actions/runs/52128217461) 对 SHA `8b030f479fc03a31ca87a1f986aa1bb709f28567` 完整 success。
- 重叠 Team `task:manage` 代理创建实际返回 409 `delegation_conflict`；普通 D1 `delegation.created` 审计 trigger 故障返回 503 `delegation_unavailable`，且失败 Batch 无半成品授权。
- 技术错误分类自动化已关闭；M5-ORG-008 隔离环境人工演练仍待执行。

## 2026-12-28 Session 签发失败 Cookie 清理已关闭

- Product Worker #727 [Run 52032040106](https://github.com/yitao2/tasks-manager/actions/runs/52032040106)，SHA `5b4c83cab8a0ddfea613f933e0685b9f02c40437`，完整 Job success。
- 两个真实 Worker Runtime HTTP 故障注入分别制造 Session INSERT 与 `session.created` audit INSERT 失败；两者均 503、无 Session/审计部分写入、无未持久化 Cookie；默认 Worker 路由在本地 smoke 中为 404。
- **关闭范围：** 仅本地 feature-gated Worker HTTP + Wrangler local D1 自动化。真实密码登录/KDF、Cloudflare 生产 D1 与正式凭据交付仍开放，不能以本项替代。

## 2026-12-28 账号生命周期自动化验收关闭记录

- Product Worker #779 [Run 52126743471](https://github.com/yitao2/tasks-manager/actions/runs/52126743471)，checkout SHA `8b030f479fc03a31ca87a1f986aa1bb709f28567` 完整 success。已通过本地合成 D1 / Chromium 的账号 disable/enable 权限快照、归档前后 Session/membership/Scope role/双向 delegation 快照、4 条 `delegation.revoked` 事件、任务/审计历史保留，以及归档 Batch 五类故障注入回滚测试。
- 因此 `docs/EXECUTION-PLAN.md` 原列“禁用后权限不可用/重新启用授权恢复”“归档后成员/角色/代理快照”“归档 Batch 事件/成员/角色失败回滚”自动化待补项已关闭。
- M5-ORG-005 / 006 / 007 人工 UAT 仍待执行；Cloudflare 生产 D1、真实凭据、生产 KDF、生产部署和备份恢复门禁不受此本地 CI 结果影响。

## 当前卡点

当前仍需集中跟踪的产品/安全决策：
- BLK-001/013：Workers Free 生产 KDF 真实 CPU/内存/并发验证；正式凭据操作保持 fail closed。这仍是当前认证安全门禁。
- BLK-005：真实远程部署、公网入口、远程 D1 和付费资源操作，继续按准确 commit/资源/动作逐次授权。
- BLK-031：生产备份介质、Time Travel、远程恢复与容量验收仍未完成，不属于待定产品规则。

2026-12-25 已确认并冻结的产品规则：
- BLK-035 采用方案 A：账号先禁用再终态归档；归档原子撤销 Session、团队/项目成员关系、Team/Project Scope 角色及该用户双向代理授权；保留任务/审计和汇报历史；先调整仍在职直属下级；不得归档最后一名有效系统管理员；归档不可恢复。
- BLK-037 采用方案 B：Session 固定 30 天绝对有效期，不滑动续期、不做原地轮换；到期重新登录。
- BLK-016 采用推荐口径：业务时区 Asia/Shanghai、当地零点日期边界、周一起始、默认最近 30 天、快捷 7/30/90 天、最大 365 天、时间区间左闭右开。

决策状态与实施状态分开维护：上述三项不再等待用户选择，但代码、迁移、测试和验收仍须完成。

## 2026-12-25 最新本地 CI 验收校准与产品决策确认

- 当前 main HEAD：e530c13ca5b5621af86ebae2e6689ba4af1bdf1d。该提交仅扩展认证 HTTP Smoke 和 Worker CI 触发标记，没有修改 Rust/SQL 产品源码。
- Product Core Run 51727066674 对产品 Rust/SQL 基线 SHA 1b9b32d86f382954a75da9477c176d3928049a1a 全量通过 13/13；该 SHA 之后至当前 HEAD 未修改 Rust/SQL 产品源码，因此该结果覆盖当前产品 Rust/SQL 源码，但不是对精确 HEAD e530c13 执行的 Core 检查。
- Product Worker Run 51729259851 对精确 SHA e530c13ca5b5621af86ebae2e6689ba4af1bdf1d 全量通过 43/43 步骤，0 项失败，覆盖 Wasm/Clippy、Rust/npm audit、锁定 npm 安装、本地 Age + Wrangler D1 备份恢复、Topcoat artifact、SSR/Chromium、账号/组织/Session D1、100 用户 × 4 API 本地并发、fresh migrations 与 ledger。
- Worker 原生 cargo test --locked --lib 实际执行 34/34 通过；Product Core 13/13 通过。
- HTTP 安全 Smoke 代表性覆盖 23 个动态 API 和 8 个动态页面的匿名响应矩阵，并验证 no-store、安全响应头及不泄露 Cookie/Secret/合成密码；不代表所有路径、CDN 和一次性凭据流程均已完成验收。
- 本轮仅使用本地 Wrangler、隔离 D1 和合成数据；不构成生产 KDF、Workers Free CPU/内存/并发、生产 D1、异地灾备、部署、公网开放或员工 UAT 证据。
- 未关闭的主要技术/发布门禁：BLK-001/013 真实 Workers Free KDF CPU/内存/并发与算法审批；BLK-004 真实员工认证闭环仍受 KDF Gate 阻断；BLK-031 生产备份介质、Time Travel/远程恢复与容量验收。远程 D1、部署、公网入口、付费资源仍须单次授权。
- 已确认的产品决策：BLK-016（Asia/Shanghai 等统计口径）、BLK-035（方案 A 终态归档）、BLK-037（方案 B 固定 30 天 Session、不原地轮换）。三项决策已关闭，代码/迁移/测试验收仍待完成。

### BLK-001：Workers Free 密码 KDF 真实资源验证未完成

- 等级：B1（认证发布门禁）
- 阶段：P0-B
- **最新官方资源约束（Cloudflare Limits，最后更新 2026-12-22）：** Workers Free 每次 HTTP 请求 CPU 上限为 10 ms、每个 isolate 内存 128 MB；网络等待不计入 CPU。Cloudflare 页面说明平均 Worker 约 2.2 ms，但执行认证、SSR 或大型 payload 解析的较重工作通常可达 10–20 ms。该数据是平台背景，不是本项目 KDF 的实测结论；它说明不能假定 600k PBKDF2 或 Argon2id 一定适合 Free CPU budget。
- 密码存储安全基线：OWASP 当前推荐 Argon2id 至少 19 MiB、t=2、p=1；scrypt N=2^17/r=8/p=1；PBKDF2-HMAC-SHA256 600,000 次作为 FIPS 需求下的推荐配置。scrypt 该参数理论工作内存约 128 MiB，已达到 Workers Free isolate 限额，尚未计入 JavaScript heap、Wasm runtime 和业务对象；不能假定有可用余量。
- 影响：不能只凭本地 benchmark、Wasm build 或墙钟耗时冻结生产密码哈希算法；真实目标 Workers Free CPU、并发、错误率和内存证据完成前，生产 PasswordVerifier / PasswordHashGenerator / InitialCredentialIssuer 必须保持 fail-closed。
- 当前结论：候选算法本地/CI 正确性曾通过 Run `50256841536`（native tests、Wasm Clippy/build、依赖审计、PBKDF2 Web Crypto reference vector）；正式业务 Worker 仍以 `WorkerKdfGate` 阻断真实凭据操作。**尚无 Cloudflare 远程 CPU/内存/并发测量数据，生产算法未选型。**
- 可继续工作：现有 `poc/auth-benchmark` 已包含 Argon2id/scrypt Rust-Wasm 与 PBKDF2 Web Crypto 候选、合成参考向量、独立路由和本地/CI；继续完善认证接口、RBAC、登录限流、会话、审计和不依赖真实 KDF 的测试。
- 方案 A：经 commit 级授权，使用现有 Wrangler Remote Dev 对三个候选分别执行冷启动与热请求、并发 1/2/5/10；仅通过本地 `127.0.0.1` 代理发送硬编码合成输入。当前 `poc/auth-benchmark/wrangler.toml` 仅有 `name/main/compatibility_date/workers_dev/preview_urls` 五个根配置项，没有 bindings 或 TOML sections；Workflow 现在将任何新增 section 或未知配置 fail closed。
- 方案 B：若 Free 资源不满足，评估 Workers Paid 的 CPU limit/成本及可能的实际运行费用；必须有用户明确预算/付费决策。
- 方案 C：评估外部 OIDC/Auth Provider 或不同运行环境；比较员工登录体验、用户数上限、成本、数据控制和维护负担。
- 测量门槛：Cloudflare Analytics 至少要关联本次 benchmark Worker 和 commit，记录 CPU P50/P95/P99、wall P50/P95/P99、最大 CPU、错误 outcome 及实际返回的 memoryUsageBytes/wasmMemoryBytes；CPU P95 目标不超过 7 ms，保留 30% 余量。任何 exceededCpu、exceededMemory、Error 1102、请求取消或无法关联的 Analytics 记录均不通过。若内存字段缺失，明确记“峰值未测量”，不能声称通过。
- 观测口径：Workers Logs 提供 `$workers.cpuTimeMs`、`$workers.wallTimeMs` 和 `$workers.outcome`；CPU 和 wall durations 会向下取整到整数毫秒，小于 1 ms 的 CPU 可显示为 0。CPU 不含 I/O wait；Worker JSON 中的 wall time 不可代替 CPU time。Logs/Analytics 聚合值需与脚本报告分开保存。
- 推荐：先准备 A 的隔离 benchmark；仅在用户对具体当前 commit 授权并由仓库所有者手动触发后执行。A 失败后优先比较 C 与 B，不降低密码安全参数。
- 用户决策：尚不需要在当前代码工作中暂停；真实远程 KDF 执行仍需要针对准确 commit 的单次明确授权。只有 A 失败并完成 C/B 成本能力比较后再提交环境/费用决策。

官方参考：
- Cloudflare Workers Limits（10 ms CPU、128 MB memory、典型较重 auth/SSR 10–20 ms）：https://developers.cloudflare.com/workers/platform/limits/
- Cloudflare Workers Logs（CPU/wall/outcome 字段、毫秒取整、7 天保留）：https://developers.cloudflare.com/workers/observability/logs/workers-logs/
- Cloudflare Metrics and Analytics（CPU / Wall P50/P90/P99）：https://developers.cloudflare.com/workers/observability/metrics-and-analytics/
- OWASP Password Storage Cheat Sheet：https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html


### BLK-002：Cloudflare 构建触发策略（已解决）

- 等级：B1
- 阶段：P0-A
- 现状：2026-12-18 已确认 Cloudflare Builds 保持整体禁用，Build Watch Include 收窄为 `DEPLOY-TRIGGER.md`；Exclude 为空。GitHub POC workflow 当前保留 `workflow_dispatch`，并临时增加了仅本地 build/test 的 `pull_request` 路径触发，用于验证 Session 过期测试修复。
- 影响：Cloudflare Builds 不会因普通 push 触发；PR POC job 仅运行本地构建、D1 和浏览器 smoke，不执行远程 KDF、远程 D1 或部署。手动 dispatch 的远程 job 仍要求显式确认输入。
- 处理：Cloudflare Builds 保持禁用；未触发 Cloudflare 构建或部署。待 PR 本地 POC 验收通过后移除 `teamwork-poc.yml` 的 `pull_request` 触发，仅保留 `workflow_dispatch`。
- 验证证据：Cloudflare Dashboard 配置已由用户确认；GitHub workflow commit `228feb0` 与后续 PR 本地验收 workflow 变更。
- 状态：Cloudflare 构建边界已关闭；临时 PR 本地验收触发器待 POC 通过后清理。

### BLK-003：GitHub Actions 手动部署 Secrets 可用性未知

- 等级：B1
- 阶段：P0-A / P0-I
- 现状：workflow 引用了 `CLOUDFLARE_API_TOKEN` 与 `CLOUDFLARE_ACCOUNT_ID`；不能读取 Secret 内容，当前未确认两者是否已配置。
- 影响：不能宣称手动部署工作流已具备可执行条件。
- 可继续工作：CI、本地构建、benchmark、Spec。
- 方案 A：只读检查 Secret 名称是否存在（不读取值）。
- 方案 B：如缺失，由用户在 GitHub Secrets 页面自行添加；不得在聊天中粘贴凭据。
- 推荐：先检查存在性；只有远程部署被明确批准时才补齐。

### BLK-004：POC 模拟身份与正式认证运行时隔离（生产凭据操作仍受 KDF 门禁）

- 等级：B0（公网发布门禁）
- 阶段：P0-D / P0-H
- 现状：POC 模拟用户 ID Session 路由由独立编译期 `poc_session_tests` cfg 隔离，仅本地 POC CI 显式设置 `TEAMWORK_POC_SESSION_TESTS=1` 时编入；正式 Worker 默认构建不得包含模拟身份路由。
- 正式实现：登录、Session 签发/查询/登出、首次/主动改密、管理员重置、管理员/管理者账号创建、首位管理员 Bootstrap 的 API/UI 已接线；D1 Session、账号生命周期、RBAC、审计和限流适配器已有实现。Core Run `51710649767` 对 Rust SHA `90b8d7c` 已 13/13 全量通过。Worker Run `51710652443` 与 `51712187937` 分别因浏览器测试脚本缺陷（详情竞态变量未声明、容量 fixture 重复执行）在第 23 步失败；修复 `44a2c6a`、`08d25cb` 已提交，最新 Worker Run `51713682995` 对 SHA `82f8795` 已启动，当前 6/40 步骤通过。
- 明确能力边界：生产 PasswordVerifier、PasswordHashGenerator、InitialCredentialIssuer 仍使用 fail-closed `WorkerKdfGate`。因此真实登录成功、初始凭据签发、改密和重置不可用；Session API/账号创建路由接线不等于员工认证已可用。
- 影响：不得将 POC 模拟 Session 用于生产；不得通过 mock、固定密码或降低 KDF 参数打开真实凭据操作。当前未部署、未开放公网。
- 依赖门禁：生产 KDF 需先满足 BLK-001/013 的 Workers Free CPU/内存/并发测量与算法批准；远程测量需对准确 commit 取得单次授权。
- 可继续工作：非 KDF 的登录限流、Session/RBAC SQL、安全响应、Origin/CSRF、目录隔离、D1 事务和本地浏览器验收继续推进；不得因 KDF 阻塞而暂停无依赖功能。
### BLK-005：真实远程部署/公网开放需要单独授权

- 等级：B0
- 阶段：P0-I
- 现状：用户尚未针对后续指定 commit 的远程部署或公网开放给出新的明确授权。
- 影响：只执行本地、CI、文档和只读 Dashboard 核查；不触发远程部署、不打开 workers.dev/Preview/自定义域名。
- 可继续工作：全部不需要远程发布的工作。
- 方案：待安全验收通过后，提供目标 commit、目标资源、迁移影响和回滚方式，由用户明确批准一次具体部署。
- 推荐：逐次授权，禁止概括性授权扩大操作范围。
- 用户决策：到达该阶段时再询问。

### BLK-006：认证 benchmark Rust 格式检查失败（已解决）

- 等级：B2（可自行修复）
- 阶段：P0-B
- 证据：GitHub Actions Run `50028974305` 的 `Check formatting and native tests` 步骤失败；job log 显示 `cargo fmt --all -- --check` 报告 `src/lib.rs` 与 `src/runtime.rs` 格式差异，尚未进入单元测试、Clippy 或 Wasm 构建。
- 根因：提交前未执行 rustfmt，属于格式门禁问题，不是算法性能或运行时结论。
- 处理：格式问题已修正。GitHub Actions Run `50032339366` 已通过格式、native tests、Wasm Clippy 和 Worker Wasm artifact build，卡点关闭。
- 影响：只阻塞 benchmark CI 的后续步骤；认证/任务领域 Spec 与 Domain 设计继续并行。
- 用户决策：无。
- 状态：已关闭（2026-12-17），验证提交：`210fe4c5df66662e8997808e4bb9f10c0bc577f6`。

### BLK-007：任务领域首轮 CI 的 rustfmt 检查失败（已解决）

- 等级：B2（可自行修复）
- 阶段：P0-F
- 证据：GitHub Actions Run `50029975842` 在 `Check formatting` 步骤失败；单元测试和 Clippy 因前置格式门禁未执行。
- 根因：初版手写测试断言布局与 rustfmt 输出不一致。
- 处理：根据 Runner 输出修正格式（提交 `56d43bd`、`0817db8`），补充 progress > 100 的范围校验（提交 `52ca65d`）。GitHub Actions Run `50030261488` 已通过 Check formatting、Run unit tests、Run Clippy，卡点关闭。
- 影响：仅阻塞任务领域 crate 的 CI 验收；认证 benchmark 与领域规范继续并行。
- 用户决策：无。

### BLK-008：多层级组织管理、代理授权与任务 reopen（产品决策与当前 Worker 浏览器验收已通过）

- 等级：B1（实现/验收工作项，不再需要用户决策）
- 阶段：P0-C / P0-E / P0-F
- 用户决策（2026-12-18）：允许多名团队负责人；支持经理→主管→组长→成员任意深度的单直属上级链；采用方案 A，允许系统管理员和具备对应 team/project scope reopen 权限的管理者重新打开终态任务；支持限时、限定 scope、不可转授的代理管理。
- 冻结约束：汇报关系、成员关系、永久角色、代理授权相互独立；上级不会因 manager_id 自动继承权限；管理人员只能创建直属下一层角色；代理权限不能超过被代理人当前直接持有权限，不能代理 system_admin，不能跨 scope、不能二次转授；到期/撤销/成员失效/被代理人失去直接权限后立即失效。
- 当前 `main` 实现：team_manager/team_supervisor 角色和逐级授予；RoleManagementService 与 D1RoleManagementRepository；permission_delegations 与 append-only permission_delegation_events；有效权限快照及来源标记；任务事件写入代理 delegator 身份；代理创建/列表/撤销 API；team/project reopen 使用不同权限键；0007 migration 允许到期后重新委派，并限制同一代理人/权限/scope 的重叠授权窗口；不同 delegator 的同权限重叠委派也拒绝，以确保审计来源唯一。
- 验证状态（2026-12-22）：Worker Run `50787088635`（测试 SHA `2700b180f4d23b3126b1bd1b6352a19437f5aa68`）完整通过，覆盖逐级授予/撤销主管角色、成员关系加入/移除/重新加入、代理权限快照来源及撤销后即时失效、代理不可变审计事件，以及完成任务后按 team/project scope reopen 的浏览器/API 旅程。该结果是本地 Wrangler + 合成数据验收，不代表生产登录或远程部署。
- 已完成：角色授予/撤销、代理列表/创建/撤销、直属上级变更与管理页面 UI 已接入；正式 Worker 有管理员/直属下级只读账号目录 API。
- 已实现但未开放：账号创建领域策略、AccountCreationService 和 D1 原子仓储；生产初始凭据签发器与账号创建 HTTP API 未接入（等待 KDF/Session 门禁）。
- 已通过本轮 Worker 验收：`POST /api/auth/logout`；系统管理员账号禁用/启用 Domain/Application/D1 atomic adapter/API 与管理员账号目录 UI。Smoke 验证状态更新、auth_version 递增、全部活跃 Session 撤销、不可变审计原子提交、审计写入失败回滚、重复操作幂等及最后一名 active system_admin 保护。
- 未完成：生产密码 KDF/凭据验证、登录与 Session 签发、首次/强制改密、密码重置、管理员/管理者账号创建 HTTP API 与真实登录 UI；完整认证安全审查及远程 KDF 门禁仍未关闭。
- 当前状态（2026-12-27）：多层级组织/角色授予与撤销、代理 API/UI、成员生命周期及任务 reopen 已接入 `main`。Product Worker #52079262774 的四类角色任务分配与组织/Session 浏览器验收通过；Product Core #52079554787 的 workspace tests/Clippy 和 162 项组织/RBAC/审计 D1 回归通过。生产 KDF/真实登录/Session 签发/改密/重置/账号凭据签发仍受 BLK-001/013 门禁约束；本地自动化不代表生产部署或人工 UAT。

### BLK-009：认证 benchmark 使用了错误的 scrypt crate 参数签名（已解决）

- 等级：B2（可自行修复）
- 阶段：P0-B
- 证据：GitHub Actions Run `50032202484` 的 native test 编译失败；`scrypt 0.12.0` 的 `Params::new` 实际签名为三个参数 `(log_n, r, p)`，初版误传第四个输出长度参数。
- 根因：未按锁定版本 crate API 核对签名。
- 处理：已按编译器诊断修正为三参数调用，提交 `210fe4c`；GitHub Actions Run `50032339366` 已通过 native tests、Wasm Clippy 和 Worker Wasm artifact build，卡点关闭。
- 影响：认证 benchmark 的 native compile/test 以及后续 Wasm build 暂停；任务领域工作线继续。
- 用户决策：无。
- 状态：已关闭（2026-12-17），验证提交：`210fe4c5df66662e8997808e4bb9f10c0bc577f6`。

### BLK-010：任务领域日期校验新增后 rustfmt 门禁失败（已解决）

- 等级：B2（可自行修复）
- 阶段：P0-F
- 证据：GitHub Actions Run `50032695884` 的 Check formatting 发现日期边界测试断言应按多行格式排版。
- 根因：手动补充日期测试时未按 rustfmt 输出格式化。
- 处理：已根据 Runner 输出修正断言格式，提交 `be1db74`。GitHub Actions Run `50032801902` 已通过 Check formatting、Rust 单测、Clippy 和 SQLite migration tests，卡点关闭。
- 影响：仅阻塞任务领域 CI；账号测试 Spec、D1 Schema 和认证 benchmark 继续推进。
- 用户决策：无。
- 状态：已关闭（2026-12-17），验证提交：`be1db74c6ac636121d457eb3d7f1bf05f3ee57b4`。

### BLK-011：账号角色存在重复事实来源（已解决）

- 等级：B1（数据模型决策；已关闭）
- 阶段：P0-C / P0-E
- 现状：总体设计同时出现 `users.global_role`、`team_members.role`、`project_members.role`，专项设计又引入 `roles / permissions / user_roles / role_permissions`。若全部保留，角色变更可能造成多处状态不一致。
- 已形成方案文档：`docs/ACCOUNT-D1-SCHEMA-DRAFT.md`。
- 方案 A：统一 RBAC 表为授权唯一事实来源；`user_roles` 支持 global/team/project scope；team_members/project_members 只表达成员关系；移除 global_role 和成员表 role。
- 方案 B：删除 roles/permissions 关联表，角色固定为 users.global_role、team_members.role、project_members.role，由代码内权限映射负责授权。
- 推荐：A。它与已确定的细粒度 `user:create:direct_report`、资源 scope、未来委派需求更一致，避免多套权限事实；角色数量有限，可通过 seed 固定系统角色，不需要提供用户自定义角色 UI。
- 影响：账号 D1 migration 和角色 API 在冻结前暂缓；认证 Session、任务领域和项目领域可继续。
- 用户决策：2026-12-18 用户明确选择方案 A。
- 实施：新增 `0002_organization_rbac.sql`，创建组织成员关系、RBAC 定义/映射/授权表及 Scope 校验触发器；新增 SQLite 测试覆盖核心约束。
- 状态：已关闭（2026-12-18）；远程 D1 应用仍受 BLK-005 单次授权门禁约束。

### BLK-014：任务 D1 运行时迁移依赖账号/组织基础表（本地完整迁移链已验证，远程仍未授权）

- 等级：B1（数据模型依赖，不阻塞领域查询、应用服务和 Wasm 编译）
- 阶段：P0-E
- 现状：`poc/task-domain/migrations/0001_task_domain.sql` 依赖既有 `users(id)`、`teams(id)`、`projects(id)`。当前账号/组织 D1 migration 尚未冻结和合并；RBAC A 已由用户决定并通过 `0002_organization_rbac.sql` 建立。
- 已完成：正式 `crates/task-domain/migrations/0001_task_domain.sql` 仍依赖 users/teams/projects；正式 `crates/identity-domain/migrations/0001_identity.sql` 已建立 users/sessions 基础表并通过 SQLite 约束测试。正式 `crates/task-worker` 中的 D1 TaskRepository、SessionRepository 和 SessionRevocationRepository 已接入正式 application ports，Wasm 构建/Clippy Run `50218413550` 通过；任务 Batch 原子语义、事件/审计/通知回滚测试通过。
- 暂缓：将 task migration 接入 Worker 的本地/远程 D1 migration 链；teams/projects/team_members/project_members/RBAC 已进入正式 Worker migration；代理授权 `0005_permission_delegations.sql` 和任务事件代理来源 `0006_task_event_delegator.sql` 已在 PR #1 增量添加；真实 Wrangler D1 端到端写入测试未执行。users/sessions/audit_logs migration 仅在 SQLite CI 验证，未应用到远程 D1。
- 原因：不能在任务 migration 中重复创建 users/teams/projects，也不能提前固定与最终 RBAC/成员关系不一致的外键和资源范围。
- 继续条件：组织与 RBAC 基础表现已冻结并由 `0002_organization_rbac.sql` 提供；下一步将 task-domain migration 接入 Worker 本地 migration runner，并验证从空 SQLite/D1 schema 按 0001→0002→task migration 顺序完整初始化。远程 D1 应用仍需用户对具体 migration 明确授权。
- 影响：本地 SQLite 测试和 Worker 空库 migration CI 已覆盖 0001–0009，并通过 Topcoat Worker build 与 migration ledger 检查（Run `50259830469`）。D1 真实远程运行时和远程迁移仍未验收，远程迁移需要单独授权。

### BLK-013：真实 Workers CPU 验证的安全调用通道待确定

- 等级：B0（远程执行授权门禁）/ B1（验证路径）
- 阶段：P0-B
- 当前 benchmark Wrangler 配置已核实：`poc/auth-benchmark/wrangler.toml` 仅声明 `name`、`main`、`compatibility_date`、`workers_dev=false`、`preview_urls=false`；没有任何 TOML table、D1/KV/R2/DO/Service binding 或持久化业务资源。
- Workflow 的远程验证前置步骤已加强：只允许这五个根 key；任何 table section、未知配置键或资源 binding 均 fail closed。这样可防止未来修改 benchmark 配置时悄悄引入远程资源。
- Cloudflare 官方 Local Development 文档明确：`wrangler dev --remote` 将 Worker 上传到临时 Cloudflare 环境，代码在 Cloudflare 基础设施执行；Remote Dev 下已声明的 bindings 会连接远程资源，不能使用本地模拟。因此即使当前配置零 binding，仍然是远程代码执行，不能描述为“本地测试”或“没有远程资源接触”。
- `workers_dev=false` 关闭稳定 workers.dev route；`preview_urls=false` 关闭 Version URLs。Cloudflare 文档明确 Version URL 不是隔离 Preview，它用已上传版本的现有配置和资源，并可公开访问；当前流程不执行 `wrangler versions upload` / `wrangler deploy`，不使用 Version URL。
- Remote Dev Workflow 仅从本地 `127.0.0.1:8787` 代理请求三个合成算法端点，且逐算法停止临时 Wrangler 进程。不得复制/分享临时远程 URL；若命令输出暴露该 URL，CI 失败日志在对外引用前须脱敏。不得新增任何 bindings。
- 方案 A：继续采用 commit 级授权的 Wrangler Remote Dev，使用现有五项零 binding 配置、合成测试向量、本地 localhost proxy；采集 Cloudflare Analytics CPU/wall quantiles、max CPU、memory 字段（仅在实际返回时记录）和 outcome。
- 方案 B：临时创建专用 benchmark Worker 并通过公开 workers.dev URL 访问，需配置高熵访问密钥、限流和清理流程；产生公网暴露风险，不推荐。
- 方案 C：暂缓真实 Workers 资源验证，只保留本地/CI正确性与 Wasm 兼容结论；不能据此选择生产 KDF。
- 推荐：A；如果平台策略不允许在当前配置下 Remote Dev 或无法确认临时执行环境的暴露边界，停止并重新评估，不得切换到 B。C 仅代表延期。
- 影响：KDF 生产选型保持 Blocked；任务领域、账号 Spec、数据模型、统计、组织和本地测试继续推进。
- 用户决策：2026-12-18 曾确认一次性合成 benchmark 的 Remote Dev 执行方向，但未实际启动。当前代码 SHA 已变化，执行前仍需在 GitHub Actions 选择并核对准确 main commit；若授权范围不能覆盖该 SHA，则先取得该 commit 的单次明确授权。

参考：
- https://developers.cloudflare.com/workers/local-development/（Remote Dev 上传代码并使用远程 bindings）
- https://developers.cloudflare.com/workers/versions-and-deployments/version-urls/（Version URL 使用已有资源配置，不是隔离 Preview）
- https://developers.cloudflare.com/workers/configuration/routing/workers-dev/（workers.dev route）
- https://developers.cloudflare.com/workers/platform/limits/（Workers Free CPU/memory limits）


### BLK-015：任务通知事件、收件人隔离与已读闭环（API/UI 与双 Session 浏览器 E2E 已通过）

- 等级：B1（实现工作项；不再需要用户决策）
- 阶段：P0-F
- 用户决策（2026-12-18）：第一版只做 D1 站内通知，不接邮件、IM、短信或浏览器 Push；采用 `docs/NOTIFICATION-SPEC.md` 第 2 节的直接相关人收件人映射。
- 已冻结规则：进展/阻塞/验收申请/完成通知创建者；验收退回通知负责人；截止日期变化和 reopen 通知创建者及负责人并排除操作者；按 `(event_id, recipient_id)` 去重；不因 manager_id 自动通知汇报链，不默认通知所有团队负责人或协作者；禁用/归档用户不接收新通知。
- 一致性：任务主体、TaskEvent、notifications 必须同一 D1 Batch 原子写入；通知失败则任务操作整体回滚。通知读取和已读操作必须绑定认证上下文中的当前用户。
- 当前实现边界：正式 Worker 的 D1 migration trigger 已覆盖任务分配、进展、阻塞、验收申请/退回、完成、截止日期变化和 reopen；当前用户隔离的通知列表、未读数、单条已读、全部已读 API 及 `/notifications` UI 均已接入。前端动态提示已与真实读写能力一致，不再显示旧的“只读”文案。
- 浏览器验收：Worker Run `50787088635` 的完整 Playwright Smoke 已通过双 BrowserContext 收件人隔离、跨用户标记已读幂等、未读数量隔离、单条/全部已读，以及真实任务事件生成通知的流程；同一 run 后续全量 D1 migrations 与 ledger 也通过。旧 Run #331/#332 记录为历史过程，不再代表当前状态。
- 状态（2026-12-22）：通知事件映射、D1 原子写入、当前用户隔离 API/UI、双 Session 收件人隔离与浏览器已读旅程均已通过 `50787088635`。产品功能验收关闭；真实生产认证、发布和运维门禁仍按 BLK-001/004/005/031 管理。
## 已完成的代码审查修复

### 2026-12-18：团队负责人账号授权边界

- 发现一：系统管理员通过普通账号创建流程创建 `team_leader` 时，原逻辑允许 `team_id=null`，会产生无资源范围的管理角色。
- 修复：`team_leader` 创建必须指定有效团队；普通成员的团队可选规则不变。
- 发现二：团队负责人创建直属下级时，原 `AccountActor` 只区分负责人角色和显式权限，未独立表达目标团队有效成员关系。
- 修复：授权上下文增加 `active_team_member_team_ids`；服务端规则分别检查目标团队有效、操作者具有该团队负责人角色、操作者仍是该团队有效成员、并持有绑定同一 team_id 的 `user:create:direct_report` 权限。角色范围优先于成员资格给出拒绝原因。
- 回归测试：`poc/account-domain/src/lib.rs` 与 `tests/account_spec.rs` 覆盖无 team scope、缺少有效成员关系、跨团队角色范围和权限 scope。
- 证据：Account Domain Run #28 `50211029422`，commit `a71065ac23569d18515276d44eb19bc2666fffbb`，格式、单测、Clippy 全部通过。
- 相关提交：`10b63de`、`f8b0b1c`、`be1eb55`、`a71065a`。中间提交的 CI 曾因测试夹具未同步新增字段失败，已在最终提交补齐；最终 Run #28 通过。
- 状态：已修复，不构成待用户决策项。

## 决策记录

| 日期 | 卡点 | 决策 | 结果 |
|---|---|---|---|
| 2026-12-17 | 不采用 Cloudflare Access | 改用 TeamWork 应用内认证 | 已纳入认证设计 |
| 2026-12-17 | 团队负责人能否创建下级账号 | 允许经明确授权的团队负责人创建本团队直属普通成员 | 已纳入账号管理 Spec |

- 组织管理实现下一步：新增 team_manager/team_supervisor 角色与 role:assign 权限，扩展账号创建授权上下文、D1 创建守卫和角色管理 API；验证直属汇报链与逐级授予，不能因 manager_id 自动继承权限。


### BLK-016：统计业务时区与趋势窗口口径（已关闭：实现与自动化验收通过）

- 等级：B1（实现/测试工作项；已关闭）。
- 用户于 2026-12-25 冻结 IANA Asia/Shanghai、UTC instant 存储、上海自然日/周一自然周、默认 30 天、7/30/90 天快捷、365 天上限及左闭右开区间规则。
- 已实现个人/Team/Project 时间统计 API、日/周/月趋势、逾期/按时完成、阻塞时长、逾期龄、临近截止、陈旧任务、当前阻塞原因/阻塞龄及状态/事件不一致计数；Team/Project 查询在 SQL 层复验 Scope。
- Product Worker #52032040106 Step 39 `Verify time-sensitive analytics SQL, Shanghai date boundaries and scope` 对 SHA `5b4c83cab8a0ddfea613f933e0685b9f02c40437` 通过；既有 Product Worker #51976032205、Product Core #51979925456/#51981103018 及 CSV/JSON 回归 #51947711299/#51948408552 提供领域/SQL/独立参考复算/导出一致性证据。
- 19 项个人/Team/Project Scope 时间统计由独立 Python 参考计算对照产品 SQL；自动化范围已关闭。剩余真实匿名业务样本双人复算单独由 `ANALYTICS-REAL-DATA-RECALCULATION.md` 跟踪，不属于本阻塞项。
- 状态：业务口径、实现和自动化验收已关闭；真实业务样本与远程 D1 容量仍分别受样本授权和 BLK-005 约束。

### BLK-017：直属上级变更 API 与 D1 审计验证（已解决）

- 等级：B1（组织管理完整性）
- 实现：`ManagerChangeService`、`D1ManagerChangeRepository`、`PATCH /api/users/{user_id}/manager`、`0009_manager_change_events.sql`。
- 安全：仅系统管理员全局 `user:change_manager`；服务层完整汇报链环检测；D1 trigger 再次阻止自环/祖先环及非 active 经理；更新与审计同批原子提交。
- 验证：应用层单测 + SQLite 迁移测试已加入；等待 Product Core、Worker Wasm、Clippy、全量迁移 ledger 验证。
- 状态：已解决。Product Core Run `50259830379` 与 Worker Run `50259830469` 均通过；覆盖 Rust tests/Clippy、Wasm、Topcoat artifact、0009 migration 和 ledger。


### BLK-018：直属上级维护 Worker 适配器验证（已解决）

- 最新修复：D1 Batch 结果元数据改为显式循环解析，避免 Rust 闭包中错误使用 `?`。
- Rustfmt Auto Fix 已在 commit `ce75a6aea2fb92fbef7ee41d4794203c7cc76205` 成功完成。
- 最新 Rustfmt Auto Fix Run `50259830455` success；Product Worker Run `50259830469` success。
- 状态：已解决；不涉及用户决策。


### BLK-019：任务详情与历史查询 Worker 验证（已解决）

- 实现：`GET /api/tasks/{task_id}`、`POST /api/tasks/events/query`、`POST /api/tasks/updates/query`。
- SQL：任务详情、事件历史和进度历史均重复执行 scope 过滤；事件展示 actor/delegator 来源；ID 游标分页限制 1–100。
- Product Core：commit `9093543dc558a1140d3f7a720acffabbb558cd4b` 已通过 SQL 回归。
- Worker Run `50259830469` success：Wasm/Clippy、Topcoat artifact、全量 D1 migration/ledger 均通过。
- 状态：已解决；后续仅剩 UI 与端到端验收。

## 2026-12-18 最新执行核查

- 当前 PR：#1，Draft，未合并；分支 feature/task-lifecycle-api 最新 head：06c6fe7f50963ac3dfb05a68007197a7ce91fa4f。
- 最新 head Product Core Run 50279487934：success；Rustfmt Auto Fix Run 50279487901：success。
- 最新 head Product Worker Run 50279487976：pending；Rust Worker/D1 POC Run 50279487915：pending；Auth Benchmark POC Run 50279487955：pending。
- 前一 head 91f4e267 的 Product Worker Run 50278776455、Rust Worker/D1 POC Run 50278776434 和 Auth Benchmark POC Run 50278776499 仍在执行。91f4e267 的 Product Core 与 Rustfmt 已成功。
- Product Worker 前一提交 ecb4199 的 Run 50278389503 因 UI smoke 将任务筛选控件错误地从工作台 / 页面检查而失败；已在 91f4e267 将断言改为检查 /my-tasks SSR 页面，等待该 head 的 Worker smoke 结果。
- Rust Worker/D1 POC Run 50277502942 在本地 D1 migrations 和 Session 并发测试后，过期 Session 检查收到 HTTP 404，原测试未接受该响应而失败。已在 06c6fe7f 增加 D1 过期行核验、Worker 存活检查和 fail-closed 响应检查；新 POC Run 50279487915 等待执行。
- Auth Benchmark POC Run 50277502984 在前一 head 完成 native tests、Wasm Clippy/build、Rust/npm 依赖审计和 PBKDF2 Web Crypto 参考向量验证；该结果不包含 Cloudflare Workers 真实 CPU/内存数据。最新 head 对应 Run 50278776499 仍在执行。
- 当前没有执行 Cloudflare Remote Dev KDF 测试、远程 D1 迁移或正式 Worker 部署。对新 commit 的远程 KDF 执行必须在到达门禁时单独取得用户授权。
- 下一步：先等最新 Worker 与 POC 本地验收给出结果；POC Session 过期修复通过后，移除临时 pull_request 触发器，保留 workflow_dispatch；继续实现 /reports 聚合 UI、账号/认证 API 和管理 UI，不因 CI 排队而停止独立工作。

## 2026-12-19 最新执行核查（覆盖此前旧快照）

- 当前正式交付 PR：#1，Draft，未合并、未部署；分支：`feature/task-lifecycle-api`。
- 最近一次已完成 CI 的 head：`8328fb8a263b3f7cc16f6d23c2cab2cdba27d4bb`。
  - Product Core Run `50279778346`：success。
  - Rustfmt Auto Fix Run `50279778308`：success。
  - Auth Benchmark POC Run `50279778492`：success（仅本地/Was m/依赖与参考向量验证，不含 Cloudflare Workers 真实 CPU/内存测量）。
  - Product Worker Run `50279778417`：failure，Wasm、Clippy、Topcoat artifact build 通过；本地 Wrangler smoke 请求根路径时触发 Topcoat Router panic，根因是 UI 页面模块不在 `module_router!()` 的模块树下。
  - Rust Worker/D1 POC Run `50279778355`：failure，Rustfmt、Wasm、Clippy、依赖审计和本地 D1 migrations 通过；Session 过期检查前的 Worker 存活探针请求了不存在的 `/` 路由，返回 404。远程 KDF、远程 D1 和部署 job 均 skipped。
- 已提交修复：
  - `75c8b4db2caf6dbb2c408bea4ddb35afd01153bf`：将 UI 路由模块放入 app router root；将 POC 存活探针改为 `/items`。
  - `0d480a213c8179241be00b53b09145fa95ee41db`：实现个人/团队/项目统计分析 UI。
  - `125ca7043291d241bd3f2301d1d4b6e2c8c01f53`：增加 reports SSR 与统计 API 的 UI smoke 断言。
- 上述修复提交尚未取得新 head 的 CI 结果；不得提前标记 Worker、POC 或统计页面验收通过。
- 本次 Rust 变更所在执行容器没有 `cargo`/`rustfmt` 可执行文件，因此未声称已在本地运行 `cargo fmt --all`；提交前代码按 Rustfmt 常规格式整理，必须以新 head 的 Rustfmt Auto Fix / Product Core / Product Worker CI 复核。后续应优先在具备 Rust 工具链的执行环境完成本地格式化。
- 不执行 Cloudflare Remote Dev KDF、远程 D1 migration 或正式 Worker 部署；新 SHA 的远程 KDF 测试仍需单独授权。
- 下一步：验证新 head 全部 CI；POC 通过后移除临时 PR 触发器；继续账号/权限管理 UI、真实认证路由（KDF 门禁内）、浏览器 E2E、安全审计、备份恢复和负载验收。


### BLK-020：正式 Worker UI 页面路由发现失败（代码已修复，等待 CI）

- 等级：B1（Worker 本地运行时阻塞）
- 现象：head `8328fb8a263b3f7cc16f6d23c2cab2cdba27d4bb` 的 Product Worker Run `50279778417` 在本地 Wrangler smoke 请求根页面时触发 Topcoat Router panic：`module path must be under module router's root`。
- 根因：`module_router!()` 位于 `crate::app`，页面宏此前位于 crate 根的 `crate::ui`，不属于路由发现模块树。
- 修复：在 `app.rs` 中通过 `#[path = "ui.rs"] pub mod ui;` 将页面模块纳入 app router 子树，并移除 crate 根的平级 UI 模块声明；新增中文模块 Rustdoc。
- 修复提交：`75c8b4db2caf6dbb2c408bea4ddb35afd01153bf`；后续统计和管理 UI 也依赖该路由结构。
- 验收：必须由最新 PR head 的 Product Worker 本地 Wrangler smoke 证明根页面及所有 SSR 路由正常。未取得新 head CI 前保持待验证。

### BLK-021：POC Session 本地验收失败（已关闭，Run #123 全部通过）

- 等级：B1（POC 本地验收脚本问题）
- 历史根因：POC 模拟 Session 路由曾使用 Cargo feature gate，但 Topcoat Cloudflare Adapter build 不会向 `cargo worker-build` 转发 feature，导致 `POST /test/session/start` 没有编入 Worker、返回 404。早期额外 liveness probe 与 curl `--fail` 的误判掩盖了真实的前置路由问题。
- 修复：将模拟 Session 路由和 D1 helper 改为自定义编译期 cfg `poc_session_tests`；仅本地 POC CI 的 Clippy/build/smoke 步骤显式设置 `TEAMWORK_POC_SESSION_TESTS=1`。Phase 0 deploy job 不设置该变量，默认及部署构建不会编译模拟身份路由。
- 验收证据：POC Run #123，GitHub Actions Run ID `50468268318`，commit `ab23db48fb4863664d1df3fd3a67732dfe61722f`，完整 job success（22/22 steps）。Rustfmt、Wasm build、Clippy、cargo-audit、npm audit、本地 D1 migrations、SSR/CRUD/Batch/乐观锁、Session/浏览器隔离、过期与撤销断言、D1 导出/恢复及数据比对全部通过。
- 远程 benchmark 与 Phase 0 deploy jobs 均按安全边界 skipped；该结果不包含远程 KDF、远程 D1、部署或生产认证验收。
- 状态：POC 本地验收阻塞已关闭。后续 POC 源码/Workflow 发生变更时由新 SHA CI 再验证，不复用 Run #123 作为未来改动的验收证据。


### BLK-022：当前 PR head 缺少对应 GitHub Actions 运行（CI 证据阻塞）

- 等级：B1（CI 验收通道阻塞，不是当前代码已失败）
- 当前 PR head：`2aeabf1bf975d33dd44429d44406b0ef285a653f`；PR #1 仍 open + Draft，base 为 `main`。
- 当前 head 的 `fetch_commit_workflow_runs` 返回空数组；不得将旧提交的成功/失败结果作为当前 head 的验收证据。
- 最近一次可见的旧 Worker 运行：run `50279778417`，job `155083921871`，head `8328fb8a263b3f7cc16f6d23c2cab2cdba27d4bb`。Rustfmt、Wasm build、Clippy 与 Worker artifact build 步骤通过；失败发生在 Wrangler local smoke 启动阶段。日志明确报错 Topcoat Router `module path must be under module router's root`，Worker 随后 panic，smoke 60 秒未就绪。
- 根因已经定位到 BLK-023：旧提交将带路由宏的 UI/Analytics/Notification/Organization/Task 模块放在 crate 根，而 `module_router!().discover()` 位于 `crate::app`。当前代码已将这些路由模块声明为 `app.rs` 的子模块，并在 `lib.rs` 重导出；从模块树结构上修复了旧运行的发现树越界问题。
- CI 触发边界：当前 GitHub 集成的文件/commit/ref 写入没有产生 PR synchronize workflow run，且没有 workflow_dispatch 写入动作。不能通过反复提交/关闭 PR 的方式制造假验收；已尝试的集成触发路径均未产生新运行。
- 当前处理：继续推进独立代码审查和非 Rust 工作；待仓库原生 push 触发后，必须核对当前 SHA 的 Product Core、Rustfmt、Product Worker 与 POC job，并查看失败日志。用户侧触发 CI 是验证通道约束，不是产品开发停止条件。
- 远程 KDF、远程 D1、Cloudflare 部署和公网开放仍受单独授权门禁约束。

### BLK-023：正式 API 模块未纳入 Topcoat Router 发现树（代码已调整，等待 smoke）

- 等级：B1（正式 Worker API 路由注册风险）
- 旧运行证据：Worker run `50279778417` / job `155083921871` 在 head `8328fb8` 报告 Topcoat Router 模块路径不在 router root 下。
- 旧结构：`module_router!().discover()` 位于 `crate::app`；统计、通知、组织、任务写入与任务读取 API 模块定义在 crate 根，与 Router root 不构成父子模块关系。
- 当前修复：`app.rs` 通过 `#[path = "..."] pub mod ...;` 将 `ui`、`analytics_api`、`notification_api`、`organization_api`、`task_api`、`task_read_api` 纳入 app 子树；`lib.rs` 再通过 `pub use app::{...}` 重导出外部 API 模块，保持 crate 级公开模块路径。
- 当前 smoke 对团队/项目成员目录、个人/团队/项目统计、通知、权限、代理、任务详情及写路由执行未认证探针；期望合法 DTO 请求先到达 handler 并返回 401，另有恶意 Origin 预期 403，用于区分路由缺失、body extraction、Session 和 OriginPolicy。
- 当前 head 尚无新 Worker run；本项未关闭。只有新 head 的 Wrangler smoke 实际通过，才可关闭。
- 不执行远程部署、远程 D1 或 KDF。

### BLK-023：正式 API 模块未纳入 Topcoat Router 发现树（代码已调整，等待 smoke）

- 等级：B1（正式 Worker API 路由注册风险）
- 发现方式：按 BLK-020 的 UI 路由发现故障对全部 `#[route]` 模块进行结构审查。
- 原结构：`module_router!().discover()` 位于 `crate::app`；统计、通知、组织、任务写入与任务读取 API 模块定义在 crate 根，与 Router root 不构成父子模块关系。
- 修复：在 `app.rs` 中以 `#[path = "..."] pub mod ...;` 将 `analytics_api`、`notification_api`、`organization_api`、`task_api`、`task_read_api` 纳入 app 子树；在 `lib.rs` 重导出这些模块，保持 crate 级公开模块路径。
- 回归：`ui-smoke.sh` 对团队、项目、个人统计、通知、任务查询和直属上级 API 发起未认证请求，要求由 handler 返回 401，防止路由未发现时的 404 被漏过。
- 提交：`2522a8a5722e95711093aabc24b1e50426d1b1c5`、`9c37ed068cb4cd7fe1f0f90175583a903e205bc1`。
- 状态：尚无新 head CI；必须等待 Rustfmt、Product Core、Product Worker 本地 Wrangler smoke 通过后关闭。无远程部署或 KDF 操作。

### BLK-022 更新：新 head CI 触发

- 旧记录中的 head 已过时。最新核查 head 为 `9c37ed068cb4cd7fe1f0f90175583a903e205bc1`，PR #1 仍 open + Draft。
- 该 SHA 的 PR workflow runs 与 check-runs 均为空；旧 head `8328fb8` 的成功/失败不能证明当前代码。
- GitHub 集成支持读取 Actions 和重跑已有失败 job，但没有 workflow_dispatch 写入动作；通过集成提交/更新分支不会在当前连接下产生 PR synchronize 运行。
- 这不是停止实现的理由：继续完成代码审查、补齐测试与独立工作；真正的当前 SHA CI 验收仍需要一次由仓库原生 Git push 产生的 PR synchronize 事件。


### BLK-022 更新：CI 触发替代路径验证

- 在不改变正式 PR #1 的前提下，临时创建 Draft PR #17（head 与当时正式分支相同）尝试通过新的 `pull_request: opened` 事件触发 CI。
- GitHub Actions 仍未产生任何新 run；PR #17 已关闭，未合并。此尝试说明单纯由当前 GitHub 集成创建临时 PR 也无法为新 SHA 触发 Actions。
- 当前正式分支最新已提交的管理界面修正为 `150360567d433d6652c85e614112af36c7518851`；正式 PR #1 保持 Draft。
- 不再重复创建临时 PR 或反复关闭/打开 PR。继续按产品计划进行不依赖 CI 触发的代码审查、静态验证和独立实现；Rustfmt/Worker CI 仍必须在原生 Git push 触发后复核。


### BLK-022 最新状态更新（2026-12-19）

- 当前正式分支已推进至本批次异步请求竞态修复；具体 head 以 feature/task-lifecycle-api 当前 GitHub ref 为准。
- 本批次只修改 JavaScript 与 smoke shell，不涉及 Rust 源码；JS 语法解析通过，新增 smoke 静态断言覆盖任务列表版本门控、管理目录版本门控及成员选项 DOM 写入前的有效性检查。
- 当前 head 仍没有对应的 pull_request workflow run。旧 SHA 的 CI 结果不构成本批次验收证据。
- 继续推进不依赖 CI 的审查和实现；不再创建临时 PR 尝试触发 Actions。完整 Worker/ Wrangler smoke 仍需由仓库原生 push 事件触发的 CI 验收。
- 不执行 Cloudflare Remote Dev KDF、远程 D1 或正式部署；这些操作分别受新 SHA 单独授权和正式部署授权约束。


### BLK-022 补充：后续 UI 竞态修复仍待当前 SHA CI（2026-12-19）

- 在无 Rust 工具链的当前执行环境中，继续完成不修改 Rust 的前端可靠性工作：任务列表筛选、任务创建团队/项目候选、账号管理目录及角色/代理/直属上级候选列表均加入请求版本门控，旧 Scope/旧筛选响应不会再覆盖当前页面状态。
- 所有异步结果在写入 DOM 前核对版本；任务筛选在旧请求完成后继续触发最新筛选重载。对应 smoke 静态断言已加入。
- 本批 JS 经 V8 语法解析通过；shell smoke 新增的断言尚未在 Wrangler 完整 smoke 中执行。最新分支 head 仍需仓库原生 push 触发 Product Worker CI。
- 本批没有 Rust 修改、没有远程 KDF/D1、没有 Cloudflare 部署。该 CI 阻塞不影响继续推进其他独立功能。


### BLK-022 最终核查补充（2026-12-19）

- 当前执行批次已进一步覆盖任务创建团队候选查询的过期错误状态：旧请求失败不会再覆盖新团队选择的页面提示。
- 当前批次所有 JS 变更通过 V8 语法解析；smoke 文件包含任务列表、任务创建、管理目录及成员候选版本门控断言。尚未执行完整 Wrangler smoke。
- GitHub Actions 对当前分支提交仍未产生 pull_request workflow run；旧 head 运行结果不能作为本批次验收。不要重复创建临时 PR；需要仓库原生 Git push 事件才能获得当前 SHA 的 CI 证据。
- 认证/KDF、真实账号创建仍是独立产品门禁；新 SHA 的 Workers 远程 KDF 测试须另行明确授权。未部署 Cloudflare、未迁移远程 D1、未开放公网入口。


### BLK-024：我的任务服务端本人相关过滤（已关闭）

- 原缺口：`/my-tasks` 需要同时展示当前 Session 用户负责或创建的任务，不能把整个可见团队/项目任务列表直接作为“我的任务”。
- 当前实现：`TaskListQueryBody.mine_only` 为默认 false 的服务端布尔参数；handler 将其转换为 0/1，并绑定当前 Session 的 `user_id`，SQL 使用 `t.assignee_id = actor OR t.creator_id = actor`，再与原有 team/project/assignee/status/priority、RBAC Scope 及复合游标共同执行。客户端不能传 actor_id。
- 回归：`test_task_list_scope.py` 覆盖本人创建但他人负责、本人与他人创建但本人负责、仅属于可见团队范围的他人任务排除，以及 mine_only + priority 跨页游标保持。
- UI smoke 检查 `mine_only: true`，确保“我的任务”页显式使用本人过滤。相关功能已实现，当前 head 的 Product Core / Worker CI 仍需触发验证。
- 状态：已关闭。后续 Product Core #444 / Product Worker #478 在合并基线验证了当前查询实现与 UI smoke；相关核心查询/测试文件此后未发生变化。

### BLK-022 补充：统计页面改进待当前 SHA Worker 验收（2026-12-19）

- `/reports` 已增加基础维度独立失败处理、资源级错误展示、手动刷新和旧请求版本门控；成功的统计维度不会被其他维度失败清空。
- JS V8 语法解析通过，ui-smoke.sh 已增加对应静态断言；完整 Worker/Wrangler smoke 尚未在当前 SHA 运行。
- 该批次没有 Rust 源码变更；不涉及远程 KDF、远程 D1 或 Cloudflare 部署。


### BLK-022 补充：通知并发刷新修复待当前 SHA 验收（2026-12-19）

- 通知列表在分页加载期间收到已读操作的刷新请求会排队，当前请求完成后执行完整刷新；未读数查询增加请求版本门控。
- JS V8 语法解析通过，ui-smoke.sh 增加对应静态断言；完整 Worker/Wrangler smoke 尚未在当前 SHA 执行。
- 无 Rust 变更、无远程 KDF/D1、无 Cloudflare 部署。


### BLK-022 补充：组织树异常关系可见性修正待 CI 验收（2026-12-19）

- 团队组织树现会显式提示无效直属上级引用和循环/孤立成员数量；异常节点仍会被展示，避免静默丢失。
- JS V8 语法解析通过，smoke 静态断言已加入；当前 head 尚无 Worker/Wrangler CI 运行。
- 无 Rust 变更、无远程 KDF/D1、无 Cloudflare 部署。

### BLK-022 补充：组织树跨团队汇报关系提示语义修正（2026-12-19）

- 复核发现团队成员 API 返回当前团队子集，而 manager_id 表示用户级汇报关系；直属上级不在当前团队目录中可能是合法跨团队关系，不能直接计为无效引用。
- 前端已将目录外上级与自指关系分开提示，避免管理员收到错误的“无效引用”告警；循环/孤立节点仍单独计数并展示。
- JavaScript 与 UI smoke 已同步修改；当前 SHA 尚无完整 Worker/Wrangler smoke 结果。无 Rust 修改、无远程 KDF/D1、无 Cloudflare 部署。

### BLK-022 补充：通知收件人边界测试扩展（2026-12-19）

- `test_task_event_notifications.py` 新增两项 SQLite 回归：汇报链上级和 task_collaborators 不会因普通进展事件被隐式通知；archived 用户不会收到新通知。
- 测试文件提交：`92c2d9665582ba753685a98a5aec93a791856621`。当前 Product Core CI 尚未对新 SHA 运行；不得将新增测试标记为已通过。
- 后续文档同步提交后，PR #1 head 已继续推进；当前 head 以 PR 实时 ref 为准。2026-12-19 对 `d4c7c96be865038132e8ef9ab5e7c6f8cb2fac50` 查询 pull_request workflow runs 仍为空。继续开发不依赖 CI 的工作；不再尝试临时 PR 触发。
- 本批没有 Rust 源码变更；没有远程 KDF、远程 D1 或 Cloudflare 部署。

### BLK-022 补充：管理页面部分失败恢复待当前 SHA 验收（2026-12-19）

- /admin/users 初始化原先将权限、团队、项目、代理记录请求绑定在 Promise.all；任一失败会阻断所有管理模块。
- 已改为独立加载和局部错误提示；权限加载失败时前端清空权限快照并默认不显示可授权操作，服务端仍是最终 RBAC 边界。
- JS V8 语法解析与静态断言待本轮提交后复核；当前 SHA 尚无 Worker/Wrangler smoke。无 Rust 修改、无远程 KDF/D1、无 Cloudflare 部署。

### BLK-025：我的任务服务端优先级筛选（已关闭）

- 原缺口：页面需要按 `urgent/high/normal/low` 筛选优先级，不能只在当前浏览器分页结果内过滤。
- 当前实现：`TaskListQueryBody.priority` 接收可选字符串；Worker handler 仅允许 `urgent`、`high`、`normal`、`low`，非法值返回 400 `invalid_task_priority`；SQL 参数化应用 `t.priority = ?`，不动态拼接 SQL。
- 回归：`test_task_list_scope.py` 覆盖四种合法优先级，并覆盖与 mine_only 和复合游标的组合；`ui-smoke.sh` 静态断言页面控件和请求参数存在。
- 状态：已关闭。Product Worker #478 成功运行 SSR/UI smoke 与浏览器检查；服务端 DTO/白名单/SQL 与 SQLite 组合查询回归已齐备。

### BLK-022 补充：当前 Worker UI 静态检查复核（2026-12-19）

- 对当前分支文件执行 Node V8 `new Function(tasks.js)` 语法解析，结果通过。
- 从 `ui-smoke.sh` 提取并逐项匹配当前 JS、SSR 页面和 CSS 静态断言，共 71 项；全部匹配。该结果只证明静态断言与源码一致，不等于执行了完整 Wrangler Worker smoke、HTTP/CSRF 请求或浏览器 E2E。
- 当前代码 SHA：`tasks.js` `12a7c2f4848327559fe16c055836b4227610afd7`；`ui-smoke.sh` `ab93b1bfe594d294f91abb28b624402f9d4882d9`；`ui.rs` 由当前分支文件读取验证。Product Core 新增通知 SQLite 测试仍未执行。
- 本轮没有 Rust 源码变更；不涉及远程 KDF、远程 D1 或 Cloudflare 部署。

### BLK-022 补充：通知事件矩阵测试继续扩展（2026-12-19）

- 在已有通知边界测试上继续补充：任务分配事件只通知新负责人；解除阻塞事件按当前冻结 Spec 不生成通知。
- 当前新增覆盖共四项：任务分配收件人、汇报链/协作者排除、archived 用户排除、解除阻塞不通知。测试代码已提交（最新测试提交 `ada546d52e9456e6da6d5368b39534813798e79b`），尚未执行 SQLite 测试或取得 Product Core CI 结果。
- 先前 71 项 UI 静态断言与 JS 语法检查仍仅代表静态验证，不替代完整 Worker smoke。


### BLK-022 当前状态校准（2026-12-19 09:57 +0800）

- 通过 PR #1 实时元数据核实，当前分支 head 已推进至 `7e5876668921f6de11b02699ec3b8fe52c70c654`，base 为 `cd580d3a2ff892bcdca8a1590156bfbda3e18c9f`；PR 仍为 open + Draft，未合并。
- 当前 head 的 `pull_request` 与 `push` workflow runs 查询均为空。分支 Actions 列表最近一批运行仍绑定旧 SHA `8328fb8a263b3f7cc16f6d23c2cab2cdba27d4bb`，不能作为当前 head 验收。
- 旧 SHA 的结果：Product Core success、Rustfmt Auto Fix success、Auth Benchmark POC success；Product Worker failure、Rust Worker/D1 POC failure。后续代码已包含 UI Router 模块树和 POC 存活探针修复，但尚无当前 head CI 证明这些修复通过。
- 当前执行容器未安装 `rustc`/`cargo`/`rustfmt`，且无法解析 github.com，不能在本容器 clone 工作树或执行 Rustfmt/Workspace 测试。此限制不构成产品设计决策，不得因此提交未经 Rustfmt 的 Rust 变更；继续推进不依赖 Rust 工具链的审查、文档和测试设计。
- 不重复创建临时 PR 或尝试伪造 CI 触发。当前 head 验收需要仓库原生 Git push 触发 PR synchronize；该触发问题不阻止其他独立工作。
- 未执行 Cloudflare Remote Dev KDF、远程 D1 migration、Worker 部署或公网开放。


### BLK-026：项目任务负责人状态变更必须校验完整成员 Scope（已实现，待最新 CI 验收）

- 原缺口：状态变更策略曾只检查任务负责人是否仍为 team member，没有校验 project task 的 project membership。
- 当前实现：`authorize_status_change` 与 `authorize_progress_update` 共用 `can_assignee_update_task`，并传入当前 Session 授权快照中的 `is_team_member`、`is_project_member` 和任务是否属于 project。project task 必须同时满足 active team membership 与 active project membership；team task 只要求 active team membership；Review 状态和 `task:update:own` 权限也统一检查。
- 回归：`task_policy.rs` 单元测试覆盖项目成员失效、团队成员失效、team task Scope 语义、Review 状态限制和无自身更新权限等组合。
- 状态：策略实现与单元测试已存在，不再是代码未修复卡点；当前 SHA Rust/Worker CI 未取得结果，统一由 BLK-022 跟踪。

### BLK-027：直属上级变更原因服务端非空与长度验证（已实现，待最新 CI 验收）

- 原缺口：此前页面虽要求填写理由，但 API 可能接收空白或过长的 reason。
- 当前实现：`ManagerChangeService::change` 对真实上级关系变化强制要求 reason；服务端先 trim，空值/纯空白拒绝，按 UTF-8 字节长度限制最大 500。理由由服务端写入不可变 manager-change audit/event。API 将 `InvalidReason` 映射为 HTTP 400 `invalid_manager_change_reason`。
- 回归：应用层测试覆盖缺失、空字符串、空白字符、前后空格裁剪、恰好 500 UTF-8 字节、501 字节拒绝及多字节中文边界。
- 状态：API、应用服务和单元测试均已实现，不再是待修复代码卡点；当前 SHA CI 未取得结果由 BLK-022 单独跟踪。

### BLK-028：团队/项目成员关系生命周期 API 与级联授权撤销（真实 Session 浏览器矩阵与 Worker smoke 已通过）

- 等级：B1（组织管理交付缺口，不需要用户决策）
- 对照：产品主计划 ORG-04 要求团队成员加入/移除；ORG-07 要求项目成员邀请已有用户、设置项目角色和移除。
- 历史发现：最初审计时 `organization_api.rs` 只有成员只读路由，角色授予/撤销也不能替代 `team_members` / `project_members` 成员关系写入。该发现已由后续实现覆盖；当前不得继续沿用“没有成员写路由”的旧结论。
- 重要区别：`project_member` 角色授予要求目标用户已经是有效项目成员（0002 migration 的 Scope trigger），角色授权不能代替 `project_members` 成员关系写入；同理，团队角色授权也不能代替 `team_members` 成员关系。
- 新增安全发现：`authorization_repository.rs` 在解析权限时会以成员关系 active 状态过滤永久角色和代理权限，但单纯将成员状态设为 inactive 并不会撤销旧 `user_roles` / `permission_delegations`。如果之后重新加入，旧记录可能再次变成有效授权；团队成员重新加入还可能令此前未停用的旧项目成员关系重新可用。
- 必须采用永久撤销语义：移出项目时，原子撤销该 Project Scope 下目标用户的全部有效角色，以及目标用户作为 delegator 或 delegatee 的代理记录；移出团队时，级联停用该团队下的全部项目成员关系，并撤销 Team + 所有下属 Project Scope 的目标用户角色和代理。代理撤销需写入 `permission_delegation_events`；成员操作和所有撤销/审计必须处于同一 D1 原子批次。
- 重新加入只恢复成员关系，不自动恢复旧角色、旧代理或旧项目成员关系。必须通过新的授权操作产生新的角色/代理记录；重新加入团队后仍需逐个重新加入项目。
- 实施规格：新增 [组织成员关系管理 Spec](ORGANIZATION-MEMBERSHIP-MANAGEMENT-SPEC.md)，包含 API、管理权限矩阵、成员移除原子操作、重新加入语义、审计与并发测试要求。方案采用新增 team-scope `team:manage_members`，仅授予 manager/supervisor/leader 层级角色，并强制直属下级校验；项目成员沿用既有 `project:manage_members`。
- 当前能力：已存在账号可通过正式 PUT/DELETE 成员 API 加入/移出团队与项目；候选查询、成员管理 UI、D1 同批次级联撤权、代理撤销事件和审计均已落地。旧任务及历史记录保留，移出后历史 Scope 授权不会在重新加入时复活。
- 测试要求：跨团队/跨项目越权、重复加入、重复移除、角色与成员关系分离、成员移除后角色/代理永久失效、重新加入不恢复历史授权、团队移除级联所有下属项目、任务历史保留与访问撤销、并发成员状态变化和 D1 批次失败回滚。
- 当前实现：`MembershipManagementService`、D1 成员关系仓储、四个 PUT/DELETE Worker 路由、候选账号查询与成员管理 UI 均已存在。团队管理校验 `team:manage_members` + 直属汇报关系；项目管理校验 `project:manage_members` + 操作者 team/project 成员资格；项目加入同时要求目标用户仍是所属团队成员。
- 级联语义：成员状态触发器在同一 SQLite/D1 语句事务中，永久撤销目标 Scope 的 user_roles 和目标用户作为 delegator/delegatee 的 permission_delegations；团队移除级联关闭所属全部项目成员关系；代理撤销写入 append-only `permission_delegation_events`，成员操作写入 append-only audit_logs。重新加入不恢复旧角色、代理或项目关系。
- 回归：新增迁移/SQL 测试覆盖四种角色层级、管理员绕过、直属下级限制、项目 team membership、重复加入/移除、inactive 账号拒绝、角色/代理双向撤销、重新加入不恢复历史授权、失败审计回滚和事件 append-only；Worker smoke 增加四个写路由的未认证 401 探针。
- 验收结果（2026-12-22）：Worker Run `50787088635` 通过真实 Chromium Session 验证经理对直属下级的团队/项目成员加入、移除、重新加入；非直属用户返回 404，跨团队越权返回 403；重新加入不会恢复已撤销的 Project Scope 角色；代理撤销后下级下一次权限读取立即不再包含 delegated grant。最终 D1 快照检查成员/角色/代理状态、级联审计与代理创建/撤销不可变事件 actor/delegator/delegatee。账号禁用审计失败回滚另由同一完整 Worker Smoke 通过。
- 状态（2026-12-22）：ORG-04/ORG-07 成员生命周期、层级授权与永久撤销/重新加入语义的真实 Session 浏览器验收通过；相关产品功能项关闭，无用户决策项。后续仅在新的成员/权限逻辑改动时重新跑当前 SHA CI。


### BLK-022 补充：当前分支 UI 静态验收复核（2026-12-19）

- 核对基准：PR #1 当前 head `8a228e6392ae32a93a583711e0b32a978dd0f81d`。
- 使用 Node.js 22.16.0 对当前 `crates/task-worker/src/assets/tasks.js` 执行语法解析，`new Function(source)` 通过。
- 从 `crates/task-worker/scripts/ui-smoke.sh` 提取静态 `grep -Fq` 断言，并分别对当前 `tasks.js`、`app.css`、`ui.rs` 源码核对，共 74 项，74/74 匹配。
- 这只证明当前 smoke 脚本中的静态源码断言均能匹配；不代表已执行 Wrangler Worker、SSR HTTP 路由、Origin/CSRF、D1 或浏览器 E2E。
- 当前 head 的 `pull_request` 与 `push` workflow runs 仍为空。不得将旧 SHA 的 CI 结果当作当前 head 验收。
- 本轮没有修改 Rust 源码；没有执行远程 KDF、远程 D1 migration、Cloudflare 部署或公网开放。

### BLK-024 / BLK-025 状态更正（2026-12-19）

前述“待修复/待实现”状态已被后续实现覆盖。当前源码核查确认 mine_only、priority DTO、验证、SQL 和 SQLite 回归均已存在。两项转为实现完成，当前 SHA CI 仍由 BLK-022 单独跟踪；不要继续把两项列为未实现工作。

### BLK-030：统计 CSV 与审计列表/导出（API/UI 与浏览器真实下载验收已通过）

- 等级：B1（产品功能缺口，不需要用户决策）
- 对照：产品主计划 ANA-06 要求授权范围 CSV 导出；ORG-08 要求登录/账号/角色/团队/项目敏感操作审计，并可按操作者/目标/时间查询；API 清单 Audit 要求 list/export 且仅授权管理员可用。
- 当前实现：三类统计 CSV（个人、团队工作量、项目进度）复用对应 JSON 查询的 Session actor 与 RBAC Scope；审计 JSON 列表与 CSV 导出使用独立 `audit:read` / `audit:export` 权限、过滤白名单、复合游标和敏感 metadata 脱敏；导出成功会追加审计事件。
- UI：`/reports` 提供三类 CSV 下载入口；`/admin/users` 提供受权限控制的审计查询、筛选和 CSV 导出入口。CSV 编码器含 UTF-8 BOM、CRLF、RFC 4180 转义、公式注入防护和 5,000 行 / 10 MiB 上限。
- CI 证据：Product Core Run `50783188081`（SHA `f430c54f76df0014dcc8ec198829fae787194f62`）成功；Product Worker Run `50787088635`（SHA `2700b180f4d23b3126b1bd1b6352a19437f5aa68`）完整成功。Worker run 覆盖全部本地 Smoke、真实 Age + Wrangler `--local` D1 备份恢复联测和 migration ledger。
- 浏览器验收：Run `50787088635` 在真实 Chromium 中分别下载个人、团队、项目 CSV，并校验文件名、UTF-8 BOM、固定列顺序和数据行；审计 CSV 下载校验敏感字段不输出，成功导出会生成 `audit.exported` 审计事件。该结果覆盖本地合成身份与已授权 Scope，不等于生产员工数据验收。
- 状态（2026-12-22）：个人/团队/项目统计 CSV 与管理员审计 CSV 的浏览器下载旅程已通过 Worker Run `50787088635`；核心导出功能验收关闭。20–100 人真实 Cloudflare 容量和生产登录场景仍未验收。

### BLK-031：系统设置与安全备份恢复入口（本地 Age + Wrangler D1 联合恢复已通过，生产/异地灾备仍待验收）

- 等级：B1（可运维性与灾备缺口，不需要用户决策）
- 对照：产品主计划 `/admin/settings` 要求管理员系统配置、导出和备份入口；最终验收要求 D1 导出、恢复到新库、关键关系与抽样数据一致。
- 当前实现：正式 Worker 已注册 `/admin/settings`，并提供只读 `GET /api/admin/settings/status`、`GET /api/admin/backup/status`、`GET /api/admin/backup/runbook`。页面不执行远程 D1 export/import/restore、不读取 Cloudflare Secret；未登记外部密文 manifest 时明确返回 `not_registered`。仓库已有 `backup-d1.sh`、`verify-d1-backup.sh`、`restore-d1-local.sh` 和 mock/真实 Age + Wrangler `--local` 联测。
- 官方能力核查（2026-12-19）：Cloudflare D1 Time Travel 在 Workers Free 保留最近 7 天、可恢复到任意分钟；自动启用，不额外收费，但要求 D1 使用 production storage backend。旧 alpha backend 仍走 legacy snapshot backup。见 [D1 Time Travel](https://developers.cloudflare.com/d1/reference/time-travel/)。本仓库沿用 Wrangler，官方命令为 `wrangler d1 info <DB>`、`wrangler d1 time-travel info <DB>` 和 `wrangler d1 export <DB> --remote --output <FILE>`；导出期间会阻塞其他数据库请求。REST Export 需要 D1 Write 权限并需持续 polling；见 [D1 Import/Export](https://developers.cloudflare.com/d1/best-practices/import-export-data/) 与 [D1 Export API](https://developers.cloudflare.com/api/d1/methods/export/)。
- 已完成：新增 `crates/task-worker/scripts/backup-d1.sh`，拒绝 alpha backend/缺少 bookmark，先导出到受限临时目录，再加密并解密 SHA-256 校验，只有验证成功才保留密文与 manifest；拒绝把私钥或备份输出放入 Git 仓库，且在创建备份目录前拒绝把私钥放入备份输出目录。新增 `verify-d1-backup.sh`，可核对密文 SHA-256/字节数并流式解密核验明文 SHA-256，不落地明文；拒绝仓库内密文/manifest/私钥，并要求私钥与密文分离存储；manifest 必须严格匹配 12 个字段白名单，拒绝未知、重复、缺失或非规范字段。新增 `test-backup-d1.sh`，覆盖 production 成功控制流、alpha 和无 bookmark fail-closed、加密校验失败清理、独立核验器篡改检测、未知/重复 manifest 字段、manifest 落位失败时删除孤立密文、备份目录与私钥路径拒绝及文件名格式；已接入 Worker Product CI。
- CI 证据：commit `4ab255e` 的 Product Worker Run `50453635477` 已通过正式 Worker Rustfmt、Wasm、Clippy、artifact build、mock 备份/恢复回归、真实 Wrangler 本地 D1 restore read-back、Topcoat SSR/API smoke、全量本地 migration 和 migration ledger。该 run 不属于当前 POC liveness 修复的 `48eef03` SHA。
- 推荐方案：Free-first 两层机制：D1 Time Travel 用于最近 7 天近点恢复；受控终端用 Wrangler 导出 SQL、Age 加密后保存到 Cloudflare 账号/数据库之外的独立介质。第一版不将 Cloudflare API Token 放入 Worker，不创建 R2/Workflow/付费资源，不通过浏览器触发远程导出/恢复。
- 恢复边界：Time Travel restore 是破坏性原地覆盖，会取消正在执行的查询/事务；生产恢复必须在独立 CLI 维护窗口执行，事先记录当前 bookmark，由操作者/复核者确认，恢复后核对 migration ledger、身份/组织/任务/通知/审计关系。SQL 备份优先导入独立 D1 做验证；切换生产绑定、创建远程 D1、远程 migration 和部署分别需要单独授权。
- 实施规格：`docs/ADMIN-SETTINGS-AND-BACKUP-RESTORE-SPEC.md` 定义只读设置页、状态/manifest/runbook API、加密离线备份、恢复步骤、季度恢复演练和验收矩阵。
- 最新本地集成证据：Run #331（SHA `6c5dd0e`）的步骤 12/13 均成功：真实 Age identity 加密/解密与篡改/错误身份验证通过；真实 Wrangler `--local` D1 导出、Age 加密、解密并恢复到另一隔离本地 D1，比较 15 类表（fixture、users、teams、team_members、projects、project_members、user_roles、tasks、task_collaborators、task_updates、task_events、notifications、sessions、audit_logs、manager_change_events），并检查预期行数、通知收件人及 Session 哈希。Run #332 正在当前 SHA `5ec647b` 重跑全流程。生产 D1 backend、Time Travel bookmark、外部密文介质登记和远程恢复仍未执行。
- 状态：`/admin/settings` 只读 UI/API、加密导出、独立核验和本地恢复脚本均已实现。Worker Runs `51710652443`、`51712187937` 的 Age + Wrangler 本地 D1 备份恢复与 restore read-back 前置步骤均通过；两轮随后分别因 smoke 测试脚本缺陷失败。当前 Worker Run `51713682995` 正在重跑完整本地验证。生产 backend/Time Travel、外部独立密文介质登记和远程恢复仍未执行。

### BLK-032：我的任务列表截止日期筛选（已实现，Product Core / Worker CI 通过）

- 等级：B1（产品计划功能缺口；实现和 CI 验收已完成）
- 对照：产品主计划 `/my-tasks` 明确要求状态、优先级、截止日期筛选与稳定分页。
- 实现证据：`TaskListQueryBody` 已包含 `due_date_from` / `due_date_to`；handler 调用 `validate_task_list_due_date_filter`，严格校验真实公历日期、空值规范化和 from <= to，使用稳定错误码拒绝非法输入。
- SQL：`task_list.sql` 使用参数 `?11` / `?12` 执行 `due_date >= ?11` / `due_date <= ?12`，与 mine_only、priority、status、team/project/assignee Scope 和稳定复合游标组合；启用任一边界时 NULL due_date 不匹配。
- UI：`/my-tasks` 工具栏已有“截止日期从/至”两个 date input、清除操作和无截止日期提示；筛选变化会重置游标，并保留防抖、pending refresh 和请求版本门控。
- 测试：纯 Rust 日期校验覆盖闰年、非法日期、空格/时间后缀和反向区间；SQLite/Python 回归覆盖仅下界、仅上界、闭区间、NULL 日期、mine_only/priority 与跨页组合；Worker smoke 断言请求参数和 UI 资产。
- CI 证据：commit `4ab255e` 的 Product Core Run `50453635496`（Rustfmt、workspace tests、Clippy、全量 task-domain Python/SQLite tests 和 identity/RBAC migration tests）与 Product Worker Run `50453635477` 均通过。
- 状态：BLK-032 关闭。当前 PR head `48eef03` 仅变更 POC smoke 与 README；未修改日期筛选代码。

### BLK-022 补充：同步 main 分支最新执行台账（2026-12-19）

- main 在本功能分支分叉后仅新增三个文档提交：9ab1c74（Worker 验收失败记录）、b975fbe（Worker 路由/Session smoke 卡点）、cd580d3（GitHub 分支与 CI 状态）。本次将 main 当前 HEAD cd580d3a2ff892bcdca8a1590156bfbda3e18c9f 作为 PR 分支合并提交的第二父节点纳入历史。
- 三份台账以本分支的后续完整记录为准；main 的旧 BLK-016/017 编号与当前分支已重新分配的编号不同，不复制过期状态覆盖最新卡点。
- 合并后 PR 分支不再落后 main。PR #1 仍处于 Draft；当前 head 尚无对应 Actions check run，且完整 Worker / Wasm / Clippy / migration / Wrangler smoke 验收未取得结果，因此不得直接合并到 main。


### BLK-022 / BLK-021 / BLK-023 当前状态更新（2026-12-19）

- 当前 PR #1 仍为 open + Draft；当前 head 为 `1edcf12add3ff02b26cb5b00f5afa56f02721d5b`。
- commit `4ab255e` 的 Product Core Run `50453635496`、Product Worker Run `50453635477` 和 Auth Benchmark POC Run `50453635479` 均通过。
- Product Worker Run `50453635477` 通过正式 Worker Wasm、Clippy、Topcoat SSR/API 路由 smoke、真实 Wrangler 本地 D1 合成 SQL restore/read-back 和全部本地 D1 migration/ledger；Router 模块发现树风险 BLK-023 在该提交已获得实际 smoke 通过证据。后续提交仅改 POC smoke/README 与文档，未修改正式 Worker 路由实现。
- Rust Worker/D1 POC Run `50453635484` 在 `4ab255e` 通过 Rustfmt、Wasm 构建、Clippy、cargo-audit 和全量本地 D1 migration；前置 CRUD/Batch/并发 Session 已执行，失败发生在 Session 到期后额外添加的 liveness probe 返回 404，导致后续过期身份与 D1 export/restore 未执行。
- commit `1edcf12` 已删除 POST `/submit` / 无 Cookie GET `/items` 这类冗余探针，改为在此前已用有效 Session B 验证成功的同一 GET `/test/session` 路由上检查过期 Cookie 不再返回身份。当前 head 尚无对应 Actions run，BLK-021 仍待完整 POC CI 验收。
- GitHub 浏览器会话已连接；手动 workflow_dispatch 尝试在运行启动前被 TinyFish automation 钱包余额不足阻止。没有触发远程操作，也没有修改 `confirm_deploy` / `confirm_remote_test`；下一次仅在本地验证路径使用这两个输入的 `false` 值。
- 不创建临时 PR，不通过连续无意义提交制造假验收；不执行远程 KDF、远程 D1、Cloudflare 部署或公网开放。

### Worker API 认证/资源 Scope 静态盘点（2026-12-19）

- 已检查 `app.rs`、`task_api.rs`、`task_read_api.rs`、`organization_api.rs`、`analytics_api.rs`、`audit_api.rs`、`notification_api.rs`、`settings_api.rs`、`user_directory_api.rs` 的全部 API route 和共享 handler。
- 暂未发现匿名业务读写入口。任务详情/历史先按 actor ID 校验任务可见性；成员候选和成员变更先认证，再经 Scope/直属汇报关系服务与 D1 guard；设置/备份状态要求全局 system:admin；分析/导出/通知/用户目录按 RBAC、资源 Scope 或收件人隔离。
- UI 页面路由仅渲染应用壳；`/admin/settings` 单独验证管理员身份。页面壳可被未登录用户请求，不表示业务 API 对匿名开放。
- 状态：静态审查通过；最新 PR HEAD 未重新执行 Actions，真实浏览器 Session/CSRF/Origin 与端到端攻击面验收仍待 CI/授权测试通道。该审查不关闭 BLK-022，也不替代 V1 最终安全验收。

### BLK-021 / BLK-022 最新状态（2026-12-19，持续执行）

- POC Run #115（`50459419690`，head `71327e11`）已结束：Rustfmt、Worker Wasm build、Clippy、cargo-audit、npm audit 与本地 D1 migrations 全部通过；失败发生在过期 Session HTTP smoke。日志中的最终请求虽未显式传入 curl `--fail`，但对预期 HTTP 404 仍以 curl exit 22 结束，说明默认 curl 配置影响了该请求。
- 已在工作流对应的单次请求上将 `--disable` 放在 curl 首参数，隔离用户级 curl 配置；HTTP 404 因此按普通状态码读取，再由脚本检查响应不含过期用户身份。修复提交：`1c55f718af8aad147dd77c5e379d28d194ddd978`（`fix: 隔离 Curl 默认配置避免误判预期 404`）。POC Run #116（`50460856956`）已自动触发，当前待完成；在完整 run 成功前不关闭 BLK-021。
- Run #115 的 D1 导出/恢复步骤因前置 smoke 失败而跳过；Run #116 必须继续执行并验收该步骤，不能只看 Session 断言通过。
- 已将 main HEAD `4ebb110905c09e7a47bb3a0aecd3a7b42eb0d9b9` 纳入产品分支历史，合并提交 `fa810ba30cc3dc0e876eaa738894b9b35b3066e5`；GitHub compare 结果为 ahead 479 / behind 0，merge-base 已更新为当前 main。主线三份执行台账仍以功能分支内容为准，保留其后续更完整记录。
- PR #1 仍 open + Draft，head `fa810ba`，GitHub 当前仍报告 `mergeable=false`。虽然分支已不落后 main，但 PR 未通过完整验收且仍为 Draft；继续检查该 mergeability 状态，不擅自改为 Ready 或合并。
- 本轮没有执行远程 KDF、远程 D1 migration、Cloudflare Worker 部署或公网开放。

### BLK-021 / BLK-022 / BLK-028 / BLK-031 最新状态（2026-12-19）

- POC Run #116（`50460856956`，SHA `1c55f718`）完整失败在 Session 过期后的 HTTP smoke；Rustfmt、Wasm、Clippy、npm/cargo audit 和本地 D1 migration 均通过。旧命令的 404 被 curl 以 exit 22 结束，虽原意允许 404，实际测试流程未能继续到 browser smoke 与 D1 export/restore，因此 BLK-021 仍打开。
- 已移除过期 Session 探针的 curl 命令，改用 Node 24 原生 Fetch 读取 status/body；对 200 未认证页或 404 fail-closed 响应进行明确分支断言，并继续检查正文不泄露用户身份。修复提交 `8ea931ee6a160473c93be5b61913f431868edfd3`，POC Run #117（`50461853349`）正在运行；只有完整 browser smoke 与后续 D1 导出/恢复/数据对比通过后才关闭 BLK-021。
- 正式 Worker 本地认证 E2E 已加入 `ui-smoke.sh`：隔离 Wrangler D1 全量迁移后注入两个合成账号与有效/过期 Session，验证管理员 `GET /api/auth/session`、普通成员 Session、管理员目录访问、成员目录 403、过期 Session 401，以及密码/Token/TokenHash 不回传。测试提交 `533376767c7355876757859ac0ef39b2aed35f02`。首次 Worker Run #284（`50461383456`）在执行测试前因 Wrangler 4.142 不支持 `d1 migrations apply --force` 而失败；已移除该参数，非交互 CI 会自动跳过确认。修复提交 `95abbfe38812006c94e4abc69ace89ba74580cd8`，对应 Worker Run #287（`50461846621`）排队中。认证 E2E 在最新 head smoke 成功前不标记通过。
- 真实 Age 加密集成回归新增于 `crates/task-worker/scripts/test-backup-d1-age.sh`，由临时 Age 身份进行实际加密、解密摘要验证、错误密钥拒绝、密文篡改拒绝；Wrangler 只 mock 导出/本地导入适配，不访问 Cloudflare D1。CI 接入提交 `9473d16ae0746ea20cfd0d49a18604dec5978afc`。在该 SHA 的 Worker Run #286（`50461627858`）中，真实 Age 集成步骤已通过；Worker 全部流程仍运行中，且该 run 使用修复 `--force` 前的旧 smoke 文件，不能取代 Run #287。
- Product Core Run #310（`50461846556`，SHA `95abbfe38812006c94e4abc69ace89ba74580cd8`）已通过 workspace fmt、测试、Clippy、任务事务语义、身份 Session Schema、组织/RBAC/audit migration 检查。
- 当前 PR #1 仍 Open + Draft；feature 分支相对 main behind 0。Product Worker Run #287 和 POC Run #117 尚未结束；本记录不把进行中的 CI 描述为通过。
- 以上 Age 测试仅证明临时数据的密码学与本地恢复流程；真实生产 D1 导出、异地独立密文介质、远程 Time Travel 恢复仍未执行，需逐项授权/验收。

### BLK-021 / BLK-022 / BLK-028 / BLK-031 状态补充（Run 288）

- 正式 Product Worker Run #288（`50462200937`，SHA `ce21e57f4e082f72d3a49c6003ccc6b6be9133d3`）完整成功。Rustfmt、Worker Wasm、Clippy、Age 加密与解密校验、隔离恢复脚本、Topcoat artifact、真实 Wrangler 本地 D1 restore/read-back、SSR/API smoke、完整本地 migrations 与 ledger 均通过。正式 Worker 已从本地代码构建/路由阻塞转为具备可复现的 CI 验收证据。
- BLK-028 的认证/目录最小 Session E2E 现已在 #288 smoke 通过：真实 Topcoat `__Host-session` Cookie 对应本地 D1 有效 Session；管理员 Session 获取身份与目录成功，普通成员访问全局目录被 403，过期 Session 返回 401，响应不包含密码哈希/Token/TokenHash。只关闭本地 Session/RBAC smoke 子项，不关闭生产认证、创建账号端点或完整浏览器用户旅程。
- BLK-031 的 Age 真实密码学单测在 #288 通过，但该脚本的 Wrangler metadata/export/import adapter 仍有 mock；#288 中另有真实 Wrangler 本地 D1 恢复（Age mock）通过。为验证两者联动，已添加 `test-backup-d1-wrangler-age.sh`，将真实 Age 加密和真实 Wrangler --local D1 export/import round-trip 组合；CI wiring commit `bc9038e24828acfc176ee9886f6554c8dce5087a`，Worker Run #289（`50462222641`）正在执行。只有 #289 联合测试全通过后，才将合成数据端到端联测标记为完成；生产数据异地灾备依旧未完成。
- POC Run #117（`50461853349`，SHA `8ea931ee`）仍失败在 Session smoke：原生 Fetch 过期 Session 探针不再是问题；日志最终的 curl exit 22 来自此前 Session 轮换后旧 Token/登出后旧 Token 仍使用 `curl --fail` 的断言请求。已统一增加 `assert_session_unauthenticated`，对旧 Token、并发轮换旧 Token、登出 Session 和过期 Session 使用 Node Fetch 读取 200/404，并验证响应不泄漏身份。修复提交 `481b0256fb25030527712e44e6e22a0b8af75359`，POC Run #118（`50462545996`）运行中；BLK-021 仍打开，直到其浏览器 smoke 与 D1 导出/恢复/数据对比成功。
- Product Core Run #311（`50462200946`，SHA `ce21e57`）成功。当前 PR #1 仍 Open + Draft，feature 分支 behind main = 0；不将上述功能视为已合并 main。
- 生产 KDF CPU/内存/并发、登录/登出/改密及 Session 签发、账号创建/禁用/重置 HTTP 生命周期、真实员工浏览器旅程、安全/负载与远程灾备仍未完成。没有运行远程 KDF、远程 D1 migration、Worker 部署或开放公网。


### BLK-021 最终关闭记录（2026-12-19）

POC Run #123（`50468268318`，SHA `ab23db48fb4863664d1df3fd3a67732dfe61722f`）已完整成功，前述路由编译门控修复和 Session 过期/撤销测试均已通过。此前文档中“等待 Run #116/#117/#118”的记录为历史过程，均由 Run #123 的完整成功结果覆盖。该关闭仅针对独立 POC 本地技术验证，不等于正式 Worker 的认证闭环、生产 KDF 或远程环境验收完成。

### 2026-12-21 当前分支与 Worker 验收校准（覆盖以上历史 CI 状态）

- 当前执行分支：`feature/task-lifecycle-api`；PR #1 仍 open + Draft。当前代码产品基线包含本轮真实浏览器回归补强；当前 Worker workflow 已恢复按需触发，不在每次功能分支 push 时自动构建。
- Product Core 最近一次通过 Run `50783188081`（SHA `f430c54f76df0014dcc8ec198829fae787194f62`）。其后本轮变更集中在浏览器 smoke、CI 触发策略和文档，没有新增 Rust 产品逻辑；如再有 Rust 改动，仍必须重新执行 Core。
- Worker Run `50784535175`（SHA `c597df3f0b49dd22ba12c9ac15224da0c7988449`）已结束为 failure。Rustfmt、Wasm、Clippy、Playwright 安装、备份防护、真实 Age 密码学、真实 Age + Wrangler 本地 D1 业务数据导出/恢复、独立本地恢复步骤均通过；失败在代理权限浏览器断言。代理创建 API 返回 201、代理人权限 API 返回 200，但测试等待与第二次快照读取不一致。不能据此认定代理权限已通过，也不能反向认定服务端拒绝授权。
- 该次 smoke 在代理断言处提前退出，因此后续个人/团队/项目统计 CSV 浏览器下载、完成后 reopen/站内通知、最终 D1 成员/角色/代理事件快照及后续全量 migrations/ledger 未执行；这些新覆盖仍须由完整 Worker run 实际通过。
- 代理快照回归现已改为 Node 侧轮询同一个 Playwright 页面上下文的 `page.evaluate`，断言直接读取每次请求返回的完整匹配数组，并输出失败时的实际值。修复提交为 `36275e3ba7931bf6c8904b247ca2bf4006a70922`。Worker Run `50787088635` 对应一次性触发 SHA `2700b180f4d23b3126b1bd1b6352a19437f5aa68`，已排队，等待前序构建完成。
- 当前分支 head `4e0be1348b963c900523ba993314453483825ac3` 相对该次待测 SHA 的后续改动只恢复 CI 按需触发配置并更新文档；不含新的产品逻辑修改。普通功能分支 push 已关闭自动构建，保留 main push、PR opened/reopened/ready_for_review 和手动 workflow_dispatch。
- BLK-028 当前状态：正向团队/项目成员加入移除、重新加入不复活项目关系、同团队非直属 404、跨团队越权 403、经理逐级授予/撤销主管角色等路径已在 smoke 中执行到位；代理创建成功，但代理人有效权限快照和撤销后即时失效仍待最新 Worker 全绿。最终不可变事件快照尚未执行。
- BLK-030 当前状态：统计/审计 CSV 代码与浏览器测试已接入；本轮 Worker 尚未跑过统计 CSV 下载断言，不得将其记为已通过。
- BLK-031 当前状态：真实 Age 加密/解密与真实 Wrangler `--local` D1 业务表导出/恢复联测已在上述 Worker 运行前置步骤通过。Cloudflare 生产 D1、Time Travel、异地独立密文介质、远程恢复和生产密钥管理仍未执行，逐项受授权门禁约束。
- BLK-001/013 仍开放：2026-12-18 已授权的一次性 Remote Dev 合成 KDF benchmark 尚未启动；需用户在 GitHub Actions 手动运行 `TeamWork - Rust Worker and D1 POC`，设置 `confirm_remote_test=true`、`confirm_deploy=false`。必须预先确认 `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 和 `CLOUDFLARE_ACCOUNT_ID` secrets；不得添加 D1/KV/R2/DO 绑定或公开稳定 URL。
- 未执行远程 D1 migration/export/restore、生产 Worker 部署、公网开放或真实员工数据操作。100 个合成 Session 的本地并发 smoke 不代表 Cloudflare 生产 KDF、Workers CPU 或 20–100 人容量验收。



## 2026-12-22 当前交付状态校准（覆盖此前旧快照）

### 已通过的当前分支验收证据

- 当前分支：`feature/task-lifecycle-api`；校准时 HEAD 为 `4a618bc71bfcbee24c00a41154b42df28d092d5c`；PR #1 为 Open + Draft，base `main`，未合并、未部署。
- Product Core Run `50783188081`（SHA `f430c54f76df0014dcc8ec198829fae787194f62`）成功。随后至本轮 Worker 验收 SHA 的差异未修改 Rust 产品源码或 D1 migration。
- Product Worker Run `50787088635`（SHA `2700b180f4d23b3126b1bd1b6352a19437f5aa68`）完整成功，job `156730309883` 的 22 个步骤全部成功：Rustfmt、Wasm、Clippy、真实 Age 加密/核验、真实 Age + Wrangler `--local` D1 业务数据导出/恢复、Topcoat artifact、SSR/API 与 Chromium 浏览器 smoke、全量 13 项 migration 和 migration ledger。
- 该浏览器 smoke 已通过：多层级角色授予/撤销；团队/项目成员加入、移除、重新加入及权限不复活；非直属/跨团队越权拒绝；代理授权权限快照与撤销即时失效、不可变代理事件；通知收件人双 Session 隔离及单条/批量已读；个人/团队/项目 CSV 和审计 CSV 实际下载；任务完成后 reopen、事件与站内通知；登出后 Cookie 清除和旧 Session 立即失效。
- 100 个合成用户并发 Session 请求本地 smoke 通过（日志记录 838 ms）。这只验证本地 Worker/D1 行为，不是 Workers Free CPU/KDF 或真实 20–100 人远程容量测量。

### 状态更新

- **BLK-022：关闭（当前产品源码验收证据已取得）**。当前 HEAD 在测试 SHA 后只有工作流触发配置与文档变更；没有新增未验收的产品 Rust/SQL 源码。
- **BLK-008：关闭其多层级角色、代理授权及任务 reopen 浏览器验收子项**；产品规则已决策，生产登录闭环仍由 BLK-004 约束。
- **BLK-015：关闭站内通知 API/UI 与双 Session 浏览器验收项**；第一版仍严格限定 D1 站内通知。
- **BLK-028：关闭团队/项目成员生命周期、级联撤权与重新加入不复活授权的浏览器验收项**。
- **BLK-030：关闭个人/团队/项目统计 CSV 与管理员审计 CSV 浏览器下载验收项**。
- **BLK-001 / BLK-013：继续阻塞生产 KDF 选型**。本地正确性和 Wasm 兼容已验证，Workers Free 实际 CPU/内存/并发数据未取得；不得降低密码哈希安全参数。
- **BLK-004：继续阻塞真实认证闭环**。当前有 Session 查询、登出、禁用/启用及应用层账号创建服务，但仍缺生产密码验证、登录/Session 签发、强制改密、密码重置、账号创建 HTTP API 和真实登录 UI。
- **BLK-016：继续延后时间敏感统计**。公司业务时区、趋势默认周期与最大窗口未冻结；不以操作者时区替代公司口径。
- **BLK-031：本地完整性验证已通过，生产/异地灾备仍未完成**。不将本地 Wrangler restore 等同 Cloudflare production D1 Time Travel、远程恢复或外部密文介质登记。
- **BLK-003 / BLK-005：Secrets 存在性未知，远程部署/远程 D1/公网访问仍逐项授权**。不读取 Secret 内容，不执行远程操作。

以上更新只关闭已有实现的本地/CI/浏览器验收子项，不把 PR 标为 Ready、不合并、不部署，也不解除 V1 安全发布门禁。


### BLK-033：团队/项目资源 CRUD 与归档恢复（已关闭，当前 Worker 全量验收通过）

- 等级：B1（组织/资源生命周期功能缺口；归档策略已决策，不再需要产品确认）。
- 对照产品主计划：ORG-03 团队 CRUD/启停/负责人；TASK-01 项目创建、编辑、归档和负责人。
- 产品规则：用户于 2026-12-23 明确选择方案 A。项目归档永久终止成员、Project Scope 角色与代理；团队归档级联归档全部子项目并终止团队/项目成员、Team/Project Scope 角色与代理。恢复只恢复资源状态，不恢复旧成员、角色或代理；团队恢复需指定新的 active 初始经理，子项目单独恢复。
- 已接入：migration 0013；纯 Rust Application Service；D1 repository；团队/项目创建、更新、归档、恢复 API；团队/项目目录 UI；版本乐观锁；资源及授权审计；SQLite 归档/恢复/原子回滚回归；Worker browser smoke。
- CI 证据：Worker Run `51255964188`（SHA `bef4681b950d16c4f47cdef3fb73b3b6d59e3c81`）在加入资源管理 UI 浏览器旅程前，归档/恢复 API、D1 原子回滚、migration/ledger 与 Worker 构建完整通过。Run `51267908576`（SHA `4ea34aeac283819a9ca11e74c862eb6bae78ec31`）通过 Rustfmt、Wasm、Clippy、artifact build、Age 与 D1 本地备份恢复；浏览器 smoke 失败于测试候选账号被 100 用户并发 fixture 按 ID 倒序分页排除。已确认管理员 Session 拥有 system:admin、候选 API 返回 200，但目标合成用户不在前 100 条；已将资源 E2E 用户 ID 调整到压测 fixture 之后，并新增直接 API 断言。
- 静态审查新增修复项：`restore_team_atomic` 当前使用普通 INSERT 重建 team_members，若新经理是历史成员会撞上唯一约束；并且 restore UPDATE 没有变化时后续 membership/role SQL 未用 `changes()=1` 作为前置条件，重复旧版本请求可能追加不应存在的授权。必须修复为有条件 UPSERT、检查资源 UPDATE 的实际变更数，并为历史经理重入/过期并发恢复补回归。Rustfmt 工具链当前不可用，因此该 Rust 修复尚未提交。
- 归档项目目录可见范围已统一：system_admin 可以查看所有 archived projects（包括父团队已归档的子项目）；所属 active Team 的 team:manage 操作者仅可查看该 active Team 内的 archived projects。`team:manage` 分支要求当前 active team_members + 未撤销 Team Scope role + active team；团队归档后触发器撤销这些关系，旧经理立即失去项目可见性。新增完整 migration fixture 的 SQLite 回归覆盖项目单独归档和团队级联归档两种状态；团队经理 fixture 只有 team:manage、没有 project_leader/project_members，避免项目级角色带来的可见性假阳性；该测试已接入 Worker Product CI。
- 当前状态：基础 CRUD/API/UI 已存在，不能再沿用“没有资源写路由”的历史描述；但浏览器 E2E、最新 head 全量 Worker CI、团队恢复并发授权边界仍未关闭。本项保持打开，直至最新 SHA 的 Rustfmt/Wasm/Clippy、浏览器 smoke、SQLite 资源生命周期回归、全量 migration/ledger 全部通过，并完成 restore_team_atomic 修复。


### BLK-033 决策更新（2026-12-23）

- 用户已明确选择归档方案 A；此前“等待 A/B 决策”的状态全部作废。
- 恢复语义已冻结：团队恢复需同时指定新的 active team_manager 并重新建立其 team membership 与 team_manager role；团队恢复不级联恢复任何子项目；子项目独立恢复；恢复不恢复历史成员/角色/代理。
- 当前唯一工作项：按已冻结规则完成 CRUD、迁移、API、UI、原子性和浏览器 E2E。此项不阻塞其他 WBS 工作。


### BLK-034：pending 账号创建与团队成员触发器冲突（已关闭，当前 Worker 全量验收通过）

- 等级：B1（账号生命周期与组织数据一致性）。
- 发现：`AccountCreationService` / `D1AccountCreationRepository` 明确创建 `status='pending'`、`force_password_reset=1` 的用户，并在同一个 D1 Batch 创建 active team_members 与团队角色；但 migration 0013 的 `team_members_require_active_resource_and_user` 插入触发器只允许 users.status='active'，所以真实账号创建 Batch 会在成员插入时回滚。现有 `test_account_creation_repository.py` 加载完整 migration 并执行这条真实 D1 SQL，能稳定重现该冲突。
- 修复：新增 migration 0014，仅放宽首次 INSERT 的团队成员触发器，允许 active 或 pending 用户创建预先分配的 active team membership；disabled/archived 仍拒绝。重新加入已有 inactive membership 的 UPDATE 触发器仍要求 users.status='active'。
- 安全边界：pending + force_password_reset 账号仍由 SessionAuthenticationService 限制为 `SessionPurpose::ChangePassword`；BusinessApi purpose 不可用。只有首次改密成功将用户状态激活后，预建成员关系和角色才能进入正常业务授权路径。不得通过把新账号提前设为 active 来绕过首次改密。
- 测试：更新真实 D1 仓储 SQLite 回归，断言 pending 账号可在创建事务内获得预分配团队成员关系；移除该关系后，pending 用户不能通过 rejoin UPDATE 重新激活；同时保留层级账号创建、权限边界和审计失败整体回滚用例。Worker Product CI 已接入该测试文件。
- 状态：migration / 回归 / CI 步骤已提交，尚待当前 SHA 的完整 Worker CI 验收；账号创建 HTTP API 与真实 KDF/Session 签发仍受 BLK-001/004/013 独立门禁。

## 2026-12-23 当前阻塞状态校准（覆盖本文件内较早的待验收快照）

**已关闭**
- **BLK-033：团队/项目资源 CRUD 与归档恢复。** 用户选择的方案 A 已实现；包括项目归档撤销项目成员/Scope 角色/代理、团队归档级联归档子项目并撤销 Team/Project Scope 授权、恢复不复活旧成员/授权、团队恢复指定新经理、历史 inactive 经理关系重入和旧版本并发恢复保护。Product Worker Run `51292324346`（SHA `377616fe`）完整成功；步骤 18 的团队/项目归档恢复与 D1 原子回滚通过，步骤 20 的归档项目目录/Team Scope 隔离通过。BLK-033 关闭。
- **BLK-034：pending 账号创建与团队成员触发器冲突。** Migration 0014 和 `test_account_creation_repository.py` 已验证首次创建 Batch 可为 pending 账号预建 active membership；pending 用户仍只能使用 ChangePassword Session，不能重新激活已有 inactive membership。Product Worker Run `51292324346` 步骤 19 通过。BLK-034 关闭。
- **BLK-022：当前产品 Worker 代码树已有完整验收证据。** Run `51292324346` 对 SHA `377616fe` 的 22/22 步骤全部成功。当前 head `c8e7b68` 与其文件树一致，但新的 Run `51301172498` 仍在执行；新 SHA 的最终状态以该 run 结束结果为准。

**仍开放 / 不可绕过**
- **BLK-001 / BLK-013：Workers Free 生产 KDF 资源验证。** 必须取得目标 Cloudflare 环境的真实 CPU、内存、并发与失败率证据；不得以本地耗时或 Wasm 可构建代替，不得降低安全参数。
- **BLK-004：正式认证闭环。** 当前已有 Session 查询/登出、账号禁用/启用、目录和账号创建应用层部分基础；真实密码验证、登录/Session 签发、首次改密、密码重置、账号创建 Worker API/UI 和真实员工认证 E2E 未完成。依赖 KDF 门禁和 Session signer。
- **BLK-016：统计业务时区和趋势窗口。** 继续完成时间无关的统计与权限工作；不得用操作者时区臆造公司业务口径。
- **BLK-031：生产/异地灾备。** 本地 Age + Wrangler `--local` D1 恢复测试通过不代表已完成生产 D1 Time Travel、账号外密文介质或远程恢复演练。
- **BLK-003 / BLK-005：远程 Secrets、D1、部署和公网入口。** 不读取 Secret 值；远程 KDF、D1 migration/export/restore、部署、启用 workers.dev/Preview/自定义域名分别需要对应的单次授权和验证。

**当前基线**
- main 最新许可证合并提交：`0bcebc8b90e5fb4b6af40347f1784620e2882dab`。
- 产品分支同步提交：`c8e7b687f02d09dc54aa112dc2714ad54428f7a6`；相对 main ahead 639 / behind 0。
- PR #1 保持 Open + Draft，不合并、不部署。


## 2026-12-23 认证前置限流基础实施状态

- 已实现 migration 0015、原子 reserve/cleanup SQL、Python SQLite 并发与边界测试，并将专项回归加入 Worker Product CI。
- 限流不写明文账号/IP；key digest 必须由独立 Worker Secret 进行 HMAC-SHA-256。来源使用可信 Cloudflare CF-Connecting-IP，不接受客户端自报的转发头。
- 应用接入顺序冻结为 source quota -> account quota -> password KDF。来源已耗尽时不增加账号桶计数；缺 Secret 或 D1 不可用必须 fail closed。
- BLK-004 未关闭：当前只有 D1 表和 SQL 测试，尚无正式 Worker HMAC adapter、限流 application service、登录路由、Session signer/创建仓储和真实登录 UI。
- BLK-001 / BLK-013 未关闭：真实 Workers Free KDF CPU / memory / concurrency 证据仍缺失；不得开放生产密码验证。
- 初始配额 account 8/15 分钟、source 200/5 分钟仅作压测起始值，须以 20–100 用户同出口并发和攻击误伤测试校准。


## 2026-12-23 Product Core 最新 SHA 触发问题已修复

- 原 Product Core workflow 只监听 opened/reopened/ready_for_review，不监听 synchronize；PR #1 持续提交时 Worker CI 能自动运行，但 Product Core 可能停留在旧 SHA。
- 已加入 synchronize 事件，并保留 main paths push 与 workflow_dispatch。当前 PR 的下一次同步将自动触发 Product Core。
- 当前 head 的完整 workspace tests/Clippy 仍以新 Actions run 完成结果为准；不能沿用旧 SHA 状态。



## 2026-12-24 当前 CI 状态补充

- Product Core Run `51304656548` 对 SHA `8410695` 通过。
- Product Worker Run #422 `51304656501` 对同一 SHA 失败在 `test-organization-resource-lifecycle.py`：测试仍写死要求 15 个 D1 migration 文件，但 migration 0015 已使实际文件数增至 16。此前 Rustfmt/Wasm/Clippy、Age + Wrangler 本地 D1 往返、Topcoat build、SSR 和浏览器 smoke 均成功；后续 D1 专项测试及全量 migration ledger 未执行。
- 已修正该回归：从固定文件总数断言改为要求 0001–0015 的全部 16 个指定迁移文件存在，再加载 migration 目录下所有 SQL；后续新增迁移自动参与执行。文档索引同步到 0015。
- 修复后 Worker/Core 新 SHA 尚待验收。BLK-022 最新 SHA 全量验收暂不关闭；BLK-001/013、BLK-004、BLK-016、BLK-031 和远程部署授权门禁状态不变。


## 2026-12-24 最新验收与账号归档待决策

- 当前 SHA `1e19b0589a3dc0aa1027a92970e4158b2f5f5a24`：Product Core #394 成功；Product Worker #428 成功（28/28 steps）。Worker 已验证全部 18 个迁移从空本地 D1 安装及 ledger、一体化 Age/Wrangler 本地恢复、SSR/浏览器 smoke、归档回滚、账号创建 Batch、限流、密码变更审计和账号生命周期权限字典。
- 当前分支 PR #1 仍 Open + Draft，未合并、未部署。生产 KDF / Remote Dev、生产 D1、生产/异地灾备和公网开放仍未执行。
- Migration 0017：`user:disable:all`、`user:reset_password:all` 授予 system_admin；`user:update:team`、`user:disable:team`、`user:reset_password:team` 不授予任何团队角色。经理/主管/组长的账号修改、禁用和重置仍默认拒绝；不能从创建直属下级权限推导这些权限。

### BLK-035：账号归档生命周期与关系撤销策略（决策已确认，功能待实现）

- 等级：B1（账号生命周期实现与验收，不再需要用户选择）
- 基础：users.status 已包含 archived；领域层禁止 archived 用户重新启用；审计 action 已允许 account.archived。正式归档 API/UI 和原子关系撤销流程仍待实现。
- 用户决策（2026-12-25）：采用方案 A——终态归档；方案 B 不采用。
- 冻结规则：
  1. 仅允许先将账号置为 disabled，再执行归档；pending/active 账号不得直接归档。
  2. 单一 D1 原子批次将用户设为 archived、递增 auth_version、撤销全部活跃 Session、终止其全部 active team_members/project_members。
  3. 同一事务撤销该用户作为委派人或被委派人的全部 active Team/Project Scope permission_delegations；追加 delegation event 与 account.archived 审计。任一写入失败必须整体回滚。
  4. 保留任务记录、任务负责人/创建者 ID、task_events、audit_logs 和归档用户原有 manager_id；不得物理删除或改写历史任务/审计。
  5. 归档前若该账号仍有 active 直属下级，必须先将每个下级重新指定给有效直属上级；归档事务再次校验不存在 active direct reports。
  6. 不得归档最后一名有效 system_admin；归档后至少仍有一名 active system_admin。
  7. 归档不可逆，不提供 unarchive/恢复 API，不复活旧成员、角色或代理授权。
- 权限：仅全局 system_admin 的账号生命周期管理权限可执行；请求需进行 CSRF/Origin、并发版本和当前状态复核。
- 验收：状态前置、Session 即时失效、成员及双向代理撤销、直属下级未重分配拒绝、最后管理员保护、历史保留、任一写入失败整体回滚、重复请求边界。
- 当前代码：账号归档 Domain/Policy、Application Service、D1 Repository 的十语句原子 Batch、`POST /api/admin/users/{user_id}/archive` API、`0023_account_archival.sql` migration 已在 main；SQL/SQLite 回归已覆盖状态前置、成员/角色/双向代理撤销、历史保留、直属下级保护、审计失败回滚、追加式审计与重复归档。最近一次 Core Run 在 Row/tuple 断言上失败，已由 `9f360acf` 修正；当前 main 需要重新取得 Core/Worker 结果。
- 尚未关闭：管理员账号目录的归档交互 UI、带真实本地 Session 的成功归档 Chromium 旅程、并发归档/直属下级变更竞争、各批次后续语句失败时的全量回滚验收。
- 状态：产品决策已关闭；服务端核心实现已提交，最终 UI/E2E 与当前 SHA CI 验收仍待完成。

## 2026-12-24 Session 签发数据层进展

- Migration 0019 已新增 `session.created` 审计动作并保护为 append-only；Session D1 insert/audit queries 已有独立 SQLite 回归。
- SQL primitives 尚未接入 Session issue application port、D1 Adapter 或登录 route；生产 KDF/Token 生成/Cookie 签发仍未实现。BLK-001/013 与 BLK-004 不关闭。
- 另有并行 migration 0018 `global_account_update_permission`；最新完整迁移清单为 0001–0019，共 20 个 SQL 文件。
- 需由最新 Product Core/Worker 确认 migration 0019、Session issue query、完整 20 项 local D1 migration ledger。


## 2026-12-24 登录与 Session 签发接入状态更新（HEAD 5ac3aa3）

- `LoginService` 已有应用层编排，严格执行来源额度 → 账号额度 → 凭据查询 → 密码验证端口 → Session 签发端口；D1 登录仓储已实现可信来源 IP 解析、HMAC 限流摘要、共享额度预留和 active/pending 凭据读取。
- `SessionIssueService` 与 `D1SessionRepository::create_session_atomic` 已接入；Topcoat Cookie/TokenHash 创建后，Session insert 与 `session.created` 审计同一 D1 Batch。Session 持久化失败会清理本次 Cookie。
- **BLK-001 / BLK-013 未关闭**：生产 PasswordVerifier/KDF 尚不存在，Workers Free 的真实 CPU、内存、并发与失败率证据仍缺失；不得启用真实登录，不得降低 KDF 参数。
- **BLK-004 未关闭**：`POST /api/auth/login` 尚未调用 LoginService，缺生产 KDF、登录 UI、首次改密/重置密码 API 和完整浏览器旅程。Session 签发适配器不等于登录端到端完成。
- 当前 HEAD 的 Product Worker Run #467（`51499820400`）及 Product Core Run #433（`51499820371`）均为 `action_required`，Jobs 列表为空；最新 SHA 未取得实际构建/测试结果。须在 GitHub Actions 批准该 PR 检查执行后重新核验。
- 不涉及远程 KDF、远程 D1、Worker 部署或公网开放；这些操作仍需对应单次授权。PR #1 继续保持 Open + Draft。


### BLK-036：登录应用层边界与错误映射修正（已关闭，Core + Worker 验收通过）

- **A：空白用户名**：已改为来源限流后执行 dummy verification，返回统一 AuthenticationFailed；不会再进入空账号 HMAC bucket 并错误映射为 503。
- **B：损坏哈希**：PasswordVerifier 返回 InvalidEncoding 时会额外执行 dummy KDF；dummy runtime 不可用时 fail closed 为 StorageUnavailable；补充调用次数、无 Session 签发和 runtime unavailable 回归。
- **C：Session 冲突分类**：D1 Session issue adapter 保留 SessionIssueError::Conflict，统一映射为认证失败；Token/Cookie/D1 runtime failures 仍为服务不可用。Cookie 清理失败按基础设施故障处理。
- **实现证据**：Rustfmt handoff #22 成功，Runner 实际执行 `cargo fmt --all` 与格式检查；Product Core Run `51511641034`（SHA `b70f18903e9d62c3495e86e401bf87199b90a8e2`）通过 Workspace Tests、Clippy 和数据库回归。BLK-036 Rust 源码自该 Core 验收 SHA 后未再变更。
- **关闭状态（2026-12-24）**：三项修复（空白 username dummy verification、损坏哈希 dummy KDF、Session Conflict/Unavailable 错误分类）已由 Product Core Run `51568058982` 对 SHA `45012816d0362915db6d16bed9f7247e9d89a608` 实际验证，相关 login 单测全部通过；Product Worker Run `51570030067` 对测试 SHA `722715d624440ba2cc92fa30fff8815abec7fc72` 通过 Rustfmt/Wasm/Clippy、正式 Worker build、SSR/Chromium smoke 与 D1 回归。BLK-036 的应用层边界修正和当前 Worker 运行时兼容验收关闭。
- **边界（仍然有效）**：正式 POST /api/auth/login 路由已接线，但生产 PasswordVerifier/KDF 仍由 `WorkerKdfGate` fail-closed；首次/强制改密、管理员重置和账号创建的真实凭据用户旅程因此仍不可用。BLK-036 关闭不等于 AUTH-02/AUTH-03/AUTH-05 或 M1 认证闭环完成；不得据此开放登录入口。

## 2026-12-24 主线切换后的状态校准

- PR #1 已合并，状态为 Closed/Merged；合并提交 `82299f6052890515dd7948fa11667a508f2dd4e0`。此前“PR #1 Open + Draft / 保持 Draft”的记载均为历史快照，不再是当前状态。
- `main` 是唯一日常开发主线；旧分支 `feature/task-lifecycle-api` 已从 GitHub 删除（当前 branch endpoint 返回 404），不再作为开发入口。普通任务直接提交到 `main`；高风险隔离分支必须短生命周期。
- 最新合并前 SHA `978e9a39d9216248238107c275553d5945def818` 的 Product Core #442 / Product Worker #476 均为 `action_required` 且无 job；合并提交后的 push workflow 尚未取得实际运行记录。当前不得宣称最新主线的 Core/Worker 完整 CI 已通过。
- 产品级未关闭事项继续包括 Workers Free 真实 KDF benchmark（BLK-001/013）、认证闭环（BLK-004）、业务时区与统计口径（BLK-016）、账号归档策略（BLK-035）、登录边界静态审查（BLK-036）、生产灾备与发布门禁（BLK-031）。非依赖工作不因单个阻塞项而停止。

## 2026-12-24 最新主线代码与验收状态

- 当前格式化后主线 SHA：`a02d9e3421845b7aac7869109b3a8e41f8e6d426`。
- Product Core #458（Run `51505181004`）成功；Rustfmt handoff #22（Run `51505125672`）成功。Product Worker #493（Run `51505186110`）在该记录时仍排队，不能把它标记为通过。
- BLK-036 的三项实现和应用层回归已修改，Core 通过；**等待最新 Worker Wasm/Clippy/SSR/浏览器/D1 全量结果后才关闭**。
- 管理员账号资料 PATCH API、编辑 UI、管理员成功/普通成员拒绝浏览器 E2E 和审计不含 PII 检查已加入 Worker smoke；当前仍待 Worker 验收。
- 账号状态管理已开始消费专用权限 `user:disable:all`：读取上下文与原子状态更新均在 D1 层重新检查 active system_admin + 专用 grant；SQLite 回归已加入 Core/Worker 测试发现。等待当前 Worker 结果。
- BLK-001/013（生产 KDF 实测）、BLK-004（认证闭环）、BLK-016（公司业务时区/趋势口径）、BLK-035（账号归档策略）、BLK-031（生产灾备/容量）仍开放。远程 KDF、远程 D1、部署和公网入口继续按单次授权控制。

## 2026-12-24 最新 Worker Smoke 验收状态

- 最新产品/浏览器 smoke SHA：`db2e6f3b88ecab0b3564165ce1df6a09404f8ef4`。
- Product Core #459（Run `51505570039`）成功；Product Worker #494（Run `51505570099`）仍为 pending，尚未生成 job。
- 新增系统设置页面权限回归：系统管理员三项只读 GET 成功、页面无远程写按钮，普通成员读取管理员设置 API 返回 403；浏览器测试已提交，待 Worker #494 实际执行。
- 账号资料编辑、`user:disable:all` 专用权限、BLK-036 修复仍都要以当前 Worker 结果确认；不以 Core 通过替代 Worker Wasm / Wrangler / 浏览器验收。
- 合并基线 Worker #478 已通过 29/29 步骤并验证真实 Age + Wrangler local D1 往返；这只作为历史基线证据，不替代当前 SHA。
- BLK-001/013、BLK-004、BLK-016、BLK-031、BLK-035 的业务/发布门禁继续开放或待决策；本轮未执行远程 KDF、远程 D1、生产部署或公网开放。

## 2026-12-24 BLK-024 / BLK-025 最终关闭证据

- 两项均已实现并关闭，不是当前产品缺口。
- Product Core #444（Run `51502533843`）对合并基线通过 Rustfmt、workspace tests、Clippy 和 D1/SQLite 回归。
- Product Worker #478（Run `51502533924`）对合并基线成功完成 32 个步骤，包含完整 Worker 构建、Clippy、SSR/UI smoke、Chromium 和 migrations。核心 task API、task-list SQL、task-list SQLite regression 文件与当前 main 完全一致；合并基线 UI/Smoke 也已包含 mine_only 与 priority 请求/控件。
- 截止当前主线，`POST /api/tasks/query` 只以当前 Session actor 做 mine_only 过滤，不接受客户端 actor_id；priority 使用服务端枚举白名单与 SQL 参数绑定。分页保持 `updated_at/id` 复合游标，mine_only/priority 条件跨页持续应用。

## 2026-12-24 账号资料 PATCH 与审计筛选最新修复状态

- 资料 PATCH 浏览器曾返回 409。原因是 D1 D1Type::Text("1"/"0") 与 SQLite integer 1/0 直接比较，导致 guarded UPDATE 返回 0 changes；现已在 auth_admin_account_profile_update.sql 显式 CAST 标志参数，SQLite 回归也改为相同文本绑定。
- auth_admin_account_profile_update_audit.sql 对字段标志显式 CAST 为 INTEGER，避免审计 JSON 类型从数值变为字符串。
- Product Core Run 51508251191（SHA c182b4cde4cc4a52bd6c1329893b8c8037086be8）成功，覆盖新增文本参数 SQL 回归；Product Core Run 51509248522（最新 SHA d9311184f1d2a1d392a521054fabee78567d5551）亦成功。
- Worker Run 51508251317 正在对前一 SHA 执行 Topcoat artifact build；最新 SHA Worker Run 51509248517 pending。浏览器 E2E 新增 account.updated 列表筛选和 CSV 导出，等待当前 Worker 全量执行。
- 在最新 Worker 完成前，管理员资料 API/UI、完整 audit action selector、只读系统设置及 BLK-036 都保留实现已进入 main、Worker 端到端待验收的状态。

## 2026-12-24 当前主线验收状态补充

- 当前 main HEAD：`2b3980215e91387c5f7b63d4240de8771a640bf4`。
- Product Core Run `51510450298` 成功（SHA `ffa9ddc14fb6abe666c9d31a64c20ffab905f268`）；Worker Run `51509810306` 仍在执行 SSR/browser smoke，16 个步骤成功、尚无失败结论；最新 Worker Run `51510673590`（SHA `bb18b4e9eb4ef8ce467992b7692716a5e29c5036`）待队列执行。
- 账号资料 PATCH 的 SQL 已修复文本标志比较和显式 NULL 邮箱清除，SQLite regression 按真实 D1 Text/Null bindings 验证；当前 Worker E2E 会检验显示名修改、邮箱设置/清除、成员越权拒绝和 account.updated 审计过滤/CSV 导出。
- BLK-024/025/032 已关闭；BLK-036 实现完成待 Worker；BLK-001/013、BLK-004、BLK-016、BLK-031、BLK-035 仍开放或待决策/授权。


## 2026-12-24 BLK-001 / BLK-013 Remote Dev 一次性授权执行准备

- 用户于 2026-12-18 已授权一次性 Cloudflare Remote Dev 合成 KDF benchmark；该授权不包含生产部署、远程 D1/KV/R2、公开路由或付费资源。
- 当前执行方案已并入 `.github/workflows/teamwork-poc.yml`，需在 GitHub Actions 手动选择 `main`，设置 `confirm_remote_test=true`、`confirm_deploy=false`。需要 `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 和 `CLOUDFLARE_ACCOUNT_ID` 两个仓库 Secret。
- 当前连接没有 workflow_dispatch 操作，尚未启动；应由仓库所有者按 `AUTH-KDF-WORKERS-RUNBOOK.md` 操作。结果产生之前，远程 CPU/内存/并发保持未测量，BLK-001/013 不得关闭。


## 2026-12-24 最新执行状态校准

- 当前 main HEAD：`5ba81e235cee2873eda02dd01941636cd9da1e71`；最近一次完整 Core 成功为 Run `51511641034`（SHA `b70f18903e9d62c3495e86e401bf87199b90a8e2`）。
- Worker Run `51511641133`（SHA `b70f18903e9d62c3495e86e401bf87199b90a8e2`）仍在执行，已成功完成 6 个步骤，当前处于 `Install cargo-audit`；Worker Run `51511865165`（SHA `16719683c48c27f6f1006705db6265a3c0e6cf45`）排队中。
- Worker #515106（SHA `bb18b4e9eb4ef8ce467992b7692716a5e29c5036`）失败原因已定位：普通成员浏览器页尚未导航到同源页面便执行相对 URL fetch；当前 main 已将导航移至越权 GET/PATCH 前。最新 Worker 会验证该修正。
- BLK-036 的 Core 证据统一引用 Run `51511641034`；不再使用历史的错误编号或占位符。Worker 通过后才关闭 BLK-036。


## 2026-12-24 最新主线验收补充

- 当前认证与安全响应头代码 SHA：a546fbf5b15295699d2da41616d03e3bd68b8141；Rustfmt handoff Run 51523454393 成功，Product Core Run 51523513877 成功。
- Product Worker Run 51523517570 仍在运行；已通过 Rustfmt、Wasm build、Wasm Clippy，当前处于 cargo-audit 安装。静态资源安全头重复的修复尚未通过最新 Worker/Chromium smoke，因此 M4 端到端门禁仍打开。
- BLK-036 的三项应用服务缺陷已修复并通过 Core：空白 username、损坏 stored hash 的 dummy KDF、Session Conflict/Unavailable 分类。仅剩本次 Worker 完整验收，不再把三项代码修复本身列为未实现。
- Worker npm lockfile artifact 已有，npm audit 通过；新增归档工作流仅在成功 Worker run 后提交 lockfile，尚未有成功归档结果。
- active workflow 不再引用旧 feature 分支；所有日常普通开发仍直接在 main。
- 仍开放：BLK-001/013 Workers Free 真实 KDF CPU/内存/并发验证（一次性远程 benchmark 授权已存在但尚待 GitHub 手动触发）；BLK-004 正式登录/首次改密/重置/账号创建闭环；BLK-016 公司业务时区和趋势窗口；BLK-031 生产及异地灾备/容量；BLK-035 账号归档策略决策。以上不阻塞无依赖的本地实现和文档/测试工作。


## 2026-12-24 当前 main 最新工作进展功能与验收状态

- 新增 `/work-logs` 和 `POST /api/work-logs/query`：只展示当前 Session actor 本人提交且仍在授权 Scope 内的任务进度记录；不能从请求体传入任意 user_id。D1 SQL、作者索引 migration 0021、Python 作者/Scope/cursor 测试、匿名 API/SSR smoke 和真实 Worker 浏览器隔离测试均已接入 main。
- 严格请求 DTO 只接受 `before_id/limit`，`serde(deny_unknown_fields)`；两项 Rust 单测覆盖有效分页和拒绝伪造 user_id。Rustfmt handoff Run `51526718206` 成功，Rust source SHA `a5ccd63bd6403c4688c900f11bce9f6fff71ab09`。
- Product Core Run `51526786445` 已通过 Rustfmt、workspace tests、Core Clippy，cargo-audit 尚在运行；Product Worker Run `51526790209` 排队，尚无完整 worker/browser/migration 结论。该 feature 的代码实现已合入 main，Worker E2E 门禁保持开启。
- 安全响应头策略已更正为 Worker Layer 单一来源；静态资源 public/_headers 文件已删除，旧的 Layer 静态路径跳过分支已撤销。过去文档中“public/_headers 处理静态资源”及“跳过静态资源 Worker Layer”的记录是已被验证推翻的历史方案，不再是当前状态。
- 账号归档 BLK-035、业务统计口径 BLK-016、生产 KDF/正式认证 BLK-001/013/004、生产/异地 DR/容量 BLK-031 仍分别保持决策/安全/生产授权门禁。未进行远程 KDF、远程 D1、部署或公网开放。


## 2026-12-24 BLK-036 关闭证据

- Product Core Run `51568058982`（应用代码 SHA `45012816d0362915db6d16bed9f7247e9d89a608`）实际运行并通过：
  - `malformed_password_runs_dummy_verification_after_both_rate_limits`
  - `incorrect_password_and_invalid_stored_hash_never_issue_a_session`
  - `disabled_or_mismatched_credential_snapshots_use_dummy_verification`
  - `session_conflict_and_storage_failure_are_mapped_without_false_success`
  - `invalid_configuration_and_source_context_are_rejected`
- 同一 Core Run 的 Rustfmt、Workspace Tests、Clippy、cargo-audit、身份/Session Schema 与组织/RBAC/审计迁移全部通过。
- Product Worker Run `51570030067`（浏览器 smoke SHA `722715d624440ba2cc92fa30fff8815abec7fc72`）40/40 主验收步骤通过，包括正式 Wasm 构建、Worker artifact、Chromium、账号相关 D1 查询、fresh D1 migrations 与 ledger。
- 关闭范围仅是 BLK-036 定义的应用层错误语义和运行时验收。生产 KDF 选型/实测、真实登录成功流程、首次改密和管理员重置的明文凭据签发仍受 BLK-001/013 门禁约束。

### BLK-037：正式 Worker Session 生命周期（方案已确认，V1 不做原地轮换）

- 等级：B1（Session 固定期限验收；不再是产品决策阻塞）
- 正式 Worker 已具备高熵 Session Token 签发、仅存 TokenHash、30 天绝对过期、Session 查验及撤销；当前没有原地 rotation API。
- 用户决策（2026-12-25）：采用方案 B。V1 固定 30 天绝对有效期，无空闲超时、无滑动续期、无原地 Token/Cookie 轮换。
- Session 到期后要求重新登录并签发新 Session；重新登录属于新认证，不是旧 Session 的静默轮换。
- 登出、账号禁用/归档、密码变更和管理员重置必须撤销相关旧 Session；auth_version 不匹配或 expires_at_ms <= now 时拒绝。
- 不新增 rotate/refresh route，不实现 last_seen_at 写放大；多标签页无需参与轮换竞争协议。
- 状态：决策已关闭；需核对签发期限与过期边界测试，确保正式 Worker 行为与方案 B 一致。

## 2026-12-25 Bootstrap HMAC 与可信登录来源 HTTP 回归通过

- Product Worker Run `51716632704` 对 SHA `0e95467538079475f82797757a8efc065c8c2ba0` 全量通过（42 个执行步骤、39 项主检查，无失败）。
- Step 23 明确通过 Bootstrap HMAC Header 缺失/过短/错误/超长/正确场景；正确值进入应用服务并因现有本地用户得到 `already_initialized`。测试未产生用户/Session/凭据。
- 登录限流来源测试使用不同 `X-Forwarded-For` 值，D1 只生成一个可信来源 digest 桶、两个账号 digest 桶，attempt_count 与预期一致；KDF Gate 仍 fail closed。
- 这关闭了 BLK-001/013 之外的 Bootstrap HTTP HMAC 与来源可信度验证欠账；真实 KDF CPU/内存/并发、账号归档、统计时区、Session 轮换以及远程发布门禁仍开放。


## 2026-12-25 限流 Secret fail-closed HTTP 测试夹具修复

- 首轮 Run `51718471441` 在 smoke 测试生成临时 env 文件时失败，具体为 Node heredoc 调用缺少 missing/short env path 参数，尚未启动对应 Worker，也没有运行登录 HTTP 请求。
- 修复提交 `4b3dca6` 已补齐参数和非空断言；Run `51719465117` 重新执行完整 Worker 验收。该事项仍是测试夹具问题，不改变产品限流逻辑和发布门禁。



## 2026-12-25 最新状态校准：统计时间 API/趋势/CSV 已进入 main

本节覆盖本文此前所有将 BLK-016 统计代码描述为“尚未实现”的旧快照。

### 当前产品代码与 CI 证据
- 产品代码基线：`fcf11d538196a1a785558db516ff00f99199f64f`。
- Product Core #51763860525：对该 SHA 全量通过。
- Product Worker #51763862915：对同一 SHA 仍在运行；Wasm build/Clippy、Worker 原生测试、依赖审计、备份与加密、本地 D1 备份恢复已通过；正式 Worker artifact 构建最后观测仍在执行。最终 SSR/浏览器验收未关闭。

### BLK-016 当前拆分
<badge>产品决策已关闭</badge> Asia/Shanghai、上海自然日、周一起始、默认 30 天、7/30/90 快捷、365 天最大跨度、左闭右开区间均按用户确认结果冻结，不再需要用户重新决策。

<badge>核心实现已接入</badge> 个人/团队/项目时间统计 API、逾期/新增/首次和重复完成/按时完成/阻塞时长、日周月趋势、越权 Scope 过滤、个人/团队/项目 CSV 与报表 UI 已进入 main；Core SQL 测试通过。

<badge>仍开放</badge>
1. 当前 SHA 的 Worker artifact、SSR、D1 与浏览器全量验收最终结论。
2. 逾期天数分布、临近截止风险/预警、长期未更新任务与阻塞分层分析。
3. 统计趋势依赖的事件类型必须从真实任务创建/完成业务流程持续写入，不能只靠测试夹具。
4. D1 索引评估、EXPLAIN 查询计划、真实任务规模与并发下的性能验收。

### 非统计交付阻塞仍然有效
- `WorkerKdfGate` 继续 fail closed；真实 Workers Free CPU/内存/并发基准与 KDF 审批未完成。
- 生产 Cloudflare 部署、真实 D1 迁移、生产备份/恢复演练、员工 UAT 尚未执行。
- M5 文档与运行手册仍需最终审阅和演练；不得声称可发放真实员工账号或可生产部署。



## 2026-12-25 最新增补：真实任务生命周期事件 Worker smoke

- 产品代码已在 main 增补真实 Worker API + 本地 D1 端到端链路：自主任务 Todo → InProgress → 首次 Done → 重新打开 → 再次 Done；主管解除另一任务的 Blocked。
- D1 最终断言检查 `task.completed_first`、`task.completed_again`、`task.reopened`、`task.unblocked` 均各写入一次，并核对最终任务状态/版本/进度。此项不是 SQL fixture，而是实际请求 Worker API 后查询本地 D1。
- 本 smoke 修改尚待最新 SHA 的 Product Worker 最终通过；如果失败，按失败日志修复，不得将“测试已加入”记作“测试已通过”。
- Product Core 与 Worker 对上一产品 SHA `37234b2` 均已全量通过：Core #51765470170、Worker #51765470186。随后测试脚本新增的本轮提交必须重新验收。


## 2026-12-25 最新 CI 结果：真实事件 smoke 已纳入待执行验收

- 新增真实生命周期 smoke 的代码基线：`7e006b1c870de9f3e613c097bf057e8ba5eaa351`；文档/CI 触发提交：`83a9bd2c0c87521080f831ed4bb632341ef1f0fb`。
- Product Core Run [#51805349342](https://github.com/yitao2/tasks-manager/actions/runs/51805349342)：success。覆盖当前主线 Rustfmt、Core tests、Clippy 与相关检查。
- Product Worker Run [#51805349360](https://github.com/yitao2/tasks-manager/actions/runs/51805349360)：仍在执行；最后观测停在 `Install cargo-audit`，尚未进入新增生命周期 API/D1 smoke。不得提前标记 Worker 通过。
- 上一完整 Worker 通过证据 Run [#51765470186](https://github.com/yitao2/tasks-manager/actions/runs/51765470186) 对 SHA `37234b2` 有效，但不覆盖本轮新增的生命周期测试。


## 2026-12-26 BLK-005 容量状态更新

- 本地 blocked-events 查询已从事件窗口配对改为 `task_blocked_intervals` 区间投影；Product Core #51898214242 在 25k tasks / 1.5m events / 300k updates 压力数据集通过，Personal/Team/Project P95 分别为 90.06 / 45.46 / 47.82 ms。
- 当前 SQL 使用 closed-overlap 与 open-task 两类索引；本地结果不代表 D1 线上 rows_read/duration/队列，仍不得宣称 Free 生产容量已通过。
- BLK-005 仍需一次性授权，在隔离远程 D1 上测量 20/50/100 用户混合读写、报表查询 rows_read、duration、错误率和队列等待；取得证据前不执行生产数据迁移。
- 另需验证 365 天历史跨度的本地容量 profile，确认历史增长后索引仍只读取窗口重叠区间。


## 2026-12-26 BLK-005 容量状态更新

- 本地已完成 30 天压力 profile：25k tasks / 1.5m events / 300k updates，Personal/Team/Project blocked-events P95 为 90.06 / 45.46 / 47.82 ms。
- 本地已完成 365 天历史 profile：10k tasks / 500k events / 100k updates，Personal/Personal selective/Team/Team selective/Project P95 为 20.43 / 8.06 / 6.85 / 3.74 / 7.26 ms。
- 两组数据均使用 `task_blocked_intervals` closed-overlap/open-task 索引；结果仅代表本地 SQLite/CI runner。
- 迁移 0027 后 100 用户混合负载有一次 progress-write HTTP 500，当前 Worker Run #51899349888 正在用 all-settled 与响应体诊断复验。
- BLK-005 仍需一次性授权，在隔离远程 D1 上测量 rows_read、duration、20/50/100 用户混合读写、错误率和队列等待；取得证据前不执行生产数据迁移。


## 2026-12-26 Product Worker 复验结论

- Run [#51899349888](https://github.com/yitao2/tasks-manager/actions/runs/51899349888) 全量成功：20/50/100 用户三档、每档三轮、5 只读 API + 1 任务进度写入，3,060 个请求全部通过。先前 migration 0027 后 100 用户第二轮 progress-write HTTP 500 未复现，关闭该次暂态失败记录。
- 100 用户档 progress-write P95 最高约 4,576.8 ms，task-list P95 最高约 4,085.2 ms。成功率通过但本地延迟仍偏高，需补分段计时/D1 meta/EXPLAIN，不降低负载量来美化结果。
- 本地 Wasm/Worker、D1 migration 0027、SSR/Chromium 与 Age/Wrangler 备份恢复已通过。生产认证/KDF、远程 D1 容量、生产灾备和员工 UAT 仍未通过。


## 2026-12-26 任务列表性能门禁更新

- migration 0028 的活跃任务全局排序索引已通过 Core 执行计划断言；2k/10k/25k 本地任务 profile P95 优化前为 2.28/10.72/26.92 ms，优化后为 0.09/0.09/0.10 ms。
- 该 profile 是高可见率测试用户，尚未覆盖稀疏用户扫描索引尾部的 worst-case；新增 sparse-user profile 是下一项本地容量任务。
- 任务列表与进度写入现记录 D1 duration/rows_read/rows_written 固定标签，不记录业务标识；需等待当前 Worker #51901037421 全量 smoke 成功后，才能确认正式 Wasm/D1/SSR 接线。
- 远程 D1 rows_read/duration/并发队列仍需 BLK-005 一次性授权；本地基准不能替代 Cloudflare Free 生产容量证据。


## 2026-12-26 task-list sparse-user 验收

- Core #51901782291 已通过 dense/sparse task-list benchmark。
- sparse-user 场景只存在一条可见任务且位于索引尾端；25k tasks profile P95 9.79 ms，返回 1 行，使用活跃任务排序索引且无临时排序。
- 当前不新增 assignee/creator 索引，等待 Worker D1 meta 与 BLK-005 远程 D1 证据后再决定。
- D1 meta 汇总器已接入 Worker smoke，Run #51901782190 正在验收；其失败时必须保留日志并修复，不得跳过元数据断言。


## 2026-12-26 本地容量、D1 元数据与 Worker 验收状态校准

- Product Worker Run [#51905962967](https://github.com/yitao2/tasks-manager/actions/runs/51905962967) 对 SHA `3a0f665da27c240a5a4cad2379d6e3697bc435cc` 全量 success（47/47 步骤）。20/50/100 用户 × 3 轮 × 5 只读 API + 1 进度写 API 均通过；每用户顺序请求，100 用户每轮 600 请求全部成功。
- D1 元数据汇总器四组完整输出：list n=515、duration P95 1ms、rows_read P95 184；progress_update_task n=513、0ms/1/4；progress_insert_update n=513、0ms/2/4；progress_insert_event n=513、1ms/11/9（duration P95 / rows_read P95 / rows_written P95）。这只证明本地 Wrangler D1 观测链路可用。
- `ui-smoke.sh` 的真实任务生命周期 API + D1 断言通过：首次完成、重新打开、再次完成，以及两段 blocked/unblocked 严格配对和最终状态/版本核对。
- 之前 #51901782190 的 600 HTTP 同时并发模型失败，已通过修正为用户间并发、单用户内顺序请求后由 #51905962967 全量复验关闭。并未降低用户数或删除断言。
- **仍开放的真正阻塞：** BLK-005 远程 D1 容量测量需一次性明确授权；BLK-001/013 Workers Free KDF CPU/内存/并发测量和算法审批；BLK-004 真实凭据认证闭环依赖 KDF；BLK-031 生产 Time Travel/异地密文/恢复演练与部署授权。上述事项不阻塞本地工作。


## 2026-12-26 BLK-035 账号归档 Chromium 端到端验收增补

- 原有 API/D1 归档矩阵已在 #51905962967 之前的正式 Worker 测试中通过；本轮进一步补齐真实 Chromium 管理员 UI：筛选禁用账号、点击归档、确认不可逆提示、验证归档目录状态和按钮消失。
- 首轮 Run [#51915515091](https://github.com/yitao2/tasks-manager/actions/runs/51915515091) 的归档 UI 动作和归档后 Session 检查已成功；但 Step 25 在归档后 replay 检查时因管理员 Session 已于浏览器登出步骤被撤销而返回 401，测试顺序错误，不是产品归档 API 错误。
- 已将 replay 409 断言移动到 Chromium 管理员 Session 仍有效的阶段，并将归档前/后 D1 快照保留为独立断言。修复 SHA：`bd0c06c`、`2bbafee`；触发 SHA：`bc3f21e`。
- Run [#51916148729](https://github.com/yitao2/tasks-manager/actions/runs/51916148729) 排队中。此项在新 Worker 全量成功前仍标记待验收。


## 2026-12-26 BLK-035 账号终态归档端到端验收关闭

- **状态：已关闭（方案决策 + API/D1 + Chromium UI E2E）。**
- Product Worker Run [#51916148729](https://github.com/yitao2/tasks-manager/actions/runs/51916148729) 对 main SHA `bc3f21e584452c4d3297e858eb7e9d47c3ce8bab` 全量 success（47/47）。
- Chromium 实际在管理员账号目录筛选 disabled 账号并点击归档按钮，确认归档请求 200、目录可切换到 archived 并显示已归档、归档按钮消失。
- 管理员 Session 仍有效时重放归档请求得到 409 / `archived_account_immutable`；目标账号独立上下文中的原 Session 得到 401 / `unauthenticated`。
- 首轮 #51915515091 失败为测试顺序错误：重放检查放在管理员登出后。修复后 #51916148729 通过，失败不属于产品业务缺陷。
- 关闭范围不包括真实生产账号操作；真实 KDF、远程 D1、生产部署与员工 UAT 仍受对应门禁约束。


## 2026-12-26 KDF 门禁账号创建浏览器失败路径复验

- Product Worker Run [#51933737120](https://github.com/yitao2/tasks-manager/actions/runs/51933737120) 对 SHA `00d95af8fd409b404dc8ec4b3fe74e415139d5d1` 全量成功（46/47 success、0 failure、1 skipped：cargo-audit 安装步骤命中缓存，后续依赖审计步骤通过）。
- Playwright 管理员账号创建 UI 现在等待 `#account-create-message` 实际包含 KDF 门禁提示后再断言；避免仅等待元素可见造成异步渲染竞态。验证 503 `password_kdf_unavailable`、不返回 user_id/initial_password、不显示一次性凭据、表单恢复可操作且 D1 无半成品账号。
- 本轮仅关闭“管理员账号创建在 KDF Gate 关闭时的浏览器失败 UX”子项。真实 KDF 选型/Workers Free CPU 与内存测量、真实登录/改密/凭据签发、真实员工账号创建仍由 BLK-001/013/004 阻塞；不允许以此测试替代成功路径验收。
- 同一 Worker Run 同时复验 Rustfmt、Worker Wasm build/Clippy、原生测试、依赖审计、真实 Age + Wrangler 本地 D1 多表关系备份恢复、Topcoat artifact、SSR/Chromium、账号/组织/Session D1 专项及 28 项 migrations/ledger。


## 2026-12-26 Product Worker #51939514837 最终状态

- Run 已完成，Job `check` success；46/47 success、0 failure、1 skipped（cargo-audit 安装缓存命中）。完整日志未发现失败步骤。
- BLK-031 的本地 Age + Wrangler D1 恢复完整性子项关闭：源/恢复库 SQLite integrity_check 均为 `ok`，foreign_key_check 均无违规，15 类关系快照一致；SSR/Chromium、账号/组织/Session D1 专项及 28 项 migration ledger 同轮通过。
- 不关闭 BLK-001/013（真实 Workers Free KDF CPU/内存/并发及算法审批）、BLK-004（真实凭据认证闭环）、BLK-005（远程 D1/部署/公网授权）、BLK-031 的生产 Time Travel/外部异地介质/生产恢复与 RPO/RTO 子项。

- Product Worker #51950036349 已关闭本地登录限流 D1 Batch cleanup/reservation 故障注入子项；不解除 BLK-001/013、BLK-005、BLK-031 的远程资源与生产授权门禁。

## 2026-12-26 最新阻塞状态校准

- Product Core #51952004876 与 Product Worker #51952667299 均通过；本地 PBKDF2 固定格式解析单测和 `/setup` 匿名页面安全 smoke 已验收。
- BLK-035 账号终态归档策略已按方案 A 冻结并完成实现/Chromium 旅程验收；不再作为待决策项。历史段落保留原记录，当前状态以本节为准。
- BLK-016 业务时区与统计窗口口径已冻结并接入个人/团队/项目统计；真实公司业务数据人工复算仍作为独立验收事项，不把本地合成数据一致性当作业务数据复算。
- 仍开放且不可绕过：BLK-001/013 Workers Free 真实 KDF CPU/内存/并发及算法审批；BLK-004 真实登录、初始凭据签发、首次改密/密码重置成功闭环（依赖 KDF）；BLK-005 远程 D1 容量、远程操作/部署/公网入口授权；BLK-031 生产 Time Travel、外部异地密文介质和生产恢复/RPO/RTO。
- 本轮没有执行远程 KDF、远程 D1、生产迁移、部署或公网开放。

## 2026-12-26 管理员账号表单验收关闭

- Product Worker #51954507518 完整通过；管理员账号表单 member/team role 的团队 required 状态与 reset 恢复回归关闭。
- 本轮仅覆盖合成管理员 Session 下的前端表单状态，不代表真实账号创建/初始密码签发已通过；BLK-001/013 与 BLK-004 继续保持 KDF/认证门禁。
- 下一项本地回归为 OriginLayer 无 Origin/Fetch Metadata 的非浏览器请求默认策略；不得将其扩展为对跨站请求的放行。

## 2026-12-26 OriginPolicy 默认例外安全矩阵通过

- Product Worker #51956259000 完整通过；无 Origin/Fetch Metadata 的非浏览器请求仍必须经过 Session/RBAC/KDF Gate，匿名 401、普通成员 403、系统管理员 503；无 Cookie/凭据泄露、无 D1 半成品账号。
- 该项关闭的是 OriginPolicy 默认例外边界的本地 HTTP 回归，不改变跨站请求拒绝策略，也不解除真实 KDF、远程 D1、生产部署和灾备授权门禁。


## 2026-12-26 晚间认证与 Worker 全量回归

- Product Worker #51957023660 对 SHA `7578a07722ac0e936510fdc2e0df2d0e93337cef` 完整成功（46/47 success、0 failure、1 cargo-audit cache-hit skipped）。本地登录限流 D1 Batch cleanup/reservation 两种故障注入、PBKDF2 候选哈希格式解析、`/setup` 拒绝路径、管理员角色/Team 表单、OriginPolicy 无来源头默认例外均已有独立验收证据。
- #51955752951 曾因 smoke harness 对 padded base64url Session Token 的断言过严而失败；修复提交 `3acfc9e` 后 #51956259000、#51957023660 全量通过。该项为测试夹具问题，已关闭。
- 仍开放的 B0 门禁不变：Workers Free KDF CPU/内存/并发与算法审批；真实密码登录/凭据签发；远程 D1/部署/公网入口逐次授权；生产 Time Travel/外部备份/RPO-RTO。


## 2026-12-27 Session Cookie 失败清理技术边界复核

- `start_and_persist_session()` 的失败清理覆盖时间转换错误和 SessionIssueService 错误；D1 Session INSERT 与审计写入在同一 Batch 中。适配器级测试已验证 Topcoat state/CookieJar/最终 Set-Cookie，不等同于 Worker HTTP Runtime 证据。
- 登录路由固定注入 `WorkerKdfGate`，禁止为了触发签发失败而模拟密码验证成功或开放生产测试参数。
- 可评估仅编译进隔离测试 Worker 的专用入口，直接调用生产 Session issuer 并用本地 D1 trigger 注入 Batch 失败；需额外证明默认/生产构建不存在该入口。未完成前该子项保持开放。

## 2026-12-27 M5 手册核对进度

- 已核对页面路由/API 存在性、备份与恢复脚本参数、临时文件清理、远程 D1 导出授权边界。
- 安全响应头现行实现是 `public/_headers` 覆盖静态 `/_topcoat/assets/*`，Worker `SecurityHeaders` Layer 覆盖动态响应并跳过该静态前缀。历史“删除 public/_headers”记录已被当前源码推翻，后续文档按当前源码为准。
- 尚待逐项核对账号管理、Team/Project 管理、员工任务生命周期的 UI 操作前置条件、角色权限、错误码与恢复步骤。

## 2026-12-27 Team / Project 权限矩阵复核

- 管理员手册已依据 `crates/identity-application/src/organization_resource_lifecycle.rs` 补齐 Team/Project 创建、编辑、归档、恢复的主体权限、初始负责人限制、`expected_version` 并发冲突和稳定错误码。
- 源码核对确认 Team 创建/归档/恢复为系统管理员专属；Team 编辑支持 Team Scope `team:manage`；Project 创建支持所属 Team `team:manage`，但初始负责人仅管理员可指定；Project 编辑/归档支持 Project `project:manage` 或所属 Team `team:manage`；Project 恢复仅允许系统管理员或所属 active Team 的 `team:manage`，因为方案 A 在归档时已永久撤销 Project Scope 角色。
- 此项关闭的是手册与源码契约一致性审查，不代表生产环境人工操作演练。

## 2026-12-27 Product Worker 全量复验通过（#52042966945）

- Product Worker [#52042966945](https://github.com/yitao2/tasks-manager/actions/runs/52042966945) 对精确 SHA `27e6748fd49e9c4322017fbd1e89c3bf3a780b39` 完整 success：49 项成功、0 失败、1 项跳过（`Install cargo-audit` 命中缓存；Rust 依赖审计步骤实际执行并成功）。
- 通过项包括：核心 Markdown 静态检查、Rustfmt、正式与隔离 Feature Wasm 构建、Clippy、Worker 原生测试、Rust/npm 依赖审计、真实 Age + Wrangler local D1 备份恢复、Topcoat Worker artifact、SSR/Chromium、Session HTTP Cookie 失败清理故障注入、Team/Project 生命周期、账号/权限/统计 D1 专项、fresh migrations 与 migration ledger。
- 本轮处理的是自动化测试夹具问题，不是放宽产品权限：本人进展页断言改为按合成作者记录隔离；任务生命周期夹具先建立 Team 成员关系再授予 Team Scope 角色；员工自主创建任务的浏览器身份补齐对应 Team 的 `team_member` Scope 角色。服务端原有成员关系与 RBAC 检查保持不变。
- 上述测试修复均在 `main`，本轮没有修改生产业务运行时代码。自动化结果仍来自本地 Wrangler、隔离 D1、合成 Session 和 Chromium，不代表人工 UAT 或生产环境验收。
- 未执行 Remote Dev、远程/生产 D1、生产备份恢复、Worker 部署、公网开放、真实账号数据操作或真实员工 UAT；KDF、真实认证、远程容量和生产灾备门禁继续保持关闭。


## 2026-12-27 当前 main 全量 Worker 验收复验（#52050555864）

- Product Worker [#52048580624](https://github.com/yitao2/tasks-manager/actions/runs/52048580624) 对精确 SHA `75b10336daa5f6b5c13adcac7c8f93b8e80f8c12` 完整 success：49 项成功、0 失败、1 项 `Install cargo-audit` 因缓存命中跳过，Rust 依赖审计实际成功。文档静态检查、Rustfmt、正式/隔离 Feature Wasm build、Clippy、原生 Worker tests、Rust/npm audit、Age/Wrangler local D1 备份恢复、Topcoat artifact、SSR/Chromium、Session HTTP 故障注入、Team/Project 生命周期、账号/权限/统计 D1 专项和 fresh migrations/ledger 全部通过。
- 本次新增 task-create fixture preflight 验证合成员工账号、团队、成员关系和 task:create Scope 授权完整；本轮完整测试通过，没有通过扩大权限或改动产品授权策略解决。
- 本轮没有修改产品运行时代码。BLK-001/013、BLK-004、BLK-005、BLK-031 及 M5 人工 UAT/真实员工试用门禁仍然开放；当前 Worker 成功只覆盖隔离本地环境。


## 2026-12-27 当前主线与认证授权门禁校准

- Product Worker #520816 已通过角色授予 API 层级与 Team/Project Scope 边界测试；Product Worker #521059 已通过文档校准后的 Worker 全量复验。
- Session 签发失败后的 Worker HTTP Cookie 清理子项已由 Product Worker #52032040106 关闭；不解除真实密码登录/KDF 门禁。
- 新增的管理员密码重置与首次改密 KDF fail-closed 响应 no-store 断言等待下一轮 Worker 验收。
- KDF 远程 benchmark：2026-12-18 的一次性 Remote Dev 授权不覆盖当前 main SHA；必须针对准确 SHA 重新取得明确授权。不得自行复用旧授权，不得将 Remote Dev benchmark 扩展为 D1/部署/公网操作。
- 其余独立门禁不变：Workers Free CPU/内存/并发真实测量与算法批准、真实登录/初始凭据/改密/重置成功闭环、远程 D1 容量、生产 Time Travel/异地备份/恢复与 RPO/RTO、部署和内部访问开放。


## 2026-12-27 最新自动化验收证据

- Product Worker #52107025836 已通过管理员密码重置/首次改密 KDF fail-closed 503 的单一 no-store 与无 Cookie 断言，以及动态路由安全响应矩阵。
- Product Worker #52108002406 已通过主管/组长各自 Session 的逐级角色授予正/负向 API 测试：直属下级成功、越级/非直属 409、无权角色 403。
- M5 人工 UAT 未执行；Workers Free 真实 KDF 测量和算法审批、真实凭据登录、远程 D1/生产容量、生产备份恢复、部署及内部访问授权仍开放。KDF Remote Dev 需针对当前准确 SHA 重新授权。


## 2026-12-27 最新主线状态与新增回归待验收

- Product Core [#52109823653](https://github.com/yitao2/tasks-manager/actions/runs/52109823653) 与 Product Worker [#52109826059](https://github.com/yitao2/tasks-manager/actions/runs/52109826059) 对产品运行时代码 SHA `ea13507e442ec927efb69ba852b89d3727776d4f` 均完整 success；Core 的 162 项组织/RBAC/审计 D1 测试、9 项匿名统计样本校验器测试及统计窗口解析器边界测试通过；Worker 的 49 success、0 failure、1 cache-hit skipped（Rust 依赖审计实际执行成功），Wasm/Clippy、SSR/Chromium、Session 故障注入、D1 专项和本地备份恢复通过。
- `73da8c68958f23c1168db47cdcfac3fbe9ec3a12` 新增的代理授权重叠时间窗回归（跨委派人拒绝、相邻半开区间允许）和代理人尝试撤销授予自己的授权（403 拒绝且权限保持）已由 Product Worker #52116003141 完整验收通过。该 run 也通过 Chromium smoke、Rust fmt/Wasm/Clippy/native tests、全量本地 D1 migrations 与 ledger 校验。
- 新发现的错误契约问题：D1 overlap trigger 的 ABORT 目前会被 `create_delegation_atomic` 统一映射为 503 `delegation_unavailable`，而预期冲突语义为 409 `delegation_conflict`。数据库仍拒绝重复授权，不构成越权放行；需保留并发保护，修复错误分类并补充 API 断言。
- M5 手册的代理授权入口、API 字段、权限白名单、时间区间、撤销权限和稳定错误码已补充；M5-ORG-008 人工操作仍待隔离环境逐项演练。
- BLK-001/013（Workers Free KDF 真实资源测量及算法审批）、BLK-004（真实凭据认证成功闭环）、BLK-005（远程 D1 容量与操作授权）、BLK-031（生产 Time Travel/异地备份/恢复及 RPO/RTO）均保持开放。本轮没有执行 Remote Dev、远程/生产 D1、生产迁移、Worker 部署、公网开放或真实账号数据操作。


## 2026-12-27 Project 恢复权限二次对照

- 发现管理员手册与历史权限复核台账把 Project archive 和 restore 写成同一授权集合。
- 对照 `OrganizationResourceService::restore_project`、D1 `restore_project_atomic`、迁移 0013 归档撤权 trigger 及 M5-ORG-007：Project archive 可由系统管理员、Project Scope `project:manage` 或所属 Team Scope `team:manage` 执行；restore 的最终 D1 写入守卫只允许系统管理员或所属 active Team 的 `team:manage`。方案 A 已撤销旧 Project Scope 角色，不能把历史 project_leader 当作恢复权限。
- 管理员手册与本台账已分开记录归档/恢复权限；不修改运行时代码。该复核为源码契约校准，不替代 M5 人工演练。


## 2026-12-28 Workers Analytics 内存字段修正

- `.github/workflows/teamwork-poc.yml` 改用 Cloudflare Workers GraphQL `quantiles.memoryUsageBytesP999`，移除非必要的单独 Wasm memory 字段依赖。Cloudflare 128 MB isolate 限制包括 JavaScript heap 与 WebAssembly allocations。
- 当前工作流仍未经实际 Remote Dev 验证；如果 Analytics schema /权限/采样行为与预期不同，测试应失败关闭，不扩大权限或降低 KDF 参数。


## 2026-12-29 B 部分认证审查状态

- 已完成正式认证代码的静态审查，范围与结论见 `docs/AUTH-KDF-WORKERS-RUNBOOK.md` 和 `docs/AUTHENTICATION-ACCEPTANCE-TEST-BACKLOG.md`。
- 没有发现可在不改变安全策略的前提下需要立即修复的代码缺陷；不为制造代码变更而修改已通过实现。
- 真正的外部阻塞仍是 BLK-KDF-REMOTE：Run #129 已取得有效的部分样本——Argon2id 541 次请求有 46 次在 concurrency=10 触发 CPU time limit 相关失败；PBKDF2 cold request HTTP 500；Analytics CPU/memory 指标缺失。当前不能批准生产 KDF。用户已删除一次性 KDF Token；若要继续远程测量，必须先修复/补齐本地诊断，再针对新 SHA 重新单次授权并配置新 Token。未取得新授权前不执行远程操作，WorkerKdfGate 保持 fail closed。


## 2026-12-29 Remote KDF #127 启动诊断

- #127 在 Wrangler Remote Dev 启动阶段失败，无有效 Cloudflare KDF/Analytics 样本。新诊断补充真实 Session PID、退出码、脱敏日志、状态 Artifact 和失败路径 harness；CI 通过前保持 BLK-KDF-REMOTE 阻塞。
- 新 SHA 仍须用户重新单次授权；不重跑 #127、不复用其授权。WorkerKdfGate 继续 fail closed。


## 2026-12-29 远程进程树收尾补强

- 进程清理按 session/PGID 终止整个进程组，即使最初的 Wrangler leader 已退出也不会跳过仍存活的后代进程。
- 本地 stub harness 在 Wrangler 模拟启动失败时额外派生后台子进程，断言退出码保留、敏感日志脱敏且遗留子进程被回收；该回归由 Auth Benchmark POC CI 自动执行。


## 2026-12-29 B / M5 阶段 A 并行推进边界

- B 阶段中非 KDF 的认证审查、Session/授权重验和 Workers Free 测量材料准备不依赖 Remote Dev，可继续并行执行。
- Remote KDF 真实测量、算法/参数审批、生产 KDF 接入和真实密码认证成功路径组成独立串行门禁；只有本地 CI 通过、测量方案与资源清理准备完成后，才向用户申请针对准确 main SHA 的一次性远程测量授权。
- M5 阶段 A 的 22 项本地/隔离人工用例可与 B 的非 KDF 工作并行，不等待 KDF 远程授权。pending/KDF-gated 身份只用于验证界面和 fail-closed 拒绝；不得将其记为密码登录成功。
- Windows 操作者使用 `docs/M5-WINDOWS-WSL2-RUNBOOK.md` 在 WSL2 Ubuntu/WSLg 中运行现有隔离入口；人工结果逐项写入 M5 矩阵，不以 CI 绿灯代替人工验收。


## 2026-12-29 BLK-KDF-REMOTE 与 M5 阶段 A 解耦

- BLK-KDF-REMOTE 只阻塞远程 KDF 资源测量、算法审批及其后的生产 KDF 接入/真实密码认证成功路径。
- 它不阻塞 B 非 KDF 的认证源码审查、Session/授权重验和本地测试，也不阻塞 M5 阶段 A 的 22 项本地/隔离人工验收。
- 解除远程测量授权阻塞的条件：诊断 harness 通过、最新同 SHA Product Core/Worker 成功、测量配置与临时凭据清理方案复核完成；届时再向用户申请准确 SHA 的一次性授权。
- M5-UAT-001 真实员工登录、M5-UAT-002 真实匿名样本双人复算、M5-UAT-003 生产灾备仍是独立授权阻塞，不得因本地 M5 通过而解除。


## 2026-12-30 Auth Benchmark #236 本地回归关闭

- Run [#52680782543](https://github.com/yitao2/tasks-manager/actions/runs/52680782543)，SHA `46b935d4c268d44d341801164149a3c20ccca9d9`：16 个实际检查步骤全部 success、0 failure。
- Worker Wasm build、本地 Wrangler PBKDF2 Web Crypto smoke、Rust/npm audit、native tests、Wasm Clippy 和远程失败诊断 harness 均通过。本轮没有调用 Cloudflare Remote Dev，不依赖 KDF Token。
- 关闭本地 KDF harness/诊断代码回归；不关闭生产算法准入、Remote CPU/memory/Analytics 实测和真实密码认证门禁。`WorkerKdfGate` 保持 fail closed。


## 2026-12-30 PBKDF2-only 本地验收关闭

- [Auth Benchmark #237](https://github.com/yitao2/tasks-manager/actions/runs/52694982970)：终态 success。
- [Auth Benchmark #238](https://github.com/yitao2/tasks-manager/actions/runs/52695403743)，代码 SHA `0f6cb45c2719556b0a0ef07be49fa3b4f51de0c1`：终态 success，17 项实际检查全部通过、0 failure。
- 旧算法移除断言、PBKDF2 Worker 固定向量、Worker-name allowlist、Analytics validator、远程失败 harness、Wasm build、本地 Wrangler smoke 均有本地 CI 证据。Argon2id 已从当前候选、POC 和远程矩阵正式移除。
- 尚未完成：PBKDF2 Remote Dev cold HTTP 500 根因与 CPU/memory/Analytics 实测。当前 KDF Token 已删除，新远程测试需要最新 main SHA 在启动前实时核验 GitHub `main` HEAD，并将完整 SHA 写入当次授权信息 的一次性授权和新专用 Token；这不授权部署、D1 或公开访问。WorkerKdfGate 保持 fail closed。


## 2026-12-30 #253 与新的单次远程授权

- Auth Benchmark #253 [Run 52734215953](https://github.com/yitao2/tasks-manager/actions/runs/52734215953)，SHA `b1a68c3b082685c94d7dee72af859bbc4dbd9442`，20/20 实际步骤 success；本地 Preview Observability、配置 allowlist、Worker-name、Analytics validator 和 Remote Dev 失败清理问题已关闭。
- 本轮用户再次明确答复“可以了，继续持续执行”，仅授权一次新的 60k PBKDF2 Remote Dev 合成测量。新 token/Account ID/Analytics preflight 必须成功，否则不得启动 Remote Dev；本次仅允许 541 请求矩阵与资源指标读取，不包含其他远程变更。
- 旧 #133 的 541/541 仅是请求兼容性结果；Analytics 空数组意味着 CPU/内存未测量。任何新结果缺少 Analytics 完整样本、超过既定阈值或出现请求失败均保持 fail closed。60k 仍未获生产安全批准。


## 2026-12-30 KDF Analytics 第二轮终态与真实卡点

- #137 [Run 52745699870](https://github.com/yitao2/tasks-manager/actions/runs/52745699870)，SHA `489f70bfe2d35a816880807cfc0cf88893216251`，541/541 HTTP 200、0 失败，Remote Dev session stopped=true；deploy-phase0 skipped。
- Artifact 18241150470 的 Analytics JSON 为 `{"data":{"viewer":{"accounts":[{"workersInvocationsAdaptive":[]}]}},"errors":null}`。Preview query 和不带 isPreview 的精确 scriptName fallback 均无 invocation rows。
- Preview Observability 开关已经启用，故 #137 排除“忘记配置 Preview Observability”这一单一原因；仍需确定 Wrangler Remote Dev 临时 session 的 scriptName/preview identity 是否进入 workersInvocationsAdaptive，以及它是否能由该 Analytics dataset 观测。
- Cloudflare 文档描述 `wrangler dev --remote` 上传到临时 preview environment；而 `wrangler preview` 明确创建/更新一个 Preview deployment。两者不可混为一谈。改用 `wrangler preview` 可能创建持久化 Preview 资源，不属于本次已消耗授权，不得自动执行。
- 下一步只做代码/文档/API schema 研究和本地 mock：核对 Wrangler Remote Dev 实际 Worker/Preview identity、Cloudflare Analytics dataset 的维度与 ingest 延迟；给查询加入保留原始 GraphQL 响应/时间窗/预期名称/实际 dimensions 的诊断。不得再跑远程 541 请求，除非用户为明确新方案重新授权。
- 新建 Cloudflare 专用 Token 和 GitHub Secret 尚需用户手动撤销/删除；GitHub connector 不支持 secrets API。保留独立 D1 Token 和 Account ID。WorkerKdfGate 保持 fail closed。


### 根因已进一步收敛：Remote Dev 与 Preview deployment 的身份不同（2026-12-30）

Cloudflare 官方文档现已明确：`wrangler dev --remote` 是临时远程开发会话，当前 Local Development 文档说明该模式不提供 deployed Worker identity；Workers Preview Metrics 是为 `wrangler preview` 创建的 Preview deployment 提供的指标。由此，#137 在 Preview Observability 开启后仍然没有 `workersInvocationsAdaptive` 行，最符合的解释是当前测试运行模式与 Analytics 数据模型不匹配，而不是再缺一个配置开关。

后续方案：
1. 先实现独立的 Preview deployment benchmark harness：唯一 Preview name、仅合成请求、限定 Workers Scripts Edit + Account Analytics Read、等待 Preview 可用、541 请求、Preview Analytics 验收、无论成功/失败均执行 `wrangler preview delete` 并验证清理。
2. 本地以 stub/mock 测试创建、等待、请求、Analytics 校验、超时、失败与清理，不实际创建 Preview。
3. 真实运行前必须重新取得单次授权；该模式会创建持久化 Preview deployment，且若启用 workers.dev Preview URL 会产生临时可访问地址。本次 Remote Dev 授权不包含它。


## 2026-12-30 KDF Preview Harness 当前卡点

- Remote Dev #133/#137 已终态；541/541 请求成功但 Preview Analytics 无 invocation rows，CPU/内存资源门禁失败关闭。旧 Remote Dev workflow 已退役。
- 新 Preview Harness 代码已落 main：Bearer fail-closed、随机 token、541 请求、精确 Analytics、自动删除及 URL 404/410 验证。Auth Benchmark #281 等待 CI Runner；完成前不创建真实 Preview。
- 新 Preview workflow 为手动触发且默认不运行；实际创建公开 workers.dev Preview URL 需要用户对准确 SHA 新的明确单次授权。
- 用户尚需撤销 #137 新 Cloudflare Token、删除 GitHub Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN`。连接器不支持 Secrets 管理 API；保留 D1 Token/Account ID。


## Preview 公开 URL 生命周期风险（2026-12-30）

- Cloudflare #15945/#73 报告 Preview 删除后部分 alias 仍执行旧 deployment，且不可通过重复 delete 立即撤销。该问题不能通过本地 mock 证明平台已修复。
- Preview Harness 已加 256-bit Bearer、1-hour hard expiry、secret revoke、Preview delete、parent Worker delete、URL 404/410 验证。若 URL 仍可访问，Job fail；旧代码在 expiry 后 503。
- 真实 Preview workflow 必须由用户明确手动触发并接受临时公开 URL 与已知删除残留风险；当前不触发。


### Preview Token 新旧隔离

- 新 Preview workflow 使用独立 `CLOUDFLARE_PREVIEW_TEST_API_TOKEN`，旧 `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 不得复用。
- 用户需撤销 #137 的旧 Token 并删除旧 GitHub Secret；新 Preview Token 仅在明确授权运行前创建。


## 2026-12-30 21:43（北京时间）KDF Preview 下一阶段真实卡点

- #133/#137 Remote Dev 541 请求均通过，但没有 Preview invocation metrics；资源验收未通过，旧授权和 Token 不可复用。
- #9e8ee000 已修正 Analytics 聚合维度；#d9270c28 修正 Preview config missing-auth 测试夹具和 Token 缺失提示。#305 旧 SHA Run 52767008494 终态失败，原因是旧 fixture 未实际删除认证设置；#311 当前 SHA Run 52768084039 正在执行验证。
- 真实 wrangler preview 会创建独立 Preview deployment 和默认公开的 workers.dev URL；preview secret put/delete 也会创建新 deployment。删除后还必须验证 URL 404/410，且可能存在已知 Preview alias 残留风险。不能在未明确授权真实公开 URL 的情况下自动创建。
- 可继续的非授权工作：本地 harness/Analytics 聚合测试、CI 失败修复、配置/清理安全审查、M5 本地隔离准备和文档台账。
- 真实 Preview 测量前的用户门禁：新建独立 Cloudflare Token（Workers Scripts Edit + Account Analytics Read），配置 GitHub Secret CLOUDFLARE_PREVIEW_TEST_API_TOKEN，并针对准确 main SHA 明确授权一次公开 workers.dev Preview 创建与清理。不得复用 Remote KDF Token。
- 旧 CLOUDFLARE_REMOTE_TEST_API_TOKEN 需用户手动撤销/删除；D1 Token 不受影响。


## 2026-12-30（北京时间，UTC+8） 最新 CI 与权限边界回写

- 当前 main SHA：04bd828cdea6fa170629f0a9c9da267a330bc7df。
- Auth Benchmark #311/#312 为历史失败：#311 是旧 Preview config fixture no-op；#312 是旧 Preview cleanup 测试的命令断言未匹配 Wrangler 版本字符串。#313（Run 52770045382，SHA 2a79fb7de9512213cafa557713bd6e48b57739a6）正在执行，包含 fixture、Analytics 聚合、Preview cleanup 断言修复，以及 Preview auth config 缺失/false 时 fail-closed 的 Rust 代码和单测。尚未终态，不得写为通过。
- Product Worker #870（Run 52769819313，SHA afa326151327bc0e051c4a0be0e792446bb366bf）正在执行；已通过 Rust fmt、Wasm check、Clippy、native tests、D1 rows_read budget test、production migration ledger 比较器 5 项单测、KDF harness 前置项，当前在 Playwright Chromium 安装步骤。
- D1 容量复测代码已改为：production DB 只读查询 schema 和 d1_migrations 文件名集合，不创建 production DB、不运行 production migrations、不写生产数据；只有本轮唯一临时容量库执行 migrations、合成数据和清理。提交 afa32615；移除 production migrations 工作流步骤提交 6003026b；手动 workflow_dispatch 需 main + confirm_capacity_test=true 提交 04bd828c。
- D1 workflow push 事件 #9 因无 [remote-d1-once] 标记而 skipped，没有远程 D1 操作。定时任务仍为 2026-12-31 00:05 UTC / 北京时间 08:05；4.2M rows_read 预算不变。
- Preview 真实 deployment 尚未创建，未创建新 Preview Token，未产生公开临时 URL。真实运行必须另行明确授权；Remote Dev 两轮旧授权不得复用。
- WorkerKdfGate 继续 fail closed；PBKDF2 60k 仍为测试参数，不是生产安全批准。旧 CLOUDFLARE_REMOTE_TEST_API_TOKEN 撤销与 GitHub Secret 删除仍待用户留证；新 CLOUDFLARE_PREVIEW_TEST_API_TOKEN 尚未创建。
