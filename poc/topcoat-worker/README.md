# TeamWork Topcoat Worker 最小 POC

本目录只验证最小运行链路，不包含正式业务代码。

## 验证范围

- Rust 1.98.1 编译目标：`wasm32-unknown-unknown`
- Topcoat 0.9.0 + Cloudflare Adapter 0.2.0
- Worker SDK 0.8.7
- Topcoat SSR 首页
- HTTP POST 表单进入 Rust 服务端路由并返回结果
- Cloudflare 官方 Worker D1 Binding（SDK 0.8.7）
- D1 参数化 CRUD、Batch、失败回滚和乐观锁
- Topcoat Session Token、D1 TokenHash 持久化、用户隔离、轮换、退出和过期验证（仅模拟用户，不含真实登录）

## 本地运行

需要 Node.js、npm、Rust 1.98.1、Wasm target 和 Linux 构建依赖。

```bash
npm ci
npm run dev
```

构建但不启动：

```bash
npm run build
```

本地 Wrangler 开发不需要 Cloudflare 账户。POC 使用本地 D1，不创建远程数据库，不执行远程部署。

## 验收

1. GET / 返回包含“TeamWork 技术验证”的 SSR 页面。
2. POST /submit 提交 message 表单，返回“服务端交互成功”及服务端接收的内容。
3. 非法请求返回错误响应，不应导致 Worker 崩溃。

此 POC 通过后，再单独增加 D1 Binding，避免将 UI/Adapter 问题与数据库问题混在一次验证中。
