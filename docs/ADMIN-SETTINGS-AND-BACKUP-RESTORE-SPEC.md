# TeamWork 系统设置、D1 备份与恢复 Spec

> 版本：0.1.0
> 日期：2026-12-19
> 状态：只读设置页/API 与备份辅助工具已实现；Product Worker #838（Run `52264403010`，SHA `980eb73`）和最终同步 SHA Product Worker #839（Run `52266126685`）均通过本地/隔离 Age + Wrangler D1 加密备份、独立恢复、业务快照检查；两个 Worker 均 56 个实际步骤全绿、1 个 cargo-audit 安装缓存命中 skipped。该证据不代表生产 D1、Time Travel、外部异地介质、生产恢复或 RPO/RTO 已验收；上述生产项目仍待独立授权和演练。
> 对照：产品主计划 /admin/settings、BLK-031、Phase 0 安全门禁

## 1. 目标与边界

为系统管理员提供只读运行状态、系统运维说明和可审计的备份/恢复入口。第一版坚持 Free-first，不在 Worker 中保存 Cloudflare API Token，不允许浏览器直接触发远程 D1 导出、导入、Time Travel restore 或修改 Cloudflare 资源。

设置页只提供：
- 已部署版本/commit、Worker compatibility date、应用环境和非敏感功能开关（均为只读）。
- D1 绑定状态和当前 migration ledger 摘要（只返回版本名称和状态，不显示数据库凭据）。
- Cloudflare D1 Time Travel 状态说明与保留窗口提示。
- 手动逻辑备份 Runbook、恢复 Runbook 和最近一次已登记的演练记录。
- 危险操作前的维护步骤、审批/二次确认记录模板与恢复后检查清单。

不提供：
- 浏览器直接执行远程 D1 migration、SQL、导出、导入或 Time Travel restore。
- 上传任意 SQL 并在正式库执行。
- 读取/展示环境变量、API Token、Secret、Cookie、连接串、原始数据库备份下载 URL。
- 通过应用页面改写 Cloudflare 账单、部署、公网/Preview 配置、API Token 权限。
- 自动创建 R2 / Workflows 等额外付费或未授权资源。

## 2. D1 当前备份能力核查（2026-12-19）

### 2.1 Time Travel：第一层恢复能力

Cloudflare 当前 D1 文档说明：Time Travel 在 Workers Free 计划可恢复过去 7 天内的任意分钟，在 Workers Paid 计划为 30 天；无需启用、自动生成 bookmarks，恢复历史和执行恢复不额外收费。该能力只适用于 D1 production storage backend；必须先通过 `wrangler d1 info <DATABASE>` 检查 `version: production`。旧的 `version: alpha` 仍使用 legacy snapshot backup。详见官方文档：

- https://developers.cloudflare.com/d1/reference/time-travel/
- https://developers.cloudflare.com/d1/reference/backups/

Time Travel 是近周期误操作/错误迁移恢复机制，不等于跨账户/跨平台长期独立备份。Free 保留窗口只有 7 天，不能满足长期留存或账号/账户不可用情况下的全部灾备需要。

### 2.2 Portable SQL export：第二层备份能力

现有项目使用 Wrangler，因此手动逻辑导出采用：

```bash
npx wrangler d1 export <DATABASE_NAME> --remote --output ./backup.sql
```

完整 schema/data 导出与导入方法见：
https://developers.cloudflare.com/d1/best-practices/import-export-data/

D1 REST export API 可用，但需要具有 D1 Write 权限的 Cloudflare API Token；导出任务可能耗时，执行期间数据库可能无法服务查询，必须持续 polling，否则任务会取消；完成后返回有效期 1 小时的 signed URL。详见：
https://developers.cloudflare.com/api/d1/methods/export/

因此第一版不把 REST export token 放进 Worker Secret，也不通过前端点击直接启动 REST export；采用操作者在受控机器执行 Wrangler export。导出文件应在离开受控机器前完成加密，明文临时文件只存在于权限受限目录并在加密成功后删除。密文备份保存于与生产 Cloudflare 账号/数据库分离的受控存储；不得提交到 Git 仓库、GitHub Actions 日志、公开 Release 或项目普通 Issue。

### 2.3 Restore：破坏性数据库操作

