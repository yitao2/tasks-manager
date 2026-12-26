# TeamWork

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](LICENSE)

本仓库原创内容采用 [MIT + NO CLAUDE License（MITNC-1.0）](LICENSE)。除 Anthropic, PBC 及该许可定义的关联方、代理人员和相关系统外，其他主体按许可文本获得 MIT 风格的使用、修改、分发和商用权限。**MITNC-1.0 是 source-available 自定义许可，不是 OSI 认可的 Open Source 许可。** 第三方依赖和具有独立版权声明的内容继续遵循其各自许可，不因本仓库许可变更而重新许可，详见 [第三方组件与许可证说明](THIRD-PARTY-NOTICES.md)。

个人零预算优先的内部团队任务管理系统。目标规模约 20–100 人，支持主管分配任务和员工自主创建任务。

## 当前阶段

**V1：核心业务功能已接入，正在进行安全、可靠性和交付验收；尚未达到真实员工试用或生产可用状态。**

已接入任务生命周期、进度与验收、多层级组织/团队/项目管理、RBAC 与限时代理、站内通知、基础统计与 CSV、审计、管理员账号目录/资料编辑/禁用启用/终态归档，以及只读系统设置与本地备份恢复工具。详见[完整产品开发计划](docs/PRODUCT-DEVELOPMENT-PLAN.md)。

尚未关闭的关键门禁：

- **M1 认证闭环**：登录、Session 查询/登出、首次/主动改密、管理员重置密码、账号创建和首个管理员初始化的 API/UI 已接线；但生产密码 KDF 仍由 fail-closed `WorkerKdfGate` 阻断，真实登录与凭据签发尚不可用。
- **M3 统计分析**：Asia/Shanghai 统计窗口、个人/团队/项目 JSON/CSV、日/周/月趋势、逾期龄、临近截止、陈旧任务、阻塞原因和阻塞龄均已接入。Core #51901782291 已通过 migration 0028 任务列表索引及 dense/sparse task-list 容量基准；阻塞区间投影容量由 Core #51898214242 通过。Product Worker #51939514837 全量 46/47 通过（0 failure、1 cache-hit skipped），并复验个人/团队/项目统计窗口、无 Scope 空状态、双向部分失败和跨 Scope 403。20/50/100 用户 × 六 API × 3 轮本地负载均通过；100 用户跨轮最差 P95：Session 662.0ms、个人统计 1,080.1ms、时间统计 1,385.2ms、任务列表 1,233.0ms、通知 1,185.5ms、进度写入 1,506.2ms。100 用户三轮总耗时 4,439/4,899/4,679ms。以上仅为本地 Wrangler/D1 数据，不代表生产容量；远程 Cloudflare D1 rows_read/duration/并发证据仍待授权和实测。
- **M4 安全与可靠性**：Product Worker #51978743802 对 SHA `8314153fe7dbd9c1be7f7bbe756a7955f0fa6a88` 完整 success；40/40 原生测试通过，覆盖 Rustfmt、正式 Worker Wasm build/Clippy、Rust/npm 依赖审计、真实 Age + Wrangler local D1 备份恢复、源/恢复 SQLite integrity_check/foreign_key_check、15 类关系快照、10 项业务不变量、Topcoat artifact、SSR/Chromium、账号/组织/Session/限流 D1 专项及 migrations/ledger。PBKDF2 Web Crypto 本地 Worker Runtime 固定参考向量由 Auth Benchmark #51969081825 逐字节比较通过。以上均为本地/隔离环境证据；Workers Free 真实 KDF CPU/内存/并发和算法审批、远程 D1 容量、生产 Time Travel/异地介质/远程恢复仍未完成。
- **M5 内部试用**：管理员操作手册、员工快速上手、FAQ/事故 Runbook 和内部试用计划均已整理为验收草稿；`scripts/check-docs.py` 已接入 Worker CI。最新 Product Worker #51987697197 对 README + docs 下全部 39 份文档（共 40 份 Markdown 文档）、62 个本地链接和所有 code fence 静态检查通过。真实认证、生产部署、容量/灾备门禁未解除；真实账号发放、员工旅程人工演练、小范围试用和用户验收尚未开始。
- **最新安全与交付验收**：Product Worker #51987697197 完整 success，Team/Project 生命周期 Chromium 10 项断言通过；同轮 Rustfmt、Wasm build/Clippy、原生测试、Rust/npm 依赖审计、Age/Wrangler local D1 恢复、SSR/Chromium、D1 专项、migrations/ledger 及 40 份 Markdown 文档/62 个本地链接/code fence 检查通过。此前 Product Worker #51976032205 已通过恢复业务不变量 10/10；Product Core #51979925456、#51981103018 success；Auth Benchmark #51978746392 success。个人/Team/Project 时间统计独立 Python 参考复算由 #51979925456 通过；真实业务样本校验器 9 项 Core 单测由 #51981103018 通过。Session 签发失败后的 Topcoat CookieJar 适配器级测试已由 Product Worker #51978743802 完整 success（40/40 原生测试）；真实 Worker HTTP D1 Batch 故障注入仍待验收。生产 KDF、真实凭据发放、远程 D1、部署和员工 UAT 门禁继续保持关闭。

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
