# TeamWork 常见问题与故障处理 Runbook（验收草稿）

> **2026-12-28 最新本地/隔离自动化状态：** Product Worker #838 [Run 52264403010](https://github.com/yitao2/tasks-manager/actions/runs/52264403010) 对产品代码 SHA `980eb730e2b312be040b08a0cf6c5ba65aacbb8a` 完整通过：56 个实际步骤成功，只有 `Install cargo-audit` 因缓存命中 skipped，依赖审计主体实际通过。Product Core #631 [Run 52266126703](https://github.com/yitao2/tasks-manager/actions/runs/52266126703) 与 Product Worker #839 [Run 52266126685](https://github.com/yitao2/tasks-manager/actions/runs/52266126685) 对最终同步 SHA `c5dc7e49c6efafce18c68d5ae90e3a9ffdbeaac8` 均终态 success；Core 16 个实际检查通过，Worker 56 个实际步骤成功、1 个缓存安装步骤 skipped、0 failure。覆盖 KDF Web Crypto/CSPRNG 候选 Runtime、管理员重置 Chromium、Session/改密 D1 Batch 回滚、组织/账号/RBAC/Analytics、Age/Wrangler 本地恢复和 fresh migrations/ledger。以上均为本地/隔离自动化，不构成人工 UAT 或生产验收。M5 22 项本地/隔离人工旅程尚待操作者逐项记录；真实 KDF/凭据成功路径、远程 D1、生产灾备、部署/访问入口和真实员工试用仍未完成或未获授权。

