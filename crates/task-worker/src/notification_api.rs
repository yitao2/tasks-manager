use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, query_params, route},
};
use web_time::{SystemTime, UNIX_EPOCH};
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use crate::identity_repository::authenticate_current_session;
use teamwork_identity_domain::SessionPurpose;

#[query_params(error = bad_request)]
struct NotificationListQuery {
    cursor_created_at: Option<i64>,
    cursor_id: Option<i64>,
    limit: Option<u32>,
}

/// 站内通知记录。
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct NotificationView {
    /// 通知 ID。
    pub id: i64,
    /// 触发通知的操作者 ID。
    pub actor_id: i64,
    /// 关联任务 ID。
    pub task_id: i64,
    /// 关联任务事件 ID。
    pub event_id: i64,
    /// 稳定通知类型。
    pub notification_type: String,
    /// 已读时间；未读时为空。
    pub read_at: Option<i64>,
    /// 创建时间。
    pub created_at: i64,
}

/// 通知列表下一页游标。
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct NotificationCursor {
    /// 通知创建时间。
    pub created_at: i64,
    /// 通知 ID，用于同一时间戳下稳定排序。
    pub id: i64,
}

/// 通知列表响应。
#[derive(Debug, Serialize)]
pub struct NotificationListResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 当前页通知。
    pub notifications: Vec<NotificationView>,
    /// 存在下一页时返回的游标。
    pub next_cursor: Option<NotificationCursor>,
}

#[derive(Deserialize)]
struct NotificationRow {
    id: i64,
    actor_id: i64,
    task_id: i64,
    event_id: i64,
    notification_type: String,
    read_at: Option<i64>,
    created_at: i64,
}

impl From<NotificationRow> for NotificationView {
    fn from(row: NotificationRow) -> Self {
        Self {
            id: row.id,
            actor_id: row.actor_id,
            task_id: row.task_id,
            event_id: row.event_id,
            notification_type: row.notification_type,
            read_at: row.read_at,
            created_at: row.created_at,
        }
    }
}

/// 未读通知数量响应。
#[derive(Debug, Serialize)]
pub struct NotificationUnreadCountResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 当前用户未读数量。
    pub unread_count: i64,
}

#[derive(Deserialize)]
struct UnreadCountRow {
    unread_count: i64,
}

/// 单条通知已读操作请求。
#[derive(Deserialize)]
pub struct MarkNotificationReadBody {
    /// 通知 ID。
    pub notification_id: i64,
}

/// 通知已读操作响应。
#[derive(Debug, Serialize)]
pub struct NotificationReadResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 本次是否实际更新了记录；false 也可能表示已读或不属于当前用户。
    pub updated: bool,
}

/// 全部通知已读响应。
#[derive(Debug, Serialize)]
pub struct NotificationReadAllResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 本次标记为已读的数量。
    pub updated_count: u64,
}

fn now_ms() -> i64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    i64::try_from(millis).unwrap_or(i64::MAX)
}

fn optional_text(value: Option<&str>) -> D1Type<'_> {
    match value {
        Some(value) => D1Type::Text(value),
        None => D1Type::Null,
    }
}

fn list_error(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<NotificationListResponse>) {
    (
        status,
        Json(NotificationListResponse {
            ok: false,
            error: Some(error),
            notifications: Vec::new(),
            next_cursor: None,
        }),
    )
}

