# Phase 0 版本基线

> 更新时间：2026-12-17  
> 状态：上游文档核实，尚未在 TeamWork 仓库完成构建验证

## 已确认的上游兼容组合

根据 `kdcokenny/topcoat-cloudflare` 当前 README、兼容性矩阵和安装指南：

| 组件 | 上游测试/要求版本 | 说明 |
|---|---:|---|
| Topcoat | 0.9.0 | Adapter 0.2.0 锁定此版本，不应直接使用 Topcoat 最新版 |
| topcoat-cloudflare | 0.2.0 | Cloudflare Worker Runtime Adapter |
| worker | 0.8.7 | 启用 `http` feature |
| Rust | 1.98.1 | 上游兼容矩阵列出的版本 |
| Target | wasm32-unknown-unknown | 必须安装 |
| Wrangler | 4.142.0 | 上游锁定版本 |
| Node.js | 22.22.2 或更高兼容版本 | 上游 npm engines 为 `^22.22.2 || ^24.15.0 || >=26.0.0` |
| npm | 12.1.0 | 上游 packageManager 字段 |

**版本兼容结论：** docs.rs 上 Topcoat 当前版本为 0.12.1，但 Adapter 0.2.0 的 workspace 明确将 Topcoat 固定为 0.9.0。TeamWork 必须按 Adapter 的兼容版本组合验证，不能单独升级 Topcoat。

## D1 证据边界

Adapter 仓库包含一个标记为 Experimental 的 D1 示例。该示例：
- 使用 D1 Binding；
- 展示记录增删改查、游标分页和乐观版本冲突；
- 使用未正式发布的 Toasty D1 driver 固定 Git revision；
- 明确没有认证；
- 文档称其为实验性示例。

因此它证明上游存在 D1 集成实验和对应测试，不代表 TeamWork 的认证、事务语义或生产数据一致性已经得到验证。

## 运行时边界

- Workers 执行 Rust Wasm，不是 Linux 原生服务器。
- 所有进入 Worker Wasm 依赖图的 crate 都必须能为目标平台构建。
- 上游兼容矩阵将 SSR、routes、procedures、shards、signals、cookies 和 progressive HTML 列为已测试能力。
- Persistent `connected(cx)`、原生 Tokio WebSocket Server、内建 Tokio SSE keepalive 不受支持。
- D1、KV、R2 和部分执行上下文能力在上游矩阵中标注为本地测试；远程部署行为仍需单独验证。

## 验证来源

- Adapter 仓库：<https://github.com/kdcokenny/topcoat-cloudflare>
- Adapter 兼容矩阵：<https://github.com/kdcokenny/topcoat-cloudflare/blob/main/docs/compatibility.md>
- Adapter 安装指南：<https://github.com/kdcokenny/topcoat-cloudflare/blob/main/packages/adapter/README.md>
- D1 示例：<https://github.com/kdcokenny/topcoat-cloudflare/tree/main/examples/d1>
- Topcoat crate：<https://docs.rs/topcoat/latest/topcoat/>
- Cloudflare Rust 支持：<https://developers.cloudflare.com/workers/languages/rust/>

这些是上游资料核实，不等于 TeamWork POC 已经通过。
