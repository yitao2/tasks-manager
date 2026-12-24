use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use topcoat::{
    Result,
    context::Cx,
    router::{Body, StatusCode, query_params, response::Response, route},
};
use web_time::{SystemTime, UNIX_EPOCH};
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use crate::identity_repository::authenticate_current_session;
use teamwork_identity_domain::SessionPurpose;

use super::csv::{CsvError, CsvValue, MAX_EXPORT_ROWS, encode_csv};

const AUDIT_ACTIONS: &[&str] = &[
    "account.created",
    "account.updated",
    "account.disabled",
    "account.enabled",
    "account.archived",
    "password.reset",
    "password.changed",
    "session.created",
    "session.revoked",
    "role.granted",
    "role.revoked",
    "team.created",
    "team.updated",
    "team.archived",
    "team.restored",
    "team.member_added",
    "team.member_removed",
    "project.created",
    "project.updated",
    "project.archived",
    "project.restored",
    "project.member_added",
    "project.member_removed",
    "task.created",
    "task.updated",
    "task.status_changed",
    "task.progress_updated",
    "audit.exported",
];

const AUDIT_TARGET_TYPES: &[&str] = &["user", "session", "team", "project", "task"];
const MAX_AUDIT_RANGE_MS: i64 = 366 * 24 * 60 * 60 * 1_000;

/// 审计查询参数；时间范围采用 UTC Unix 毫秒闭开区间。
#[derive(Clone, Default)]
#[query_params(error = bad_request)]
struct AuditQuery {
    from: Option<i64>,
    to: Option<i64>,
    actor_id: Option<i64>,
    target_type: Option<String>,
    target_id: Option<i64>,
    action: Option<String>,
    cursor_created_at: Option<i64>,
    cursor_id: Option<i64>,
    limit: Option<u32>,
}

/// 已完成白名单和范围校验的审计查询条件。
#[derive(Clone, Debug)]
struct AuditFilters {
    from: Option<i64>,
    to: Option<i64>,
    actor_id: Option<i64>,
    target_type: Option<String>,
    target_id: Option<i64>,
    action: Option<String>,
    cursor_created_at: Option<i64>,
    cursor_id: Option<i64>,
}

/// 单条审计记录的 API 视图。
#[derive(Debug, Serialize)]
pub struct AuditEventView {
    /// 审计记录 ID。
    pub id: i64,
    /// 事件时间，UTC Unix 毫秒。
    pub created_at: i64,
    /// 操作者用户 ID。
    pub actor_id: i64,
    /// 操作者显示名称；历史用户不可用时为空。
    pub actor_name: Option<String>,
    /// 稳定审计动作标识。
    pub action: String,
    /// 目标资源类型。
    pub target_type: String,
    /// 目标资源 ID。
    pub target_id: i64,
    /// 面向管理员的操作说明。
    pub summary: String,
    /// 已按敏感键 allowlist 脱敏的 JSON 元数据。
    pub metadata_json: Value,
}

/// 审计列表 API 响应。
#[derive(Debug, Serialize)]
pub struct AuditListResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识；成功时为空。
    pub error: Option<&'static str>,
    /// 按时间倒序返回的审计记录。
    pub events: Vec<AuditEventView>,
    /// 下一页复合游标的创建时间。
    pub next_cursor_created_at: Option<i64>,
    /// 下一页复合游标的记录 ID。
    pub next_cursor_id: Option<i64>,
}

#[derive(Deserialize)]
struct PermissionRow {
    allowed: i64,
}

#[derive(Deserialize)]
struct AuditLogRow {
    id: i64,
    created_at: i64,
    actor_id: i64,
    actor_name: Option<String>,
    action: String,
    target_type: String,
    target_id: i64,
    summary: String,
    metadata_json: String,
}

pub(super) fn now_ms() -> i64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    i64::try_from(millis).unwrap_or(i64::MAX)
}

/// 将结构化错误转换成不缓存的 JSON HTTP 响应。
pub(super) fn error_response(status: StatusCode, error: &'static str) -> Result<Response> {
    let body = serde_json::to_string(&json!({ "ok": false, "error": error }))
        .map_err(|_| topcoat::Error::msg("API 错误响应序列化失败"))?;
    Response::builder()
        .status(status)
        .header("Content-Type", "application/json; charset=utf-8")
        .header("Cache-Control", "private, no-store")
        .body(Body::from(body))
        .map_err(|_| topcoat::Error::msg("API 错误响应构建失败"))
}

fn csv_error_response(status: StatusCode, error: &'static str) -> Result<Response> {
    error_response(status, error)
}