Time Travel restore 会原地覆盖目标 D1 当前数据，并取消进行中的 queries/transactions；它不是无损回滚按钮。恢复前必须读取并记录当前 bookmark，以保留恢复操作本身的撤销路径；恢复必须从独立运维终端执行，不由普通浏览器请求触发。恢复文档：
https://developers.cloudflare.com/d1/reference/time-travel/

## 3. 推荐 Free-first 运维策略

| 机制 | 用途 | 保留/频率 | 成本与限制 |
|---|---|---|---|
| D1 Time Travel | 近期误删除、错误更新、迁移故障的分钟级恢复 | Free 计划最近 7 天；自动维护 | 当前计划内免费；只适用于 production storage backend |
| Wrangler 逻辑 SQL 导出 | 独立于 D1 Time Travel 的长期可移植备份 | 初期每周人工执行，关键发布/迁移前额外执行 | 使用现有 Wrangler；导出操作可能影响数据库可用性 |
| 加密离线/独立存储 | 防范 Cloudflare 账户/数据库丢失及超过 7 天恢复需求 | 建议至少 4 周滚动保留；每季度做一次恢复演练 | 仅存密文；存储介质/服务需确认免费额度，不自动创建付费资源 |

自动化备份是否采用 R2、Workflows 或 GitHub Actions 不在第一版自动启用。任何自动化路径都必须先核对 Free plan 费用/配额、密钥权限、备份加密、保留策略、删除策略和失败告警；没有确认前保持人工 Wrangler 导出，不将含员工数据的 SQL 上传到公开或普通 CI artifact。

## 4. 管理页面与 API

### 4.1 页面

`GET /admin/settings`：仅 `system_admin` 可访问。页面划分为：
1. 系统信息：应用版本/commit、环境标识、Worker 配置摘要、当前部署信息（仅非敏感字段）。
2. 数据库状态：DB binding 是否可用、migration ledger 当前已应用迁移名；不执行 migration。
3. 备份状态：当前 D1 backend 类型（production/alpha/unknown）、Time Travel 说明、最近一次运维登记的逻辑备份时间/文件摘要/恢复演练状态。
4. 运维 Runbook：生成命令、离线加密、备份保留、恢复流程与核对表。
5. 操作边界：明确列出页面不直接触发的远程操作，以及需单独授权的发布/数据操作。

页面信息状态包括 loading、success、unavailable、permission denied；错误不展示内部环境变量、D1 ID 全量或 Secret。

### 4.2 API

- `GET /api/admin/settings/status`：读取非敏感应用版本与数据库 migration ledger 摘要；只读。
- `GET /api/admin/backup/status`：读取已登记备份 manifest 的元信息；只读，不返回文件或 signed URL。
- `GET /api/admin/backup/runbook`：返回版本化运维说明或指向仓库文档的安全引用。

第一版不实现 `POST /api/admin/backup`、`POST /api/admin/restore`、任意 SQL 执行或通用上传 API。远程 D1 操作必须由独立运维 CLI 执行并遵循单次授权流程。设置页不应暴露 Cloudflare API Token。

### 4.3 备份 manifest

如需记录备份演练，可在应用 DB 外保存 manifest，或在未来经单独 migration 扩展只读记录表。最小字段：
- backup_id（随机 ID）
- created_at（UTC）
- source_environment（固定枚举）
- source_schema_version（已应用 migration 名列表摘要）
- database_bookmark（允许的 D1 bookmark；不含 token）
- encrypted_artifact_name（不含任何 signed URL）
- ciphertext_sha256、ciphertext_size_bytes
- retention_until
- initiated_by（操作者 ID；若离线 CLI 执行则通过人工登记映射）
- verification_status（created / checksum_verified / restore_tested / failed）
- last_verified_at

manifest 不存明文 SQL、不存解密私钥、不存 Cloudflare API Token、不存下载签名 URL。

## 5. 手动备份 Runbook

1. 在受控终端确认当前分支/生产环境配置，确认数据库名称/ID 与目标环境匹配；不要从 UI 猜测 DB。
2. 使用最小权限 Cloudflare API Token 登录 Wrangler；Token 仅保存在用户本地密钥管理，不写入仓库、shell history 或日志。
3. 确认数据库为 D1 `version: production`，读取当前 Time Travel bookmark 和 migration ledger。
4. 在维护窗口执行 Wrangler remote SQL export；确认导出已完整结束，记录命令返回状态、生成时间、当前 bookmark、migration ledger 和导出文件大小。
5. 在本地受控临时目录加密 SQL dump；加密失败则立即删除明文并把本次备份标为 failed。
6. 校验密文 SHA-256 与大小；确认密文可读取/可解密（不将解密内容输出到终端日志）。
7. 将密文放入 Cloudflare 账号/数据库之外的受控存储，按保留策略清理旧备份；核对最终存储对象和 manifest。
8. 删除本地明文和临时文件；确保权限、备份介质和解密密钥分别受控。

