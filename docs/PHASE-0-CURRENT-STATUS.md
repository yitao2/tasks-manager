# Phase 0：Cloudflare 远程状态快照（历史记录）

> **历史快照说明（2026-12-24）**：本文主体记录的是 2026-12-18 的 Cloudflare 账户/Worker 配置与远程环境只读核查结果，不代表当前产品功能完成度、当前 CI 状态或当前生产部署状态。当前产品唯一主线为 `docs/PRODUCT-DEVELOPMENT-PLAN.md`；近期执行与最新 CI 以 `docs/EXECUTION-PLAN.md` 为准，未关闭的产品决策/技术门禁以 `docs/EXECUTION-BLOCKERS.md` 为准。PR #1 已于 2026-12-24 合并，`main` 是唯一日常开发主线。未重新核验的 2026-12-18 Cloudflare Dashboard 状态不得推断为今天仍然有效。

> 核查日期：2026-12-18（持续更新）  
> 状态：Worker 私有部署成功；身份认证方案已切换为应用内账号；远程功能验收未完成。

## 0.1 产品级开发计划

- 2026-12-18 新增 `docs/PRODUCT-DEVELOPMENT-PLAN.md`，统一定义 V1 产品范围、认证/组织/任务/项目/统计/通知 WBS、UI 页面、逻辑 API、D1 迁移顺序、M0–M6 阶段、依赖、测试门禁、发布/备份恢复和 V1 完成定义。
- `docs/EXECUTION-PLAN.md` 继续作为近期执行队列；本文件继续记录 Phase 0 Cloudflare 远程状态。产品主计划已加入 `docs/INDEX.md` 与 README 导航。
- 当前 POC 不能标记为完整产品功能完成；各模块需按产品主计划完成真实 API/UI、端到端测试和交付门禁。

## 1. 已确认状态

| 项目 | 当前状态 | 证据/说明 |
|---|---|---|
| Cloudflare Worker | Production Ready | `teamwork-topcoat-poc-phase0`；2026-12-18 02:05:13 UTC 只读复核版本 `05cbe0a7`，对应 commit `5f11c8ff1f41c97277b4a9f2847088063176167b`，承载 100% 流量 |
| Git 来源 | 已连接 | `yitao2/tasks-manager`，production branch：`main` |
| 构建目录 | 已配置 | `poc/topcoat-worker` |
| Build command | 已配置 | `bash scripts/cloudflare-build.sh` |
| Deploy command | 已配置 | `npm run deploy:phase0` |
| 自动构建/部署触发 | 已按需触发 | 2026-12-18 Dashboard 已确认 Build Watch Include=`DEPLOY-TRIGGER.md`、Exclude 为空、Disable builds=ON；未触发构建或部署 |
| D1 Binding | 已配置 | `DB` → `teamwork-phase0-poc` |
| workers.dev | 关闭 | 当前没有公网生产 URL |
| Preview URLs | 关闭 | 不生成预览公网 URL |
| Custom Domain / Route | 未配置 | 符合当前 POC 范围 |
| Worker-level Access | 不再作为第一版依赖 | 决定采用 TeamWork 应用内认证；不创建 Zero Trust 组织 |
| Zero Trust Free 激活 | 不再推进 | 应用内认证方案不依赖 Zero Trust；不提交付款资料或超额扣费授权 |
| Workers Logs / Traces | 已启用 | 2026-12-18 Cloudflare Dashboard 只读检查显示 Logs、Traces 均 Enabled；尚未采集 KDF CPU/内存验收数据 |

部署记录：Cloudflare Dashboard 于 2026-12-18 02:05:13 UTC 显示最新生产版本 `05cbe0a7` Ready，来源 commit `5f11c8ff1f41c97277b4a9f2847088063176167b`，构建耗时 5m24s，100% 流量，检查时错误率 0%。当前 `wrangler.jsonc` 的 `env.phase0.workers_dev=false`、`preview_urls=false`；Dashboard 展示的标准 workers.dev hostname 不等于已验证可公网访问，本轮没有尝试公开访问。Worker 无自定义域名/Route。

## 1.1 2026-12-18 Cloudflare Dashboard 只读复核补充

