# TeamWork 任务应用服务

本 crate 位于纯领域规则与具体 HTTP/D1 运行时之间，使用 Rust async trait 端口适配 D1 异步 I/O，负责编排：

1. 从认证上下文接收操作者 ID。
2. 通过 TaskPolicy 执行服务端 RBAC 与资源范围授权。
3. 调用 task-domain 校验状态转换和进度不变量。
4. 从任务快照生成 TaskEvent 草稿。
5. 通过 TaskRepository 原子提交状态变更与事件；通过 TaskProgressRepository 原子提交进度、进展记录与事件，并使用 version 乐观锁处理并发。

## 当前实现

- 已实现 async 任务状态变更应用服务；授权查询、任务读取、完成历史读取和原子提交均为异步端口。Run `50203272233` 的 fmt、单测和 Clippy 全部通过。
- 授权不可用时失败关闭，不会继续写入；先完成资源授权，再返回归档/版本冲突状态，避免未授权请求探测任务版本。
- 已归档任务不能通过普通状态接口修改。
- 重新打开必须由授权端口授予专门权限，并提供原因。
- cancelled -> todo 时将进度重置为 0，并生成进度变更事件。
- 进入 done 时校验进度必须为 100，并记录最近完成时间。
- Repository 必须使用单个 D1 Batch 条件更新任务并追加全部事件；Cloudflare 实现位于 `poc/topcoat-worker/src/task_repository.rs`，Worker Wasm cargo check 与 Clippy 已通过。任务进展适配已通过 Worker Wasm cargo check 与 Clippy；当前尚未完成 Wrangler D1 本地运行时集成测试。
- 已实现状态变更与进展提交用例；进展服务通过独立授权端口校验操作者，使用版本号防止并发覆盖。进展提交会校验非空内容、当前状态对应的进度不变量，并要求仓储原子写入任务进度、task_updates 和 task_events。通知写入与 HTTP API 尚未实现；通知接收人映射仍需按通知 Spec 接入。
- Wrangler D1 运行时集成依赖账号/组织基础表迁移，见 `docs/EXECUTION-BLOCKERS.md` 的 BLK-014；不得重复创建 users/teams/projects 基础表。

## 验收

执行：

```bash
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

GitHub Actions：`.github/workflows/task-application.yml`。

本 crate 通过不代表 HTTP API、D1 持久化、真实 RBAC 或公网认证已经完成。
