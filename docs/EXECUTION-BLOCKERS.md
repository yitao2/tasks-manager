# TeamWork 执行阻塞与决策台账

> 更新日期：2026-12-18
> 最近决策：2026-12-18 用户确认 BLK-008-A 多层级组织与代理管理方向、BLK-008-B 按资源范围授权 reopen；站内通知仅 D1 持久化
> 对应计划：`docs/EXECUTION-PLAN.md`
> 状态：持续维护

## 使用规则

- B0：安全、授权、付费或公网发布门禁；不可绕过。
- B1：技术路线阻塞；先验证替代路径，独立工作继续。
- B2：普通问题；自行处理，不打断用户。
- 关闭卡点时必须附验证证据和受影响文档/测试。

## 当前卡点

### BLK-001：Workers Free 密码 KDF 资源可行性未验证

- 等级：B1（认证发布门禁）
- 阶段：P0-B
- 现状：Argon2id、scrypt、PBKDF2 尚未在目标 Workers Free 环境完成 CPU/内存/并发验证。
- 影响：不能冻结生产密码哈希算法，不能实现/开放真实密码登录。
- 可继续工作：Auth/RBAC Spec、测试 Spec、账号模型、任务/项目领域设计、benchmark harness 本地实现。
- 方案 A：在 Workers Free 实测符合安全基线的候选算法。
- 方案 B：若 Free 资源不满足，评估 Workers 付费资源的成本和限额（需要用户明确预算/付费决策）。
- 方案 C：评估外部 OIDC/Auth Provider 或不同运行环境；需比较员工登录体验、成本、数据控制和维护负担。
- 推荐：先执行 A；失败后优先比较 C 与 B，不降低算法安全参数。
- 用户决策：仅在 A 失败并完成成本/能力比较后提出。

### BLK-002：Cloudflare 构建触发策略（已解决）

- 等级：B1
- 阶段：P0-A
- 现状：2026-12-18 已在 Dashboard 确认目标 Worker 与仓库，Build Watch Include 已精确修改为 `DEPLOY-TRIGGER.md`；Exclude 为空；Disable builds=ON（Cloudflare Builds 整体禁用）。
- 影响：Cloudflare Builds 当前完全禁用；GitHub Worker POC workflow 也已改为仅 `workflow_dispatch`，普通 push 不会触发 Worker 构建。手动 dispatch 默认只 build/test；只有用户显式勾选 confirm_deploy 才会进入远程部署 job。
- 可继续工作：所有其他代码、文档和独立 GitHub CI 工作线。
- 处理：将 Disable builds 保持为启用状态；Build Watch Include 收窄为 `DEPLOY-TRIGGER.md`；移除 `.github/workflows/teamwork-poc.yml` 的 push 触发器并设置 cancel-in-progress=false。现在普通 push 不会触发 Cloudflare Build 或 Worker POC GitHub build。手动 workflow_dispatch 默认只构建/测试，部署 job 需要显式 confirm_deploy=true。未触发构建、未部署、未改动 Cloudflare 其他设置。
- 验证证据：TinyFish Dashboard run `e3855cee-1fd8-4816-ad5f-33c73b4bb472`，2026-12-18 完成；GitHub commit `228feb0` 更新 workflow。
- 状态：已关闭。

### BLK-003：GitHub Actions 手动部署 Secrets 可用性未知

- 等级：B1
- 阶段：P0-A / P0-I
- 现状：workflow 引用了 `CLOUDFLARE_API_TOKEN` 与 `CLOUDFLARE_ACCOUNT_ID`；不能读取 Secret 内容，当前未确认两者是否已配置。
- 影响：不能宣称手动部署工作流已具备可执行条件。
- 可继续工作：CI、本地构建、benchmark、Spec。
- 方案 A：只读检查 Secret 名称是否存在（不读取值）。
- 方案 B：如缺失，由用户在 GitHub Secrets 页面自行添加；不得在聊天中粘贴凭据。
- 推荐：先检查存在性；只有远程部署被明确批准时才补齐。

### BLK-004：当前 POC 模拟身份 Session 路由不能用于生产