fn validate_query(
    query: AuditQuery,
    max_limit: u32,
) -> std::result::Result<(AuditFilters, u32), &'static str> {
    if query.from.is_some() != query.to.is_some() {
        return Err("invalid_audit_time_range");
    }
    if let (Some(from), Some(to)) = (query.from, query.to)
        && (from < 0
            || to <= from
            || to
                .checked_sub(from)
                .is_none_or(|span| span > MAX_AUDIT_RANGE_MS))
    {
        return Err("invalid_audit_time_range");
    }
    if query.actor_id.is_some_and(|value| value <= 0)
        || query.target_id.is_some_and(|value| value <= 0)
        || query.cursor_created_at.is_some_and(|value| value < 0)
        || query.cursor_id.is_some_and(|value| value <= 0)
    {
        return Err("invalid_audit_filter");
    }
    if query
        .target_type
        .as_deref()
        .is_some_and(|value| !AUDIT_TARGET_TYPES.contains(&value))
        || query
            .action
            .as_deref()
            .is_some_and(|value| !AUDIT_ACTIONS.contains(&value))
    {
        return Err("invalid_audit_filter");
    }
    if query.cursor_created_at.is_some() != query.cursor_id.is_some() {
        return Err("invalid_audit_cursor");
    }

    let limit = query.limit.unwrap_or(max_limit);
    if !(1..=max_limit).contains(&limit) {
        return Err("invalid_audit_limit");
    }

    Ok((
        AuditFilters {
            from: query.from,
            to: query.to,
            actor_id: query.actor_id,
            target_type: query.target_type,
            target_id: query.target_id,
            action: query.action,
            cursor_created_at: query.cursor_created_at,
            cursor_id: query.cursor_id,
        },
        limit,
    ))
}

pub(super) async fn has_global_audit_permission(
    cx: &Cx,
    actor_id: i64,
    permission_key: &'static str,
) -> Result<bool> {
    let actor_value = actor_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let permission = D1Type::Text(permission_key);
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let statement = db
        .prepare(
            "SELECT 1 AS allowed FROM user_roles ur \
             JOIN roles r ON r.id = ur.role_id \
             JOIN role_permissions rp ON rp.role_id = ur.role_id \
             JOIN permissions p ON p.id = rp.permission_id \
             JOIN users u ON u.id = ur.user_id AND u.status = 'active' \
             WHERE ur.user_id = ?1 AND r.role_key = 'system_admin' \
               AND ur.scope_type = 'global' AND ur.scope_id IS NULL \
               AND ur.revoked_at IS NULL AND p.permission_key = ?2 \
             LIMIT 1",
        )
        .bind_refs([&actor, &permission])?;
    let row = statement.first::<PermissionRow>(None).into_send().await?;
    Ok(row.is_some_and(|row| row.allowed == 1))
}

fn optional_text(value: Option<&str>) -> D1Type<'_> {
    match value {
        Some(value) => D1Type::Text(value),
        None => D1Type::Null,
    }
}

async fn fetch_audit_rows(cx: &Cx, filters: &AuditFilters, limit: u32) -> Result<Vec<AuditLogRow>> {
    let from_value = filters.from.map(|value| value.to_string());
    let to_value = filters.to.map(|value| value.to_string());
    let actor_id_value = filters.actor_id.map(|value| value.to_string());
    let target_id_value = filters.target_id.map(|value| value.to_string());
    let cursor_created_at_value = filters.cursor_created_at.map(|value| value.to_string());
    let cursor_id_value = filters.cursor_id.map(|value| value.to_string());
    let limit_value = limit.to_string();

    let from = optional_text(from_value.as_deref());
    let to = optional_text(to_value.as_deref());
    let actor_id = optional_text(actor_id_value.as_deref());
    let target_type = optional_text(filters.target_type.as_deref());
    let target_id = optional_text(target_id_value.as_deref());
    let action = optional_text(filters.action.as_deref());
    let cursor_created_at = optional_text(cursor_created_at_value.as_deref());
    let cursor_id = optional_text(cursor_id_value.as_deref());
    let limit = D1Type::Text(limit_value.as_str());

    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let statement = db
        .prepare(include_str!("../../task-domain/queries/audit_log_list.sql"))
        .bind_refs([
            &from,
            &to,
            &actor_id,
            &target_type,
            &target_id,
            &action,
            &cursor_created_at,
            &cursor_id,
            &limit,
        ])?;
    let result = statement.all().into_send().await?;
    Ok(result.results::<AuditLogRow>()?)
}