首次演练应使用合成数据/本地 D1，不接触真实员工数据。

### 5.1 仓库内手动加密导出辅助脚本

Worker 目录提供 `scripts/backup-d1.sh`，它只执行受控远程 SQL 导出和本地加密；不会执行远程 migration、导入、恢复或部署。使用前需在受控终端安装现有项目的 Wrangler CLI、`age`，并在仓库外生成/保管 Age 私钥：

```bash
umask 077
mkdir -p "$HOME/.config/age"
age-keygen -o "$HOME/.config/age/tasks-manager-backup.key"
chmod 600 "$HOME/.config/age/tasks-manager-backup.key"
```

从 keygen 输出中复制 public recipient，随后在 `crates/task-worker` 目录执行：

```bash
AGE_RECIPIENT="age1..." \
AGE_IDENTITY_FILE="$HOME/.config/age/tasks-manager-backup.key" \
BACKUP_DIR="$HOME/.local/share/tasks-manager/backups" \
bash scripts/backup-d1.sh <remote-d1-database-name>
```

脚本会验证 D1 backend 为 production、读取 Time Travel bookmark 和 migration ledger；提示导出可能阻塞查询并要求确认；导出后先使用 Age 加密，再用私钥流式解密并比较明文 SHA-256，成功后才保留密文和 manifest。明文处于 mode 700 临时目录、文件 mode 600，并由 EXIT trap 清理。输出目录与私钥都禁止位于 Git 仓库内；脚本不自动删除历史备份，密文仍需人工复制至独立受控存储。

`scripts/verify-d1-backup.sh <encrypted.sql.age> <manifest.txt>` 可在异地存储后重新核对密文 SHA-256/字节数，并使用 Age 私钥将解密流直接送入 SHA-256，不创建明文文件；manifest 字段按白名单读取，拒绝重复/缺失字段。调用方式为 `AGE_IDENTITY_FILE="..." bash scripts/verify-d1-backup.sh <密文> <manifest>`。

`scripts/test-backup-d1.sh` 使用 mock Wrangler/Age 覆盖控制流和 fail-closed 分支，已接入 `worker-product-check.yml`；测试还覆盖独立 verifier 对有效备份通过、对被篡改密文拒绝。mock 测试不证明 Age 实际密码学正确性，真实备份执行和独立核验时的 Age 解密 SHA-256 才会验证实际加密产物。


## 6. 恢复 Runbook

恢复只允许有数据库管理员权限的操作者执行，生产恢复前必须经过明确的事故确认和维护窗口。步骤：

1. 识别事故影响时间和目标恢复点；优先使用 Time Travel bookmark，若超出 Free 7 天窗口则选择独立加密 SQL 备份。
2. 记录当前 bookmark、当前 migration ledger、必要的关键行数/业务完整性查询结果，作为恢复前基线。
3. 停止/隔离应用写入并通知用户维护窗口；确保没有批处理和迁移并发。
4. 在独立终端进行两人复核（操作者 + 复核者），核对目标数据库 ID、目标 timestamp/bookmark、目标环境。
5. Time Travel restore 是原地覆盖；执行前明确确认恢复点和目标，执行后记录新 bookmark。不得在 Worker 或浏览器端执行。
6. 对 SQL backup 恢复，优先导入新的独立 D1 database 做验证；校验通过前不切换生产 Worker 绑定。切换生产绑定、创建目标 D1、应用远程 migration 或部署均需单独明确授权。
7. 恢复后执行下列核查：migration ledger 连续性、关键表行数、用户/团队/项目/角色关系、任务/事件/进度/通知/审计关系、外键与 CHECK 约束、最近事件排序、登录/Session 失效策略、抽样用户隔离。
8. 恢复核验通过后恢复写入；保留事故前备份、恢复前 bookmark、恢复后 bookmark 和审批/审计记录。

恢复是破坏性操作，不能把“命令执行成功”视为“业务恢复成功”。