- 等级：B0（公网发布门禁）
- 阶段：P0-D / P0-H
- 现状：模拟用户 ID Session 路由已由 `poc-session-tests` feature gate 隔离；默认 POC 构建不编译这些路由，CI 分别检查默认构建和显式测试 feature 构建。正式 `crates/task-worker` 不包含模拟 Session 路由，仅有 `/health` 和 D1 适配器；模拟路由仍不是生产认证，POC Worker 其他验证页面也不构成正式业务 API。
- 影响：禁止将当前 POC Worker 暴露到公网供真实用户使用；真实 Session 查询适配器已建立，但登录/签发/撤销和业务路由身份中间件尚未完成。
- 可继续工作：真实 Session 查询适配器、身份应用服务、登录/KDF 设计、正式业务 API 和 UI。
- 方案：生产构建永不启用 `poc-session-tests`；完成真实认证后，将所有业务 API 统一接入 Session 身份校验，并以匿名伪造身份、撤销、禁用用户和跨用户隔离测试证明无法利用。
- 推荐：保留编译隔离作为纵深防御，公网开关维持关闭。
- 用户决策：无；属于必须执行的安全门禁。

### BLK-005：真实远程部署/公网开放需要单独授权

- 等级：B0
- 阶段：P0-I
- 现状：用户尚未针对后续指定 commit 的远程部署或公网开放给出新的明确授权。
- 影响：只执行本地、CI、文档和只读 Dashboard 核查；不触发远程部署、不打开 workers.dev/Preview/自定义域名。
- 可继续工作：全部不需要远程发布的工作。
- 方案：待安全验收通过后，提供目标 commit、目标资源、迁移影响和回滚方式，由用户明确批准一次具体部署。
- 推荐：逐次授权，禁止概括性授权扩大操作范围。
- 用户决策：到达该阶段时再询问。

### BLK-006：认证 benchmark Rust 格式检查失败

- 等级：B2（可自行修复）
- 阶段：P0-B
- 证据：GitHub Actions Run `50028974305` 的 `Check formatting and native tests` 步骤失败；job log 显示 `cargo fmt --all -- --check` 报告 `src/lib.rs` 与 `src/runtime.rs` 格式差异，尚未进入单元测试、Clippy 或 Wasm 构建。
- 根因：提交前未执行 rustfmt，属于格式门禁问题，不是算法性能或运行时结论。
- 处理：格式问题已修正。GitHub Actions Run `50032339366` 已通过格式、native tests、Wasm Clippy 和 Worker Wasm artifact build，卡点关闭。
- 影响：只阻塞 benchmark CI 的后续步骤；认证/任务领域 Spec 与 Domain 设计继续并行。
- 用户决策：无。
- 状态：已关闭（2026-12-17），验证提交：`210fe4c5df66662e8997808e4bb9f10c0bc577f6`。

### BLK-007：任务领域首轮 CI 的 rustfmt 检查失败

- 等级：B2（可自行修复）
- 阶段：P0-F
- 证据：GitHub Actions Run `50029975842` 在 `Check formatting` 步骤失败；单元测试和 Clippy 因前置格式门禁未执行。
- 根因：初版手写测试断言布局与 rustfmt 输出不一致。
- 处理：根据 Runner 输出修正格式（提交 `56d43bd`、`0817db8`），补充 progress > 100 的范围校验（提交 `52ca65d`）。GitHub Actions Run `50030261488` 已通过 Check formatting、Run unit tests、Run Clippy，卡点关闭。
- 影响：仅阻塞任务领域 crate 的 CI 验收；认证 benchmark 与领域规范继续并行。
- 用户决策：无。

### BLK-008：多层级组织管理、代理授权与任务 reopen 规则（已决策，待完整实施）

- 等级：B1（产品规则已决策；组织管理与任务授权实现继续推进）
- 阶段：P0-C / P0-E / P0-F
- 用户决策（2026-12-18）：
  1. **多负责人**：同一团队允许多名有效负责人，不设置唯一负责人约束。
  2. **多层级汇报**：支持经理 → 主管 → 组长 → 成员等任意深度的直属汇报链；每个用户第一版仍只有一个直属上级。
  3. **代理管理**：支持在明确资源范围、权限集合和有效期限内委派代理管理权限；代理不得自行转授，也不得改变被代理人的永久角色或汇报关系。
  4. **任务 reopen**：采用方案 A。系统管理员，以及持有对应 team/project scope reopen 权限的管理人员，可以重新打开其授权范围内的终态任务。
