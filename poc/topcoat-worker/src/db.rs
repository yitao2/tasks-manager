use serde::Deserialize;
#[cfg(feature = "poc-session-tests")]
use topcoat::session::{Session, TokenHash};
use topcoat::{Result, context::Cx};
#[cfg(feature = "poc-session-tests")]
use web_time::{SystemTime, UNIX_EPOCH};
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
pub async fn update_item(cx: &Cx, id: i64, expected_version: i32, name: &str) -> Result<usize> {
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let name = D1Type::Text(name);
    let id = id.to_string();
    let id = D1Type::Text(id.as_str());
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
pub async fn delete_item(cx: &Cx, id: i64) -> Result<usize> {
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let id = id.to_string();
    let id = D1Type::Text(id.as_str());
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

#[cfg(feature = "poc-session-tests")]
/// Session 关联的测试用户记录。
#[derive(Deserialize)]
struct SessionUser {
    user_id: i64,
}

#[cfg(feature = "poc-session-tests")]
/// Session 用户私有记录。
#[derive(Debug, Deserialize)]
pub struct PocUserItem {
    /// 数据库分配的记录标识。
    pub id: i64,
    /// 私有记录名称。
    pub name: String,
}

#[cfg(feature = "poc-session-tests")]
/// 持久化 Session TokenHash、用户 ID 和过期时间。
pub async fn store_session(cx: &Cx, user_id: i64, session: &Session) -> Result<()> {
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let token_hash = D1Type::Blob(&session.token_hash[..]);
    let user_id = user_id.to_string();
    let user_id = D1Type::Text(user_id.as_str());
    let expires_at = D1Type::Real(epoch_millis(session.expires_at));
    let created_at = D1Type::Real(epoch_millis(SystemTime::now()));
    let result = db
        .prepare(
            "INSERT INTO poc_sessions (token_hash, user_id, expires_at_ms, created_at_ms) VALUES (?, ?, ?, ?)",
        )
        .bind_refs([&token_hash, &user_id, &expires_at, &created_at])?
        .run()
        .into_send()
        .await?;
    ensure_success(&result)
}

#[cfg(feature = "poc-session-tests")]
/// 根据当前请求 Cookie 的 TokenHash 查询有效用户。
pub async fn current_session_user(cx: &Cx) -> Result<Option<i64>> {
    let Some(hash) = topcoat::session::token_hash(cx).await? else {
        return Ok(None);
    };
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let token_hash = D1Type::Blob(&hash[..]);
    let now = D1Type::Real(epoch_millis(SystemTime::now()));
    let user = db
        .prepare(
            "SELECT user_id FROM poc_sessions WHERE token_hash = ? AND expires_at_ms > ? LIMIT 1",
        )
        .bind_refs([&token_hash, &now])?
        .first::<SessionUser>(None)
        .into_send()
        .await?;
    Ok(user.map(|record| record.user_id))
}

#[cfg(feature = "poc-session-tests")]
/// 删除指定 TokenHash 对应的会话记录。
pub async fn revoke_session(cx: &Cx, hash: &TokenHash) -> Result<usize> {
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let token_hash = D1Type::Blob(&hash[..]);
    let result = db
        .prepare("DELETE FROM poc_sessions WHERE token_hash = ?")
        .bind_refs([&token_hash])?
        .run()
        .into_send()
        .await?;
    ensure_success(&result)?;
    Ok(result
        .meta()?
        .and_then(|meta| meta.changes)
        .unwrap_or_default())
}

#[cfg(feature = "poc-session-tests")]
/// 将指定会话设置为过期，用于本地验收。
pub async fn expire_session(cx: &Cx, hash: &TokenHash) -> Result<usize> {
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let token_hash = D1Type::Blob(&hash[..]);
    let expired_at = D1Type::Real(0.0);
    let result = db
        .prepare("UPDATE poc_sessions SET expires_at_ms = ? WHERE token_hash = ?")
        .bind_refs([&expired_at, &token_hash])?
        .run()
        .into_send()
        .await?;
    ensure_success(&result)?;
    Ok(result
        .meta()?
        .and_then(|meta| meta.changes)
        .unwrap_or_default())
}

#[cfg(feature = "poc-session-tests")]
/// 使用单条条件 UPDATE 原子轮换 TokenHash，防止同一旧 Token 被并发消费多次。
///
/// 只有旧 TokenHash、用户 ID 匹配且会话未过期时才允许替换；
/// 通过检查受影响行数，确保同一旧会话最多只有一个并发请求成功。
pub async fn rotate_session(
    cx: &Cx,
    revoked: &TokenHash,
    session: &Session,
    user_id: i64,
) -> Result<()> {
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let old_hash = D1Type::Blob(&revoked[..]);
    let new_hash = D1Type::Blob(&session.token_hash[..]);
    let user_id = user_id.to_string();
    let user_id = D1Type::Text(user_id.as_str());
    let expires_at = D1Type::Real(epoch_millis(session.expires_at));
    let created_at = D1Type::Real(epoch_millis(SystemTime::now()));
    let now = D1Type::Real(epoch_millis(SystemTime::now()));
    let result = db
        .prepare(
            "UPDATE poc_sessions SET token_hash = ?, expires_at_ms = ?, created_at_ms = ? WHERE token_hash = ? AND user_id = ? AND expires_at_ms > ?",
        )
        .bind_refs([&new_hash, &expires_at, &created_at, &old_hash, &user_id, &now])?
        .run()
        .into_send()
        .await?;
    ensure_success(&result)?;
    let changes = result
        .meta()?
        .and_then(|meta| meta.changes)
        .unwrap_or_default();
    if changes != 1 {
        return Err(topcoat::Error::msg("会话已失效或已被其他请求轮换"));
    }
    Ok(())
}

#[cfg(feature = "poc-session-tests")]
/// 为指定用户创建一条私有测试记录。
pub async fn create_user_item(cx: &Cx, user_id: i64, name: &str) -> Result<()> {
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let user_id = user_id.to_string();
    let user_id = D1Type::Text(user_id.as_str());
    let name = D1Type::Text(name);
    let created_at = D1Type::Real(epoch_millis(SystemTime::now()));
    let result = db
        .prepare("INSERT INTO poc_user_items (user_id, name, created_at_ms) VALUES (?, ?, ?)")
        .bind_refs([&user_id, &name, &created_at])?
        .run()
        .into_send()
        .await?;
    ensure_success(&result)
}

#[cfg(feature = "poc-session-tests")]
/// 只查询指定用户自己的私有测试记录。
pub async fn list_user_items(cx: &Cx, user_id: i64) -> Result<Vec<PocUserItem>> {
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let user_id = user_id.to_string();
    let user_id = D1Type::Text(user_id.as_str());
    let result = db
        .prepare("SELECT id, name FROM poc_user_items WHERE user_id = ? ORDER BY id DESC LIMIT 50")
        .bind_refs([&user_id])?
        .all()
        .into_send()
        .await?;
    ensure_success(&result)?;
    Ok(result.results::<PocUserItem>()?)
}

#[cfg(feature = "poc-session-tests")]
fn epoch_millis(time: SystemTime) -> f64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as f64
}
