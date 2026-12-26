# TeamWork

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](LICENSE)

本仓库原创内容采用 [MIT + NO CLAUDE License（MITNC-1.0）](LICENSE)。除 Anthropic, PBC 及该许可定义的关联方、代理人员和相关系统外，其他主体按许可文本获得 MIT 风格的使用、修改、分发和商用权限。**MITNC-1.0 是 source-available 自定义许可，不是 OSI 认可的 Open Source 许可。** 第三方依赖和具有独立版权声明的内容继续遵循其各自许可，不因本仓库许可变更而重新许可，详见 [第三方组件与许可证说明](THIRD-PARTY-NOTICES.md)。

个人零预算优先的内部团队任务管理系统。目标规模约 20–100 人，支持主管分配任务和员工自主创建任务。

## 当前阶段

**V1：核心业务功能已接入，正在进行安全、可靠性和交付验收；尚未达到真实员工试用或生产可用状态。**

已接入任务生命周期、进度与验收、多层级组织/团队/项目管理、RBAC 与限时代理、站内通知、基础统计与 CSV、审计、管理员账号目录/资料编辑/禁用启用/终态归档，以及只读系统设置与本地备份恢复工具。详见[完整产品开发计划](docs/PRODUCT-DEVELOPMENT-PLAN.md)。

尚未关闭的关键门禁：