- 当前实现与差距：
  - `users.manager_id` 已能表达任意深度的单直属上级关系，并已有汇报环检测。
  - RBAC 已支持 global/team/project scope，多名 team_leader 可并存。
  - 当前账号创建应用规则仍主要允许团队负责人创建直属普通成员；尚未完整支持逐级创建/授予下一级管理角色。
  - 当前 Schema 尚无独立的限时代理授权实体；不得把 manager_id 或永久 user_roles 直接当作代理记录。
  - 现有 `task:reopen` 为 team scope 权限目录项；需要补齐 project scope 权限和角色映射，并在服务端按目标任务实际 scope 校验。
- 冻结的组织规则：
  - 汇报关系、团队/项目成员关系、永久 RBAC 角色、临时代理授权是四种独立事实，不得混为一谈。
  - 每个员工只有一个主要直属上级；上级链可以任意深，但不能形成环。
  - 上级不会仅因 manager_id 自动继承下级资源权限；每级管理权限必须显式授予并绑定 scope。
  - 同一团队允许多个负责人；代理关系必须有明确被代理人、代理人、scope、权限白名单、开始/到期时间、撤销时间和审计记录。
  - 代理权限不得超过被代理人在该 scope 内可委派的权限；禁止代理转授权、系统管理员权限委派和跨 scope 使用。
  - 管理员可调整汇报关系；普通管理人员创建下级时，服务端将 manager_id 固定为当前操作者。下一级管理角色只能通过显式、受限的管理角色授予流程获得，不能由客户端请求体自助提升。
- reopen 授权规则：
  - 全局 system_admin 可跨范围执行。
  - 团队任务要求有效 team scope 的 `task:reopen`。
  - 项目任务要求有效 project scope 的 `task:reopen:project`（新增权限目录项）。
  - 授权上下文必须同时校验当前账号有效、角色有效、成员关系有效、目标资源有效；拒绝默认关闭。
- 后续实施：
  1. 新增组织层级/代理授权 Spec 与权限矩阵。
  2. 设计独立代理授权表及有效期/撤销/审计约束，补充迁移和 SQLite 测试。
  3. 扩展账号创建与角色授予用例，支持授权范围内的逐级管理人员创建/晋升，仍禁止自助提权。
  4. 增加任意深度祖先链、环检测、代理过期/撤销/越权/不可转授测试。
  5. 为 team/project scope 分别补齐 reopen 权限及终态任务授权测试。
- 状态：产品决策已完成；实现与验收未完成，不再要求用户对 BLK-008 做选择。

### BLK-009：认证 benchmark 使用了错误的 scrypt crate 参数签名

- 等级：B2（可自行修复）
- 阶段：P0-B
- 证据：GitHub Actions Run `50032202484` 的 native test 编译失败；`scrypt 0.12.0` 的 `Params::new` 实际签名为三个参数 `(log_n, r, p)`，初版误传第四个输出长度参数。
- 根因：未按锁定版本 crate API 核对签名。
- 处理：已按编译器诊断修正为三参数调用，提交 `210fe4c`；GitHub Actions Run `50032339366` 已通过 native tests、Wasm Clippy 和 Worker Wasm artifact build，卡点关闭。
- 影响：认证 benchmark 的 native compile/test 以及后续 Wasm build 暂停；任务领域工作线继续。
- 用户决策：无。
- 状态：已关闭（2026-12-17），验证提交：`210fe4c5df66662e8997808e4bb9f10c0bc577f6`。

### BLK-010：任务领域日期校验新增后 rustfmt 门禁失败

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

### BLK-014：任务 D1 运行时迁移依赖账号/组织基础表（部分解决）

- 等级：B1（数据模型依赖，不阻塞领域查询、应用服务和 Wasm 编译）
- 阶段：P0-E
- 现状：`poc/task-domain/migrations/0001_task_domain.sql` 依赖既有 `users(id)`、`teams(id)`、`projects(id)`。当前账号/组织 D1 migration 尚未冻结和合并；RBAC A/B（BLK-011）仍待决定。
- 已完成：正式 `crates/task-domain/migrations/0001_task_domain.sql` 仍依赖 users/teams/projects；正式 `crates/identity-domain/migrations/0001_identity.sql` 已建立 users/sessions 基础表并通过 SQLite 约束测试。正式 `crates/task-worker` 中的 D1 TaskRepository、SessionRepository 和 SessionRevocationRepository 已接入正式 application ports，Wasm 构建/Clippy Run `50218413550` 通过；任务 Batch 原子语义、事件/审计/通知回滚测试通过。
- 暂缓：将 task migration 接入 Worker 的本地/远程 D1 migration 链；teams/projects/team_members/project_members/RBAC 相关表尚未形成最终迁移顺序；真实 Wrangler D1 端到端写入测试未执行。users/sessions/audit_logs migration 仅在 SQLite CI 验证，未应用到远程 D1。
- 原因：不能在任务 migration 中重复创建 users/teams/projects，也不能提前固定与最终 RBAC/成员关系不一致的外键和资源范围。
- 继续条件：组织与 RBAC 基础表现已冻结并由 `0002_organization_rbac.sql` 提供；下一步将 task-domain migration 接入 Worker 本地 migration runner，并验证从空 SQLite/D1 schema 按 0001→0002→task migration 顺序完整初始化。远程 D1 应用仍需用户对具体 migration 明确授权。
- 影响：当前 D1 Adapter 仅证明 Wasm 编译兼容，不代表真实 D1 表结构和运行时事务验收完成。