- 最新生产版本：`05cbe0a7`，commit：`5f11c8ff1f41c97277b4a9f2847088063176167b`；状态 Ready，2026-12-18 02:05:13 UTC，构建耗时 5m24s，流量 100%，检查时错误率 0%。
- Build 配置：Root `poc/topcoat-worker`；Build `bash scripts/cloudflare-build.sh`；Deploy `npm run deploy:phase0`；生产分支 `main`；Build Watch Include `DEPLOY-TRIGGER.md`。
- D1：Binding `DB` → `teamwork-phase0-poc`，UUID 与仓库 `wrangler.jsonc` 一致。
- Dashboard 显示 Workers Logs、Traces 已启用；本轮没有更改它们。
- 仓库 `wrangler.jsonc` 明确关闭 `workers_dev` 和 `preview_urls`；Dashboard 展示的标准 hostname 不作为公网可达证据。本轮未请求该 URL。
- Cloudflare Access 未配置，符合 DEC-0018 的应用内认证决策；正式认证和授权完成前仍禁止开放公网入口。
- 先前状态文档记录 Disable builds=ON；本次只读检查没有重新确认该开关，也没有触发部署。由于 Dashboard 当前部署记录包含上述较新版本，必须把“开关当前值”和“最近一次部署的触发时间”分开记录，不能据此推断普通 push 仍会触发部署。

## 2. 安全边界

- 当前 Worker 没有公网入口，保持私有状态是预期结果。
- 不得在真实账号认证、权限、CSRF 和限流完成前开启 `workers.dev` 或 Preview URLs。
- 第一版不设置 `TEAMWORK_ACCESS_PROTECTION_CONFIRMED=YES`，不配置 Cloudflare Access。公网开放前必须完成应用内认证安全验收。
- 原先确认的 `960441337@qq.com` 仅用于此前 Access 方案讨论，不再作为 Worker 唯一允许邮箱；应用账号由系统管理员创建并管理。
- 不得代替用户提供付款方式、账单地址，或勾选超额用量扣费授权。
- D1 只使用合成测试数据，不导入真实员工或生产数据。
- `DB_RESTORE` 是本地导出恢复测试绑定，远程环境无需配置。

## 3. Zero Trust 方案调整

此前检查发现 Zero Trust Free 激活流程要求：

1. 选择 PayPal、信用卡或银行账户等付款方式；
2. 填写账单地址；
3. 同意服务条款；
4. 勾选授权 Cloudflare 对超出免费额度的使用量按月扣费，直到取消。

本轮未提交付款信息，也未勾选扣费授权。用户决定不采用 Cloudflare Access，改为 TeamWork 应用内认证，因此不再继续 Zero Trust 激活。

## 4. 构建与观测

- Workers Builds 当前配置了 `SKIP_DEPENDENCY_INSTALL=1` 和 `TEAMWORK_REMOTE_DEPLOY_APPROVED=YES`。
- 当前尚未配置 `TEAMWORK_ACCESS_PROTECTION_CONFIRMED`，与 Access 尚未启用的状态一致。
- 2026-12-18 已在 Cloudflare Dashboard 复核并修改：目标 Worker=`teamwork-topcoat-poc-phase0`，仓库=`yitao2/tasks-manager`；Build Watch Include=`DEPLOY-TRIGGER.md`，Exclude 为空，Disable builds=ON（保持原值）。**Cloudflare Builds 当前整体禁用；即使修改标记文件也不会启动 Cloudflare Build。** 同时 `.github/workflows/teamwork-poc.yml` 已移除 push 触发器，仅保留 `workflow_dispatch`：手动运行默认只构建/测试，只有显式勾选 `confirm_deploy=true` 才进入远程 D1 迁移与 Worker 部署 job。修改后未触发 build/deploy，未开启 workers.dev/Preview URL。
- Dashboard 只读复核显示 Workers Logs 和 Traces 已启用；本轮未修改相关设置。后续须核对 Free 计划的可用性、保留期限和费用，再决定是否保留。

## 5. 后续执行顺序

统一执行基线见 `docs/EXECUTION-PLAN.md`；阻塞与决策台账见 `docs/EXECUTION-BLOCKERS.md`。执行时允许隔离卡点并推进独立任务，但不得绕过安全/授权门禁。

身份与账号管理补充决策：
- 不开放自助注册。
- 系统管理员可创建全公司账号。
- 团队负责人可在自己负责的团队内创建直属普通成员账号；新账号默认将创建者设为直属上级。
- 下级只有在被正式授予团队负责人身份和账号创建权限后，才能创建自己的直属下级。
- 项目负责人仅能管理已有用户的项目成员关系，不能仅凭项目角色创建公司登录账号。
- 汇报关系 `users.manager_id`、团队成员关系 `team_members`、项目成员关系和 RBAC 权限分开建模。
- 详细规则见 `docs/ACCOUNT-MANAGEMENT-DESIGN.md`。


