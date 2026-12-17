# Phase 0 执行记录

> 日期：2026-12-17  
> 当前阶段：本地 Rust/Wasm、D1、64 位 ID、Session、并发隔离、并发 Token 轮换、SQL/XSS/CSRF、npm/RustSec 审计、真实 Chromium 和备份恢复均已通过；远程 Worker/CPU 与正式认证待执行  
> 总体状态：IN_PROGRESS（TeamWork POC #43 全部本地 CI 步骤通过；Run #43 验证显式 D1 ID 和远程部署 fail-closed 检查；远程 Worker/CPU、正式认证和 Adapter 长期选型仍未验收）

## P0-A：环境与仓库检查

| 项目 | 检测结果 | 状态 |
|---|---|---|
| 云端 Node.js | v22.16.0 | PASS |
| 云端 npm | 10.9.2 | PASS |
| 云端 Rust 工具链 | 缺失 | 不适用；改用 GitHub Actions |
| 云端外网 DNS | crates.io/npm/GitHub 域名解析失败 | BLOCKED |
| GitHub Connector | 可读写 TeamWork 仓库 | PASS |
| GitHub Actions Runner | 能成功启动并执行工作流 | PASS |

云端容器无法直接完成联网构建，因此使用 GitHub Actions Runner。该执行方式不需要用户本机环境，也不访问 Cloudflare 账户。

## P0-B：上游 Topcoat / Adapter 构建基线

### 锁定版本

- 上游仓库：`kdcokenny/topcoat-cloudflare`
- 固定 commit：`6aa6b0f6c5a9ab989af8818d7cc2d4586388abc3`
- Topcoat：`0.9.0`
- `topcoat-cloudflare`：`0.2.0`
- `worker`：`0.8.7`
- Rust：`1.98.1`
- Target：`wasm32-unknown-unknown`
- Wrangler：`4.142.0`
- Node.js：`24.15.0`
- npm：`12.1.0`

### GitHub Actions 执行记录

