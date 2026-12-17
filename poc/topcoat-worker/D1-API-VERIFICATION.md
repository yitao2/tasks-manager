# TeamWork D1 原生 Binding 验证记录

> 状态：TeamWork POC #43 的 D1 CRUD、Batch、乐观锁、64 位 ID、Session 集成和本地导出恢复已通过 CI  
> 锁定 SDK：`worker = 0.8.7`，启用 `d1` feature

## 1. 结论

TeamWork 不采用上游示例中的实验性 Toasty D1 driver。当前锁定的 `workers-rs 0.8.7` 已提供直接访问 Cloudflare D1 的 API，可以通过 Worker Binding 执行 SQL、绑定参数、读取结果和批处理。

本节同时记录 SDK 源码审查和 TeamWork POC 实现。TeamWork POC Run #43 已通过 Rust/Wasm 构建、Migration、SSR、CRUD、乐观锁、Batch、失败回滚、Session 生命周期、双用户隔离和 D1 本地导出恢复。

## 2. API 源码核实

源码位置：
- `worker/src/env.rs`
- `worker/src/d1/mod.rs`

### 2.1 获取请求环境中的 D1 Binding

启用 Cargo feature `d1` 后，`worker::Env` 提供：

```rust
let db = topcoat_cloudflare::env(cx).d1("DB")?;
```

上游 Topcoat Cloudflare D1 示例使用的也是该入口。Binding 从当前 Worker 请求环境获取，不应保存为全局可变状态。

### 2.2 Prepared Statement 与参数绑定

源码公开 API：

- `D1Database::prepare(query)`
- `D1PreparedStatement::bind(values)`
- `D1PreparedStatement::bind_refs(values)`
- `D1PreparedStatement::first::<T>(column)`
- `D1PreparedStatement::all()`
- `D1PreparedStatement::run()`

`bind_refs` 使用 `D1Type`，支持 Null、Real、Integer、Text、Boolean 和 Blob。注意 `worker 0.8.7` 的 `D1Type::Integer` 参数类型是 `i32`，而 SQLite INTEGER 主键是 64 位。TeamWork Rust 层统一使用 `i64`，ID 参数以十进制字符串绑定到 INTEGER 列，利用 SQLite 数值亲和性转换，避免截断；Run #43 已实测 ID=3000000000 的更新和删除成功。该版本文档说明支持匿名 `?` 和顺序编号参数 `?NNNN`，不支持命名参数。

### 2.3 结果读取

- `first::<T>(None)`：读取第一行；无结果返回 `None`。
- `all()`：返回 `D1Result`。
- `D1Result::results::<T>()`：反序列化所有行。
- `D1Result::meta()`：可读取 changes、last_row_id、rows_read、rows_written 等元数据。
- `run()`：只返回执行元数据，不读取行数据。

实现注意：SDK 0.8.7 的 `D1Database::prepare()` 内部对底层 `prepare()` 调用使用 `unwrap()`。TeamWork 只使用编译期固定 SQL 模板；所有用户输入必须通过参数绑定传入，禁止拼接 SQL 字符串。

### 2.4 Batch

`D1Database::batch(Vec<D1PreparedStatement>)` 返回与输入语句顺序一致的结果列表。

Cloudflare 官方 D1 Worker API 文档明确保证：Batch 中语句按顺序执行，整体作为一个事务提交；任一语句失败时整批回滚。SDK 源码确认 API 形状和返回顺序，TeamWork 仍通过本地 Wrangler 测试验证失败回滚和实际错误传播；远程行为后续授权后单独验证。

## 3. 最小测试表

```sql
CREATE TABLE IF NOT EXISTS poc_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
```

## 4. TeamWork POC 已实现的验证路径

代码位置：
- `poc/topcoat-worker/src/db.rs`：D1 查询、参数绑定、CRUD、Batch、乐观锁和 Batch 回滚检查。
- `poc/topcoat-worker/src/app.rs`：SSR 列表和服务端表单路由。
- `poc/topcoat-worker/migrations/0001_create_poc_items.sql`：本地 D1 表结构。
- `poc/topcoat-worker/wrangler.jsonc`：`DB` Binding 和 migrations 目录。

当前 CI 在本地 Wrangler D1 上执行：
1. 应用 migration。
2. POST 创建记录，使用包含中文的参数值验证参数绑定。
3. GET `/items`，验证新记录可读取并反序列化。
4. 按 `id + version` 更新，检查 `changes=1`。
5. 再使用旧版本更新，检查返回冲突且不覆盖新值。
6. 使用 Batch 连续插入两条记录，检查两条语句均写入。
7. Batch 中先插入合法记录，再插入违反 NOT NULL 的记录，检查前序写入是否回滚。
8. 删除记录，检查 D1 执行结果。

以上 D1 CRUD/Batch/乐观锁测试已在 TeamWork POC Run #30 的本地 Wrangler D1 环境全部通过。Run #21 还将源数据库导出为 SQL，恢复到独立本地 D1，并比较 `poc_items`、`poc_sessions`、`poc_user_items` 三张表，数据一致。该结果不代表远程 D1 行为或生产认证已经验证。

## 5. D1 测试矩阵与执行状态

| ID | 测试 | 验收标准 |
|---|---|---|
| D1-01 | 获取 `DB` Binding | Worker 请求中成功取得 D1Database；Run #13 PASS |
| D1-02 | 参数化 INSERT | 插入中文内容并读取；Run #13 PASS |
| D1-03 | SELECT / first / all | 列表查询并反序列化 Rust 结构体；Run #13 PASS |
| D1-04 | UPDATE | 更新指定记录成功；Run #13 PASS |
| D1-05 | DELETE | 测试记录删除成功；Run #13 PASS |
| D1-06 | Batch | 多条语句按顺序返回结果；Run #13 PASS |
| D1-07 | Batch 失败行为 | 约束失败后前序写入整体回滚；Run #13 PASS |
| D1-08 | 乐观锁 | 使用旧 version 更新时 changes=0，不覆盖新值；Run #13 PASS |
| D1-09 | Migration | Wrangler 本地 migration 成功应用；Run #13 PASS |
| D1-10 | 数据隔离 | Session 用户范围隔离 | PASS（POC #43） |
| D1-11 | 导出恢复 | 导出 SQL 并恢复到独立本地 D1，三张表数据一致 | PASS（POC #43） |
| D1-12 | 64 位主键参数绑定 | 使用 ID=3000000000 经 Rust Worker 更新和删除成功 | PASS（POC #43） |

## 6. 乐观锁 SQL

```sql
UPDATE poc_items
SET name = ?, version = version + 1
WHERE id = ? AND version = ?;
```

更新后检查 `D1Result::meta()?.changes`。受影响行数为 0 时表示记录不存在或版本已变化，应用层应明确区分或统一返回并发冲突，不允许静默覆盖。

## 7. 资料来源

- workers-rs 0.8.7 D1 API：<https://github.com/cloudflare/workers-rs/blob/v0.8.7/worker/src/d1/mod.rs>
- Cloudflare D1 Batch 事务语义：<https://developers.cloudflare.com/d1/worker-api/d1-database/>
- workers-rs 0.8.7 Env Binding：<https://github.com/cloudflare/workers-rs/blob/v0.8.7/worker/src/env.rs>
- 上游 Topcoat D1 Binding 获取方式：<https://github.com/kdcokenny/topcoat-cloudflare/blob/6aa6b0f6c5a9ab989af8818d7cc2d4586388abc/examples/d1/src/db.rs>