1. 完成应用内账号认证设计：密码派生算法、管理员初始化、密码重置、登录限流。
2. 将模拟用户 ID Session 路由从公网构建中移除或严格隔离为仅本地测试。
3. 实现登录/登出、用户禁用、会话撤销和权限中间件。
4. 完成 CSRF、Origin 校验、登录限流、审计日志和安全错误响应测试。
5. 完成应用认证安全验收后，再开放受控的 `workers.dev`；Preview URLs 继续关闭。
6. 执行远程 SSR、POST、D1 CRUD、真实登录、双用户隔离、并发 Token 轮换测试。
7. 获取平台 CPU、请求和 D1 使用量证据，核查 Free 计划额度。
8. 更新 Phase 0 验收矩阵；全部门槛通过后才宣布 Phase 0 完成。

## 6. 并行开发进展（2026-12-17）

| 工作线 | 当前交付 | 验证状态 |
|---|---|---|
| 认证与 Session 规范 | `docs/AUTHENTICATION-TEST-SPEC.md` | 已建立，待冻结 |
| 账号管理独立测试 | `docs/ACCOUNT-MANAGEMENT-TEST-SPEC.md` | 已建立，待冻结 |
| 账号领域代码 | `poc/account-domain` | 纯 Rust 账号创建授权、团队范围角色/权限、直属下级强制绑定、汇报环检测和 Session 生命周期校验；2026-12-18 补强团队负责人必须绑定有效团队、且必须同时是目标团队有效成员/具备负责人角色/持有同 scope 创建权限；新增 unit + integration 回归测试。Run `50211029422`（#28，commit `a71065a`）：fmt、单测、Clippy 全部通过。账号 D1 Schema 仍受 RBAC 方案 BLK-011 影响，未生成远程迁移 |
| 账号/RBAC D1 Schema | `docs/ACCOUNT-D1-SCHEMA-DRAFT.md` | 已形成 A/B 方案，待冻结；不阻塞其他工作 |
| 进度统计 Spec | `docs/PROGRESS-ANALYTICS-SPEC.md`、`docs/PROGRESS-ANALYTICS-TEST-SPEC.md` | 指标公式、事件口径和独立测试矩阵已建立 |
| 站内通知 Spec | `docs/NOTIFICATION-SPEC.md`、`docs/NOTIFICATION-TEST-SPEC.md` | 收件人规则、通知事务和独立测试矩阵已建立，待冻结 | 
| KDF 远程验证手册 | `docs/AUTH-KDF-WORKERS-RUNBOOK.md` | 已准备远程测试矩阵；实际远程执行仍需单次授权 |
| 账号与上下级 | `docs/ACCOUNT-MANAGEMENT-DESIGN.md`；总体设计已同步团队负责人创建规则 | 设计已提交 |
| 任务/项目领域 | `docs/TASK-PROJECT-DOMAIN-SPEC.md` | 初版待评审，存在 BLK-008 产品规则 | 
| 任务 D1 Schema | `docs/TASK-PROJECT-D1-SCHEMA.md` 与隔离 SQL migration | Run `50203953266`：SQLite migration、查询 scope、EXPLAIN 索引计划、状态版本守卫和事件事务回滚测试全部通过；未应用远程 D1 |
| 任务应用服务层 | `poc/task-application`：async TaskPolicy/TaskRepository/TaskProgressRepository 端口；状态变更与进展提交服务；进展提交校验非空内容、Todo/Done 进度不变量、授权失败关闭和版本冲突；进展记录与 TaskEvent 草稿生成 | Run `50209581731`：fmt、单测、Clippy 全部通过；覆盖进展内容清洗、进度不变量及原子提交数据；Worker 适配器 Run `50209482231` Wasm 编译/Clippy 通过 |
| Cloudflare D1 任务仓储 | `poc/topcoat-worker/src/task_repository.rs`：异步读取任务/完成历史，D1 Batch 状态与事件原子写入，changes() 防并发旧版本事件误写 | Run `50205339052`：D1 任务行状态/进度/日期领域不变量校验后，Worker Wasm cargo check、Clippy 全部通过；SQLite 事务语义 Run `50203953266` 已通过 |
| 任务领域纯 Rust crate | `poc/task-domain`：状态机、日期、事件、通知、阻塞时长、项目进度/工时覆盖率、按时完成计算；新增项目进度/事件趋势查询、团队/项目任务游标分页、个人工作台负责人/协作者列表及状态统计、团队成员工作量、通知列表/未读/已读 SQL | Run `50205181872`：fmt、Rust 单测、Clippy、SQLite migration/query tests 全部通过；覆盖通知收件人隔离、稳定游标分页、标记已读幂等和未读数量；EXPLAIN 验证通知列表/未读统计及项目/事件/团队/个人/成员统计查询使用预期索引 |
| 密码 KDF benchmark | `poc/auth-benchmark`：Argon2id、scrypt、PBKDF2 Web Crypto 路由 | 2026-12-18 将 `sharp/undici/ws` 更新至安全补丁版本，并在 CI 增加 cargo-audit 与 npm audit。Run #32 `50211341682` 的 Rust 锁定依赖、native tests、Wasm Clippy、worker-build 均通过；`npm ci` 在中间提交失败，原因是锁文件先于 package.json overrides 更新，非依赖不可解。当前 main 已核对 package.json overrides 与 package-lock 版本一致；最终 CI Run #35 `50211842278` 等待执行。尚无真实 Workers CPU/内存结论 |

