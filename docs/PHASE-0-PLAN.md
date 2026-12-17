# TeamWork Phase 0：技术可行性验证方案

> 版本：0.1.9 | 日期：2026-12-17 | 状态：本地 POC #43 全链路已通过；远程 Worker/CPU 待授权验证；正式认证待选型
>
> 目标：验证 Rust + Topcoat + Cloudflare Workers + D1 的最小端到端链路。TeamWork POC #43 已通过本地 Rust/Wasm、D1、64 位 ID/user_id、Session、双用户并发隔离、Token 竞争、真实浏览器、安全回归、依赖审计和导出恢复验证；所有未经实测的能力均标记为“待验证”。

## 1. 验证目标

证明以下链路可运行：

```text
浏览器 -> Cloudflare Worker -> Topcoat 页面/Procedure -> Rust 业务逻辑 -> D1 Binding -> D1
```

POC 只实现最小页面、服务端交互、D1 CRUD/Batch/乐观锁、Session 生命周期与用户隔离、本地运行和（获授权后）远程部署。不开发完整业务功能，不使用真实员工数据。

## 2. 前置约束

- 不假设所有 Rust crate 支持 `wasm32-unknown-unknown`。
- 不假设完整 Tokio Runtime 可在 Workers 运行。
- 不假设 Topcoat 所有 API 均与 Cloudflare Adapter 兼容。
- Adapter 文档声明不等于本项目已验证。
- 未经明确授权，不创建/修改远程 Cloudflare 资源或部署。
- 不把密码、公司数据或密钥写入 POC、日志或公开仓库。

## 3. 技术基线核实

| 项目 | 核实内容 | 状态 |
|---|---|---|
| Rust | 1.98.1、Edition 2024、wasm32-unknown-unknown | 本地 POC 已验证 |
| Topcoat | 0.9.0 | 本地 POC 已验证 |
| Cloudflare Adapter | topcoat-cloudflare 0.2.0，固定 commit 见执行记录 | 本地 POC 已验证；维护风险待治理 |
| `worker` crate | 0.8.7 | 本地 POC 已验证 |
| Wrangler | 4.142.0 | 本地 POC 已验证；远程部署待验证 |
| D1 | 本地 Binding、迁移、CRUD、Batch、恢复 | 本地 POC 已验证；远程 D1 待验证 |

版本策略：优先采用 Adapter 明确声明且实际测试的组合；固定 `Cargo.lock`、`package-lock.json` 和工具链版本；记录版本来源及验证证据。不得仅因上游发布新版本而单独升级依赖。

### 2026-12-17 首轮资料核实（非实测）

| 项目 | 当前发现 | 状态 |
|---|---|---|
| Topcoat | 官方 GitHub README 明确标注 Early-stage / experimental，存在破坏性变更风险 | 已核实公开资料；需 POC 评估风险 |
| Topcoat Cloudflare Adapter | `topcoat-cloudflare` 文档当前显示 0.2.0；配套 npm 包为 `@topcoat-cloudflare/adapter` | 版本线索已核实；未安装/编译 |
| Adapter 运行边界 | 文档称支持 HTTP rendering、procedures、reactive shards、streaming、cookies、Workers bindings；Persistent connected rendering 与原生 Tokio/文件系统/数据库集成需要额外平台支持 | 已核实公开资料；必须逐项 POC |
| Cloudflare Rust | 官方支持通过 `workers-rs` 编写 Rust Worker，要求 `wasm32-unknown-unknown`；D1 binding 可从 Worker 环境访问 | 官方资料已核实 |
| Wasm 线程 | Cloudflare Workers 的 Wasm runtime 不支持线程 | 官方资料已核实 |
| Wrangler | 当前容器无法联网，未能确认安装版本 | BLOCKED |

重要判断：Topcoat + Cloudflare Adapter 目前只能作为候选技术路线，不能在完成编译、页面交互、D1 和请求状态 POC 前认定适合生产。尤其不能把 Topcoat 常规服务器运行时的 Tokio/数据库能力直接推定为 Workers 运行时能力。


## 4. 执行阶段

### P0-A：环境与仓库检查

- 检查 `rustc`、`cargo`、`rustup`、Node.js、npm、Wrangler。
- 检查 `wasm32-unknown-unknown` target。
- 确认当前工作目录和 Git 状态，避免覆盖用户项目。
- 建立独立 POC 目录。

**验收：** 工具版本可复现；不修改已有项目；版本与环境信息有记录。

### P0-B：最小 Wasm 编译

