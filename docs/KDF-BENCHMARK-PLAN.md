# Workers Free 密码 KDF Benchmark 计划

> 日期：2026-12-18
> 状态：候选算法 POC 与远程验证 Runbook 已存在；用户已于 2026-12-18 授权一次性合成 Remote Dev 验证，但截至 2026-12-24 尚未执行
> 目的：判断自建账号密码认证能否在 Cloudflare Workers Free 的资源限制内满足合理密码存储安全基线。

## 1. 约束与证据

- Workers Free：每次 HTTP 请求 CPU 10 ms、内存 128 MB；网络等待不计入 CPU 时间。
- Cloudflare Workers Web Crypto 支持 PBKDF2 的 deriveBits；官方文档指出 Web Crypto 比纯 JavaScript 密码运算快，适合 CPU 密集型密码操作。
- Workers 的 Node.js crypto 不支持 argon2 / argon2Sync；Argon2id 若验证，需采用兼容 Workers 的 Rust/Wasm 实现或其他可验证实现。
- OWASP Password Storage Cheat Sheet 基线：
  - Argon2id：m=19 MiB、t=2、p=1。
  - scrypt：N=2^17、r=8、p=1。
  - PBKDF2-HMAC-SHA256：600,000 iterations（OWASP 在 FIPS 需求下列为推荐配置）。
- scrypt 的 N=2^17/r=8 约需 128 MiB，等于 Workers Free 128 MB 内存上限，尚未包含 Worker runtime 和其他业务对象，不能假定可安全运行。

## 2. 现有 POC 与候选算法

仓库已有独立的 poc/auth-benchmark：Rust/Wasm Argon2id 与 scrypt、Workers 原生 Web Crypto PBKDF2、独立路由、合成测试向量和 GitHub Actions 本地构建/测试。远程执行步骤见 docs/AUTH-KDF-WORKERS-RUNBOOK.md。本计划不重复创建 benchmark harness。

## 3. 候选算法与测试矩阵

| 候选 | 参数 | 实现路径 | 目的 |
|---|---|---|---|
| PBKDF2-HMAC-SHA256 | 100k / 200k / 400k / 600k；16-byte salt；32-byte output | Workers Web Crypto crypto.subtle.deriveBits | 测试原生 Web Crypto 性能与 10 ms CPU 门槛 |
| Argon2id | m=19 MiB、t=2、p=1 | Rust argon2 编译为 Wasm | 测试 OWASP 首选方案能否在 Free 限制内运行 |
| scrypt | N=2^17、r=8、p=1 | 仅作资源边界验证 | 预计 128 MiB 基线无可用余量，不作为默认候选 |

不能把 PBKDF2 低于 600k 的测试参数直接当作生产选型；它们只用于测量性能曲线。

## 4. 测量方式

1. 使用现有 poc/auth-benchmark Wrangler remote development，不创建持久化 Worker，不绑定正式 D1，不访问真实用户数据。
2. 请求必须校验 BENCH_TOKEN；只允许预设算法和参数白名单，拒绝任意迭代次数/内存参数。
3. 每个参数先 warm-up 5 次，再运行 30 次；记录 p50/p95 wall time、成功/失败、Worker CPU limit 1102 和内存错误。
4. 以 Cloudflare 实际 Worker 执行结果为准；本地 Node/Wasm wall time 只作预筛选，不能替代 Workers Free CPU 验证。
5. 目标是 p95 不超过 7 ms，给 10 ms CPU 上限保留至少 30% 余量；任何 1102、内存错误或参数无法稳定复现均判失败。
6. 端点只用于短期验证，完成后删除临时 Worker 和密钥。

## 5. 生产安全约束

- 每个用户使用独立、随机且至少 16 bytes 的 salt。
- 密码哈希记录必须携带算法标识、参数版本、salt 和输出；为未来升级保留 rehash 路径。
- 不使用 SHA-256 单次/少量迭代直接存储密码。
- 密码比较必须常量时间；登录接口需限速/防暴力破解；不在日志中记录明文密码或完整哈希。
- 如使用 pepper，必须放在 Worker Secret，不得存入 D1 或公开仓库。
- 不允许为了适配 10 ms 将 Argon2id/scrypt/PBKDF2 参数降低到未通过安全评审的水平。

## 6. 决策门槛

- Argon2id 达到基线且 p95 CPU 低于 7 ms：优先选 Argon2id。
- Argon2id 不可行，但 PBKDF2-HMAC-SHA256 600k 稳定达到门槛：提交安全评审后再决定是否采用。
- 两者都不满足：停止自建密码登录，比较 OIDC/Auth Provider 与 Workers 付费资源；不以弱哈希作为免费方案的折中。
- 实际远程 benchmark Worker 部署前必须取得用户单独授权；GitHub/TinyFish 授权不等于 Cloudflare 部署授权。

## 7. 官方参考

- Cloudflare Workers Limits：https://developers.cloudflare.com/workers/platform/limits/
- Cloudflare Workers Web Crypto：https://developers.cloudflare.com/workers/runtime-apis/web-crypto/
- Cloudflare Node.js crypto compatibility：https://developers.cloudflare.com/workers/runtime-apis/nodejs/crypto/
- OWASP Password Storage Cheat Sheet：https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html


## 2026-12-24 授权状态校准

- 2026-12-18 已取得一次性 Cloudflare Wrangler Remote Dev 合成 KDF benchmark 授权，范围仅限 `poc/auth-benchmark`，不连接业务 D1/KV/R2，不处理真实用户数据，不部署生产 Worker，不打开 workers.dev/Preview/自定义域名。
- 由于原长期开发分支已经合入 `main`，后续手动运行时必须选择 `main`，不得选择已收敛的旧开发分支。
- 当前尚无 Cloudflare CPU、Wall Time、V8/Wasm memory、Error 1102 或并发测量数据；本地 Node/Wasm 结果不能替代远程测量。
- GitHub Actions 远程任务由 `.github/workflows/teamwork-poc.yml` 手动触发：`confirm_remote_test=true` 且 `confirm_deploy=false`。所需 secrets 为 `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 与 `CLOUDFLARE_ACCOUNT_ID`；若 secrets 未准备齐，工作流应 fail closed。
- 本次 GitHub 连接不提供 workflow_dispatch 写操作，因此实际启动需要在 GitHub Actions 页面由仓库所有者手动点击。该界面动作是已授权的同一一次性 benchmark，不扩大为部署授权。
