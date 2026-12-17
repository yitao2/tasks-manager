# TeamWork 技术决策记录

## DEC-0001：Phase 0 采用 Adapter 已验证的锁定版本组合

- 日期：2026-12-17
- 状态：暂定，等待 TeamWork POC 构建
- 决策：先按 `topcoat-cloudflare 0.2.0` 上游兼容矩阵使用 Topcoat 0.9.0、worker 0.8.7、Rust 1.98.1、Wrangler 4.142.0。
- 原因：Adapter 0.2.0 的 Cargo workspace 和安装指南均锁定 Topcoat 0.9.0；不能把 Topcoat 最新 0.12.1 视为兼容版本。
- 影响：先验证兼容组合，不进行独立依赖升级。后续升级必须重新执行构建和端到端 POC。

## DEC-0002：用 GitHub Actions Runner 作为联网构建环境

- 日期：2026-12-17
- 状态：已采用
- 决策：当前 ChatGPT 云端容器缺少 Rust 工具链且无外网 DNS，Phase 0 构建验证通过 GitHub Actions Runner 执行。
- 原因：Runner 可安装 Rust/Wasm target 并从 crates.io/npm/GitHub 获取依赖；构建过程与日志保存在仓库。
- 边界：Actions 只执行构建和本地模拟，不创建 Cloudflare 资源、不部署 Worker，也不访问真实业务数据。

## DEC-0003：上游 D1 示例只作为集成参考

- 日期：2026-12-17
- 状态：已采用
- 决策：不直接把上游 D1 示例的实验性 ORM/driver 引入 TeamWork。
- 原因：上游示例依赖未正式发布的 Toasty D1 driver Git revision，且没有认证；TeamWork 应独立验证 Worker D1 Binding、SQL 参数绑定、Batch 和并发控制。

## DEC-0004：先验证最小 Topcoat Worker，再接入 D1

- 日期：2026-12-17
- 状态：执行中
- 决策：TeamWork 自身 POC 分两步验证：先验证 Wasm 构建、SSR 和 POST 服务端路由，再通过官方 `workers-rs` D1 Binding 验证 SQL 和 Batch。
- 原因：将 Adapter / 页面运行问题与数据库 Binding 问题隔离，避免直接复制上游完整示例或引入未发布的 Toasty D1 driver。
- 影响：POC 暂不引入前端框架、ORM、认证和正式业务模型；每一层通过本地 CI 后再增加下一层。