- 按 Adapter 实际要求创建最小 Rust Worker。
- 添加入口、宏和必要依赖。
- 编译 `wasm32-unknown-unknown` release。
- 检查依赖树中的原生系统 API、线程、文件系统和不兼容依赖。

**验收：** 编译成功；记录产物大小；不依赖常驻 Tokio Runtime。

### P0-C：页面与交互

- 返回最小 HTML 页面并验证 SSR。
- 实现一个 Topcoat 交互，触发服务端 Rust 逻辑。
- 验证成功和失败响应。

**验收：** 浏览器可访问；交互确实经过服务端；页面展示与服务端结果一致；错误不泄漏内部信息。

### P0-D：D1

创建测试表：

```sql
CREATE TABLE IF NOT EXISTS poc_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
```

验证 Prepared Statement、参数绑定、CRUD、乐观锁更新、`batch()` 原子性、本地/远程迁移和 Rust 类型映射。

**验收：** CRUD 成功；参数绑定有效；Batch 失败行为符合预期；迁移流程可复现。

### P0-E：请求状态与认证基础

- 每个请求独立获取 Environment Binding。
- 不把当前用户或请求级可变状态放进全局 Router 状态。
- 验证 Cookie 属性：Secure、HttpOnly、SameSite。
- 使用 Topcoat Session API：`session::start/token_hash/stop/refresh/rotate`；由 Topcoat 生成 32 字节随机 Token 并通过默认安全 Cookie 传输。
- D1 只存 SHA-256 TokenHash、user_id 和 expires_at；绝不持久化原始 Token。
- 每次请求按 TokenHash 查询 D1，并校验 expires_at；用户 ID 必须从服务端会话记录取得，不能信任客户端提交。
- 验证会话创建、读取、过期、撤销、轮换。
- 用两个测试用户验证数据隔离。
- 独立评估密码哈希算法安全性和 Worker CPU 成本，不自行设计密码算法。

**验收：** 无请求状态串扰；会话失效有效；测试用户无法越权访问。

### P0-F：部署与资源

仅在用户明确授权 Cloudflare Worker 部署后执行。Phase 0 D1 已由用户创建，UUID 已写入远程环境配置；部署脚本不会自动创建 D1。

- 先执行 `wrangler d1 info` 验证既有数据库，再应用远程 migrations；任一步失败都必须停止，不得部署 Worker。
- 初次 Worker 部署必须使用 `workers_dev=false`、`preview_urls=false`，不生成公开 URL。
- Worker 创建后，在 Cloudflare Dashboard 为该 Worker 启用 Worker-level Access，仅允许指定测试邮箱。
- Access 生效后才允许将 `workers_dev` 改为 `true`；`preview_urls` 保持 `false`。
- 部署脚本要求 `TEAMWORK_REMOTE_DEPLOY_APPROVED=YES`；启用公开 URL 时还必须要求 `TEAMWORK_ACCESS_PROTECTION_CONFIRMED=YES`。
- 通过受 Access 保护的 workers.dev 地址从浏览器访问。
- 记录 CPU、内存、日志、错误和并发行为。
- 按 Workers Free 计划的 10 ms/request CPU 上限验证；目标是典型 SSR、登录、列表和写入请求的 CPU 使用不超过 8 ms，超过 10 ms 即不通过。8 ms 是为波动预留余量的工程目标，不是 Cloudflare 官方阈值。
- 按 D1 Free 计划核对 500 MB 单库、5 GB 账户总存储、每日 500 万行读取、每日 10 万行写入和每次 Worker 调用 50 次查询限制。
- 验证乐观锁冲突可见，不发生静默覆盖。

**验收：** D1 ID 与远程数据库匹配；未启用 Access 前 Worker 无公开 URL；启用 Access 后未授权请求在 Worker 执行前被拒绝；核心链路成功；典型请求 CPU 使用不超过 8 ms 且不触及 10 ms 上限；D1 读写额度与容量有明确估算；并发下无状态泄漏。

### P0-G：备份恢复

- 使用 `wrangler d1 export <数据库名> --remote --output=./backup.sql` 导出远程 SQL 备份。
- 在隔离的测试数据库中使用 `wrangler d1 execute <数据库名> --remote --file=./backup.sql` 导入恢复。
- 比较恢复前后的表结构、记录数和关键字段；备份文件不提交到公开 Git 仓库。
- 单独核实 D1 Time Travel 免费计划 7 天保留窗口及恢复流程；Time Travel 恢复会覆盖目标数据库，必须先另做手工备份。
- 不依赖 `D1Database::dump()` 作为新数据库备份方案：当前官方文档注明该 API 仅支持 Alpha 期间创建的数据库。
- 对比记录数和关键字段。
- 记录恢复步骤和耗时。