| Run | 结果 | 结论 |
|---|---|---|
| #4 | 失败 | 全局 npm 升级步骤缺少模块；尚未进入 Rust 构建 |
| #5 | 失败 | D1 构建调用错误地使用了不存在的 npm workspace |
| #6 | PASS | 上游 Starter 和实验性 D1 示例均完成 Wasm 构建；未执行本地 D1 迁移/CRUD |
| #7 | PASS | 上游 Starter 与实验性 D1 示例构建成功；本地迁移、Worker SSR、POST 创建和 GET 读取均通过 |
| #8 | 失败 | 上游基线与 D1 本地验证通过；TeamWork POC 构建因 Wrangler 缺少 `**/*.txt` Text 规则失败 |
| #9–#10 | 执行中 | 旧代码快照的并行运行；早期本地 smoke test 未设置 curl 超时，不作为最新验收依据 |
| #11–#12 | 已取消 | 旧运行被后续工作流替代 |
| #13–#14 | 已取消 | 修复配置期间的旧运行被后续提交替代 |
| #15 | 已取消 | 新增 Rust 锁文件生成步骤后被更新的工作流替代 |
| #16–#27 | 已取消 | 代码迭代期间的旧合并工作流；未完成 TeamWork POC 验收 |
| #28 | 失败 | 上游 Starter/D1 构建、D1 migration、Worker SSR/POST/GET 全部通过；TeamWork POC 编译暴露 D1 非 Send Future 和 Runtime trait 导入问题 |
| TeamWork POC #1 | 已取消 | 增加 POC 目录内 Session 验证文档时触发新运行，旧运行被并发策略取消 |
| TeamWork POC #2 | 失败 | 编译报错：D1 的 JsFuture 非 Send；同时 Runtime 扩展 trait 导入路径错误 |
| TeamWork POC #3–#5 | 已取消 | 修复过程中连续提交被并发策略替代；#5 尚未进入 Rust 编译 |
| TeamWork POC #6 | 失败 | D1 SendWrapper 修复已进入代码；CI 首次格式检查因 rustfmt 未安装失败，安装组件后仍发现 Rust 代码格式差异 |
| TeamWork POC #7 | 已取消 | Rust 格式检查发现 app.rs/db.rs 格式差异，后续提交替代 |
| TeamWork POC #8 | 执行中/待取消 | 已修正主要格式差异；检查发现 db.rs 仍有一处返回表达式需调整 |
| TeamWork POC #9 | 失败 | Rust 格式检查通过；D1 非 Send Future 修复有效，编译已进入项目代码；发现 Topcoat 页面宏参数与布尔属性语法约束 |
| TeamWork POC #10–#11 | 已取消 | 页面上下文参数和表单属性语法修复期间被最新提交替代 |
| TeamWork POC #12 | 部分通过 | Rust 格式检查、Wasm Release 构建、D1 Migration、SSR、POST、CRUD、乐观锁、Batch、失败回滚和删除全部通过；仅锁文件自动推送因远端分支前进而被拒绝 |
| TeamWork POC #13 | PASS | Rust 格式检查、Wasm Release 构建、D1 Migration、SSR、CRUD、Batch、回滚、乐观锁和删除全部通过；Cargo.lock 与 package-lock.json 已由 CI 归档并提交 |
| TeamWork POC #14 | 失败 | Session 代码已加入；CI 首次格式检查发现 app.rs/db.rs 格式差异 |
| TeamWork POC #15 | 已取消 | 格式修复后开始构建；Cookie 提取脚本改用 cut 后重新触发 |
| TeamWork POC #16 | 失败 | Session API、D1 持久化和路由宏均进入编译；发现局部变量 `items` 与 Topcoat `/items` 路由宏生成标识符冲突 |
| TeamWork POC #17–#18 | 已取消 | 列表变量重命名和 CI 锁文件生成逻辑调整期间，被后续提交替代 |
| TeamWork POC #19 | PASS | Rust 格式检查、Wasm Release 构建、Clippy、D1 Migration，以及 Session Cookie、TokenHash、双用户隔离、Token 轮换、退出撤销和过期拒绝全部通过 |
| TeamWork POC #20 | 已取消 | 增加并发隔离测试后，后续提交继续加入 D1 备份恢复验证 |
| TeamWork POC #21 | PASS | Rust 格式检查、Wasm Release 构建、Clippy、D1 Migration、CRUD/Batch/回滚/乐观锁、Session 生命周期、42 个交错并发用户隔离请求、D1 SQL 导出恢复和逐表数据比较全部通过 |
| TeamWork POC #24 | 已取消 | Session Token 并发轮换改为单条条件 UPDATE，并加入 20 个并发请求竞争测试；后续加入真实浏览器测试后被替代 |
| TeamWork POC #23 | 已取消 | Playwright 浏览器安装与测试步骤修订期间，被后续 CI 提交替代 |
| TeamWork POC #24 | PASS | Playwright Chromium 真实表单交互、浏览器 Cookie 安全属性、双用户 Session/数据隔离、20 路同一旧 Token 并发轮换竞争（恰好一个成功）、Rust 格式/Clippy/Wasm 构建、D1 CRUD/Batch/回滚/乐观锁、SQL 导出恢复和逐表数据一致性全部通过 |
| TeamWork POC #25 | 已取消 | 增加 SQL 特殊字符、XSS/CSRF 和 npm audit 检查期间，被后续依赖修复提交替代 |
| TeamWork POC #26 | 失败 | npm audit 检出 6 项 High（sharp、undici、ws 传递依赖）；通过固定修复版本的 npm overrides 处理，未关闭审计 |
| TeamWork POC #27 | PASS | npm audit 报告 0 vulnerabilities；Wasm Release、Clippy、D1 Migration、SQL 特殊字符参数绑定、XSS 输出转义、跨 Origin POST 拒绝、20 路并发 Token 轮换、Playwright 浏览器、D1 数据/表结构/索引恢复比对全部通过 |
| TeamWork POC #29 | PASS | Node.js 24.15.0；Rust/Wasm、Clippy、npm audit（0 vulnerabilities）、cargo audit（0 漏洞，1 条 chrono 未维护 warning）、D1、Session、SQL/XSS/CSRF、Chromium、D1 导出恢复全部通过 |
| TeamWork POC #30 | PASS | `npm ci` 安装、npm audit、Rust/Wasm、Clippy、RustSec、D1、Session、Playwright、SQL/XSS/CSRF 和 D1 导出恢复全部通过 |
| TeamWork POC #31 | 失败 | npm 12.1.0 校验、npm ci、npm audit、Action SHA 固定与最小权限配置通过；Wasm 编译发现 list_user_items 参数仍为 i32，已修正；高 ID shell 续行同时修复 |
| TeamWork POC #32 | 已取消 | 后续远程部署准备提交触发并发策略，未完成完整回归 |
| TeamWork POC #33–#34 | 已取消 | 远程环境配置与部署脚本连续提交期间被最新运行替代 |
| TeamWork POC #35 | PASS | npm 12.1.0、npm ci/audit、Action SHA 固定、CI 最小写权限、Rust/Wasm、Clippy、RustSec、D1 CRUD/Batch/乐观锁/回滚、64 位 ID=3000000000、user_id=2147483648、Session/并发隔离、Playwright、SQL/XSS/CSRF、D1 导出恢复全部通过；锁文件归档 job 通过 |
| TeamWork POC #40 | PASS | 远程环境配置修正后的完整本地回归通过：Rust/Wasm、Clippy、npm/Rust 审计、D1 CRUD/Batch/乐观锁/回滚、64 位 ID/user_id、Session/并发隔离、Chromium、D1 导出恢复、锁文件归档 job 全部成功 |
| TeamWork POC #41 | 已取消 | 部署脚本 fail-closed 检查通过后，被远程 D1 配置提交替代；完整结果以 #43 为准 |
| TeamWork POC #42 | 已取消 | 显式 D1 UUID 与禁止自动创建修正提交后，被最新运行替代 |
| TeamWork POC #43 | PASS | 显式 D1 UUID 配置、部署许可缺失时退出码 64、Rust/Wasm、Clippy、npm/Rust 审计、D1 CRUD/Batch/乐观锁/回滚、64 位 ID/user_id、Session/并发隔离、Chromium、D1 导出恢复和锁文件归档全部通过；未访问 Cloudflare API |
| TeamWork POC #28 | PASS | cargo-audit 0.23.0 扫描 210 个 Rust crate，无漏洞；存在 1 条允许的未维护警告 RUSTSEC-2026-0543（chrono 0.4.46，由 worker 0.8.7 引入，见 DEC-0016）。Wasm、Clippy、D1 Migration、完整 smoke 和 D1 恢复全部通过 |