## 6.1 正式产品代码进展（2026-12-18）

已从 POC 阶段进入正式产品工作区开发。当前根 Cargo Workspace 包含四个正式 crate：

| 正式 crate | 当前交付 | 未完成边界 |
|---|---|---|
| `teamwork-task-domain` | 正式任务领域模型、状态/进度/日期校验、事件类型 | 仍需补齐全部任务业务规则与查询模型 |
| `teamwork-task-application` | 任务创建用例、授权端口、仓储端口；覆盖自主创建和主管分配 | 尚未接入正式登录身份、RBAC、HTTP API/UI |
| `teamwork-identity-domain` | 用户生命周期、Session 有效性、账号创建范围授权、直属上级环检测 | RBAC A/B 数据模型仍待决策 |
| `teamwork-identity-application` | Session 认证编排、SessionRepository 端口、直属成员账号创建用例；定义初始凭据签发与账号原子持久化端口 | 登录、密码 KDF、Session 签发/轮换/登出和 D1 账号仓储尚未完成 |

任务创建实现：
- 主管分配与员工自主创建使用同一个正式应用用例；创建者、来源、负责人和验收策略由服务端授权结果推导。
- D1 Adapter 在同一 Batch 中写入任务、task.created 事件和 audit_logs；主管分配额外写入 task_assigned 站内通知。任一写入失败则整批回滚。
- SQLite 集成测试覆盖任务编号生成、事件/审计关系、通知收件人、员工自主创建不产生分配通知，以及初始事件或审计写入失败时整体回滚。
- 任务创建服务测试覆盖授权失败关闭、无负责人拒绝、标题/日期校验和两种创建模式。

身份与账号基础实现：
- 新增 users/sessions/audit_logs D1 基础迁移，token_hash 使用 32 字节 BLOB，Session 与用户 auth_version 在同一 JOIN 查询快照中读取；审计动作/目标类型、外键和 JSON 元数据由 D1 约束。
- 新增 Session 生命周期与账号创建授权领域规则；团队负责人只能在有效管理且本人仍为成员的团队内创建直属普通成员。
- Session 单会话/批量撤销均在同一 D1 Batch 中追加审计记录；审计失败时撤销操作整体回滚。
- Worker D1 Session 查询适配器已接入正式身份应用端口；当前仅完成 Wasm 编译和 Clippy 验证，尚未接入正式登录/任务 API。
- Session TokenHash 不派生 Debug，避免误进入调试日志。

CI 证据：
- Product Core Run `50218413542`（commit `54eb56708a8b13e4cdebb0eb67ca19fc561b3433`）：格式、正式 domain/application 测试、Clippy、任务 D1 事务与审计回滚测试、身份/Session/audit_logs D1 schema 测试全部通过。
- Worker Run `50218413550`（同一 commit）：正式 Worker Wasm 构建和 Clippy 通过。
- 根目录和 Worker Cargo.lock 已纳入版本控制并启用锁定检查。
- 新增正式独立运行时 crate `crates/task-worker`（独立 Cargo workspace），包含正式 Topcoat Worker 入口、健康探针，以及 D1 TaskRepository/SessionRepository 适配器；不再依赖 POC Worker 的演示路由。
- 正式 Worker 当前仅提供 `/health`，没有登录/任务业务 API；不含模拟 Session 测试路由。D1 适配器已在 Wasm 目标编译并通过 Clippy，但尚未接入正式 D1 migration 链或远程数据库。
- 正式身份应用层新增账号创建服务：服务端加载授权上下文，调用账号领域策略，之后才签发一次性初始凭据，并调用账号+团队成员+RBAC+审计原子仓储端口。真实 KDF 和 D1 账号仓储尚未实现，不能创建真实账号。
- Product Core Run `50217564828`（commit `5e6e6f58377471ee9f060b113367537a99411bac`）：格式、全部正式 domain/application 测试、Clippy、任务 D1 事务测试、身份 D1 Schema 测试通过。
- Product Worker Run `50217564771`（同一 commit）：正式 Worker Wasm 构建和 Clippy 通过。

**边界声明：** Worker CI 通过只代表正式 crate 与 Worker 适配代码在目标 Wasm 上可构建；不代表真实登录、RBAC、任务 API/UI、远程 D1 migration 或内部用户试用已经完成。Worker 仍保持无公网入口；本轮未部署、未执行远程 D1 migration。