### 6.1 隔离的本地 D1 恢复演练脚本

Worker 目录提供 `scripts/restore-d1-local.sh`，用于把已加密备份恢复到本地新建的 Wrangler D1 store，不连接远程 D1：

```bash
AGE_IDENTITY_FILE="$HOME/.config/age/tasks-manager-backup.key" \
RESTORE_TMPDIR="/tmp" \
KEEP_LOCAL_RESTORE=yes \
bash scripts/restore-d1-local.sh <database-name> <encrypted.sql.age> <manifest.txt>
```

- 脚本先运行 `verify-d1-backup.sh`，检查密文/manifest/明文摘要，并校验 manifest 中的 database_name 与操作者指定名称一致。
- 导入命令固定为 `wrangler d1 execute <DB> --local --persist-to <isolated-dir> --file <decrypted.sql>`，恢复后再用同一 local store 查询 `sqlite_schema)；脚本不接受用户自定义 Wrangler 参数。
- 每次演练使用 `mktemp` 建立新的权限受限 persist store，避免覆盖已存在的本地 D1 数据；不修改操作者提供的父临时目录权限。
- 默认完成后删除明文 SQL 和整份临时本地数据库。只有明确设置 `KEEP_LOCAL_RESTORE=yes` 且导入与校验全部成功时才保留本地 store；任何失败，即使要求保留，也必须清理不完整数据。
- 本地数据库可能含真实员工数据。若选择保留，只能放在受控机器，核查后应安全删除。该脚本不执行远程恢复、创建 D1、切换 Worker binding 或部署。

新增 `scripts/test-restore-d1-local.sh` 使用 mock Wrangler/Age 验证只传 `--local)、成功默认清理、成功保留不含明文 SQL、父目录权限不变、database name / plaintext hash 不匹配时不调用 Wrangler，以及导入失败时（包括 KEEP=yes）清理。Mock 仅覆盖脚本控制流，不代表真实 Wrangler 本地数据库导入已完成。

## 7. 恢复演练与验收

- 在本地 D1 从空数据库完整应用 migrations，插入合成用户/团队/任务/事件/通知/审计数据，导出 SQL 并导入到独立空 D1。
- 对比关键表 row count、主键集合、外键关系、唯一约束、CHECK 约束、migration ledger 和关键统计查询。
- 验证加密密文 checksum；验证无密钥时不能解密；验证恢复管理员密钥流程与密钥分离。
- 模拟错误迁移/误更新并在本地做 point-in-time 类恢复演练；验证恢复后业务行数与查询结果。
- 测量实际备份时间、文件大小、恢复时间、停机时长和人工步骤；据此给出 RPO/RTO，不预先承诺未经实测的数据。
- 至少季度执行一次恢复演练；每次生产迁移前做独立导出或确认 Time Travel bookmark 可用。
- 任何备份失败、checksum 错误、manifest 缺失或 restore test 失败必须显式显示 failed，不允许报告“备份完成”。

## 8. 安全与授权门禁

- Settings 与 backup metadata API 必须使用 BusinessApi Session + system_admin Scope。
- 任何更改配置/执行运维的 POST API 必须额外校验 CSRF/Origin；第一版不实现远程数据库操作 POST。
- 不返回 signed_url、API Token、Secret、原始 SQL 或敏感个人数据。
- 备份密文属于敏感数据，需独立加密密钥、最小访问权限、存储访问审计和期限删除。
- Remote D1 export/import/restore、创建新 D1、修改 Worker binding、部署和打开公网均为独立用户授权卡点。
- 不因 Time Travel 的自动性而省略独立 SQL 备份和恢复演练；也不因存在 SQL 文件而省略 point-in-time restore 可用性核验。

## 9. 当前验收边界

BLK-031 的只读 `/admin/settings` 页面、系统状态 API、外部备份登记状态 API 和版本化 Runbook API 已实现；页面不触发远程 D1 命令、不读取密钥，且在尚未登记外部介质时明确返回 `not_registered`。仓库提供本地加密 D1 export helper、独立密文核验器和隔离 restore 脚本。Product Worker Run `51927043595` 再次通过真实 Age identity 加解密、真实 Wrangler local D1 export/import 到独立 store，并对 users、组织成员、项目成员、角色、任务、协作者、进度、事件、通知、Session、审计和汇报变更事件的源/恢复 JSON 快照逐项比较；密文篡改和错误 identity 均按预期拒绝。尚未对用户 Cloudflare 账号执行 backend 查询或远程导出，外部密文介质登记、Time Travel、生产恢复演练和 RPO/RTO 仍未完成；远程 D1、部署和公网操作保持关闭。


