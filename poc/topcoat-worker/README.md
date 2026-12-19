# TeamWork Topcoat Worker POC

本目录用于验证 TeamWork 选定技术栈在 Cloudflare Workers 本地运行时的可行性，不包含正式业务实现。

## 锁定技术版本

- Rust 1.98.1（Edition 2024）
- Topcoat 0.9.0
- topcoat-cloudflare 0.2.0
- worker 0.8.7
- Wrangler 4.142.0
- Node.js 24.15.0

## 当前验证范围

- Rust 编译为 `wasm32-unknown-unknown`。
- Topcoat SSR 首页与 POST 服务端路由。
- Playwright Chromium 真实浏览器表单交互与 Cookie/Session 验证。
- Cloudflare 官方 Worker D1 Binding。
- D1 参数绑定、CRUD、Batch、Batch 失败回滚；验证超过 i32 上限的 64 位 ID。
- 带版本条件的乐观锁更新。
- D1 任务进度更新、追加式进展记录与任务事件的单批次原子写入适配（CI Wasm 编译验收；真实 Wrangler D1 集成待基础表迁移冻结）。
- Topcoat Session Token 与 D1 TokenHash 持久化。
- Cookie 属性、用户数据隔离、Token 轮换、退出撤销和过期检查。
- 双用户交错并发请求隔离；验证超过 i32 上限的 user_id。
- D1 SQL 导出、恢复到独立本地数据库和逐表数据比对。
- Rust 格式检查与 Clippy。

Session 测试通过模拟用户 ID 建立测试会话，仅用于验证会话生命周期与数据隔离。测试路由采用独立编译期 cfg：只有在本地 POC CI 的构建、Clippy 和 Wrangler smoke 步骤显式设置 `TEAMWORK_POC_SESSION_TESTS=1` 时才编译；Phase 0 部署 job 不设置该标记，因此远程 POC Worker 构建不包含模拟身份路由。它不包含真实账号凭据校验，不能作为生产登录入口。

## 本地运行

需要 Node.js 24.15.0、npm 12.1.0、Rust 1.98.1、`wasm32-unknown-unknown` target 和 Linux 构建依赖。

安装依赖：

```bash
npx --yes npm@12.1.0 ci
npx playwright install chromium
```

启动本地 Worker：

```bash
npm run dev
```

另开终端执行真实浏览器 smoke test：

```bash
TEAMWORK_BASE_URL=http://127.0.0.1:8788 node scripts/browser-smoke.mjs
```

构建：

```bash
npm run build
```

格式与静态检查：

```bash
cargo fmt --all -- --check
cargo clippy --target wasm32-unknown-unknown --all-targets -- -D warnings
cargo audit --file Cargo.lock
```

本地 Wrangler 使用本地 D1，不需要 Cloudflare 账户，不创建远程数据库或部署 Worker。

## Cloudflare Phase 0 远程验证

仅在用户明确授权后，使用独立的 `phase0` 环境：

```bash
bash scripts/cloudflare-build.sh
npm run deploy:phase0
```

远程 D1 `teamwork-phase0-poc` 已由用户创建，UUID 已配置在 `wrangler.jsonc` 的 `env.phase0.d1_databases[0].database_id`。Workers Builds 的 `scripts/cloudflare-build.sh` 会安装 Rust 1.98.1、Wasm target 和 npm 依赖。部署脚本会校验部署许可和 UUID，先检查数据库并应用远程 migrations，成功后才部署 `teamwork-topcoat-poc-phase0`。该环境只包含 `DB` 绑定，不包含本地恢复库 `DB_RESTORE`。

**安全边界：** 当前 POC 的 Session 创建入口接受模拟用户 ID，不执行真实账号认证。远程 Worker 仅用于短期技术验证，只能写入合成数据，不得用于生产或存储真实个人数据。验证结束后是否保留/删除远程资源由用户决定。

## CI 验收

专用工作流：`.github/workflows/teamwork-poc.yml`

CI 在本地 Wrangler 环境执行：

1. 应用 D1 migrations。
2. 验证首页 SSR 和 POST 服务端交互。
3. 验证 D1 参数化创建、读取、更新、删除。
4. 验证旧版本更新不能覆盖新数据。
5. 验证 Batch 顺序执行和失败整体回滚。
6. 创建两个独立 Session，验证 Cookie 隔离和用户数据隔离。
7. 验证 Token 轮换后旧 Token 失效、新 Token 有效。
8. 验证退出撤销与过期会话拒绝访问。
- 先使用有效 Session B 访问 GET `/test/session` 并断言用户身份，再将对应本地 D1 Session 的过期时间置零；随后对同一路由重放旧 Cookie，要求响应不再包含该用户身份。这样不引入与过期 Session 验收无关的额外路由探针。
9. 验证两个 Session 的交错并发请求不会串用用户身份。
10. 使用同一旧 Cookie 发起 20 路并发 Token 轮换，验证最多一个请求成功。
11. 使用 Playwright Chromium 验证真实浏览器表单交互、Cookie 属性和 Session 用户隔离。
12. 导出 D1 SQL 并恢复到独立本地数据库，比较业务表数据。

TeamWork POC #43 已通过完整本地回归；远程 D1/Worker 行为尚未验证。最终验收状态以 GitHub Actions 最新成功运行及 `docs/PHASE-0-TEST-RESULTS.md` 为准。

## 安全与部署边界

- 所有 SQL 使用固定语句模板和参数绑定，禁止拼接用户输入构造 SQL。
- D1 Binding 从当前请求环境获取，不存储为进程级全局连接。
- 远程环境要求显式配置用户创建的 D1 UUID；部署脚本只检查和使用既有数据库，不自动创建远程 D1。
- D1 异步调用通过 Worker SDK 提供的 `SendWrapper` / `IntoSendFuture` 处理非 Send Future。
- Session 表只保存 TokenHash，不保存原始 Token。
- 当前模拟会话路由只用于本地 POC；正式系统必须接入真实账号认证、用户管理和管理员初始化。
- 未经用户明确授权，不创建 Cloudflare 远程资源、不部署 Worker、不访问真实业务数据。
- Phase 0 远程 Worker 在真实应用内认证、授权、CSRF 与限流完成前必须关闭 workers.dev 和 Preview URL。第一版不依赖 Worker-level Access；完成应用认证安全验收后才允许开放 workers.dev。