### BLK-013：真实 Workers CPU 验证的安全调用通道待确定

- 等级：B0（远程执行授权门禁）/ B1（验证路径）
- 阶段：P0-B
- 现状：benchmark Worker 配置为 `workers_dev=false`、`preview_urls=false`，且无 D1 binding。它不会提供稳定公网入口，因此 CI Wasm 构建不能测量 Workers 实际 CPU/内存。
- Cloudflare 官方文档说明 `wrangler dev --remote` 会把代码上传到 Cloudflare 临时 Preview 环境，并在远端执行；这与持久化生产部署不同，但仍属于远程执行，需要用户对指定 commit 明确授权。
- 方案 A：经授权使用 `wrangler dev --remote`，只执行硬编码合成向量，不绑定 D1；验证该模式在当前 workers_dev/preview_urls 关闭配置下是否可用，并从平台侧采集 CPU/内存数据。
- 方案 B：临时启用专用 benchmark Worker 的 workers.dev URL，增加高熵访问密钥、限流和部署后关闭流程；会产生短期公网可达面，不推荐作为首选。
- 方案 C：暂缓真实 Workers 资源验证，仅保留本地/CI 正确性与 Wasm 兼容结论；不据此选择生产 KDF。
- 推荐：A；若当前配置不允许 remote dev 在不启用稳定公网 URL 的情况下运行，再评估 B；C 仅作为临时延后，不代表 KDF 已通过。
- 影响：KDF 生产选型保持 Blocked；任务领域、账号 Spec、数据模型和统计工作继续。
- 用户决策：到实际远程运行前，提供指定 commit、执行方式、数据绑定（无）、公网暴露情况和回滚方式，请求一次明确授权。

参考：
- https://developers.cloudflare.com/workers/local-development/（Wrangler remote development）
- https://developers.cloudflare.com/workers/configuration/routing/workers-dev/（workers.dev 是公开 URL）
- https://developers.cloudflare.com/changelog/post/2025-09-17-update-preview-url-setting/（Preview URL 显式启用）


### BLK-015：任务通知事件与接收人映射（产品规则已冻结，实施中）

- 等级：B1（实现工作项；不再需要用户决策）
- 阶段：P0-F
- 用户决策（2026-12-18）：第一版只做 D1 站内通知，不接邮件、IM、短信或浏览器 Push；采用 `docs/NOTIFICATION-SPEC.md` 第 2 节的直接相关人收件人映射。
- 已冻结规则：进展/阻塞/验收申请/完成通知创建者；验收退回通知负责人；截止日期变化和 reopen 通知创建者及负责人并排除操作者；按 `(event_id, recipient_id)` 去重；不因 manager_id 自动通知汇报链，不默认通知所有团队负责人或协作者；禁用/归档用户不接收新通知。
- 一致性：任务主体、TaskEvent、notifications 必须同一 D1 Batch 原子写入；通知失败则任务操作整体回滚。通知读取和已读操作必须绑定认证上下文中的当前用户。
- 当前实现边界：正式 Worker 任务创建路径已有 task_assigned 通知；其他事件到通知的映射、正式通知 API/UI 仍需逐项核验和补齐。纯领域 SQL/POC 测试不等于生产通知闭环。
- 下一工作项：审计正式任务事件写入用例及 D1 Batch 适配器，按冻结映射补齐通知行、去重/回滚测试，再实现当前用户隔离的通知列表、未读数和已读 API。
- 状态：产品决策关闭；代码实施未完成。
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

### BLK-016：正式 Worker Topcoat 路由发现根模块不匹配（PR #1，待修复）