- Run #6：<https://github.com/yitao2/tasks-manager/actions/runs/49964513300>（PASS：上游两个示例构建成功）
- Run #7：<https://github.com/yitao2/tasks-manager/actions/runs/49964842454>

Run #6 已成功完成 Runner、仓库 checkout、Node、Rust/Wasm target、Linux 构建依赖、根 workspace npm 依赖安装，以及上游 Starter 和实验性 D1 示例构建。日志显示 D1 构建产物已生成并输出 `Ready: .topcoat-cloudflare/dist`。

Run #7 已进一步通过本地 D1 行为验证：实验性 D1 示例的 Wrangler 本地迁移成功；本地 Worker `/families` SSR 请求成功；HTTP POST 创建记录返回预期的 `303`；随后 GET 页面能读取到刚创建的 `Phase0 CI Family`。该结果证明上游示例的本地 D1 基础链路可运行，但不代表 TeamWork 自身 D1 代码、远程 D1 或认证已验证。

### Run #7 已通过的验证步骤

1. 在 `examples/d1` 目录单独执行 `npm ci`，避免把根 workspace 安装误当成 D1 示例自身依赖已安装。
2. 编译 D1 示例。
3. 通过 Wrangler 在本地应用 D1 migration。
4. 启动本地 Worker。
5. 请求 `/families` 验证 SSR 页面。
6. 通过 HTTP POST 创建一条测试记录，再 GET 页面确认记录可读。

该验证只使用 GitHub Actions Runner 的本地 workerd / D1，不创建 Cloudflare 远程资源。Run #7 的上述步骤全部成功。

### 上游 D1 示例源码审查

已检查固定 commit 中的 D1 示例、迁移 SQL、Wrangler 配置及集成文档，发现：

1. D1 示例名为 Families，包含创建、编辑、软删除、恢复和游标分页。
2. 数据访问通过请求上下文 `Cx` 获取 `DB` binding，并构造 D1 driver；不是进程级全局数据库连接。
3. 由于该 D1 driver 缺少示例所需的交互式事务能力，示例用带 version 条件的单条 SQL UPDATE 实现乐观并发控制。
4. 示例依赖 Toasty 仓库固定 Git revision，README 明确标注 experimental / unpublished driver。
5. 示例明确没有认证，不能作为 TeamWork 的认证实现或安全基线。
6. 示例 README 声明可用本地 Wrangler D1 运行，无需 Cloudflare 账户；数据保存在本地 `.wrangler/` 目录。
7. 上游兼容文档将 D1 标记为 locally tested；不能推定远程 D1 行为、迁移和并发已由本项目验证。

### 当前结论

上游 D1 示例可用于参考请求级 Binding、SQL 和乐观锁处理方式，但 TeamWork 不直接引入其实验性 Toasty driver。TeamWork 后续应优先验证 Cloudflare 官方 Worker D1 API / binding 的最小调用路径，减少对未发布依赖的耦合。

## P0-C 至 P0-G