当前任务领域 crate 只实现纯状态机和进度不变量，不含 D1、身份授权或 HTTP API；不能视为任务管理功能已经完成。

## 7. 当前阻塞项

详细卡点、影响范围和备选方案以 `docs/EXECUTION-BLOCKERS.md` 为准。

当前不再有 Zero Trust 财务授权或 RBAC A/B 决策待办。主要技术/发布门禁包括：应用内密码哈希算法在 Cloudflare Workers CPU 限额下的安全性与可行性（BLK-001/BLK-013）；模拟用户 ID 路由不能暴露到公网（BLK-004/BLK-005）；任务 D1 运行时迁移需接入已冻结的账号/组织基础表（BLK-014）；任务 reopen scope 与团队负责人规则按 BLK-008 决策台账继续处理。


## 7. 2026-12-18 RBAC 方案 A 已冻结

- 用户已明确选择方案 A（统一 RBAC 表作为唯一授权事实来源），见 DEC-0020；BLK-011 已关闭。
- 新增正式本地迁移 `crates/task-worker/migrations/0002_organization_rbac.sql`，创建 teams、team_members、projects、project_members、roles、permissions、role_permissions、user_roles。
- users 不存 global_role；team_members/project_members 不存 role；授权统一由 user_roles 的 global/team/project scope 表达。
- Migration 通过 SQLite 触发器验证角色 Scope、有效团队/项目和成员关系；角色权限映射的 Scope 必须一致。系统管理员角色不会被 migration 自动授予。
- 新增组织/RBAC SQLite 集成测试，并纳入 Product Core CI。
- 仅完成本地/CI schema 验证，未对 Cloudflare 远程 D1 执行 migration，也未部署或开放公网。
- 新增正式 `AuthorizationSnapshot`、默认拒绝的资源范围权限判定与 `AuthorizationService`；新增 Worker `D1AuthorizationRepository`，从 user_roles/roles/role_permissions/permissions 读取授权，并在 team/project scope 下强制关联有效成员关系。
- Product Core 与 Worker CI 正在验证该批实现；后续继续账号创建 D1 原子仓储、角色授予/撤销用例和任务 migration runner。


## 8. 2026-12-18 Wrangler 与完整本地 D1 初始化

- D1 migration 已统一到 `crates/task-worker/migrations/`，按 0001 identity、0002 organization/RBAC、0003 task domain 顺序执行。
- `crates/task-worker/wrangler.jsonc` 提供 DB 绑定、migration 目录和 Topcoat Cloudflare build 配置；`package.json` 提供本地 dev/build/migrate/list 命令。
- Worker CI 已增加 npm tooling、Topcoat Worker artifact build、空本地 D1 全量 migration apply 与 migration ledger 验证。
- 本地迁移和 CI 验证不触及 Cloudflare 远程 D1；`workers_dev=false`、`preview_urls=false`，未部署和未开放公网。


## 9. 2026-12-18 持续执行校准

- 本轮复核 main 文档后，确认 BLK-008 的多层级汇报、限时代理管理、team/project scope reopen 规则均已由用户决策；BLK-015 的通知收件人映射也已选择方案 A，第一版严格限定为 D1 站内通知。
- 已将 `docs/NOTIFICATION-SPEC.md` 状态更新为“产品规则已冻结”，明确直接相关人通知、不自动通知整条汇报链、事件/通知同批次原子提交、去重和当前用户隔离。提交：`fdcadf1756f71cd677cf6426ab71887fd677a2aa`。
- 已将 `docs/EXECUTION-BLOCKERS.md` 中 BLK-015 从“等待用户决策”改为“产品规则已冻结、代码实施未完成”，列出正式 Worker 后续核验和实现顺序。提交：`732765ed1bb7c17a0fa1996ff450f8a9c9dd46e9`。
- 本轮只完成产品规则与执行台账校准；没有把文档冻结描述为通知 API/UI 已完成。下一工作包应直接审计正式 `crates/task-worker` 的任务事件写入路径，补齐冻结映射对应的通知 Batch 写入及 SQLite 回滚/去重测试。
- CI：本轮提交后的 GitHub Actions 状态尚未取得可验证结果；不得沿用旧 Run ID 宣称通过。后续应按实际 commit SHA 检查 Actions。
- 安全边界：未读取或输出 Secret；未远程部署、未执行远程 D1 migration，未开启 workers.dev/Preview URLs，未改变账单或权限配置。

## 2026-12-19 最新认证与交付门禁复核