/// 查询当前登录用户的站内通知，使用 created_at/id 复合游标分页。
#[route(GET "/api/notifications")]
pub async fn list_notifications(
    cx: &Cx,
) -> Result<(StatusCode, Json<NotificationListResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => return Ok(list_error(StatusCode::UNAUTHORIZED, "unauthenticated")),
        Err(_) => {
            return Ok(list_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let query = query_params::<NotificationListQuery>(cx)?;
    if query.cursor_created_at.is_some_and(|value| value < 0)
        || query.cursor_id.is_some_and(|value| value <= 0)
        || query.cursor_created_at.is_some() != query.cursor_id.is_some()
        || query.limit.is_some_and(|value| !(1..=100).contains(&value))
    {
        return Ok(list_error(
            StatusCode::BAD_REQUEST,
            "invalid_notification_query",
        ));
    }

    let recipient_value = session.user_id.to_string();
    let recipient = D1Type::Text(recipient_value.as_str());
    let cursor_created_value = query.cursor_created_at.map(|value| value.to_string());
    let cursor_created = optional_text(cursor_created_value.as_deref());
    let cursor_id_value = query.cursor_id.map(|value| value.to_string());
    let cursor_id = optional_text(cursor_id_value.as_deref());
    let page_size = usize::try_from(query.limit.unwrap_or(20)).unwrap_or(20);
    let limit = D1Type::Integer(i32::try_from(page_size + 1).unwrap_or(101));

    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(list_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "notification_service_unavailable",
            ));
        }
    };
    let statement = match db
        .prepare(include_str!(
            "../../task-domain/queries/notification_list.sql"
        ))
        .bind_refs([
            &recipient,
            &cursor_created,
            &cursor_created,
            &cursor_created,
            &cursor_id,
            &limit,
        ]) {
        Ok(statement) => statement,
        Err(_) => {
            return Ok(list_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "notification_service_unavailable",
            ));
        }
    };
    let result = match statement.all().into_send().await {
        Ok(result) => result,
        Err(_) => {
            return Ok(list_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "notification_service_unavailable",
            ));
        }
    };
    let mut notifications = match result.results::<NotificationRow>() {
        Ok(rows) => rows
            .into_iter()
            .map(NotificationView::from)
            .collect::<Vec<_>>(),
        Err(_) => {
            return Ok(list_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "notification_service_unavailable",
            ));
        }
    };
    let has_more = notifications.len() > page_size;
    if has_more {
        notifications.truncate(page_size);
    }
    let next_cursor = has_more
        .then(|| notifications.last())
        .flatten()
        .map(|notification| NotificationCursor {
            created_at: notification.created_at,
            id: notification.id,
        });
    Ok((
        StatusCode::OK,
        Json(NotificationListResponse {
            ok: true,
            error: None,
            notifications,
            next_cursor,
        }),
    ))
}

/// 查询当前登录用户的未读通知数量。
#[route(GET "/api/notifications/unread-count")]
pub async fn unread_notification_count(
    cx: &Cx,
) -> Result<(StatusCode, Json<NotificationUnreadCountResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok((
                StatusCode::UNAUTHORIZED,
                Json(NotificationUnreadCountResponse {
                    ok: false,
                    error: Some("unauthenticated"),
                    unread_count: 0,
                }),
            ));
        }
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(NotificationUnreadCountResponse {
                    ok: false,
                    error: Some("authentication_unavailable"),
                    unread_count: 0,
                }),
            ));
        }
    };
    let recipient_value = session.user_id.to_string();
    let recipient = D1Type::Text(recipient_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(NotificationUnreadCountResponse {
                    ok: false,
                    error: Some("notification_service_unavailable"),
                    unread_count: 0,
                }),
            ));
        }
    };
    let result = db
        .prepare(include_str!(
            "../../task-domain/queries/notification_unread_count.sql"
        ))
        .bind_refs([&recipient]);
    let statement = match result {
        Ok(statement) => statement,
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(NotificationUnreadCountResponse {
                    ok: false,
                    error: Some("notification_service_unavailable"),
                    unread_count: 0,
                }),
            ));
        }
    };
    let row = match statement
        .first::<UnreadCountRow>(None)
        .into_send()
        .await
    {
        Ok(Some(row)) => row,
        _ => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(NotificationUnreadCountResponse {
                    ok: false,
                    error: Some("notification_service_unavailable"),
                    unread_count: 0,
                }),
            ));
        }
    };
    Ok((
        StatusCode::OK,
        Json(NotificationUnreadCountResponse {
            ok: true,
            error: None,
            unread_count: row.unread_count,
        }),
    ))
}

