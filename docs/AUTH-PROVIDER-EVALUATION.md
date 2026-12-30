# TeamWork KDF / 外部认证执行环境评估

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
