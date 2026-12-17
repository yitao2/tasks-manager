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

## DEC-0005：以 Cloudflare 免费计划资源额度作为 Phase 0 验收基线

- 日期：2026-12-17
- 状态：已采用
- 决策：Phase 0 以 Workers Free 与 D1 Free 的官方额度作为初期运行预算；远程实测前不认定免费部署可满足生产使用。
- 原因：Workers Free 每次请求 CPU 上限为 10 ms；D1 Free 有每日行读取/写入额度、单库容量和每次 Worker 调用查询数限制。SSR、会话验证和任务列表查询可能消耗 CPU 与 D1 额度。
- 验收要求：典型核心请求 CPU 目标不超过 8 ms，任何核心请求不得超过 10 ms；D1 查询需分页、索引化并控制 N+1；记录每日读写量估算。
- 影响：如果真实 Worker CPU 持续超过免费额度，必须优化请求路径或重新评估部署成本，不得仅凭本地构建通过判定免费方案可用。
