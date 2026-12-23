# TeamWork

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](LICENSE)

本仓库原创内容采用 [MIT + NO CLAUDE License（MITNC-1.0）](LICENSE)。除 Anthropic, PBC 及该许可定义的关联方、代理人员和相关系统外，其他主体按许可文本获得 MIT 风格的使用、修改、分发和商用权限。**MITNC-1.0 是 source-available 自定义许可，不是 OSI 认可的 Open Source 许可。** 第三方依赖和具有独立版权声明的内容继续遵循其各自许可，不因本仓库许可变更而重新许可，详见 [第三方组件与许可证说明](THIRD-PARTY-NOTICES.md)。

个人零预算优先的内部团队任务管理系统。目标规模约 20–100 人，支持主管分配任务和员工自主创建任务。

## 当前阶段

**Phase 0：认证与业务领域基础建设中。** 任务领域与账号领域已有独立 Rust POC 和 CI；任务状态机、事件、通知、阻塞时长、项目进度和按时完成领域计算已通过独立 CI。认证 KDF 已通过本地/CI 正确性与 Wasm 构建，但尚未完成 Workers 实际 CPU/内存验收。Cloudflare Worker 保持无公网入口；Cloudflare Builds 已整体禁用，Worker POC 的 GitHub Actions 也仅保留手动触发，普通 push 不会构建或部署。详见[当前状态](docs/PHASE-0-CURRENT-STATUS.md)。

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