- 当前正式 Worker 已有 Session 查询/验证、当前 Session 撤销 D1 适配器和账号创建应用服务/原子仓储，但尚无 Session 创建、生产密码验证、登录限流、登录/登出/改密/账号管理 Worker HTTP 路由与登录 UI；详见 `docs/AUTHENTICATION-WORKER-API-SPEC.md`。
- Workers Free 生产 KDF 的 CPU/内存/并发验证仍未关闭（BLK-001/013）。在取得 Cloudflare 官方 CPU 指标并通过安全验收前，不启用真实密码登录或账号创建。
- `feature/task-lifecycle-api` PR #1 当前仍为 Draft；当前 head 的 GitHub Actions run 尚未取得。静态 JS、DOM sink 和部分 shell/SQLite 审查不能替代完整 Worker/Wrangler CI、真实认证 E2E。
- 组织成员独立加入/移除 API 仍未实现（BLK-028），但已冻结成员移除的角色/代理永久撤销与重新加入不复活规格；参见 `docs/ORGANIZATION-MEMBERSHIP-MANAGEMENT-SPEC.md`。
- 本轮没有远程 KDF、远程 D1 migration、Cloudflare 部署或公网开放。

## 2026-12-19 D1 备份实施进展

- 新增手动加密 D1 导出脚本 `crates/task-worker/scripts/backup-d1.sh`，及使用 mock Wrangler/Age 的离线回归 `test-backup-d1.sh`；回归已接入 `worker-product-check.yml`。
- 已在本地运行 shell 语法检查与 mock 回归，结果通过。Mock 只验证脚本控制流；真实 Age 运行、真实 D1 backend/bookmark 查询、远程导出和独立库恢复均未执行。
- BLK-031 当前为部分实施：管理员设置 UI/API、manifest 状态读取、密文独立保存、独立 D1 导入/恢复演练仍待完成。
- 当前 HEAD 的 GitHub Actions 结果仍须按最新 SHA 核验；不得把 Workflow 中新增测试步骤当作 CI 通过证据。
- 未执行远程 D1、Cloudflare 部署、公网开放或额外付费资源创建。
### 备份密文独立核验补充

- `verify-d1-backup.sh` 已加入仓库，可验证备份密文 hash/size，并用 Age identity 流式解密复核明文 SHA-256；不写出明文文件。
- `test-backup-d1.sh` 已扩展有效备份通过、密文篡改拒绝等断言；本地 mock regression 已通过，CI 当前 SHA 仍待核对。
- 不代表已真实备份用户 Cloudflare 数据库，亦不代表独立介质或恢复演练完成。
- 另增加 manifest 最终落位失败的模拟用例：即使密文已先移动，也会删除孤立密文并清理临时目录；mock 回归再次通过。
### 2026-12-19 最新复核

- 备份脚本已修复私钥路径校验顺序，并使用 `BASHPID` 作为输出文件唯一后缀；测试覆盖仓库内密钥拒绝、在创建备份目录前失败、文件名格式和独立 verifier 拒绝。
- 本地镜像环境的脚本语法检查与 mock 回归通过；真实 Age / 远程 D1 export / 独立存储 / restore 演练仍未运行。
- 旧 Worker run `50279778417` 的 smoke 失败根因为 Topcoat Router 发现树模块路径不在 `app` root 下。当前路由模块声明已迁入 `app.rs` 子树，但当前 head 无新的 Actions run；BLK-022/023 保持开放。
### 备份核验路径隔离补充

- 独立核验工具会拒绝 Git 仓库中的密文、manifest 与私钥，并拒绝把私钥和密文放在同一目录。
- mock 回归已增加同目录私钥与仓库内备份产物用例；本地镜像 shell 语法与控制流测试通过。
- 当前 head 的 Worker CI、真实 Age、真实 D1 export/import/restore 和恢复演练仍未验收。

### 2026-12-19 我的任务筛选复核

- `mine_only` 与 `priority` 当前已在 Worker DTO、参数验证、SQL 与 SQLite 测试用例中实现；BLK-024/025 已更正为实现完成、等待当前 SHA Worker CI。
- 截止日期筛选仍缺少：现有 `due_date` 控件是创建表单字段，不是任务列表筛选；新增 BLK-032，待 Rust 工具链可用后实现服务端闭区间筛选。

### 2026-12-19 任务策略与组织审计复核

- BLK-026 的项目任务负责人变更策略当前已统一 team/project membership 检查；BLK-027 的上级变更原因当前已由服务端强制非空并限制 500 UTF-8 字节。相应 Rust 单元测试均已存在。
- 两项状态已校准为实现完成、等待当前 SHA CI；远程数据、部署和公网保持关闭。

### 2026-12-19 截止日期筛选规格

- 已冻结 `due_date_from` / `due_date_to` 的闭区间契约、NULL 日期语义、真实公历校验、参数化 SQL 位置和 UI 分页行为，详见 `TASK-LIST-DUE-DATE-FILTER-SPEC.md` 与 Web UI Spec 6.15。
- BLK-032 是当前未实现功能项；需要 Rust 工具链恢复后实施，期间继续推进其他可独立事项。