**验收：** 数据可恢复且一致；备份不进入公开 Git 仓库。

## 5. 测试矩阵

| ID | 测试 | 通过标准 | 状态 |
|---|---|---|---|
| POC-01 | 工具链 | 版本可复现 | PASS（GitHub Actions） |
| POC-02 | Wasm 编译 | Release 构建成功 | PASS（TeamWork POC #43） |
| POC-03 | Worker 启动 | 本地运行成功 | PASS（TeamWork POC #43） |
| POC-04 | SSR | 页面正确返回 | PASS（TeamWork POC #43） |
| POC-05 | Topcoat 交互 | POST 表单服务端交互成功 | PASS（Playwright Chromium 真实浏览器表单交互） |
| POC-06 | D1 CRUD | 增删改查成功 | PASS（TeamWork POC #43） |
| POC-07 | D1 Batch | 多语句写入及失败回滚符合预期 | PASS（TeamWork POC #43） |
| POC-08 | Cookie/Session | 创建、读取、Token 轮换、撤销和过期正确 | PASS（TeamWork POC #43） |
| POC-09 | 用户数据隔离 | 两个测试用户无法读取彼此数据 | PASS（TeamWork POC #43） |
| POC-10 | 远程部署 | 测试 Worker 可访问 | 待授权/执行 |
| POC-11 | 并发隔离 | 两个用户的交错并发请求无当前用户状态串扰 | PASS（TeamWork POC #43，42 个并发请求） |
| POC-12 | CPU 预算 | Workers Free 下典型请求目标 ≤8 ms，任何核心请求不得超过 10 ms | 待授权/远程测量 |
| POC-13 | 导出恢复 | SQL 导出后恢复到独立本地 D1，逐表数据一致 | PASS（TeamWork POC #43，三张表） |
| POC-14 | 真实浏览器 | Chromium 中验证 SSR、表单交互、HttpOnly/Secure Cookie、双用户隔离和 Session 生命周期 | PASS（TeamWork POC #43） |
| POC-15 | 并发 Token 轮换 | 同一旧 Token 并发轮换最多一个成功；失败请求不留下有效新会话 | PASS（TeamWork POC #43，20 路并发） |
| POC-16 | SQL 参数安全 | 含引号、分号和 SQL 注释的用户输入原样保存，不改变 SQL 语义 | PASS（TeamWork POC #43） |
| POC-17 | XSS / CSRF | 用户内容按文本转义；跨 Origin POST 被拒绝 | PASS（TeamWork POC #43，Playwright） |
| POC-18 | npm 依赖审计 | npm audit 无 High 及以上漏洞 | PASS（TeamWork POC #43，0 vulnerabilities） |
| POC-19 | Rust 依赖审计 | RustSec Advisory Database 无未处理漏洞 | PASS（POC #43：0 漏洞；1 条 chrono 未维护 warning，见 DEC-0016）

## 6. 停止门槛

以下问题未解决前，不进入正式业务开发：

1. Adapter 在锁定版本下无法稳定编译。
2. Topcoat 页面或 Procedure 核心交互无法运行。
3. D1 Binding 无法可靠访问。
4. 认证/会话无法安全实现。
5. 核心请求持续触及 CPU 限额。
6. 并发写入存在不可接受的数据一致性风险。
7. 关键依赖停止维护且无可控替代方案。

优先调整平台适配层，不让 Domain/Application 直接依赖 Cloudflare API。

## 7. 交付物

- `PHASE-0-PLAN.md`：本方案。
- `poc/`：最小验证项目。
- `VERSIONS.md`：版本和来源。
- `TEST-RESULTS.md`：命令、结果和证据。
- `DECISIONS.md`：技术决策、未解决问题和架构调整。
- `README.md`：本地运行、测试和部署步骤。

## 8. 执行记录模板

```text
测试 ID：
日期：
环境：
命令：
预期结果：
实际结果：
日志/证据：
结论：PASS / FAIL / BLOCKED
后续动作：
```

## 9. 完成定义

测试矩阵所有阻断项通过、风险有明确处置、部署与恢复步骤可复现，Phase 0 才能标记完成。通过 Phase 0 只代表技术组合可进入业务开发，不代表具备生产级 SLA。