## 2026-12-24 管理员设置页面浏览器验收扩展

- Worker 浏览器 smoke 新增管理员 Session 访问 `/admin/settings` 后读取 `GET /api/admin/settings/status`、`GET /api/admin/backup/status`、`GET /api/admin/backup/runbook` 的端到端断言。
- 测试要求页面只出现刷新按钮，以上请求全部为 GET，并确认 Runbook 展示禁止通过浏览器执行远程 D1 操作的说明；普通成员 Session 读取 settings API 必须得到 403。
- 当前代码 SHA `db2e6f3b88ecab0b3564165ce1df6a09404f8ef4` 的 Product Core #459 已通过；Product Worker #494 尚待执行，完成前不将本轮新增浏览器回归标记为通过。
- 第一版 manifest 可继续存放在应用数据库之外的受控介质；应用侧未登记时 `manifest_registered=false` 仅表示本应用没有 registry 记录。不得由此推断外部备份不存在。第一版仍不实现浏览器上传、远程备份/恢复或任意 D1 写入 API。

## 2026-12-26 本地 D1 恢复完整性核验扩展（待 CI）

- 在已有源库/恢复库多表 JSON 快照逐字节一致性断言之外，新增对两端本地 D1 分别执行 `PRAGMA integrity_check` 与 `PRAGMA foreign_key_check`；要求完整性结果严格为 `ok`，外键违规结果集为空。
- 测试代码提交：`c38125144773aa347f7838968f76919e2b06836a`；通过 `.github/ci/trigger-worker-product-check` 触发当前 main 的 Product Worker 全量验收。
- **首次复验结果：未通过，属于测试实现问题，不是数据完整性失败。** Worker #51937136284 在新增检查处失败；原因是 Wrangler D1 SQL 执行接口对 `PRAGMA` 返回空 `results`，原测试错误地期待其返回 SQLite 原生命令结果行。既有 Age 加密、恢复和关系快照执行未能走完，因此本次不能据此宣称新增检查通过，也不能将失败解释为数据库存在损坏。
- **修复：** 提交 `7dbf0a8540f9a550c4007a50eeb45c2f733814cc`，改为只读打开 Wrangler 创建的本地 D1 SQLite 文件，通过 Python 标准库 `sqlite3` 直接运行 `PRAGMA integrity_check` 与 `PRAGMA foreign_key_check`；要求源库与恢复库各自恰好定位一个包含核心业务表的 D1 文件、完整性结果为 `ok`、外键违规为空。Product Worker Run [#51939514837](https://github.com/yitao2/tasks-manager/actions/runs/51939514837) 已实际执行并通过步骤 21/46（`Test real Age and Wrangler local D1 backup/restore round-trip`）；同轮真实 Age 本地恢复、独立恢复演练也通过。新增源库/恢复库 `integrity_check` 与 `foreign_key_check` 及原有 15 类业务表快照比对均通过。**灾备本地完整性子项已关闭；整轮 Worker 其余 SSR/Chromium/D1 专项仍在执行，待完整 Run 结束后再更新最终结论。**

## 2026-12-26 真实 Age 与 Wrangler 本地 D1 关系数据恢复验收更新

Product Worker Run [#51916148729](https://github.com/yitao2/tasks-manager/actions/runs/51916148729) 的真实 Age + Wrangler 本地 D1 备份恢复步骤通过。集成脚本使用真实 `age-keygen` / `age` 生成密钥、加密、解密验证，并使用真实 Wrangler 在两个独立临时 Worker cwd/store 中执行源库导出与目标本地 D1 导入；没有执行任何 Cloudflare 远程 D1 命令。

合成关系数据集覆盖 users、teams/team_members、projects/project_members、user_roles、tasks、task_collaborators、task_updates、task_events、由真实事件触发生成的 notifications、sessions、audit_logs 和 manager_change_events。测试对源库与恢复库生成相同的 JSON 快照并逐字节比较，核对关键关系、状态、事件、通知收件人、Session token hash 和审计字段；另验证密文被篡改时校验失败、使用错误 Age identity 时解密失败。恢复后明文 SQL 清理，临时数据目录由测试清理。

这将原先“真实 Age + Wrangler 本地恢复已通过”的证据细化为**真实密码学 + 独立本地 D1 store + 多表关系快照一致性**。仍不代表生产 Cloudflare D1、外部异地存储介质、Time Travel restore、生产 RPO/RTO 或远程恢复演练已通过；BLK-031 保持开放。

## 2026-12-26 Product Worker #51931656713 复验

- Product Worker [#51931656713](https://github.com/yitao2/tasks-manager/actions/runs/51931656713) 对产品/测试 SHA `f79a5cf3b3c24b6449ed99843090a4d72e59e368` 全量成功（46/47 success、0 failure、1 skipped 为 cargo-audit 工具缓存命中）。
- 本次完整复验再次通过真实 Age + Wrangler 本地 D1 多表关系数据加密备份/独立恢复、Topcoat artifact、SSR/Chromium、fresh migrations/ledger；不改变生产 D1、外部异地介质、Time Travel、生产恢复与 RPO/RTO 的未验收状态。


## 2026-12-26 Product Worker #51939514837 完整灾备验收结论

- Product Worker [#51939514837](https://github.com/yitao2/tasks-manager/actions/runs/51939514837) 对 SHA `ae993087e768f0e31cd2c5ea524bca83cca69c34` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。此前本节中“整轮仍在执行”的记录已由本节最终结果覆盖。
- 完整日志确认：真实 Age 加密/解密、Wrangler 本地 D1 导出与独立 store 恢复通过；源库与恢复库 SQLite `integrity_check` 均为 `ok`、`foreign_key_check` 均为空，15 类业务表快照一致；独立恢复演练、Worker artifact、SSR/Chromium、账号/组织/Session D1 专项和 28 项 migrations/ledger 通过。
- 该证据只关闭本地恢复完整性与本地恢复可重复性子项。生产 D1 Time Travel、外部异地存储介质、生产恢复演练、真实 RPO/RTO、远程 D1 查询和部署仍未执行，需单独授权；不得据此声称生产灾备已验收。


## 2026-12-27 本地恢复业务不变量自动核对（已通过）

- 在真实 Age + Wrangler local D1 往返测试中，除源库/恢复库 SQLite 完整性、外键检查和 15 类业务表 JSON 快照一致性外，新增只读 SQLite 业务不变量核对。
- 新增核对项：任务与项目所属团队一致；任务负责人、进展作者和事件操作者均为有效团队成员；通知引用的任务事件存在且属于同一任务；Session auth_version 与用户当前 auth_version 一致；最新汇报变更事件与 users.manager_id 一致；任务当前进度与最新 task_update、最新 task.progress_updated 事件一致；Team/Project Scope 角色必须有对应 active membership。
- 每个不变量在备份源库与独立恢复库分别执行；任何非零不一致均使测试失败。该检查直接只读打开 Wrangler 生成的 SQLite 文件，不通过 D1 SQL API 的 PRAGMA 空结果推断状态，也不访问远程资源。
- 代码提交 `c8a7f3f` / `ba962ad`，Worker 触发提交 `e08453a`；Product Worker #51976032205 对 SHA `e08453a6d85520809069e2278f36c2f766252740` 的 `Test real Age and Wrangler local D1 backup/restore round-trip` 步骤已成功，10 项业务不变量分别在源库和恢复库全部为 0 违规。该 Run 的后续 Worker artifact、SSR/Chromium、组织生命周期、账号/Session D1 专项和 migrations/ledger 仍在执行，整轮结束前不宣称完整 Worker 验收通过。


## 2026-12-27 本地备份/恢复回归复验（Product Worker #52134545226）

- Product Worker [#52134545226](https://github.com/yitao2/tasks-manager/actions/runs/52134545226) 对产品代码 SHA `ab692c1131aa38d990eb7018755a459465b8bff4` 完整 success。
- 本轮重新通过真实 Age 加密/解密、真实 Wrangler local D1 export/import 到隔离 store、源/恢复库多表 JSON 快照比较，以及本地恢复完整性/外键检查相关回归。
- 该证据只证明合成数据的 local D1 备份恢复链路；不证明生产 D1 backend 类型、Time Travel bookmark/restore、外部异地密文介质、生产 RPO/RTO 或真实员工数据恢复已验收。远程 D1 与生产恢复继续保持未授权状态。