- 等级：B2（可自行修复；不需要用户产品决策）
- 阶段：P0-F / P1 UI
- 证据：Draft PR #1 head 8328fb8a263b3f7cc16f6d23c2cab2cdba27d4bb，Worker Run 50279778417 的 UI smoke 失败；日志在 Topcoat 0.9.0 启动时报告 module path must be under module router's root，随后 GET / 返回 500。
- 初步根因：module_router!().discover() 位于 crates/task-worker/src/app.rs，而页面 handler 分布在 app 模块之外的 sibling modules（包括 ui）；发现根不包含这些模块路径。
- 影响：PR 分支本地 Wrangler SSR/UI smoke 无法通过；不影响 main 已通过的旧版 Worker CI 结论，但 PR 功能不可验收。
- 修复方向：将 Router 宏调用放在 crate root 的共同模块层级，或把路由模块调整到 router root 之下；必须按 Topcoat 0.9.0 API 验证，禁止仅屏蔽 smoke。
- 验收：本地 Wrangler 能启动；/、/health、/my-tasks、/teams、/projects、/notifications、/admin/users、/reports、任务详情路由返回预期状态；CSS/JS asset 可取；fmt、Wasm、Clippy、migration 全部通过。
- 状态：待修复；位于 PR #1，未合并 main。

### BLK-017：POC Session smoke 将预期 404 视为 curl 失败

- 等级：B2（可自行修复）
- 阶段：P0-A / P0-H
- 证据：PR #1 的 TeamWork Rust Worker and D1 POC Run 50279778355，job 155085882198。Rustfmt、Wasm build、Clippy、cargo-audit、npm audit 和本地 D1 migrations 均通过；最后 Session 过期检查请求返回 404，因 curl 使用 --fail 以 exit 22 结束。
- 根因：测试同时要求 404 是合法的未认证/路由不可用结果，却使用 curl --fail 将 4xx 转成命令失败；测试未正确捕获状态码。
- 修复方向：该单次请求使用 curl --silent --show-error --output ... --write-out '%{http_code}'，不带 --fail；再明确允许的状态码，并检查 body 不包含已认证用户身份。保留 Worker 存活与其他 Session 隔离断言。
- 状态：待修复；属于 PR #1 workflow 中的 POC job，不是 main 已交付失败。

### 2026-12-19：PR #1 最新 head 与 Actions 状态复核

- main 当前 head：`cd580d3a2ff892bcdca8a1590156bfbda3e18c9f`；PR #1（`feature/task-lifecycle-api`）仍为 Draft、未合并，head：`4ab255eea5700c712d566e048fe89c2d45a8d39e`。PR base SHA 与当前 main head 一致。
- 本次查询 main head 的 push / pull_request workflow runs 均未返回关联运行，combined status 也没有状态项；因此不将 PR 的验证结果计入 main。
- PR head 当前 Actions：Product Core Run `50453635496`（#300）已成功；TeamWork - Rust Worker and D1 POC Run `50453635484`（#110）运行中，已通过 Rust 格式检查并正在构建正式 Worker；TeamWork - Product Worker Run `50453635477`（#277）运行中，已通过格式、正式 Worker Wasm build 与 Clippy，正在安装锁定的 Worker tooling；Auth Benchmark Run `50453635479`（#203）排队中。
- 本次审阅 PR #1 的迁移清单，发现 `0007_delegation_window_reuse.sql` 是仅用于 ledger 兼容的空迁移占位，实际重叠时间窗触发器位于 `0007_permission_delegation_overlap.sql`。两者文件名不同，不构成同名冲突；但后续应在 migration runner 的排序/ledger 测试中确认两个迁移均只执行一次且顺序稳定。
- 通知实现抽查：`0008_task_event_notifications.sql` 通过 TaskEvent AFTER INSERT trigger 创建通知；唯一约束 `(event_id, recipient_id)` 与接收人映射测试覆盖 creator/assignee 去重、actor 排除、禁用/归档用户过滤和回滚。PR 的 Product Core 成功为这些 SQLite 测试提供当前 head 的 CI 证据；Worker 真实 D1/SSR 验收仍待 Run #110/#277 完成。
- 处理结论：本次未发现需要立即阻止 PR 的已证实 SQL 缺陷；不擅自合并 Draft PR。待运行中的 Worker jobs 完成后，读取完整失败日志并修复普通失败；若通过，再继续 PR 差异与权限/迁移审计。
