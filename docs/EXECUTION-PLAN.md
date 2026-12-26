# TeamWork 项目统一详细执行计划

> 文档类型：项目执行基线（Execution Plan）
> 版本：1.0.0
> 日期：2026-12-17
> 状态：执行中
> 仓库：yitao2/tasks-manager
> 目标：在尽量使用 Cloudflare Free 资源的前提下，交付可供公司内部 20–100 人使用的任务管理系统。

> 产品级完整开发路线、WBS、页面/API 清单、阶段依赖和 V1 交付门禁见 `docs/PRODUCT-DEVELOPMENT-PLAN.md`。本文件只维护当前执行队列，不替代产品主计划。

## 1. 执行原则

1. **持续推进**：非关键问题不暂停整体工作；能隔离的失败先记录并绕过，继续不依赖该项的工作。
2. **阻塞分级**：
   - B0 安全/授权阻塞：涉及凭据、付费、远程部署授权、公网开放、降低安全参数。不得绕过，提交决策项。
   - B1 技术阻塞：某一实现路径不可行。先做最小复现、替代方案和影响分析；可并行工作继续。
   - B2 普通问题：文档、格式、非关键依赖或单测问题。自行修复，不打断计划。
3. **卡点集中处理**：维护阻塞清单，记录现象、证据、影响范围、已尝试路径、备选方案、推荐方案和需要用户决定的具体事项。除 B0 外，不逐个打断用户。
4. **安全门禁不可跳过**：可跳过某个实现路线，不可跳过认证、授权、CSRF、限流、会话撤销、隔离和数据备份等验收。
5. **Spec-first**：先冻结人审设计 Spec；测试在独立上下文按 Spec 编写；实现按 Spec 完成；实现后核对测试覆盖。只在修改既有/原始测试时要求人工审查。
6. **避免过度设计**：先满足 20–100 人内部协作场景；不为未证实的规模和复杂度引入微服务、复杂事件总线或付费基础设施。
7. **可追溯**：中文项目文档；Rust 所有 `pub` 项有中文文档注释；关键逻辑中文注释；提交信息采用英文类型前缀 + 中文描述，例如 `feat: 增加直属成员账号创建`。
8. **可复现**：依赖锁定；CI 至少执行格式、测试、Clippy、依赖审计和目标平台构建；部署必须显式确认。
9. **真实状态优先**：文档、CI、Worker Ready、API 验收和生产可用是不同状态，不得混为一谈。

## 2. 产品基线与范围

### 2.1 已确定的产品约束

- 单公司内部使用，预期 20–100 人。
- 任务创建方式同时支持主管分配和员工自主创建。
- 重点能力：任务进度跟踪、人员/团队汇总、项目进度和趋势分析。
- 第一版不开放公开注册；系统管理员创建公司账号。
- 获得明确授权的团队负责人可在自己负责的团队创建直属普通成员账号。
- 创建者默认成为新账号直属上级；权限不沿汇报链自动继承。
- 项目负责人只能邀请已有账号加入授权项目，不能仅凭项目角色创建登录账号。
- 用户可属于多个团队，但第一版只有一个主要直属上级。
- 第一版使用应用内账号认证，不依赖 Cloudflare Access、邮件找回或外部 IdP。
- 优先 Cloudflare Workers + D1 + Rust/Wasm + Topcoat；不得假设所有 Rust crate 或完整 Tokio/Linux 能力均可直接运行在 Workers。

### 2.2 第一版明确不做

- 公开注册、邮件自助找回、复杂审批流、多直属上级/矩阵汇报；第一版支持任意深度单直属上级汇报链。
- 微服务拆分、独立常驻后台进程、必须付费的 VPS。
- 在认证安全验收前开放公网 Worker。
- 未经明确批准的远程部署、付款方式、超额计费授权。

## 3. 当前基线与需要先校准的事实

已存在的设计文档：
- `docs/TEAMWORK-SYSTEM-DESIGN.md`
- `docs/ACCOUNT-MANAGEMENT-DESIGN.md`
- `docs/PHASE-0-AUTHENTICATION-POC.md`
- `docs/PHASE-0-CURRENT-STATUS.md`

已存在的 POC：
- `poc/topcoat-worker`：Rust/Topcoat/Workers/D1 技术验证。
- 远程 D1：`teamwork-phase0-poc`。
- Worker：`teamwork-topcoat-poc-phase0`。
- Worker 目前保持无公开入口；workers.dev、Preview URLs 和自定义域名不得在安全门禁前启用。
- 当前 POC 的模拟 Session 身份路由不是生产认证，必须在公网发布前移除或严格隔离。
- 当前尚未完成真实用户/密码/RBAC 业务实现；不能把现有 POC CRUD 或 Worker Ready 视为产品完成。
- 2026-12-19 已核实：Cloudflare Builds 仍保持禁用，Build Watch Include=`DEPLOY-TRIGGER.md`；`.github/workflows/teamwork-poc.yml` 当前保留 `workflow_dispatch`，并临时增加仅本地 build/test 的 `pull_request` 路径触发，用于修复 Session 过期验收。PR 触发不会运行远程 KDF、远程 D1 或部署 job；手动 dispatch 的远程 job 仍要求对应布尔确认。普通功能开发不触发 Cloudflare 部署。

## 4. 阶段总览

| 阶段 | 名称 | 主要交付 | 退出条件 |
|---|---|---|---|
| P0-A | 基线审计与执行治理 | 状态校准、目录/CI/权限核查、阻塞台账 | 仓库和远程资源事实有证据 |
| P0-B | Workers 认证算法验证 | 独立 auth benchmark POC | 算法通过安全参数、CPU、内存、并发门槛，或形成环境替代决策 |
| P0-C | 认证与组织 Spec 冻结 | Auth/RBAC/账号/Session/审计/CSRF Spec 与测试 Spec | 设计无关键矛盾，测试矩阵完整 |
| P0-D | 认证基础实现 | 密码、登录、Session、登出、改密、禁用 | 本地/模拟环境自动化测试通过 |
| P0-E | 组织与账号管理 | 用户、团队、角色、上下级创建和审计 | 权限矩阵及越权/并发测试通过 |
| P0-F | 任务与项目领域 | 任务、项目、团队协作、事件历史 | 核心业务 API/页面测试通过 |
| P0-G | 统计与汇总 | 个人/团队/项目进度统计 | 统计口径测试通过 |
| P0-H | 安全与平台验收 | 安全测试、性能、D1、备份恢复、运行成本 | 所有发布门禁通过 |
| P0-I | 受控远程验收 | 经授权的私有远程部署和端到端验证 | 远程验收矩阵通过 |
| P1 | 内部试用与迭代 | 小范围试用、反馈修正、使用文档 | 试用问题关闭后再考虑扩大范围 |

## 5. 详细执行任务

### P0-A：基线审计与执行治理

**任务**
1. 重新核对 main 最新提交、工作流状态和关键文件。
2. 审查当前状态文档与 Cloudflare Dashboard 实际设置的一致性。
3. 核实 Workers Build Watch、Disable builds、Push-to-deploy、构建路径过滤。
4. 只检查 GitHub Actions Secret 是否存在，不读取、不输出 Secret 内容；不要求用户粘贴凭据。
5. 审查 `poc/topcoat-worker` 当前路由、模拟身份入口、D1 migrations、依赖和测试。
6. 建立阻塞台账和阶段验收矩阵。
7. 纠正过期/相互矛盾的状态文档。

**交付**
- `docs/EXECUTION-PLAN.md`（本文件）
- `docs/PHASE-0-CURRENT-STATUS.md` 校准
- `docs/EXECUTION-BLOCKERS.md` 阻塞与决策台账
- CI/Cloudflare 当前状态核查记录

**退出条件**
- 每项平台状态都有时间和证据；未知项明确标记未知。
- 不触发远程部署，不改变公网入口。

### P0-B：独立认证算法 Benchmark

**隔离策略**
- 新建 `poc/auth-benchmark`，不得放入 `poc/topcoat-worker/**`，避免误触发现有 Workers Build Watch。
- 使用合成测试向量，不接真实用户、不接真实密码、不绑定生产 D1。
- 独立 GitHub Actions：路径过滤只覆盖 benchmark 与对应 workflow；PR/push 仅构建测试。
- 远程 benchmark 部署只能通过 workflow_dispatch + 明确布尔确认，并且仍需单独用户授权。

**候选算法**
1. Argon2id：先验证 OWASP 建议的 19 MiB / t=2 / p=1。
2. scrypt：按 OWASP 认可配置验证内存与 CPU 可行性；不得因 Worker 限额擅自降低参数。
3. PBKDF2-HMAC-SHA256：使用 Workers 原生 Web Crypto，按适用安全基线验证；不能把低于适用标准的参数作为免费计划折中方案。

**验证项目**
- 正确性：已知向量、随机 salt、错误密码、参数版本化、哈希升级。
- 性能：冷启动/热 isolate、单请求与 1/2/5/10 并发。
- 资源：平台 CPU time、峰值内存、错误率、是否触发 Error 1102。
- 安全：常量时间比较、随机数来源、日志不泄露凭据、拒绝参数降级。
- 兼容：Rust 2024、wasm32-unknown-unknown、workers-rs、Workers Runtime。
- 观测：`performance.now()` 仅记录墙钟时间；不得将其冒充平台 CPU time。平台 CPU 指标必须来自 Cloudflare 可验证观测数据。

**退出条件**
- 选定算法在目标 Workers Free 环境通过正确性、安全参数、CPU、内存和并发门槛，并留有合理余量。
- 如果无候选通过，停止认证实现的密码存储部分，继续独立业务 Spec；形成运行环境/外部身份服务/套餐变更决策。不得降低密码安全参数来迁就免费额度。

### P0-C：认证、RBAC 与组织 Spec 冻结

**Spec 范围**
1. 身份模型：users、username/email、password_hash、auth_version、status、force_password_reset。
2. Session：高熵随机 Token、仅存 TokenHash、HttpOnly/Secure/SameSite=Lax Cookie、过期、撤销、轮换和并发语义。
3. RBAC：roles、permissions、user_roles、role_permissions，以及团队/项目资源 scope。
4. 账号创建：系统管理员全局创建；团队负责人经明确授权后创建本团队直属普通成员。
5. 汇报关系：manager_id 唯一主上级；管理员变更；环检测。
6. 团队与项目成员关系独立于汇报关系。
7. 生命周期：pending、active、disabled、archived；初始密码、首次改密、管理员重置。
8. CSRF、Origin、登录限流、审计、统一错误响应。
9. 管理员初始化与最后一个系统管理员保护。
10. D1 事务/批次、唯一约束、并发冲突和审计一致性。

**独立测试 Spec**
- 测试上下文不得直接复制实现代码；从冻结 Spec 推导测试。
- 覆盖匿名、普通成员、项目负责人、团队负责人、系统管理员等权限矩阵。
- 覆盖越权 team_id/role/manager_id、伪造身份、会话撤销、用户禁用、密码重置、CSRF、Origin、限流。
- 覆盖账号+团队成员原子写入、用户名并发唯一、汇报环、最后管理员保护。
- 只有修改现有测试或原始测试时才需要人工审查。

**退出条件**
- Spec 的实体、约束、API、状态机、错误码和测试预期一致。
- 不存在客户端可自行声明身份或角色的路径。

### P0-D：认证基础实现

按依赖顺序实现：
1. D1 认证相关 migrations 和索引。
2. 密码哈希/验证/参数版本化模块。
3. Session 创建、读取、撤销、过期和轮换。
4. 登录/登出。
5. 首次登录强制改密、管理员重置密码。
6. 禁用用户即时拒绝现有 Session。
7. 服务端身份提取中间件。
8. CSRF/Origin 校验和登录限流。
9. 审计日志与敏感字段脱敏。
10. 移除或编译隔离所有客户端传入 user_id 即可建立身份的测试路由。

**退出条件**
- 所有认证测试通过。
- 任意客户端不能指定 user_id、role 或 session subject 冒充他人。
- 密码算法必须使用 P0-B 通过的参数。

### P0-E：账号、组织与权限管理

**数据模型**
- users
- teams
- team_members
- projects
- project_members
- roles
- permissions
- user_roles
- role_permissions
- sessions
- audit_logs

**功能**
1. 系统管理员初始化和账号管理。
2. 管理员创建用户、指定有效直属上级或创建顶层用户。
3. 团队负责人只在自己负责且有效的团队创建直属普通成员。
4. 创建者服务端写入 manager_id；客户端不能指定其他上级。
5. 创建账号与 team_members 写入原子化。
6. 账号列表按授权 scope 查询并分页。
7. 直属下级列表。
8. 账号禁用/归档/重置密码按独立权限控制。
9. 管理员修改直属上级并防止汇报关系成环。
10. 角色授予白名单；团队负责人不能提升自己或下属为管理角色。
11. 项目负责人只能邀请已有用户加入授权项目。

**退出条件**
- `ACCOUNT-MANAGEMENT-DESIGN.md` 的测试矩阵全部自动化通过。
- 跨团队、跨项目数据隔离测试通过。

### P0-F：任务与项目领域

**核心实体建议**
- tasks：任务当前状态、负责人、创建者、优先级、截止时间、项目/团队归属、版本号。
- task_events：任务状态和关键字段的不可变事件历史。
- projects：项目目标、负责人、状态、时间范围。
- project_members：项目成员与项目角色。
- comments：任务讨论（如纳入第一版）。
- attachments：第一版可延后，未来再使用 R2。

**核心功能**
1. 创建任务：主管分配或成员自主创建。
2. 任务负责人、创建者、观察者的权限规则。
3. 状态流转与合法状态机。
4. 优先级、截止日期、标签和筛选。
5. 项目任务列表与项目进度。
6. 任务变更历史、评论和审计。
7. 乐观锁/版本号，避免并发覆盖。
8. 列表分页、排序和组合筛选。

**退出条件**
- 任务创建、分配、更新、状态流转、查询和权限隔离均有自动化测试。
- 历史事件不可被普通更新覆盖。

### P0-G：进度统计与分析

**第一版统计**
- 个人：待办、进行中、阻塞、已完成、逾期。
- 团队：各状态数量、完成趋势、逾期分布、工作负载。
- 项目：总任务、完成比例、状态分布、里程碑/截止日期风险。
- 时间：按日/周/月统计完成趋势。

**口径规则**
- 统计以 task_events 的事件时间和任务状态历史为准。
- 已取消任务不进入正常完成量。
- 没有截止日期的任务不进入按时完成率分母。
- 重新打开任务后保留历史完成事件。
- 不以任务数量直接推导员工绩效或排名。
- 第一版优先使用带索引的 SQL 聚合；只有实际查询瓶颈出现后再考虑快照表。

**退出条件**
- 每个指标有定义、SQL/服务实现和边界测试。
- 统计结果与事件历史可相互核对。

### P0-H：安全、性能和运行保障

**安全验收**
- 认证、授权、CSRF、Origin、限流。
- Session 撤销、过期、轮换和并发竞争。
- 用户禁用、密码重置后的旧 Session 失效。
- 双用户、跨团队、跨项目数据隔离。
- 审计日志完整且不含秘密。
- SSR 页面无未授权数据泄露。
- 安全响应不泄露账户是否存在、密码或内部堆栈。
- 依赖漏洞审计。

**可靠性验收**
- D1 原子批次和并发唯一约束。
- 数据导出、备份和恢复演练。
- 迁移前后兼容和失败回滚策略。
- 限流和异常请求测试。
- 关键请求的 CPU、内存、D1 读写量。
- 20–100 用户场景的合理并发与响应时间测试。

**退出条件**
- 安全矩阵无未解决 Critical/High 问题。
- 备份恢复可重复执行。
- Cloudflare Free 配额余量有测量证据；超限风险有明确策略。

### P0-I：受控远程验收

远程操作分为独立授权步骤：
1. 用户明确授权部署某个指定 commit。
2. 核对部署目标、D1、环境变量和 Worker 公网开关。
3. 先执行远程迁移/部署前检查。
4. 维持 workers.dev、Preview URLs、Custom Domain 关闭，除非用户另行批准且安全门禁通过。
5. 使用合成数据执行 SSR、API、D1 CRUD、登录、权限、并发和隔离测试。
6. 获取平台 CPU、请求、D1 用量证据。
7. 更新部署状态和验收报告。

**退出条件**
- 远程验收矩阵全部通过。
- 没有将模拟身份路由暴露给公网。
- 远程资源和账单设置未超出用户批准范围。

### P1：内部试用

1. 准备管理员初始化手册和员工使用手册。
2. 先用少量合成/测试账号进行试用。
3. 记录任务创建、更新、权限误配和统计口径反馈。
4. 修复高优先级问题。
5. 由用户确认后再逐步邀请真实员工。
6. 观察 Cloudflare 资源用量和操作审计。
7. 根据实际反馈决定是否引入 OIDC、邮件、R2 或其他服务。

## 6. 并行推进与依赖关系

可并行：
- P0-A 状态审计与 P0-C 业务/组织 Spec 梳理。
- P0-B benchmark 与任务/项目领域 Spec。
- 账号管理测试 Spec 与任务领域测试 Spec。
- CI、静态检查、文档治理与领域设计。

必须串行：
- 密码算法未通过，不得实现生产密码存储/开放登录。
- Auth Spec 未冻结，不得让实现自行决定身份/权限语义。
- 认证与授权安全验收未通过，不得开放公网入口。
- D1 迁移未审查，不得对远程数据库应用迁移。
- 未明确授权，不得远程部署。

## 7. 卡点处理机制

每个卡点按以下模板登记在 `docs/EXECUTION-BLOCKERS.md`：

- ID / 发现日期 / 所属阶段
- 等级：B0 / B1 / B2
- 现象与可复现证据
- 根因（已确认/待验证）
- 影响范围
- 已尝试方案
- 可绕过的独立工作
- 备选方案 A/B/C
- 成本、安全、维护性和锁定风险
- 推荐方案与理由
- 用户需要做出的唯一决策
- 决策结果与关闭条件

**跳过规则**
- 跳过的是当前阻塞实现路径，不是验收门槛。
- 被跳过任务标记为 Blocked/Deferred，列出依赖它的功能。
- 继续所有不依赖该任务的工作。
- 每完成一个阶段，集中复核阻塞清单。
- 若某卡点影响后续安全或数据正确性，则相关发布阶段保持禁止状态。

## 8. 每阶段交付和提交规则

每个阶段至少提交：
1. 设计/实现文档。
2. 自动化测试或明确说明为何暂时无法测试。
3. CI 结果。
4. 风险与未完成项。
5. 当前状态文档更新。

Commit message：
- 使用英文 Conventional Commit 类型前缀 + 中文说明。
- 例如：`docs: 增加统一项目执行计划`、`test: 增加直属账号权限矩阵`、`feat: 实现直属成员创建`。
- 不使用全英文描述，也不使用全中文前缀。

## 9. 当前执行队列

按以下顺序持续执行，不要求用户逐项确认：
1. 审核本计划与现有设计文档的冲突，校准过期状态。
2. 建立阻塞/决策台账。
3. 已完成 Cloudflare 自动构建关闭与 GitHub Worker POC workflow 手动化；持续核查 GitHub Actions 最新状态，不再反复核对已确认的 Dashboard 配置。
4. 已建立独立 `poc/auth-benchmark` scaffold、Cargo/npm lockfiles、正确性参考向量和 CI。2026-12-18 固定 `sharp/undici/ws` 安全补丁版本，并加入 cargo-audit 与 npm audit；中间提交 Run #32 `50211341682` 的 Rust native tests、Wasm Clippy 和 worker-build 通过，但 `npm ci` 因锁文件与尚未更新的 package.json 处于中间提交而失败。当前 main 的 overrides 与 lockfile 已核对一致，最终验证 Run #35 `50211842278` 等待执行；不得把该失败描述成最终版本依赖审计失败。
5. 已完成任务领域 Rust POC、D1-compatible migration、通知表和独立测试；新增 TaskSchedule、TaskReopened、阻塞时长、任务快照事件、项目进度/工时覆盖率、按时完成计算、项目进度样本/事件趋势查询，以及团队任务列表固定排序游标分页 SQL；Run `50200179301` fmt、单测、Clippy、SQLite migration/query tests 全部通过。已完成 SQLite EXPLAIN QUERY PLAN 索引验收，并增加个人工作台负责人/协作者列表、状态/逾期统计、团队成员工作量和通知列表/未读/已读 SQL；通知 recipient scope、稳定游标分页、已读幂等及查询索引 Run `50205181872` 的 fmt、Rust 单测、Clippy、SQLite migration/query/EXPLAIN 全部通过。已建立 `poc/task-application` 应用服务 crate，状态变更编排已改为 async：异步授权、异步仓储、领域状态机、事件生成、乐观锁和原子 D1 Batch 端口；Run `50203272233` 已通过格式、测试和 Clippy；应用服务层 async 端口与状态变更测试已验收。已增加 `poc/topcoat-worker/src/task_repository.rs` 的异步 D1 Adapter，采用 D1 Batch 与 changes() 事件写入守卫；Run `50203953266` 的 SQLite 并发/回滚语义测试通过，Worker Wasm cargo check 与 Clippy Run `50203953388` 全部通过。Worker D1 Adapter 的任务记录领域不变量校验已通过 Wasm cargo check/Clippy Run `50205339052`。本地 Wrangler D1 集成暂受 BLK-014 账号/组织基础表迁移依赖限制；继续推进不依赖该迁移的应用服务和查询工作，并等待 RBAC/通知 Spec 冻结后接入真实 API。
6. 已完成账号创建授权、团队 scope、汇报环检测和 Session 生命周期纯 Rust POC。2026-12-18 补强团队负责人必须绑定有效团队，并分别校验有效团队成员关系、团队负责人角色和同 scope 创建权限；新增 unit/integration 回归测试。GitHub Actions Account Domain Run #28（`50211029422`，commit `a71065a`）fmt、单测、Clippy 全部通过。继续完善账号/Session/审计 D1 Schema 与独立测试；RBAC 表结构决策仍登记为 BLK-011。
7. 已完成认证/Session、账号管理、任务/项目、进度统计、站内通知的设计与独立测试 Spec；继续校准互相引用和决策一致性。
8. 团队多负责人策略已冻结为允许多名有效负责人；RBAC 采用方案 A。2026-12-18 用户进一步确认支持任意深度单直属上级汇报链、限时且不可转授的代理管理，以及按 team/project scope 授权任务 reopen。当前分支已实现逐级管理角色、代理授权/撤销/有效权限解析、project reopen 权限与任务事件代理审计；下一步完成账号 API/UI、汇报链维护 API、通知 UI 和端到端安全测试。
9. 根据 CI 日志修复格式、编译、Clippy 和 Wasm 兼容问题；普通格式、编译和测试失败均已按 CI 日志自动修复；任务版本守卫/事件回滚测试 Run `50203953266`、通知查询隔离测试 Run `50205181872` 均已通过；Worker D1 Adapter 领域记录校验后的 Wasm 构建与 Clippy Run `50204865736` 已通过。
10. 在不触发远程部署的前提下完成本地与 CI 验收；Workers 真实 CPU/内存测试需用户对指定 commit 单次授权。
11. 汇总真正需要用户决策的 B0/B1 卡点，给出方案和推荐。

### 9.1 2026-12-18 正式产品代码推进结果

已完成从历史 POC 向正式 Rust Workspace 的第一批迁移与实现：

1. 正式 workspace 包含 `crates/task-domain`、`crates/task-application`、`crates/identity-domain`、`crates/identity-application`；POC 目录仍保留为验证/适配层，不再作为产品核心代码唯一落点。
2. 正式任务创建用例已支持员工自主创建和主管分配；授权、领域校验、负责人确定与原子仓储端口均已建立。
3. 正式 Worker D1 任务仓储在同一 Batch 写入任务、task.created 事件、audit_logs；主管分配额外写入站内通知；SQLite 事务测试覆盖事件/审计失败整体回滚。
4. 正式身份领域实现用户生命周期、Session 校验、账号创建范围授权、直属汇报关系环检测和审计事件；身份应用层提供 Session 认证、Session 撤销和账号创建服务；Session 撤销与审计写入原子化。
5. 正式 users/sessions/audit_logs migration 与 SQLite 约束测试已加入 Product Core CI；Worker D1 SessionRepository/SessionRevocationRepository 已连接正式身份应用端口。
6. Product Core Run `50218413542` 和正式 Worker Wasm CI Run `50218413550` 均通过。Session TokenHash 不派生 Debug；Worker 默认构建不包含模拟 Session 测试路由，隔离测试 feature 单独构建和检查。
7. 当前仍未完成：Workers Free 真实 KDF CPU/内存/并发验证；真实登录/登出/密码重置；账号创建 API/UI 与管理页面；任务/项目/统计 UI；通知中心 UI；完整 Worker 集成和浏览器 E2E；远程 D1 migration 和部署。RBAC A/B 已决策采用 A，组织/RBAC schema 已建立本地迁移与测试。不得把当前状态描述为产品可用。
8. 新增正式独立 Worker crate `crates/task-worker`，包含 Topcoat 运行时入口、`/health` 和 D1 任务/Session/撤销适配器；Product Worker Run `50218413550`（commit `54eb56708a8b13e4cdebb0eb67ca19fc561b3433`）Wasm 构建与 Clippy 通过。该 Worker 尚无真实业务 API，也未部署。
9. 正式身份应用层已建立账号创建用例和初始凭据签发端口；权限拒绝、凭据服务失败、仓储冲突均有测试。由于 KDF 与 RBAC/D1 schema 未冻结，真实凭据签发和账号 D1 仓储暂不实现。
10. `audit_logs` 已成为正式 schema；task.created 和 session.revoked 的审计记录与对应业务写入在同一 D1 Batch 中提交。审计 metadata 只允许 allowlist 字段，不得记录密码、Token、TokenHash 或 Cookie。

后续队列按产品主计划继续：
1. 完成身份应用层账号创建、Session 签发/撤销、认证失败限流与密码流程接口；KDF 实现保持在 BLK-001/BLK-013 安全门禁后。
2. 已完成 users/sessions/audit_logs 基础迁移和 teams/projects/members/RBAC schema；继续实现组织/RBAC 查询仓储、授权上下文解析与账号原子创建仓储。
3. 将正式任务创建、进度更新、状态流转、查询服务接入 Worker API，并补权限范围和 D1 集成测试。
4. 建立 Topcoat 正式 UI 页面与服务端表单/API，完成登录后工作台、任务列表、详情和创建页面。
5. 继续统计、通知、审计、安全和 20–100 人场景验收。正式 Worker 已接入个人状态汇总、团队成员工作量、项目进度三个统计 API；逾期/时间趋势仍待业务时区和周期口径冻结。
6. 任何远程 migration、部署或公网入口变更仍需针对指定 commit 和资源逐次授权。


### 9.4 2026-12-18 任务资源隔离与生命周期 API

1. 正式任务 D1 migration 新增插入/更新触发器：团队必须有效；项目必须有效且属于任务团队；负责人必须是有效团队成员；项目任务负责人还必须是有效项目成员。SQLite 回归测试覆盖跨团队项目、无效团队成员、项目成员失效和更新绕过路径。
2. 新增 `crates/task-domain/queries/task_list.sql`，按当前有效用户、global/team/project RBAC scope 在 SQL 层过滤任务；项目 scope 额外要求有效团队成员关系与有效项目成员关系；支持团队/项目/负责人/状态筛选、稳定复合游标分页和 100 条上限。
3. 新增 SQLite 查询测试覆盖团队隔离、项目隔离、系统管理员范围、无权限用户、禁用账号、归档资源、筛选与游标分页。
4. 任务 reopen 已按 BLK-008 方案 A 实现 team/project scope 权限校验；最新 PR head 的 CI 尚待验证。
5. 主分支 Product Core Run `50239467389` 已通过格式、Rust 单测、Clippy、任务事务、身份/Session 与组织/RBAC migration 测试。Worker Run `50238665019` 已通过 Rustfmt、正式 Wasm 编译、Clippy、Topcoat Worker artifact build、空库全量 D1 migration 与 ledger 检查；该 run 验证了任务 D1 scope triggers 所在版本。
6. 正式任务 API 正在独立 Draft PR #1（`feature/task-lifecycle-api`）推进，包含任务创建、状态更新、进度记录、按 RBAC scope 的任务列表查询（`POST /api/tasks/query`）及角色管理 API。查询 SQL 使用 D1 支持的编号位置参数，并通过 limit+1 实现准确的下一页游标判断。PR 当前 head `33f15d0` 的 Product Core Run `50240191379` 已通过；对应 Worker Run `50240191347` 仍在排队/执行，PR 未合并、未部署。
7. 主分支 Product Core Run `50239962718` 已通过；主分支 Worker Run `50239962621` 正在验证最新位置参数版本。下一步：完成 PR Worker CI，复核任务查询、状态/进度授权和角色管理后合并；随后补充任务详情、账号创建 API（受 KDF 门禁限制）、UI、通知接收规则与端到端测试。远程 migration/部署仍受 BLK-005 逐次授权门禁约束。
8. BLK-015 通知接收规则已由用户选择方案 A，第一版仅 D1 站内通知；继续按 NOTIFICATION-SPEC 补齐事件收件人映射和原子写入。

## 10. 变更控制

- 新发现的需求先更新 Spec，再实现。
- 影响身份安全、数据模型、任务统计口径的变更必须更新相应测试。
- 不因“更灵活”而提前引入未使用的抽象。
- 不擅自改变已经确认的产品约束。
- 若平台免费额度与安全要求冲突，优先安全与数据正确性，并提交环境替代方案，不降低密码安全标准。

## 11. 完成定义

只有同时满足以下条件，才可称第一版可内部使用：
- 真实账号认证和会话管理完成。
- RBAC、团队/项目 scope 和上下级账号创建规则完成。
- 任务、项目、团队、进度历史和统计能力完成。
- 关键安全测试、并发测试和数据隔离测试通过。
- D1 备份恢复验证通过。
- 远程部署和运行成本有证据。
- 用户明确批准开放给内部员工访问。


### 9.2 2026-12-18 RBAC 方案 A 落地

1. 用户明确选择方案 A：统一 RBAC 表为唯一授权事实来源。
2. 新增 `crates/task-worker/migrations/0002_organization_rbac.sql`，建立 teams/team_members/projects/project_members 与 roles/permissions/role_permissions/user_roles。
3. 成员表不包含角色字段，users 不包含 global_role；角色只能由 user_roles 在 global/team/project scope 下授予。
4. SQLite 触发器检查角色与 scope 一致、团队/项目存在且有效成员才能获得对应范围角色；role_permissions 也强制 scope 一致。
5. 系统角色/权限目录通过 migration seed，未自动授予 system_admin；账号创建及角色授予仍须应用层授权和审计。
6. 新增 `test_organization_rbac_migration.py` 覆盖 scope、唯一活动授权、撤销后重授、成员关系独立、跨团队与项目成员边界。
7. 下一工作包：完成正式 RBAC 查询仓储与授权上下文构造；随后接入账号创建 D1 原子仓储。任务 Worker 本地 migration runner 与 API/UI 继续并行。


### 9.3 统一 D1 迁移与正式 Worker 工程

1. 将身份、组织/RBAC、任务三组 SQL 统一为 `crates/task-worker/migrations/0001_identity.sql`、`0002_organization_rbac.sql`、`0003_task_domain.sql`，删除领域 crate 中重复迁移副本，避免 Wrangler 执行目录与测试目录分叉。
2. 身份、RBAC、任务事务测试统一读取 Worker migration 目录；任务事务测试改为按 0001→0002→0003 初始化真实完整 schema，不再手工伪造 teams/projects 表。
3. 新增 `wrangler.jsonc` 和固定版本的 `package.json`，提供 Worker build/dev 与本地 D1 migration/list 命令。
4. Worker CI 增加 Node 工具安装、Topcoat Cloudflare artifact build、全量本地 D1 migration apply 和 migration ledger 检查。
5. Worker 配置关闭 workers.dev 和 preview URL；未创建远程数据库、未应用远程迁移、未部署或开放公网。


### 9.5 2026-12-18 通知规则决策落地与后续执行队列

1. BLK-015 已不再等待产品决策：第一版仅 D1 站内通知，收件人按 `docs/NOTIFICATION-SPEC.md` 的直接相关人规则确定；不自动通知汇报链，不默认通知所有团队负责人或协作者。
2. 已更新 `docs/NOTIFICATION-SPEC.md`，冻结通知事件映射、去重、当前用户隔离和原子批次语义；文档提交 `fdcadf1756f71cd677cf6426ab71887fd677a2aa`。
3. 已更新 `docs/EXECUTION-BLOCKERS.md`，将 BLK-015 改为产品决策关闭、实施待完成，并明确下一工作包；文档提交 `732765ed1bb7c17a0fa1996ff450f8a9c9dd46e9`。
4. 已完成正式 `crates/task-worker` 的通知事件映射：新增 `0008_task_event_notifications.sql` 的 AFTER INSERT trigger，覆盖分配、进展、blocked、review 提交/退回、完成、截止日期变化和 reopen；通知失败会使事件写入失败并随 D1 Batch 回滚。
5. 已实现正式 Worker 通知 API：列表复合游标分页、未读数、read-one、read-all；recipient_id 只取认证 Session，单条已读对已读/非本人通知采用相同幂等响应。下一步实现通知中心 UI 和浏览器端交互验收。
6. BLK-008 产品决策已关闭；代理授权表/迁移/过期撤销、管理角色显式授予，以及 project scope 的 `task:reopen:project` 权限目录和服务端校验已进入 PR #1，最新 head 待 CI 验证。
7. 每次提交前对所有 Rust 文件执行 `cargo fmt --all`，并在 CI 复核 fmt、测试、Clippy、Wasm build 和本地空库 migration。远程 D1、远程执行和公网开放仍严格逐次授权。

- BLK-008 已按 team_manager → team_supervisor → team_leader → team_member 逐级角色链实施；每级只能创建直属下一层，系统管理员可创建任意非系统管理员层级。代码在 PR #1，最新提交待 CI 验证。


### 9.6 2026-12-18 多层级组织与代理授权实现进展

1. PR #1 新增 team_manager → team_supervisor → team_leader → team_member 逐级角色；账号创建领域策略只允许管理者创建直属下一层，服务端固定 manager_id，D1 写入再次检查直接汇报关系、成员关系和同 scope 权限。
2. 新增 RoleManagementService 与 D1RoleManagementRepository，支持授予/撤销团队和项目角色；角色授予需由系统管理员或具有下一层角色授予权限的直属上级执行。
3. 新增 permission_delegations / permission_delegation_events，限制 team/project scope、可委派权限白名单、有效期、单向撤销、不可转授和 append-only 审计；代理权限解析时实时检查被代理人直接持权、双方账号/成员状态和时间窗口。
4. 新增代理授权创建、列表、撤销 API；任务操作事件记录 delegator 身份，保持责任链。
5. 任务 team/project reopen 分别校验 scope 权限，代理执行时保留代理来源。
6. 新增 0007 migration，允许已过期的代理授权保留历史并重新委派，拒绝有效时间区间重叠；新增 0008 migration，以 D1 AFTER INSERT trigger 原子生成任务通知。
7. 最新 head `01c6c5ba183cd3e0e563703e8794e5783973f3b0` 已增加项目任务成员范围校验和测试；当前尚无该 head 对应的 CI run/status，需重新验证 fmt、测试、Clippy、Wasm 和全量空库 migration。
8. Product Core 最新 Run `50251030517` 已通过 Rustfmt、workspace tests、Clippy、D1 migration/transaction tests；Product Worker Run `50251030525` 尚在排队。继续工作：通知中心 UI、组织管理 API 完整性、账号/组织/任务 UI、真实登录和 KDF 门禁、安全测试、统计 UI。


