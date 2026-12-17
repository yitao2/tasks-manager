# TeamWork Session API 验证记录

> 状态：TeamWork POC #35 已通过真实 Chromium Cookie/Session 验证、42 个交错用户隔离请求，以及同一旧 Token 的 20 路并发轮换竞争测试。

## 1. 核实结论

Topcoat 0.9.0 已提供 Session Token 生命周期能力。Cloudflare Adapter 0.2.0 的固定兼容版本中包含对应能力，但 Adapter 不负责选择会话数据库。

源码版本：
- Topcoat：`tokio-rs/topcoat`，commit `96e8f9e0932ea883ced2859d462e9d6d3f52ea59`
- Adapter：`kdcokenny/topcoat-cloudflare`，commit `6aa6b0f6c5a9ab989af8818d7cc2d4586388abc3`

## 2. Topcoat 提供的能力

启用 `cookie`、`session` features，并在 Router 注册：

```rust
Router::builder()
    .cookies()
    .sessions(SessionConfig::default())
    .build()
```

Topcoat Session：
- 使用 32 字节密码学安全随机 Token。
- Token 通过默认 Cookie Token Store 传输。
- 默认 Cookie 名称为 `session`，启用 Host 前缀后浏览器收到的名称为 `__Host-session`；属性为 `Secure`、`HttpOnly`、`SameSite=Lax`、`Path=/`。
- 服务端持久化的是 SHA-256 TokenHash，不是原始 Token。
- 默认 Session 生命周期为 30 天，可通过 `SessionConfig::builder().lifetime(...)` 调整。
- 提供 `start`、`token_hash`、`stop`、`refresh`、`rotate`。

## 3. 应用仍需负责的部分

Topcoat Session 不是完整认证系统。应用必须：
1. 登录时先校验账号凭据，再调用 `session::start`。
2. 在 D1 保存 `token_hash`、`user_id`、`expires_at`。
3. 每次请求通过当前 TokenHash 查询 D1，并检查记录存在、未过期、未撤销。
4. 从会话记录读取 user_id，不能信任客户端提交的 user_id。
5. 退出时删除对应 TokenHash 记录，再调用 `session::stop` 清理客户端 Cookie。
6. 权限变化时轮换 Token，并撤销旧 TokenHash。
7. 原始 Token 不得写入日志、数据库或审计事件。

建议 D1 表：

```sql
CREATE TABLE sessions (
    token_hash BLOB PRIMARY KEY NOT NULL CHECK(length(token_hash) = 32),
    user_id INTEGER NOT NULL,
    expires_at_ms REAL NOT NULL,
    created_at_ms REAL NOT NULL
);

CREATE INDEX idx_sessions_user_id ON sessions(user_id);
CREATE INDEX idx_sessions_expires_at ON sessions(expires_at_ms);
```

## 4. 安全边界

- Session Token 只证明持有者持有有效会话，不证明用户最初的身份；必须先完成密码或其他身份验证。
- Cookie 使用 Secure，因此生产环境必须 HTTPS。Local Wrangler 测试可从响应头读取 Cookie，再显式构造请求 Cookie Header，以验证服务端 TokenHash 解析和 D1 查找；这不替代浏览器 HTTPS Cookie 行为验证。
- 写操作使用 POST。Topcoat Router 默认 OriginPolicy 对不安全方法执行 Origin 检查；禁止用 GET 执行状态变更。
- 每个请求都必须重新检查 D1 会话记录；不能只检查 Cookie 是否存在。
- 会话撤销以 D1 记录删除/失效为准。清除浏览器 Cookie 本身不能撤销已被复制的 Token。

## 5. 本地验收矩阵

| ID | 测试 | 通过标准 | 结果 |
|---|---|---|---|
| SES-01 | 创建会话 | 返回安全 Cookie，D1 保存 TokenHash 与 user_id | PASS（POC #19） |
| SES-02 | 当前用户 | 同一 Cookie 可解析出对应用户 | PASS（POC #19） |
| SES-03 | 用户隔离 | 两个 Cookie 只能读取各自 user_id 范围的数据 | PASS（POC #19） |
| SES-04 | 退出 | D1 删除会话记录并清除 Cookie | PASS（POC #19） |
| SES-05 | 撤销验证 | 退出后再次提交旧 Cookie，服务端识别为无效会话 | PASS（POC #19） |
| SES-06 | 过期验证 | 过期记录不能建立登录态 | PASS（POC #19） |
| SES-07 | Token 轮换 | 新 Token 可用，旧 TokenHash 被撤销 | PASS（POC #19） |
| SES-08 | 请求隔离 | 两个用户的交错并发请求始终解析为各自用户 | PASS（POC #21，40 个循环并发请求 + 2 个基础并发请求） |
| SES-09 | 并发 Token 轮换 | 同一旧 Cookie 的并发轮换最多一个成功；旧 Token 失效，只有成功响应的新 Token 有效 | PASS（POC #35，20 路并发） |\n| SES-10 | 64 位用户 ID | user_id=2147483648 时，会话持久化、读取、轮换和用户记录隔离正确 | PASS（POC #35） |

当前实现已覆盖会话创建、当前用户解析、用户数据隔离、退出、过期和 Token 轮换的本地 HTTP smoke test。测试使用仅供 Phase 0 的模拟用户 ID，不包含真实账号密码校验；因此通过这些测试只证明 Session Token 与用户数据隔离链路，不代表完整认证已完成。最新完整回归运行：TeamWork POC #35 已通过。SES-08 在两个会话各自发起 20 个并发请求，并额外执行一组并发请求；所有响应均解析为对应会话用户。注意：这验证的是请求上下文隔离，不覆盖同一旧 Token 的并发轮换竞态；该问题已单独记录在 DEC-0011；代码已改为条件原子 UPDATE，并在失败时清理本次新 Cookie。SES-09 已由 POC #24 完成 20 路并发轮换回归：CI 断言恰好一个请求返回成功，旧 Token 与前一轮 Token 均失效，获胜请求的新 Token 可继续访问。

## 6. 上游资料

- Topcoat Session 指南：<https://github.com/tokio-rs/topcoat/blob/96e8f9e0932ea883ced2859d462e9d6d3f52ea59/crates/topcoat/docs/session.md>
- Topcoat Session 实现：<https://github.com/tokio-rs/topcoat/tree/96e8f9e0932ea883ced2859d462e9d6d3f52ea59/crates/topcoat-session/src>
- Adapter 集成说明：<https://github.com/kdcokenny/topcoat-cloudflare/blob/6aa6b0f6c5a9ab989af8818d7cc2d4586388abc3/docs/integration.md>
- Adapter Session 集成测试：<https://github.com/kdcokenny/topcoat-cloudflare/blob/6aa6b0f6c5a9ab989af8818d7cc2d4586388abc3/tests/fixture/src/sessions.rs>