fn is_sensitive_metadata_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    [
        "credential",
        "password",
        "token",
        "cookie",
        "authorization",
        "secret",
        "api_key",
        "apikey",
        "private_key",
        "privatekey",
        "bearer",
        "session",
    ]
    .iter()
    .any(|sensitive| key.contains(sensitive))
}

fn redact_metadata_value(value: &mut Value) {
    match value {
        Value::Object(object) => {
            object.retain(|key, _| !is_sensitive_metadata_key(key));
            for nested in object.values_mut() {
                redact_metadata_value(nested);
            }
        }
        Value::Array(values) => {
            for nested in values {
                redact_metadata_value(nested);
            }
        }
        _ => {}
    }
}

fn sanitized_metadata(metadata_json: &str) -> Value {
    let mut metadata =
        serde_json::from_str::<Value>(metadata_json).unwrap_or_else(|_| Value::Object(Map::new()));
    redact_metadata_value(&mut metadata);
    metadata
}

fn to_event_view(row: AuditLogRow) -> AuditEventView {
    AuditEventView {
        id: row.id,
        created_at: row.created_at,
        actor_id: row.actor_id,
        actor_name: row.actor_name,
        action: row.action,
        target_type: row.target_type,
        target_id: row.target_id,
        summary: row.summary,
        metadata_json: sanitized_metadata(&row.metadata_json),
    }
}

/// 生成统一安全响应头和 ASCII 安全文件名的 CSV 响应。
pub(super) fn csv_response(filename: &str, bytes: Vec<u8>) -> Result<Response> {
    Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", "text/csv; charset=utf-8; header=present")
        .header(
            "Content-Disposition",
            format!("attachment; filename=\"{filename}\"; filename*=UTF-8''{filename}"),
        )
        .header("Cache-Control", "private, no-store")
        .header("X-Content-Type-Options", "nosniff")
        .body(Body::from(bytes))
        .map_err(|_| topcoat::Error::msg("CSV 响应构建失败"))
}

/// 将 UTC Unix 毫秒时间戳格式化成 ISO-8601 UTC。
pub(super) fn format_utc_millis(timestamp: i64) -> String {
    let seconds = timestamp.div_euclid(1_000);
    let millis = timestamp.rem_euclid(1_000);
    let days = seconds.div_euclid(86_400);
    let seconds_of_day = seconds.rem_euclid(86_400);
    let shifted_days = days + 719_468;
    let era = if shifted_days >= 0 {
        shifted_days
    } else {
        shifted_days - 146_096
    } / 146_097;
    let day_of_era = shifted_days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_parameter = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_parameter + 2) / 5 + 1;
    let month = month_parameter + if month_parameter < 10 { 3 } else { -9 };
    year += if month <= 2 { 1 } else { 0 };
    let hour = seconds_of_day / 3_600;
    let minute = (seconds_of_day % 3_600) / 60;
    let second = seconds_of_day % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

/// 一次成功导出的可审计摘要。
pub(super) struct ExportAuditEvent<'a> {
    /// 导出操作者。
    pub(super) actor_id: i64,
    /// 导出类型稳定标识。
    pub(super) export_type: &'a str,
    /// 被导出资源类型。
    pub(super) scope_type: &'a str,
    /// 被导出资源 ID。
    pub(super) scope_id: i64,
    /// 实际输出的明细记录数。
    pub(super) record_count: usize,
    /// 不包含敏感数据的过滤条件摘要。
    pub(super) filters: Value,
    /// 导出时间，UTC Unix 毫秒。
    pub(super) timestamp: i64,
}

