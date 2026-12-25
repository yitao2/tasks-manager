# TeamWork Auth Benchmark POC

独立验证 Cloudflare Workers Free 环境中的密码派生算法可行性。此目录与 `poc/topcoat-worker` 隔离，避免触发现有 Worker 的路径构建规则。

## 安全边界

- 仅使用源码内的合成密码和固定测试 salt。
- 不接受真实用户密码，不连接 D1，不绑定任何业务数据。
- 不配置 workers.dev、Preview URLs 或自定义域名。
- 默认工作模式仅为本地构建与 GitHub Actions CI。只有在仓库所有者对准确 commit 的合成 KDF Remote Dev 运行作出单次明确授权后，才允许执行专用手动 workflow；这不是生产部署授权。
- 固定 salt 仅为重复性 benchmark 测试输入，绝不可用于生产密码存储。
- `web_time::Instant` 测量的是墙钟时间，不是 Cloudflare CPU time；CPU 验收必须使用平台侧可验证指标。

## 候选算法与参数

| 算法 | 参数基线 | 说明 |
|---|---|---|
| Argon2id | m=19 MiB, t=2, p=1 | OWASP 推荐基线之一 |
| scrypt | N=2^17, r=8, p=1 | OWASP 推荐基线之一，内存可能接近 Workers isolate 限额 |
| PBKDF2-HMAC-SHA256 | 600,000 iterations | 通过 Workers 原生 Web Crypto `deriveBits` 验证；最终适用性需结合安全合规要求确认 |

参数不得为了适应免费 CPU/内存限制而擅自降低。

## 本地验证

需要 Rust 1.98.1、wasm32-unknown-unknown、Node.js 24.15.0、npm 12.1.0。

```bash
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --target wasm32-unknown-unknown --all-targets -- -D warnings
npm ci
npm run test:pbkdf2
npm run build
```

本地测试验证候选算法的正确执行、输出长度、确定性、不同密码/salt 区分性，并使用独立参考实现固定 Argon2id/scrypt/PBKDF2 输出向量。Worker 路由分别为 `/bench/argon2id`、`/bench/scrypt`、`/bench/pbkdf2-webcrypto`，每个请求只执行一种算法，避免多种 KDF 的资源成本相互污染。PBKDF2 使用 Workers 原生 Web Crypto。所有路由只执行合成向量并报告墙钟时间，不代表平台 CPU 指标。

## 依赖安全审计

GitHub Actions 除格式、Rust 单测、Wasm Clippy 和 Wasm 构建外，还执行：

- `cargo audit --file Cargo.lock`：检查 Rust 依赖公告。
- `npm audit --audit-level=high`：阻止高危/严重级别 npm 漏洞进入 CI。
- npm overrides 固定 Wrangler 工具链中的 `sharp`、`undici`、`ws` 安全补丁版本；修改 overrides 后必须同步更新 `package-lock.json`，并以 `npm ci` 验证锁文件一致性。

## 后续验收

真实 Cloudflare CPU、内存、冷/热 isolate、并发和 Error 1102 验证，使用 docs/AUTH-KDF-WORKERS-RUNBOOK.md 中的 Wrangler remote development 流程；不创建持久化部署，不开放 workers.dev / Preview URL，不绑定 D1。远程代码执行仍须先取得用户对指定 commit 的单次明确授权。

## Remote Dev 安全边界（2026-12-25）

当前 `wrangler.toml` 只允许 `name`、`main`、`compatibility_date`、`workers_dev=false`、`preview_urls=false` 五个根配置项；不允许 TOML table 或任何 binding。专用 workflow 会校验这一点，出现未知 key/section 立即 fail closed。

Cloudflare `wrangler dev --remote` 会把代码上传到临时远程环境并在 Cloudflare 基础设施执行；Remote Dev 下所有已声明 binding 都会连接远端。因此当前零 binding 配置是必要隔离条件，不代表执行不经过远端。只通过本地 `127.0.0.1` 代理发请求，不分享任何临时远程 URL。

`preview_urls=false` 关闭 Version URLs；Version URL 会使用上传 Worker 版本的现有资源配置，不是隔离 Preview。该 POC 不使用 `wrangler deploy`、`wrangler versions upload`、workers.dev route 或自定义域名。

Workers Free 当前 HTTP CPU limit 10 ms、isolate memory 128 MB。Cloudflare 指出较重的 authentication/SSR 工作通常可能达到 10–20 ms；候选算法是否适用必须以本次平台 CPU/内存/并发实测为准，不能以本地运行时间替代。详见 `docs/AUTH-KDF-WORKERS-RUNBOOK.md`。
