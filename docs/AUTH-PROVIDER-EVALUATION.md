# TeamWork KDF / 外部认证执行环境评估

> **当前状态补充（2026-12-31）：** 后续用户决定优先采用项目自管、带独立随机盐的 MD5 摘要；实现与专项 Worker Runtime smoke 已通过，系统所有者已明确接受 MD5 对离线猜测防护较弱的风险。下方 PBKDF2 评估仅作历史记录，不能视为当前算法决策或当前上线准入依据。完整认证 UI 回归仍是上线阻塞。

> 日期：2026-12-30（北京时间，UTC+8）  
> 当前状态：用户已将 PBKDF2 测试参数改为 60,000 次；外部 Auth Provider 暂不选型、不创建项目、不创建密钥、不实施迁移。

## 当前决策

1. 本轮测试目标是 PBKDF2-HMAC-SHA256 / 60,000 iterations / random 16-byte salt / 32-byte output。代码提交 089d4984abc92fc45dfb550dbb9a63c58d400710 已触发 Auth Benchmark #241；本地 CI 正在验证。
2. Cloudflare Workers Web Crypto 已由 Remote KDF #130 证实会拒绝 600,000 次（上限 100,000）。60,000 次低于该上限，但尚无托管 CPU/内存/并发数据；不得从旧 #130 结果推断 60k 失败/通过。
3. Workers Free 每 HTTP request CPU 限额为 10 ms；新 60k 参数必须在目标 Cloudflare Workers 计划上实测并收集 Analytics。
4. OWASP 当前对 PBKDF2-HMAC-SHA256 推荐 600,000 次。60,000 次是本轮兼容性/性能测试参数，不构成生产密码存储批准。生产准入必须做独立安全评审并记录风险接受，或重新选择符合安全基线的方案。

## 外部服务的适用边界（仅备用，不是当前选型）

| 方案 | 默认密码算法/能力 | 与 PBKDF2 60k/600k 的关系 | 处理原则 |
|---|---|---|---|
| Firebase Authentication | 默认 Firebase modified Scrypt；用户导入 PBKDF2_SHA256 rounds 上限 120,000 | 不能直接接受本项目 600,000 参数；不等价于本地 PBKDF2 60k 实现 | 只有明确批准改用托管算法后再评估 |
| Supabase Auth | 默认 bcrypt | 不是 PBKDF2 执行器 | 只有明确批准改用托管算法后再评估 |
| AWS Lambda Node.js 24 | 可使用 Node node:crypto PBKDF2-HMAC-SHA256 | 可作为保留 PBKDF2 参数的外部 KDF 计算候选，但有 IAM/SigV4、凭据轮换与潜在超额账单风险 | 仅在 60k 无法满足 Workers CPU，且用户授权 AWS PoC 时再评估 |

## 当前执行边界

- 暂不创建 Firebase、Supabase 或 AWS 资源，不请求第三方 Token，不把旧 KDF Token 当作仍然有效。
- Auth Benchmark #241 本地通过后，远程 60k 测试需要新的专用 Cloudflare Token，并对准确 main SHA 取得单次 Remote Dev 授权；不包含部署、D1 绑定、公开 URL 或生产密码。
- 541 请求矩阵仍为 1 冷请求 + 并发 1/2/5/10 各 30 波；cold failure 停止后续 warm matrix，Analytics 缺失/采样/CPU 超限/内存超限均 fail closed。
- WorkerKdfGate 必须保持 fail closed，直到真实远程资源测量、生产安全审查、密码/Session/账号全链路与明确批准全部完成。

## 官方参考

- OWASP Password Storage Cheat Sheet（PBKDF2-HMAC-SHA256 600,000 次建议）：https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html
- Cloudflare Workers Limits：https://developers.cloudflare.com/workers/platform/limits/
- Cloudflare workerd PBKDF2 100,000 iteration cap Issue #1346：https://github.com/cloudflare/workerd/issues/1346
- Firebase Password Hash Import：https://firebase.google.com/docs/auth/admin/import-users
- Supabase Password Security：https://supabase.com/docs/guides/auth/password-security
- AWS Lambda Pricing：https://aws.amazon.com/lambda/pricing/


## 2026-12-31 Passkeys / WebAuthn 可行性候选（尚未选型）

Passkeys 使用凭据公钥验证登录断言，可避免在 Worker 中执行密码 KDF。Cloudflare Workers Web Crypto 文档列出 ECDSA `verify()` 支持；SimpleWebAuthn 项目列出 Cloudflare Workers 为兼容运行时。两项资料支持继续做隔离 POC，但不证明该库可以直接接入当前 Rust/Topcoat 构建链。

若继续评估，至少验证以下约束：

- 在当前 `no_nodejs_compat` Worker 构建中安装、打包并运行选定版本的验证库；完成真实 Worker Runtime 的注册与认证固定向量。
- 服务端生成高熵 challenge，绑定账号、流程类型和短期限，并在 D1 中一次性消费；测试重放、并发消费、过期和 D1 故障路径。
- 严格校验 HTTPS origin 与固定 RP ID；生产域名和 localhost/隔离测试 origin 分开配置。W3C WebAuthn 要求依赖方验证 origin，且挑战值由可信服务端生成并匹配。
- 明确账号创建、管理员恢复、设备丢失、撤销凭据和多设备注册流程。任何密码 fallback 都需单独进行安全评审。

本项只登记为候选技术路线，不改变现有密码登录产品契约、不批准生产认证，也未创建 Cloudflare 或第三方资源。

- Cloudflare Workers Web Crypto：https://developers.cloudflare.com/workers/runtime-apis/web-crypto/
- SimpleWebAuthn 项目及运行时兼容说明：https://github.com/MasterKale/SimpleWebAuthn
- W3C WebAuthn Level 3：https://www.w3.org/TR/webauthn-3/
