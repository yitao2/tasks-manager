# TeamWork

个人零预算优先的内部团队任务管理系统。目标规模约 20–100 人，支持主管分配任务和员工自主创建任务。

## 当前阶段

**Phase 0：技术可行性验证。** 当前候选技术栈为 Rust + Topcoat + Cloudflare Workers + D1。Topcoat Cloudflare Adapter 尚未通过本项目 POC，不能视为已验证的生产方案。

## 文档

- [总体设计](docs/TEAMWORK-SYSTEM-DESIGN.md)
- [Phase 0 验证计划](docs/PHASE-0-PLAN.md)
- [Phase 0 执行记录](docs/PHASE-0-TEST-RESULTS.md)
- [版本兼容基线](docs/VERSIONS.md)
- [技术决策记录](docs/DECISIONS.md)
- [Topcoat Worker POC](poc/topcoat-worker/README.md)
- [D1 原生 Binding 验证记录](poc/topcoat-worker/D1-API-VERIFICATION.md)

## 执行原则

- 先验证技术链路，再开发完整业务。
- 不假设所有 Rust crate 都支持 `wasm32-unknown-unknown`。
- Domain/Application 不直接依赖 Cloudflare API。
- 不使用真实员工数据进行 POC。
- 未经明确授权，不创建或修改 Cloudflare 远程资源，不执行部署。
- 版本、命令、测试证据和技术决策均记录在仓库。

## 提交约定

- Git commit message 必须完全使用中文，不使用英文类型前缀，例如 `feat:`、`fix:`、`ci:`、`refactor:`。
- 推荐使用简洁的中文动作描述，例如“修复本地 Worker 构建问题”“增加 D1 参数绑定验证”“完善会话隔离测试”。
- Rust 对外公开的项目 API（`pub`）必须提供中文 Rustdoc 文档注释；`pub(crate)` 和 `pub(super)` 也按同一标准处理。
- Rust 实现注释优先使用中文，依赖、协议、API 等专有名称保留原文。