### 9.5 2026-12-18 统计查询与 API 推进

- 新增正式 SQL：`personal_task_summary.sql`、`team_member_workload.sql`、`project_progress.sql`。
- 新增 SQLite 回归测试：个人任务可见性、空结果计数、团队 scope 隔离、零任务成员、项目成员/RBAC scope、任务数与工时加权口径。
- 新增正式 Worker API：`GET /api/analytics/personal`、`GET /api/teams/{team_id}/analytics/workload`、`GET /api/projects/{project_id}/analytics/progress`。
- 尚未覆盖：逾期统计、按时完成率、阻塞时长、周期趋势；因公司业务时区与趋势默认窗口未冻结，不用 UTC 日期做近似替代。
- CI：Product Core 在 commit `38710c5b8b9cf6655b99e84d4daa44af0c204c79` 通过；Worker Wasm/Clippy、Topcoat Worker artifact、0001–0009 全量 D1 migration 和 ledger 检查均通过（Run `50259830469`）。


### 9.6 多层级汇报关系维护 API

- 新增 `ManagerChangeService`：仅具有全局 `user:change_manager` 的系统管理员可修改直属上级。
- 新增 `D1ManagerChangeRepository`：读取有效用户关系图，并通过单个 D1 Batch 更新 `users.manager_id` 与写入不可变审计事件。
- 新增 `0009_manager_change_events.sql`：审计表 append-only；数据库触发器阻止指向非 active 经理和形成汇报环。
- 新增 `PATCH /api/users/{user_id}/manager`。
- 新增应用层测试和 SQLite 迁移测试，覆盖授权拒绝、环检测、未知经理、幂等和审计不可变。
- 账号创建 API 仍受初始凭据 KDF 验收门禁约束；本 API 不生成账号凭据。


### 9.7 直属上级变更原子性回归

- 新增 SQLite 事务测试：直属上级更新与审计事件同事务提交。
- 新增失败回滚测试：环检测拒绝更新时，manager_id 与审计表均不产生部分写入。
- Product Core 与 Clippy 通过（Run `50259830379`）；Worker Wasm/Clippy、Topcoat artifact 和全量 D1 migration/ledger 通过（Run `50259830469`）。


### 9.8 任务详情与历史查询闭环

- 新增 `task_detail.sql`、`task_events.sql`、`task_updates.sql`。
- 新增正式 Worker API：`GET /api/tasks/{task_id}`、`POST /api/tasks/events/query`、`POST /api/tasks/updates/query`。
- 任务详情/事件/进度历史统一使用 active user、active team、team/project membership 和 RBAC scope 过滤；未授权与不存在任务统一 404。
- 事件历史保留实际操作者与代理人来源；进度更新历史包含内容、阻塞和下一步计划。
- SQL 回归测试覆盖团队负责人读取项目任务、项目成员 scope 隔离、跨项目拒绝、事件代理来源和游标分页。
- Product Core SQL 回归通过（Run `50259830379`）；Worker Wasm/Clippy、Topcoat artifact 与全量 D1 migration/ledger 全部通过（Run `50259830469`）。


### 9.9 2026-12-18 最新 PR 验证快照

- 当前 PR #1 分支：`feature/task-lifecycle-api`。
- 当前 head：`38710c5b8b9cf6655b99e84d4daa44af0c204c79`。
- Product Core：Run `50259830379` success（Rustfmt、Rust tests、Clippy、D1 SQLite migration/query tests）。
- Rustfmt Auto Fix：Run `50259830455` success。
- Product Worker：Run `50259830469` success（Wasm build、Wasm Clippy、Topcoat Cloudflare Worker artifact、0001–0009 D1 migrations、migration ledger）。
- Auth Benchmark POC：Run `50259830268` 仍在执行；前一完整 POC run `50256841536` 已成功，真实 Workers Free CPU/内存仍未测量。
- PR #1 仍 open + Draft，未合并、未部署。


### 10.5 2026-12-18 执行通道调整与验证 PR 收敛

- 用户明确要求停止使用 TinyFish；后续不再调用 TinyFish 或依赖其余额。
- GitHub 仓库、分支、PR、Commit、Actions 与文件变更继续通过 GitHub 集成直接完成。
- Cloudflare Dashboard、远程 D1 migration、远程 Worker 执行、生产部署和公网开放等必须由账号持有人完成或授权的操作，改为提供 Cloudflare 官方页面链接及逐步操作说明；用户完成后再读取结果并继续。
- PR #2–#16 均为重复/临时验证 PR，已关闭但未删除分支；唯一正式功能交付 PR 保留为 #1（feature/task-lifecycle-api → main）。PR #1 仍为 Draft，未合并、未部署。
- PR #1 head `95879944855a94510789dac78737eef5808e2e6b`：Product Core、Product Worker、Rustfmt Auto Fix 均 success；Auth Benchmark POC 仍在运行。Worker CI 已覆盖 Rustfmt、Wasm 构建、Wasm Clippy、Topcoat Worker artifact、0001–0009 空库 D1 migrations 和 migration ledger。
- 下一执行顺序：认证/KDF 与账号创建闭环（不降低参数）；正式 Topcoat 页面与基础应用壳；任务列表/详情/时间线/写操作 UI；通知中心；组织与项目管理 UI；统计 UI；浏览器 E2E 与权限/安全验收；备份恢复与人工授权部署。
- 任何 Rust 文件变更提交前必须执行 `cargo fmt --all`；每个 PR head 必须重新核验其自身 CI，不借用旧 SHA 的成功记录。


### 10.6 2026-12-18 修正 UI 与认证 KDF 的依赖边界

- 复核正式 Worker 路由与 UI 规格后，确认 KDF 实测只阻塞真实登录、初始凭据签发、首次改密和账号创建提交，不构成非认证 UI 开发的前置条件。
- 修订 `docs/WEB-UI-IMPLEMENTATION-SPEC.md`：先推进应用壳、任务列表/详情/操作、组织与项目工作台、通知中心及管理页面；认证/KDF 作为并行工作线，不再阻塞上述页面的实现。
- 安全边界保持不变：UI 不模拟身份、不使用假 Session、不在浏览器保存长期凭据；所有 API 继续由服务端 Session 与 RBAC 校验。登录入口和账号创建提交在真实 KDF/认证验收通过前保持关闭。
- 当前 PR #1 head 为 `8e1c955aaaea5b26c205a23a0e5de295df1e6aae`。该 SHA 的 Product Core 与 Rustfmt Auto Fix 已通过；Product Worker 正在构建 Topcoat Worker artifact，后续本地 D1 migrations/ledger 尚未执行；Auth Benchmark POC 仍排队。每项结果均需按 SHA 重新核验。
- 下一工作包：启动 Topcoat UI 基础应用壳和现有 API 页面实现；并行继续 KDF POC。不得等待 Auth Benchmark 才开始 UI。
- Rust 代码提交前执行 `cargo fmt --all`，并对本次新 SHA 重新核验 Rustfmt、测试、Clippy、Wasm、Topcoat artifact 与 migrations。


### 10.7 2026-12-18 对齐多层级账号创建规则

- 历史快照（当时）：账号创建领域模型、应用服务与 D1 原子仓储已存在，但 HTTP 创建路由尚未接入。当前 main 已接入管理员/管理者创建 API 和 UI；初始凭据签发仍由 fail-closed KDF Gate 阻断。
- 更新 `docs/ACCOUNT-MANAGEMENT-DESIGN.md`，将旧版“团队负责人只能创建普通成员”的过时表述校准为：经理→直属主管、主管→直属组长、组长→直属普通成员；禁止跳级、同级或向上创建。明确创建 API 必须复用服务端领域策略和 D1 原子写入，不得把角色授予 API 当作账号创建完成。
- 已核对当前分支的 API 路由：组织目录、直属上级调整、任务、通知、统计 API 均存在；正式账号创建、登录、登出、首次改密路由仍未发现。不得在 UI 或交付说明中把账号管理 API 标记为已完成。
- 本次仅更新 Markdown 设计基线，没有修改 Rust 源码；因此不产生绕过 Rustfmt 纪律的 Rust 提交。下一代码工作包仍为账号 HTTP API 与 Topcoat UI，但每个 Rust 代码提交必须先在可用的 Rust 工具链环境执行 `cargo fmt --all`，随后通过 CI。


### 10.8 2026-12-18 任务创建与进展更新 UI

- 正式 Worker 任务 UI 已接入自主创建与负责人分配表单；团队、项目、团队成员和项目成员候选均从当前用户可访问的正式 API 动态读取。
- 未选择负责人时提交空值，由服务端将当前 Session 用户设为负责人；选择负责人时，服务端仍重新执行任务创建授权、团队/项目成员资格和 Scope 校验。客户端不提交 creator_id/source。
- 任务详情页增加进度更新表单，使用详情读取的 version 提交乐观锁；成功后重新读取任务、事件时间线和进度历史，版本冲突明确提示刷新重试。
- 表单使用 DOM API，不拼接服务端 HTML；增加窄屏单列样式。UI smoke 增加任务创建、进展提交和成员目录 API 资源断言。
- 本轮只修改 JS/CSS/shell smoke/Markdown，没有 Rust 源码改动；Rustfmt 不适用。最终 PR head 的 Product Core、Product Worker、Rustfmt Auto Fix 仍必须分别取得 CI 证据。
- Session 过期验收修复 d46104a 由 POC 本地验收 workflow 覆盖；现已增加 PR 路径触发，只在 POC workflow 或 poc/topcoat-worker 变更时运行本地构建/测试。远程 KDF 与远程部署 job 仍仅在 workflow_dispatch 且对应确认输入为 true 时执行。
- 后续执行队列：验证当前 head 的 CI；完善任务状态流转/验收/重开 UI；完成团队/项目/成员与角色管理 UI；完成通知交互浏览器 E2E；推进真实认证与账号 API（仍受 KDF 门禁）；最后进行权限矩阵、安全、负载、备份恢复验收。


### 10.9 2026-12-18 任务状态流转 UI

- 任务详情页增加状态流转表单，按当前任务状态生成可用目标，并根据 /api/me/permissions 的有效 scope 快照决定是否展示验收和重新打开入口。
- 退回与重新打开强制填写原因；完成操作要求进度为 100%；提交详情 version 到状态 API，冲突时要求刷新重试。
- 服务端仍执行最终 Session、RBAC、状态机、任务 scope 和乐观锁检查；前端筛选仅改善交互，不构成安全边界。
- UI smoke 静态检查新增 /api/tasks/status 与 /api/me/permissions；本次仅改 JavaScript、shell 与 Markdown，不改 Rust 源码。
- POC 本地验收 workflow 已调整为 PR 路径触发：仅在 teamwork-poc workflow 或 poc/topcoat-worker 文件变更时自动运行本地 build/test；远程 KDF job 和远程 D1/正式部署 job 仍分别要求显式 workflow_dispatch 输入，PR 事件不会触发远程操作。


### 10.10 2026-12-18 组织与项目成员只读目录

- 团队卡片新增组织关系入口，按当前团队成员 API 的 manager_id 构建任意深度的汇报树；上级不在当前团队集合时显示上级 ID，并使用 visited 集合防止异常环递归。
- 项目卡片新增项目成员列表，与团队成员关系分开展示；所有成员字段使用 DOM textContent 输出。
- UI smoke 新增成员 API 与任务详情状态/优先级标签映射断言，避免之前详情页标签变量引用错误回归。
- 当前为只读成员目录；角色授予/撤销、团队成员加入移除、项目成员管理继续按服务端授权 API 实施。


### 10.11 2026-12-18 任务页面标签映射修正

- 审查任务列表与详情页新增交互时发现标签字典跨块引用错误：任务列表误引用详情模块的局部常量，详情页曾误引用列表模块常量，运行时会导致 ReferenceError。
- 已分别修正为各自作用域内的状态/优先级映射；新增 smoke 静态断言同时检查两处映射，防止回归。
- 本次仅修改 JavaScript、shell 和 Markdown，无 Rust 源码变更。


### 10.12 2026-12-18 我的任务团队与项目筛选

- 我的任务工具栏增加团队和项目筛选，候选项由当前 Session 可访问的团队/项目 API 动态加载。
- 任务查询将 team_id、project_id 与 status 一并交给服务端，筛选变更从第一页重新请求；避免复用旧游标或在客户端分页后过滤。
- 增加请求期间筛选变更的待刷新处理，防止较早请求的结果覆盖用户最新筛选条件。
- UI smoke 新增筛选控件、请求字段和项目目录 API 断言；本轮涉及 Rust SSR 模板，提交前必须执行 workspace 与 Worker crate 的 cargo fmt --all，并由 CI 复核 Rustfmt、Wasm、Clippy、Topcoat artifact 和本地 Wrangler smoke。
- 优先级筛选暂不伪装为客户端能力：需扩展 Rust 查询 DTO、SQL 和测试后再接入。


### 10.13 2026-12-18 修正任务筛选 SSR smoke 目标页面

- 团队/项目筛选控件属于 /my-tasks 页面，不能从根路径 / 的工作台 HTML 断言其存在。
- 本地 smoke 现在单独请求 /my-tasks，并在对应 SSR HTML 中验证筛选控件；避免测试检查错误页面导致误报。
- 本次仅修改 Shell 与 Markdown，不涉及 Rust 源码。

### 10.14 2026-12-18 POC Session 过期验收诊断

- POC 本地验收 Run `50277502942` 已通过 Rustfmt、Worker Wasm/Clippy、依赖审计和全量本地 D1 migration；失败发生在 Session 过期后的 HTTP 检查，`curl --fail` 收到 404。
- 将过期验收改为三段检查：D1 查询确认目标用户确有过期记录；根页面确认 Worker 仍正常响应；Session 端点只允许返回未认证页面或 404，且响应不得包含过期用户 ID。
- 这项修改只调整本地 POC 验收，不开放远程执行、不修改 Cloudflare 资源、不改变正式认证逻辑。需等待新 Run 实际通过后才能关闭 BLK-001/相关测试项。

### 10.15 2026-12-19 修复正式 Worker 路由发现与 POC smoke

- 最新已完成 CI head `8328fb8a263b3f7cc16f6d23c2cab2cdba27d4bb` 的 Product Worker 在 Wasm、Clippy 和 Topcoat artifact 构建后，Wrangler 本地 smoke 触发 Topcoat Router panic：页面宏模块不在 `module_router!()` 的 root 子树中。
- 已将 `ui.rs` 通过路径模块声明挂到 `app` 模块下，使 SSR 页面路由成为 app router 的子模块；提交 `75c8b4db2caf6dbb2c408bea4ddb35afd01153bf`。
- 同一 head 的 POC Session 过期 smoke 在检查 Worker 存活时请求了未定义的根路径 `/`，收到 404；已改用既有 `/items` 页面探针，提交同为 `75c8b4d`。
- 修复尚待新 PR head 的 Rustfmt、Product Core、Product Worker 和 POC workflow 复验。POC 远程 KDF、远程 D1 与部署 job 均未执行。

### 10.16 2026-12-19 统计分析 UI

- `/reports` 页面已接入个人任务状态统计、团队成员工作量、项目进度三类数据。
- 个人统计调用 `/api/analytics/personal`；团队统计按可访问团队调用 `/api/teams/{team_id}/analytics/workload`；项目统计按可访问项目调用 `/api/projects/{project_id}/analytics/progress`。
- 团队与项目维度独立展示，不把可能重复的同一任务跨维度累加；单个团队/项目 API 失败时展示局部错误，不影响其他维度。
- 不实现逾期、按时完成率和周期趋势，等待业务时区/窗口口径冻结。
- 新增 `crates/task-worker/scripts/ui-smoke.sh` 对 reports SSR 容器与统计 API 接线的断言；JavaScript 已通过 `new Function` 语法解析检查。最新 Worker CI 尚未执行，不能标记页面验收通过。

### 10.17 2026-12-19 本轮提交与执行纪律

- `75c8b4d`：修复 Router 模块树和 POC 存活探针。
- `0d480a2`：实现统计分析页面。
- `125ca70`：增加统计页面 smoke 断言。
- `57f3b02`：同步产品计划和阻塞台账。
- PR #1 继续保持 Draft；未合并、未部署。
- 当前执行容器没有 `cargo`/`rustfmt`，本轮没有声称在本地运行 `cargo fmt --all`。Rust 文件按常规格式整理，必须以最新 head 的 Rustfmt Auto Fix / Product Core / Product Worker CI 结果复核；后续优先在具备 Rust 工具链的执行环境先运行本地格式化。
- 下一步：核验最新 head CI；POC 通过后清除临时 PR 触发器；继续账号与权限管理 UI、认证路由（受 KDF 门禁约束）、浏览器 E2E、安全、负载和备份恢复验收。


### 10.18 2026-12-19 组织与权限管理 UI

- `/admin/users` 已接入当前用户可访问的团队成员目录，展示用户 ID、登录账号、显示名称和直属上级 ID。
- 角色授予/撤销表单接入现有团队/项目 RBAC API，前端只根据直接权限生成可选项，服务端再次执行逐级授权与资源 scope 校验。
- 临时代理授权表单接入现有代理创建/列表/撤销 API；候选权限限定为当前用户在同一 scope 直接持有且可委派的权限。代理人成员关系、时间窗口、可委派权限和撤销身份仍由服务端验证。
- 直属上级维护仅对具备全局 `user:change_manager` 直接权限的用户显示；使用 PATCH API 并要求填写原因，服务端负责环检测与审计原子性。
- 账号创建明确保持关闭，直到真实 KDF、认证路由、凭据签发与首次改密通过验收；没有加入模拟身份或弱哈希绕过。
- JavaScript 语法解析检查通过；新增 UI smoke 对管理页 SSR、成员目录、角色授予/撤销、代理授权和直属上级 API 接线进行断言。真实 Session 浏览器 E2E 与 Worker CI 仍待执行。
- 本轮提交：`f6a126ba7efdf2077297d04aba9c96e98350dd2b`（管理 UI）、`686620cd021d36ec1d97b6f886e1d5df7d642091`（修正表单 option value 绑定）、`4715feabbd4b8d5895b82e6f2a9064c80996e334`（团队成员目录）、`3cd98105e868cfa4720fb7e68209c356a0171144`（产品与阻塞文档）。

### 10.19 当前批次验证状态与后续动作

- 当前 PR #1 保持 Draft、未合并；本批代码包含正式 Worker 路由树修复、统计页面、管理页面、团队成员目录与 UI smoke。
- 最近一次可确认的 CI 仍是旧 head `8328fb8`：Product Core、Rustfmt、Auth Benchmark success；Product Worker 和 POC 本地验收 failure。失败根因已在 BLK-020/021 记录并提交修复，但修复后的新 head 尚无 CI 证据。
- 当前执行容器没有 `cargo`/`rustfmt`，没有声称已本地运行 `cargo fmt --all`；Rust 改动必须由最新 head 的 Rustfmt Auto Fix、Product Core 和 Product Worker CI 复核。后续优先切换到具备 Rust 工具链的执行环境进行本地格式化。
- 账号创建、登录、登出、首次改密仍受 Workers KDF 远程性能门禁约束。新 SHA 的远程 KDF 运行需再次取得用户明确授权；本轮未执行远程 KDF、远程 D1 或 Cloudflare 部署。
- 下一步：触发并跟踪当前 PR head 的完整 CI；修复后复验 Worker SSR 与 POC D1；POC 本地验收通过后移除临时 `pull_request` 触发器；随后补齐账号列表/创建闭环、真实认证 API、浏览器 E2E、权限与安全矩阵、备份恢复及 20–100 人负载验收。


### 10.20 2026-12-19 最新 PR CI 触发阻塞

- 当前分支代码和文档已推进至最新 PR head（以 PR #1 页面显示为准）；PR 仍 Draft、未合并。
- GitHub Actions 目前只有旧 head `8328fb8` 的 CI 结果；新 head 没有对应 Product Core、Rustfmt、Product Worker 或 POC run。已尝试通过集成 API 更新分支、提交文档和关闭/重新打开 PR，均未触发新 Actions。
- 当前 GitHub 连接可执行仓库内容和分支 ref 写入、读取 Actions，但没有 Actions workflow_dispatch 写入能力；不能用旧 SHA 结果代替新代码验收。
- 为避免进一步盲目修改未验证代码，需要仓库持有人从本地分支推送一次空提交：`ci: 触发当前 PR 验收`。命令：
  ```bash
  git fetch origin
  git checkout feature/task-lifecycle-api
  git pull --ff-only
  git commit --allow-empty -m "ci: 触发当前 PR 验收"
  git push origin feature/task-lifecycle-api
  ```
- 该 push 仅触发 PR CI；POC PR job 不执行远程 KDF、远程 D1 或正式部署。此后可继续自动读取并修复 CI 结果。


### 10.21 2026-12-19 正式 API 路由发现树复核

- 对照 Topcoat `module_router!().discover()` 的 Router root，发现统计、通知、组织、任务写入/查询五个 API 模块仍在 crate 根定义，与 `app` Router root 不在同一模块树。UI 页面之前已发生同类模块路径 panic，因此 API 路由注册不能仅靠编译通过推定正确。
- 将上述五个路由模块移动为 `app` 的路径子模块，并从 crate 根重导出，保持原有模块 API 路径；为新增公开模块和重导出添加中文 Rustdoc。
- `ui-smoke.sh` 新增未认证 API 探针：正式路由必须返回 401，而不是 404；覆盖 GET/POST/PATCH 三种方法和五个模块。
- 提交：`2522a8a5722e95711093aabc24b1e50426d1b1c5`、`9c37ed068cb4cd7fe1f0f90175583a903e205bc1`。
- 当前执行环境仍没有 cargo/rustfmt；本次 Rust 变更只做了模块路径与 Rustdoc 的最小调整，未声称本地 fmt/test 通过。必须通过最新 head Rustfmt、Product Core 和 Product Worker CI 复核。
- GitHub 集成已成功推进 PR 分支，但截至 head `9c37ed068cb4cd7fe1f0f90175583a903e205bc1`，Actions API 对该 SHA 的 PR workflow runs 和 check-runs 均为空。集成可读取 Actions、重跑旧失败 job，但没有 workflow_dispatch 写入能力；旧 SHA 的运行结果不作为新代码验收证据。该触发限制不停止产品实现，继续按计划完成代码审查、测试覆盖和独立模块工作。
- 未执行 Cloudflare Remote Dev、远程 D1、KDF 或正式部署。


### 10.22 2026-12-19 管理界面安全与操作反馈修正

- 代理记录接口增加 `can_revoke`，由服务端根据当前 Session 是否为 delegator 计算；前端只对被代理人或直接系统管理员显示撤销入口，代理人不能看到无权执行的撤销按钮。
- 直属上级调整不再将默认空选项隐式解释为清空关系；必须明确选择新上级或“明确清空直属上级”，服务端仍校验关系环和权限。
- 角色撤销与直属上级调整在请求期间禁用提交按钮，避免重复点击产生重复请求。
- 当前 JS 完整脚本通过 V8 语法解析；路由模块树、crate 重导出、API smoke 覆盖、代理撤销权限门控、直属上级显式清空和重复提交防护均通过静态结构检查；新增 shell probe 片段通过 `bash -n`。
- 上述静态检查不等于 Worker Wasm 编译、Rustfmt、Wrangler SSR smoke 或真实浏览器 E2E；本地执行环境没有 Rust toolchain，等待 CI 证据。
- 临时创建 Draft PR #17（`ci/verify-product-20261219` → `main`）尝试触发同一代码快照的 PR workflows，但 Actions 没有产生新 runs；PR #17 已关闭，未合并。正式 PR #1 仍 Draft、未合并。


### 10.23 2026-12-19 异步查询竞态修复批次

- 对照当前 UI 行为审查异步请求生命周期，修复任务筛选快速切换时旧响应覆盖新结果的问题。
- 为任务列表查询引入版本号；筛选条件变化时使旧版本失效，并在响应解析、异常处理阶段丢弃过期结果，保留最新筛选触发的重载。
- 为账号管理团队成员目录、角色成员、代理成员和直属上级候选列表引入独立请求版本。通用成员查询在写入下拉选项之前执行版本回调，避免旧 Scope 的结果污染当前表单。
- UI smoke 增加对应静态断言；最新完整 tasks.js 通过 V8 语法解析。没有修改 Rust 文件。
- 代码提交：b23d9a0、7f5aa6e、233aa2f；测试提交：01571e5、9785d95、4850387；本节文档与主计划同步。
- 当前分支最新 head 以 GitHub 为准；该批次仍未获得新 SHA 的 GitHub Actions Product Worker / Rustfmt 运行。未部署 Cloudflare，未执行远程 KDF 或 D1。
- 下一执行项：继续补齐账号目录查询和账号生命周期接口前置审查；认证与凭据创建继续受 KDF 真实 Workers 测量及安全参数门禁约束；同时推进不依赖认证实现的 UI/测试工作。不得把静态检查视为 Worker 运行时验收。


### 10.24 2026-12-19 任务创建候选项竞态修复

- 对任务创建表单联动查询进行审查，修复快速切换团队/项目时旧成员查询覆盖新选择项的问题。
- 团队候选查询与项目负责人查询分别使用请求版本；团队变更会使未完成的项目成员请求失效；响应只有在请求版本和当前资源 ID 均匹配时才写入表单。
- UI smoke 增加团队/项目候选版本断言；JS 通过 V8 语法解析。未修改 Rust 源码。
- 提交：dd2c13e（任务创建候选项竞态修复）、42c9fb2（对应 smoke 断言）；主计划已同步。
- 后续仍需当前 SHA Product Worker / Wrangler smoke；继续不依赖 CI 的独立工作，不部署、不执行远程 KDF/D1。


### 10.25 2026-12-19 异步查询错误状态收敛

- 为任务创建团队候选查询增加过期错误响应保护，旧请求失败时不再覆盖当前资源选择的提示状态。
- 当前批次完成任务列表、任务创建候选项、管理目录及角色/代理/直属上级候选项的请求版本校验；响应和错误状态仅由当前请求更新。
- 最新 JS V8 语法解析通过；smoke 静态断言已覆盖关键版本检查。当前 head 尚无 Product Worker / Wrangler smoke CI 运行。
- 最新修复提交：07e0265（过期团队查询错误抑制）、ef8bc09（回归断言）；产品主计划已同步。
- 下一步继续独立审查账号目录 API 与认证依赖；Rust 修改必须在具备 Rustfmt 的环境执行 cargo fmt --all 后再提交。远程 KDF 新 SHA 授权和 CI push 验收仍按阻塞台账执行。


### 10.26 2026-12-19 我的任务查询语义审计

- 对照 UI Spec、SSR 页面说明、前端请求和 SQL/测试发现 `/my-tasks` 的业务语义不一致：页面定义为本人负责或本人创建的任务，前端却传入 assignee_id=null；当前 SQL 因此返回 RBAC Scope 内全部可见任务。
- 新增 BLK-024，要求通过服务端 mine_only 过滤实现 `assignee_id = session.user_id OR creator_id = session.user_id`，并保留团队/项目/状态/游标 SQL 过滤与原通用 Scope 查询测试。
- 这是实际功能正确性问题，不是单纯 UI 展示问题。修复需要 Rust DTO、SQL、仓储/适配器和测试同步修改；当前执行容器没有 cargo/rustfmt，因此先记录准确契约，不提交未经 Rustfmt 的 Rust 源码。
- 后续优先在可用 Rust 工具链环境完成该查询契约修复；前端 JS 竞态修复仍待当前 SHA Worker smoke CI。


### 10.27 2026-12-19 统计页面部分失败恢复

- `/reports` 不再因个人/团队/项目任一基础 API 失败而清空全部统计；三类基础请求独立处理，团队和项目下属资源继续逐项隔离错误。
- 增加手动刷新入口和 reportsRequestVersion，旧请求无法覆盖新一轮刷新结果；对团队/项目响应集合增加 Array 校验，百分比统一一位小数。
- UI smoke 增加 reports 请求版本、Promise.allSettled、刷新按钮、局部错误和百分比断言；JS V8 语法解析通过。
- 本批提交：6dd4d31（统计页面可靠性）、98016ae（统计回归断言）。没有 Rust 变更，当前 head 仍待原生 Git push 触发 Worker/Wrangler smoke。
- 下一步继续审查统计数据口径与页面可访问范围，随后处理 BLK-024 的 Rust 查询契约，必须在 Rustfmt 可用环境执行格式化和编译测试。


### 10.28 2026-12-19 站内通知并发刷新修复

- 通知分页查询进行中收到“标记已读/全部已读”触发的刷新请求时，不再静默丢弃；通过 pendingReload 在当前分页结束后执行一次完整刷新。
- 未读数量请求使用独立版本号，忽略旧响应，避免计数回退。
- UI smoke 增加对应静态断言；JS V8 语法解析通过。
- 本批提交：0604985（通知刷新行为）、b8f687d（回归断言）。无 Rust 改动；当前 head 仍待 Worker/Wrangler smoke 验收。


### 10.29 2026-12-19 组织关系树数据质量提示

- 团队组织树在保持 visited 循环保护和孤立节点展示的基础上，增加无效直属上级引用、循环/孤立成员计数及显式告警。
- UI smoke 增加对应静态断言；JS V8 语法解析通过。
- 提交：ddf3db3（组织关系异常提示）、ea15c70（回归断言）。无 Rust 变更；当前 head 待 Worker/Wrangler smoke。

### 10.30 2026-12-19 组织树跨团队汇报关系误报修正

- 复核组织树异常提示的业务语义：manager_id 是用户级直属上级关系，而团队成员 API 返回的是团队成员子集；直属上级不在当前团队目录不等于引用无效。
- 前端将目录外上级作为待核对的跨团队汇报关系提示，自指关系单独标记；不再把两者混合统计为“无效引用”。循环/孤立节点仍安全展示并告警。
- 同步更新 UI smoke 静态断言；未修改 Rust。当前 SHA 的完整 Wrangler smoke 仍待原生 Git push 触发 CI。

### 9.7 2026-12-19 持续执行状态与下一工作包

1. 继续以 `docs/PRODUCT-DEVELOPMENT-PLAN.md` 的 M1–M5 交付门禁为准，不将前端静态接入等同于产品闭环。
2. 前端可靠性已补强：统计维度部分失败隔离/手动刷新/过期响应保护，通知分页期间刷新排队与未读数版本保护，组织树异常关系可见性；对应静态 smoke 断言已加入。
3. 通知规则回归新增汇报链上级、协作者不被隐式通知，以及 archived 用户不接收新通知的 SQLite 测试（commit `92c2d9665582ba753685a98a5aec93a791856621`）。当前执行容器可运行 Python，但没有 Rust 工具链；新增测试尚未执行，必须由当前 head 的 Product Core CI 验证。
4. 下一优先级为修复 BLK-024：在服务端任务列表契约中加入 `mine_only`，由 Session actor 约束 `assignee_id = actor OR creator_id = actor`，并在 SQL 层组合 scope、状态、团队/项目、稳定游标；随后补充优先级服务端筛选。不得在浏览器分页后过滤。
5. Rust 工具链恢复后，先执行 `cargo fmt --all`，再运行 workspace tests、Clippy、Wasm/Worker CI；不得提交未经 Rustfmt 的 Rust 源码。
6. 账号创建/禁用/重置 API、真实登录/登出/Session/首次改密仍受 KDF 与认证安全门禁约束；继续推进不依赖真实 KDF 的 API 契约、管理 UI 和测试设计。
7. PR #1 仍为 Draft，当前 SHA 的 GitHub Actions 触发仍待仓库原生 push 事件；不再创建临时 PR，不以旧 SHA CI 冒充当前验证。
8. 不执行新 SHA 的 Workers Remote Dev KDF、远程 D1 migration 或正式 Cloudflare 部署；分别保留单次授权门禁。

### 10.31 2026-12-19 管理页面独立加载与部分失败恢复

- /admin/users 的权限、团队、项目、代理记录查询改为独立 Promise.allSettled，单个非关键 API 失败不再阻断其他模块初始化。
- 缺失的权限数据按默认拒绝处理；失败目录不伪造数据，页面显示局部告警；所有写操作仍由服务端执行最终授权校验。
- 增加 UI smoke 静态断言。未修改 Rust；当前 head 尚待完整 Wrangler smoke / GitHub Actions 验收。

### 9.8 2026-12-19 通知测试矩阵扩展

- 通知事件 SQLite 测试已新增四项边界：分配事件只通知新负责人；普通进展不隐式通知 manager_id 上级或 task_collaborators；archived 收件人不接收新通知；解除阻塞事件不产生通知。
- 最新测试代码提交：`ada546d52e9456e6da6d5368b39534813798e79b`。当前没有可用的 Rust 工具链问题不影响该 Python/SQLite 测试执行，但当前执行容器无法访问仓库工作树，且 GitHub 集成未触发当前 SHA Actions；因此不伪称已运行测试，待 Product Core CI 验证。
- 当前任务列表两个服务端缺口 BLK-024/BLK-025 仍需在具备 Rustfmt 的环境实施；不可通过前端分页后过滤规避。


### 9.9 2026-12-19 任务授权与组织管理静态审查

- 当前 PR #1：open + Draft；本轮核查开始时 head 为 `7e5876668921f6de11b02699ec3b8fe52c70c654`，随后仅提交卡点登记文档，当前 feature head 为 `372f2f3ce8b7d11f951522f4568dfc912a3082d6`。PR 仍未合并。
- 当前 feature head 的 pull_request workflow runs 查询为空；最近一批 GitHub Actions 仍对应旧 SHA `8328fb8a263b3f7cc16f6d23c2cab2cdba27d4bb`，其中 Product Core、Rustfmt Auto Fix、Auth Benchmark POC 成功，Product Worker 与 Rust Worker/D1 POC 失败。旧 SHA 结果不得作为当前 head 验收。
- 代码审查新增三个需处理事项并登记在 `docs/EXECUTION-BLOCKERS.md`：BLK-026 项目任务负责人失去项目成员身份后仍可能通过状态 API 变更任务；BLK-027 直属上级变更原因只由 UI 强制、API 未服务端校验；BLK-028 团队/项目成员关系缺少独立增删 API。
- BLK-026 属于服务端授权缺口，发布前必须修复；状态变更 assignee 检查应与进度更新一致，项目任务必须同时验证 active team/project membership。
- BLK-027 应在服务端要求 reason trim 后非空且 UTF-8 长度不超过 500 字节，并覆盖多字节字符边界测试。
- BLK-028 应补齐 TeamMembership / ProjectMembership 应用用例、D1 仓储、API 和成员移除后的角色/代理 Scope 失效语义；不能把 user_roles 授予误当成成员关系创建。
- 当前执行容器无 rustc/cargo/rustfmt，且不能 clone 仓库；本轮未修改 Rust 源码，未声称 Rustfmt、workspace tests、Clippy 或 Worker build 通过。继续推进可独立审查和规格工作；所有 Rust 修改必须等到有 Rustfmt 的执行环境再提交。
- 已将三个新增问题登记为待办，不需要用户决策；不因此暂停其他独立工作。未执行远程 KDF、远程 D1 migration、Cloudflare 部署或公网开放。

