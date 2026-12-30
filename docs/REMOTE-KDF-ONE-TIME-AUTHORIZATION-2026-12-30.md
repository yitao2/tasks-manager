# 2026-12-30 Cloudflare Remote KDF 一次性授权记录（已消耗）

> **状态：已消耗、已失效；不可用于新的 Remote Dev 测试。**

2026-12-30 的一次性 Cloudflare Remote KDF 授权用于当时的 PBKDF2 600,000 次托管兼容性检查（Remote KDF #130）。该次冷请求因 Workers Web Crypto 100,000 次迭代上限返回 NotSupportedError，541 请求矩阵未启动，Analytics 无 CPU/内存样本。该轮完成后，用户删除了 GitHub Actions Secret `CLOUDFLARE_REMOTE_TEST_API_TOKEN`。后续不得假设该 Secret 或原 Cloudflare Token 仍然存在，也不得复用原授权。

## 原授权范围（仅作历史记录）

- Workflow：`.github/workflows/teamwork-poc.yml`。
- Job：`remote-auth-benchmark`。
- 原候选：当时的 PBKDF2-HMAC-SHA256 600,000 次托管兼容性检查；Argon2id 后续已由用户正式放弃。
- 仅使用固定合成输入；不读取真实员工凭据、账号、任务或业务数据。
- 不绑定生产 D1/KV/R2，不上传 Worker 版本，不执行产品部署，不配置自定义域名或产品 Route。
- 旧授权结束后应撤销一次性 Token 并删除对应 GitHub Secret；当前不得依赖旧授权。

## 当前状态与重新授权条件

- 用户已将本轮 PBKDF2 测试参数改为 60,000 iterations / 16-byte random salt / 32-byte output。
- Auth Benchmark #248 与 Product Worker #868 本地门禁已通过；尚无 Cloudflare 托管 60k CPU、内存、并发或 Analytics 结果。
- **新一轮远程测试尚未获得授权，也尚未配置新 Token。** 必须针对最新 main SHA 单独创建新的最小权限 Cloudflare Token，并由用户明确批准本轮一次性 Remote Dev 测量后，才可触发。
- 新测试只允许 `remote-auth-benchmark` Job：`confirm_remote_test=true`、`confirm_deploy=false`。不得触发 `deploy-phase0`，不得绑定生产 D1、开放 workers.dev/Version URL/自定义域名或执行产品部署。
- 任何 HTTP 失败、请求数不足、Analytics 缺失/抽样、CPU/内存超限均 fail closed。完成后按精确 Run ID/Attempt 清理临时 Worker，撤销新 Token 并删除新 GitHub Secret。
- `WorkerKdfGate` 持续 fail closed；本地测试成功不构成生产密码存储安全批准。OWASP 当前 PBKDF2-HMAC-SHA256 600,000 次仍是安全基线，60,000 次只用于本轮兼容性/性能测试。

## 工作流入口

- 手动入口：GitHub Actions → **TeamWork - Rust Worker and D1 POC**。
- Branch：`main`。
- Inputs：`confirm_remote_test=true`、`confirm_deploy=false`。
- 不要选择仅执行本地 CI 的 **TeamWork - Auth Benchmark POC** 作为远程入口。
