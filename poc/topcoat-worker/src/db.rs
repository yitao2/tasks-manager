use serde::Deserialize;
use topcoat::{Result, context::Cx};
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

/// D1 验证记录。
#[derive(Debug, Deserialize)]
pub struct PocItem {
    /// 数据库分配的记录标识。
    pub id: i64,
    /// 记录名称。
    pub name: String,
    /// 乐观锁版本号。
    pub version: i32,
}

/// 查询最近创建的验证记录，最多返回 20 条。
pub async fn list_items(cx: &Cx) -> Result<Vec<PocItem>> {
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let result = db
        .prepare("SELECT id, name, version FROM poc_items ORDER BY id DESC LIMIT 20")
        .all()
        .into_send()
        .await?;
    ensure_success(&result)?;
    Ok(result.results::<PocItem>()?)
}

/// 使用参数绑定创建一条验证记录，并返回数据库生成的主键。
pub async fn create_item(cx: &Cx, name: &str) -> Result<i64> {
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let name = D1Type::Text(name);
    let result = db
        .prepare("INSERT INTO poc_items (name) VALUES (?)")
        .bind_refs([&name])?
        .run()
        .into_send()
        .await?;
    ensure_success(&result)?;
    let meta = result
        .meta()?
        .ok_or_else(|| topcoat::Error::msg("D1 未返回执行元数据"))?;
    meta.last_row_id
        .ok_or_else(|| topcoat::Error::msg("D1 未返回新记录 ID"))
}

/// 通过版本条件更新记录；旧版本更新影响零行，表示发生并发冲突。
pub async fn update_item(cx: &Cx, id: i32, expected_version: i32, name: &str) -> Result<usize> {
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let name = D1Type::Text(name);
    let id = D1Type::Integer(id);
    let version = D1Type::Integer(expected_version);
    let result = db
        .prepare(
            "UPDATE poc_items SET name = ?, version = version + 1 WHERE id = ? AND version = ?",
        )
        .bind_refs([&name, &id, &version])?
        .run()
        .into_send()
        .await?;
    ensure_success(&result)?;
    Ok(result
        .meta()?
        .and_then(|meta| meta.changes)
        .unwrap_or_default())
}

/// 删除指定验证记录，并返回实际删除行数。
pub async fn delete_item(cx: &Cx, id: i32) -> Result<usize> {
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let id = D1Type::Integer(id);
    let result = db
        .prepare("DELETE FROM poc_items WHERE id = ?")
        .bind_refs([&id])?
        .run()
        .into_send()
        .await?;
    ensure_success(&result)?;
    Ok(result
        .meta()?
        .and_then(|meta| meta.changes)
        .unwrap_or_default())
}

/// 使用 D1 Batch 连续创建两条记录，并返回两条语句的执行元数据。
pub async fn batch_create_items(cx: &Cx, first: &str, second: &str) -> Result<Vec<usize>> {
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let statement = db.prepare("INSERT INTO poc_items (name) VALUES (?)");
    let first = D1Type::Text(first);
    let second = D1Type::Text(second);
    let statements = vec![
        statement.bind_refs([&first])?,
        statement.bind_refs([&second])?,
    ];
    drop(statement);
    let results = db.batch(statements).into_send().await?;
    for result in &results {
        ensure_success(result)?;
    }
    results
        .iter()
        .map(|result| {
            Ok(result
                .meta()?
                .and_then(|meta| meta.changes)
                .unwrap_or_default())
        })
        .collect()
}

/// 验证 Batch 中任一语句失败时，前序写入是否整体回滚。
pub async fn verify_batch_rollback(cx: &Cx, marker: &str) -> Result<bool> {
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let insert = db.prepare("INSERT INTO poc_items (name) VALUES (?)");
    let valid = D1Type::Text(marker);
    let invalid = D1Type::Null;
    let statements = vec![insert.bind_refs([&valid])?, insert.bind_refs([&invalid])?];
    drop(insert);
    let batch_failed = match db.batch(statements).into_send().await {
        Err(_) => true,
        Ok(results) => {
            if results.len() != 2 {
                return Err(topcoat::Error::msg("D1 Batch 返回的结果数量不正确"));
            }
            results.iter().any(|result| !result.success())
        }
    };
    if !batch_failed {
        return Ok(false);
    }

    let marker = D1Type::Text(marker);
    let count = db
        .prepare("SELECT COUNT(*) AS count FROM poc_items WHERE name = ?")
        .bind_refs([&marker])?
        .first::<Count>(None)
        .into_send()
        .await?;
    Ok(count.is_some_and(|row| row.count == 0))
}

#[derive(Deserialize)]
struct Count {
    count: i64,
}

/// 检查 D1 执行结果状态，并将 SQL 错误转换为项目错误。
///
/// # 参数
/// - `result`：D1 返回的单条执行结果。
///
/// # 返回
/// SQL 执行成功时返回空值；失败时返回包含 D1 错误信息的错误。
fn ensure_success(result: &worker::D1Result) -> Result<()> {
    if result.success() {
        Ok(())
    } else {
        Err(topcoat::Error::msg(
            result.error().unwrap_or_else(|| "D1 执行失败".to_owned()),
        ))
    }
}