### 2026-12-19 备份 manifest 和密钥路径复核

- manifest verifier 已收紧为严格 12 个白名单字段；未知/重复/缺失/非规范值均拒绝。
- 测试覆盖备份输出目录中的私钥在 Wrangler 调用前被拒绝，以及未知 manifest 字段拒绝；本地镜像 mock 全套回归通过。

### 2026-12-19 本地 D1 恢复失败清理修复

- `restore-d1-local.sh` 仅在完整导入和恢复后 schema 查询成功时保留本地 store；`KEEP_LOCAL_RESTORE=yes` 不再保留失败/部分恢复数据。
- EXIT trap 提前注册，目录权限或 persist 目录创建失败也会清理；不修改调用者的临时父目录权限。
- 已补保留模式下导入失败的测试并接入 Worker Product CI。当前 SHA 的 Actions 仍需核对；未执行真实远程 D1 操作。

## 2026-12-19 主分支同步与远程分支治理

- main 的最新 HEAD cd580d3a2ff892bcdca8a1590156bfbda3e18c9f 领先功能分支的 3 个提交仅涉及 EXECUTION-BLOCKERS.md、EXECUTION-PLAN.md、PHASE-0-CURRENT-STATUS.md。
- 已将 main 作为第二父提交同步到 feature/task-lifecycle-api，保留当前功能分支更完整的代码与台账；不覆盖 main 历史。
- 远程仓库盘点为 18 个分支：main、唯一长期产品分支 feature/task-lifecycle-api、已关闭 PR 的临时 validation 分支、临时 CI 分支和已被主产品分支包含的旧 organization-delegation 分支。
- 临时分支仅在确认其 PR 已关闭且无独有产品提交后清理；main 与 feature/task-lifecycle-api 保留。
- PR #1 暂未合入 main：当前 head 尚无 GitHub Actions 检查结果，且此前 PR head 处于 dirty 状态。先同步 main，再以当前 SHA 完成全部验收。

## 2026-12-19 最新持续执行状态

- 当前产品分支：`feature/task-lifecycle-api`；最新 head：`fa810ba30cc3dc0e876eaa738894b9b35b3066e5`。当前 main：`4ebb110905c09e7a47bb3a0aecd3a7b42eb0d9b9`，已作为第二父提交同步，分支相对 main behind 0。
- POC Session smoke Run #115（`50459419690`）失败于过期 Session 404 请求的 curl exit 22；该 job 的 Rustfmt、Wasm、Clippy、依赖审计、本地 D1 migration 均已通过。已在 `1c55f718` 将该 curl 调用改为首参数 `--disable`，隔离默认 curl 配置。修复后的 Run #116（`50460856956`）正在执行，待 Session smoke、浏览器 smoke 和 D1 export/restore 完整通过后关闭 BLK-021。
- 正式 Product Core Run #307（`50459205062`）和 Product Worker Run #283（`50459205013`）已通过，均对应正式业务代码 SHA `b7925d33883f78b857f8105fff88da3b7dd5fd1a`。之后 `cfc9d144` 和 `1c55f718` 分别为文档/POC workflow 变更，没有修改正式产品 Rust 业务代码。
- PR #1 仍 Open + Draft，GitHub 暂报 `mergeable=false`；未合并 main。正式产品仍未完成生产 KDF、真实登录/登出/改密与账号管理写 API、真实 Session 浏览器 E2E、安全/负载验收和备份灾备演练。
- 本轮没有运行远程 KDF、远程 D1 migration、Cloudflare 部署、开放 workers.dev/Preview 或创建付费资源。

## 2026-12-19 Phase 0 最新 CI 状态：Session 与备份集成回归

- Product Core Run #310（`50461846556`，SHA `95abbfe38812006c94e4abc69ace89ba74580cd8`）已通过。
- Product Worker Run #284（`50461383456`）失败根因是本地迁移命令传入 Wrangler 4.142 不支持的 `--force`；已移除参数，Run #287（`50461846621`）排队中。Run #284 在失败前 Rustfmt、Wasm、Clippy、backup/restore mock tests 和 Worker artifact build 均通过。
- 正式 Worker smoke 已新增管理员/普通成员/过期 Session 的本地 D1 fixture 与身份/RBAC/敏感字段断言；测试自身尚待 Run #287 通过。
- Age 真实密码学集成测试在 Worker Run #286（`50461627858`）的独立步骤已通过：实际 Age 加密/解密和 SHA-256 核验，错误密钥与密文篡改拒绝；Wrangler 只对合成 SQL/本地 D1 导入适配进行 mock。整个 Run #286 未结束，且不是当前最新 Worker smoke 文件的完整验收。
- POC Run #116（`50460856956`）失败于 curl 处理预期 404 的退出码；已改为 Node Fetch 获取状态和响应正文，Run #117（`50461853349`）正在执行 browser smoke 与 D1 export/restore 后续步骤。
- 此状态不构成 Workers Free 生产 KDF 的 CPU/内存/并发证据，也不涉及远程 D1、Cloudflare 部署、远程恢复或公网开放。

