# Phase 0：应用内认证密码派生算法技术验证

## 2026-12-30 最新参数决定（覆盖本轮 POC 测试参数）

用户已明确将本轮 PBKDF2-HMAC-SHA256 测试参数调整为 **60,000 次迭代**、独立随机 16-byte salt、32-byte 输出。该参数已用于 60k 候选代码和固定向量；Auth Benchmark #241 正在验证。

**生产安全边界：** OWASP 当前对 PBKDF2-HMAC-SHA256 推荐 600,000 次。60,000 次是该建议值的十分之一，只用于本轮 Cloudflare 兼容性/CPU/内存/并发测试，不构成生产密码存储批准。生产使用前必须另行进行风险评估、记录明确批准，或改用符合既定安全基线的执行环境/算法。WorkerKdfGate 继续 fail closed。

Cloudflare Remote KDF #130 证实托管 Web Crypto 拒绝 600,000 次（超过 100,000 cap），并未测试 60,000 次。不得把 #130 视为 60k 测试结果。新远程测量须在本地 CI 通过后，针对最新 main SHA 取得新的专用 Token 和单次授权。

---


> 文档类型：技术验证计划与验收规范（POC / ADR Input）
> 版本：0.1.0
> 日期：2026-12-17
> 状态：待执行
> 目标运行环境：Cloudflare Workers Free + D1，Rust 2024 / Topcoat Worker

## 1. 验证目标

在真实 Cloudflare Workers 运行环境中确认密码派生算法能否同时满足：
1. 遵循当前 OWASP Password Storage Cheat Sheet 的算法与最低安全参数建议。
2. 不超过 Workers Free 单个 HTTP 请求 10 ms CPU 限制，且在正常波动和并发下有足够余量。
3. 不突破每个 isolate 128 MB 内存限制。
4. 能在 Rust/Wasm + 当前 Worker 运行时稳定构建、部署和执行。
5. 支持每用户独立随机 salt、参数版本化、常量时间比较和后续参数升级。
6. 不因为免费额度而降低密码安全参数。

本验证不创建真实员工账号、不导入真实密码、不开放公网入口，也不实现完整登录功能。

## 2. 最新安全基线

依据 OWASP Password Storage Cheat Sheet（核查日期：2026-12-17）：

### 2.1 首选：Argon2id

OWASP 给出的最低建议配置之一：
- memory: 19 MiB（19456 KiB）
- iterations: 2
- parallelism: 1

OWASP 还列出其他等效内存/CPU 权衡配置。POC 首先测试 19 MiB / t=2 / p=1，不得自行调低到 OWASP 建议范围之外。

### 2.2 Argon2id 不可用时：scrypt

OWASP 给出的最低配置之一：
- N = 2^17
- r = 8
- p = 1

该配置内存成本约 128 MiB，接近 Workers 128 MB isolate 上限，因此可能无法与 Rust/Wasm、Worker 运行时及其他请求内存共存。必须测量峰值内存，不能仅因其是 OWASP 备选算法就假定 Workers 适用。

OWASP 还列出较低内存、较高 CPU 的等效配置组合；POC 只有在完整符合当前 OWASP 推荐组合时才能作为候选，不允许自行创造低于最低防护等级的参数。

### 2.3 PBKDF2-HMAC-SHA256：特殊候选，不作为默认弱化回退

OWASP 当前资料将 PBKDF2 作为需要 FIPS-140 合规时的推荐选择之一，参考工作因子为至少 600,000 次迭代、HMAC-SHA256。

Workers Web Crypto 原生支持 SubtleCrypto，适合验证原生密码学 API 的 CPU 行为。但 PBKDF2 不是因为“免费计划算不动 Argon2id”就可以自动降级使用的通用回退。本轮为了确认 Workers 兼容性按用户明确决定测试 60,000 次，但这低于 OWASP 600,000 次建议，仅作测试用；生产方案必须满足 OWASP/合规安全基线，或有单独书面风险接受批准。

禁止使用 SHA-256/SHA-512 直接哈希密码。

参考：
- OWASP Password Storage Cheat Sheet：https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html
- Cloudflare Workers Limits：https://developers.cloudflare.com/workers/platform/limits/
- Cloudflare Workers Web Crypto：https://developers.cloudflare.com/workers/runtime-apis/web-crypto/

## 3. Workers 平台约束

当前 Cloudflare 官方限制：
- Workers Free：每个 HTTP 请求 CPU 时间 10 ms。
- 每个 isolate 内存：128 MB。
- 等待网络请求的时间不计入 CPU 时间；密码派生是 CPU 密集型工作，必须重点测量。
- 超过 CPU 限制可能以 Error 1102 终止请求。
- Web Crypto 原生实现通常比纯 JavaScript CPU 密集运算更快，但不能据此推断其不会计入 CPU 限制。

注意：POC 的 `performance.now()` 墙钟耗时不是 Cloudflare CPU time 的权威数据。必须结合 Cloudflare Dashboard/Workers Analytics 或可用的官方运行指标，确认请求 CPU 时间。若当前账号没有可用的 CPU 观测数据，应将其记录为验证阻塞，不得用本地耗时替代。

## 4. 候选实现

| 候选 | 实现方向 | 目标参数 | 评价 |
|---|---|---|---|
| Argon2id | RustCrypto Argon2 crate 编译为 Wasm | m=19456 KiB, t=2, p=1 | 首选安全候选 |
| scrypt | Rust scrypt crate 编译为 Wasm | 首先验证 OWASP 推荐配置 | Argon2id 不可用时的候选；内存风险高 |
| PBKDF2-HMAC-SHA256 | Workers Web Crypto SubtleCrypto | 60,000 iterations（本轮测试值；非生产批准） | 验证 Cloudflare 兼容性/资源；生产仍需 600,000 基线或正式风险接受 |