/// 将成功导出的审计摘要追加写入审计日志；失败时调用方不得返回文件。
pub(super) async fn record_export_event(cx: &Cx, event: ExportAuditEvent<'_>) -> Result<()> {
    let metadata = serde_json::to_string(&json!({
        "export_type": event.export_type,
        "scope_type": event.scope_type,
        "scope_id": event.scope_id,
        "record_count": event.record_count,
        "filters": event.filters,
    }))
    .map_err(|_| topcoat::Error::msg("导出审计元数据序列化失败"))?;
    let actor_value = event.actor_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let action = D1Type::Text("audit.exported");
    let target_type = D1Type::Text(event.scope_type);
    let target_id_value = event.scope_id.to_string();
    let timestamp_value = event.timestamp.to_string();
    let target_id = D1Type::Text(target_id_value.as_str());
    let summary = D1Type::Text("导出数据");
    let metadata = D1Type::Text(metadata.as_str());
    let created_at = D1Type::Text(timestamp_value.as_str());
    let db = SendWrapper::new(topcoat_cloudflare::env(cx).d1("DB")?);
    let result = db
        .prepare(
            "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )
        .bind_refs([
            &actor,
            &action,
            &target_type,
            &target_id,
            &summary,
            &metadata,
            &created_at,
        ])?
        .run()
        .into_send()
        .await?;
    if !result.success() {
        return Err(topcoat::Error::msg(
            result
                .error()
                .unwrap_or_else(|| "导出审计写入失败".to_owned()),
        ));
    }
    Ok(())
}

/// 查询全局审计记录；第一版只允许显式拥有 audit:read 的系统管理员。
#[route(GET "/api/admin/audit")]
pub async fn list_audit_logs(cx: &Cx) -> Result<Response> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => return error_response(StatusCode::UNAUTHORIZED, "unauthenticated"),
        Err(_) => {
            return error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            );
        }
    };
    let permitted = match has_global_audit_permission(cx, session.user_id, "audit:read").await {
        Ok(value) => value,
        Err(_) => {
            return error_response(StatusCode::SERVICE_UNAVAILABLE, "audit_service_unavailable");
        }
    };
    if !permitted {
        return error_response(StatusCode::FORBIDDEN, "permission_denied");
    }

    let query = query_params::<AuditQuery>(cx)?;
    let (filters, limit) = match validate_query(query.clone(), 200) {
        Ok(value) => value,
        Err(error) => return error_response(StatusCode::BAD_REQUEST, error),
    };
    let mut rows = match fetch_audit_rows(cx, &filters, limit + 1).await {
        Ok(rows) => rows,
        Err(_) => {
            return error_response(StatusCode::SERVICE_UNAVAILABLE, "audit_service_unavailable");
        }
    };

    let has_more = rows.len() > limit as usize;
    if has_more {
        rows.pop();
    }
    let next_cursor = if has_more {
        rows.last().map(|row| (row.created_at, row.id))
    } else {
        None
    };
    let events = rows.into_iter().map(to_event_view).collect::<Vec<_>>();
    let (next_cursor_created_at, next_cursor_id) = next_cursor
        .map(|(created_at, id)| (Some(created_at), Some(id)))
        .unwrap_or((None, None));

    let body = json!({
        "ok": true,
        "error": null,
        "events": events,
        "next_cursor_created_at": next_cursor_created_at,
        "next_cursor_id": next_cursor_id,
    });
    let serialized =
        serde_json::to_string(&body).map_err(|_| topcoat::Error::msg("审计列表响应序列化失败"))?;
    Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", "application/json; charset=utf-8")
        .header("Cache-Control", "private, no-store")
        .body(Body::from(serialized))
        .map_err(|_| topcoat::Error::msg("审计列表响应构建失败"))
}