/// 将当前登录用户的一条通知标记为已读。
#[route(POST "/api/notifications/read")]
pub async fn mark_notification_read(
    cx: &Cx,
    Json(input): Json<MarkNotificationReadBody>,
) -> Result<(StatusCode, Json<NotificationReadResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok((
                StatusCode::UNAUTHORIZED,
                Json(NotificationReadResponse {
                    ok: false,
                    error: Some("unauthenticated"),
                    updated: false,
                }),
            ));
        }
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(NotificationReadResponse {
                    ok: false,
                    error: Some("authentication_unavailable"),
                    updated: false,
                }),
            ));
        }
    };
    if input.notification_id <= 0 {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(NotificationReadResponse {
                ok: false,
                error: Some("invalid_notification_id"),
                updated: false,
            }),
        ));
    }
    let now_value = now_ms().to_string();
    let notification_value = input.notification_id.to_string();
    let recipient_value = session.user_id.to_string();
    let now = D1Type::Text(now_value.as_str());
    let notification_id = D1Type::Text(notification_value.as_str());
    let recipient = D1Type::Text(recipient_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(NotificationReadResponse {
                    ok: false,
                    error: Some("notification_service_unavailable"),
                    updated: false,
                }),
            ));
        }
    };
    let statement = match db
        .prepare(include_str!(
            "../../task-domain/queries/notification_mark_read.sql"
        ))
        .bind_refs([&now, &notification_id, &recipient])
    {
        Ok(statement) => statement,
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(NotificationReadResponse {
                    ok: false,
                    error: Some("notification_service_unavailable"),
                    updated: false,
                }),
            ));
        }
    };
    let results = match db.batch(vec![statement]).into_send().await {
        Ok(results) if results.len() == 1 && results[0].success() => results,
        _ => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(NotificationReadResponse {
                    ok: false,
                    error: Some("notification_service_unavailable"),
                    updated: false,
                }),
            ));
        }
    };
    let updated = results[0]
        .meta()
        .ok()
        .flatten()
        .and_then(|meta| meta.changes)
        .unwrap_or_default()
        > 0;
    Ok((
        StatusCode::OK,
        Json(NotificationReadResponse {
            ok: true,
            error: None,
            updated,
        }),
    ))
}

/// 将当前登录用户的全部未读通知标记为已读。
#[route(POST "/api/notifications/read-all")]
pub async fn mark_all_notifications_read(
    cx: &Cx,
) -> Result<(StatusCode, Json<NotificationReadAllResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok((
                StatusCode::UNAUTHORIZED,
                Json(NotificationReadAllResponse {
                    ok: false,
                    error: Some("unauthenticated"),
                    updated_count: 0,
                }),
            ));
        }
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(NotificationReadAllResponse {
                    ok: false,
                    error: Some("authentication_unavailable"),
                    updated_count: 0,
                }),
            ));
        }
    };
    let now_value = now_ms().to_string();
    let recipient_value = session.user_id.to_string();
    let now = D1Type::Text(now_value.as_str());
    let recipient = D1Type::Text(recipient_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(NotificationReadAllResponse {
                    ok: false,
                    error: Some("notification_service_unavailable"),
                    updated_count: 0,
                }),
            ));
        }
    };
    let statement = match db
        .prepare(include_str!(
            "../../task-domain/queries/notification_read_all.sql"
        ))
        .bind_refs([&now, &recipient])
    {
        Ok(statement) => statement,
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(NotificationReadAllResponse {
                    ok: false,
                    error: Some("notification_service_unavailable"),
                    updated_count: 0,
                }),
            ));
        }
    };
    let results = match db.batch(vec![statement]).into_send().await {
        Ok(results) if results.len() == 1 && results[0].success() => results,
        _ => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(NotificationReadAllResponse {
                    ok: false,
                    error: Some("notification_service_unavailable"),
                    updated_count: 0,
                }),
            ));
        }
    };
    let updated_count = results[0]
        .meta()
        .ok()
        .flatten()
        .and_then(|meta| meta.changes)
        .unwrap_or_default();
    Ok((
        StatusCode::OK,
        Json(NotificationReadAllResponse {
            ok: true,
            error: None,
            updated_count,
        }),
    ))
}