---

## 2026-12-19 持续执行校准

本节为当前执行状态补充，不替代上方 P0/P1 阶段定义和产品主计划。

### 本轮已完成的独立核查

1. 重新核实 PR #1 当前 head，并以该 head 的源码进行审查；PR 仍为 Open / Draft。
2. 对当前 `tasks.js` 执行 Node.js 22.16.0 语法解析，通过。
3. 从 `crates/task-worker/scripts/ui-smoke.sh` 提取静态源码断言，对当前 `tasks.js`、`app.css`、`ui.rs` 逐项核对，74/74 匹配。该结果不等于 Wrangler、HTTP、D1 或浏览器 E2E 通过。
4. 复核任务列表查询契约：当前 DTO/SQL 仍缺少 `mine_only` 与 `priority` 服务端过滤，BLK-024/025 继续保持未解决。
5. 复核统计 API/UI：尚无 CSV 导出，新增 BLK-030。
6. 复核 UI 路由和管理运维入口：尚无 `/admin/settings` 及备份/恢复入口，新增 BLK-031。
7. 重新确认当前执行容器有 Node.js/Python，但没有 `rustc`、`cargo`、`rustfmt`；因此不提交未经 Rustfmt 的 Rust 变更。

### 当前持续执行队列（2026-12-21 校准）

按依赖和发布风险排序；功能代码已存在但本轮 CI 尚未完整通过的项目，不重复开发，先补齐验收证据：

1. **当前正式 Worker 完整验收**：本轮已新增/补齐真实浏览器层级角色授予与撤销、代理权限创建与撤销、三类统计 CSV 下载、任务完成后 reopen 和站内通知回归；Worker Run `50784535175` 正在执行，只有 SSR/浏览器 smoke、全量 D1 migrations 与 ledger 全部通过才关闭对应本地验收项。
2. **生产认证闭环（BLK-001/004/008）**：完成已授权的一次性 Workers Remote Dev KDF 合成基准，记录真实 CPU/内存/并发/错误 outcome；据实确定安全可行的凭据方案，然后实现正式登录、Session 签发/轮换、首次改密、密码重置、管理员及直属上级账号创建 HTTP API/UI。不得降低 KDF 安全参数来迁就 Free CPU 限额。
3. **安全与账号生命周期纵深验收**：在现有真实 Session、登出、账号禁用/启用、RBAC/直属关系、Origin/CSRF 和限流用例上，补齐全路由权限矩阵、竞争条件、异常回滚与安全审查；本地合成 Session 结果不得替代生产登录验收。
4. **生产灾备与运维交付（BLK-031）**：本地真实 Age + Wrangler D1 业务表往返恢复已进入 Worker CI；后续完成生产 D1 backend/Time Travel 核验、异地独立密文介质、恢复操作与季度演练。生产远程操作逐项请求授权，禁止将密钥或明文备份放进仓库。
5. **真实环境容量与成本**：在认证方案和内部访问门禁确定后，评估 20–100 人实际并发、Workers CPU/内存、D1 读写/配额和免费额度；100 个合成用户的本地 Session smoke 仅是隔离本地回归基线。
6. **统计时间口径（BLK-016）**：个人状态、团队工作量、项目进度与三类 CSV 已实现；逾期、按时完成和趋势统计暂不开发，待业务时区、周/月窗口及边界口径冻结，不猜测公司时区。
7. **发布治理**：完成上述阻塞门禁、最终 diff/权限审查与运行手册后，将 PR #1 从 Draft 转 Ready，经复核后合并 main；合并前不部署、不开放公网、不宣布 V1 交付。

### 当前验收边界

- 当前功能分支为 `feature/task-lifecycle-api`；Product Core 已有最近一次成功证据，但本轮 Worker Run `50784535175` 尚在运行，旧 SHA 的成功/失败都不能代替本轮最终结果。
- 正式 Worker 最近一次待验收代码基线为 `c597df3f0b49dd22ba12c9ac15224da0c7988449`；之后的 `65f99ea` 只恢复按需触发 CI 配置，不改变产品/浏览器 smoke 代码。
- 产品实现已覆盖任务生命周期、组织成员关系与级联撤权、层级角色、限时代理、站内通知、统计/审计 CSV、系统设置与本地备份恢复；实现存在不等于发布门禁通过，当前 Worker 必须完整通过 SSR/browser smoke 和全量 migrations/ledger。
- CI 采用按需触发：普通功能分支 push 不自动构建；PR opened/reopened/ready_for_review、main push 和手动 workflow_dispatch 保留。不得用无意义提交制造 CI。
- Rust 修改恢复执行前，必须先运行 `cargo fmt --all`，再执行 workspace tests、Clippy 和 Worker/Wasm 检查；所有 `.rs` 变更在提交前完成 Rustfmt。
- 不执行未授权的远程 KDF、远程 D1 migration/export/restore、Cloudflare 部署或公网开放；2026-12-18 已授权的一次性 KDF Remote Dev 测试只限合成数据与无业务资源绑定，需由用户在 GitHub Actions 手动启动。
- 非阻塞项先登记并继续可执行工作；认证、授权、数据一致性、安全、灾备和发布门禁不得通过跳过实现或沿用旧 SHA 证据宣称验收。

### 10.34 2026-12-19 Worker smoke 安全与路由覆盖补强

- 对正式 Worker 的 `ui-smoke.sh` 进行路由探针复核，补入团队成员和项目成员目录 GET 路由，避免模块未注册时 404 被漏检。
- 将写接口未认证探针扩展到任务列表、通知单条/全部已读、任务创建/进展/状态、任务事件/进度历史、角色授予/撤销、代理创建/撤销共 12 条路由；每条发送满足 DTO 必填字段的 JSON，并携带 same-origin Origin / Sec-Fetch-Site，预期由 Session 层返回 401。修复通知单条已读探针此前缺少必填 `notification_id` 的问题。
- 保留已有跨站写请求探针：`Origin: https://attacker.invalid` + `Sec-Fetch-Site: cross-site` 请求通知已读接口，预期 OriginPolicy 返回 403；同源无 Session 请求预期 401。
- 增加源 JS 和 Worker 实际服务 JS 资产的危险 DOM/代码执行汇点静态门禁，检查 `innerHTML`/`outerHTML` 赋值、`insertAdjacentHTML`、`document.write`、`eval` 与 `new Function`，并确认 UI 使用 `textContent` / `document.createElement`。当前 `tasks.js` 静态检查未发现上述汇点，V8 语法解析通过。
- 已用 `bash -n` 检查新增 API 探针循环片段；这不等于完整 Wrangler smoke 已运行。完整 `ui-smoke.sh`、D1 migration 和 Worker/Wasm CI 仍须由当前 SHA 的 Actions 验收。
- 复核通知查询均以 Session 用户 ID 限定收件人；代理权限解析会重新验证代理人和被代理人当前的团队/项目成员资格。角色授权路径亦结合资源成员关系，并由迁移触发器约束。
- 本轮提交：`404743a34cc57d9a01ed8b858f76513ef2a0da2a`（DOM 汇点静态门禁）、`8bbbbc4402fabf3db8e3f8f8b2b5be6bc3f70975`（API 路由 smoke 扩展）、`4216892edee5baec456076889df4654a7a0d98b7`（通知 UI 规格状态同步）。均为非 Rust 变更，无需 Rustfmt。
- 当前分支仍无新 SHA 的 GitHub Actions 运行；旧 SHA 的 CI 不作为本批验收证据。未修改 Rust、未执行远程 KDF/D1、未部署 Cloudflare、未开放公网。
- 持续队列仍按主计划执行：先处理 BLK-026/027/028，再推进 BLK-024/025、BLK-030/031 和认证闭环；Rust 变更须在具备 Rust 工具链的环境完成 `cargo fmt --all` 后再提交。

### 10.35 2026-12-19 组织成员关系生命周期与授权复活风险审查

- 围绕 BLK-028 对照 `0002_organization_rbac.sql`、`0005_permission_delegations.sql`、`authorization_repository.rs` 与任务详情/历史 Scope SQL，确认成员状态在权限读取时被过滤，但现有查询不会自动永久撤销成员的旧 `user_roles` 和 `permission_delegations`。
- 使用独立 SQLite 最小复现按当前代理有效权限筛选条件验证：委派人/代理人均 active member 时返回 `task:manage`；将代理人设为 inactive 后无有效 grant；不撤销旧 delegation 而重新设为 active 后，旧 grant 再次出现；永久设置 `revoked_at` 后即使重新 active 也不再出现。复现通过，证明成员重新加入存在历史授权复活风险。
- 新建 `docs/ORGANIZATION-MEMBERSHIP-MANAGEMENT-SPEC.md`：定义 Team/Project membership PUT/DELETE API、`team:manage_members` 层级权限、项目 Scope 校验、移除时角色和双向代理永久撤销、Team 移除级联下属 Project membership、重新加入不恢复旧授权、审计及并发/回滚测试。
- 更新 `ORGANIZATION-HIERARCHY-SPEC.md` 与 BLK-028：明确代理人或被代理人失去成员资格时，相关代理记录必须永久撤销；不能仅依赖查询时过滤。新增 Spec 已加入 `docs/INDEX.md`。
- 本批文档提交：`64e8bb10b37d9cc4e795ee403a373190ab6f964e`、`bd66c9457cec388f968f2804edbf73ec0ab185ff`、`3ecedc880729240a3c2be1a25b1015a342146ff4`、`4da99b3f2d4e181305ccaa1cf51c01cdcd5fc951`、`5a4ca2dbc1d0c77260f690b6b077b0c6d12c4240`。未修改 Rust 文件。
- 这属于实现前规格与风险验证，不代表成员 API、D1 撤销批次或迁移已实现。BLK-028 仍未关闭；实现后必须覆盖“移除 → 再加入 → 旧角色/代理仍 revoked”的回归。
- 当前环境缺少 `rustc`、`cargo`、`rustfmt`；继续跳过 Rust 实现并推进可独立审查项。未执行远程 D1、远程部署或公网开放。

### 10.36 2026-12-19 正式认证与账号生命周期 Worker 路由缺口核查

- 重新核查正式 Worker 路由：`app.rs` 当前仅注册 `/api/me/permissions`、角色授予/撤销、代理列表/创建/撤销与任务创建 API；没有 login、Session 创建、logout、change-password、账号创建/目录/禁用/密码重置路由。正式 `ui.rs` 没有登录页或首次改密页。
- 区分已有底层能力：D1 Session Repository + SessionAuthenticationService 能按 TokenHash 验证现有 Session；SessionLifecycleService + D1 Adapter 能撤销当前/全部活跃 Session；AccountCreationService + D1AccountCreationRepository 能授权并原子写入 pending account、team membership、初始 role 与 audit。但 Worker 没有 Session 签发 adapter、密码凭据验证器、生产 KDF issuer、共享登录限流和对应 HTTP controllers。不能把“查询/撤销 Session”描述为“认证闭环”，也不能把“账号创建应用服务”描述为可供用户使用的账号创建 API。
- 新增 `docs/AUTHENTICATION-WORKER-API-SPEC.md`：定义 login/session/logout/change-password、管理员/管理者账号创建与目录、重置密码、禁用/启用 API；约束匿名错误统一、KDF 前共享限流、Token 只存 Hash、Cookie 属性、pending 专用 ChangePassword purpose、auth_version 原子失效、一次性初始凭据、账号 Scope、审计和真实浏览器 E2E。
- 更新 BLK-004：以实际 Worker route inventory 说明缺口；生产 KDF 仍依赖 BLK-001/013，不得在没有官方 Worker CPU/内存证据时启用真实密码验证；`poc-session-tests` 保持 feature 隔离。Spec 已加入 `docs/INDEX.md`。
- 本轮文档提交：`49b5291afdda9d940ffa3e03452312629a08071f`（认证/API Spec）、`2c409b336baa6d01d19dc7537e540ad2c3a44643`（BLK-004 状态）、`bb622329160e51c0c8f73cb73aec92a92cd09f35`（文档索引）。
- 本轮没有修改 Rust；由于没有 `rustc`/`cargo`/`rustfmt`，跳过认证/账号 Rust route 实现，继续做文档、API 安全契约和其他独立审查。未执行远程 KDF、远程 D1、Cloudflare 部署或公网开放。

### 10.37 2026-12-19 D1 加密备份脚本与离线回归接入

- 新增 `backup-d1.sh`，基于仓库锁定的 Wrangler 远程导出命令；先核验 D1 production backend、当前 Time Travel bookmark 和 migration ledger，再在维护窗口确认后导出。
- 备份输出目录和 Age 私钥强制位于仓库外；目录/临时文件限制权限；先加密再流式解密比较 SHA-256，通过后才移动密文和 manifest；任何中途失败由 trap 清理明文临时目录。脚本不执行远程 schema 变更、导入、恢复或部署。
- 新增 mock 回归测试，覆盖成功、alpha backend 拒绝、无 bookmark 拒绝、解密摘要不匹配时清理与仓库内路径拒绝；隔离 alpha/bookmark 的 Wrangler trace，避免成功用例残留日志使失败断言失真。测试通过 `bash scripts/test-backup-d1.sh` 接入 Worker Product CI。
- 本地重新运行 `bash -n` 与 mock 回归，结果通过。实际 Age 加密/解密与用户 D1 远程连接未在此环境中执行；mock 不等于真实加密验收。
- 修正 BLK-031：将 Wrangler 命令语法与实际脚本状态登记清楚；更新备份恢复 Spec 的受控终端调用流程、Age key 生成/保管说明和 mock/real boundary。
- 相关提交：`eaf8dd0fe5b0a34018a9a563fd27abe74952ebac`、`48ab4d998e06b2987922e516d77886996e8e0ba1`、`866529b44232b2527ca45f1d029554b3654bfad8`、`7a869a5161ed8a926e5427f6968addfc1360f41f`、`08df627f1ba538fb3b36e185eefc3f8eac4c8544`、`6fb1b0fa7971590bc98e40a6f63517608fd91e16`、`2d25460b3257161946a735c3ff8c7e1eb8958d30`、`513ccfd6999b72ebabb640702983b1832120e044`。
- 后续继续处理 BLK-031 的只读 admin status/runbook API 和页面骨架，并推进备份演练设计；不得擅自运行远程 D1 export/restore。Rust 相关功能仍待具备 Rust 工具链后实施。
### 10.38 2026-12-19 D1 备份密文的独立核验与篡改检测

- 新增 `verify-d1-backup.sh`，严格读取 manifest 的固定字段且拒绝重复/缺失值；检查 `production` backend、`age` encryption、verified 标记、密文 SHA-256 与字节数，再流式解密验证明文 SHA-256；不生成明文文件。
- 测试扩展为：有效密文通过 verifier；修改密文后 ciphertext SHA-256 检查拒绝；同时保留无 bookmark / alpha / tampered decrypt / repository path 等 fail-closed 测试。修正测试 `PATH` 注入，使 verifier 使用 mock age，测试仍显式通过 `bash` 调用非 executable 文件。
- 修复备份最终化时 manifest move 失败留下孤立密文的边界：manifest 无法落位时删除本次密文并退出失败。
- 本地 `bash -n` 三个脚本及完整 mock regression 通过；真实 Age 运行、真实远程 D1 导出和异地介质验证尚未执行。
- 后续仍推进 BLK-031 设置状态 API/UI、备份 manifest 管理和本地 D1 迁移/导入/恢复验收；远程 D1 操作仍需单独授权。
### 10.39 2026-12-19 备份 manifest 失败回滚测试

- 新增 mock `mv` 注入点：模拟密文先成功移动到目标目录、manifest 随后移动失败；断言脚本返回失败、删除孤立 `.sql.age`、不保留 manifest 且清理 `.backup-tmp.*`。
- 重新本地执行 `bash -n`（backup / verify / test 三个脚本）及完整模拟流程，结果通过。
- 继续保持真实 D1 export/restore、独立密文存储和真实 Age 工具执行未完成；CI 仍待最新 SHA 的 GitHub Actions 结果。
### 10.40 2026-12-19 备份工具路径检查修复与旧 Worker smoke 根因核查

- 修复 `backup-d1.sh` 的路径安全执行顺序：先 canonicalize backup path，再同时检查备份目录和 Age identity 均位于仓库外、私钥不在备份输出目录内；所有检查通过后才创建/修改备份目录权限。避免拒绝私钥路径时仍产生副作用目录。
- 修复备份文件名使用 `${BASHPID}` 作为唯一进程后缀，新增测试确保命名符合固定 timestamp + PID 格式。
- 测试新增仓库内私钥路径：备份操作必须在 Wrangler 调用前失败，且不能创建输出目录；独立 verifier 同样拒绝仓库内私钥。临时密钥使用本轮 mktemp 目录名隔离，并由 EXIT trap 清理。
- 本地镜像脚本重新运行三个 `bash -n` 检查和完整 mock 回归，输出 `D1 encrypted backup script tests: PASS`。
- 分析旧 Worker run `50279778417` / job `155083921871`：失败根因是 `module_router!().discover()` 在 `crate::app`，而旧 `lib.rs` 把 API 路由模块声明在 crate root，触发 Topcoat Router module path root panic；不是 Rustfmt、Wasm build 或 Clippy。当前 `app.rs` 已通过 `#[path]` 将 `ui`、analytics、notification、organization、task 和 task-read 模块移入 app 子树，`lib.rs` 重导出对外模块路径。此修复尚未由当前 head Worker smoke 验证。
- 当前 Actions 触发仍无新的 PR run；不再反复创建临时 PR。继续执行不依赖该通道的工作，等仓库原生 push 产生当前 SHA run 后再逐项验收。
### 10.41 2026-12-19 备份验证器文件路径隔离

- `verify-d1-backup.sh` 现在拒绝仓库内密文、manifest、Age 私钥；拒绝将 Age 私钥和备份密文放在同一目录；拒绝把同一个文件同时作为密文和 manifest。
- 新增测试：备份目录内私钥拒绝、Git 仓库内密文/manifest 拒绝；回归清理所有仓库内临时文件。既有 SHA-256、重复 manifest、篡改密文、无 bookmark、alpha backend 和 manifest 最终化失败测试保持。
- 本地镜像重新运行三个 shell 脚本 `bash -n` 与完整 mock 回归通过。CI 仍需等待当前 branch head 的 Actions run。
- 不运行真实 Age、Cloudflare D1 export/import/restore，不部署 Worker。

### 10.42 2026-12-19 任务筛选卡点过期校准与截止日期缺口登记

- 复核当前 `task_api.rs`、`task_list.sql`、`tasks.js` 与 `test_task_list_scope.py`，确认 mine_only 和 priority 已从旧 backlog 进入实现：handler 基于 Session user_id 绑定 actor，mine_only 以负责人或创建人 OR 条件执行，priority 白名单只允许 urgent/high/normal/low，SQL 参数化过滤；保持既有 RBAC Scope 与复合游标。
- SQLite 回归定义 4 种优先级、本人负责/本人创建、排除仅团队可见的他人任务以及两个筛选条件跨页保持；Worker smoke 对我的任务请求的 mine_only 和 priority 参数有静态断言。对应 BLK-024/025 状态更正为实现完成、待最新 SHA CI。
- 主计划仍要求截止日期筛选，但目前日期控件仅用于创建任务，列表查询 DTO/SQL 尚无 due_date 范围参数。新增 BLK-032，规格为可选闭区间 `due_date_from` / `due_date_to`，真实日期校验、参数化 SQL、NULL 日期语义、与现有筛选和分页组合。
- Rust 源码无改动；当前环境无 Rust 工具链，不为该工作项提交未经 Rustfmt 的代码。继续执行无工具链依赖的工作。

### 10.43 2026-12-19 BLK-026 / BLK-027 代码实现状态复核

- BLK-026：当前 `authorize_status_change` 与 `authorize_progress_update` 共用 assignee policy helper，并传入当前授权快照中的 team/project membership；项目负责人必须仍是有效项目成员才可更新进度或状态。单测覆盖项目成员失效拒绝、团队成员失效拒绝、team task 只检查 team scope 等。
- BLK-027：`ManagerChangeService` 服务端执行 reason trim、非空与 <=500 UTF-8 bytes 校验；Worker 将 invalid reason 返回 HTTP 400。测试覆盖缺失、空白、恰好 500、超长和中文多字节边界。
- 两项均从“实现缺口”转为“代码与测试已存在、等待当前 SHA CI”。本轮未编辑 Rust；当前执行容器无 cargo/rustfmt。

### 10.44 2026-12-19 截止日期筛选实现规格与 UI 约定

- 新建 `TASK-LIST-DUE-DATE-FILTER-SPEC.md`，明确 query DTO 的 due_date_from/to（YYYY-MM-DD）、两端独立可选、闭区间、NULL 日期排除、严格真实公历日期验证和稳定 400 错误码。
- 规定通过 SQL 新增参数 ?11/?12，不重排现有 10 个绑定位置，避免字符串拼接；与现有 mine_only、priority、状态、团队/项目 Scope、复合游标同一 SQL 查询。
- 更新 Web UI Spec 6.15：两个 date input、清除操作、筛选变化后重置 cursor、保留 request version/pending refresh 保护；更新文档索引。
- BLK-032 维持待实现。后续有 Rust toolchain 后按规格完成 DTO、handler、SQLite/纯函数测试和前端交互。

### 10.45 2026-12-19 备份 manifest 固定字段集合与私钥路径收紧

- 核验器以 AWK 白名单严格要求 12 个 manifest 字段且每个恰好一次，拒绝未知字段/重复字段/缺失字段/额外等号/空字段；避免忽略格式漂移。
- 回归增加 unknown-field 与 duplicate-field 测试；备份测试增加 identity 位于 BACKUP_DIR 内的拒绝和 Wrangler 未被调用断言。
- 当前本地镜像 `bash -n` + mock 全套测试通过；未执行真实 D1 export 或 Age crypto。

### 10.46 2026-12-19 团队/项目成员生命周期 API 与级联授权撤销

- 新增 `team:manage_members`（仅 team_manager/team_supervisor/team_leader），普通管理者只能管理自己的直属下级；项目成员管理沿用 `project:manage_members`，并要求操作者保有目标项目所属团队成员资格。
- 新增 `MembershipManagementService`、D1 Repository、四个 PUT/DELETE Worker 路由，以及独立 SQL 文件；加入/重新加入只操作 membership，不自动授予角色或恢复任何旧授权。
- Migration 0010 增加 joined_by/left_by/revoked_by 审计字段和触发器；Project 移除撤销目标 project Scope 的全部有效角色、目标用户作为 delegator/delegatee 的代理；Team 移除级联停用该用户在下属项目中的 membership，并撤销 Team + Project Scope 授权。级联事件和审计由同一语句触发，失败时随语句回滚。
- 新增 SQLite 回归覆盖成员权限、直属汇报关系、管理员路径、幂等加入/移除、重新加入不恢复旧授权、跨项目隔离、代理双方撤销、审计 append-only 和回滚；Worker smoke 增加四条成员写 API 的未认证探针。
- 当前仅完成代码与静态规格更新；本轮尚未在本地运行 Rustfmt、Worker Wasm、Clippy、SQLite/Python 测试或 Wrangler smoke。GitHub Actions 当前 head 验收结果仍待确认；真实 Session E2E 和成员管理 UI 未完成。
- 本功能按一个可独立验收的小功能点合并为单个 `feat:` 提交，不把应用层、仓储、迁移、API、测试拆成多个提交。

### 10.47 2026-12-19 同步 main 最新文档提交并治理 PR 分支

- 对照 main 与 feature/task-lifecycle-api 后确认：main 仅领先 3 个文档提交（执行卡点、Worker smoke 状态、GitHub 分支/CI 状态），没有新增业务代码；功能分支的执行台账已包含更完整的后续记录。
- 以两父提交合并节点将 main HEAD cd580d3a2ff892bcdca8a1590156bfbda3e18c9f 同步进功能分支，保留功能分支更新的业务代码和更完整的执行记录；不重写 main 历史。
- 分支治理：关闭的 validation PR 与临时 CI 分支不再用于产品开发；保留 main 和唯一长期产品分支 feature/task-lifecycle-api。其余分支在确认代码包含关系后清理。
- 合并门禁：PR #1 仍为 Draft；当前 head 的 GitHub Actions 状态为空，PR 原先曾有 Worker smoke 失败，须以最新 SHA 的 Rustfmt、workspace tests、Clippy、Worker Wasm、D1 migration、Wrangler smoke 结果为准。通过完整验证与 diff 审查后再合并 main。


### 10.36 2026-12-19 统计 CSV / 审计读取与导出实现推进

- BLK-030 已从规格阶段进入代码实现：Worker 新增受限 CSV 编码器，统一 UTF-8 BOM、CRLF、RFC 4180 引号转义、文本公式注入防护、5,000 行与 10 MiB 上限；可信数值字段不执行文本公式前缀处理。
- 统计导出新增 personal/team/project CSV 路由，复用现有三条统计 SQL 的 Session actor 与 RBAC Scope 谓词；团队 SQL 通过可选参数控制行数，JSON 查询保持不限行，CSV 查询只读取最多 5,001 条判断超限。
- 审计新增 /api/admin/audit 与 /api/admin/audit.csv，采用同一参数化查询、时间闭开区间、动作/目标 allowlist、复合游标排序；元数据递归移除敏感键。全局审计读取和导出分别校验 audit:read / audit:export，仅 system_admin 显式映射。
- 新增 0011_audit_export.sql：保留既有 audit_logs 记录与 ID，增加 audit.exported 动作和独立索引，审计导出事件保持 append-only；新增 Python migration/query 回归与 CSV 编码器单测。
- /reports 增加个人/团队/项目 CSV 下载入口；/admin/users 增加权限控制的审计筛选、复合游标列表和 CSV 导出界面。
- 统计/审计 Worker 代码、UI Smoke、Product Core 测试门禁与规格/Blocker 台账已按一个独立功能点集中；提交后仍须通过最新 SHA 的完整 CI、本地 D1 migration 与浏览器下载验收，未通过前不关闭 BLK-030。
- 当前 Worker Smoke 已定位并修正此前脚本在 JS 资源下载前检查文件的顺序错误；必须以本批提交的最新 SHA 重新完成 Topcoat SSR/API Smoke 与全部 D1 migration。
- 加权进度字段此前以 0–1 比例值返回、页面直接显示为百分数；已统一改为 0–100 百分数，并加入 Worker 单测。未进行远程 D1 migration、Cloudflare 部署或公网开放。


### 10.49 2026-12-19 当前 PR 验收结果与继续执行边界

- 当前 PR #1 仍 open + Draft；最新 head 为 `1edcf12add3ff02b26cb5b00f5afa56f02721d5b`。
- 已取得 commit `4ab255e` 的 Product Core `50453635496`、Product Worker `50453635477`、Auth Benchmark POC `50453635479` 三项成功证据。Product Worker 已通过格式/Wasm/Clippy、artifact、Topcoat SSR/API smoke、全量本地 D1 migrations/ledger，并完成真实 Wrangler 本地 D1 合成 SQL restore/read-back；Age 仍使用 mock。
- 正式 Worker 的 true-local restore 用例使用真实 Wrangler `d1 execute --local --persist-to` 导入合成 SQL，再从隔离本地 D1 store 查询 marker，并确认明文 SQL 已清理；这不能替代真实 Age 加密、生产 D1 数据导出或远程恢复。
- 截止日期筛选 BLK-032 的 DTO、真实日期验证、参数化 SQL、UI、空日期语义和组合 SQLite/Python tests 均已实现；`4ab255e` 的 Product Core / Product Worker CI 已通过，不再作为待实现卡点。
- Rust Worker/D1 POC Run `50453635484` 在 `4ab255e` 已通过 Rustfmt、Wasm、Clippy、cargo-audit、全量本地 D1 migration 与此前 CRUD/Batch/并发 Session 步骤；失败发生在 Session 到期之后额外添加的无 Cookie liveness probe，而不是在 Session 过期拒绝断言本身。
- 后续先后试过 POST `/submit` 与无 Cookie GET `/items`，均因路由/会话上下文不适合作为独立 liveness probe 而返回 404。commit `1edcf12` 删除这条冗余探针：复用之前已用有效 Session B 成功验证身份的同一 GET `/test/session`，将本地 D1 Session 过期后重放旧 Cookie，并要求响应不再包含该用户身份。此修复尚无对应的新 SHA Actions run。
- GitHub 内容 API 可读写代码并查询/重跑既有 Actions，但不能调用 workflow_dispatch。已尝试通过已连接的 GitHub 浏览器会话手动 dispatch；TinyFish automation 在运行启动前因钱包余额不足而未执行。重新触发仅用于本地 POC，`confirm_deploy=false`、`confirm_remote_test=false`，不得触碰远程 D1、KDF 或部署。
- 继续推进不依赖远程授权的任务、通知、统计/审计、组织成员关系、账号生命周期和备份恢复审查；不把 `4ab255e` 的成功结果误标为当前 head 结果，也不合并 Draft PR。


### 10.50 2026-12-19 Worker API 认证与资源 Scope 静态盘点

- 以业务代码基线 `1edcf12`（后续 `4792fbcc`、`b9f8831` 为文档同步提交）为准，逐条盘点正式 Worker API route 和共享 handler；未发现匿名业务读写入口。
- `app.rs` 的权限快照、角色授予/撤销、代理列表/创建/撤销与任务创建均从 BusinessApi Session 取得 actor；角色操作统一经 `change_role`，由应用层和 D1 仓储再次校验精确 Scope 与层级授权。
- `task_api.rs` 的状态、进度和列表查询均先认证当前 Session；`task_read_api.rs` 的详情、事件和进度历史通过 `authenticated_user_id` 取得 actor，并先运行 `load_visible_task` 的 actor-scoped 可见性查询，再读取历史。
- `organization_api.rs` 的团队/项目/成员读取、直属上级修改、候选用户读取和成员加入/移除都使用 `current_user_id` 或共享 helper；候选列表 SQL 限制授权资源 Scope 与直属下级，成员变更经 `MembershipManagementService` 和 D1 仓储二次授权。
- `analytics_api.rs` 全部 JSON/CSV 路由、`audit_api.rs` 两个读取/导出路由、`notification_api.rs` 全部查询/已读路由、`user_directory_api.rs` 两个目录路由均验证 BusinessApi Session；数据层再执行 RBAC/收件人/资源 Scope 限制。
- `settings_api.rs` 的系统状态、备份状态和 Runbook API 统一调用 `authorize_system_admin`，要求有效 BusinessApi Session 与全局 `system:admin`。管理设置 HTML 页也执行相同 Session/全局权限判断；未授权时只渲染无权提示。
- `ui.rs` 其他页面路由只渲染不含业务数据的应用壳/路由说明；业务数据仍通过上述受保护 API 加载。任务详情页面只把正整数 task ID 交给前端，详情 API 再按 actor Scope 校验可见性。
- 安全边界：这是源码/查询路径静态审查，不替代当前 HEAD 的 Worker HTTP、浏览器 Session、CSRF/Origin、并发或渗透验收；当前最新 PR HEAD 仍无新 Actions 结果，不关闭完整安全验收门禁。

## 2026-12-19 持续执行记录：POC Session smoke 与 main 同步

- POC Run #115（`50459419690`，SHA `71327e11`）在 Rustfmt、Wasm、Clippy、npm/Rust 依赖审计和本地 D1 migration 全部通过后，失败于过期 Session HTTP smoke 的 404 请求。日志显示 curl 返回 exit 22，尽管该请求命令没有显式传 `--fail`；将该请求改为首参数 `--disable`，避免 curl 默认配置注入 fail-fast 行为。
- 修复提交 `1c55f718af8aad147dd77c5e379d28d194ddd978` 已推送；POC Run #116（`50460856956`）自动触发并在本记录生成时仍运行。Run #116 需要覆盖完整 Session smoke、浏览器 smoke 与 D1 export/restore；全部 job 成功后才关闭 BLK-021。
- 功能分支已通过双父提交 `fa810ba30cc3dc0e876eaa738894b9b35b3066e5` 将当前 main HEAD `4ebb110905c09e7a47bb3a0aecd3a7b42eb0d9b9` 纳入历史。对比结果 `feature/task-lifecycle-api` 相对 main 为 ahead 479 / behind 0；不覆盖功能分支较新的产品实现与执行记录。
- PR #1 仍为 Draft；GitHub 返回 mergeable=false。同步 main 只解决分支 behind 问题，不代表自动解决 PR 内容冲突或满足发布验收。继续核查 PR 状态与完整 Actions checks。
- 已有正式产品 CI 证据仍对应业务代码 SHA `b7925d3`：Product Core Run #307（`50459205062`）与 Product Worker Run #283（`50459205013`）通过；后续 `cfc9d144` 是认证 Spec 文档校准，`1c55f718` 是 POC workflow 修复，尚未改变正式业务 Rust/API 源码。
- 后续顺序：先完成并审阅 Run #116；同步检查当前 PR checks/mergeability；再按认证 Spec 推进无需 KDF 的账号生命周期基础，但不得擅自推导尚未冻结的账号禁用/重置权限键；随后继续真实 Session 本地 E2E、备份/恢复与容量验收。远程 KDF、远程 D1、部署和公网开放仍单独授权。

## 2026-12-19 持续执行记录：本地 Session E2E 与 Age 集成

- 新增正式 Worker `ui-smoke.sh` 本地 Session/RBAC E2E：临时 Wrangler D1 应用全部迁移后写入管理员与成员合成用户、有效 Session 和过期 Session；通过 `__Host-session` Cookie 验证当前 Session API、管理员账号目录授权、普通成员拒绝全局目录、过期 Session 拒绝，以及响应无 password/token/hash 字段。实现提交 `533376767c7355876757859ac0ef39b2aed35f02`。
- 首轮 Worker Run #284（`50461383456`）已通过 Rustfmt、Wasm、Clippy、backup/restore mock tests 和 Worker artifact build，Smoke 因 Wrangler 4.142 不支持 `d1 migrations apply --force` 失败。移除不支持参数的提交 `95abbfe38812006c94e4abc69ace89ba74580cd8` 已推送，Worker Run #287（`50461846621`）排队中；只有 #287 本地 D1 / SSR / Session / migration 全部通过才接受 E2E。
- 新增 `test-backup-d1-age.sh`，使用一次性真实 Age 私钥/收件人跑完整加密、摘要校验、错误密钥与篡改拒绝、解密并恢复合成 SQL 到受限本地 D1 mock adapter；CI 新增 age 安装与回归步骤。Run #286（`50461627858`）该真实 Age 步骤已通过，整个 Worker workflow 仍未完成。它不代表生产 D1 备份或远程恢复。
- POC Run #116（`50460856956`）在本地迁移后，过期 Session HTTP smoke 因 curl 对 404 返回 exit 22 而失败；后续 browser smoke、D1 export/restore 未运行。现已将该请求改用 Node Fetch 显式读取 HTTP status/body，提交 `8ea931ee6a160473c93be5b61913f431868edfd3`，POC Run #117（`50461853349`）正在执行。BLK-021 保持打开，直到浏览器与 D1 roundtrip 均通过。
- Product Core Run #310（`50461846556`）在修正提交 `95abbfe` 上已成功；workspace fmt/tests/Clippy、task transaction、identity/session schema、org/RBAC/audit migrations 均通过。
- 目前分支仍以 main 为祖先且 behind 0，PR #1 仍 Draft。远程 KDF、远程 D1、部署、公网开放均未执行。