/// 按相同过滤器导出全局审计记录；超限或审计写入失败时不返回部分文件。
#[route(GET "/api/admin/audit.csv")]
pub async fn export_audit_logs(cx: &Cx) -> Result<Response> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => return error_response(StatusCode::UNAUTHORIZED, "unauthenticated"),
        Err(_) => {
            return error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            );
        }
    };
    let permitted = match has_global_audit_permission(cx, session.user_id, "audit:export").await {
        Ok(value) => value,
        Err(_) => {
            return error_response(StatusCode::SERVICE_UNAVAILABLE, "audit_service_unavailable");
        }
    };
    if !permitted {
        return error_response(StatusCode::FORBIDDEN, "permission_denied");
    }

    let query = query_params::<AuditQuery>(cx)?;
    let (filters, limit) = match validate_query(query.clone(), MAX_EXPORT_ROWS as u32) {
        Ok(value) => value,
        Err(error) => return error_response(StatusCode::BAD_REQUEST, error),
    };
    let rows = match fetch_audit_rows(cx, &filters, limit + 1).await {
        Ok(rows) => rows,
        Err(_) => {
            return error_response(StatusCode::SERVICE_UNAVAILABLE, "audit_service_unavailable");
        }
    };
    if rows.len() > limit as usize || rows.len() > MAX_EXPORT_ROWS {
        return csv_error_response(StatusCode::PAYLOAD_TOO_LARGE, "export_too_large");
    }

    let csv_rows = rows
        .iter()
        .map(|row| {
            vec![
                CsvValue::Number(row.id.to_string()),
                CsvValue::Text(format_utc_millis(row.created_at)),
                CsvValue::Number(row.actor_id.to_string()),
                CsvValue::Text(row.actor_name.clone().unwrap_or_default()),
                CsvValue::Text(row.action.clone()),
                CsvValue::Text(row.target_type.clone()),
                CsvValue::Number(row.target_id.to_string()),
                CsvValue::Text(row.summary.clone()),
                CsvValue::Text(sanitized_metadata(&row.metadata_json).to_string()),
            ]
        })
        .collect::<Vec<_>>();
    let headers = [
        "audit_id",
        "created_at",
        "actor_id",
        "actor_name",
        "action",
        "target_type",
        "target_id",
        "summary",
        "metadata_json",
    ];
    let bytes = match encode_csv(&headers, &csv_rows) {
        Ok(bytes) => bytes,
        Err(CsvError::TooManyRows | CsvError::TooLarge) => {
            return csv_error_response(StatusCode::PAYLOAD_TOO_LARGE, "export_too_large");
        }
        Err(CsvError::ColumnCountMismatch) => {
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "csv_encoding_failed");
        }
    };

    let timestamp = now_ms();
    let filters_json = json!({
        "from": filters.from,
        "to": filters.to,
        "actor_id": filters.actor_id,
        "target_type": filters.target_type,
        "target_id": filters.target_id,
        "action": filters.action,
        "cursor_created_at": filters.cursor_created_at,
        "cursor_id": filters.cursor_id,
    });
    let filename = format!("audit-log-{timestamp}.csv");
    let response = csv_response(&filename, bytes)?;
    if record_export_event(
        cx,
        ExportAuditEvent {
            actor_id: session.user_id,
            export_type: "audit",
            scope_type: "user",
            scope_id: session.user_id,
            record_count: rows.len(),
            filters: filters_json,
            timestamp,
        },
    )
    .await
    .is_err()
    {
        return error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "audit_export_record_failed",
        );
    }

    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_sensitive_metadata_keys_recursively() {
        let metadata = sanitized_metadata(
            r#"{"user_id":7,"auth":{"access_token":"secret","role":"admin"},"cookie_value":"x","count":2}"#,
        );
        assert_eq!(metadata["user_id"], 7);
        assert_eq!(metadata["auth"]["role"], "admin");
        assert!(metadata["auth"].get("access_token").is_none());
        assert!(metadata.get("cookie_value").is_none());
        assert_eq!(metadata["count"], 2);
    }

    #[test]
    fn audit_filter_date_span_is_bounded_and_cursor_is_paired() {
        let invalid_pair = AuditQuery {
            from: Some(0),
            ..AuditQuery::default()
        };
        assert_eq!(
            validate_query(invalid_pair, 200).unwrap_err(),
            "invalid_audit_time_range"
        );

        let invalid_range = AuditQuery {
            from: Some(0),
            to: Some(MAX_AUDIT_RANGE_MS + 1),
            ..AuditQuery::default()
        };
        assert_eq!(
            validate_query(invalid_range, 200).unwrap_err(),
            "invalid_audit_time_range"
        );

        let invalid_cursor = AuditQuery {
            cursor_created_at: Some(100),
            ..AuditQuery::default()
        };
        assert_eq!(
            validate_query(invalid_cursor, 200).unwrap_err(),
            "invalid_audit_cursor"
        );
    }

    #[test]
    fn account_updated_is_a_supported_audit_action_filter() {
        let query = AuditQuery {
            action: Some("account.updated".to_owned()),
            ..AuditQuery::default()
        };
        let (filters, limit) = validate_query(query, 200)
            .expect("account.updated must be available as an audit action filter");
        assert_eq!(filters.action.as_deref(), Some("account.updated"));
        assert_eq!(limit, 200);
    }

    #[test]
    fn every_persisted_audit_action_can_be_used_as_a_filter() {
        let persisted_actions = [
            "account.created",
            "account.updated",
            "account.disabled",
            "account.enabled",
            "account.archived",
            "password.reset",
            "password.changed",
            "session.created",
            "session.revoked",
            "role.granted",
            "role.revoked",
            "team.created",
            "team.updated",
            "team.archived",
            "team.restored",
            "team.member_added",
            "team.member_removed",
            "project.created",
            "project.updated",
            "project.archived",
            "project.restored",
            "project.member_added",
            "project.member_removed",
            "task.created",
            "task.updated",
            "task.status_changed",
            "task.progress_updated",
            "audit.exported",
        ];

        for action in persisted_actions {
            let query = AuditQuery {
                action: Some(action.to_owned()),
                ..AuditQuery::default()
            };
            let (filters, _) = validate_query(query, 200)
                .unwrap_or_else(|error| panic!("审计动作 {action} 必须可筛选：{error}"));
            assert_eq!(filters.action.as_deref(), Some(action));
        }
    }

    #[test]
    fn formats_epoch_milliseconds_as_utc_iso8601() {
        assert_eq!(format_utc_millis(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            format_utc_millis(1_704_067_200_123),
            "2024-01-01T00:00:00.123Z"
        );
    }
}
