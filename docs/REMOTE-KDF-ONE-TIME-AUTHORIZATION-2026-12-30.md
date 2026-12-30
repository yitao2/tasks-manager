# 2026-12-30 Cloudflare Remote KDF 单次授权记录（本轮）

> **状态：已由用户确认；本次提交只授权一次 PBKDF2 60,000 次 Remote Dev 合成数据验收。执行结果以对应 GitHub Actions Run 为准。**

## 授权与绑定

- 用户于 2026-12-30 17:57（北京时间，UTC+8）回复“可以了，继续持续执行”，作为对本轮新 Token / 单次远程测试准备要求的确认。
- 本授权通过当前文件的唯一一次 main push 与提交标记 [remote-kdf-once] 触发；GitHub Actions 使用该 push event 的准确 commit SHA 执行。授权只覆盖该次 push 对应的 remote-auth-benchmark Job，不覆盖后续重跑、其他 SHA、其他算法或生产使用。
- Workflow：.github/workflows/teamwork-poc.yml；Job：remote-auth-benchmark。
- 参数：PBKDF2-HMAC-SHA256，60,000 iterations；每次独立随机 16-byte salt；32-byte derived key。
- 只使用固定合成输入和临时隔离的 Remote Dev Worker；不读取员工真实密码、真实用户数据或生产业务数据。

## 明确排除范围

- 不运行 deploy-phase0；不执行产品 Worker 部署、D1 生产迁移或生产 D1 写入。
- 不绑定生产 D1、KV、R2；不开放 workers.dev、Version Preview URL、自定义域名或产品 Route。
- 不创建真实账号，不修改认证生产配置；WorkerKdfGate 始终 fail closed。
- 仅本次主线 push 标记触发一次。失败后不得自动重跑远程 Job；需要重新测试时必须重新取得用户授权、创建新 Token 并更新授权记录。

## 请求矩阵与通过门槛

- 1 次 cold request；warm requests 为 concurrency 1 / 2 / 5 / 10，每档 30 waves，合计 540 次；总请求数至少 541。
- 所有请求必须成功，HTTP errors = 0；Analytics 必须精确匹配本次临时 Worker、时间窗，sampleInterval = 1。
- CPU P95 ≤ 7,000 μs；CPU max ≤ 10,000 μs；memory P999 ≤ 134,217,728 bytes。
- 任一请求失败、请求数不足、缺失/抽样 Analytics、CPU 或内存超限，均判定失败关闭；不得降低参数或放宽阈值来追求通过。
- 本轮远程测试只评估 Workers 托管环境兼容性、并发行为和资源指标，不构成生产密码存储安全批准。OWASP 的 PBKDF2-HMAC-SHA256 基线为 600,000 iterations；60,000 仅为本轮测试参数，生产仍需独立安全评审和风险接受。

## 凭据处置

- 仅使用新建的专用 Cloudflare Remote Test API Token，通过 GitHub Actions Secret CLOUDFLARE_REMOTE_TEST_API_TOKEN 注入；绝不输出或记录 Token 值。
- Workflow 前置步骤必须确认 Token、Account ID、isolated Wrangler 配置均符合约束；缺失或不合规即 fail closed，不发起 Remote Dev 请求。
- 终态后撤销本轮专用 Cloudflare Token，并删除 GitHub Secret CLOUDFLARE_REMOTE_TEST_API_TOKEN；不得保留供后续复用。

## 本轮执行记录

- 授权时间：2026-12-30 17:57（北京时间）。
- 触发提交 SHA、GitHub Actions Run ID / URL、请求报告、Analytics 指标、临时 Worker 清理与凭据撤销结果：待本轮工作流执行后回填。
- 旧授权与旧 Token 已失效；不得复用。