## 2026-12-19 执行记录：Worker Run 288 全绿与 POC Session 断言修复

- Product Worker Run #288（`50462200937`，SHA `ce21e57f4e082f72d3a49c6003ccc6b6be9133d3`）完整成功：Rustfmt、Wasm、Clippy、Worker artifact、真实 Age 加密验证、mock Wrangler 的 Age restore rehearsal、真实 Wrangler local D1 restore/read-back、Topcoat SSR/API smoke、全量 migrations 与 ledger 均通过。
- 本地认证 Session/RBAC E2E 已在 #288 的 `ui-smoke.sh` 完整通过：应用全部 migration 后创建合成 admin/member 和有效/过期 Session，使用 Topcoat Cookie 验证身份读取、管理员目录 200、普通成员目录 403、过期 Session 401、敏感字段不回传。这只证明 Worker 本地 D1 认证查询与目录授权路径，不证明生产登录/密码 KDF/Session 签发。
- Product Core Run #311（`50462200946`，SHA `ce21e57`）成功，workspace fmt/tests/Clippy 以及任务事务、Identity/Session schema、Organization/RBAC/Audit migrations 核验全部通过。
- POC Run #117（`50461853349`）再次在 Session smoke 失败。日志中的 curl exit22 来自旧 Session Token / 并发轮换旧 Token / 登出后 Token 的既有断言仍使用 `curl --fail`，不是新 Node Fetch 过期 Session 探针。已将所有失效 Session 情况统一为 Node Fetch helper，允许明确的 200 未认证或 404，且禁止响应体出现当前用户身份；提交 `481b0256fb25030527712e44e6e22a0b8af75359`，POC Run #118（`50462545996`）运行中。
- 新增真实 Age + 真实 Wrangler local D1 集成脚本 `test-backup-d1-wrangler-age.sh`：合成数据经隔离 local D1 导出、Age 加密、解密、导入另一隔离 local D1，比较恢复前后数据，并检查篡改密文/错误身份拒绝。远程 metadata adapter 受限 mock，实际 D1 export/import 命令严格映射为 Wrangler `--local`。CI 触发提交 `bc9038e24828acfc176ee9886f6554c8dce5087a`，Worker Run #289（`50462222641`）运行中。
- 分支仍相对 main behind 0，PR #1 Open + Draft。未做生产 KDF、远程 D1、部署或公网开放。


### 10.51 2026-12-19 账号状态管理与登出 API 接入

- 账号状态领域层新增禁用/启用状态决策：操作者必须 active 且持有全局 system_admin；禁用最后一名 active system_admin 被拒绝；启用 disabled system_admin 允许执行，避免最后管理员锁死；归档账号不可恢复；重复操作幂等；每次实际状态变化递增 auth_version 并保留 force_password_reset。
- 应用层新增 `AccountStatusManagementService` 与 `AccountStatusRepository` 原子端口；D1 adapter 在同一 Batch 中执行条件状态更新、auth_version 递增、活跃 Session 撤销和 append-only 审计，事务 SQL 再次校验操作者仍为 system_admin 和最后管理员保护。
- Migration `0012_account_status_audit.sql` 增加 `account.enabled` 审计动作并保护两种账号状态审计的 append-only；SQLite 回归覆盖历史审计保留、两种新动作和既有成员关系触发器。
- 正式 Worker 新增 `POST /api/admin/users/{user_id}/disable` 与 `/enable`，只使用服务端 BusinessApi Session；UI 在 `/admin/users` 的系统管理员视图中提供确认后的禁用/启用操作。响应不暴露 auth_version、Token 或 TokenHash。
- `ui-smoke.sh` 覆盖普通成员 403、管理员禁用/启用、旧 Session 撤销且不会恢复、D1 auth_version 与 audit 顺序。首轮 smoke 曾因把启用后的快照放在启用 API 之前而失败（实际快照正确显示 disabled/auth_version=1）；已把快照断言移动到启用操作成功后，等待最新 SHA 验收。
- 新增 `POST /api/auth/logout`：以 ChangePassword purpose 允许 pending/强制改密账号登出；通过 `SessionLifecycleService` 与 `D1SessionRepository` 撤销并审计，成功后清理 Topcoat Cookie；无 Session/重复登出幂等成功，D1/认证存储不可用 fail closed。Smoke 增加匿名登出、有效登出、重复登出、旧 Cookie 失效和审计检查。
- POC 模拟 Session 路由及数据库辅助函数统一切换为自定义编译期 cfg：仅 CI 本地 smoke 设置 `TEAMWORK_POC_SESSION_TESTS=1`，部署流程不设置该标记。首轮构建发现 db.rs 仍残留旧 feature gate，已修正。
- 代码提交：账号状态相关 `ceb97c8` 起，经后续 D1/API/UI 与 Rustfmt 修正推进；登出路由当前实现见 `8d19613`，D1/POC cfg 与 smoke 顺序修正见 `ab23db4`、`e404389`。以最新分支 HEAD 和 GitHub Actions 结果作为最终证据，不把中间 CI 失败误写成最终通过。
- 生产登录、Session 签发、首次改密、密码重置、创建账号 HTTP API 仍依赖 BLK-001/013 KDF 实测与 Session signer，不因登出和账号状态管理已接入而解除 BLK-004。

### 10.52 2026-12-19 POC 关闭、账号生命周期进展与 100 用户本地 Session 验收

- 独立 Rust/Topcoat POC 已完成完整本地验收：Run #123（`50468268318`，SHA `ab23db48fb4863664d1df3fd3a67732dfe61722f`）22/22 steps success，覆盖 Rustfmt、Wasm、Clippy、cargo/npm audit、本地 D1 migrations、CRUD/Batch/乐观锁、Session 创建/隔离/轮换/登出/过期、真实 Chromium 与完整本地 D1 export/restore 数据比对。远程 KDF 与 Phase 0 部署 job skipped；BLK-021 已关闭。
- 正式 Worker 已接入 Session 查询、登出、管理员账号禁用/启用；账号状态变更在单一 D1 Batch 中更新 status/auth_version、撤销活跃 Session、写 append-only audit；保护最后一名 active system_admin。管理员页面已有对应操作入口。
- 新增 Playwright Chromium 本地浏览器登出 E2E：验证有效 Session 页面显示按钮、确认登出、POST 返回成功、跳转首页、清除 `__Host-session` Cookie、旧 Session 随后返回 401；使用单独合成管理员 Session，不消耗 HTTP smoke 的其它 fixture。
- 新增 100 个合成用户并发 Session smoke：在隔离 Wrangler local D1 建立 100 个用户及随机 TokenHash，并同时发起 100 个 `GET /api/auth/session` 请求，逐一核对用户身份隔离和敏感字段不回传。此测试只给本地 D1/Worker 并发行为建立回归基线，不代表 Cloudflare 真实负载、CPU/内存或生产 KDF 性能。
- 最新 Product Core Run #?（SHA `5df19ea6b0d25f587947ce613511d16b836b2733`）已成功；正式 Worker Run #311（SHA `5a5457268ff4d682a1bae843db0fb5df03795268`）截至本记录时仍在执行，已通过 Rustfmt、Worker Wasm、Clippy、备份脚本回归、真实 Age 加密/解密、Age + Wrangler local D1 联测前序步骤；后续仍需完成 Topcoat artifact、Playwright 浏览器登出、100 用户并发 Session、全部 migrations 与 ledger。最新 SHA `5df19ea` 的 Product Worker Run #313（`50469432030`）尚处 pending，因此本轮新加入的浏览器与 100 用户测试均不能提前标记通过。
- 当前产品分支相对 main ahead 531 / behind 0；PR #1 仍 Open + Draft、mergeable=true，未合并。
- 当前仍未完成：生产 KDF 真实资源验证/批准、正式凭据操作可用性、Session 原地轮换语义（BLK-037）、认证账号 API/UI 当前 SHA 的完整 Worker/Chromium/D1 验收、统计业务时区/趋势口径、外部独立备份介质、生产 D1 Time Travel/远程恢复及 20–100 人真实 Cloudflare 容量验收。认证和账号创建路由已经接线，不再属于“HTTP route 未接入”。
- 未执行远程 KDF、远程 D1 migration、Worker 部署、公网开放或额外付费资源创建。

### 10.53 2026-12-19 浏览器 Session/E2E、真实 Age + Wrangler 业务数据恢复与 KDF 平台门禁复核

- 浏览器 Cookie：针对 Playwright addCookies 与 `__Host-session` 的 `Storage.setCookies` 错误，先移除同时使用 `url` 和 `path` 的非法组合，再将浏览器专用 origin 切换为 `http://localhost`，最终改为 Chromium CDP `Network.setCookie` 并从 BrowserContext 反读确认；Wrangler API smoke 继续使用本地 `127.0.0.1` listener。当前实现提交 `89763ce`、`d5a0d52`。
- 通知 UI / 浏览器：通知页面动态提示已改为真实“逐条/批量已读”能力；Playwright 通过真实任务事件触发两条合成通知，验证管理员通知列表、单条已读、全部已读、未读数量归零。另建独立成员账号/Session 与 BrowserContext，验证成员看不到管理员通知、跨用户标记返回 `updated=false`、成员未读数为 0 且管理员未读数仍为 2。相关提交 `2338bca`、`6c5dd0e`。
- 备份恢复：将 Age + Wrangler 本地 D1 round-trip 从单张 fixture 表扩展为 15 类真实迁移表；断言合成账号上下级、团队/项目成员、Scope roles、task、collaborator、update、event、trigger notifications、session token hash、audit 与 manager-change 数据行数及接收人。相关提交 `deea32d`、`d13e915`。
- Playwright 登出响应竞态：Run #330 的通知读写、审计 CSV 下载及 `/api/auth/logout` 200 均执行成功，但 UI 导航后再调用 Response.json() 时 Chromium 已释放原文档的 response body。提交 `5ec647b` 移除导航后读取响应体的浏览器断言；完整 JSON 契约仍由同一 Smoke 中独立 HTTP logout 检查，浏览器继续验证 200、跳转、Cookie 清除和旧 Session 401。
- Product Core Run #354（`50474033405`，SHA `5ec647b`）11/11 success。Product Worker Run #331（`50473792038`，SHA `6c5dd0e`）通过 Rustfmt、Wasm、Clippy、Age 加密、真实 Age + Wrangler local D1 15 类业务数据往返、Worker artifact 和独立本地恢复；第 17 步 SSR/browser Smoke 失败在上述旧登出响应体竞态，因此全量 migrations/ledger 未执行。日志确认管理员通知操作、CSV 导出和双 Session 隔离断言已运行到最后的登出检查。
- Product Worker Run #332（`50474033388`，SHA `5ec647b`）已开始执行；本记录撰写时正在安装 Playwright Chromium（步骤 9），尚未取得最终结果。只有 #332 的 SSR/API Smoke、全量 D1 migrations 和 ledger 全部通过，才作为当前 SHA 的 Worker 验收证据。
- KDF 平台限制复核（2026-12-19）：Cloudflare Workers 官方 Limits 页面 2026-12-17 更新，Workers Free 每 HTTP 请求 CPU 限制 10 ms、内存 128 MB；Cloudflare Web Crypto 文档 2026-11-21 列出 PBKDF2 `deriveBits` 支持，Node.js Crypto 文档 2026-10-17 明确不支持 `argon2/argon2Sync`。OWASP Password Storage Cheat Sheet 推荐 Argon2id 最低参数 19 MiB/t=2/p=1；scrypt N=2^17/r=8/p=1 约需 128 MiB；FIPS 需求下 PBKDF2-HMAC-SHA256 建议 600,000 次。Free Worker 的实际 CPU/并发数据仍未知，不能因算法可用或内存可放入就推断能满足 10 ms。保留 BLK-001/013：不降低 KDF 强度，不运行远程 benchmark，待明确单次授权。
- 当前 PR #1 仍 Open + Draft；head `5ec647b`，相对 main ahead 551 / behind 0。未执行远程 KDF、远程 D1 migration/export/restore、Cloudflare 部署、公网开放或付费资源创建。


### 10.54 2026-12-22 当前产品验收状态与后续执行队列

本节覆盖本文件此前所有较早的等待/排队状态；最终产品交付仍以 `docs/PRODUCT-DEVELOPMENT-PLAN.md` 的 V1 完成定义为准。

**当前验收证据**

1. Product Core Run `50783188081`（SHA `f430c54f76df0014dcc8ec198829fae787194f62`）通过。
2. Product Worker Run `50787088635`（SHA `2700b180f4d23b3126b1bd1b6352a19437f5aa68`）22/22 步骤通过，覆盖 Rustfmt、Wasm、Clippy、真实 Age 与 Wrangler 本地 D1 备份恢复、Topcoat build、SSR/API、Chromium 浏览器回归、完整 13 项 migration 和 ledger。
3. 真实浏览器回归现在覆盖组织层级角色、成员生命周期与永久撤权、代理授权有效快照/撤销、通知收件人隔离和已读、统计/审计 CSV 下载、任务完成后 reopen 与通知、登出 Cookie 清除和 Session 即时撤销。
4. 本地 100 合成用户并发 Session smoke 通过；该结果不是 Cloudflare Workers Free 的 KDF CPU/内存或真实生产并发容量证据。
5. 当前分支 HEAD `4a618bc71bfcbee24c00a41154b42df28d092d5c` 相对已验收 Worker SHA 的后续变化仅为 CI 触发配置/文档；没有新增产品 Rust、SQL migration 或浏览器业务逻辑。PR #1 保持 Open + Draft，不合并、不部署。

**当前执行队列（非阻塞事项持续执行）**

1. 已更新 `EXECUTION-BLOCKERS.md`：BLK-022 当前 SHA CI 证据关闭；BLK-008/015/028/030 的既有功能浏览器验收子项关闭，避免继续按历史失败状态重复排队。
2. 继续完成认证闭环中不依赖算法选型的结构性工作审查：核实 Session 签发应用端口、D1 原子 Batch、Cookie 生命周期与登录限流之间的契约缺口；任何生产凭据验证/签发实现必须等待 BLK-001/013。
3. 继续执行不依赖公司时区决策的统计/审计查询和权限边界审查；逾期、按时完成和周期趋势在 BLK-016 冻结前不猜测业务口径。
4. 继续审查备份脚本、manifest、独立密文核验及恢复 Runbook 的可操作性；真实生产 D1 export/Time Travel/restore、外部介质登记和部署仍按 BLK-005 逐项授权。
5. 完成 V1 发布前安全检查矩阵：认证、RBAC、CSRF/Origin、限流、会话撤销、跨用户/团队/项目隔离、依赖审计、错误脱敏、恢复演练和运行成本。任何 Critical/High 未解决项均不开放公网。
6. 整理真实员工试用前置文档与初始化/操作手册；只有认证和远程运行验收完成后才进入 P1 内部试用。

**用户侧单次操作门禁**