## 2026-12-19 Phase 0 本地 Session 与全量 Worker CI 验收

- Product Core Run #311（`50462200946`，SHA `ce21e57f4e082f72d3a49c6003ccc6b6be9133d3`）：success。
- Product Worker Run #288（`50462200937`，同 SHA）：success。Rustfmt、Wasm、Clippy、真实 Age 加密/解密校验、Topcoat artifact、本地 Wrangler D1 restore/read-back、Session/RBAC smoke、全部 migrations 和 ledger 均通过。
- 新的本地 Session E2E 包含管理员/成员/过期 Session fixture，已通过：管理员有效 Session 与用户目录正常、普通成员不能读全局目录、过期 Session 返回 401、响应不泄漏密码/Token 信息。仍未覆盖生产登录、密码验证、Session signer 或账号管理写 API。
- POC Run #117（`50461853349`）失败定位为轮换后旧 Token 和登出后旧 Token 的 smoke 请求仍使用 curl `--fail`；当前已改为统一 Node Fetch helper。POC Run #118（`50462545996`）正在执行，尚未关闭 BLK-021。
- Worker Run #289（`50462222641`）正在执行新加入的真实 Age + Wrangler 本地 D1 导出/恢复/数据一致性联测；#288 中 Age 和 Wrangler 分开测试已通过，但联测仍待 #289。
- 本轮均为本地合成数据。Workers Free 真实 KDF 资源、远程 D1、真实生产数据备份与异地恢复、部署与公网入口仍未授权/未完成。


## 2026-12-22 产品分支本地/CI 验收最新状态（与远程 Phase 0 资源分开记录）

本节更新的是 `feature/task-lifecycle-api` 产品分支 CI；不是 Cloudflare 远程 Phase 0 Worker 部署状态。

- Git 分支：`feature/task-lifecycle-api`，当前校准 HEAD `4a618bc71bfcbee24c00a41154b42df28d092d5c`；PR #1 Open + Draft，尚未合并。
- Product Core Run `50783188081`（SHA `f430c54f76df0014dcc8ec198829fae787194f62`）成功。
- Product Worker Run `50787088635`（SHA `2700b180f4d23b3126b1bd1b6352a19437f5aa68`）完整成功，22/22 步骤通过：格式、Wasm、Clippy、真实 Age 加密校验、真实 Age + Wrangler `--local` D1 备份恢复、Topcoat SSR/API、Chromium Session/组织/代理/通知/统计导出浏览器回归、全量 13 项 migration 与 ledger。
- 浏览器回归覆盖成员加入/移除/重新加入、层级角色授予/撤销、代理权限撤销即时失效、通知收件人隔离及已读、统计和审计 CSV 下载、任务 reopen/通知、登出/Cookie/Session 撤销。100 个合成用户并发 Session 本地 smoke 成功；不是远程 Workers 容量验收。
- 当前分支在已验收 SHA 后只有 CI 工作流触发和文档状态更改；没有新增产品 Rust、SQL migration 或浏览器 smoke 业务逻辑，因此上述证据仍覆盖当前产品代码。
- 远程 Cloudflare 状态：本次没有登录 Dashboard、运行 Wrangler Remote Dev、查询生产 D1 bookmark、导出/恢复远程数据、部署 Worker、打开 workers.dev/Preview/Custom Domain，也没有改变账单或 Secrets。
- 远程 Phase 0 Worker 的最后可引用 Dashboard 状态仍是历史记录中 2026-12-18 的只读快照；本次未重新核验其当前版本、流量或配置，不能把历史快照称为 2026-12-22 实时状态。

### 仍需处理的交付门禁

- Workers Free 真实 KDF CPU/内存/并发：尚未实测；只保留合成 benchmark workflow，执行需要按工作流输入单独授权。
- 真实登录、Session 签发、改密、密码重置和账号创建 HTTP API/UI：仍未形成正式认证闭环。
- 公司业务时区与时间趋势/逾期指标口径：仍待决策，不使用东京操作者时区推断公司口径。
- 生产 D1 Time Travel、账号外加密备份介质、远程恢复、20–100 人真实运行容量及部署回滚：均未完成。
- PR #1 仍 Draft，未合并/未部署；安全与发布门禁通过前保持远程入口关闭。