实现时必须检查：
- 随机 salt 来自 Workers CSPRNG / Web Crypto，不使用时间戳、普通随机数或固定 salt。
- Rust/Wasm 随机数依赖能否在 Workers 环境正确接入安全随机源。
- 密码哈希格式包含算法名、版本、参数、salt 和派生结果。
- 算法验证使用恒定时间比较；不可用普通字符串提前退出比较。
- 处理密码长度和输入字节长度上限，避免超长输入导致 DoS。
- 处理哈希参数解析时的上限，拒绝数据库中恶意/损坏的超大参数。
- 不在日志、错误消息或测试产物中输出密码、salt、派生结果。

## 5. 测试矩阵

### 5.1 正确性

- 相同密码、不同 salt，结果必须不同。
- 相同密码、相同 salt、相同参数，结果一致。
- 正确密码验证成功。
- 错误密码验证失败。
- 修改任意参数或派生结果后验证失败。
- 格式损坏、未知算法、超出参数上限时安全失败。
- 随机 salt 重复率检查（使用足够数量的样本进行基本 sanity check，不将统计测试当作随机源证明）。

### 5.2 资源

每个算法记录：
- Worker 实际 CPU time（平台指标）。
- `performance.now()` 墙钟耗时，仅作辅助。
- isolate 内存峰值或平台可观察的内存指标。
- Wasm 线性内存增长。
- 首次调用和后续调用差异。
- 单请求、串行多次、并发请求表现。
- 触发 CPU / 内存限制时的错误类型和失败比例。

至少测试：
- 冷启动后首次密码派生。
- 热 isolate 连续执行。
- 1、2、5、10 路并发登录模拟。
- 正确密码和错误密码路径。
- 超长密码拒绝路径。
- 随机 salt 生成和哈希格式编码开销。

### 5.3 验收门槛

必须全部满足：
1. 算法参数符合 OWASP 当前建议或有明确合规/风险决策记录。
2. 不发生 CPU 超限；P95 CPU 使用量应显著低于 10 ms，预留 Worker 路由、输入校验、D1 查询和响应编码的预算。
3. 不接近或突破 128 MB isolate 内存上限。
4. 并发请求下无不稳定的 1102、内存终止或显著错误率。
5. 随机数、盐、编码、验证、恒定时间比较均有测试。
6. 算法参数可版本化，未来可在成功登录后升级哈希。
7. 登录限流先于昂贵 KDF 执行；不存在无限制并发密码验证入口。

如果候选算法无法在 Free 环境达到以上门槛：
- 不降低 OWASP 参数。
- 不把快速哈希或多轮普通 SHA-256 当作替代。
- 评估改变运行环境、采用合适的外部身份提供商/OIDC，或改变产品部署边界。
- 任何可能产生付费的 Cloudflare 计划变更都必须先由用户明确批准。

## 6. 与认证架构的关系

密码派生算法是认证实现的前置门禁。A1 未通过前：
- 不实现真实密码登录。
- 不创建真实员工账号。
- 不开放 workers.dev / Preview URLs。
- 现有 POC 模拟 user_id Session 路由必须保持隔离，不得被当作认证能力。
- 不把本地 Wrangler benchmark 的耗时当作 Cloudflare Free CPU 验收结果。

## 7. 预期产物

- Argon2id / scrypt / PBKDF2 Workers 兼容性对比。
- 可重复执行的 benchmark harness。
- Cloudflare 实际运行 CPU / 内存证据。
- 算法选择 ADR：选择理由、参数、限制、迁移策略。
- 未通过项、失败原因及替代路线。

## 8. 执行顺序

1. 检查当前 POC crate、Worker SDK、Wasm target 和 Web Crypto 接入方式。
2. 建立隔离的 benchmark 路由/测试 harness，不接触用户表和 Session 认证流程。
3. 先在本地 Wrangler 验证算法正确性与运行时兼容。
4. 通过 CI 自动测试和依赖审计。
5. 在 workers.dev 和 Preview URLs 仍关闭的前提下，评估如何取得真实 Worker CPU 指标。
6. 只有在远程测试路径和所需授权明确后，才部署私有 benchmark 版本；不开放公网入口。
7. 根据证据形成算法决策 ADR，再冻结认证 Spec。



## 2026-12-24 Worker PBKDF2 候选代码状态

- 正式 Worker crate 新增隔离模块 `auth_kdf_pbkdf2_candidate.rs`，以 Web Crypto `SubtleCrypto` 实现 PBKDF2-HMAC-SHA256，固定 60,000 次测试迭代、16-byte 随机 salt、32-byte derived key，并以版本化小写十六进制编码存储。
- 哈希解析拒绝客户端/数据库指定的其他算法和工作因子；比较使用 `subtle::ConstantTimeEq`；未知账号执行固定 dummy salt 的相同派生；初始密码由 Workers CSPRNG 产生 24 随机字节后编码。
- 该适配器只作为候选代码保留，未注入正式 LoginService / PasswordChangeService / AccountCreationService / PasswordResetService。所有正式认证 API 仍注入 fail-closed `WorkerKdfGate`。
- 当前不把 PBKDF2 视为已选定生产算法。它在现有 Spec 中仍属于需要 FIPS/风险评估依据的候选；Workers Free 真实 CPU/内存/并发测试和正式决策未完成，禁止启用或降低参数。
- 对应哈希格式、Web Crypto、dummy KDF、CSPRNG、Wasm Runtime 和 Workers Free 资源测试见 `docs/AUTHENTICATION-ACCEPTANCE-TEST-BACKLOG.md`。