> 状态：内部验收草稿，**未经过生产部署或真实员工事故演练**。
> 适用对象：系统管理员、值班支持和受授权运维人员。
> 版本基线：`main`；状态校准日期：2026-12-27。
>
> 当前产品代码验收：Product Core [#52134545218](https://github.com/yitao2/tasks-manager/actions/runs/52134545218) 与 Product Worker [#52134545226](https://github.com/yitao2/tasks-manager/actions/runs/52134545226) 对产品代码 SHA `ab692c1131aa38d990eb7018755a459465b8bff4` 完整通过。Worker 覆盖账号生命周期完整快照、Project Leader 归档恢复 404、Team/Project 代理有效状态、migration 0029 审计触发器回滚/去重、local D1 备份恢复和 SSR/Chromium。均为本地/隔离环境结果。真实 KDF/登录、远程 D1、生产 Time Travel/异地介质、部署和员工 UAT 仍未完成/未获授权；本文未经过生产部署或真实员工事故演练，仍为验收草稿。

> **最新验收状态（2026-12-27）：** 上述双轨自动化证据仅来自本地/隔离环境，不代表真实凭据认证、生产 D1/灾备、部署或真实员工事故演练已完成。本 Runbook 仍为验收草稿。

> **历史验收记录：** 早期 Worker/Core 结果仅保留作历史追溯；当前唯一有效验收基线以 `docs/EXECUTION-ROADMAP-2026-12-28.md` 和 `docs/PRODUCT-DEVELOPMENT-PLAN.md` 顶部状态为准。
> **当前交付/授权边界：** 本地 KDF candidate Runtime 已通过，但只在隔离 Worker 里验证 Web Crypto/CSPRNG 正确性和故障 fail-closed；`WorkerKdfGate` 继续 fail closed，真实成功登录、Session 签发、初始凭据、改密和管理员重置仍不可用于真实员工。Remote KDF #126 在 Remote Dev 启动前失败，没有 Cloudflare 资源样本，旧 SHA 授权失效。远程 D1、生产灾备、正式部署/访问入口和真实员工试用仍须分别单独授权。本文所引 CI 均不构成人工 UAT 或生产验收。
> **当前交付/授权边界：** 本地 KDF candidate Runtime 已通过，但只在隔离 Worker 里验证 Web Crypto/CSPRNG 正确性和故障 fail-closed；`WorkerKdfGate` 继续 fail closed，真实成功登录、Session 签发、初始凭据、改密和管理员重置仍不可用于真实员工。Remote KDF #126 在 Remote Dev 启动前失败，没有 Cloudflare 资源样本，旧 SHA 授权失效。远程 D1、生产灾备、正式部署/访问入口和真实员工试用仍须分别单独授权。本文所引 CI 均不构成人工 UAT 或生产验收。

## 1. 适用范围与安全原则

本 Runbook 处理 TeamWork 页面/API、身份与权限、任务、通知、统计、D1、备份/恢复及发布相关问题。

**任何事故中优先遵循以下原则：**

1. 先保护数据和访问边界，再恢复服务。不要为恢复可用性而关闭鉴权、跳过 Scope 检查或使用弱密码哈希。
2. 先确认当前环境是本地、测试还是生产，再执行命令。禁止根据 Worker 名称或页面文字猜测数据库目标。
3. 不得在工单、终端日志、截图、Issue 或聊天中粘贴 Cloudflare API Token、Age 私钥、Cookie、Session Token、明文备份或真实员工敏感数据。
4. 遇到 5xx、D1 错误、迁移失败或恢复异常时，先保留错误时间、请求 ID、提交 SHA、迁移 ledger 和脱敏日志；不要盲目重试可能产生副作用的写请求。
5. 远程 D1 migration/export/restore、Time Travel、Worker 部署、切换绑定、打开公网/Preview URL 均属于独立高风险操作，必须先取得针对目标和动作的明确单次授权。代码合并、CI 通过和历史授权不能替代本次授权。
6. 不得直接编辑生产 D1 表绕过正式 API。禁止手工插入用户、角色、成员关系、Session、任务、事件或通知。

## 2. 事故分级与首轮记录

| 级别 | 示例 | 首要动作 |
|---|---|---|
| S0 安全事件 | Token/私钥疑似泄露、越权读取其他团队数据、未授权公网暴露 | 停止相关操作，保护证据，立即通知系统负责人；凭据轮换和权限变更需按授权执行 |
| S1 广泛服务故障 | 大面积 5xx、登录全部失败、数据库不可用、数据异常 | 暂停有副作用的操作，核对环境/提交/部署状态和 D1 状态，组织受控排查 |
| S2 局部业务故障 | 单用户无权查看资源、某条任务更新冲突、单条通知异常 | 复现单一用户旅程，核对 Scope、资源状态和任务事件，不扩大权限 |
| S3 交互/内容问题 | 页面显示、筛选、文案或空状态不正确 | 记录页面、筛选条件、浏览器版本和脱敏截图，按普通缺陷修复 |

每次记录：发生时间（UTC）、环境、`main` SHA、页面/API 路径、HTTP 状态、请求/Trace ID（如有）、受影响功能、是否有数据写入、最近一次成功操作、恢复验证结果。只记录完成排障所必需的最少信息。

## 3. 常见问题（员工侧）

### 3.1 无法登录或提示没有有效会话

当前正式生产登录、生产 PasswordVerifier/KDF、首次改密和账号发放尚未闭环。若处于当前开发/验收阶段，没有正式员工可用账号是预期限制。

- 不要通过 D1 手工插入用户或写入临时密码。
- 不要尝试测试账号、模拟 Session 或弱哈希绕过生产门禁。
- 若未来内部试用中发生单用户 401，先确认管理员是否发放账号、账号是否 active、浏览器是否保留有效 Session；不要发送 Session Cookie 给支持人员。
- 若出现 503 或多个用户同时失败，升级为 S1，记录错误时间和请求 ID；检查 Worker 与 D1 可用性。不得仅凭 401/503 页面提示更改账号状态。

### 3.1.1 管理员或团队管理者创建账号时提示生产 KDF 不可用

在 Workers Free 真实 KDF 资源测量与算法审批完成前，`WorkerKdfGate` 会主动 fail closed。管理员或团队管理者提交账号创建后若收到 HTTP 503 `password_kdf_unavailable`：

- 这是当前安全门禁的预期结果，不是密码输错或账号重名。
- 本次不会创建账号记录，也不会返回一次性初始密码；不要尝试手工写入 D1、复用旧初始密码或降低 KDF 参数。
- 不要反复提交同一账号请求；待正式 KDF 验收与授权完成后，再按正常账号创建流程操作。
- KDF 门禁关闭期间，系统管理员和团队管理者的账号创建都不可用。门禁开放后，团队经理只能创建主管、主管只能创建组长、组长只能创建普通成员；团队管理者的直属上级由服务端固定为当前操作者，不能通过请求体覆盖。
- 如果响应是其他错误码，按具体错误码和请求 ID 排查；不要将所有 503 都归类为 KDF 门禁。

### 3.2 看不到团队、项目或任务

常见原因是当前用户不是 active 成员、资源已归档、没有对应 Team/Project Scope 角色或任务超出授权范围。

1. 记录用户 ID（内部工单内使用，不贴到公开渠道）、资源 ID 和页面入口。
2. 由有权限的管理员核对团队/项目状态、成员关系和角色授权。
3. 如团队/项目已归档，按方案 A：恢复只恢复资源状态，不会复活旧成员、角色或代理；需要重新建立成员和授权。
4. 不要通过修改 URL、请求体中的 user ID/team ID/project ID 或浏览器脚本尝试访问其他 Scope。

### 3.3 任务进度保存失败或提示版本冲突

任务更新使用乐观锁。HTTP 409 `task_conflict` 通常意味着其他人先更新了任务、任务已归档或当前版本已过期。

1. 重新加载任务详情和最新事件历史。
2. 比较当前进度、状态、负责人和截止日期。
3. 基于最新版本重新编辑并提交，不要重放旧请求。
4. HTTP 400 `invalid_task_transition` 表示当前状态不能执行所选转换；HTTP 403 `permission_denied` 表示当前账号缺少任务操作权限；HTTP 503 `task_service_unavailable` 表示认证/授权/存储依赖不可用，先停止重复写入并检查服务状态。
5. 若任务数据发生非预期覆盖、版本回退或事件缺失，升级 S1/S2，保留任务 ID、版本号和脱敏事件信息。

### 3.4 任务被退回或无法直接完成

- 主管分配且要求验收的任务，应先提交为待验收，再等待有权限的人员处理。
- 验收不通过会退回进行中，必须查看退回原因并补充工作；退回操作要求非空原因。
- 项目验收权限只允许处理待验收任务，不自动获得任务字段编辑或负责人改派权限；任务字段编辑由系统管理员或 Team Scope `task:manage` 管理者执行。
- 完成任务必须满足系统的状态/进度规则（进度 100%）；不要把待验收当作已完成。
- 已完成/已取消任务的 reopen 需要对应 Scope 权限和非空原因，不能通过修改数据库状态完成。

### 3.5 没收到通知或未读数量不正确

第一版通知渠道只有站内通知。通知收件人由任务事件和通知 Spec 决定，不会自动向整条管理链或整个团队广播。

- 先检查 `/notifications` 未读列表和当前账号身份。
- 确认任务操作是否实际成功、是否产生对应事件，以及事件是否定义了当前用户为收件人。
- 标记已读是当前用户范围内的操作；跨用户通知 ID 应返回不泄露通知是否存在的幂等结果。
- 不要直接在 D1 插入 notifications 记录来“补发”。

### 3.6 报表与逾期数字不符合预期

个人/团队/项目时间统计已接入，统一使用 Asia/Shanghai 业务时区、默认最近 30 个自然日、7/30/90 天快捷、日/周/月趋势和 365 天最大跨度。当前提供逾期任务数、新增/首次完成/重复完成、按时完成样本与比例、累计阻塞时长。

- 不要用操作者浏览器时区或 Worker 运行时区替代 Asia/Shanghai。
- 按时完成率没有符合条件的样本时返回空值/“暂无样本”，不能解释为 0%。
- 报表已提供未来 3 个上海自然日内到期数，以及 1–3、4–7、8–14、15–30、31 天及以上逾期龄分布。超过 7 天未更新的未完成任务数、当前阻塞原因分布和当前阻塞龄分布已接入（不足 1 天、1–3、4–7、8–14、15 天及以上）；阻塞原因取最新进展记录，未填写时归入“未填写”；状态事件不一致会单独显示，不能当作正常阻塞龄。未显示指标不能解释为 0。
- CSV 与页面统计必须使用相同窗口、粒度和授权 Scope；发现跨团队/项目数据时按 S0/S1 处理。

### 3.7 “我的进展记录”为空或缺少某条历史记录

`/work-logs` 仅展示当前登录用户本人提交、并且当前仍在授权范围内的进度记录。它不是团队成员工作日志的管理员全量视图。

- 确认记录确实由当前账号提交；同一任务由其他人提交的进度不会出现在你的本人进展页。
- 检查关联任务的团队/项目是否仍处于 active，以及当前账号是否仍是 active 成员并保有相应 Scope 的任务读取权限。
- 移出项目/团队、成员关系停用或 Project/Team Scope 角色撤销后，对应历史记录会从本人进展页隐藏；历史事件仍保留用于任务详情和审计追溯，不会因重新归档/恢复而自动复活授权。
- 如需核对其他成员的工作情况，使用有权限的任务详情历史或统计报表；不要尝试向接口传入其他人的 `user_id`。

## 4. 常见问题（管理员侧）

### 4.1 管理员账号资料更新失败

资料 PATCH 仅支持 display_name/email；不支持修改用户名、密码、账号状态、直属上级、角色或成员关系。

- 400：检查字段格式、长度和是否至少提交一个变更字段。
- 403：确认当前 Session 是 active system_admin 且具有 `user:update:all`。
- 404：核对目标账号 ID。
- 409：核对邮箱唯一性、账号是否 archived、并发变化或目标记录是否已变化；重新读取后再操作。
- 503：视为存储/审计事务不可用，不要重复盲目提交；检查当前 D1 Worker 日志与迁移状态。
- 显式清除邮箱使用表单提供的清除语义，不要把未提交字段当成清除。

### 4.2 禁用/启用账号失败

系统管理员账号状态变更需要 `user:disable:all`。服务端保护最后一个 active system_admin；禁用时递增 `auth_version` 并撤销该账号现有 Session。禁用状态会使账号的直接 Scope 角色和双向代理授权在授权查询中失效，但不会像终态归档一样撤销成员关系、角色或代理记录。

- 403：检查操作者是否为有效系统管理员并持有 `user:disable:all`。
- 409：重新读取目标状态，确认是否触发最后管理员保护、归档账号不可变或状态冲突。
- 禁用成功后验证旧 Session 返回 401，且该账号不能通过直接或代理授权访问业务 Scope。
- 启用成功后，旧 Session 不会恢复；必须重新登录。仍未过期、未撤销且 Scope 成员/角色条件仍满足的原授权会随账号重新 active 而恢复生效。若不希望恢复旧授权，应在归档或启用前按正式成员/角色/代理撤销流程处理。
- 账号归档与禁用不是同一操作。BLK-035 已冻结方案 A：只能归档已禁用账号；先调整仍 active 的直属下级，再由持有全局 `user:archive:all` 权限的管理员调用归档 API。归档以单一 D1 Batch 原子撤销 Session、Team/Project 成员关系、Scope 角色和双向代理授权，保留任务/审计/汇报历史；归档不可恢复，不得手工修改 `users.status`。

### 4.3 团队/项目归档与恢复

按用户确认的方案 A 执行：

- 项目归档停用项目成员并撤销 Project Scope 角色/代理。
- 团队归档级联归档项目，停用团队/项目成员并撤销相应 Scope 角色/代理。
- 恢复只恢复资源状态，不恢复旧成员、角色和代理。
- 恢复团队必须指定一名新的 active 初始经理；项目分别恢复并重新配置授权。

遇到恢复 409 时，重新检查资源版本、目标经理是否 active、是否有成员关系/旧角色冲突。不得手工重新激活历史授权行。

## 5. Worker / D1 技术故障排查

### 5.1 Worker 返回 5xx 或页面打不开

先区分是本地验收、预览环境还是生产。记录请求路径、HTTP 状态、发生时间、提交 SHA 和脱敏日志。

- 检查对应 GitHub Actions 的 Worker build、Wasm Clippy、Topcoat build、SSR/browser smoke 结果。
- 对本地环境，可按仓库 `docs/INDEX.md` 的正式 Worker 开发说明检查 `npm run build`、`npm run db:migrate:local` 和本地 Wrangler。
- 若仅单一路由失败，检查服务端异常映射、绑定名称、页面脚本和相应 D1 query。
- 不得在未授权情况下打开 workers.dev、Preview URL、自定义域名或部署旧 Worker。

### 5.2 D1 Binding 或查询失败

- 先检查 Worker 环境对应的 `DB` binding 是否存在；不要在日志中打印 Token 或完整 Secret。
- 确认目标环境与预期一致，不要把本地 D1 和远程 D1 混淆。
- 查询失败时记录迁移 ledger、query 名称、请求 ID 和错误类别；避免输出用户数据或 SQL 参数中的 PII。
- 如果本地迁移失败，可在隔离本地数据库上重建并复跑迁移测试。
- 生产库迁移失败时停止后续写操作；不要重复执行未知是否部分成功的 SQL，也不要自行重新排序 migration。

### 5.3 Migration 失败

正式迁移必须按仓库编号和 ledger 顺序执行。当前迁移目录存在两个 `0007` 前缀的独立文件，实际应用顺序以 Wrangler migration ledger 为准，不要按文件名手工猜测。

发生失败时：
1. 保留命令、错误、目标环境标识和当前 ledger。
2. 停止后续 migration/部署。
3. 在本地/隔离数据库复现并修复 migration 或查询。
4. 当前生产环境是否需要修复、回滚或恢复，必须先取得专门授权并制定操作计划。
5. 不得修改已发布 migration 内容来掩盖历史失败；需要新 migration 补偿。

### 5.4 账号或权限数据异常

禁止直接修改 users、team_members、project_members、user_roles、permission_delegations 或 audit_logs 表。它们之间存在 Scope、状态和 append-only 约束。

- 先确认 API 事务结果和审计事件。
- 对成员/授权错误，检查 resource status、membership status、role scope、permission grants、delegation window 和 actor 当前权限。
- 对审计缺失或触发器错误，停止相关管理写操作，不通过删除/重建审计行修复。

## 6. 备份与恢复事故处理

完整程序以 `ADMIN-SETTINGS-AND-BACKUP-RESTORE-SPEC.md` 为准。

- Product Worker #51924323697 已通过真实 Age + Wrangler local D1 的合成多表关系数据加密备份/独立恢复和源/恢复快照比对；后续 #51939514837 又通过源/恢复库 SQLite 完整性、外键和 15 类关系快照。Product Worker #51976032205 对 SHA `e08453a6d85520809069e2278f36c2f766252740` 已完整 success；真实 Age + Wrangler 恢复步骤的 10 项业务不变量核对通过。该证据仍仅覆盖本地隔离 D1，不代表生产 Time Travel、外部异地备份或远程恢复。这些结果不代表生产 D1 已备份或异地恢复已演练。
- 生产 SQL export、Time Travel restore、远程 migration、切换数据库绑定和部署都是高风险破坏性操作。
- 恢复前必须记录当前 bookmark、migration ledger、关键数据基线，并由操作人与复核者确认目标数据库/恢复点。
- 优先恢复到隔离新数据库验证 schema、行数、账号/组织关系、任务/事件/通知/审计，再决定后续生产动作。
- 不将明文 SQL、密文备份、Age 私钥或 signed URL 上传到公开仓库、普通 CI artifact 或 Issue。
- 未得到授权时，Runbook 只可用于本地合成数据恢复演练。

### 6.1 本地恢复脚本使用边界

- 在 `crates/task-worker` 目录运行 `bash scripts/test-backup-d1-wrangler-age.sh` 与 `bash scripts/test-restore-d1-wrangler-local.sh`，只验证合成数据、真实 Age 和 Wrangler local D1；两者不需要也不应访问远程 D1。
- 对已有密文先运行 `AGE_IDENTITY_FILE="..." bash scripts/verify-d1-backup.sh <encrypted.sql.age> <manifest.txt>`，再按 `ADMINISTRATOR-GUIDE.md` 的本地恢复示例执行 `restore-d1-local.sh`。
- `restore-d1-local.sh` 固定 `--local`、创建全新隔离 store，默认完成后清理；只有显式设置 `KEEP_LOCAL_RESTORE=yes` 才保留成功的本地 store。恢复成功不等于生产切换授权。
- `backup-d1.sh` 不是本地测试脚本：它会对指定远程 D1 执行 export。没有针对目标和维护窗口的单次授权时不得运行。

## 7. 安全事件处置

### 7.1 凭据、Cookie 或私钥疑似泄露

1. 不要再次传播疑似泄露内容；记录发现位置和时间，不复制明文到新工单。
2. 立即通知系统负责人并停止相关共享/自动化操作。
3. 由有权操作者依据凭据类型制定撤销/轮换方案；任何 Cloudflare Secret、生产数据库或 Worker Secret 变更都需明确授权。
4. 如 Session 可能泄露，按事故范围撤销相关 Session；不要删除审计证据。
5. 评估是否有未授权访问、数据导出或权限升级，按最小必要范围取证。

### 7.2 越权读取或跨 Scope 写入

按 S0 处理：停止继续访问与写入，保留请求 ID、actor、target、Scope、授权快照和审计记录。不要自行删除任务/事件/通知或隐藏页面。优先修复服务端授权和数据查询，再完成回归与受影响数据核查。

## 8. 恢复验证与关闭标准

事故不能只以页面重新打开或命令返回 0 为关闭标准。按受影响能力选择验证：

- 认证：有效/无效 Session、禁用用户 Session 撤销、CSRF/Origin 和限流。
- 组织与权限：双用户、跨团队、跨项目越权拒绝；成员/Scope/代理一致。
- 任务：列表、详情、状态、进度、事件历史和并发冲突一致。
- 通知：收件人隔离、未读数和已读状态一致。
- 统计/CSV：页面与 SQL 结果可复算，导出范围不越权。
- D1：migration ledger 连续、关键行数和关系一致。
- 备份恢复：密文校验、schema、数据抽样、关键业务关系和审计完整。
- 记录修复 commit、CI 运行、验证结果、剩余风险和复核人。

## 9. 上线前必须补齐

- [ ] 正式登录、生产 KDF、Session、首次改密、密码重置和账号创建完整链路。
- [ ] 所有管理和员工流程的真实浏览器 E2E。
- [ ] S0/S1 事故响应联系人、内部通知渠道和权限名单。
- [ ] 生产 Worker/D1 资源、20–100 人并发、CPU/D1 配额余量的真实证据。
- [ ] 生产 Time Travel、账号外密文介质和远程恢复演练。
- [ ] 回滚、部署、迁移的授权、复核和执行记录。
- [ ] 员工真实账号、内部访问方式和小范围试用。
- [ ] 本文经系统管理员实际演练后修订并转正式版本。

在上述项目完成前，本文仅作为验收草稿。


### D1 Free 额度与容量告警

- D1 Free 当前公开限额：每日 5,000,000 rows read、100,000 rows written；单库最大 500 MB、账户总存储 5 GB；Time Travel 7 天；单数据库单线程执行。Workers Free 另有每日请求数与 CPU 时间限制。具体值以 `docs/CLOUDFLARE-FREE-CAPACITY-PLAN.md` 的官方来源链接为准。
- D1 超出免费每日读取/写入额度后，查询会失败直至 UTC 午夜额度重置；不能将其视为偶发数据库故障。
- 排查时优先查看 Cloudflare Dashboard → D1 数据库 → Metrics → Row Metrics，按 rows_read / rows_written 判断是否因全表扫描或写入放大触顶。
- 统计 API 会输出 `d1_analytics` 结构化日志，字段包含 query key、duration_ms、rows_read、rows_written；使用 `wrangler tail` 或 Workers Logs 查询 `d1_analytics`，按 query key 找到高扫描/高耗时 SQL。日志不含用户 ID、Scope ID 或查询参数。
- Workers Logs Free 每日 ingestion 额度为 0.5 GB，保留 7 天；`wrangler.jsonc` 已配置 `head_sampling_rate=0.1`。排查时若需更高采样率，只在隔离环境或短时窗口调整，避免长期把采样设为 1.0。
- 达到项目预警阈值（70%/85%/95%）时按容量计划处置；不能只通过增加重试解决额度耗尽。


## 2026-12-26 当前验收校准

- Product Worker #51939514837 已完整成功（46/47 success、0 failure、1 cache-hit skipped）；本地灾备完整性、外键、关系快照、SSR/Chromium、账号/组织/Session D1 专项及 migration ledger 通过。
- 新增 Session 签发竞态 SQL 回归与统计 CSV/JSON 汇总一致性浏览器断言已提交 main，分别等待 Product Core #51947534636、Product Worker #51947711299 最终结果。
- 本地 CI 通过不等于生产可用；KDF、真实登录/凭据签发、生产 D1/Time Travel、外部异地备份、部署和员工 UAT 仍受安全与授权门禁约束。


## 2026-12-26 统计导出验收补充

Product Worker #51947711299 完整成功，个人/团队/项目 CSV summary 与 JSON summary 一致性断言通过。该项只证明本地隔离合成数据的接口输出一致，不证明真实公司数据的业务计算正确。

- Product Worker #51948408552 已通过 CSV 百分比两位小数容差复验；本地隔离环境的 CSV/JSON 一致性自动检查关闭。


## 2026-12-26 晚间本地回归状态

- Product Worker #51957023660 对 SHA `7578a07722ac0e936510fdc2e0df2d0e93337cef` 完整成功（46/47 success、0 failure、1 cargo-audit cache-hit skipped）。
- 本地 Wrangler D1 登录限流 cleanup/reservation 两类故障注入均 fail closed，快照无部分写入；PBKDF2 候选格式解析单测、`/setup` 匿名页、OriginPolicy 默认例外认证授权矩阵、SSR/Chromium 与组织生命周期 smoke 通过。
- 以上不改变生产 KDF、真实登录、远程 D1、Time Travel、外部备份、部署与员工试用尚未验收的状态。


## 2026-12-27 当前验收状态校准

- Product Worker #51978743802 完整 success；40/40 原生测试通过，Age + Wrangler D1 恢复的 10 项业务不变量、SQLite 完整性/外键、15 类关系快照、SSR/Chromium、账号/组织/Session D1 专项和 migration ledger 全部通过。Session Cookie 适配器级失败清理也通过。Product Core #51979925456、#51981103018 和 Auth Benchmark #51978746392 亦 success；个人/Team/Project 统计独立 Python 参考复算通过，匿名统计样本校验器 9 项单测通过。
- PBKDF2 Web Crypto 本地 Worker Runtime 固定向量由 Auth Benchmark #51969081825 和 #51978746392 通过；不等于真实 Workers Free CPU/内存/并发测量或生产算法审批。
- 核心文档静态校验脚本已加入 Worker CI，#51980436988 完整 success：15 份核心文档、60 个本地链接、code fence 全部通过。真实业务数据复算协议与严格匿名 CSV 校验器已加入仓库，但尚无真实匿名样本。
- Session 签发失败后的 Cookie 清理已由后续 Product Worker #52051460796 的隔离 Worker HTTP D1 Batch 故障注入关闭；该历史段落记录的是当时状态，不应视为当前缺口。生产 KDF、真实登录、远程 D1、Time Travel/异地备份、部署和员工 UAT 均未通过/未获授权。本文仍是验收草稿。


## 2026-12-27 最新组织资源生命周期验收证据

Product Worker [#51987697197](https://github.com/yitao2/tasks-manager/actions/runs/51987697197) 对 SHA `7901c13627dcdd2aaa8eb983879b5b1d8630065f` 完整 success；同轮文档检查覆盖 40 份 Markdown 文档、62 个本地链接及全部 code fence。组织资源 Chromium 旅程验证了 Team/Project 编辑与生命周期、团队经理授权边界、归档项目跨 Team Scope 隔离、Team 归档级联、Team 恢复指定新经理且不恢复子 Project，以及 Project 恢复不复活旧成员和 Scope 角色。该轮还通过 Rustfmt、Wasm build/Clippy、原生测试、依赖审计、Age/Wrangler local D1 恢复、SSR/Chromium 和 migration ledger。

本地隔离验收不能替代生产事故演练。真实登录/KDF、远程 D1、生产 Time Travel/异地备份、部署和员工 UAT 仍未通过或未获授权。任何生产恢复、密钥轮换、远程迁移和部署仍须按具体目标取得单次授权；不能因本轮 CI 通过而执行。


## 2026-12-27 当前主线状态

Product Worker [#52051460796](https://github.com/yitao2/tasks-manager/actions/runs/52051460796) 对验收 SHA `aaa8071346d74cc9306017530f5f36f2fbe45960` 完整 success；Session HTTP Cookie 清理隔离故障注入通过。本文未经过生产部署或真实员工事故演练，仍为验收草稿。