- **M1 认证闭环**：登录、Session 查询/登出、首次/主动改密、管理员重置密码、账号创建和首个管理员初始化的 API/UI 已接线；但生产密码 KDF 仍由 fail-closed `WorkerKdfGate` 阻断，真实登录与凭据签发尚不可用。
- **M3 统计分析**：Asia/Shanghai 统计窗口、个人/团队/项目 JSON/CSV、日/周/月趋势、逾期龄、临近截止、陈旧任务、阻塞原因和阻塞龄均已接入。Core #51901782291 已通过 migration 0028 任务列表索引及 dense/sparse task-list 容量基准；阻塞区间投影容量由 Core #51898214242 通过。Worker #51927043595 全量 47/47 通过；Chromium 统计验收覆盖个人/团队/项目窗口与日/周/月粒度联动，并新增无 Team/Project Scope 普通成员旅程：个人统计正常、团队/项目列表为空、页面显示明确空状态且不发起 Scope 统计请求；手工构造团队/项目统计 JSON 与 CSV 请求均返回 403 permission_denied，不返回下载文件。20/50/100 用户 × 五读一写 × 3 轮本地负载均通过；最新 100 用户跨轮最差 P95：Session 747.3ms、个人统计 1,308.7ms、时间统计 1,605.5ms、任务列表 1,670.2ms、通知 1,080.4ms、进度写入 1,122.1ms；三轮耗时 5,374/4,342/4,228ms。以上仅为本地 Wrangler/D1 数据，不代表生产容量。以上仅为本地 Wrangler/D1 数据，远程 Cloudflare D1 rows_read/duration/并发证据仍待授权和实测。
- **M4 安全与可靠性**：Product Worker Run [#51939514837](https://github.com/yitao2/tasks-manager/actions/runs/51939514837) 对 SHA `ae993087e768f0e31cd2c5ea524bca83cca69c34` 全量成功（46/47 success、0 failure、1 cache-hit skipped），覆盖 Rustfmt、Wasm/Clippy、原生测试、Rust/npm 依赖审计、真实 Age + Wrangler 本地 D1 备份恢复、源库/恢复库 SQLite 完整性与外键检查、15 类业务关系快照、Topcoat SSR/Chromium、账号/组织/Session D1 专项和 28 项 migrations/ledger。20/50/100 用户本地容量、账号归档 Chromium UI、KDF fail-closed 创建/重置/首次改密失败路径均有独立通过证据。统计 CSV/JSON summary 一致性浏览器回归已由 Worker #51947711299 完整通过；百分比两位小数容差修订已由 Worker #51948408552 完整通过（46/47 success、0 failure、1 cache-hit skipped）。Workers Free 真实 KDF CPU/内存/并发、Cloudflare D1 线上容量、生产 Time Travel、外部备份介质和异地恢复证据仍开放。
- **M5 内部试用**：员工快速上手、管理员操作和事故 Runbook 已整理为验收草稿，但生产 KDF/真实登录、生产部署和容量/灾备门禁未解除；真实账号发放、员工旅程演练、小范围试用和用户验收尚未开始。
- **最新安全矩阵：** Product Worker #51939514837 对 SHA `ae993087e768f0e31cd2c5ea524bca83cca69c34` 全量通过；本地 Wrangler HTTP/D1 smoke 验证 Bootstrap、可信来源限流、账号创建/重置/首次改密的 KDF fail-closed 与无部分写入，Chromium 统计窗口交互和 Session E2E 均通过。Session 签发时账号状态/auth_version 竞态 SQL 回归由 Product Core #51947534636 通过。上述结果不解除生产 KDF 和远程操作门禁。

当前日常开发主线为 `main`；普通功能直接在 `main` 小步提交，只有认证/密码学、破坏性迁移和远程实验等高风险工作才使用短期分支。代码合并不等于生产部署；当前未开放员工公网入口，也未执行生产 D1 操作或生产部署。

最新执行队列、CI SHA 和阻塞状态见[执行计划](docs/EXECUTION-PLAN.md)与[阻塞台账](docs/EXECUTION-BLOCKERS.md)。[Phase 0 Cloudflare 远程状态](docs/PHASE-0-CURRENT-STATUS.md)是 2026-12-18 的历史快照，不再作为当前产品状态来源。

## 文档

- [完整文档索引](docs/INDEX.md)
- [总体设计](docs/TEAMWORK-SYSTEM-DESIGN.md)
- [完整产品开发计划](docs/PRODUCT-DEVELOPMENT-PLAN.md)
- [Phase 0 验证计划](docs/PHASE-0-PLAN.md)
- [Phase 0 执行记录](docs/PHASE-0-TEST-RESULTS.md)
- [Phase 0 Cloudflare 远程验证准备](docs/PHASE-0-CLOUDFLARE-REMOTE.md)
- [Phase 0 当前远程状态](docs/PHASE-0-CURRENT-STATUS.md)
- [版本兼容基线](docs/VERSIONS.md)
- [技术决策记录](docs/DECISIONS.md)
- [Topcoat Worker POC](poc/topcoat-worker/README.md)
- [D1 原生 Binding 验证记录](poc/topcoat-worker/D1-API-VERIFICATION.md)
- [Session API 与安全边界](poc/topcoat-worker/SESSION-API-VERIFICATION.md)
- [认证 KDF Benchmark POC](poc/auth-benchmark/README.md)
- [任务领域 POC](poc/task-domain/README.md)
- [账号领域 POC](poc/account-domain/README.md)

## 执行原则

- 先验证技术链路，再开发完整业务。
- 不假设所有 Rust crate 都支持 `wasm32-unknown-unknown`。
- Domain/Application 不直接依赖 Cloudflare API。
- 不使用真实员工数据进行 POC。
- 未经明确授权，不创建或修改 Cloudflare 远程资源，不执行部署。
- 版本、命令、测试证据和技术决策均记录在仓库。

## 提交约定

- Git commit message 使用 Conventional Commits 格式：英文类型前缀 + 中文说明。
- 格式：`<type>: <中文说明>`。
- 常用类型：`feat`（功能）、`fix`（修复）、`docs`（文档）、`ci`（持续集成）、`refactor`（重构）、`test`（测试）、`style`（格式调整）、`chore`（维护）。
- 冒号后的说明必须使用中文；技术名词、API、crate 名称等可保留原文。
- 示例：`feat: 增加任务创建接口`、`fix: 修复 D1 并发更新问题`、`ci: 完善本地 Worker 自动化验证`。
- Rust 对外公开的项目 API（`pub`）必须提供中文 Rustdoc 文档注释；`pub(crate)` 和 `pub(super)` 也按同一标准处理。
- Rust 实现注释优先使用中文，依赖、协议、API 等专有名称保留原文。