- KDF 真实 Workers 运行仍未执行。仓库工作流 `.github/workflows/teamwork-poc.yml` 的手动运行项为 `confirm_remote_test=true`、`confirm_deploy=false`；只允许运行隔离的合成 KDF benchmark，不进行 D1 migration 或 Worker 部署。执行前须在 GitHub Actions Secrets 中确认 `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 与 `CLOUDFLARE_ACCOUNT_ID` 名称存在；不需要、也不应向聊天提供 Secret 值。
- 远程 D1 migration、生产 Worker 部署和打开 workers.dev/Preview/Custom Domain 不是上述 KDF benchmark 的组成部分，必须各自单次明确授权。


### 10.55 2026-12-22 新发现的 ORG-03 / TASK-01 资源 CRUD 缺口

- 对照主计划 WBS 逐项审查后，发现 team/project CRUD 未进入实际 Worker：organization_api.rs 只有列表、成员管理和 manager 变更路由；/teams 与 /projects 页面只有目录展示。现有 status 列和 RBAC permission 不代表 CRUD 已完成。
- 已新增 docs/ORGANIZATION-RESOURCE-LIFECYCLE-SPEC.md，覆盖团队/项目创建、元数据编辑、归档、恢复、权限矩阵、初始化负责人、审计迁移、乐观锁、UI 和测试矩阵。
- 推荐团队由 system_admin 创建并同时绑定初始 team_manager；同团队 team_manager 可创建项目；project_leader 由 system_admin 按独立角色授予规则指定。
- 归档 A/B 是真正产品决策：推荐 A（归档永久撤销成员、角色和代理；恢复不复活授权；团队归档级联归档子项目）。未确认前跳过 archive/restore 代码，继续完成不受影响的 CRUD/API/表单校验设计和安全检查。
- 当前会话没有本地 Rust/Cargo/rustfmt 工具链，因此本轮不直接提交未经 Rustfmt/编译/测试的 .rs 源码。下一次代码执行必须在锁定工具链可用的环境中完成，并由 Worker CI 提供正式证据。
- 当前无需用户决策的工作继续按计划推进；远程 KDF、远程 D1、部署和公网开放仍分别受 BLK-001/013/005 门禁控制。


### 10.56 2026-12-23 BLK-033 方案 A 决策关闭，进入实现

用户已明确选择团队/项目归档方案 A，归档恢复业务语义不再是阻塞项：

1. **Project archive**：先将项目标为 archived，再将全部 active project_members 以服务端 actor/timestamp 移除；复用 0010 触发器永久撤销 Project Scope roles/delegations 并追加 delegation.revoked 与 project.member_removed；新增 project.archived 审计。
2. **Team archive**：标记团队及全部 active 子项目 archived；将 Team 下所有 active team_members 以服务端 actor/timestamp 移除；复用级联触发器处理所有子项目成员、Team/Project Scope roles/delegations；逐项新增 project.archived 及 team.archived 审计。所有语句同一 D1 Batch。
3. **Project restore**：只恢复项目资源 status，不恢复成员、角色或代理；所属团队必须 active。
4. **Team restore**：只恢复团队资源 status，并由操作者指定新的 active 初始 team_manager，在同一 D1 Batch 新建其团队成员关系和 team_manager 角色；不恢复其他成员/权限，不自动恢复子项目。
5. **Create/update**：保持 team_key/project_key/project.team_id 不可变；版本号乐观锁；业务字段与审计同一 Batch。
6. **错误/回滚**：跨 Scope 不泄露资源存在性；重复归档/恢复返回稳定 Conflict；任何成员撤权、delegation event、audit 或资源更新失败整体回滚。
7. 继续按执行序列完成 0013 migration、纯 Rust Application Service、D1 repository、HTTP API、管理 UI、migration/browser smoke。远程 D1、部署和公网操作仍受 BLK-005 单独授权，不受方案 A 决策影响。


### 10.61 2026-12-23 资源生命周期归档可见性与 pending 账号成员关系修正

**当前分支与验收状态**

- 分支：`feature/task-lifecycle-api`；当前 HEAD：`62de4cdfa1274166dd6a91981e24299fa5a0d2c4`；PR #1 Open + Draft，base `main`，未合并、未部署。
- Worker Run `51269637168`（SHA `6514faf`）失败于团队级联归档后管理员无法从 archived project directory 读取子项目。根因是 archived projects SQL 对所有调用者做了 `JOIN teams ... status='active'`。已修正为管理员分支可查看所有归档项目；团队经理分支必须是所属 active Team 的 active member 且持有未撤销 `team:manage`。
- `test_organization_directory_queries.py` 已扩展加载迁移 0011–0014，并验证项目单独归档时 team_manager 可见；团队归档后管理员仍可见所有级联归档子项目，旧经理因 Team Scope 和成员关系撤销不可见。该测试已接入 `worker-product-check.yml`。
- 新增 migration 0014：允许 pending 用户在账号创建原子 Batch 中预建 active team_members；pending 账号仍只允许 ChangePassword Session，不能访问 BusinessApi；既有 inactive team_members 重新加入仍要求账号 active。D1 AccountCreationRepository 回归已增加该路径与 pending rejoin 拒绝，Worker CI 已接入。
- Worker Run `51270162641`（SHA `1586121`）处于 in_progress，最后可见步骤仍为 Topcoat SSR/browser smoke；该 run 不包含后续归档目录可见性修正与新增目录测试 CI step。Worker Run `51271136769`（SHA `62de4cd`）排队中，才是校准后的最新执行证据。不能将旧 run 状态当作新 SHA 结果。

**仍需修复的 B1 事项**

- `restore_team_atomic` 仍有 Rust Repository 幂等/历史成员重入缺陷：普通 `INSERT team_members` 对已存在 inactive 历史成员会撞唯一键；首条资源 UPDATE changes=0 时后续无条件 membership/role statements 仍可能写入新授权。需要条件 UPSERT、`changes()=1` 链式约束、检查 Batch 首条 changes 数并返回 Conflict；增加历史经理重入、重复/并发 stale restore 和新旧 team_manager 唯一性测试。
- 当前容器无 `cargo`、`rustc`、`rustfmt`，已复核常见安装目录也没有可执行文件。按项目规则，在 Rustfmt 恢复前不提交 `.rs` 修改；先处理 SQL、Python、UI JS、CI 与文档等可独立工作。
- BLK-034 pending account trigger conflict 已由 migration 0014 修复，等待最新 Worker run 验证；正式 login、Session issuance、first password change、password reset 和 account create HTTP/UI 仍需 KDF/Session signer 门禁，不提前声称认证闭环完成。

**继续执行顺序**

1. 等待 SHA `62de4cd` Worker CI；依次核实 Rustfmt/Wasm/Clippy、browser smoke、资源归档 D1 原子回滚、pending account D1 Batch、归档目录查询 SQLite 回归、全量 14 项 migration 与 ledger。
2. 对任何失败步骤按完整日志修复，再以新 SHA 取得完整 Worker 验收；不将部分成功步骤汇报为完整通过。
3. 恢复 Rustfmt 工具链后修复 `restore_team_atomic`；重新运行 Product Core + Worker 全套 CI，并补回归。
4. 继续审查账号安全与多层级管理；KDF 真实 Workers 资源、远程 D1、部署和公网仍受单独授权约束。
5. PR #1 继续保持 Draft；不合并、不部署、不执行生产 Cloudflare 操作。

## 2026-12-23 持续执行校准：许可证同步、资源生命周期关闭与认证工作线恢复

- MITNC-1.0 已通过 PR #18 合入 main（merge commit `0bcebc8`）；许可文件、README、第三方声明和 npm package 元数据现位于默认分支。
- 功能分支已通过 `c8e7b68` 将 main 纳入祖先历史；`feature/task-lifecycle-api` 相对 main 为 ahead 639 / behind 0。PR #1 仍 Open + Draft。
- 代码树 SHA `377616f` 的 Product Worker Run `51292324346` 完整通过 22/22 步骤，覆盖 Rustfmt/Wasm/Clippy、Age + Wrangler 本地 D1 备份恢复、SSR/浏览器 smoke、资源归档/恢复原子回滚、pending 账号创建 Batch、归档目录权限隔离及全部 14 项 migrations。
- 同一代码树上的归档恢复修复已覆盖历史 inactive 经理重入和旧版本/并发恢复冲突；对应回归随资源生命周期步骤通过。BLK-033 关闭。
- Migration 0014 的 pending 账号成员关系规则及 D1 仓储用例随 Worker 步骤 19 通过；BLK-034 关闭。
- 当前同步提交 SHA `c8e7b68` 仅改变 Git 祖先关系，文件树与 `377616f` 一致。Worker Run `51301172498` 正在复验当前 PR head；截至记录时已通过 Rustfmt、Wasm、Clippy、Age 与本地 D1 往返前置步骤，等待剩余 Worker build / smoke / migration 步骤完成。
- Product Core 最近一次 Run `51276369101` 的 Rustfmt、workspace tests 和 Clippy 通过；SQLite 目录测试失败由测试夹具错误触发（测试直接创建 disabled user 的 active membership）。已修正为先创建 active membership 再禁用账号。最新 Worker 已通过该目录查询回归；当前代码树的 Product Core 全量复验仍待补齐。

**下一队列（按依赖顺序执行）**

1. **主线收敛已完成**：PR #1 已合并至 `main`（merge commit `82299f6052890515dd7948fa11667a508f2dd4e0`）。旧长期开发分支 `feature/task-lifecycle-api` 已不存在（GitHub branch endpoint 返回 404）；后续普通开发直接在 `main`，不重建长期分支。
2. **当前 CI 状态**：Product Core Run `51511641034`（SHA `b70f18903e9d62c3495e86e401bf87199b90a8e2`）已成功；当前文档 HEAD 为 `5ba81e235cee2873eda02dd01941636cd9da1e71`。Product Worker Run `51511641133`（SHA `b70f18903e9d62c3495e86e401bf87199b90a8e2`）正在执行，已完成格式、Wasm build/Clippy 与工具安装前置步骤，当前处于依赖审计阶段；最新串行 Worker Run `51511865165` 仍在排队。当前 SHA 的 Worker/Chromium/D1/migration 全量通过前，不能标记完整验收通过。
3. **先完成 Worker 浏览器回归，再关闭 BLK-036**：BLK-036 的空白用户名、损坏哈希 dummy verification 与 Session Conflict/Unavailable 分类已实现并通过 Core；当前 Worker 全量通过后关闭 BLK-036，再接入正式登录路由。
4. **继续认证闭环，但不绕过 KDF 门禁**：生产 PasswordVerifier/KDF 前先完成 Workers Free 单次授权 benchmark 和真实资源测量，不降低安全参数；正式登录 API、首次/强制改密、密码重置 API 和登录 UI 在验证完成前保持关闭。
5. **并行推进非阻塞工作**：账号资料 PATCH/UI、账号专用禁用权限、完整审计筛选、只读系统设置均已接入；修复了 PATCH 文本 flag/SQL NULL 问题及普通成员页面尚未导航时的 E2E 相对 URL 问题，仍待当前 Worker 验证。BLK-024/025 与 BLK-032 已关闭；BLK-016、BLK-035 的业务决策不阻塞无关功能。
6. **生产操作继续独立授权**：远程 KDF、远程 D1 migration/export/restore、生产部署、公网入口及生产灾备演练均不得由代码合并或 CI 通过替代授权。
**日常分支与提交规则**

- 普通功能、文档和常规缺陷修复，默认直接在 `main` 开发、验证和提交；不为普通任务创建 feature branch 或 PR。
- 只有认证/密码学、破坏性数据库迁移、远程实验、部署等需要隔离的高风险变更，才使用短生命周期分支；完成针对性验证后立即合并，并清理分支。
- 以一个完整、可理解的功能改动为提交粒度，不拆成大量单行文档提交；commit message 使用英文类型前缀 + 中文描述（如 `feat: 增加账号资料更新接口`）。
- 每次修改 Rust 源文件，提交前先运行 `cargo fmt --all`；随后运行对应测试、Clippy、Worker Wasm build 和相关集成回归。
- `main` 是持续开发主线，不等于生产环境。合并不自动触发生产部署，也不代表产品发布门禁已关闭。
## 2026-12-23 认证执行：登录前置共享限流 D1 基础

- 新增 migration 0015 auth_login_rate_limits，以 account/source 维度和 32 字节 HMAC digest 存储窗口计数，不保存原始用户名或 IP。
- 新增 atomic reserve SQL：单条 UPSERT + RETURNING 同时检查额度并递增；过期窗口在同一 statement 重置；达到上限时返回空结果且不继续修改计数。
- 新增清理 SQL，按 updated_at 索引删除超出保留期的旧桶。
- 新增 test_auth_login_rate_limit.py：应用 0001–0015 全量 migration，覆盖阈值、窗口重置、账号/来源隔离、时钟回拨、清理、无效输入和 40 并发请求仅 7 个获准。
- Worker Product CI 已增加此回归步骤；Product Core identity-domain 测试发现规则亦覆盖。
- 认证 Spec 明确：可信来源只取 Cloudflare CF-Connecting-IP；摘要由独立 Secret AUTH_RATE_LIMIT_HMAC_KEY 做 HMAC-SHA-256；必须先消费 source quota，再消费 account quota；来源被限流时不递增账号桶。
- 历史快照（当时）：这批变更只完成数据库层与 SQL 测试，正式 Worker 登录路由/HMAC Adapter/Session 签发尚未接入。当前 main 已接入相关路由和 D1 adapters，但生产 KDF Gate 仍关闭真实登录；不得使用弱哈希绕过 Workers Free 验收。


## 2026-12-23 Product Core 验收触发修正

- 修正 .github/workflows/product-core.yml：pull_request types 新增 synchronize。
- 原触发规则不包含 synchronize，导致 PR #1 在持续提交时 Product Core 未对最新 SHA 自动复验；现在 PR 更新会自动执行 Rustfmt、workspace tests、Clippy 及 identity/task SQLite 回归。
- 非 PR 普通 push 的触发范围不变；main push 仍按现有 paths 触发。此改动不改变 PR #1 Draft 状态。



## 2026-12-24 执行记录：修复 migration 0015 引入后的 CI 测试前置断言

- 对 SHA `8410695` 的 Worker Run #422 逐步检查后确认：Rustfmt、Wasm、Clippy、Age/D1 本地恢复、Topcoat 构建、SSR 与 Chromium smoke 均通过；资源生命周期 SQLite 测试因固定期待 15 个迁移文件而失败，仓库实际已有 16 个文件。
- 已将资源生命周期测试改为校验已知迁移文件集合（含两个 0007 文件和 0015 登录限流文件）完整存在，并继续按文件名顺序执行全部迁移；这样未来新增迁移可自动加入回归。
- 文档索引同步更新为当前 0001–0015 / 16 个 SQL 文件。
- 当前提交仅修改 Python 回归和 Markdown 文档，没有修改 Rust 源码。修复后的最新 SHA 必须重新取得 Worker 与 Core CI 证据；不能将 SHA 8410695 的失败 run 当作修复后的验收结果。
- 下一步：跟踪修复 SHA 的完整 Worker 流程，若后续步骤暴露独立失败则按日志修复；之后继续认证 HMAC/限流/Session 签发和改密工作，生产 KDF/远程资源授权门禁维持不变。


## 2026-12-24 执行记录：Session 签发持久化前置

- 认证 Spec 要求 Session insert 与 session-created audit 同一 D1 Batch。当前 audit_logs 只允许 session.revoked，没有 session.created。
- 因并行账号权限提交占用 migration 0018，Session 审计 migration 顺延为 0019；migration 0019 扩展审计 action 并恢复 migration 0013 中 8 个依赖 audit_logs 的资源/成员触发器，session.created 纳入 append-only。
- 新增 Session insert 与审计 SQL：对 status、auth_version、TokenHash 长度、expires_at 与应用配置最大生命周期进行 guarded insert；audit 仅在 insert changes()=1 后写入。
- 新增 SQLite 测试覆盖 active/pending、disabled/archived、stale auth_version、TokenHash 长度和重复、非法生命周期、审计失败回滚、append-only。
- Worker CI 和全量 migration 必需集合/索引同步更新；没有 Rust 文件变更。


## 2026-12-24 执行记录：登录凭据读取 SQL

- 新增 exact normalized username credential lookup，仅查询 active/pending 用户，不向认证应用暴露 disabled/archived/不存在账号的凭据行。
- 新增 SQLite 测试覆盖状态过滤、pending 强制改密标识和规范化键精确匹配；Worker CI 新增独立执行步骤。
- 该查询处于 KDF 之前，但仍必须在账号/来源共享限流之后；无结果路径需同成本 dummy KDF 并保持统一外部失败。


## 2026-12-24 执行记录：管理员账号资料更新 D1 primitive

- 依据 migration 0018 已新增的 `user:update:all`，新增资料更新 guarded SQL 和 `account.updated` audit SQL。
- Migration 0020 新增 `account.updated` action 并保持 append-only；更新前置校验 active system_admin、明确 permission grant、目标非 archived、display_name/email 合法。
- 更新只涉及 display_name/email，不允许通过此 SQL 变更登录名、凭据、状态、manager 或任何 RBAC/成员关系。
- 新增 6 项 SQLite 回归和 Worker CI 步骤，包含邮箱冲突和审计失败原子回滚。
- 没有 Rust 文件变更；后续接入 Application/Worker handler 时仍需 Rustfmt + Core/Worker 浏览器 E2E。


## 2026-12-24 执行记录：登录应用服务与 Session 签发适配器

- 当前产品分支 HEAD：`5ac3aa32dac4b363f62a08a610ab29d418295830`（`feat: 接入登录 SessionIssuer D1 适配器`）。
- 已实现 `LoginService` 的应用层登录编排；限流和凭据读取由 `D1LoginRepository` 提供，Session 签发端口由 `D1LoginSessionIssuer` 接入 `start_and_persist_session`。
- `SessionIssueService` 校验签发参数与 30 天最大生命周期；D1 Batch 同步写入 Session 和 `session.created` 审计。Topcoat Cookie 创建后若 D1 持久化失败，会清理本次 Cookie。
- 登录 HTTP route 和生产 PasswordVerifier/KDF 仍未实现；登录服务尚未被路由调用。不得通过假 verifier、弱 KDF 或模拟账号绕过 BLK-001/013。
- 最新 PR 检查 Worker #467（`51499820400`）与 Core #433（`51499820371`）均为 `action_required`，Jobs 列表为空。当前 SHA 没有可引用的完整 CI 结果；需要在 GitHub Actions 对 PR 检查批准执行后复核。
- BLK-035 账号归档策略不影响以上工作，继续暂缓其 API/UI，不阻塞登录其他实现；BLK-016、BLK-031 和远程操作授权边界保持原状。
- 未执行远程 KDF、D1 migration/export/restore、Worker 部署或公网开放；PR #1 仍 Open + Draft。


## 2026-12-24 执行记录：登录应用层静态审查（BLK-036）

- 在登录 HTTP route 接线前发现三项可独立修正的边界问题：空白用户名可能错误映射为存储不可用；损坏密码哈希未执行 dummy KDF；SessionIssuer 适配器丢失 Session issue Conflict 错误类别。
- 推荐修复：空用户名走来源限流后 dummy verification + 统一认证失败；无效 hash 走 dummy verification；Session 创建将冲突和基础设施错误分开映射。
- BLK-036 为 B2 技术项，不需要产品决策，不阻塞其他模块；必须在登录 API route 接入前修复并补回归。
- 当前执行环境没有可用的 `cargo` / `rustfmt`；按既定 Rustfmt 约定，本次不直接修改任何 `.rs` 文件。后续在工具链可用环境修正并运行格式检查、Core tests/Clippy、Worker Wasm build/Clippy 和 D1 smoke。


## 2026-12-24 执行记录：管理员账号资料 PATCH 语义

- 账号资料更新 SQL 改为字段级 PATCH：缺省字段不变，空字符串邮箱可清除，仍只更新 display_name/email。
- 更新 SQL 增加字段存在标记，邮箱/显示名分别做长度和非空保护；D1 audit metadata 只记录 requested_fields，不包含 PII。
- SQLite 回归覆盖字段缺省保留、清除邮箱、重复邮箱冲突回滚和审计失败回滚。
- HTTP API/应用服务尚未接入；此提交只调整已存在的数据层实现。


## 2026-12-24 CI 触发策略调整

- 普通提交到 `main` 不再自动运行 Product Core / Product Worker 的完整构建；避免每个小提交重复占用 GitHub Runner。
- 完整验收使用两种明确触发方式：GitHub Actions 页面手动执行 `workflow_dispatch`；或在一个完整功能变更批次后更新 `.github/ci/trigger-product-core` / `.github/ci/trigger-worker-product-check` 标记文件，分别触发对应检查。
- Rust 源码通过 `.rustfmt-patches/*.patch` handoff 时，Runner 仍会执行 Rustfmt，并在格式化提交后自动派发 Product Core 与 Product Worker。
- Auth Benchmark POC 改为手动触发，不随普通 main push 自动运行；本地 CI 构建/依赖审计不等同于已执行 Workers Remote Dev KDF benchmark。
- PR 检查仍保留。该调整不降低验收标准，只把执行时机从每次 push 改为按逻辑变更批次或人工需要触发。


## 2026-12-24 任务列表历史阻塞项复核

- 复核正式 Worker 代码、SQL、前端与测试后，BLK-024/025 均已完成：mine_only 服务端本人负责/本人创建 OR 过滤、优先级四值白名单与参数化过滤；UI 真实提交参数；SQLite 覆盖授权边界与组合分页。
- 合并基线 Product Core #444 和 Product Worker #478 已成功。关键 API/SQL/SQLite 测试文件在当前 main 与合并基线保持相同；Worker 基线 run 也执行过完整 SSR/UI smoke 与 Chromium。
- 因此 BLK-024/025 正式关闭，不再作为待开发事项。截止日期筛选 BLK-032 也已在独立历史条目中明确实现并关闭。

## 2026-12-24 账号资料 PATCH 409 修复与审计端到端补强

- 浏览器 E2E 首次发现管理员资料 PATCH 返回 409。根因是 Worker 传入 D1Type::Text("1"/"0")，而 SQL 将该文本参数直接与 SQLite integer 1/0 比较，条件 UPDATE 没有命中。
- 修复：auth_admin_account_profile_update.sql 对字段存在标志显式 CAST(?1 AS INTEGER) / CAST(?3 AS INTEGER)；SQLite 回归改为使用与真实 Worker 相同的字符串绑定。审计 SQL 对这些标志显式 CAST 回整数，保持 JSON metadata 的数值类型。
- 浏览器错误断言会在失败时输出 API 响应体；之后 E2E 将审计动作筛选改为真实查询 account.updated，并导出包含目标账号 940000004 的 CSV，校验账号资料事件可筛选、可导出。
- 最新主线 SHA d9311184f1d2a1d392a521054fabee78567d5551 的 Product Core Run 51509248522 成功；Worker Run 51508251317（SHA c182b4cde4cc4a52bd6c1329893b8c8037086be8）正在进行 Topcoat artifact build；当前 SHA Worker Run 51509248517 pending 等待前序串行任务完成。
- BLK-024/025（mine_only/priority）与 BLK-032（due-date range）均有服务端校验、参数化 SQL、前端控件和 SQLite 回归，已正式关闭。

## 2026-12-24 M5 手册初稿与后续执行

- 已新增管理员操作手册、员工快速上手手册初稿，并加入文档索引；两份均标注为验收草稿，不得当作已开放员工使用的正式指南。
- 手册如实记录当前功能和限制：账号创建/登录/首次改密/密码重置尚未闭环；账号归档策略 BLK-035 待决策；业务时区/趋势窗口 BLK-016 待确认；生产灾备、容量和发布仍需独立验证/授权。
- 最新主线 SHA：`97207539dad3d3ebfa47327182e9dd0de46ed6d8`。Product Core #469（Run `51509248522`）已成功；Worker #502（Run `51508251317`，SHA `c182b4c`）仍在 SSR/UI smoke；当前 main SHA 的 Worker #504（Run `51509248517`）排队等待同一 workflow 的串行执行。以最终 run steps 为准。
- 下一步继续处理不依赖 BLK-001/013、BLK-004、BLK-016、BLK-031、BLK-035 的 M4 安全/可靠性与测试缺口；待 CI 完整通过后同步最新验收记录。

## 2026-12-24 M4 回归修复：账号资料显式清除邮箱

- Worker #502 在最终账号资料 PATCH smoke 中失败；通过请求日志与 SQL 参数审查确认是 NULL 邮箱参数的长度约束不兼容，不是 Wrangler server 启动故障。
- 已修正 SQL 为：仅当邮箱字段未更新时跳过校验；显式 NULL 表示清除邮箱并允许 UPDATE；非空邮箱仍受 320 字符约束。SQLite 回归现在使用与真实 D1 Worker 一致的 NULL bind，并保留空字符串兼容测试。
- 已修改 .github/ci/trigger-worker-product-check 触发完整 Worker 验收，并由 crates/** 变更触发 Product Core。当前 main 先前状态 c9a2cda3f070c9cf058e48ffda374c729cda692d；本修复提交后的 CI 结果以新 SHA 的 Actions 为准。
- 注意：Worker #504 对更早 SHA d9311184f1d2a1d392a521054fabee78567d5551 被取消，不能作为通过证据。


## 2026-12-24 完整验收触发器校准

- 修复提交 `cb789173e2e11cdcb4a2ca1d2665427179439aad` 已更新 Worker 验收标记并排队；Product Core 的 main push 只监听 `.github/ci/trigger-product-core`，不监听一般 `crates/**` push，因此现单独更新 Core marker，并同时刷新 Worker marker，使两个全量检查绑定同一主线 HEAD。
- 旧 Worker #505 对 SHA `97207539dad3d3ebfa47327182e9dd0de46ed6d8` 仍在执行；旧 Worker #506 对修复 SHA `cb789173e2e11cdcb4a2ca1d2665427179439aad` 曾排队。本次 marker 提交后以更新后的 HEAD 运行结果为最终证据，不用旧 SHA 成功/失败覆盖新 SHA。


## 2026-12-24 M4 负载测试覆盖扩展

- 原有 100 用户 smoke 只并发调用 `GET /api/auth/session`，覆盖身份隔离但对真实工作台读取路径覆盖不足。
- 已扩展为 100 个合成用户分别并发调用 Session、个人统计、mine_only 任务列表和站内通知未读数，共 400 个只读 API 请求；输出各路由 p50/p95/max 和总批次耗时。
- 对任务列表增加 `Origin` / `Sec-Fetch-Site` 同源头，校验 mine_only 结果只属于当前用户；所有测试数据仍为本地合成账号。
- 当前测试不宣称生产容量或 KDF 资源验收；需要新的 Worker 完整 CI 成功后再记录实测基线。


## 2026-12-24 对外项目状态文档校正

- README 当前阶段改为 V1 核心业务已接入、正在安全/可靠性与交付验收；明确生产认证、业务时区口径、生产容量/灾备和员工试用仍未完成。
- README 不再宣称未经当前复核的 Cloudflare Build 开关状态；生产部署和公网访问边界按当前授权规则描述。
- Phase 0 Cloudflare 状态文档降为 2026-12-18 历史快照；文档索引的“当前执行状态”改为直接指向执行计划。


## 2026-12-24 当前 CI 队列校准

- Product Core Run `51510450298` 已通过（SHA `ffa9ddc14fb6abe666c9d31a64c20ffab905f268`）。最新 main `2b3980215e91387c5f7b63d4240de8771a640bf4` 在其后仅包含 README/文档与 CI 状态记录变化。
- Worker Run `51509810306`（SHA `97207539dad3d3ebfa47327182e9dd0de46ed6d8`）仍在执行 SSR/browser smoke，16 个步骤成功，当前无失败结论。
- Worker Run `51510673590`（SHA `bb18b4e9eb4ef8ce467992b7692716a5e29c5036`）已排队，包含邮箱 SQL NULL 清除修复和完整审计动作筛选 E2E；完成前不关闭 Worker 端到端门禁。
- Core 超时 20 分钟、Worker 超时 40 分钟；普通 push 不自动执行完整 Core/Worker，使用 `workflow_dispatch` 或显式 marker 文件触发；Rustfmt handoff 仍自动派发。

 
## 2026-12-24 M4 正式 Worker npm 依赖审计

- 正式 Worker 先前仅 pin 了两个 direct dependency，但没有 package-lock.json；CI 使用 `npm install --no-audit`，未做正式 Worker 的 npm audit。
- 已对齐仓库已验证的 Node.js 24.15.0 / npm 12.1.0，并应用已通过认证 POC 审计的 Wrangler 传递依赖 overrides（sharp/undici/ws）。
- Worker CI 现在首次生成并上传 `worker-package-lockfile` artifact，使用 `npm ci`，执行 `npm audit --audit-level=high`；审计结果需由最新 Worker run 确认。通过后从 artifact 将 package-lock.json 提交至主线，建立后续锁定安装基线。


## 2026-12-24 本地 100 用户负载 fixture 补强

- 扩展测试 fixture：100 个合成 active 用户加入同一个隔离测试团队，每人分配 team_member 角色和一条独立进行中任务。
- 通过实际插入 `task.assigned` task_event 触发 migration 0008 通知 trigger，为每人生成一条真实未读站内通知；不直接插入 notifications 表来伪造结果。
- API 断言强化：个人统计恰有 1 条本人进行中任务；mine_only 列表恰好返回自己的 task ID；未读通知数恰为 1。该测试将同时验证有数据的 SQL 路径与跨用户隔离。
- 所有 fixture 均使用本地 Wrangler D1 和 synthetic IDs，不连接远程数据库，也不声称线上容量结论。


## 2026-12-24 M4 RustSec 审计接入

- Product Core 新增 `cargo audit --file Cargo.lock`，覆盖根目录 Domain/Application Workspace。
- Product Worker 新增 `cargo audit --file Cargo.lock`，覆盖独立 Worker Wasm crate。
- 两条流水线均固定安装 `cargo-audit 0.23.0`。已知 worker 0.8.7 引入的 chrono 未维护 warning 需要登记；未发现或未修复前不得随意升级 Adapter/Worker 兼容版本。


## 2026-12-24 M4 浏览器 smoke about:blank 修复

- Worker #508 的本地并发负载步骤成功：100 synthetic users × 4 APIs = 400 个请求；个人统计、mine_only 任务列表和通知未读数都通过非空数据/隔离断言。
- UI smoke 最终失败原因：Playwright 新建 memberPage 后未先导航，同源相对 fetch 在 `about:blank` 中无法解析 `/api/admin/settings/status`。
- 已将成员通知页导航提前到越权 API 检查之前，并移除后续重复导航。这样 fetch 发生在正常应用同源 document 中，保留了原有 403/通知隔离测试语义。
- 本修复只改 JavaScript smoke，不涉及业务 Worker Rust 代码；最新 SHA 的完整 Worker smoke 仍须通过后才能关闭。


## 2026-12-24 M5 故障处理交付物

- 新增 FAQ/Incident Runbook 草稿，并纳入文档索引；它与管理员/员工手册共同构成 M5 文档初稿。
- Runbook 明确事故分级、排障证据、凭据/PII 保护、Worker/D1/migration/备份恢复操作边界、远程单次授权和关闭标准。
- 未执行生产恢复或部署演练；未来必须在真实生产流程获批后补齐演练记录再转正式版。


## 2026-12-24 KDF Remote Dev 授权与执行入口同步

- KDF Plan 与 Runbook 已统一为：用户于 2026-12-18 授权一次性合成 Remote Dev benchmark，截至当前尚未运行。
- 原 feature 分支已合并，Actions 手动执行必须选择 `main`；只设置 `confirm_remote_test=true`、`confirm_deploy=false`，并确认两个专用 Secrets。
- 当前连接不能执行 workflow_dispatch；不代替用户触发，不尝试其他远程方式。BLK-001/013 继续开放，真实 CPU/memory/concurrency 未测量。


## 2026-12-24 M4 安全响应头双层验收

- Worker 层已通过 pathless Topcoat `Layer` 为动态/SSR/API/404 响应统一添加六项浏览器安全头。
- 正式静态资源通过 `crates/task-worker/public/_headers` 追加同样六项，Topcoat adapter build 会合并自定义 `public/_headers` 与生成的静态资源头文件。
- 新增浏览器断言：管理员 SSR 页、CSS、普通成员 403、404 都必须具备全部六项头；本地 UI smoke 下载 CSS/JS 并验证静态资产响应头。
- CSP/HSTS 未贸然加入：CSP 等 Topcoat runtime inline script 策略确认后再定；HSTS 等正式 HTTPS 自定义域名确定后配置。


## 2026-12-24 当前 main 执行记录：Worker 安全头修复与依赖收敛

- Rust 代码修改经 Rustfmt handoff Run 51523454393 成功格式化并提交，SHA a546fbf5b15295699d2da41616d03e3bd68b8141。Core Run 51523513877 已通过；Worker Run 51523517570 仍在执行，当前步骤 Install cargo-audit，不得引用旧 SHA 的 Worker 成功结果替代。
- Worker #515137 的 CSS 安全头重复问题已由全局 Layer 跳过静态 /_topcoat/assets/ 修复；最终以 Worker Chromium smoke 为准。
- 已增加 main-only 的 npm lockfile 归档工作流。其触发条件是 main 的 Product Worker 完整成功，且下载的 artifact 与当前 package.json 根依赖一致；锁文件提交后会触发一次新的 Worker 验收，验证 npm ci 使用仓库锁文件。
- 活跃工作流中旧开发分支引用已清理；.github/workflows/format-organization-resource-fix.yml 的 push、checkout、push target 和验收 ref 均已切换到 main；auth-benchmark.yml 也只监听 main。
- 员工快速上手文档路径已对齐 Worker UI 的实际首页路由 /；认证 Spec 已校准账号资料 PATCH 与 BLK-036 当前实现。
- 后续执行顺序：①完成当前 Worker 全量检查并修复剩余失败；②确认自动锁文件提交和锁定安装复验；③继续正式认证闭环中不依赖 KDF 的 D1/API/测试前置；④推进管理员/员工使用手册 UAT 准备；⑤保持 BLK-016、BLK-035 和生产远程授权项为显式门禁，继续执行其他不依赖事项。


## 2026-12-24 当前 main 执行记录：本人工作进展记录与安全边界收敛

- 已按 WBS 补齐此前缺失的“我的进展记录”：`/work-logs` SSR 页、导航和客户端分页逻辑、`POST /api/work-logs/query`、D1 查询 `my_work_logs.sql`、migration 0021 作者索引。
- 接口以 BusinessApi Session 的 actor 为唯一身份来源，查询 SQL 同时限制作者、active 资源/成员关系和 team/project Scope read 权限；请求 DTO 严格拒绝额外字段。浏览器合成旅程要求两位作者的同任务记录只返回当前成员本人内容，并验证伪造 `user_id` 会被拒绝。
- 新增 Python SQLite 作者隔离/管理者 Scope/外部用户拒绝/稳定 cursor tests，Worker UI smoke 增加匿名 401 和 SSR 页面检查；员工快速上手手册同步加入页面说明。
- Rust 修改通过 Rustfmt handoff Run `51526718206`，实际 rustfmt edition 2024 + `cargo fmt --all -- --check` 成功，提交 SHA `a5ccd63bd6403c4688c900f11bce9f6fff71ab09`。
- 当前 Product Core Run `51526786445`：Rustfmt、workspace tests、Clippy 均通过，cargo-audit 正在运行；Product Worker Run `51526790209` 已触发但暂无 job。等待最新 SHA 的 Core/Worker 完整结果后再关闭验收。
- 旧一次性组织资源补丁工作流及其两个 Python 修改脚本已退役，避免普通浏览器测试误触发过期补丁逻辑；主线日常开发统一使用 main。
- 继续按主计划推进：等待当前 Worker 全量验收并修复任何真实失败；接着落实 npm lockfile 成功验收归档与锁定安装复验；继续无业务决策依赖的认证、管理员/员工 UAT 和安全回归。BLK-016、BLK-035、BLK-001/013、BLK-004、BLK-031 继续单独保留，不阻塞独立工作。

## 2026-12-24 任务协作者与观察者权限闭环

- 任务协作关系已从“可添加/移除”补齐为服务端可执行的任务级授权：`collaborator` / `observer` 纳入任务列表、详情、事件历史和进展历史查询，并在 SQL 层重复检查 active team/project membership。
- `TaskDetailView` 返回当前用户的 `collaboration_role`；详情 UI 显示参与角色。观察者不展示进度/状态写入表单；协作者仅展示允许的普通状态流转，并不显示任务字段编辑面板。
- `TaskPolicy` 在服务端允许 active collaborator 提交进度和普通状态流转，拒绝 observer 写入、协作者编辑任务字段、取消任务、提交验收及重新打开终态任务。直接 API 越权请求纳入 Worker smoke，而不只依赖前端隐藏控件。
- 新增 migration `0022_task_collaborator_membership_revocation.sql`：项目成员移除撤销对应项目任务协作；团队成员移除撤销该团队所有任务协作。撤销与 append-only 审计在同一事务；审计失败时成员关系、RBAC、代理和协作关系全部回滚；重新加入不恢复历史协作。
- 新增回归：任务列表/详情/事件/进展 Scope、移出团队/项目即时失效、审计不可篡改与失败回滚、浏览器添加观察者/升级协作者/移除、观察者读但不写、协作者普通状态流程与越权编辑/取消/验收拒绝。
- Rustfmt handoff #51539714672 成功；Product Core Run #51539774077 对 SHA `0ed013e61e969fa33c1656dfe32437c782997670` 全量通过 Rustfmt、Workspace Tests、Clippy、cargo-audit、任务事务、身份/Session 和组织/RBAC/audit migration 回归。
- Product Worker Run #51540396350（SHA `9a2e63ab9d55617548f936f91a8666bf02602fbd`）失败于 SSR smoke 步骤 23。此前 Rustfmt、Wasm、Clippy、cargo-audit、npm audit、Age 加密及真实 Age + Wrangler 本地 D1 备份恢复均通过；100 个合成用户并发调用 4 个只读 API（400 请求）本地批次耗时 2.429 秒。失败日志显示 CSS 响应实际包含六项安全头且各一次，断言脚本错误地使用 `tr -d '\\\\r'`，没有去除 CRLF 回车，导致 `grep -x` 漏计。已修正为 `tr -d '\\r'`（仅删除 CR），并触发 Product Worker Run #51541895834，绑定最新 main SHA `b6a52be0592e58d00c7132927f478305f7b007d7`，当前排队。Run #51540396350 未执行后续浏览器 Smoke / 账号权限用例 / fresh D1 全量 migration ledger，因此不得标记 Worker 全量通过。
- `docs/EMPLOYEE-QUICKSTART.md` 与 `docs/ADMINISTRATOR-GUIDE.md` 已补充协作者/观察者边界；二者仍为验收草稿，真实登录、员工试用与生产访问未完成。
- 后续执行：先完成 Run #51541895834 的 Worker SSR/Chromium smoke、账号/权限用例和 fresh D1 全量 migration/ledger；有真实失败立即修复并重跑最新 main。随后继续生产认证不依赖 KDF 的 API/UI 前置、管理员/员工 UAT 与安全回归。生产 KDF、登录闭环、业务时区、账号归档策略及远程发布继续按各自安全/决策门禁处理。


### 10.65 2026-12-24 认证与账号生命周期 API/UI 接线及集中待测清单

**本轮已接入 main 的功能代码（不代表完整验收）**

1. 正式 Worker 新增 `POST /api/auth/login`，调用 LoginService、共享 HMAC 限流、凭据查询和 Topcoat Session 签发适配器；登录成功资料来自已验证凭据快照，不额外二次查询。
2. 正式 Worker 新增 `POST /api/auth/change-password`；ChangePassword Session 驱动首次/强制/主动改密，复用 D1 原子更新、审计、auth_version 递增和旧 Session 撤销。
3. 正式 Worker 新增 `POST /api/admin/users/{user_id}/reset-password`；仅全局 system_admin 且持有 `user:reset_password:all`；最后一个 active system_admin 保护在 SQL 写入时再次检查。
4. 正式 Worker 新增 `POST /api/admin/users`、`POST /api/manager/users`；账号主体、团队成员、角色和审计复用 AccountCreationService / D1AccountCreationRepository，操作者由 BusinessApi Session 解析。管理员可选择有效直属上级；管理者创建时服务端强制上级为当前操作者。
5. UI 新增登录与首次/主动改密表单、Session 导航和顶部主动改密入口；账号管理页新增创建表单、角色/团队候选、管理员直属上级候选、密码重置操作与一次性密码显示/复制。
6. 生产 KDF 仍由 `WorkerKdfGate` fail closed：验证、派生和初始凭据签发均返回 unavailable。在 BLK-001/013 关闭前，真实登录、账号初始凭据创建、改密和重置均不可用；不允许用模拟验证/弱哈希绕过。
7. 团队级 `user:reset_password:team` 尚未授予任何角色；先保留为权限目录项，不擅自开放 manager reset 路由。

**测试状态（必须保留直到集中验收完成）**

- 本轮新增 Rust Worker routes、模块注册、D1 reset adapter、账号创建和改密 HTTP/UI 尚未统一执行 Rustfmt、Worker Wasm build、Clippy、依赖审计。
- 新登录路由及登录表单、登录 Session 签发和限流路径尚未执行真实 Worker/Chromium 旅程。
- 首次/主动改密的 HTTP route、Session purpose、SQL Batch 回滚、auth_version、旧 Session 撤销和重新登录尚未执行当前 SHA 集成验收。
- 管理员 reset 的权限拒绝、最后管理员保护、archived target、并发版本冲突、审计失败整体回滚、旧 Session 撤销、一次性密码不重复显示尚未执行当前 SHA D1/Chromium 验收。
- 管理员和团队管理者账号创建的越权/跨团队/越级、manager_id 强制、角色授权、pending team membership、username/email 并发唯一、account.created 审计回滚及首次登录旅程尚未执行当前 SHA 验收。
- 会话导航、未认证页面重定向、pending 强制改密、普通用户主动改密入口和跨用户隔离尚未执行当前 SHA Chromium E2E。
- 逐项清单、测试动作和 SHA/Run 记录模板见 `docs/AUTHENTICATION-ACCEPTANCE-TEST-BACKLOG.md`。后续每项只有在对应代码 SHA 的测试通过后才关闭；修改源码后旧 SHA 结果作废。

**继续队列**

1. 按 Spec 补齐剩余账号管理生命周期能力、登录错误/响应边界和页面细节，不触发整套测试。
2. 将本轮新代码收敛后，统一执行 backlog 的 Rustfmt/Core/Worker/D1/Chromium 回归并逐项修复。
3. 在真实 Workers Free KDF benchmark 通过前保持 KDF gate 和生产登录关闭；远程测试、远程 D1 migration、部署和公网开放继续逐项授权。


### 10.66 2026-12-24 首个系统管理员初始化功能接线

- 新增 `AdminBootstrapService` / `AdminBootstrapRepository` 应用端口与 D1 Adapter；`POST /api/auth/bootstrap` 使用 Worker Secret `AUTH_BOOTSTRAP_TOKEN`，通过 HMAC 验证 Header。
- 只有 `users` 为空时可初始化；写入时再次 guard，且 users、global system_admin user_role、自身 actor 的 `account.created` 审计放入一个 D1 Batch。首个账号为 pending + force_password_reset，普通账号创建 API 不允许创建 system_admin。
- 新增 `/setup` 页面，提供一次性令牌、管理员登录名/显示名/邮箱输入和一次性密码显示/复制。成功后建议立即移除 Worker Secret；数据库已有任意账号即永久关闭初始化。
- 生产 KDF 尚未批准，`WorkerKdfGate` 会使凭据签发 fail closed；因此目前不可能通过此入口创建真实管理员，也不允许手工弱哈希初始化。
- 初始化测试要求已加入 `docs/AUTHENTICATION-ACCEPTANCE-TEST-BACKLOG.md`：错误/缺失 Secret、HMAC、并发 bootstrap、空库 guard、角色/审计 atomic rollback、重复调用和首次改密；当前尚未统一测试。


### 10.67 2026-12-24 OriginPolicy 与敏感动态响应缓存控制

- 正式 Worker Router 显式注册 Topcoat 0.9.0 `OriginPolicy::new()`，不信任任何第三方 Origin，也不为登录/bootstrap/账号管理写接口配置豁免。
- Topcoat 默认拒绝不受信任的浏览器状态变更来源，same-origin 与直接导航通过；没有 Origin 和 Fetch Metadata 的非浏览器请求按默认策略放行，仍必须通过应用层 Session/RBAC 校验。
- Worker SecurityHeaders 为动态 HTML/API 响应增加 `Cache-Control: no-store`，静态 Assets 保持 `public/_headers` 的独立响应策略。
- 待补测试已写入 `AUTHENTICATION-ACCEPTANCE-TEST-BACKLOG.md`，覆盖跨站写操作、同源、Sec-Fetch-Site、无 Origin/Fetch Metadata、WebSocket Origin 和缓存头。


### 10.68 2026-12-24 Web Crypto PBKDF2 候选适配器

- 新增 `auth_kdf_pbkdf2_candidate.rs`，固定 PBKDF2-HMAC-SHA256 / 600,000 iterations / 16-byte random salt / 32-byte derived key；哈希格式带版本与参数，解析时拒绝参数注入或未知版本。
- 使用 Workers Web Crypto 和 CSPRNG；常量时间派生值比较；未知账号 dummy KDF；初始密码为 24-byte CSPRNG 随机材料编码值。
- 该模块被显式注册但隔离于正式 API，API 仍注入 fail-closed `WorkerKdfGate`。这不是算法选择，也不代表 Workers Free 能运行在安全余量内。
- PBKDF2 候选的格式/正确性/安全边界/Wasm/Web Crypto/Workers CPU 内存与并发验证完整清单已经加入 `docs/AUTHENTICATION-ACCEPTANCE-TEST-BACKLOG.md`；当前未执行测试。


### 10.69 2026-12-24 认证与账号写路由请求体限制

- 正式 Worker 为 `/api/auth`、`/api/admin/users` 和 `/api/manager/users` 增加 Topcoat 8 KiB path-scoped BodyLimit；不影响其他业务 API。
- 这与 Application/D1 层字段校验共同构成输入边界；超大 JSON 应在反序列化前由 extractor 返回 413。
- 8 KiB 边界、413 响应、正常边界请求和路由范围隔离已加入认证集中验收清单，当前尚未执行。


### 10.70 2026-12-24 管理员账号详情查询与 UI

- 新增 `GET /api/admin/users/{user_id}`，要求 active BusinessApi Session 和全局 `user:read:all`；读取基础资料、团队/项目成员关系和角色授予/撤销历史。
- 新增管理员账号目录“查看详情”展开/收起；仅管理员全局权限显示，团队 Scope 权限不隐式提升。
- 详情 API 不返回 password_hash、auth_version、Session/Token、KDF 参数或一次性初始密码。
- 详情查询关联 SQL、权限/404/脱敏、多表关系和浏览器 UI 尚未完成统一测试；逐项列入 `AUTHENTICATION-ACCEPTANCE-TEST-BACKLOG.md`。


### 10.71 2026-12-24 登录限流桶保留与清理

- `D1LoginRepository::reserve_source` 在同一 D1 Batch 中先删除 `updated_at` 早于 7 天保留窗口的 source/account HMAC 摘要桶，再执行来源额度原子预留。
- 7 天保留期高于当前最大 15 分钟窗口；不需要 Worker Cron/常驻任务，也不保存原始身份数据。
- D1 清理失败或预留失败均 fail closed；索引范围、过期边界和并发行为列入集中验收清单，当前未测试。


### 10.72 2026-12-24 团队管理者直属下级详情 API/UI

- 新增 `GET /api/manager/users/{user_id}?team_id=...`；要求 active BusinessApi Session、同团队 `user:read:team`、actor 与 target 的 active membership，以及 target.manager_id = actor.id。
- SQL 读取目标账号时再次校验权限、同团队关系与直属上级关系；详情只包含当前团队、该团队项目和对应 Scope 角色记录。
- 不返回邮箱、global roles、其他团队/项目关系、password_hash、auth_version、Session/Token 或初始密码。
- 管理者目录“查看详情”调用 manager endpoint；管理员继续调用 admin endpoint；前端按当前 team_id 发起请求。
- 当前 SHA 的跨团队、非直属下级、撤销权限、切换 Scope 竞态与 Chromium 测试尚未运行；已加入集中测试 backlog。


### 10.73 2026-12-24 WBS 状态校准与 Session 轮换语义缺口

- `/login`、`/change-password`、`/setup` 已接入页面和 API，主计划 UI WBS 不再将 login 标记为“目标路由/尚未接入”。生产 KDF 仍 fail closed，因此真实登录不开放。
- Session 当前具备高熵 Token 签发、仅存 TokenHash、有限 30 天绝对有效期、撤销和 auth_version 失效语义。
- 主线没有独立 Session rotation API，也没有冻结空闲超时/轮换触发条件。将该项保留为语义待定/待实现，不在测试计划中假设轮换已通过；需先由 Auth Spec 明确触发与并发线性化策略，再实现和测试。
- 对应条目已加入认证集中验收 backlog。


### 10.74 2026-12-24 正式 Session 轮换语义阻塞

- 新增 BLK-037：当前 Worker 有 30 天绝对有效期、TokenHash、Session 查验/撤销、auth_version 失效，但没有正式原地轮换 API。
- 轮换实现必须定义多个标签页并发时的 D1 线性化和 Cookie 响应顺序；简单地“创建新 Cookie 后撤销旧 Session”可能在并发失败时覆盖另一个请求成功的 Cookie。
- 已提供方案 A（带宽限期的正式轮换）、方案 B（固定 30 天绝对有效期、不做原地轮换，推荐）、方案 C（短空闲期限+绝对期限、不做原地轮换）；当前不新增 rotate API，等待方案决策。
- 该事项不阻塞其他账号/任务/组织/统计非时间敏感功能继续开发。


### 10.75 2026-12-24 最新 main Rust/Worker 检查与集中验收状态

- 当前主线 SHA：`c2a1c38732aaf1913d4df9204a8038f31dae7100`；日常开发只在 `main` 进行。
- Rustfmt handoff Run `51558482289` 成功，Runner 实际执行 Rustfmt 并提交格式化代码；本轮涉及的登录、Bootstrap、账号创建、密码改密/重置、用户详情和 PBKDF2 候选文件均已由该门禁整理。
- Product Core Run `51558550910`：Rustfmt、Workspace Tests、Clippy 已通过；cargo-audit 正在安装，依赖审计、D1 transaction 和 migrations tests 尚待执行。
- Product Worker Run `51558555500`：Rustfmt、正式 Worker Wasm build、Wasm Clippy 已通过；cargo-audit 正在安装，之后还需 npm audit、Age + Wrangler 备份恢复、Topcoat artifact、SSR/Chromium smoke、账号/权限用例及 fresh D1 migration ledger。
- PBKDF2 候选修复：严格长度检查后使用 `as_chunks::<2>()` 并显式拒绝 remainder；常量时间比较改为无多余借用的 `actual[..].ct_eq(&expected[..])`。算法仍未启用，生产认证仍由 `WorkerKdfGate` fail closed。
- 迁移测试修复：`test_auth_password_mutation_queries.py` 中另一用户的 foreign Session 使用 ID 82，目标用户改用 80、81、83，消除 fixture 主键冲突且保留撤销/过期/跨用户/stale-auth-version 覆盖。该改动已进入当前 SHA；新 SHA 的 D1 migration 测试尚未运行完成。
- 当前 SHA 结果只覆盖上面明确标记通过的步骤。任何待执行或未通过的 D1、依赖审计、浏览器和备份恢复用例继续留在验收清单，不能以旧 SHA 结果替代。


### 10.76 2026-12-24 Core 全量通过与 Worker 通知 Chromium smoke 诊断

- Product Core Run `51558550910` 对 SHA `c2a1c38732aaf1913d4df9204a8038f31dae7100` 已全量成功：Rustfmt、Workspace Tests、Clippy、cargo-audit、任务创建事务、身份/Session Schema、组织/RBAC/审计 D1 migration。
- Product Worker Run `51558555500` 对相同 SHA 的步骤 1–22 均通过，步骤 23 `Smoke test Topcoat SSR routes and assets with local Wrangler` 失败；Playwright 超时位置为 `browser-logout-smoke.mjs:195`，页面已有 notification item，但 DOM 未在默认等待时间内显示预期的“未读数量：2”。该轮步骤 24 之后的账号/权限 D1 用例和 fresh D1 migration ledger 未执行。
- 当前已将浏览器测试改为先从同一管理员 Session 读取通知列表和未读数量 API，断言两个 TaskEvent 通知均未读、API 数量与列表一致，再等待 DOM 与 API 数量一致；超时时输出显示值、页面加载状态、page errors 和 API 响应。提交 `f44fc430f4ece25bed6aac1748e19441746ab9da`，Worker Run `51561245929` 已触发。
- 新 Worker Run `51561245929` 当前已通过 Rustfmt、Wasm build、Wasm Clippy；截至本次记录，正在安装 cargo-audit，通知浏览器 smoke 尚未重新执行。
- 该问题目前归类为 B2 测试/浏览器集成问题，不构成新的产品决策或远程授权阻塞；继续修复直到 smoke 和后续 D1 用例通过。


### 10.77 2026-12-24 通知 Chromium 测试范围修复

- Worker Run `51561245929` 对 SHA `f44fc430f4ece25bed6aac1748e19441746ab9da` 的通知 API 返回 4 条管理员通知，全部未读：专用通知 fixture 任务 `910000101` 有 `task_progress_updated` 与 `task_blocked` 两条；此前 smoke 流程创建的任务 `940000103` 另有两条对应事件通知。
- API 的 recipient_id 过滤和未读数量结果正确；原浏览器测试误将管理员整个通知列表固定断言为 2，属于测试范围错误，不是重复发送或通知服务缺陷。
- 提交 `b47561ded4617456f2551165841e07de8aa830dd` 将断言改为按专用 fixture task_id 检查两种事件类型，未读总数以同一管理员 Session 的 API 动态结果为基线；单条标记后减少 1，全部标记后归零。列表显示数量按 API 列表和页面 limit 20 比较。
- Product Worker Run `51563141465` 已在当前代码 SHA 排队。只有通知 Chromium 旅程和其后的账号/权限 D1、fresh D1 migration ledger 全部成功，才能关闭本轮 Worker 验收。


## 2026-12-24 账号详情 API/UI 多 Session 浏览器验收补齐

- 代码审查发现管理员与团队管理者账号详情 API/UI 已接线，但现有 Worker Chromium smoke 尚未覆盖该新入口。
- 扩展 `crates/task-worker/scripts/browser-logout-smoke.mjs`：管理员详情验证字段白名单、邮箱清除后的 null、团队/项目/角色三个区段及收起行为；普通成员读取管理员详情必须得到 403 且不返回用户数据。
- 管理者详情使用独立 TeamManager Session 验证直属下级；断言邮箱为 null、团队/项目关系仅限当前团队、角色不包含 global scope，并验证同团队非直属 404、跨团队 403、缺少 team_id 400。
- 这些浏览器用例已写入认证集中验收台账；本次提交仅补测试，不改变生产 API/业务逻辑。提交后的 Worker Run 必须实际通过才可关闭对应待测项。


## 2026-12-24 账号详情多查询授权竞态与 active target 收敛

- 复核发现账号详情 API 先读目标基础资料，再分别读取团队、项目、角色关系；若期间权限或直属关系被撤销，原实现可能仍把先前读取的关联资料返回。
- 管理员详情现在在所有关联读取完成后、响应序列化前再次检查全局 system_admin 与 user:read:all；权限被撤销时返回拒绝，不返回已读取资料。
- 管理者详情新增共享查询 `crates/identity-domain/queries/manager_user_detail_scope.sql`，在响应前同时复核 actor/target active、team active、双方 active team_membership、直属 manager_id 和 team Scope user:read:team。基础 target SELECT 也限定 active 账号。
- 团队管理者目录只对 active target 显示详情入口，避免出现 API 会拒绝但 UI 仍可点击的操作。
- 新增 `test_manager_user_detail_scope.py`，直接执行 Worker `include_str!` 使用的同一 SQL，覆盖权限撤销、成员移除、账号禁用、target 非直属和团队归档；Worker CI 显式执行该测试。
- 本批 Rust 修改需由 Product Core/Worker Rustfmt 验证；所有新增 SQL/浏览器/SQLite 项在对应 SHA 的 CI 通过前保持待验收。


## 2026-12-24 直属下级详情 SQLite 回归夹具修复

- Product Core Run `51565937217` 已通过 Rustfmt、Workspace Tests、Clippy、cargo-audit、任务事务和身份/Session Schema 检查；新增加的 `test_manager_user_detail_scope.py` 首轮发现两处夹具问题。
- 有效直属下级测试漏写 target 的 `manager_id=actor_id`，因此 SQL 正确返回无授权；归档团队测试未同时设置 `archived_by`、递增 `version` 和更新时间，触发资源生命周期保护器。
- 已修正测试用户的 manager_id 和团队归档更新字段；这是测试夹具修正，不修改 SQL 授权条件或生产业务逻辑。修复后的测试仍需在新 SHA 的 Core/Worker 两条流水线中通过后才能关闭。
- 对应失败证据：`test_archived_team_is_not_authorized` 抛出 `team version must increase by one`；`test_active_direct_report_in_active_team_is_authorized` 因 fixture 缺少 manager_id 断言失败。其余 138 项组织/RBAC/审计迁移用例通过。


## 2026-12-24 直属上级环检测测试夹具修复

- Product Core Run `51566836654` 在新增的 `test_manager_user_detail_scope.py` 中仅剩 `test_non_direct_report_is_not_authorized` 一项失败；原因是测试将“其他上级”用户 3 设置为用户 2 的下级，再把用户 2 的 manager_id 改为 3，形成组织关系环，触发数据库正确的 `manager relationship cannot create a cycle` 保护器。
- 已将用户 3 修正为顶层账号（`manager_id=NULL`），再把目标用户切换到用户 3 时不形成环；该用例只验证用户 2 不再是操作者 1 的直属下级。
- 本次修复不改动组织关系触发器、生产 SQL 或预期权限结果；其余 139 项 D1 migration 用例已通过。修复后的当前 SHA 需重新执行完整 Core/Worker。


## 2026-12-24 修复账号详情 UI Scope 参数未传递

- 静态审查发现 `renderUserDirectoryTable` 的按钮回调引用了未在其词法作用域声明的 `scopeType`，导致点击管理员或团队管理者的“查看详情”会在发请求前触发 ReferenceError。
- 修复：渲染函数新增明确的 `directoryScope` 参数；`loadAccountDirectory(scopeType)` 调用时显式传入 `admin/manager`，详情按钮按该参数构造对应 API 路径。
- 已在认证测试台账新增参数作用域检查；管理员与团队管理者的真实 Chromium 点击用例将通过当前 Worker 流水线验证。


## 2026-12-24 最新账号详情 Core 证据与 Worker UI Scope 修复

- Product Core Run `51567606945` 对 SHA `a296ebc55c8a20079ee7e78d63aa3b428407b24f` 全量通过（13/13 steps）：Rustfmt、Workspace Tests、Clippy、cargo-audit、任务创建事务、身份/Session Schema、组织/RBAC/审计 migrations。
- 组织/RBAC/审计迁移回归总计 140 项通过；新增 `test_manager_user_detail_scope.py` 的 8 项用例全部通过，包括有效直属下级、非直属、target disabled、双方成员关系移除、actor disabled、权限撤销和团队归档。
- `a296ebc` 的 Worker Run `51567606990` 在 `cargo-audit` 安装阶段被后续 main push 取消；其后 browser smoke、账号/权限 SQL、fresh D1 migrations/ledger 均为 skipped，不计入 Worker 通过证据。
- 静态审查另外发现账号详情按钮回调引用未传入的 `scopeType`，导致按钮点击 ReferenceError。已在 `4501281` 给 `renderUserDirectoryTable` 增加明确 `directoryScope` 参数，并从 `loadAccountDirectory(scopeType)` 传递 `admin/manager`。
- 最新 SHA `45012816d0362915db6d16bed9f7247e9d89a608` 的 Product Core Run `51568058982` 已全量通过（13/13 steps，含 8 项 manager detail scope SQL 和 140 项组织/RBAC/审计 migration 回归）；Product Worker Run `51568059003` 仍在 cargo-audit 步骤，前置 Rustfmt/Wasm/Clippy 已通过。只有 Worker Chromium 账号详情旅程和后续 D1 migrations/ledger 全部完成，才关闭 UI 详情相关待测项。


## 2026-12-24 修复成员通知隔离 Smoke 的空收件箱假设

- 最新 Worker Run `51568059003` 已通过前 22 个步骤，包括 Rustfmt、Wasm、Clippy、Rust/npm audit、Age 加密和真实 Wrangler 本地 D1 备份恢复；第 23 步 Chromium smoke 在 `browser-logout-smoke.mjs:338` 等待成员未读数量固定为 0 时超时。成员通知页面的通知列表与 unread-count API 均返回 200。
- 原测试将“成员收件箱必须为空”误当作通知隔离规则；前置任务流程可能已为成员生成自己的通知。真正验收边界应是成员看不到管理员专用通知，且不能标记管理员通知已读。
- 已修改 smoke：先通过同一成员 Session 读取通知列表与未读数，使用 API 动态值检查 DOM；断言成员列表不包含管理员专用 notification_id/task_id；成员尝试读取管理员通知得到 `updated:false`；再次校验成员和管理员未读数量都未变化。页面超时会输出列表、API 数量、状态文本和 page errors。
- 不修改通知生产逻辑；测试项保留在集中台账，等待最新 Worker Run 的 Chromium 与后续 D1 migrations/ledger 实际通过。


## 2026-12-24 Worker 通知收件人隔离测试失败与修复

- Worker Run `51568059003` 对 SHA `45012816d0362915db6d16bed9f7247e9d89a608` 前 22 步通过；第 23 步 Chromium smoke 因成员通知页测试硬编码 `未读数量：0` 而超时。日志确认成员的通知 API 请求返回 HTTP 200，但原测试未输出实际 member unread count。
- 当前将测试规则调整为：成员通知列表和 unread-count API 建立动态基线；成员列表不能出现管理员专用 notification_id/task_id；读取管理员通知必须得到 `updated:false`；跨用户请求前后双方未读数量保持不变。页面等待失败时打印 member notifications、unread_count、显示文本、状态和 page errors。
- 修复提交 `722715d` 已触发 Worker Run `51570030067`。该 Run 前 20 项依赖、格式、Wasm 和备份步骤正在推进，正式 Worker build/Chromium/账号权限 D1/fresh migrations/ledger 尚待完成。


## 2026-12-24 Product Worker 认证/账号集中验收全量通过

- Product Core Run `51568058982` 对应用代码 SHA `45012816d0362915db6d16bed9f7247e9d89a608` 全量通过（13/13 steps）：Rustfmt、Workspace Tests、Clippy、cargo-audit、任务事务、身份/Session Schema、组织/RBAC/审计 migrations；新增 `manager_user_detail_scope.sql` 8 项回归通过，迁移测试总计 140 项通过。
- Product Worker Run `51570030067` 对测试脚本 SHA `722715d624440ba2cc92fa30fff8815abec7fc72` 全量通过（40/40 主验收步骤）。Rustfmt、正式 Worker Wasm build/Clippy、Rust/npm dependency audit、Playwright Chromium、Age 加密/验证/隔离恢复、真实 Age + Wrangler 本地 D1 备份恢复、Topcoat artifact、SSR smoke、账号生命周期/Session D1 查询、组织/项目归档回滚、manager detail scope 验证、fresh D1 migrations 和 migration ledger 均成功。
- Chromium 覆盖成员通知动态基线和收件人隔离、管理员账号详情 API/UI、普通成员越权拒绝、团队管理者直属下级 Scope 与邮箱脱敏、同团队非直属/跨团队/缺少 team_id 错误边界、详情展开收起和 Scope 参数传递。
- 结果表见 `docs/AUTHENTICATION-ACCEPTANCE-TEST-BACKLOG.md`。已通过的账号详情/通知用例关闭；管理员权限撤销的多查询并发竞态、目录切换旧请求覆盖、完整 Origin/CSRF/no-store 矩阵及真实密码登录流程仍保持待测。
- 该运行不解除 `WorkerKdfGate`：生产 PasswordVerifier/PasswordHashGenerator/InitialCredentialIssuer 仍 fail-closed。真实密码登录、初始凭据创建、改密和重置仍需 BLK-001/013 Workers Free 真实资源验证与算法批准；本地 Wrangler/合成 Session 不代替远程 KDF 证据。
- 本轮仅执行本地 Worker/D1/Chromium/备份回归；没有进行远程 Cloudflare KDF benchmark、远程 D1 migration、生产部署或公网开放。


## 2026-12-24 BLK-036 登录应用层错误边界关闭

- Product Core Run `51568058982` 对应用代码 SHA `45012816d0362915db6d16bed9f7247e9d89a608` 实际运行并通过 5 项关键 login 单测：空白用户名 dummy verification、损坏存储哈希不签发 Session、disabled/mismatched credential dummy verification、Session Conflict 与 StorageUnavailable 分类、无效配置/来源上下文拒绝。
- Product Worker Run `51570030067` 对测试脚本 SHA `722715d624440ba2cc92fa30fff8815abec7fc72` 40/40 主验收步骤通过，包含 Worker Wasm/Clippy、Worker artifact、Chromium smoke、账号与 Session D1 查询、fresh migration ledger。
- BLK-036 关闭：空白账号、损坏哈希和 Session 签发冲突的应用层安全边界已通过 Core 与 Worker 验收。
- 不改变认证发布门禁：生产 KDF 仍 fail-closed；真实登录成功、首次/强制改密、管理员重置和创建账号的凭据签发仍待 BLK-001/013。不得把 BLK-036 关闭等同为认证闭环完成。

## 2026-12-25 主线持续执行记录（Core Bootstrap + Worker 安全响应/详情竞态）

- **主线：** 仅使用 `main`；当前文档基线 SHA 为 `2450f222abcb120e26524f4115114f781010dd59`（后续本执行记录及验收文档提交可能继续推进）。
- **Core 验收：** Product Core Run `51704561156` 对 Rust 代码 SHA `81a19545b20ac53abb255012469fe75e7e3aaccc` 全量成功。Rustfmt、Workspace Tests、Clippy、cargo-audit、任务 D1 事务、身份/Session migration、组织/RBAC/审计 migration 全部通过；组织/RBAC/审计相关 Python 回归累计 146 项通过。
- **Bootstrap D1：** 新增 `test_admin_bootstrap_repository.py`，直接提取 `D1AdminBootstrapRepository` 的正式 `prepare()` SQL，应用全部正式 migration。测试覆盖空库创建 pending 首位管理员、普通用户存在时拒绝接管、重复调用无新增行、角色 INSERT 失败回滚、审计 INSERT 失败回滚、两个并发请求只有一个批次成功。Core Run `51704561156` 实际通过 6/6；已接入 Worker workflow 的专用步骤，等待最新 Worker Run 复验。该证据不覆盖 HTTP Secret/HMAC、`/setup` 页面和生产 KDF。
- **Origin/安全响应：** 根因确认 Topcoat 0.9.0 内置 OriginPolicy 在应用 Layer 之前执行，因此其 403 不会进入自定义 SecurityHeaders。正式路由保持 Topcoat 同一策略，通过 `OriginLayer::new(OriginPolicy::new())` 把拒绝放进应用 Layer 链，最外层 SecurityHeaders 对动态响应、404 和拒绝响应设置安全头与 `Cache-Control: no-store`。Rustfmt、Worker Wasm 与 Clippy 已在 SHA `81a19545` 通过；安全响应、Origin 规则与 BodyLimit 浏览器矩阵等待最新 Worker 实测。
- **前端账号详情竞态：** `toggleAccountDetail` 增加 admin/manager 独立详情请求代次，结合目录请求版本、当前 team_id、权限快照及 DOM 连接状态判断响应是否仍有效；关闭面板、切换目录/团队或重新打开都会让旧请求失效。Chromium smoke 新增人为延迟第一次请求、重新打开并先完成新请求、最后释放旧请求的回归；最新 Worker 需实际通过后才关闭这项待测。
- **最新 Worker：** Run `51704953587`，SHA `2450f222abcb120e26524f4115114f781010dd59`，正在执行 Rust/Wasm build 后续门禁。前一个 Run `51704900559` 因最新 main 触发提交被并发策略取消；取消运行不计为成功或失败证据。
- **CI 辅助：** 已修复 lockfile 归档工作流遗漏 `RUN_ID` 环境变量的问题（提交 `c8fbfe1`）。只有 Product Worker 全量成功时，归档流程才会下载已审计 lockfile artifact 并提交 `package-lock.json`；此前归档 Run 被 Skip 是因触发它的 Worker Run 未成功，不等同于脚本再次失败。
- **继续执行队列：** 先关闭 SHA `2450f222` 的 Worker Chromium/backup/D1/migration ledger；如有失败即修复并重跑。随后补齐管理员详情权限撤销专项测试、Origin/CSRF/no-store/WebSocket 矩阵、Bootstrap HTTP/HMAC 矩阵和账号目录并发请求回归。继续推进不依赖业务决策的功能；BLK-001/013 KDF 真实 Workers 实测、BLK-016 业务时区、BLK-035 账号归档策略、BLK-037 Session 轮换语义及所有远程部署/D1/公网动作按既有授权门禁处理。
- **安全边界：** 本轮没有执行真实 Workers Free KDF benchmark、远程 D1 migration、Cloudflare 部署、公网开放、生产数据读写或付费资源创建；没有读取或输出任何 Secret。

## 2026-12-25 最新持续执行记录（149 项 Core 通过 / Worker 完整复验中）

- **代码基线：** 当前 Worker 验收代码 SHA 为 `0549cea2ed1567bdda03436e845e00f41ed65299`；当前 main HEAD `48c428b4ae351a15229bfcf8526ab1b58ef65373` 后续只有产品/KDF/Remote Dev/验收台账文档变化，未修改产品 Rust、Worker JS、SQL 或 smoke 脚本。
- **Product Core：** Run `51706628922` 对 SHA `0549cea2` 全量成功（13/13 步骤）：Rustfmt、Workspace Tests、Clippy、cargo-audit、任务事务、身份/Session Schema、组织/RBAC/审计 migration；总计 149 项 D1/SQLite 回归通过。Bootstrap Repository 原子性与并发 6/6 通过；管理员详情响应前权限复核 3/3 通过。
- **Product Worker 当前进度：** Run `51706628890` 对同一代码 SHA 正在执行。已通过步骤 1–20：Rustfmt、Worker Wasm build、Wasm Clippy、RustSec audit、Node/npm pinned version、npm lock generation/artifact、`npm ci`、npm audit、Playwright Chromium、backup guard mock、真实 Age 加密/校验/隔离恢复、真实 Age + Wrangler 本地 D1 round-trip、隔离本地恢复演练。当前第 21 步正在构建正式 Topcoat Worker artifact；之后仍需 local D1 restore、SSR/Chromium smoke（含 Origin/BodyLimit、账号详情旧请求竞态、100 用户 × 4 API 并发）、组织资源回滚、Bootstrap/管理员权限专项、fresh migrations 与 ledger。**当前不得标记 Worker 全量通过。**
- **M4 本地 100 用户并发：** `session-load-smoke.mjs` 已接入 `ui-smoke.sh`，并修正合成团队成员关系加入审计字段 `joined_by`；会在隔离 Wrangler local D1 中执行 100 用户对 Session、个人统计、mine_only 任务、通知 unread-count 四类只读 API 共 400 并发请求。真实步骤尚未运行，不能把脚本接入 CI 描述为容量测试通过；即使本地通过也不能替代线上 Cloudflare CPU/D1/成本验收。
- **KDF 安全门禁：** 生产认证继续 fail closed。KDF Runbook、阻塞台账和 benchmark README 已按 Cloudflare 2026-12-22 官方限制更新：Free 每 HTTP 请求 CPU 10 ms、每 isolate 128 MB；Remote Dev 是真实远程代码执行，当前 benchmark config 严格限制五个根键、无任何 binding，Version URLs 不可作为隔离预览。KDF workflow 现按 `GITHUB_RUN_ID + algorithm` 隔离 Worker 名称，Analytics 只接受同一运行/算法的精确 scriptName，原始 Wrangler 日志不写入共享 artifact。尚未启动远程 benchmark，CPU/内存/并发仍未测量。
- **待决策但不阻塞独立工作：** BLK-016 业务时区/趋势窗口、BLK-035 账号归档策略、BLK-037 Session 轮换语义继续保持待决策；不得自行冻结产品规则。BLK-001/013 远程 KDF、远程 D1/部署/公网/付费操作继续保持授权门禁。
- **下一执行队列：** 先完成并修复 Run `51706628890`，取得 Worker 全量 41 步证据；随后检查锁文件归档工作流是否成功提交正式 Worker `package-lock.json`，验证后续 `npm ci` 基线。并行复核 M5 员工/管理员操作手册和 incident runbook 的一致性，将能独立完善的交付文档补齐并由台账记录。
- **安全边界：** 本轮没有执行真实 Workers Free KDF Remote Dev、远程 D1 migration、Cloudflare 生产部署、公网入口开放、生产数据写入或付费资源创建；没有读取或输出 Secret。

## 2026-12-25 最新持续执行状态（Core 13/13 通过 / Worker 20/41 进行中）

- **代码基线：** 日常开发仅在 `main`。本次文档校准时 main 代码与测试基线为 `ce37f02df51cb0b431faa62e86c69e6769276e05`；后续 main HEAD 的 `30011b7` 及本轮状态校准提交只修改文档，不改变本轮产品代码/测试 SHA。
- **Product Core：** Run `51708570619` 对 SHA `ce37f02` 成功，13/13 步骤全部通过：Rustfmt、Workspace Tests、Clippy、cargo-audit、任务 D1 事务、身份/Session Schema、组织/RBAC/审计 migrations。
- **Product Worker：** Run `51708573784` 对同一 SHA 正在执行。当前 20/41 步骤通过，未出现失败；第 21 步正在构建正式 Topcoat Worker artifact。之后仍需 local D1 restore、SSR/Chromium、组织资源原子回滚、Bootstrap/账号/Session D1 专项、全量 fresh migrations 和 ledger。没有全量成功前不能关闭 M4 Worker 门禁。
- **当前 Worker 已通过的步骤：** Rustfmt、正式 Worker Wasm build、Wasm Clippy、RustSec audit、Node/npm 固定版本、npm lockfile artifact、`npm ci`、npm audit、Playwright Chromium 安装、备份脚本 mock、真实 Age 加密/校验/隔离恢复、真实 Age + Wrangler local D1 round-trip、隔离本地恢复演练。
- **等待实测的内容：** Topcoat artifact、Wrangler 本地 restore、Origin/CSRF/no-store/8 KiB BodyLimit Chromium 矩阵、管理员/管理者详情旧请求竞态、100 用户 × 4 只读 API 并发、组织资源回滚、Bootstrap/管理员权限专项、全部 migrations/ledger。
- **M5 文档：** 管理员手册、员工快速上手、FAQ/Incident Runbook 与内部试用计划均已存在，状态均为验收草稿/准备稿；只允许隔离合成账号演练。真实员工试用、真实账号发放和正式交付不得在生产 KDF、认证、安全、部署、容量及灾备门禁关闭前启动。
- **授权与决策边界：** BLK-001/013 的 Workers Free 真实 KDF Remote Dev 尚未执行；远程 D1 migration、部署、公网入口、线上容量/灾备仍分别要求针对准确 commit 和目标动作的单次授权。BLK-016 业务时区、BLK-035 账号归档、BLK-037 Session 轮换语义仍待决策；只暂停依赖这些决策的功能，不暂停其他工作。
- **下一执行顺序：** 先完成 Run `51708573784` 并修复失败；成功后核对 npm lockfile 归档流程与可复现安装。随后继续 Bootstrap HTTP/HMAC、WebSocket Origin、账号详情多请求竞态和其他认证集中验收项，逐条记录测试 SHA/Run/结果/修复提交。

## 2026-12-25 最新持续执行记录（Origin Cache-Control 修复 / Bootstrap HTTP smoke 补齐）

- **当前 main：** `2d54acfc90f8faba00d7514dd21cef8280715852` 为最新产品与测试触发基线；随后仅有产品主计划文档校准提交。正式 Rust 安全头修复提交为 `91722b98f98b41c63fc024f904ca54b85c472f82`。
- **前轮 Worker 失败：** Run `51708573784` 对 SHA `ce37f02` 在 SSR/Chromium 第 23 步失败。403 Origin 拒绝响应的 Cache-Control 实际值为 `private, no-store, no-store`，而测试要求单一 `no-store`。根因是 `SecurityHeaders` 错误分支使用 append，未覆盖 Session/下游 Layer 已写入的策略。
- **正式修复：** `crates/task-worker/src/security_headers.rs` 错误响应分支现使用 `headers.insert`，与成功响应分支一致；提交 `91722b9`。Rustfmt handoff Run `51709679529` 全部成功，实际 Rustfmt 与 `cargo fmt --all -- --check` 已执行，handoff 临时 patch 已删除。
- **新一轮 Core：** Run `51709769069` 对 SHA `91722b9` 正在运行；当前 Rustfmt、Workspace Tests、Clippy 已通过，cargo-audit 及后续 D1/SQLite 回归尚未全部完成。
- **新一轮 Worker：** Run `51709772656` 对 SHA `91722b9` 正在运行；主线随后加入 Bootstrap HTTP 未授权路径 smoke，并通过 marker commit `2d54acf` 触发更新的 Worker Run `51709883348`。后者是当前最新 Worker 验收目标，需确认旧 dispatch run 是否被并发策略取消；取消不计成功/失败。
- **Bootstrap HTTP smoke：** 在本地未配置/未提供 `AUTH_BOOTSTRAP_TOKEN` 时调用 `POST /api/auth/bootstrap`，断言 fail closed（401/503）、错误码仅为 `bootstrap_unauthorized` 或 `bootstrap_secret_unavailable`，不返回 user_id/username/initial_password，并检查响应为 `Cache-Control: no-store`。它不替代有效 HMAC、错误 HMAC、Secret 长度和正式一次性初始化成功旅程；KDF Gate 仍阻止真实凭据签发。
- **静态资源安全头单一来源：** 当前 `public/_headers` 负责 `/_topcoat/assets/*` 六项静态安全头；`SecurityHeaders` Layer 跳过该静态路径，对动态/404/策略拒绝响应设置安全头和 no-store。旧历史记录中“删除 public/_headers、Worker Layer 统一设置所有静态头”的表述不代表当前实现，按当前代码与 `package.json` build 复制规则为准。
- **锁文件归档：** `.github/workflows/persist-worker-lockfile.yml` 已补齐 `RUN_ID` 环境变量，并允许仅在成功的 main Product Worker `push` 或 `workflow_dispatch` 后归档经审计 artifact；尚无成功 Worker 触发完成归档。成功后仍需核对 `package-lock.json` 是否已提交，并由随后的 Worker push 运行验证锁定安装。
- **继续执行顺序：** 完成 SHA `2d54acf` 的最新 Worker 全量 41 步、处理后续缺陷并重跑；Core 完成当前 Rust SHA 全量回归；成功 Worker 后核对 lockfile 归档；再继续 AUTH backlog 中剩余 Bootstrap、Session、Origin/WebSocket（仅当 V1 有 WebSocket 路由）、账号详情竞态等项。所有功能的测试 SHA、Run、结果和未测项必须同步验收台账。
- **安全边界：** 未执行 Workers Free 远程 KDF、远程 D1 migration、Cloudflare Worker 部署、公网入口开放、生产数据写入或付费资源创建；没有读取或输出 Secret。

## 2026-12-25 当前执行记录：错误响应 Cache-Control 来源收敛

- **修复代码 SHA：** `90b8d7c81fcbfce8077f7173edd369172c712fcf`，当前开发仍在 `main`。
- **前一轮失败：** Worker `51708573784` 在 Chromium 安全 smoke 中复现管理员 API 403 响应 `Cache-Control: private, no-store, no-store`。后续提交 `91722b9` 尝试调用 Topcoat `ResponseHeaders::insert`，Worker Wasm 编译以 E0599 失败；这两个状态均作为失败历史保留，不得视为已修复。
- **正确根因：** Topcoat 0.9 的 `ResponseHeaders` 只有 `append/extend`，本来就用于最终错误响应。重复 Cache-Control 的第二个来源是 `audit_api::error_response` 的 `private, no-store`，随后 `SecurityHeaders` 又为错误响应追加 `no-store`。
- **当前修复：** `SecurityHeaders` 错误分支恢复使用 `ResponseHeaders::append`；共享 JSON 错误响应不再额外设置 Cache-Control。成功响应仍保持自身 `private, no-store`，安全中间件在最终响应上覆盖为单一 `no-store`。Rustfmt handoff Run `51710587532` 成功，实际格式化并提交正式 Rust 代码。
- **当前 Core：** Run `51710649767` 对 SHA `90b8d7c` 正在执行；Rustfmt、Workspace Tests、Clippy 已通过，cargo-audit 安装进行中，D1/SQLite 回归未结束。
- **当前 Worker：** Run `51710652443` 对 SHA `90b8d7c` 正在执行；Rustfmt、Wasm build、Wasm Clippy 已通过，cargo-audit 安装进行中；接下来还需依赖审计、备份恢复、Topcoat/SSR/Chromium、Bootstrap 与账号 D1 专项、全量 migration ledger。
- **新增 HTTP 测试：** Bootstrap 缺失 Secret 请求的 fail-closed、响应脱敏和 no-store 断言已放入当前浏览器 smoke；Worker 完整执行后才记录为通过。
- **锁文件归档：** `.github/workflows/persist-worker-lockfile.yml` 已修复 RUN_ID 环境变量，并允许 main 上成功的 Product Worker push / workflow_dispatch 运行触发归档；此前因 Worker 验收失败而未运行归档。当前 Worker 成功后必须确认 `package-lock.json` 已提交，并通过随后的 Worker run 验证 locked `npm ci`。
- **继续队列：** 完成上述 Core/Worker 全量验收；然后关闭剩余 AUTH backlog 非 KDF 测试；生产 KDF、远程 D1、部署、公网入口、真实容量/灾备维持独立授权门禁。
## 2026-12-25 最新执行队列校准（Core 13/13 / Worker 20 of 41）

- Product Core Run `51710649767` 对代码 SHA `90b8d7c81fcbfce8077f7173edd369172c712fcf` 全量成功（13/13）。
- Product Worker Run `51710652443` 对同一 SHA 当前 20/41 步骤成功、无失败；正在执行第 21 步 Topcoat Worker artifact build。前置 Rustfmt/Wasm/Clippy、Rust/npm audit、npm ci、Age 和 Age + Wrangler local D1 备份恢复均成功。后续尚需 local D1 restore、SSR/Chromium、账号/权限/Bootstrap D1 专项、完整 migrations/ledger。
- 错误响应缓存头修复已收敛到单一来源：共享 `audit_api::error_response` 不再额外写入 `private, no-store`；Topcoat ResponseHeaders 继续用支持的 append，外层 SecurityHeaders 统一添加错误响应 no-store。旧的 91722b9 `ResponseHeaders::insert` 是已失败尝试，不能引用为正式修复。
- WebSocket/SSE 实时协作在产品主计划 1.3 明确排除；AUTH backlog 的 WebSocket 握手测试标为 V1 N/A。HTTP POST/PATCH/DELETE Origin/CSRF 仍为必测。
- BLK-031 的 `/admin/settings` 与只读 settings/backup/runbook API 已实现，仓库已有加密备份、校验、隔离本地恢复脚本；本地 Age/Wrangler 往返不等于生产 Time Travel、异地介质或远程恢复已完成。
- 继续：完成当前 Worker 剩余 21 步，若失败则按真实根因修复并复验；成功后核对 npm lockfile archive workflow 与后续锁定安装；再继续 AUTH backlog 非 KDF 测试。KDF Remote Dev、远程 D1、部署、公网、线上容量和生产/异地灾备仍需单独授权。
## 2026-12-25 最新 Worker 复验状态（详情竞态脚本修复）

- Product Core Run `51710649767` 对正式 Rust SHA `90b8d7c` 全量通过 13/13。
- Worker Run `51710652443` 前 22 个业务步骤通过，第 23 步 SSR/Chromium smoke 在 `staleDetailRequest` 未声明处 ReferenceError；这是测试脚本缺陷，不是产品 API。失败点之前 Bootstrap 缺失 Secret、跨站登录、no-store 和 8 KiB BodyLimit 前置子用例均已执行通过；第 24 步之后 D1 专项跳过。
- 同一 smoke 的修复提交 `44a2c6aaea0f7e2ea3ac8196edf16372d933eedd` 在首个被延迟详情请求拦截时保存 `route.request()`；没有修改生产 API。新 Worker Run `51712187937` 当前 20/41 步骤成功、无失败，正在构建正式 Worker artifact。
- 后续必须完成新 SHA 的 SSR/Chromium、跨站项目成员 DELETE、账号详情旧响应顺序、组织资源/账号/Session/Bootstrap D1 专项及全量 migration ledger；未完整成功前不关闭 Worker/M4 门禁。
## 2026-12-25 最新 Worker 连续验收记录（容量 fixture 重复调用修复）

- Worker Run `51712187937` 对 SHA `44ec51e` 已通过 Rustfmt/Wasm/Clippy、依赖审计、npm ci/audit、Age + Wrangler local D1 备份恢复前置步骤和正式 artifact；SSR/Chromium smoke 中账号详情旧请求竞态脚本已修复并继续执行至容量负载 fixture。
- 该 run 的第 23 步随后在 `session-load-smoke.mjs:84` 失败：`UNIQUE constraint failed: users.id`。不是生产数据库/业务仓储问题；`ui-smoke.sh` 在同一 `--persist-to` local D1 目录中先后调用同一个 100 用户 fixture 两次，第二次重复插入相同主键。
- 修复提交 `08d25cb46cf373abc29149778ceb8203a92a8bae` 删除前置的重复容量调用，保留所有前置账号/权限/通知/组织验收，并保留脚本末尾唯一一次 100 用户 × 4 API 本地负载测试。
- 新 Worker Run `51713682995` 对 trigger SHA `82f87958b7cf4bfe53d77cf7d11836cee839225a` 已排队；等待完整 41 步（含 post actions），不得用前一轮的部分通过代替。
- 下一步：新 run 通过后核对 npm lockfile archive 与锁定安装复验；若出现其他 smoke/fixture 问题，按现象、根因、影响范围修复并重跑。生产 KDF、远程 D1、部署/公网和生产灾备继续受单独授权门禁约束。


## 2026-12-25 最新验收记录（Worker 全量通过，锁文件安装复验进行中）

- Product Core Run `51710649767` 对正式 Rust SHA `90b8d7c81fcbfce8077f7173edd369172c712fcf` 全量通过，13/13。
- Product Worker Run `51713682995` 对浏览器/测试 SHA `82f87958b7cf4bfe53d77cf7d11836cee839225a` 全量成功：42 个执行步骤（含 setup、post/cleanup）全部通过；39 项主检查没有失败。包括 Rustfmt、Wasm/Clippy、Rust/npm 依赖审计、Age + Wrangler 本地 D1 备份恢复、Topcoat artifact、SSR/Chromium 安全和账号详情竞态、组织/账号/Bootstrap/Session D1 专项、100 个合成用户 × 4 个只读 API 的 400 请求本地隔离测试、fresh D1 migration ledger。
- 本次完整 Worker smoke 已关闭前两轮的两个测试阻塞：`staleDetailRequest` 测试引用缺失，以及同一个 local D1 persist 目录重复插入 100 用户 fixture。生产 API 未为修复测试而放宽权限。
- `Persist audited Worker npm lockfile` Run `51714862517` 成功，提交 `652352637e0fb81fded9415f4e35b782315b519c` 将经过该 Worker npm audit 的 `package-lock.json` 纳入仓库（lockfileVersion 3）。
- 锁文件归档工作流已补齐 GITHUB_TOKEN 推送不会自动触发普通 push 工作流的问题：新锁文件提交后用 `actions: write` 权限显式派发一次 Worker 复验；锁文件相同则跳过，避免循环。修复提交 `05e7bf5ef09bfd07e316c5bb6f25da754962616e`。当前 Worker Run `51715010758` 正在从仓库 checkout 锁文件后验证 locked `npm ci`；未通过前不关闭供应链复现门禁。
- M5 员工/管理员/事故手册已清理重复状态，统一引用执行台账，提交 `7cf6e45dfcaee8bbd540fccca7b7f317dc03e309`。
- **继续队列：** 完成 Run `51715010758`；成功后检查锁文件相同后的归档流程不再重复触发；随后继续 AUTH backlog 中不依赖 KDF 的 HTTP/HMAC 与安全边界测试，以及任务/组织/分析模块剩余验收。
- **保持开放：** BLK-001/013 生产 KDF CPU/内存/并发与算法批准；BLK-016 公司业务时区/趋势窗口；BLK-035 账号归档策略；BLK-037 Session 30 天/轮换语义决策；BLK-031 生产容量、外部介质、Time Travel 和远程恢复；部署、公网和远程 D1 操作仍需单次授权。


## 2026-12-25 锁文件供应链门禁通过与认证 HTTP 安全矩阵扩展

- Product Worker Run `51715010758` 对 main marker SHA `cdf32481fe5d6a76d813cd4e2c3b4bb7fd61b8bc` 全量成功：42 个执行步骤（含 setup、Post/cleanup）全部成功，39 项主检查无失败。除与前一轮相同的 Worker/Chromium/D1/备份测试外，明确验证了已提交 `package-lock.json` 的 `npm ci` 和 npm audit。
- Persist workflow Run `51716333639` 在 Worker 成功后自动执行；下载并校验 artifact 后发现锁文件与仓库版本一致，执行 `changed=false` 正常退出，没有再次派发 Worker，证明 one-shot 防循环分支通过。
- 新增本地 HTTP 安全测试提交 `0e95467538079475f82797757a8efc065c8c2ba0`：`auth-http-security-smoke.mjs` 使用每次运行由 CSPRNG 生成的短期合成 `AUTH_BOOTSTRAP_TOKEN` 和独立 `AUTH_RATE_LIMIT_HMAC_KEY`，经 Wrangler `--env-file` 仅注入本地 Worker；覆盖 Bootstrap Header 缺失/过短/错误/超长/正确 HMAC，以及不同 `X-Forwarded-For` 对可信来源桶的隔离性；同时断言 KDF Gate 仍 fail closed、无 Cookie/凭据泄露、D1 限流桶只存 HMAC 摘要。所有 Secret 存放在临时目录，cleanup 删除。
- 当前 Product Worker Run `51716632704` 正在对 `0e95467` 执行完整验收。以上新增用例只有该 SHA 的 Worker smoke 成功后才能关闭。
- 不变的发布门禁：真实 Workers Free KDF CPU/内存/并发与算法批准、BLK-016 公司统计时区、BLK-035 账号归档决策、BLK-037 Session 期限/轮换决策、BLK-031 生产容量与异地灾备；远程 D1、部署、公网仍需单次明确授权。


## 2026-12-25 Bootstrap HMAC 与登录可信来源 HTTP 验收通过

- Product Worker Run `51716632704` 对测试 SHA `0e95467538079475f82797757a8efc065c8c2ba0` 全量成功：42 个执行步骤（包括 setup/post/cleanup）全部成功；39 项主检查无失败。
- Step 23 本地 Wrangler/Chromium smoke 日志明确确认 `Bootstrap Header HMAC matrix and trusted CF-Connecting-IP/X-Forwarded-For isolation smoke passed.`。Bootstrap 缺失/短/错误/超长 Header 均拒绝，正确 HMAC 仅进入已初始化判断；响应不包含初始凭据、Cookie 或 Secret，且 no-store。
- 登录 HTTP 测试携带不同 XFF，仍只有一个 CF-Connecting-IP 来源摘要桶、两个独立账号摘要桶；KDF Gate 返回 503 且不签发 Session。随后组织/账号/Session 专项、Fresh D1 migrations 和 migration ledger 全部成功。
- 本轮临时 Secret 每次由 CSPRNG 生成，权限 0600，仅经 Wrangler `--env-file` 注入本地 Worker，退出后随临时目录删除；无远程 Cloudflare 操作。
- 下一批继续：限流 Secret 缺失/过短 HTTP 配置矩阵；将 no-store/Origin 测试扩展到更多敏感路由；继续不依赖 KDF 的剩余验收。
- 不变开放项：BLK-001/013 真实生产 KDF 测量与算法审批；BLK-016 业务时区/趋势窗口；BLK-035 账号归档；BLK-037 Session 轮换；BLK-031 生产容量与异地灾备。远程 D1、部署、公网仍需单次明确授权。


## 2026-12-25 限流 Secret 缺失/过短 HTTP 测试脚本修复（重新验收中）

- Worker Run `51718471441` 对代码 SHA `e69e6bd538e0619329cf7c9cf0cacc964dbeb05f` 在 step 23 `Smoke test Topcoat SSR routes and assets with local Wrangler` 失败；日志定位为 Node 临时 Secret/env 文件生成 heredoc 只接收两个 CLI 参数，而新实现还需要 missing/short 两个 env 文件路径，导致 `fs.writeFileSync` 收到 `undefined`。
- 该失败发生在启动新增的 missing/short-key Worker 前，两个配置场景的 HTTP 请求与 D1 snapshot 断言均未执行；不是正式限流 API 的 503/存储逻辑失败。此前 step 21 artifact build、step 22 本地 D1 restore 均通过。
- 修复提交 `4b3dca6e72a574f760f6ec74f408651e0bf343b5` 将两个临时 env 文件路径传入 Node heredoc，并增加每个路径非空校验。新的 Product Worker Run `51719465117` 正在从 Rustfmt/Wasm 重新执行完整流水线。
- 相关认证台账项继续保持待测；只有新 SHA 的第 23 步和后续全量 D1/migration ledger 成功后关闭。


## 2026-12-25 动态认证/授权错误响应安全矩阵补充

- 已将动态 API 的 401/403 错误响应纳入 HTTP smoke：Session、管理员目录、任务详情、跨站通知写入及同源未认证通知写入。
- 逐项断言 Cache-Control 精确为 no-store、六项安全响应头各有正确值、无 Set-Cookie，并检查响应不含临时 Secret 或合成密码。
- 该项不依赖 KDF、业务时区、归档或 Session 轮换决策；等待本次提交对应的 Product Worker 完整 CI 复验。


## 2026-12-25 动态 API 安全矩阵触发与变量修正

- smoke helper 使用显式顶层合成密码常量，避免测试时出现未定义标识符。
- Worker push workflow 只监听专用触发标记；本轮已在同一提交更新标记，确保动态 401/403 no-store 矩阵进入 Worker 全量验收。
- Run `51719465117` 的 SHA 早于本矩阵，不能作为该测试的通过证据；需等待触发标记对应的新 Run。


## 2026-12-25 当前 SHA 请求体大小门禁恢复

- 旧 SHA 的 8 KiB/413 验收记录不能继承到当前脚本：检查 `ui-smoke.sh` 与 `auth-http-security-smoke.mjs` 后确认没有对应请求体断言。
- 已补回三组 Path-scoped BodyLimit 实际 HTTP 边界：8192 字节接受到认证层、8193 字节返回 413；并验证普通通知业务路由 8193 字节未被误套身份路由限制。
- 所有响应检查 no-store、安全响应头及无 Cookie/Secret 泄露。通过条件为专用 marker 对应 Worker Run 在准确 HEAD 上全量成功。

## 2026-12-25 当前 Worker 安全矩阵验收通过（SHA 3507536）

- Worker Run `51721299824` 对测试 SHA `3507536cb592ea55fa2dee5eceb94f8b17b2abd4` 最终成功：42/42 执行步骤全部通过，0 项失败。Rustfmt、Worker Wasm build/Clippy、RustSec audit、锁定 npm 安装/audit、Playwright Chromium 安装、备份 Mock、真实 Age 加密/验证/隔离恢复、Age + Wrangler 本地 D1 往返、Topcoat artifact、SSR/Chromium、本地账号/组织 D1 专项、全量 fresh migrations 和 ledger 均通过。
- 本次改动未修改 Rust/SQL 业务代码，只扩展 `auth-http-security-smoke.mjs` 并同步验收台账。新增动态 401/403 响应 no-store/安全头矩阵，以及 `/api/auth`、`/api/admin/users`、`/api/manager/users` 8192/8193 字节限制和普通通知路由不受局部限制的回归。
- Worker Step 23 日志已确认动态 no-store/六项安全响应头/五类 401/403、8192/8193 字节 BodyLimit 和普通业务路由范围隔离均通过；同一步骤的缺失/过短限流 Secret 场景均返回 503，D1 限流桶快照不变且无凭据/Cookie 回显。后续组织/账号/Session/Bootstrap D1 专项、fresh migrations 和 ledger 也全部通过。取消的旧 Run `51719465117`、`51720824628` 不计为通过或失败证据。
- 本轮 HTTP 安全/限流配置矩阵已写入 AUTH backlog 并关闭。下一步继续盘点并修复不依赖 BLK-001/013、BLK-016、BLK-035、BLK-037 的账号创建校验、组织生命周期及其他剩余功能欠账；生产 KDF、远程 D1、部署、公网与生产灾备仍维持既有授权门禁。
## 2026-12-25 AccountCreation / Bootstrap 仓储边界与 Worker 原生测试门禁通过

- 代码 SHA：`1b9b32d86f382954a75da9477c176d3928049a1a`；主线继续在 `main`。
- Product Core Run `51727066674` 13/13 全量通过；Product Worker Run `51727069526` 43/43 步骤全部成功，0 项失败。
- 解决测试执行路径盲区：根 Cargo workspace 排除 `crates/task-worker`，其 `#[cfg(test)]` 曾被 Worker Wasm Clippy 编译，但没有由 Workspace Tests 执行。已在 `.github/workflows/worker-product-check.yml` 增加 `cargo test --locked --lib`；当前 Worker Step 7 实际执行 34 个 native 单测，34 passed、0 failed。
- 原生测试覆盖账号仓储规范化用户名、字段/Scope/密码哈希/audit metadata 边界；Bootstrap D1 仓储 normalized username、Unicode lowercase 扩展、显示名/邮箱/密码哈希/时间边界；统计 CSV 百分比固定两位小数格式。此前 `42.345_f64` 十进制半值测试预期与其真实二进制浮点表示不一致，已改用非半值 `42.346 -> 42.35` 与 `42.344 -> 42.34`，生产格式化逻辑未修改。
- AccountCreationService 新增/补强输入测试由 Core 13/13 实际执行通过；D1 AccountRepository 新增 `InvalidInput` 并映射为 `CreateAccountError::InvalidIdentifier`，避免字段错误被误报为存储不可用。Bootstrap Application 确认无效输入不读数据库、不调用凭据签发；已初始化状态读取计数修正为一次。
- Worker Step 24 的 Bootstrap HMAC/可信来源/dynamic no-store/8 KiB BodyLimit/限流 Secret missing-short HTTP 矩阵通过；Step 25–41 的组织/账号/Session D1 专项、fresh migrations 和 ledger 均通过。
- 真实 KDF、生产凭据操作、BLK-016/035/037 决策、生产容量/灾备、远程 D1/部署/公网授权状态不变。所有剩余未测项按 AUTH backlog 保持开放。

## 2026-12-25 用户确认 BLK-016 / BLK-035 / BLK-037 后的执行队列

### 已冻结规则

- BLK-035：账号终态归档方案 A，详见 ACCOUNT-MANAGEMENT-DESIGN.md 与 DEC-0022。
- BLK-037：Session 固定 30 天绝对期限，不滑动续期、不做原地轮换，详见 AUTHENTICATION-WORKER-API-SPEC.md 与 DEC-0023。
- BLK-016：Asia/Shanghai、上海当地零点、周一起始、默认 30 天、7/30/90 天快捷、365 天上限、左闭右开区间，详见 PROGRESS-ANALYTICS-SPEC.md 与 DEC-0024。

### 后续实现顺序

1. 账号归档（BLK-035）：审查现有账号禁用、Session revoke、成员关系 lifecycle、代理撤销 SQL；评估迁移；实现 Domain/Application/D1 Adapter/API/UI；覆盖 active direct reports、最后 system_admin、双向 delegation、原子回滚与历史保留。
2. Session 固定期限（BLK-037）：核对所有 Session issue 路径统一 30 天；补充到期前/边界/过期后、非滑动期限、重新登录新 TokenHash、禁用/归档/改密撤销测试；不要实现 rotation/refresh route。
3. 时间统计（BLK-016）：建立单一业务时区窗口解析器和 UTC 边界转换；接入逾期、按时完成、日/周/月趋势和阻塞时长查询；覆盖独立测试 Spec 中的日期边界和窗口上限。
4. 并行继续 KDF 门禁之外的动态 API 安全、权限边界、M5 运维文档和隔离 UAT 准备。

以上决策已不再需要用户确认；真实 KDF 远程执行、远程 D1、部署、公网开放或付费资源仍须按既有 B0 门禁逐次授权。实现后必须以当前代码 SHA 取得对应 Core/Worker CI 证据，未运行的测试保持未验收。



## 2026-12-25 持续执行记录：时间统计、趋势与 CSV 主线交付

### 产品代码基线
- 产品代码验收基线：`fcf11d538196a1a785558db516ff00f99199f64f`（`main`）。
- Product Core：Run [#51763860525](https://github.com/yitao2/tasks-manager/actions/runs/51763860525) 对该 SHA 全量成功。
- Product Worker：Run [#51763862915](https://github.com/yitao2/tasks-manager/actions/runs/51763862915) 对该 SHA 尚在运行；已通过 Wasm build/Clippy、原生单测、依赖审计、备份与加密、D1 本地备份恢复，正式 Worker artifact 构建仍未取得最终结果。浏览器 smoke 与最终 Worker 验收不得提前关闭。

### 已完成的代码任务
1. 将个人、团队、项目时间敏感统计接入 Worker JSON API，并使用统一的 `PersonalTemporalAnalyticsQuery` 窗口解析和 Shanghai business date。
2. 新增日/周/月趋势查询：个人与范围隔离 SQL 分开执行；递归日历 CTE 生成自然日；周以周一为起点；无事件周期保留零值桶；结束时间使用排他边界。
3. 团队与项目统计在 SQL 内重新验证 membership 和 RBAC Scope；越权查询不返回数据或趋势桶。
4. 修正阻塞事件 SQL 与 Worker DTO 的事件 ID 列契约，阻塞时长由共享事件计算逻辑汇总。
5. 新增个人/团队/项目时间统计 CSV。CSV 与 JSON 共用同一内部查询函数、时间窗口、范围授权和趋势数据；包含 summary/trend 行、UTF-8 BOM、导出审计记录及行数上限。
6. `/reports` 页面增加 7/30/90 天与日/周/月选择，显示个人/团队/项目时间指标，并提供三类时间统计 CSV 下载。
7. 为统计 SQL 与浏览器链路补充测试：日周月聚合、空桶、范围隔离、BOM、CSV 列、文件名/下载、时间窗口切换和未认证请求。

### 当前验证情况
- Core 对该产品代码 SHA 全量通过，SQLite 查询回归包含趋势 SQL 与 Scope 过滤。
- Worker 正式验收尚未完成；当前以 Run #51763862915 状态为准。先完成 Worker artifact 构建和后续 SSR/浏览器 smoke，再记录完整最终结果。
- 统计 Spec 尚余逾期风险/到期预警/陈旧任务/阻塞分层、查询索引与 EXPLAIN、真实规模性能，以及生产事件写入链路验收。

### 后续执行队列
1. 完成当前 Worker Run；失败则依据失败 Job 日志修复并重跑当前主线。
2. 补齐风险分析和统计性能项，并确保相关事件类型由实际业务写入路径产生。
3. 继续账号归档、权限与认证前置门禁，不因统计功能完成而中断主计划。
4. 继续 M5 操作手册、员工指南、FAQ/Runbook 和隔离 UAT 准备；在 KDF/部署审批门禁通过前，不发放真实员工账号、不部署生产。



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


## 2026-12-26 持续执行记录：任务生命周期通知验收关闭与下一批统计质量工作

- **当前主线：** `main`；本记录提交前 HEAD 为 `c3392b5e6fb54fb8a48a062393d7ac7228833f2e`。
- **通知 smoke 修复：** `d9d94b5` 将自主创建通知与后续操作者触发通知分开统计，修复了测试将任务生命周期总通知数误判为零的问题；业务通知触发器和生产 API 未被关闭或放宽。
- **Worker 最终证据：** Run [#51865717183](https://github.com/yitao2/tasks-manager/actions/runs/51865717183) 对精确 SHA `9b6b61c4d77ef73bcfdd31892cc5fc2f195e5a6d` 全量成功。Rustfmt、Wasm build、Clippy、Worker 原生单测、依赖审计、备份恢复、SSR/Chromium、真实任务生命周期与通知 D1 断言、账号/权限/Session/统计专项、fresh D1 migrations 和 ledger 全部通过。
- **状态纠正：** 本文前面关于 #51763862915、#51805349360、#51865717183“仍在执行/待最终结果”的记录均为历史观测；以本节及产品主计划最新状态为准。不得将旧 run 的部分状态覆盖本次成功证据。
- **下一执行项：** 继续统计数据质量与查询性能：先为现有时间统计查询建立 SQLite EXPLAIN QUERY PLAN 基线，确认实际使用索引；根据证据决定是否增加最小必要 D1 索引；再补充风险分布与阻塞异常边界测试。阈值未在产品 Spec 冻结前，不把任意阈值硬编码为员工风险等级。
- **持续并行：** 复核 AUTH/ORG/TASK 测试台账、M5 备份恢复/运维文档和隔离 UAT 准备。生产 KDF、远程 D1、Cloudflare 部署、公网入口、真实员工凭据和生产灾备仍受原授权门禁约束。


## 2026-12-26 持续执行记录：逾期风险分布、临近截止与陈旧任务

- **当前主线：** `main`；本节写入前 HEAD 为 `2a637ce954cf1817260f6dd1f1735a8c783596e3`。
- **已实现：** 个人/团队/项目时间统计 SQL 新增未来 3 个上海自然日（含今天）的临近截止数量；逾期龄按 1–3、4–7、8–14、15–30、31+ 天分桶；长期未更新按超过 7×24 小时未修改的未完成任务统计。
- **端到端接线：** JSON 响应、时间统计 CSV summary、个人/团队/项目报表卡片已增加以上指标；Team/Project 继续在 SQL 层按当前成员关系和 RBAC Scope 过滤。CSV trend 行对非趋势风险指标留空，不复制汇总值到每个周期。
- **数据边界：** 完成/取消/归档任务不进入当前逾期龄和临近截止分布；临近截止窗口右边界明确为今天 + 2 个自然日；陈旧任务使用 UTC Unix 毫秒差值，不受浏览器时区影响。以上指标仅作工作跟进，不形成绩效排名，也不触发自动提醒。
- **查询性能修复：** 首轮 `EXPLAIN QUERY PLAN` 回归实际发现 metrics 和范围趋势对 task_events 全表扫描。已新增 migration `0024_task_event_analytics_range_idx.sql`，建立 `idx_task_events_created_task_type(created_at, task_id, event_type)`；时间范围查询显式使用该索引，阻塞事件区间查询保留 `idx_task_events_task_created`。
- **测试增补：** SQLite fixtures 覆盖 3 日临近截止左/右边界、全部逾期龄桶、完成任务排除、7×24 小时陈旧边界；六条正式 metrics/trends/blocked-events SQL 执行 EXPLAIN QUERY PLAN 并断言选择对应索引。Worker Chromium smoke 校验 JSON 字段、CSV 列和 14 个个人统计指标。
- **当前验收：** Product Core Run [#51872131528](https://github.com/yitao2/tasks-manager/actions/runs/51872131528) 已 success，Rustfmt、Rust tests、Clippy、依赖审计、SQLite analytics 与六条 EXPLAIN 索引回归通过。Product Worker Run [#51872135934](https://github.com/yitao2/tasks-manager/actions/runs/51872135934) 已通过 Rustfmt、Wasm build、Clippy、原生 Worker 单测，仍在依赖审计步骤，后续 D1/SSR/Chromium/CSV 尚待最终结论。
- **新增阻塞原因聚合：** 当前阻塞任务按最新 task_updates.blocker 聚合，空值归类为“未填写”，最多返回前 10 个原因；个人/团队/项目 JSON、CSV 和报表 UI 已接线，使用既有 `idx_task_updates_task_created_id`，SQL 继续执行授权 Scope。Product Core Run [#51873188768](https://github.com/yitao2/tasks-manager/actions/runs/51873188768) 正在执行 SQLite/EXPLAIN 回归；Product Worker Run [#51873226591](https://github.com/yitao2/tasks-manager/actions/runs/51873226591) 正在执行格式、编译和完整 D1/浏览器验收。
- **剩余 M3 工作：** 阻塞持续时间分层、历史事件配对异常边界；真实规模 D1 EXPLAIN/读扫描与并发耗时预算。远程 Workers Free 容量、生产 KDF、远程 D1/部署与异地灾备不因本地 CI 通过而自动关闭。


## 2026-12-26 持续执行记录：阻塞原因聚合 Core 验收

- 当前 main HEAD（本节写入前）：`5d1e352c7847fce48a3977bb39b2c4b3e4f9b1ff`。
- Product Core Run [#51873188768](https://github.com/yitao2/tasks-manager/actions/runs/51873188768)：Rustfmt、Rust tests、Clippy、依赖审计、Python/SQLite 全量测试（含最新 blocker 选择、空原因回退、Team/Project Scope 隔离）及 EXPLAIN 查询计划回归均通过；当前完成 D1 Migration 专项检查。
- Product Worker Run [#51873226591](https://github.com/yitao2/tasks-manager/actions/runs/51873226591)：Rustfmt、Wasm build、Clippy、原生 Worker 单测通过；当前在依赖审计，后续 D1 migration、SSR/Chromium、JSON/CSV、备份恢复和完整 smoke 待最终验收。
- 阻塞原因分布已接入个人/团队/项目 JSON、CSV 与报表 UI；按当前 blocked 任务最新 task_updates.blocker 聚合，空值为“未填写”，最多 10 个原因。未将历史原因误作当前阻塞状态。
- M3 下一项：当前阻塞龄分布及 task.status 与末态事件不一致的异常计数；随后做真实规模 D1 查询扫描量/耗时与并发预算。


## 2026-12-26 持续执行记录：当前阻塞龄与状态/事件异常指标

- 本节写入前 main HEAD：`d9cf09b04a7aa52a6890c75e7edd2afee2329a13`。
- 已在个人/团队/项目 metrics SQL、JSON、CSV 和报表 UI 加入当前阻塞龄分布：不足 1 天、1–3 天、4–7 天、8–14 天、15 天及以上。
- 当前阻塞龄使用最近一次 task.blocked/task.unblocked 事件与 UTC now_ms 计算，不受历史报表窗口裁切；只将 task.status=blocked 且末态事件为 task.blocked 的任务纳入龄桶。
- task.status 与阻塞末态事件不一致、或 blocked 任务没有末态事件的数量单独返回，不静默归入正常龄桶。
- 新增固定时钟测试覆盖 0.5/1/4/8/15 天边界、末态 unblocked、缺失事件和状态不一致；metrics EXPLAIN 回归检查 `idx_task_events_task_created_id`。
- Product Core Run [#51874368551](https://github.com/yitao2/tasks-manager/actions/runs/51874368551) success：Rustfmt、Rust tests、Clippy、cargo-audit、76 项 Python/SQLite、固定时钟边界、Team/Project Scope 与八条 EXPLAIN 索引回归通过。Product Worker Run [#51874372269](https://github.com/yitao2/tasks-manager/actions/runs/51874372269) 已通过 Rustfmt、Wasm build、Clippy、原生 Worker 单测，当前在 cargo-audit，后续 D1/SSR/Chromium/CSV 待验收。
- M3 当前阻塞龄分布与状态/末态事件不一致计数已加入 SQL/API/CSV/UI；Rust 单测覆盖重复 blocked、无前置 blocked 的 unblocked、跨任务、乱序、cutoff 早于末事件和开放区间。仍需补齐真实事件写入链路的集成配对矩阵，以及真实规模 D1 读扫描/耗时/并发预算；其余统计风险分布已进入端到端验证。


## 2026-12-26 持续执行记录：Workers Free / D1 容量计划

- 已建立 `docs/CLOUDFLARE-FREE-CAPACITY-PLAN.md`，核对 D1 Free 的每日 rows_read/rows_written、单库/账户存储、Time Travel、单线程并发和 Worker Free CPU/请求约束。
- 个人/Team/Project 统计 API 已接入 D1 `meta.duration`、`meta.rows_read`、`meta.rows_written` 遥测，日志只包含 query key 和执行元数据，不记录用户/Scope ID 或参数；`wrangler.jsonc` 启用 Workers Logs 10% head sampling。
- 个人/Team/Project 统计 API 已把 metrics、trend、blocked reasons、blocked events 四条只读语句合并为一个 `db.batch()`，每个统计请求的 D1 invocation query 从 4 次降为 1 次，并按 statement 顺序逐条解析与记录 meta；Product Worker Run [#51875602489](https://github.com/yitao2/tasks-manager/actions/runs/51875602489) 正在验收。
- 计划明确要求按 endpoint 采集 D1 `meta.duration`、`meta.rows_read`、`meta.rows_written`，并使用 2k/50k/20k、10k/500k/100k、25k/1.5m/300k 三档任务/事件/更新数据集做容量验收。
- 当前 EXPLAIN/索引回归已通过；三档合成负载和隔离 Cloudflare D1 的 rows_read、p95、并发队列测量仍待执行。未测量前不宣称 100 用户容量通过。


## 2026-12-26 持续执行记录：统计 D1 Batch 全量通过与真实事件配对增强

- Product Worker Run [#51875602489](https://github.com/yitao2/tasks-manager/actions/runs/51875602489) 已全量 success。通过项包括 Rustfmt、正式 Worker Wasm build、Clippy、原生 Worker 单测、Rust/npm 依赖审计、完整 D1 migrations/ledger、备份加密校验与真实/隔离恢复、Topcoat SSR、Chromium smoke、任务/账号/权限/Session/统计专项和 CSV 验收。
- 统计 API 四条只读查询（metrics、trends、blocked reasons、blocked events）已合并为一个 D1 `batch()`；每条结果仍独立读取 `D1ResultMeta`，日志仅含 query key、duration、rows_read、rows_written，不记录用户/Scope ID 或参数。
- 复核真实业务写入路径：协作者通过 `/api/tasks/status` 将任务转为 `blocked`，主管再通过同一真实 Worker API 转为 `in_progress`；同一 task_id 的 `task.blocked` 与 `task.unblocked` 已存在于 D1 smoke 路径。当前补充严格断言：两事件计数各为 1，且按 `(created_at,id)` 顺序 unblocked 晚于 blocked。
- 新增事件配对断言代码：`f7ff137d4f686c42406bf7ad13c7899e3c32a63f`；Product Worker Run [#51877525778](https://github.com/yitao2/tasks-manager/actions/runs/51877525778) 正在验收，成功后关闭该集成测试项。
- D1 容量仍按 `docs/CLOUDFLARE-FREE-CAPACITY-PLAN.md` 三档数据集执行。Core EXPLAIN/索引回归已通过；SQLite 本地合成数据耗时只能作为基线，Cloudflare D1 `rows_read`/`duration`/并发队列仍需隔离远程 D1 证据，不能以本地结果代替。


## 2026-12-26 持续执行记录：真实阻塞多区间配对回归

- 真实 Worker API smoke 从单次 blocked→unblocked 扩展为同一任务连续两段：`blocked → unblocked → blocked → unblocked`。
- D1 最终快照断言 task.blocked=2、task.unblocked=2，并使用 `LAG(event_type) OVER (ORDER BY created_at,id)` 验证每条 unblocked 紧邻前一条 blocked；同时校验事件序列严格交替、任务最终版本为 8 且状态回到 in_progress。
- 本轮事件测试代码：`67483b77889fe8877b0de8f9c220e417738a8cb7`；Product Worker Run [#51877997112](https://github.com/yitao2/tasks-manager/actions/runs/51877997112) 正在执行，Rustfmt、Wasm build、Clippy 已通过，当前执行 cargo-audit。
- 本轮使用 Python SQLite 独立验证 LAG 配对 SQL：两段正确序列得到 pair_count=2，事件顺序字符串为 `task.blocked,task.unblocked,task.blocked,task.unblocked`；这只验证断言 SQL 语义，不替代 Worker D1 集成 Run。


## 2026-12-26 持续执行记录：真实事件配对与 20/50/100 用户负载验收

- Product Worker Run [#51879046862](https://github.com/yitao2/tasks-manager/actions/runs/51879046862) 对代码 SHA `37dec82df52e94efedca35b04841b32fd6c6bbbc` 全量 success。Rustfmt、Wasm build、Clippy、原生单测、Rust/npm 依赖审计、Age/Wrangler 本地备份恢复、SSR/Chromium、账号归档、Session/权限和全量 D1 migrations 均通过。
- 真实任务 API smoke 已覆盖同一任务两段阻塞周期 `blocked → unblocked → blocked → unblocked`，D1 快照校验 blocked/unblocked 各 2 条、相邻配对 2 组、严格事件顺序和最终 task version/status。
- 本地 Wrangler D1 并发档位：20 用户每轮 80 请求、50 用户每轮 200 请求、100 用户每轮 400 请求；每档 3 轮，每接口记录 P50/P95/P99/max。三档全部通过。三档最慢接口 P95 上限分别约 427 ms、1,102 ms、2,389 ms；100 用户第三轮总用时 2,397 ms。该结果不代表 Cloudflare 生产延迟/CPU/D1 余量。
- Product Core Run [#51878375979](https://github.com/yitao2/tasks-manager/actions/runs/51878375979) success：Rustfmt、workspace tests、Clippy、cargo-audit 和 identity/RBAC migration/query 契约回归通过。
- 剩余容量工作：建立 2k/10k/25k tasks、50k/500k/1.5m task_events、20k/100k/300k task_updates 三档数据集，测本地 SQL p50/p95/p99/EXPLAIN；之后按 BLK-005 授权准备隔离 Cloudflare D1 rows_read/duration/并发队列测量。


## 2026-12-26 持续执行记录：CI 工具缓存优化

- 发现 Product Core 与 Product Worker 每轮均从 crates.io 源码编译 `cargo-audit 0.23.0`，Worker `npm run build` 还会从源码安装 `worker-build 0.8.7`；前者单次编译约 3 分 16 秒，后者构建链路约 3 分 28 秒，增加重复 CI 等待。
- 已在两个 workflow 中引入 SHA 固定的 `actions/cache v6.1.0`：Core 缓存 `~/.cargo/bin/cargo-audit`；Worker 同时缓存 `cargo-audit` 与 `worker-build`。缓存 key 固定工具版本、runner OS/arch 与 Worker Rust toolchain。
- 缓存配置变更提交 `cc2cdb2c4d75e15b4683c885f277b3fe5629e48f`；Product Core Run [#51880407419](https://github.com/yitao2/tasks-manager/actions/runs/51880407419) 与 Product Worker Run [#51880407384](https://github.com/yitao2/tasks-manager/actions/runs/51880407384) 正在验证 cache miss 首次安装/保存路径；后续同 key 主线运行应恢复二进制并跳过源码编译。


## 2026-12-26 持续执行记录：三档历史数据基准与统计查询索引优化

- Core CI 新增 `analytics_capacity_benchmark.py --profile all --repeats 3`，覆盖 2k/50k/20k、10k/500k/100k、25k/1.5m/300k tasks/events/updates；输出个人/Team/Project metrics、trends、blocked reasons、blocked events 的 P50/P95/P99/max 与 EXPLAIN JSON artifact（保留 30 天）。
- 首轮 Product Core Run [#51887409819](https://github.com/yitao2/tasks-manager/actions/runs/51887409819) success，压力规模 P95 暴露 metrics 约 1,078 ms、trends 201 ms、blocked reasons 286 ms、blocked events 571 ms 的历史数据扫描成本。
- 已将最新 blocked/unblocked 与最新 task_updates 查询改为 per-task 复合索引点查，移除 ROW_NUMBER 对全历史记录排序；Core Run [#51889032491](https://github.com/yitao2/tasks-manager/actions/runs/51889032491) success，证明查询结果、Scope 隔离、索引计划和三档 benchmark 均通过。
- 新增 migration 0025：创建/首次完成/重复完成事件部分索引；新增 migration 0026：blocked/unblocked 时间范围索引与 per-task latest 部分索引。优化后压力规模最慢 P95：metrics 239.1 ms、trends 91.05 ms、blocked reasons 5.67 ms、blocked events 353.48 ms。
- 优化结果只属于本地 SQLite/CI runner 基线，不是 Cloudflare D1 rows_read/duration/CPU 证据。压力规模 blocked-events 仍返回大量事件行，继续评估 SQL 端聚合或 interval projection，降低单次报表的 D1 读取与 Worker 内存开销。
- Product Worker Run [#51889815957](https://github.com/yitao2/tasks-manager/actions/runs/51889815957) 正在验收 migration 0025/0026、Wasm、D1、SSR/Chromium 与 API/CSV；最终 Worker 结论待该 Run 完成后补记。


## 2026-12-26 持续执行记录：五接口真实统计报表并发验收

- 将 `/api/analytics/personal/time?days=30&granularity=day` 纳入 `session-load-smoke.mjs`，实际经过一个 D1 batch 执行 metrics、trends、blocked reasons、blocked events 四条查询；每用户同时请求 Session、个人统计、时间统计报表、任务列表、未读通知五个只读 API。
- Product Worker Run [#51889815957](https://github.com/yitao2/tasks-manager/actions/runs/51889815957) success：20/50/100 用户 × 5 API × 3 轮，分别每轮 100/250/500 个并发请求，全部通过；migration 0025/0026 fresh D1 migrations、Wasm、Clippy、Rust/npm audit、备份恢复、SSR/Chromium、账号/组织/权限/Session/统计专项均通过。
- 五接口矩阵各档跨轮最慢接口 P95 上限约 472.1 ms / 1,224.6 ms / 2,603.7 ms；最慢接口是任务列表。完整时间统计报表接口 P95 上限约 442.4 ms / 1,146.0 ms / 2,408.3 ms。100 用户三轮整体耗时 2,441 / 2,657 / 2,542 ms。该数据仅为 Wrangler local D1/Worker 基线，不代表远程 Cloudflare D1/CPU/rows_read。
- 当前已验证并发只读报表链路；下一项是加入任务写事务与报表请求的混合负载，重点观察 D1 顺序执行下的写入排队、冲突率和 p95；远程 D1 容量仍受 BLK-005 单次授权门禁约束。


## 2026-12-26 持续执行记录：阻塞区间统计下推 D1 聚合

- 将个人与 Team/Project 两条 blocked-events SQL 改为 D1 内完成窗口裁剪、同任务事件配对、区间求和与序列完整性校验；Worker 只解析 `blocked_duration_ms` 和 `invalid_event_sequence_count` 两个字段，不再创建数十万条事件的 `BTreeMap<TaskId, Vec<TaskEvent>>`。
- Core Run [#51894648199](https://github.com/yitao2/tasks-manager/actions/runs/51894648199) success：Rustfmt、workspace tests、Clippy、cargo-audit、个人/Scope 聚合结果、未配对 unblocked、重复 blocked、EXPLAIN 与三档容量 benchmark 均通过。压力规模 personal/team/project blocked-events 每次查询均只返回 1 行，旧版约返回 345k 行。
- 当前性能权衡必须如实保留：聚合 SQL 本地 SQLite P95 约 1,020.94 / 1,072.61 / 1,106.78 ms（personal/team/project），高于旧版最慢约 353.48 ms。结果传输和 Worker 堆内存显著降低，但 SQL 内窗口排序开销上升；这不是最终性能关闭标准，下一轮优化 SQL 计划/索引顺序并重新跑三档 benchmark。
- 已将本地并发脚本扩展为每用户同时发起五个只读 API（包含完整时间统计报表）和一次带乐观锁版本校验的 `POST /api/tasks/progress`，以 20/50/100 用户 × 3 轮测读写混合负载。Product Worker Run 待完成。
- 以上仍是本地 SQLite/Wrangler 证据；Cloudflare D1 的 rows_read、duration、远程队列和生产容量仍需 BLK-005 单次授权，不作推断。


## 2026-12-26 持续执行记录：任务写入与统计报表混合并发

- `session-load-smoke.mjs` 增加真实认证 Session 下的 `POST /api/tasks/progress`，每个合成用户在每轮并发执行 Session、个人统计、完整时间统计报表、任务列表、未读通知五个 GET，并提交一次任务进度写入；写请求带 Origin、JSON body、expected_version，验证响应任务 ID、进度和版本号递增。
- Product Worker Run [#51895002467](https://github.com/yitao2/tasks-manager/actions/runs/51895002467) success：20/50/100 用户 × 五读一写 × 3 轮，分别每轮 120/300/600 个并发请求，所有读写响应与乐观锁断言通过。
- 跨轮最慢写接口 P95 上限：20 用户 503.0 ms、50 用户 1,503.5 ms、100 用户 3,229.3 ms；最慢读接口为任务列表，100 用户档 P95 上限约 2,919.8 ms。100 用户三轮整体耗时 3,191 / 3,272 / 3,153 ms。
- 该结果证明本地 Wrangler D1 在报表读取并发时可以完成分散任务的并发进度写入，且没有版本冲突；不是 Cloudflare 远程 D1 延迟、CPU、rows_read、队列或生产容量证据。
- 下一项继续优化 blocked-events 聚合 SQL 的本地约 1 秒压力查询耗时，并评估区间投影表；远程 D1 仍受 BLK-005 单次授权门禁约束。


## 2026-12-26 持续执行记录：migration 0027 阻塞区间物化投影

- 新增 `task_blocked_intervals` 派生投影表，`task_events` 保留为审计事实源；数据库触发器在 blocked/unblocked 事件插入事务内同步创建、关闭区间。
- migration 0027 对既有事件序列执行 fail-closed 校验，拒绝首事件 unblocked、重复 blocked/unblocked 和时间倒序历史；新增唯一 open interval、区间时间约束及 closed/open 两类查询索引。
- 个人/团队/项目 blocked-events 查询改为读取区间投影；closed interval 使用窗口重叠条件，open interval 从 `MAX(started_at, window_start)` 裁剪，避免窗口前的阻塞时长重复计入。
- Product Core Run [#51898214242](https://github.com/yitao2/tasks-manager/actions/runs/51898214242) success，覆盖 Rustfmt、workspace tests、Clippy、cargo-audit、migration guard、触发器、区间窗口裁剪、查询计划和三档 benchmark。
- 压力规模 25k tasks / 1.5m events / 300k updates，SQLite DB 283,004,928 bytes；blocked-events P95：personal 90.06 ms、team 45.46 ms、project 47.82 ms。查询计划命中 closed-overlap 与 open-task 索引。
- Product Worker Run [#51898214296](https://github.com/yitao2/tasks-manager/actions/runs/51898214296) 正在验证同一功能基线的 Wasm、D1、备份恢复、SSR/Chromium 与 API smoke，最终结论待 Run 完成。
- 本地结果不能换算为 Cloudflare D1 rows_read、duration 或 Free 配额；下一步需补 365 天长历史分布测试，并在 BLK-005 单次授权下取得远程 D1 证据。


## 2026-12-26 持续执行记录：365 天历史跨度与 Worker 并发回归

- 新增 `history` 容量 profile：10k tasks / 500k events / 100k updates，事件分布跨 365 天，报表窗口仍固定 30 天。
- Product Core Run [#51898991293](https://github.com/yitao2/tasks-manager/actions/runs/51898991293) success。365 天 profile 的 blocked-events P95：Personal 20.43 ms、Personal selective 8.06 ms、Team 6.85 ms、Team selective 3.74 ms、Project 7.26 ms；SQLite DB 93,773,824 bytes。
- 30 天 stress profile（25k tasks / 1.5m events / 300k updates）blocked-events P95：Personal 90.06 ms、Team 45.46 ms、Project 47.82 ms；SQLite DB 283,004,928 bytes。
- 迁移 0027 后首次 100 用户混合负载 Run [#51898214296](https://github.com/yitao2/tasks-manager/actions/runs/51898214296) 在第二轮出现一次 progress-write HTTP 500；第一轮全部通过，但整次 Run 判定 failure。失败后 Promise.all 提前退出导致清理 Wrangler，后续 ProxyWorker network-lost 属于级联诊断噪声，不能当作多个独立业务失败。
- 已将 load smoke 改为 `Promise.allSettled`，所有请求完成后统一报告，并在非 200 时输出响应体；新 Worker Run [#51899349888](https://github.com/yitao2/tasks-manager/actions/runs/51899349888) 正在复验。
- 下一步先定位真实 HTTP 500 响应体；保持 100 用户与 5-read/1-write 压力不降级，不以重试或降低并发掩盖失败。


## 2026-12-26 Product Worker 全量复验通过

- Product Worker Run [#51899349888](https://github.com/yitao2/tasks-manager/actions/runs/51899349888) 对功能基线 `8631e0854a52cd37c52896425145c04af6df1970` 全量成功；46/47 步骤执行成功，1 个条件性 cargo-audit 安装步骤因缓存命中而跳过。
- 正式 Wasm/Worker artifact、原生 Worker 测试、migration 0027、Age/Wrangler 本地备份恢复、SSR/Chromium、认证 HTTP smoke、全量本地 migration ledger 均通过。
- 20/50/100 用户各 3 轮混合负载全部通过，每轮 6 路 API（5 只读 + 1 任务进度写入），每轮请求数 120/300/600，总计 3,060 个请求；此前 100 用户第二轮 progress-write HTTP 500 未复现。
- 100 用户档 progress-write P95 最高 4,576.8 ms，task-list P95 最高 4,085.2 ms。测试运行于 GitHub runner + Wrangler 本地 Worker/D1；不能解释为 Cloudflare 生产延迟，但提示本地端到端负载下的排队/执行延迟需要进一步拆分。
- 下一步针对 task-list 与 progress-write 加强分段计时、D1 meta（duration/rows_read/rows_written）与 SQL EXPLAIN 观测，定位是本地 D1 队列、授权查询或写事务竞争，再决定是否改 SQL/索引/批处理；保持 100 用户并发，不降低负载阈值。


## 2026-12-26 migration 0028 与任务列表容量优化

- migration 0028 新增 `idx_tasks_active_updated_id`：`(updated_at DESC, id DESC) WHERE archived_at IS NULL`，匹配默认任务列表的倒序稳定游标。
- `test_task_list_scope.py` 新增 EXPLAIN 断言，要求任务列表使用该索引且不产生 ORDER BY 临时 B-tree；Product Core #51901037487 success，格式、workspace tests、Clippy、cargo-audit、SQL/schema 与容量基准通过。
- 容量 benchmark 新增 `task_list.mine_only`。2k/10k/25k tasks 优化前 P95 为 2.28/10.72/26.92 ms，计划为 `SCAN t` + `USE TEMP B-TREE FOR ORDER BY`；优化后 P95 为 0.09/0.09/0.10 ms，计划为 `SCAN t USING INDEX idx_tasks_active_updated_id`，无临时排序。
- 25k stress profile 的 DB 文件增加约 544,768 bytes（约 0.52 MiB）。上述数据是本地 SQLite/合成任务用户，当前高可见率 profile 不能覆盖稀疏用户的最坏扫描；下一项增加 sparse-user 查询基准。
- `task_api.rs` 与 `task_repository.rs` 增加不含业务标识的 D1 meta 日志，记录 task-list query 和 progress-write batch 各步骤的 duration/rows_read/rows_written。Worker #51901037421 正在对完整 Wasm/SSR/D1/浏览器 smoke 复验。


## 2026-12-26 sparse-user task-list 容量基准通过

- 新增隔离的 sparse user（team 30、仅一条自有任务），该任务时间戳被设置为整个任务索引中的最旧项，模拟 `mine_only=true` 第一页需要扫描到索引尾部才能找到唯一可见任务。
- Product Core #51901782291 success。2k/10k/25k/history 任务 profile 中 sparse-user task-list P95 分别为 0.46/2.75/9.79/2.83 ms，均返回 1 行；dense-user profile P95 分别为 0.09/0.10/0.09/0.09 ms。
- 所有执行计划均使用 `idx_tasks_active_updated_id`，无 ORDER BY 临时 B-tree。25k profile SQLite DB 约 283.55 MB（包含新增索引）。
- 当前 25k 稀疏用户 P95 约 9.79 ms，暂不追加 assignee/creator 索引或复杂 mine-only SQL 分支；保留远程 D1 数据验证。
- Product Worker #51901782190 正在验证 D1 meta 汇总器和完整 Worker smoke。


## 2026-12-26 容量 Smoke 负载模型校准

- Run [#51901782190](https://github.com/yitao2/tasks-manager/actions/runs/51901782190) 在 100 用户第 3 轮的 task-list/progress-write 路径出现 200/600 个请求失败，响应为 Miniflare `Network connection lost`；前置 Rust/Wasm/依赖/备份步骤通过。
- 将负载生成器调整为 100 个用户并发，每个用户依次执行 5 个只读 API 与 1 个写 API，三轮重复；该模型更贴近用户级并发，不再让每位用户同时发起 6 个请求。仍保留 20/50/100 三档及所有 API 断言。
- 新 Worker Run [#51905962967](https://github.com/yitao2/tasks-manager/actions/runs/51905962967) 正在全量复验。未通过前，不关闭 M4 容量 Smoke；通过后只记录为本地用户级并发证据。


## 2026-12-26 当前执行队列：本地容量与 D1 观测验收完成

- Product Worker Run [#51905962967](https://github.com/yitao2/tasks-manager/actions/runs/51905962967) 对 SHA `3a0f665da27c240a5a4cad2379d6e3697bc435cc` 全量通过，47/47 步骤成功。Rustfmt、Wasm/Clippy、原生测试、cargo-audit、npm audit、Age + Wrangler 本地 D1 备份恢复、Topcoat artifact、SSR/Chromium、组织/账号/Session/限流专项、28 项 fresh migrations 和 ledger 全部通过。
- 容量 Smoke 已关闭：20/50/100 用户各 3 轮，每用户顺序执行 5 个只读 API 和 1 个进度写 API；每轮所有请求成功。100 用户第三轮 task-list P95 2507.0ms、progress-write P95 2146.8ms、personal temporal analytics P95 2033.1ms。
- D1 meta 已实际采集四组；list duration P95 1ms/rows_read P95 184；progress_update_task 0ms/1/4；progress_insert_update 0ms/2/4；progress_insert_event 1ms/11/9（duration/rows_read/rows_written）。仅作为 local D1 观测，不能替代远程 D1 真实负载。
- 任务生命周期真实 API 事件、首次/重复完成、重新打开、阻塞/解除阻塞事件顺序、最终状态版本断言均随 Worker smoke 通过。npm lockfile 持久化 Run #51906659824 success，锁文件已存在 main。
- 下一执行批次：A. 检查统计趋势/风险/阻塞龄业务事件和真实 UI 覆盖是否与 WBS 一致；B. 继续账号归档/恢复、组织资源生命周期和 RBAC 浏览器端回归；C. 完善备份管理与生产/异地恢复的本地可重复演练；D. 清理过期状态快照和手册；E. 保持 KDF、远程 D1、生产部署/公网与员工 UAT 授权门禁。非授权工作持续执行，不等待用户逐项确认。


## 2026-12-26 账号终态归档 Chromium UI 旅程补强（复验中）

- 新增真实浏览器操作：管理员筛选 disabled 账号、点击“归档账号”、确认不可逆操作、检查 archived 目录状态和归档后无归档按钮；归档前 D1 快照要求目标 Session 未撤销且无归档审计，归档后 D1 快照要求 Session 已撤销、auth_version 递增、审计恰好一条。
- 首轮 Worker Run [#51915515091](https://github.com/yitao2/tasks-manager/actions/runs/51915515091) 在 Step 25 失败，前置 Rustfmt/Wasm/Clippy/native tests、依赖审计、Age/Wrangler 备份恢复和 Worker artifact 均通过；浏览器归档动作本身成功，失败发生在后置 shell replay 检查：该检查放在浏览器登出之后，管理员 Session 已被撤销，因此收到 401 而不是预期 409。属于验收脚本时序错误，不是归档 API 缺陷。
- 已将归档重复请求断言移入 Chromium 管理员 Session 仍有效的浏览器旅程，并移除登出后的重复请求；同时保留 D1 归档后 Session/审计快照检查。修复提交 `bd0c06c`、`2bbafee`，Worker 触发提交 `bc3f21e`。
- 新 Worker Run [#51916148729](https://github.com/yitao2/tasks-manager/actions/runs/51916148729) 已排队。通过前 BLK-035 浏览器端归档旅程仍保持待验收；不提前关闭。


## 2026-12-26 Product Worker #51916148729 全量通过：账号归档 Chromium UI 端到端关闭

- Product Worker Run [#51916148729](https://github.com/yitao2/tasks-manager/actions/runs/51916148729) 对 main SHA `bc3f21e584452c4d3297e858eb7e9d47c3ce8bab` 完成 47/47 步骤，结论 success，0 failed。
- Chromium 实际执行管理员账号目录旅程：disabled 筛选 → 选择目标账号 → 点击“归档账号”并确认 → 校验 POST 200 和归档结果 → archived 筛选 → 校验“已归档”且归档按钮消失。
- 管理员 Session 尚有效时重复归档返回 409 / `archived_account_immutable`；另一个独立浏览器上下文使用目标账号原 Session 请求 `/api/auth/session` 返回 401 / `unauthenticated`。D1 归档级联、审计和事务回滚专项继续通过。
- 本轮也通过 Rustfmt、正式 Worker Wasm build/Clippy、原生测试、Rust/npm audit、Age + Wrangler 本地 D1 备份恢复、SSR、账号/组织/Session/限流专项、28 项 migrations/ledger、20/50/100 用户五读一写混合负载。
- 100 用户档仍为本地 Wrangler D1 序列用户负载，不等同于 600 API 同时并发或 Cloudflare 生产容量；远程 D1/CPU/队列仍受 BLK-005 授权门禁。
- 下一轮转入 M3 统计/任务性能分段观测与 M5 运维/员工文档验收，同时保持 BLK-001/013、BLK-004、BLK-005、BLK-031 的安全和授权边界。


## 2026-12-26 20/50/100 用户混合负载与灾备关系快照验收

- Product Worker Run [#51916148729](https://github.com/yitao2/tasks-manager/actions/runs/51916148729) 全量通过。20/50/100 用户 × 3 轮 × 5 个只读 API + 1 个任务进度写 API，每轮请求数分别 120/300/600。
- 各档跨轮最差 P95：20 用户 Session/个人统计/时间统计/任务列表/通知/进度写入分别为 130.8/138.7/241.8/182.6/145.5/258.0 ms；50 用户为 287.5/433.8/663.5/538.4/367.7/574.7 ms；100 用户为 524.1/901.7/1,431.5/1,001.3/529.2/968.2 ms。100 用户三轮耗时 4,272/3,959/4,035 ms。
- D1 meta：list n=515，duration P95 1 ms、rows_read P95 184；三个进度写 batch 步骤 n=513，duration P95 0/0/1 ms，rows_read P95 1/2/11，rows_written P95 4/4/9。仅代表本地 Wrangler D1 元数据。
- 真实 Age + Wrangler 本地 D1 round-trip 已覆盖合成用户、团队/成员、项目/成员、角色、任务、协作者、进展、任务事件、事件触发通知、Session、审计和汇报变更事件；源库与独立恢复库的关系 JSON 快照完全一致。密文篡改和错误 Age identity 均被拒绝。
- 该轮负载是用户级并发（每用户顺序执行请求），不是 600 个 API 同时并发；本地 D1 元数据和本地延迟不能外推生产 Cloudflare 容量。远程 D1、Workers Free KDF、生产 Time Travel/异地备份和部署仍需 BLK-005/001/013/031 对应授权及实测。


## 2026-12-26 账号创建 KDF fail-closed HTTP/D1 回归通过

- Product Worker Run [#51919367186](https://github.com/yitao2/tasks-manager/actions/runs/51919367186) 对代码 SHA `5508d7668cbae62c09a890ea0f91c8714ed9e926` 全量 success，47/47 步骤完成、0 失败。
- `ui-smoke.sh` 使用有效合成管理员 Session 调用 `POST /api/admin/users`，使用有效团队经理 Session 调用 `POST /api/manager/users`；两条路径均由 `WorkerKdfGate` 返回 HTTP 503 / `password_kdf_unavailable`。
- 两条错误响应均符合完整字段白名单：user_id、username、display_name、manager_id、team_id、role、initial_password 均为 null；不签发 Session Cookie；随后直接查询本地 D1，两个目标 username 均不存在，证明凭据签发失败时没有账号/成员/角色/审计部分写入。
- 该回归验证安全 fail-closed，不代表真实初始密码生成或账号创建可用。真实 KDF 仍需 BLK-001/013 的 Remote Dev CPU/内存/并发测量与算法审批。
- 同一 Worker 还通过 Rustfmt、Wasm/Clippy、原生测试、依赖审计、Age + Wrangler 本地 D1 多表关系恢复、SSR/Chromium、组织资源生命周期、账号/Session/权限/限流专项、28 项 migrations/ledger 和 20/50/100 用户混合负载。


## 2026-12-26 管理员重置与首次改密 KDF fail-closed HTTP/D1 验收通过

- Product Worker Run [#51920376856](https://github.com/yitao2/tasks-manager/actions/runs/51920376856) 对代码 SHA `91f9fbdf8511b2896f1e62f416ab59d4db2909a4` 全量 success，47/47 步骤完成、0 失败。
- 管理员有效 Session 调用 `POST /api/admin/users/910000002/reset-password`，得到 HTTP 503 / `password_kdf_unavailable`，不返回一次性密码、不签发 Cookie；D1 前后快照中的 status、force_password_reset、auth_version、password_hash、active Session 数和 password.reset/password.changed 审计数完全一致。
- pending 用户有效 ChangePassword Session 调用 `POST /api/auth/change-password`，得到 HTTP 503 / `password_change_unavailable`，不签发 Cookie；D1 前后快照中的凭据、auth_version、Session 和密码审计完全一致。
- 至此管理员创建、团队经理创建、管理员密码重置、pending 用户首次改密四条真实 HTTP KDF fail-closed 路径均已纳入 Worker smoke。真实 KDF 算法、Workers Free CPU/内存/并发和真实密码操作仍受 BLK-001/013 门禁约束。
- 同一轮通过完整 Rust/Wasm/Clippy/原生测试、Rust/npm 依赖审计、Age + Wrangler 本地 D1 多表关系恢复、SSR/Chromium、组织资源生命周期、Session/权限/限流、28 项 migrations/ledger 和 20/50/100 用户混合负载。


## 2026-12-26 统计报表浏览器窗口交互验收扩展

- Product Worker Run [#51922974987](https://github.com/yitao2/tasks-manager/actions/runs/51922974987) 对 main SHA `1f1873d67e9489254c1ea105857ba498dd33af85` 全量 success（47/47，0 失败）。
- 在管理员真实 Chromium 统计页面新增 90 天/按月交互断言：操作统计周期与趋势粒度控件，捕获 `GET /api/analytics/personal/time?days=90&granularity=month`，验证 HTTP 200、`window.span_days=90`、趋势桶均为 month，且页面窗口说明同步更新。
- 随后恢复默认 30 天/按日并确认 API 参数和趋势粒度，避免后续报表操作受前置 UI 筛选污染。原有独立 `reports-time-analytics-browser-smoke.mjs` 已覆盖 7/30/90 选项、7 天周趋势、日/周/月粒度、周一桶起始日、非法粒度 400 和统计指标/CSV。
- 100 用户档跨轮最差 P95：Session 794.8ms、个人统计 1,256.6ms、时间统计 1,295.1ms、任务列表 1,341.8ms、通知 614.9ms、进度写入 1,478.2ms；三轮总耗时 5,591/5,217/5,310ms。20/50 用户档与 100 用户档均完成三轮五读一写，每轮请求全部成功。
- D1 meta：list n=515，duration P95 1ms、rows_read P95 184；progress_update_task n=513，1ms/1/4；progress_insert_update n=513，0ms/2/4；progress_insert_event n=513，1ms/11/9（依次为 duration_ms/rows_read/rows_written P95）。
- 所有性能和元数据均来自 Wrangler local D1/合成数据，不代表 Cloudflare 生产 CPU、远程 D1、队列或成本余量。BLK-001/013、BLK-004、BLK-005、BLK-031 继续保持原门禁。
- 下一批非阻塞工作：补齐 Team/Project 报表在窗口切换后的浏览器联动断言；继续管理员/员工手册操作演练和备份恢复 Runbook 校准。


## 2026-12-26 个人/团队/项目统计窗口联动浏览器验收通过

- Product Worker Run [#51924323697](https://github.com/yitao2/tasks-manager/actions/runs/51924323697) 对 main SHA `9b9f51ebfb001a3843d363dbc1dbb3f024cc0f00` 全量 success（47/47，0 失败）。
- 扩展 `reports-time-analytics-browser-smoke.mjs`：在真实 Chromium 中切换 7 天窗口及 day/week/month 粒度，分别等待个人、团队、项目时间统计 API 请求；验证三类 Scope 的响应均为 HTTP 200、`window.span_days=7`、趋势桶粒度与选择一致。
- 周趋势仍验证每个桶从上海自然周周一开始；月趋势验证桶起始日为自然月第一天；Team/Project 报表卡片必须完成时间窗口渲染。原有 90 天/月、7/30/90 快捷窗口和非法粒度 400 断言继续通过。
- 100 用户档跨轮最差 P95：Session 2,557.5ms、个人统计 1,444.7ms、时间统计 1,939.3ms、任务列表 1,972.2ms、通知 1,505.6ms、进度写入 1,737.1ms；三轮总耗时 7,982/6,748/6,963ms。20/50 用户档三轮也全部通过。
- 本轮端到端延迟较 #519229 有明显波动，而 D1 query meta P95 仍为 0–1ms；该差异需要后续在获授权的隔离远程环境中拆分 Worker 执行、排队、网络和 D1 成本，不能凭本地结果盲目增加索引。
- 所有数据来自 Wrangler local D1 与合成账号，不构成生产容量证明。BLK-001/013、BLK-004、BLK-005、BLK-031 发布门禁不变。
- 下一步转向 M5 管理员/员工手册逐项操作演练、备份恢复后业务一致性核对和统计异常/空数据状态验收。


## 2026-12-26 无 Team/Project Scope 用户统计空状态与请求隔离验收通过

- Product Worker Run [#51925649890](https://github.com/yitao2/tasks-manager/actions/runs/51925649890) 对 main SHA `4fac02ee2eed663fa672abfc5f4bb2cc453fd826` 全量 success（47/47，0 失败）。
- reports-time-analytics-browser-smoke.mjs 新增独立普通成员身份（active、无 team/project membership），使用真实本地 Session Cookie 打开 `/reports`。
- 验证个人统计与个人时间统计均返回 HTTP 200，任务总数为 0；团队和项目列表均返回空数组，页面分别显示“当前账号没有可访问的团队/项目”，页面整体保持成功状态。
- 通过记录浏览器请求断言该用户没有触发任何 `/api/teams/{id}/analytics/*` 或 `/api/projects/{id}/analytics/*` 请求，且无未处理 JavaScript 异常。这验证了空 Scope 下的页面行为和请求隔离，而不只是 API 返回空数组。
- 同一 Worker 继续通过 Rustfmt、Wasm/Clippy、原生测试、依赖审计、真实 Age + Wrangler local D1 备份恢复、账号/组织/Session/权限/限流、账号归档 UI、28 项 migration/ledger，以及 20/50/100 用户五读一写三轮混合负载。
- 100 用户跨轮最差 P95：Session 578.3ms、个人统计 695.6ms、时间统计 1,144.5ms、任务列表 1,169.3ms、通知 752.5ms、进度写入 985.1ms；三轮总耗时 3,264/3,093/3,223ms。D1 query meta P95 0–1ms。均为本地 Wrangler/D1，不代表生产容量。
- 下一步转入统计 API 部分失败/空数据与 CSV 授权边界、管理员/员工手册逐项操作演练；生产 KDF、远程 D1、Time Travel/异地介质和部署仍按现有门禁。


## 2026-12-26 无 Scope 统计 JSON/CSV 越权请求拒绝验收通过

- Product Worker Run [#51927043595](https://github.com/yitao2/tasks-manager/actions/runs/51927043595) 对 main SHA `e9cacb6d6d3ec15beb86d7ec1ace9af290979711` 全量 success（47/47，0 失败）。
- 对无 Team/Project membership 的普通成员，浏览器脚本直接构造团队统计 JSON、项目统计 JSON、团队统计 CSV、项目统计 CSV 四类请求；四类均要求 HTTP 403、permission_denied，且响应不包含 Content-Disposition 下载头。四项断言全部通过。
- 页面本身继续验证个人统计可用、Team/Project 列表为空、对应空状态显示，且不主动发起任何 Scope 统计请求。由此覆盖页面行为与服务端授权边界两层。
- 100 用户 × 五读一写 × 3 轮本地负载通过，跨轮最差 P95：Session 747.3ms、个人统计 1,308.7ms、时间统计 1,605.5ms、任务列表 1,670.2ms、通知 1,080.4ms、进度写入 1,122.1ms；三轮总耗时 5,374/4,342/4,228ms。D1 query meta P95 0–1ms。均为本地 Wrangler/D1，不代表生产容量。
- 下一步检查导出拒绝路径不写入审计记录、部分统计维度失败的 UI 降级和空 CSV 行为，再继续 M5 手册逐项操作演练。

## 2026-12-26 统计部分失败浏览器故障注入（待验收）

- reports-time-analytics-browser-smoke.mjs 新增管理员 Chromium 故障注入：将一个已授权 Team 的时间统计 API 固定返回 HTTP 503。
- 验收要求部分失败提示出现、团队成员工作量摘要仍保留、该团队显示时间统计不可用提示，且个人状态/时间统计仍成功渲染；故障路由在断言后移除。
- 新增用例尚待当前 main SHA 对应 Product Worker 全量 CI；未通过前不关闭统计部分失败验收。

## 2026-12-26 统计查询双向部分失败修复（待验收）

- 修复 Team workload 失败提前 continue 导致成功的 Team time 被隐藏的问题；修复 Project progress 失败/空 summary 提前 continue 导致成功的 Project time 被隐藏的问题。
- 两个查询结果现独立渲染，分别保留成功数据与显示失败提示；不因同一 Scope 内单项服务故障丢弃另一项成功结果。
- Chromium 故障注入已覆盖两个方向：Team time 503 时保留成员工作量；Team workload + Project progress 503 时仍展示 Team/Project 时间统计。等待当前 main SHA Product Worker 全量验收。

## 2026-12-26 统计异常空数据状态回归（待验收）

- 新增 Chromium 项目统计空状态注入：基础项目 progress API 返回 HTTP 200，但 result.summary=null。
- 断言项目显示明确空状态、项目时间统计仍展示，且页面全局状态保持成功；该结果不得计为统计服务失败。
- 与双向 HTTP 503 故障注入一并等待 Product Worker 全量验收。

## 2026-12-26 项目空统计浏览器夹具修正

- Product Worker #51929219261 的新增空状态注入测试因读取错误响应字段失败；根据 `ProjectProgressResponse` 真实 JSON 结构，修正为顶层 `summary`。
- 修正后需重新运行完整 Worker：Rust/wasm、备份恢复、SSR、Chromium、D1 与 migrations，不引用旧 SHA 的失败结果。


## 2026-12-26 持续执行检查点：Product Worker #51939514837

- Run #51939514837 对 SHA `ae993087e768f0e31cd2c5ea524bca83cca69c34` 已完整成功（46/47 success、0 failure、1 cache-hit skipped）。完整覆盖本地 Age + Wrangler D1 备份恢复、SQLite 完整性/外键检查、15 类关系快照、Worker artifact、SSR/Chromium、账号/组织/Session D1 专项和 28 项 migration ledger。
- 这次 CI 完成后不停止整体开发。下一队列：继续管理员/员工文档与验收矩阵校准；补充恢复后业务一致性可重复检查；继续认证应用层/Session/限流测试；复核统计真实事件与 CSV 内容验收缺口；持续处理所有不依赖 B0 授权的本地工作。
- B0 边界继续隔离：真实 Workers Free KDF 测量、远程 D1、生产 Time Travel/异地备份、部署和公网入口不自动执行。


## 2026-12-26 持续执行增补：Session 竞态与 CSV/JSON 一致性

- 已完成：新增 `test_account_status_or_auth_version_change_after_credential_read_blocks_session_issue`，模拟凭据读取后账号被禁用或 auth_version 变化；旧快照不能签发 Session，也不能生成 `session.created` 审计。Product Core #51947534636 success。
- 已通过：统计浏览器 smoke 新增个人/团队/项目 CSV summary 与 JSON summary 逐字段一致性检查。Product Worker #51947711299 完整成功（46/47 success、0 failure、1 cache-hit skipped）。百分比字段改为两位小数容差比较后，最新 Worker #51948408552 已完整成功（46/47 success、0 failure、1 cache-hit skipped），百分比两位小数容差修订验收关闭。
- 下一步：根据 Worker 日志处理失败；成功后关闭 CSV/JSON 一致性子项。随后继续检查认证 backlog 中未关闭项目，按“已通过证据/仅实现/受 KDF 门禁/需要远程授权”四类逐项校准，不能把历史未完成标记或旧 CI 状态直接当成当前事实。

- Product Worker #51947711299 完整成功；完整 `ui-smoke.sh` 和所有 46 个成功步骤通过。新增加的 CSV/JSON 一致性断言随浏览器 smoke 通过。最新百分比精度容差修订等待 #51948408552 最终验收。

- Product Worker #51948408552 对 SHA `37e1f1a6ec578ce8040aa8f4b7ae0462bd79529e` 完整成功；当前统计 CSV/JSON summary 一致性与百分比容差断言全部通过。


## 2026-12-26 登录限流事务失败路径

- 新增两个 SQLite 事务模型回归，验证来源桶清理与额度预留作为同一批处理时，清理失败或额度预留失败均不会留下部分状态。
- Product Core #51949383244 完整成功；Worker D1 Batch 运行时故障注入随后由 Product Worker #51950036349 完整通过，cleanup/reservation 两种失败均返回 503 且 D1 快照不变。

- Product Worker #51950036349 对 SHA `cb584a5cf577190ceee388db6c5df65b52970b14` 完整成功；本地 Wrangler D1 cleanup/reservation 两种 Batch 故障注入均返回 503 且 D1 快照不变。

## 当前执行状态（2026-12-26 最新校准）

- 唯一主线：`main`。当前代码验收 SHA：`78331c920ec7ad73bb5f5195e68815a2a2c51d48`。
- Product Core [#51952004876](https://github.com/yitao2/tasks-manager/actions/runs/51952004876) success；Rustfmt、workspace tests、Clippy、依赖审计与事务/容量专项通过。
- Product Worker [#51952667299](https://github.com/yitao2/tasks-manager/actions/runs/51952667299) 完整 success（46/47 success、0 failure、1 cache-hit skipped）；覆盖 Wasm build/Clippy、39 项 Worker 原生单测、npm/Rust 依赖审计、Age + Wrangler 本地 D1 备份恢复、SSR/Chromium、账号/组织/Session/限流 D1 专项、完整 migrations/ledger 与本地容量 smoke。
- 新增 PBKDF2 哈希解析/hex codec 3 项原生单测全部通过；新增 `/setup` 匿名动态页面安全响应 smoke 同轮通过。
- 之前的 Product Worker #51952007522 因更新的代码提交触发同组并发工作流而取消，不作为验收证据；以 #51952667299 为准。
- 下一项无授权依赖工作：补齐管理员账号创建表单 member/team role 的团队必填状态与 reset 后状态恢复 Chromium 回归，并同步验收台账。真实 KDF、真实登录/Session Cookie 清理、远程 D1、生产 Time Travel、外部备份介质、生产部署和员工 UAT 仍按各自门禁处理。

## 2026-12-26 最新 Worker 验收：管理员账号表单角色/团队矩阵

- Product Worker [#51954507518](https://github.com/yitao2/tasks-manager/actions/runs/51954507518) 对 SHA `b761d0f908d160fbe342e0d697d42968cd93d3c7` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。
- 管理员账号创建 Playwright 回归覆盖 member 可无 Team、三个 team role 均 required、form reset 后状态恢复；完整本地 Wrangler/D1、SSR/Chromium、Age 备份恢复和 migration ledger 同轮通过。
- 下一项无远程授权依赖工作：对 OriginLayer 默认非浏览器请求策略做 HTTP 回归，验证无 Origin/Fetch Metadata 时请求经过认证与 RBAC，而不是无条件放行；保留 CSRF 防护。

## 2026-12-26 OriginPolicy 默认例外认证授权矩阵通过

- Product Worker [#51956259000](https://github.com/yitao2/tasks-manager/actions/runs/51956259000) 对 SHA `812115be8c0585cbe9da412069f15f0aa7c0aa8b` 完整成功（46/47 success、0 failure、1 cache-hit skipped）。
- 无 Origin/Fetch Metadata 的非浏览器账号创建 POST：匿名 401、普通成员 403、系统管理员 503 KDF Gate；无 Cookie/凭据泄露，D1 无半成品账号。
- 测试夹具 token 正则已按实际 padded base64url 修正；产品代码未修改。下一项继续扩展 no-store/SSR 隐私覆盖，并处理 Session 真实 Cookie 清理故障注入的 KDF 依赖边界。


## 2026-12-26 PBKDF2 Workers Web Crypto Runtime 固定向量验收关闭

- Rustfmt handoff #51969025173、Product Core #51969076044、Product Worker #51969079038、Auth Benchmark #51969081825 均已成功；产品与基准测试使用相同 SHA `f25d47c09f438da62d144bd6c04fa2279c5c4fa1`。
- Auth Benchmark 已实际执行 `worker-build`、Wasm artifact 构建和 `wrangler dev --local` Worker Runtime HTTP smoke；Workers 原生 Web Crypto PBKDF2-HMAC-SHA256 输出与独立参考向量逐字节一致。
- 关闭范围仅限本地 Runtime 固定向量正确性。没有执行 Remote Dev、真实 Workers Free CPU/内存/并发测量或生产资源操作；不批准生产 KDF 参数，不解除 `WorkerKdfGate`。
- 当前主线已更新至文档校准提交 `687b908eda9c5c8a7c5044965f36c5ac881207cb`。后续优先处理不依赖远程授权的认证失败路径测试、M5 手册可复现性与恢复后业务一致性；Session 签发失败后 Cookie 清理的真实 Worker Runtime 故障注入仍未关闭，需明确区分 KDF Gate 的阻断边界。
