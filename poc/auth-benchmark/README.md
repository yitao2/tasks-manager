# TeamWork PBKDF2 Benchmark POC

本目录只验证 Workers 原生 Web Crypto 的 PBKDF2-HMAC-SHA256，不再构建或测试 Argon2id / scrypt。输入仅使用源码内固定合成向量，严禁接入真实用户凭据。

## 固定参数

| 项目 | 参数 |
|---|---|
| 算法 | PBKDF2-HMAC-SHA256 |
| 迭代次数 | 600,000 |
| Salt | 基准路由使用固定合成向量；生产候选使用 CSPRNG 生成独立 16-byte salt |
| 派生长度 | 32 bytes |
| Runtime | Cloudflare Workers 原生 Web Crypto `crypto.subtle.deriveBits` |

生产候选实现仍位于 `crates/task-worker/src/auth_kdf_pbkdf2_candidate.rs`，本 POC 不是生产接口，也不处理真实用户密码。参数不得为了适应免费 CPU 限制而擅自降低。

## 本地验证

```bash
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --target wasm32-unknown-unknown --all-targets -- -D warnings
npm ci
npm run test:pbkdf2
npm run test:worker-name
npm run test:analytics
npm run test:remote-benchmark
npm run build
```

本地检查覆盖 PBKDF2 固定参考向量、Worker 名称隔离、Analytics 严格校验、Remote Dev 失败路径/进程清理 harness，以及本地 Wrangler Worker Web Crypto smoke。Worker 只提供 `/bench/pbkdf2-webcrypto` 路由，其余路径返回 404。

## 远程测量

远程只测一个 PBKDF2 Worker，每轮固定执行 1 次冷请求，再执行并发度 1、2、5、10，各 30 波，共 541 次请求。冷请求失败时立即保留 HTTP 响应体片段并停止算法采样；工作流随后仍尝试查询 Analytics。只有取得本次精确 Worker 的完整 Analytics 数据，才检查 CPU P95、最大 CPU、内存 P999、请求数和错误率。

远程测试必须针对准确 main SHA 取得单次授权并创建专用 Cloudflare API Token；不绑定 D1/KV/R2，不部署持久 Worker，不开放 workers.dev、Version URL、自定义域名或 route。当前 WorkerKdfGate 保持 fail closed，直到远程资源实测、安全评审和真实认证闭环均完成。