TeamWork 自身的最小 Rust Worker POC 已包含首页 SSR、POST 服务端交互和原生 D1 Binding。CI 已拆分为独立的上游基线工作流（手动/每月执行）和 TeamWork POC 工作流（POC 代码变更触发），避免每次 POC 代码提交都重复构建上游示例。此前 Run #8 的 Text 规则问题已在 `wrangler.jsonc` 修复，CI 也加入 Rust 锁文件生成。随后增加了 D1 migration、参数化 CRUD、Batch、失败回滚、乐观锁和删除测试。为避免路由推导歧义，所有新页面和 POST 路由已改为显式 `#[page(...)]` 声明。TeamWork POC 专用工作流已拆分。POC #40 已通过 npm audit（0 vulnerabilities）、cargo-audit（0 漏洞，另有 1 条 chrono 未维护 warning）、Rust/Wasm Release、Clippy、D1 Migration、SSR/POST、CRUD、SQL 特殊字符参数绑定、Batch/失败回滚、乐观锁、Session Cookie/TokenHash、双用户隔离、20 路并发 Token 轮换、XSS/CSRF、Playwright Chromium 浏览器和 D1 导出恢复（表结构、索引及三张业务表数据一致）。该结果仅证明本地 Wrangler/workerd 行为，不代表远程 D1、远程 Worker CPU 或正式认证已通过。

### Run #35 额外观察

- npm audit 报告 0 vulnerabilities。通过 npm overrides 固定 sharp 0.35.5、undici 7.30.4、ws 8.23.0，保留 Adapter 对 Wrangler 4.142.0 的精确 peer 约束。
- cargo audit 扫描 210 个 crate，没有漏洞；唯一 warning 是 chrono 0.4.46 unmaintained（RUSTSEC-2026-0543），由 worker 0.8.7 引入，当前没有 fixed upgrade，详见 DEC-0016。
- SQL 特殊字符 D1 O'Reilly; DROP TABLE poc_items; -- 被原样存储；XSS payload 被当作文本渲染；跨 Origin POST 被拒绝。
- 同一旧 Token 的 20 路并发轮换恰好一个成功；旧 Token 失效，成功的新 Token 可用。
- Playwright 验证真实 Chromium 页面交互、HttpOnly/Secure/SameSite Cookie、双用户数据隔离、Token 轮换和退出。
- D1 导出恢复比较表结构、索引及 poc_items、poc_sessions、poc_user_items 三张表数据一致。
- D1 64 位主键使用十进制字符串参数绑定，ID=3000000000 的 Rust Worker 更新/删除成功；user_id=2147483648 的 Session 创建、读取、轮换和数据隔离成功。
- GitHub Actions 已固定第三方 Action SHA；build/test job 只有 contents:read，只有锁文件归档 job 具有 contents:write。

### Run #21 额外观察

- D1 本地 SQL 导出成功；导入独立 `DB_RESTORE` 数据库执行 20 条 SQL 命令成功。
- `poc_items`、`poc_sessions`、`poc_user_items` 三张表恢复后的数据与源库一致。
- Cargo yanked 警告来自 Adapter 安装上游 `worker-build 0.8.7` 时使用的工具包 Cargo.lock，不是 TeamWork POC 自身 Cargo.lock；TeamWork 锁文件使用 `serde 1.0.230`、`pin-project-lite 0.2.19`、`yoke-derive 0.8.4`。来源与风险已记入 DEC-0012。

特别说明：
- 上游示例构建成功不等于 TeamWork POC 成功。
- 本地 Wrangler / 本地 D1 验证不需要 Cloudflare 远程资源。
- Phase 0 D1 已由用户创建并配置 UUID；当前会话没有调用 Cloudflare API 验证其远程存在性。Worker 部署、Access 配置和远程 CPU 测试仍等待用户明确授权。
- 不使用真实员工数据、真实凭据或生产数据。

## 下一步执行顺序

1. 等待用户明确授权 Cloudflare Workers Builds 连接仓库并部署 Worker；Phase 0 D1 已创建并配置 UUID，部署脚本不会自动创建 D1。
2. 授权后先验证远程 D1 和 migrations，以 `workers_dev=false`、`preview_urls=false` 私有部署 Worker。
3. 在 Cloudflare Dashboard 启用 Worker-level Access，仅允许指定测试邮箱；确认后再开放受保护的 workers.dev。
4. 执行远程 CPU、并发和备份恢复验证；在此之前不把 Cloudflare Free 计划性能视为已验收。
5. 确认公司是否已有 OIDC 身份提供方，并完成 Topcoat Cloudflare Adapter 长期维护风险决策。
