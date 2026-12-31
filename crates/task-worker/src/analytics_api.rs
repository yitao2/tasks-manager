use serde::{Deserialize, Serialize};
use serde_json::json;
use teamwork_task_domain::analytics_time::{AnalyticsWindowError, BusinessWindow};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, query_params, raw_path_params, response::Response, route},
};
use worker::{
    d1::{D1Result, D1Type},
    send::{IntoSendFuture, SendWrapper},
};

use crate::identity_repository::authenticate_current_session;
use teamwork_identity_domain::SessionPurpose;

use super::{
    audit_api::{
        ExportAuditEvent, csv_response, error_response, format_utc_millis, now_ms,
        record_export_event,
    },
    csv::{CsvError, CsvValue, MAX_EXPORT_ROWS, encode_csv},
};

/// 记录统计查询的 D1 执行元数据，便于容量分析；不记录用户 ID、Scope ID 或查询参数。
fn log_d1_query_meta(query_key: &'static str, result: &D1Result) {
    match result.meta() {
        Ok(Some(meta)) => worker::console_log!(
            "d1_analytics query={} duration_ms={} rows_read={} rows_written={}",
            query_key,
            meta.duration.unwrap_or_default(),
            meta.rows_read.unwrap_or_default(),
            meta.rows_written.unwrap_or_default()
        ),
        Ok(None) => worker::console_warn!("d1_analytics query={} meta_missing=true", query_key),
        Err(_) => worker::console_warn!("d1_analytics query={} meta_error=true", query_key),
    }
}

/// 从当前显式路由中读取并校验正整数路径参数。
fn path_id(cx: &Cx, name: &str) -> Option<i64> {
    raw_path_params(cx).find_map(|(parameter, value)| {
        (parameter == name)
            .then(|| value.as_str().parse::<i64>().ok())
            .flatten()
    })
}

/// 个人工作台任务统计。
#[derive(Debug, Serialize)]
pub struct PersonalTaskSummary {
    /// 当前用户可见且负责或参与的任务总数。
    pub total_task_count: i64,
    /// 待处理任务数。
    pub todo_count: i64,
    /// 进行中任务数。
    pub in_progress_count: i64,
    /// 阻塞任务数。
    pub blocked_count: i64,
    /// 待验收任务数。
    pub review_count: i64,
    /// 当前已完成任务数。
    pub done_count: i64,
}

/// 个人工作台统计 API 响应。
#[derive(Serialize)]
pub struct PersonalAnalyticsResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 个人任务统计。
    pub summary: Option<PersonalTaskSummary>,
}

#[derive(Deserialize)]
struct PersonalTaskSummaryRow {
    total_task_count: i64,
    todo_count: i64,
    in_progress_count: i64,
    blocked_count: i64,
    review_count: i64,
    done_count: i64,
}

/// 团队成员当前工作量。
#[derive(Debug, Serialize)]
pub struct TeamMemberWorkload {
    /// 成员用户 ID。
    pub user_id: i64,
    /// 成员显示名称。
    pub display_name: String,
    /// 当前未完成任务数。
    pub active_task_count: i64,
    /// 当前未完成任务的预计工时总分钟数。
    pub estimated_minutes: i64,
    /// 已填写预计工时的未完成任务数。
    pub estimated_task_count: i64,
    /// 待处理任务数。
    pub todo_count: i64,
    /// 进行中任务数。
    pub in_progress_count: i64,
    /// 阻塞任务数。
    pub blocked_count: i64,
    /// 待验收任务数。
    pub review_count: i64,
}

/// 团队工作量统计 API 响应。
#[derive(Serialize)]
pub struct TeamWorkloadResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 授权团队内的成员工作量。
    pub members: Vec<TeamMemberWorkload>,
}

#[derive(Deserialize)]
struct TeamMemberWorkloadRow {
    user_id: i64,
    display_name: String,
    active_task_count: i64,
    estimated_minutes: i64,
    estimated_task_count: i64,
    todo_count: i64,
    in_progress_count: i64,
    blocked_count: i64,
    review_count: i64,
}

/// 项目当前进度统计。
#[derive(Debug, Serialize)]
pub struct ProjectProgressSummary {
    /// 项目 ID。
    pub project_id: i64,
    /// 有效任务数，不包含已取消和已归档任务。
    pub active_task_count: i64,
    /// 当前已完成任务数。
    pub completed_task_count: i64,
    /// 已取消任务数。
    pub cancelled_task_count: i64,
    /// 已填写预计工时的有效任务数。
    pub estimated_task_count: i64,
    /// 有效任务预计工时总分钟数。
    pub estimated_minutes_total: i64,
    /// 任务数量口径的完成比例；无有效任务时为空。
    pub task_completion_percent: Option<f64>,
    /// 预计工时覆盖率；无有效任务时为空。
    pub estimate_coverage_percent: Option<f64>,
    /// 工时加权进度；没有有效预计工时时为空。
    pub weighted_progress_percent: Option<f64>,
    /// 是否存在未填写预计工时的有效任务。
    pub is_partial_estimate: bool,
}

/// 项目进度统计 API 响应。
#[derive(Serialize)]
pub struct ProjectProgressResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 项目进度统计。
    pub summary: Option<ProjectProgressSummary>,
}

#[derive(Deserialize)]
struct ProjectProgressRow {
    project_id: i64,
    active_task_count: i64,
    completed_task_count: i64,
    cancelled_task_count: i64,
    estimated_task_count: i64,
    estimated_minutes_total: i64,
    weighted_progress_numerator: i64,
}

#[derive(Deserialize)]
struct UserDisplayNameRow {
    display_name: String,
}

#[derive(Deserialize)]
struct TeamMemberWorkloadExportRow {
    team_id: i64,
    team_name: String,
    user_id: i64,
    display_name: String,
    active_task_count: i64,
    estimated_minutes: i64,
    estimated_task_count: i64,
    todo_count: i64,
    in_progress_count: i64,
    blocked_count: i64,
    review_count: i64,
}

#[derive(Deserialize)]
struct ProjectProgressExportRow {
    project_id: i64,
    project_name: String,
    team_id: i64,
    team_name: String,
    active_task_count: i64,
    completed_task_count: i64,
    cancelled_task_count: i64,
    estimated_task_count: i64,
    estimated_minutes_total: i64,
    weighted_progress_numerator: i64,
}

/// 将工时加权进度分子转换成百分比；没有分母时保留空值。
fn calculate_weighted_progress_percent(numerator: i64, denominator: i64) -> Option<f64> {
    (denominator > 0).then_some(numerator as f64 / denominator as f64 * 100.0)
}

/// 查询当前登录用户负责或参与且有权读取的任务状态汇总。
#[route(GET "/api/analytics/personal")]
pub async fn personal_task_analytics(
    cx: &Cx,
) -> Result<(StatusCode, Json<PersonalAnalyticsResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok((
                StatusCode::UNAUTHORIZED,
                Json(PersonalAnalyticsResponse {
                    ok: false,
                    error: Some("unauthenticated"),
                    summary: None,
                }),
            ));
        }
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(PersonalAnalyticsResponse {
                    ok: false,
                    error: Some("authentication_unavailable"),
                    summary: None,
                }),
            ));
        }
    };
    let actor_value = session.user_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(PersonalAnalyticsResponse {
                    ok: false,
                    error: Some("analytics_service_unavailable"),
                    summary: None,
                }),
            ));
        }
    };
    let row = db
        .prepare(include_str!(
            "../../task-domain/queries/personal_task_summary.sql"
        ))
        .bind_refs([&actor])
        .map_err(|_| topcoat::Error::msg("个人统计查询准备失败"))?
        .first::<PersonalTaskSummaryRow>(None)
        .into_send()
        .await
        .map_err(|_| topcoat::Error::msg("个人统计查询失败"))?;
    let Some(row) = row else {
        return Ok((
            StatusCode::SERVICE_UNAVAILABLE,
            Json(PersonalAnalyticsResponse {
                ok: false,
                error: Some("analytics_service_unavailable"),
                summary: None,
            }),
        ));
    };
    Ok((
        StatusCode::OK,
        Json(PersonalAnalyticsResponse {
            ok: true,
            error: None,
            summary: Some(PersonalTaskSummary {
                total_task_count: row.total_task_count,
                todo_count: row.todo_count,
                in_progress_count: row.in_progress_count,
                blocked_count: row.blocked_count,
                review_count: row.review_count,
                done_count: row.done_count,
            }),
        }),
    ))
}

/// 查询当前用户有权读取团队的成员工作量；team_id 由 SQL scope 约束。
#[route(GET "/api/teams/{team_id}/analytics/workload")]
pub async fn team_workload_analytics(cx: &Cx) -> Result<(StatusCode, Json<TeamWorkloadResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok((
                StatusCode::UNAUTHORIZED,
                Json(TeamWorkloadResponse {
                    ok: false,
                    error: Some("unauthenticated"),
                    members: Vec::new(),
                }),
            ));
        }
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(TeamWorkloadResponse {
                    ok: false,
                    error: Some("authentication_unavailable"),
                    members: Vec::new(),
                }),
            ));
        }
    };
    let team_id = match path_id(cx, "team_id") {
        Some(value) if value > 0 => value,
        _ => {
            return Ok((
                StatusCode::BAD_REQUEST,
                Json(TeamWorkloadResponse {
                    ok: false,
                    error: Some("invalid_team_id"),
                    members: Vec::new(),
                }),
            ));
        }
    };
    let actor_value = session.user_id.to_string();
    let team_value = team_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let team = D1Type::Text(team_value.as_str());
    let unlimited = D1Type::Null;
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(TeamWorkloadResponse {
                    ok: false,
                    error: Some("analytics_service_unavailable"),
                    members: Vec::new(),
                }),
            ));
        }
    };
    let result = db
        .prepare(include_str!(
            "../../task-domain/queries/team_member_workload.sql"
        ))
        .bind_refs([&actor, &team, &unlimited])
        .map_err(|_| topcoat::Error::msg("团队工作量查询准备失败"))?
        .all()
        .into_send()
        .await
        .map_err(|_| topcoat::Error::msg("团队工作量查询失败"))?;
    let members = result
        .results::<TeamMemberWorkloadRow>()
        .map_err(|_| topcoat::Error::msg("团队工作量结果解析失败"))?;
    Ok((
        StatusCode::OK,
        Json(TeamWorkloadResponse {
            ok: true,
            error: None,
            members: members
                .into_iter()
                .map(|row| TeamMemberWorkload {
                    user_id: row.user_id,
                    display_name: row.display_name,
                    active_task_count: row.active_task_count,
                    estimated_minutes: row.estimated_minutes,
                    estimated_task_count: row.estimated_task_count,
                    todo_count: row.todo_count,
                    in_progress_count: row.in_progress_count,
                    blocked_count: row.blocked_count,
                    review_count: row.review_count,
                })
                .collect(),
        }),
    ))
}

/// 查询当前用户有权读取项目的任务数量、工时覆盖率和工时加权进度。
#[route(GET "/api/projects/{project_id}/analytics/progress")]
pub async fn project_progress_analytics(
    cx: &Cx,
) -> Result<(StatusCode, Json<ProjectProgressResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok((
                StatusCode::UNAUTHORIZED,
                Json(ProjectProgressResponse {
                    ok: false,
                    error: Some("unauthenticated"),
                    summary: None,
                }),
            ));
        }
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(ProjectProgressResponse {
                    ok: false,
                    error: Some("authentication_unavailable"),
                    summary: None,
                }),
            ));
        }
    };
    let project_id = match path_id(cx, "project_id") {
        Some(value) if value > 0 => value,
        _ => {
            return Ok((
                StatusCode::BAD_REQUEST,
                Json(ProjectProgressResponse {
                    ok: false,
                    error: Some("invalid_project_id"),
                    summary: None,
                }),
            ));
        }
    };
    let actor_value = session.user_id.to_string();
    let project_value = project_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let project = D1Type::Text(project_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(ProjectProgressResponse {
                    ok: false,
                    error: Some("analytics_service_unavailable"),
                    summary: None,
                }),
            ));
        }
    };
    let row = db
        .prepare(include_str!(
            "../../task-domain/queries/project_progress.sql"
        ))
        .bind_refs([&actor, &project])
        .map_err(|_| topcoat::Error::msg("项目进度查询准备失败"))?
        .first::<ProjectProgressRow>(None)
        .into_send()
        .await
        .map_err(|_| topcoat::Error::msg("项目进度查询失败"))?;
    let Some(row) = row else {
        return Ok((
            StatusCode::FORBIDDEN,
            Json(ProjectProgressResponse {
                ok: false,
                error: Some("permission_denied"),
                summary: None,
            }),
        ));
    };
    let task_completion_percent = (row.active_task_count > 0)
        .then_some(row.completed_task_count as f64 / row.active_task_count as f64 * 100.0);
    let estimate_coverage_percent = (row.active_task_count > 0)
        .then_some(row.estimated_task_count as f64 / row.active_task_count as f64 * 100.0);
    let weighted_progress_percent = calculate_weighted_progress_percent(
        row.weighted_progress_numerator,
        row.estimated_minutes_total,
    );
    let is_partial_estimate = row.active_task_count > row.estimated_task_count;
    Ok((
        StatusCode::OK,
        Json(ProjectProgressResponse {
            ok: true,
            error: None,
            summary: Some(ProjectProgressSummary {
                project_id: row.project_id,
                active_task_count: row.active_task_count,
                completed_task_count: row.completed_task_count,
                cancelled_task_count: row.cancelled_task_count,
                estimated_task_count: row.estimated_task_count,
                estimated_minutes_total: row.estimated_minutes_total,
                task_completion_percent,
                estimate_coverage_percent,
                weighted_progress_percent,
                is_partial_estimate,
            }),
        }),
    ))
}

fn csv_failure(status: StatusCode, error: &'static str) -> Result<Response> {
    error_response(status, error)
}

fn percentage_csv_value(value: Option<f64>) -> CsvValue {
    value
        .map(|value| CsvValue::Number(format!("{value:.2}")))
        .unwrap_or(CsvValue::Empty)
}

/// 导出当前登录用户本人可见任务的个人状态统计。
#[route(GET "/api/analytics/personal.csv")]
pub async fn export_personal_analytics_csv(cx: &Cx) -> Result<Response> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => return csv_failure(StatusCode::UNAUTHORIZED, "unauthenticated"),
        Err(_) => {
            return csv_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            );
        }
    };

    let actor_value = session.user_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return csv_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "analytics_service_unavailable",
            );
        }
    };
    let summary = match db
        .prepare(include_str!(
            "../../task-domain/queries/personal_task_summary.sql"
        ))
        .bind_refs([&actor])
    {
        Ok(statement) => match statement
            .first::<PersonalTaskSummaryRow>(None)
            .into_send()
            .await
        {
            Ok(Some(row)) => row,
            _ => {
                return csv_failure(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "analytics_service_unavailable",
                );
            }
        },
        Err(_) => {
            return csv_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "analytics_service_unavailable",
            );
        }
    };
    let user = match db
        .prepare("SELECT display_name FROM users WHERE id = ?1 AND status = 'active'")
        .bind_refs([&actor])
    {
        Ok(statement) => match statement
            .first::<UserDisplayNameRow>(None)
            .into_send()
            .await
        {
            Ok(Some(row)) => row,
            _ => {
                return csv_failure(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "analytics_service_unavailable",
                );
            }
        },
        Err(_) => {
            return csv_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "analytics_service_unavailable",
            );
        }
    };

    let timestamp = now_ms();
    let generated_at = format_utc_millis(timestamp);
    let headers = [
        "user_id",
        "display_name",
        "generated_at",
        "total_task_count",
        "todo_count",
        "in_progress_count",
        "blocked_count",
        "review_count",
        "done_count",
    ];
    let rows = vec![vec![
        CsvValue::Number(session.user_id.to_string()),
        CsvValue::Text(user.display_name),
        CsvValue::Text(generated_at),
        CsvValue::Number(summary.total_task_count.to_string()),
        CsvValue::Number(summary.todo_count.to_string()),
        CsvValue::Number(summary.in_progress_count.to_string()),
        CsvValue::Number(summary.blocked_count.to_string()),
        CsvValue::Number(summary.review_count.to_string()),
        CsvValue::Number(summary.done_count.to_string()),
    ]];
    let bytes = match encode_csv(&headers, &rows) {
        Ok(bytes) => bytes,
        Err(CsvError::TooManyRows | CsvError::TooLarge) => {
            return csv_failure(StatusCode::PAYLOAD_TOO_LARGE, "export_too_large");
        }
        Err(CsvError::ColumnCountMismatch) => {
            return csv_failure(StatusCode::INTERNAL_SERVER_ERROR, "csv_encoding_failed");
        }
    };
    let response = csv_response(&format!("personal-task-summary-{timestamp}.csv"), bytes)?;
    if record_export_event(
        cx,
        ExportAuditEvent {
            actor_id: session.user_id,
            export_type: "personal_analytics",
            scope_type: "user",
            scope_id: session.user_id,
            record_count: 1,
            filters: json!({}),
            timestamp,
        },
    )
    .await
    .is_err()
    {
        return csv_failure(
            StatusCode::SERVICE_UNAVAILABLE,
            "audit_export_record_failed",
        );
    }
    Ok(response)
}

/// 导出与团队工作量 JSON API 完全相同 Scope 的成员统计。
#[route(GET "/api/teams/{team_id}/analytics/workload.csv")]
pub async fn export_team_workload_csv(cx: &Cx) -> Result<Response> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => return csv_failure(StatusCode::UNAUTHORIZED, "unauthenticated"),
        Err(_) => {
            return csv_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            );
        }
    };
    let team_id = match path_id(cx, "team_id") {
        Some(value) if value > 0 => value,
        _ => return csv_failure(StatusCode::BAD_REQUEST, "invalid_team_id"),
    };

    let actor_value = session.user_id.to_string();
    let team_value = team_id.to_string();
    let limit_value = (MAX_EXPORT_ROWS + 1).to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let team = D1Type::Text(team_value.as_str());
    let limit = D1Type::Text(limit_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return csv_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "analytics_service_unavailable",
            );
        }
    };
    let result = match db
        .prepare(include_str!(
            "../../task-domain/queries/team_member_workload.sql"
        ))
        .bind_refs([&actor, &team, &limit])
    {
        Ok(statement) => statement.all().into_send().await,
        Err(_) => {
            return csv_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "analytics_service_unavailable",
            );
        }
    };
    let rows = match result {
        Ok(result) => match result.results::<TeamMemberWorkloadExportRow>() {
            Ok(rows) => rows,
            Err(_) => {
                return csv_failure(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "analytics_service_unavailable",
                );
            }
        },
        Err(_) => {
            return csv_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "analytics_service_unavailable",
            );
        }
    };
    if rows.len() > MAX_EXPORT_ROWS {
        return csv_failure(StatusCode::PAYLOAD_TOO_LARGE, "export_too_large");
    }

    let timestamp = now_ms();
    let generated_at = format_utc_millis(timestamp);
    let headers = [
        "team_id",
        "team_name",
        "user_id",
        "display_name",
        "generated_at",
        "active_task_count",
        "estimated_minutes",
        "estimated_task_count",
        "todo_count",
        "in_progress_count",
        "blocked_count",
        "review_count",
    ];
    let csv_rows = rows
        .iter()
        .map(|row| {
            vec![
                CsvValue::Number(row.team_id.to_string()),
                CsvValue::Text(row.team_name.clone()),
                CsvValue::Number(row.user_id.to_string()),
                CsvValue::Text(row.display_name.clone()),
                CsvValue::Text(generated_at.clone()),
                CsvValue::Number(row.active_task_count.to_string()),
                CsvValue::Number(row.estimated_minutes.to_string()),
                CsvValue::Number(row.estimated_task_count.to_string()),
                CsvValue::Number(row.todo_count.to_string()),
                CsvValue::Number(row.in_progress_count.to_string()),
                CsvValue::Number(row.blocked_count.to_string()),
                CsvValue::Number(row.review_count.to_string()),
            ]
        })
        .collect::<Vec<_>>();
    let bytes = match encode_csv(&headers, &csv_rows) {
        Ok(bytes) => bytes,
        Err(CsvError::TooManyRows | CsvError::TooLarge) => {
            return csv_failure(StatusCode::PAYLOAD_TOO_LARGE, "export_too_large");
        }
        Err(CsvError::ColumnCountMismatch) => {
            return csv_failure(StatusCode::INTERNAL_SERVER_ERROR, "csv_encoding_failed");
        }
    };
    let response = csv_response(&format!("team-workload-{team_id}-{timestamp}.csv"), bytes)?;
    if record_export_event(
        cx,
        ExportAuditEvent {
            actor_id: session.user_id,
            export_type: "team_workload",
            scope_type: "team",
            scope_id: team_id,
            record_count: rows.len(),
            filters: json!({"team_id": team_id}),
            timestamp,
        },
    )
    .await
    .is_err()
    {
        return csv_failure(
            StatusCode::SERVICE_UNAVAILABLE,
            "audit_export_record_failed",
        );
    }
    Ok(response)
}

/// 导出与项目进度 JSON API 完全相同 Project/Team Scope 的项目统计。
#[route(GET "/api/projects/{project_id}/analytics/progress.csv")]
pub async fn export_project_progress_csv(cx: &Cx) -> Result<Response> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => return csv_failure(StatusCode::UNAUTHORIZED, "unauthenticated"),
        Err(_) => {
            return csv_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            );
        }
    };
    let project_id = match path_id(cx, "project_id") {
        Some(value) if value > 0 => value,
        _ => return csv_failure(StatusCode::BAD_REQUEST, "invalid_project_id"),
    };

    let actor_value = session.user_id.to_string();
    let project_value = project_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let project = D1Type::Text(project_value.as_str());
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return csv_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "analytics_service_unavailable",
            );
        }
    };
    let row = match db
        .prepare(include_str!(
            "../../task-domain/queries/project_progress.sql"
        ))
        .bind_refs([&actor, &project])
    {
        Ok(statement) => match statement
            .first::<ProjectProgressExportRow>(None)
            .into_send()
            .await
        {
            Ok(Some(row)) => row,
            Ok(None) => return csv_failure(StatusCode::FORBIDDEN, "permission_denied"),
            Err(_) => {
                return csv_failure(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "analytics_service_unavailable",
                );
            }
        },
        Err(_) => {
            return csv_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "analytics_service_unavailable",
            );
        }
    };

    let task_completion_percent = (row.active_task_count > 0)
        .then_some(row.completed_task_count as f64 / row.active_task_count as f64 * 100.0);
    let estimate_coverage_percent = (row.active_task_count > 0)
        .then_some(row.estimated_task_count as f64 / row.active_task_count as f64 * 100.0);
    let weighted_progress_percent = calculate_weighted_progress_percent(
        row.weighted_progress_numerator,
        row.estimated_minutes_total,
    );
    let timestamp = now_ms();
    let generated_at = format_utc_millis(timestamp);
    let headers = [
        "project_id",
        "project_name",
        "team_id",
        "team_name",
        "generated_at",
        "active_task_count",
        "completed_task_count",
        "cancelled_task_count",
        "estimated_task_count",
        "estimated_minutes_total",
        "task_completion_percent",
        "estimate_coverage_percent",
        "weighted_progress_percent",
        "is_partial_estimate",
    ];
    let csv_rows = vec![vec![
        CsvValue::Number(row.project_id.to_string()),
        CsvValue::Text(row.project_name.clone()),
        CsvValue::Number(row.team_id.to_string()),
        CsvValue::Text(row.team_name.clone()),
        CsvValue::Text(generated_at),
        CsvValue::Number(row.active_task_count.to_string()),
        CsvValue::Number(row.completed_task_count.to_string()),
        CsvValue::Number(row.cancelled_task_count.to_string()),
        CsvValue::Number(row.estimated_task_count.to_string()),
        CsvValue::Number(row.estimated_minutes_total.to_string()),
        percentage_csv_value(task_completion_percent),
        percentage_csv_value(estimate_coverage_percent),
        percentage_csv_value(weighted_progress_percent),
        CsvValue::Boolean(row.active_task_count > row.estimated_task_count),
    ]];
    let bytes = match encode_csv(&headers, &csv_rows) {
        Ok(bytes) => bytes,
        Err(CsvError::TooManyRows | CsvError::TooLarge) => {
            return csv_failure(StatusCode::PAYLOAD_TOO_LARGE, "export_too_large");
        }
        Err(CsvError::ColumnCountMismatch) => {
            return csv_failure(StatusCode::INTERNAL_SERVER_ERROR, "csv_encoding_failed");
        }
    };
    let response = csv_response(
        &format!("project-progress-{project_id}-{timestamp}.csv"),
        bytes,
    )?;
    if record_export_event(
        cx,
        ExportAuditEvent {
            actor_id: session.user_id,
            export_type: "project_progress",
            scope_type: "project",
            scope_id: project_id,
            record_count: 1,
            filters: json!({"project_id": project_id}),
            timestamp,
        },
    )
    .await
    .is_err()
    {
        return csv_failure(
            StatusCode::SERVICE_UNAVAILABLE,
            "audit_export_record_failed",
        );
    }
    Ok(response)
}

/// 个人时间窗口统计查询参数。
#[derive(Clone, Default)]
#[query_params(error = bad_request)]
struct PersonalTemporalAnalyticsQuery {
    /// 包含的开始业务日期（YYYY-MM-DD）。
    start_date: Option<String>,
    /// 包含的结束业务日期（YYYY-MM-DD）。
    end_date: Option<String>,
    /// 快捷窗口，只允许 7、30 或 90 个上海自然日。
    days: Option<u16>,
    /// 趋势粒度：day、week 或 month；默认 day。
    granularity: Option<String>,
}

/// 个人时间统计窗口元数据。
#[derive(Debug, Serialize)]
pub struct AnalyticsWindowView {
    /// 包含的开始上海自然日期。
    pub start_date: String,
    /// 包含的结束上海自然日期。
    pub end_date: String,
    /// 开始上海当地零点对应的 UTC Unix 毫秒。
    pub start_at_ms: i64,
    /// 排他结束边界对应的 UTC Unix 毫秒。
    pub end_at_ms_exclusive: i64,
    /// 窗口包含的上海自然日数量。
    pub span_days: u16,
}

/// 个人时间敏感统计结果。
#[derive(Debug, Serialize)]
pub struct PersonalTemporalAnalyticsSummary {
    /// 当前逾期未完成任务数。
    pub overdue_task_count: i64,
    /// 今天起未来三个上海自然日内到期的未完成任务数。
    pub due_soon_task_count: i64,
    /// 逾期 1–3 个上海自然日的未完成任务数。
    pub overdue_1_3_days_count: i64,
    /// 逾期 4–7 个上海自然日的未完成任务数。
    pub overdue_4_7_days_count: i64,
    /// 逾期 8–14 个上海自然日的未完成任务数。
    pub overdue_8_14_days_count: i64,
    /// 逾期 15–30 个上海自然日的未完成任务数。
    pub overdue_15_30_days_count: i64,
    /// 逾期 31 个上海自然日及以上的未完成任务数。
    pub overdue_31_plus_days_count: i64,
    /// 超过 7×24 小时没有更新的未完成任务数。
    pub stale_task_count: i64,
    /// 当前阻塞不足 1 天的任务数。
    pub blocked_under_1_day_count: i64,
    /// 当前阻塞 1–3 天的任务数。
    pub blocked_1_3_days_count: i64,
    /// 当前阻塞 4–7 天的任务数。
    pub blocked_4_7_days_count: i64,
    /// 当前阻塞 8–14 天的任务数。
    pub blocked_8_14_days_count: i64,
    /// 当前阻塞 15 天及以上的任务数。
    pub blocked_15_plus_days_count: i64,
    /// 任务当前状态与最后一条阻塞状态事件不一致的任务数。
    pub blocked_state_event_mismatch_count: i64,
    /// 统计窗口内创建任务数。
    pub created_task_count: i64,
    /// 统计窗口内首次完成任务数。
    pub first_completed_task_count: i64,
    /// 统计窗口内重复完成事件数。
    pub repeated_completed_task_count: i64,
    /// 有原始截止日期的首次完成任务数。
    pub on_time_eligible_count: i64,
    /// 按原始截止日期按时完成任务数。
    pub on_time_completed_count: i64,
    /// 按时完成百分比；无样本时为空。
    pub on_time_completion_percent: Option<f64>,
    /// 统计窗口内累计阻塞时长（毫秒）。
    pub blocked_duration_ms: i64,
}

/// 统计窗口内的新增与首次/重复完成趋势桶。
#[derive(Debug, Serialize)]
pub struct AnalyticsTrendBucket {
    /// 趋势粒度：day、week 或 month。
    pub granularity: String,
    /// 上海自然日、自然周周一或自然月第一天。
    pub bucket_start: String,
    /// 本桶创建任务数。
    pub created_task_count: i64,
    /// 本桶首次完成任务数。
    pub first_completed_task_count: i64,
    /// 本桶重复完成次数。
    pub repeated_completed_task_count: i64,
}

/// 个人/团队/项目时间敏感统计 API 响应。
#[derive(Debug, Serialize)]
pub struct PersonalTemporalAnalyticsResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 稳定错误标识。
    pub error: Option<&'static str>,
    /// 已校验统计窗口。
    pub window: Option<AnalyticsWindowView>,
    /// 时间敏感指标汇总。
    pub summary: Option<PersonalTemporalAnalyticsSummary>,
    /// 按所选上海日历粒度返回趋势，空期也保留零值桶。
    pub trend: Vec<AnalyticsTrendBucket>,
    /// 当前阻塞任务按最近一次进展记录的阻塞原因聚合。
    pub blocked_reason_breakdown: Vec<BlockedReasonBreakdown>,
}

/// 当前阻塞任务的原因分布。
#[derive(Debug, Serialize)]
pub struct BlockedReasonBreakdown {
    /// 最近一次记录的阻塞原因；没有填写时为“未填写”。
    pub reason: String,
    /// 当前处于阻塞状态的任务数。
    pub task_count: i64,
}

#[derive(Deserialize)]
struct BlockedReasonRow {
    reason: String,
    task_count: i64,
}

#[derive(Deserialize)]
struct AnalyticsTrendRow {
    granularity: String,
    bucket_start: String,
    created_task_count: i64,
    first_completed_task_count: i64,
    repeated_completed_task_count: i64,
}

#[derive(Deserialize)]
struct PersonalTemporalMetricsRow {
    overdue_task_count: i64,
    created_task_count: i64,
    first_completed_task_count: i64,
    repeated_completed_task_count: i64,
    on_time_eligible_count: i64,
    on_time_completed_count: i64,
    due_soon_task_count: i64,
    overdue_1_3_days_count: i64,
    overdue_4_7_days_count: i64,
    overdue_8_14_days_count: i64,
    overdue_15_30_days_count: i64,
    overdue_31_plus_days_count: i64,
    stale_task_count: i64,
    blocked_under_1_day_count: i64,
    blocked_1_3_days_count: i64,
    blocked_4_7_days_count: i64,
    blocked_8_14_days_count: i64,
    blocked_15_plus_days_count: i64,
    blocked_state_event_mismatch_count: i64,
}

#[derive(Deserialize)]
struct BlockedDurationAggregateRow {
    /// D1 内按任务配对并裁剪到统计窗口后的阻塞总时长。
    blocked_duration_ms: i64,
    /// 首事件不是 blocked 或相邻事件类型未交替的任务事件数。
    invalid_event_sequence_count: i64,
}

fn personal_temporal_failure(
    status: StatusCode,
    error: &'static str,
) -> (StatusCode, Json<PersonalTemporalAnalyticsResponse>) {
    (
        status,
        Json(PersonalTemporalAnalyticsResponse {
            ok: false,
            error: Some(error),
            window: None,
            summary: None,
            trend: Vec::new(),
            blocked_reason_breakdown: Vec::new(),
        }),
    )
}

/// 解析个人统计窗口；日期范围和快捷天数不能混用。
fn resolve_personal_temporal_window(
    query: &PersonalTemporalAnalyticsQuery,
    now: i64,
) -> std::result::Result<BusinessWindow, AnalyticsWindowError> {
    use teamwork_task_domain::analytics_time::{BusinessDate, DEFAULT_WINDOW_DAYS};

    match (query.start_date.as_deref(), query.end_date.as_deref()) {
        (Some(start), Some(end)) if query.days.is_none() => BusinessWindow::from_inclusive_dates(
            BusinessDate::parse(start)?,
            BusinessDate::parse(end)?,
        ),
        (None, None) => {
            let days = query.days.unwrap_or(DEFAULT_WINDOW_DAYS);
            if !matches!(days, 7 | 30 | 90) {
                return Err(AnalyticsWindowError::InvalidRange);
            }
            BusinessWindow::trailing_days(now, days)
        }
        _ => Err(AnalyticsWindowError::InvalidRange),
    }
}

/// 校验趋势粒度；未知值拒绝请求，避免静默改变时间聚合口径。
fn resolve_analytics_granularity(
    query: &PersonalTemporalAnalyticsQuery,
) -> std::result::Result<&'static str, AnalyticsWindowError> {
    match query.granularity.as_deref().unwrap_or("day") {
        "day" => Ok("day"),
        "week" => Ok("week"),
        "month" => Ok("month"),
        _ => Err(AnalyticsWindowError::InvalidRange),
    }
}

/// 查询个人逾期、完成计数、按时完成率和阻塞时长。
///
/// 趋势支持按日、周、月聚合，周桶以周一为起始日。
/// 统计 SQL 先限制到当前用户可见任务，再按统一上海业务时间窗口聚合。
#[route(GET "/api/analytics/personal/time")]
pub async fn personal_temporal_analytics(
    cx: &Cx,
) -> Result<(StatusCode, Json<PersonalTemporalAnalyticsResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok(personal_temporal_failure(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ));
        }
        Err(_) => {
            return Ok(personal_temporal_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let query = query_params::<PersonalTemporalAnalyticsQuery>(cx)?;
    query_personal_temporal_analytics(cx, session.user_id, query).await
}

/// 执行个人时间敏感统计查询；JSON 与 CSV 路由共用同一窗口解析和 SQL。
/// 查询使用路由已认证的操作者 ID，不再次读取 Session。
async fn query_personal_temporal_analytics(
    cx: &Cx,
    actor_id: i64,
    query: &PersonalTemporalAnalyticsQuery,
) -> Result<(StatusCode, Json<PersonalTemporalAnalyticsResponse>)> {
    let now = now_ms();
    let window = match resolve_personal_temporal_window(query, now) {
        Ok(window) => window,
        Err(_) => {
            return Ok(personal_temporal_failure(
                StatusCode::BAD_REQUEST,
                "invalid_analytics_window",
            ));
        }
    };
    let today = match BusinessWindow::trailing_days(now, 1) {
        Ok(window) => window.end_date.to_iso_string(),
        Err(_) => {
            return Ok(personal_temporal_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "analytics_clock_unavailable",
            ));
        }
    };
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(personal_temporal_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "analytics_service_unavailable",
            ));
        }
    };

    let actor_value = actor_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let today_value = D1Type::Text(today.as_str());
    let start_value = window.start_at_ms.to_string();
    let start = D1Type::Text(start_value.as_str());
    let end_value = window.end_at_ms_exclusive.to_string();
    let end = D1Type::Text(end_value.as_str());
    let now_value = now.to_string();
    let now_param = D1Type::Text(now_value.as_str());

    let granularity = match resolve_analytics_granularity(query) {
        Ok(granularity) => granularity,
        Err(_) => {
            return Ok(personal_temporal_failure(
                StatusCode::BAD_REQUEST,
                "invalid_analytics_granularity",
            ));
        }
    };
    let granularity_value = D1Type::Text(granularity);
    // 当前窗口内的阻塞时长截止到本次查询时刻；历史窗口截止到选择的结束边界。
    let blocked_cutoff = window.end_at_ms_exclusive.min(now).max(window.start_at_ms);
    let cutoff_value = blocked_cutoff.to_string();
    let cutoff = D1Type::Text(cutoff_value.as_str());

    let statements = vec![
        db.prepare(include_str!(
            "../../task-domain/queries/personal_task_time_metrics.sql"
        ))
        .bind_refs([&actor, &today_value, &start, &end, &now_param])
        .map_err(|_| topcoat::Error::msg("个人时间统计查询准备失败"))?,
        db.prepare(include_str!(
            "../../task-domain/queries/personal_task_time_trends.sql"
        ))
        .bind_refs([&actor, &start, &end, &granularity_value])
        .map_err(|_| topcoat::Error::msg("个人时间趋势查询准备失败"))?,
        db.prepare(include_str!(
            "../../task-domain/queries/personal_task_blocked_reasons.sql"
        ))
        .bind_refs([&actor])
        .map_err(|_| topcoat::Error::msg("个人阻塞原因查询准备失败"))?,
        db.prepare(include_str!(
            "../../task-domain/queries/personal_task_blocked_events.sql"
        ))
        .bind_refs([&actor, &start, &cutoff])
        .map_err(|_| topcoat::Error::msg("个人阻塞事件查询准备失败"))?,
    ];
    let mut batch_results = db
        .batch(statements)
        .into_send()
        .await
        .map_err(|_| topcoat::Error::msg("个人时间统计查询批次失败"))?
        .into_iter();

    let metrics_result = batch_results
        .next()
        .ok_or_else(|| topcoat::Error::msg("个人时间统计批次结果缺失"))?;
    log_d1_query_meta("personal.metrics", &metrics_result);
    let metrics = metrics_result
        .results::<PersonalTemporalMetricsRow>()
        .map_err(|_| topcoat::Error::msg("个人时间统计结果解析失败"))?
        .into_iter()
        .next();
    let Some(metrics) = metrics else {
        return Ok(personal_temporal_failure(
            StatusCode::SERVICE_UNAVAILABLE,
            "analytics_service_unavailable",
        ));
    };

    let trend_result = batch_results
        .next()
        .ok_or_else(|| topcoat::Error::msg("个人时间趋势批次结果缺失"))?;
    log_d1_query_meta("personal.trends", &trend_result);
    let trend_rows = trend_result
        .results::<AnalyticsTrendRow>()
        .map_err(|_| topcoat::Error::msg("个人时间趋势结果解析失败"))?;
    let trend = trend_rows
        .into_iter()
        .map(|row| AnalyticsTrendBucket {
            granularity: row.granularity,
            bucket_start: row.bucket_start,
            created_task_count: row.created_task_count,
            first_completed_task_count: row.first_completed_task_count,
            repeated_completed_task_count: row.repeated_completed_task_count,
        })
        .collect();

    let blocked_reason_result = batch_results
        .next()
        .ok_or_else(|| topcoat::Error::msg("个人阻塞原因批次结果缺失"))?;
    log_d1_query_meta("personal.blocked_reasons", &blocked_reason_result);
    let blocked_reason_breakdown = blocked_reason_result
        .results::<BlockedReasonRow>()
        .map_err(|_| topcoat::Error::msg("个人阻塞原因结果解析失败"))?
        .into_iter()
        .map(|row| BlockedReasonBreakdown {
            reason: row.reason,
            task_count: row.task_count,
        })
        .collect();

    let blocked_result = batch_results
        .next()
        .ok_or_else(|| topcoat::Error::msg("个人阻塞事件批次结果缺失"))?;
    log_d1_query_meta("personal.blocked_events", &blocked_result);
    let blocked_aggregate = blocked_result
        .results::<BlockedDurationAggregateRow>()
        .map_err(|_| topcoat::Error::msg("个人阻塞时长聚合结果解析失败"))?
        .into_iter()
        .next()
        .ok_or_else(|| topcoat::Error::msg("个人阻塞时长聚合结果缺失"))?;
    if blocked_aggregate.invalid_event_sequence_count > 0 {
        return Ok(personal_temporal_failure(
            StatusCode::SERVICE_UNAVAILABLE,
            "analytics_data_integrity_error",
        ));
    }
    let blocked_duration_ms = blocked_aggregate.blocked_duration_ms;

    let on_time_completion_percent = (metrics.on_time_eligible_count > 0).then_some({
        metrics.on_time_completed_count as f64 / metrics.on_time_eligible_count as f64 * 100.0
    });
    Ok((
        StatusCode::OK,
        Json(PersonalTemporalAnalyticsResponse {
            ok: true,
            error: None,
            window: Some(AnalyticsWindowView {
                start_date: window.start_date.to_iso_string(),
                end_date: window.end_date.to_iso_string(),
                start_at_ms: window.start_at_ms,
                end_at_ms_exclusive: window.end_at_ms_exclusive,
                span_days: window.span_days,
            }),
            summary: Some(PersonalTemporalAnalyticsSummary {
                overdue_task_count: metrics.overdue_task_count,
                due_soon_task_count: metrics.due_soon_task_count,
                overdue_1_3_days_count: metrics.overdue_1_3_days_count,
                overdue_4_7_days_count: metrics.overdue_4_7_days_count,
                overdue_8_14_days_count: metrics.overdue_8_14_days_count,
                overdue_15_30_days_count: metrics.overdue_15_30_days_count,
                overdue_31_plus_days_count: metrics.overdue_31_plus_days_count,
                stale_task_count: metrics.stale_task_count,
                blocked_under_1_day_count: metrics.blocked_under_1_day_count,
                blocked_1_3_days_count: metrics.blocked_1_3_days_count,
                blocked_4_7_days_count: metrics.blocked_4_7_days_count,
                blocked_8_14_days_count: metrics.blocked_8_14_days_count,
                blocked_15_plus_days_count: metrics.blocked_15_plus_days_count,
                blocked_state_event_mismatch_count: metrics.blocked_state_event_mismatch_count,
                created_task_count: metrics.created_task_count,
                first_completed_task_count: metrics.first_completed_task_count,
                repeated_completed_task_count: metrics.repeated_completed_task_count,
                on_time_eligible_count: metrics.on_time_eligible_count,
                on_time_completed_count: metrics.on_time_completed_count,
                on_time_completion_percent,
                blocked_duration_ms,
            }),
            trend,
            blocked_reason_breakdown,
        }),
    ))
}

#[derive(Deserialize)]
struct ScopedTemporalMetricsRow {
    /// 是否已通过 SQL 校验当前访问范围的成员关系与 RBAC。
    scope_access_count: i64,
    overdue_task_count: i64,
    created_task_count: i64,
    first_completed_task_count: i64,
    repeated_completed_task_count: i64,
    on_time_eligible_count: i64,
    on_time_completed_count: i64,
    due_soon_task_count: i64,
    overdue_1_3_days_count: i64,
    overdue_4_7_days_count: i64,
    overdue_8_14_days_count: i64,
    overdue_15_30_days_count: i64,
    overdue_31_plus_days_count: i64,
    stale_task_count: i64,
    blocked_under_1_day_count: i64,
    blocked_1_3_days_count: i64,
    blocked_4_7_days_count: i64,
    blocked_8_14_days_count: i64,
    blocked_15_plus_days_count: i64,
    blocked_state_event_mismatch_count: i64,
}

/// 查询有权访问的团队/项目全部任务的时间敏感指标。
async fn query_scoped_temporal_analytics(
    cx: &Cx,
    actor_id: i64,
    scope_type: &'static str,
    scope_id: i64,
    query: &PersonalTemporalAnalyticsQuery,
) -> Result<(StatusCode, Json<PersonalTemporalAnalyticsResponse>)> {
    let now = now_ms();
    let window = match resolve_personal_temporal_window(query, now) {
        Ok(window) => window,
        Err(_) => {
            return Ok(personal_temporal_failure(
                StatusCode::BAD_REQUEST,
                "invalid_analytics_window",
            ));
        }
    };
    let today = match BusinessWindow::trailing_days(now, 1) {
        Ok(window) => window.end_date.to_iso_string(),
        Err(_) => {
            return Ok(personal_temporal_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "analytics_clock_unavailable",
            ));
        }
    };
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(personal_temporal_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "analytics_service_unavailable",
            ));
        }
    };

    let actor_value = actor_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let scope_type_value = D1Type::Text(scope_type);
    let scope_id_value = scope_id.to_string();
    let scope = D1Type::Text(scope_id_value.as_str());
    let today_value = D1Type::Text(today.as_str());
    let start_value = window.start_at_ms.to_string();
    let start = D1Type::Text(start_value.as_str());
    let end_value = window.end_at_ms_exclusive.to_string();
    let end = D1Type::Text(end_value.as_str());
    let now_value = now.to_string();
    let now_param = D1Type::Text(now_value.as_str());

    let granularity = match resolve_analytics_granularity(query) {
        Ok(granularity) => granularity,
        Err(_) => {
            return Ok(personal_temporal_failure(
                StatusCode::BAD_REQUEST,
                "invalid_analytics_granularity",
            ));
        }
    };
    let granularity_value = D1Type::Text(granularity);
    let blocked_cutoff = window.end_at_ms_exclusive.min(now).max(window.start_at_ms);
    let cutoff_value = blocked_cutoff.to_string();
    let cutoff = D1Type::Text(cutoff_value.as_str());

    let statements = vec![
        db.prepare(include_str!(
            "../../task-domain/queries/scope_task_time_metrics.sql"
        ))
        .bind_refs([
            &actor,
            &scope_type_value,
            &scope,
            &today_value,
            &start,
            &end,
            &now_param,
        ])
        .map_err(|_| topcoat::Error::msg("范围时间统计查询准备失败"))?,
        db.prepare(include_str!(
            "../../task-domain/queries/scope_task_time_trends.sql"
        ))
        .bind_refs([
            &actor,
            &scope_type_value,
            &scope,
            &start,
            &end,
            &granularity_value,
        ])
        .map_err(|_| topcoat::Error::msg("范围时间趋势查询准备失败"))?,
        db.prepare(include_str!(
            "../../task-domain/queries/scope_task_blocked_reasons.sql"
        ))
        .bind_refs([&actor, &scope_type_value, &scope])
        .map_err(|_| topcoat::Error::msg("范围阻塞原因查询准备失败"))?,
        db.prepare(include_str!(
            "../../task-domain/queries/scope_task_blocked_events.sql"
        ))
        .bind_refs([&actor, &scope_type_value, &scope, &start, &cutoff])
        .map_err(|_| topcoat::Error::msg("范围阻塞事件查询准备失败"))?,
    ];
    let mut batch_results = db
        .batch(statements)
        .into_send()
        .await
        .map_err(|_| topcoat::Error::msg("范围时间统计查询批次失败"))?
        .into_iter();

    let metrics_result = batch_results
        .next()
        .ok_or_else(|| topcoat::Error::msg("范围时间统计批次结果缺失"))?;
    log_d1_query_meta("scope.metrics", &metrics_result);
    let metrics = metrics_result
        .results::<ScopedTemporalMetricsRow>()
        .map_err(|_| topcoat::Error::msg("范围时间统计结果解析失败"))?
        .into_iter()
        .next();
    let Some(metrics) = metrics else {
        return Ok(personal_temporal_failure(
            StatusCode::SERVICE_UNAVAILABLE,
            "analytics_service_unavailable",
        ));
    };
    if metrics.scope_access_count == 0 {
        return Ok(personal_temporal_failure(
            StatusCode::FORBIDDEN,
            "permission_denied",
        ));
    }

    let trend_result = batch_results
        .next()
        .ok_or_else(|| topcoat::Error::msg("范围时间趋势批次结果缺失"))?;
    log_d1_query_meta("scope.trends", &trend_result);
    let trend_rows = trend_result
        .results::<AnalyticsTrendRow>()
        .map_err(|_| topcoat::Error::msg("范围时间趋势结果解析失败"))?;
    let trend = trend_rows
        .into_iter()
        .map(|row| AnalyticsTrendBucket {
            granularity: row.granularity,
            bucket_start: row.bucket_start,
            created_task_count: row.created_task_count,
            first_completed_task_count: row.first_completed_task_count,
            repeated_completed_task_count: row.repeated_completed_task_count,
        })
        .collect();

    let blocked_reason_result = batch_results
        .next()
        .ok_or_else(|| topcoat::Error::msg("范围阻塞原因批次结果缺失"))?;
    log_d1_query_meta("scope.blocked_reasons", &blocked_reason_result);
    let blocked_reason_breakdown = blocked_reason_result
        .results::<BlockedReasonRow>()
        .map_err(|_| topcoat::Error::msg("范围阻塞原因结果解析失败"))?
        .into_iter()
        .map(|row| BlockedReasonBreakdown {
            reason: row.reason,
            task_count: row.task_count,
        })
        .collect();

    let blocked_result = batch_results
        .next()
        .ok_or_else(|| topcoat::Error::msg("范围阻塞事件批次结果缺失"))?;
    log_d1_query_meta("scope.blocked_events", &blocked_result);
    let blocked_aggregate = blocked_result
        .results::<BlockedDurationAggregateRow>()
        .map_err(|_| topcoat::Error::msg("范围阻塞时长聚合结果解析失败"))?
        .into_iter()
        .next()
        .ok_or_else(|| topcoat::Error::msg("范围阻塞时长聚合结果缺失"))?;
    if blocked_aggregate.invalid_event_sequence_count > 0 {
        return Ok(personal_temporal_failure(
            StatusCode::SERVICE_UNAVAILABLE,
            "analytics_data_integrity_error",
        ));
    }
    let blocked_duration_ms = blocked_aggregate.blocked_duration_ms;

    let on_time_completion_percent = (metrics.on_time_eligible_count > 0).then_some({
        metrics.on_time_completed_count as f64 / metrics.on_time_eligible_count as f64 * 100.0
    });
    Ok((
        StatusCode::OK,
        Json(PersonalTemporalAnalyticsResponse {
            ok: true,
            error: None,
            window: Some(AnalyticsWindowView {
                start_date: window.start_date.to_iso_string(),
                end_date: window.end_date.to_iso_string(),
                start_at_ms: window.start_at_ms,
                end_at_ms_exclusive: window.end_at_ms_exclusive,
                span_days: window.span_days,
            }),
            summary: Some(PersonalTemporalAnalyticsSummary {
                overdue_task_count: metrics.overdue_task_count,
                due_soon_task_count: metrics.due_soon_task_count,
                overdue_1_3_days_count: metrics.overdue_1_3_days_count,
                overdue_4_7_days_count: metrics.overdue_4_7_days_count,
                overdue_8_14_days_count: metrics.overdue_8_14_days_count,
                overdue_15_30_days_count: metrics.overdue_15_30_days_count,
                overdue_31_plus_days_count: metrics.overdue_31_plus_days_count,
                stale_task_count: metrics.stale_task_count,
                blocked_under_1_day_count: metrics.blocked_under_1_day_count,
                blocked_1_3_days_count: metrics.blocked_1_3_days_count,
                blocked_4_7_days_count: metrics.blocked_4_7_days_count,
                blocked_8_14_days_count: metrics.blocked_8_14_days_count,
                blocked_15_plus_days_count: metrics.blocked_15_plus_days_count,
                blocked_state_event_mismatch_count: metrics.blocked_state_event_mismatch_count,
                created_task_count: metrics.created_task_count,
                first_completed_task_count: metrics.first_completed_task_count,
                repeated_completed_task_count: metrics.repeated_completed_task_count,
                on_time_eligible_count: metrics.on_time_eligible_count,
                on_time_completed_count: metrics.on_time_completed_count,
                on_time_completion_percent,
                blocked_duration_ms,
            }),
            trend,
            blocked_reason_breakdown,
        }),
    ))
}

/// 查询有权访问团队范围的时间敏感统计；team_id 不代表成员身份。
#[route(GET "/api/teams/{team_id}/analytics/time")]
pub async fn team_temporal_analytics(
    cx: &Cx,
) -> Result<(StatusCode, Json<PersonalTemporalAnalyticsResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok(personal_temporal_failure(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ));
        }
        Err(_) => {
            return Ok(personal_temporal_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let team_id = match path_id(cx, "team_id") {
        Some(value) if value > 0 => value,
        _ => {
            return Ok(personal_temporal_failure(
                StatusCode::BAD_REQUEST,
                "invalid_team_id",
            ));
        }
    };
    let query = query_params::<PersonalTemporalAnalyticsQuery>(cx)?;
    query_scoped_temporal_analytics(cx, session.user_id, "team", team_id, query).await
}

/// 查询有权访问项目范围的时间敏感统计；project_id 由 SQL 重新校验成员和 Scope。
#[route(GET "/api/projects/{project_id}/analytics/time")]
pub async fn project_temporal_analytics(
    cx: &Cx,
) -> Result<(StatusCode, Json<PersonalTemporalAnalyticsResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok(personal_temporal_failure(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ));
        }
        Err(_) => {
            return Ok(personal_temporal_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    let project_id = match path_id(cx, "project_id") {
        Some(value) if value > 0 => value,
        _ => {
            return Ok(personal_temporal_failure(
                StatusCode::BAD_REQUEST,
                "invalid_project_id",
            ));
        }
    };
    let query = query_params::<PersonalTemporalAnalyticsQuery>(cx)?;
    query_scoped_temporal_analytics(cx, session.user_id, "project", project_id, query).await
}

/// 将时间统计 JSON 结果导出为同窗口、同粒度的 CSV；数据查询复用同一 API 计算路径。
async fn temporal_analytics_csv(
    cx: &Cx,
    outcome: (StatusCode, Json<PersonalTemporalAnalyticsResponse>),
    export_type: &'static str,
    scope_type: &'static str,
    scope_id: i64,
    actor_id: i64,
    filename_prefix: &str,
) -> Result<Response> {
    let (status, Json(payload)) = outcome;
    if status != StatusCode::OK {
        return csv_failure(
            status,
            payload.error.unwrap_or("analytics_service_unavailable"),
        );
    }
    let Some(window) = payload.window.as_ref() else {
        return csv_failure(
            StatusCode::SERVICE_UNAVAILABLE,
            "analytics_service_unavailable",
        );
    };
    let Some(summary) = payload.summary.as_ref() else {
        return csv_failure(
            StatusCode::SERVICE_UNAVAILABLE,
            "analytics_service_unavailable",
        );
    };
    let granularity = payload
        .trend
        .first()
        .map(|bucket| bucket.granularity.as_str())
        .unwrap_or("day");

    let timestamp = now_ms();
    let generated_at = format_utc_millis(timestamp);
    let headers = [
        "scope_type",
        "scope_id",
        "generated_at",
        "window_start_date",
        "window_end_date",
        "window_span_days",
        "granularity",
        "row_type",
        "bucket_start",
        "overdue_task_count",
        "due_soon_task_count",
        "overdue_1_3_days_count",
        "overdue_4_7_days_count",
        "overdue_8_14_days_count",
        "overdue_15_30_days_count",
        "overdue_31_plus_days_count",
        "stale_task_count",
        "blocked_under_1_day_count",
        "blocked_1_3_days_count",
        "blocked_4_7_days_count",
        "blocked_8_14_days_count",
        "blocked_15_plus_days_count",
        "blocked_state_event_mismatch_count",
        "created_task_count",
        "first_completed_task_count",
        "repeated_completed_task_count",
        "on_time_eligible_count",
        "on_time_completed_count",
        "on_time_completion_percent",
        "blocked_duration_ms",
        "blocked_reason",
        "blocked_reason_task_count",
    ];
    let mut rows =
        Vec::with_capacity(payload.trend.len() + payload.blocked_reason_breakdown.len() + 1);
    rows.push(vec![
        CsvValue::Text(scope_type.to_owned()),
        CsvValue::Number(scope_id.to_string()),
        CsvValue::Text(generated_at.clone()),
        CsvValue::Text(window.start_date.clone()),
        CsvValue::Text(window.end_date.clone()),
        CsvValue::Number(window.span_days.to_string()),
        CsvValue::Text(granularity.to_owned()),
        CsvValue::Text("summary".to_owned()),
        CsvValue::Empty,
        CsvValue::Number(summary.overdue_task_count.to_string()),
        CsvValue::Number(summary.due_soon_task_count.to_string()),
        CsvValue::Number(summary.overdue_1_3_days_count.to_string()),
        CsvValue::Number(summary.overdue_4_7_days_count.to_string()),
        CsvValue::Number(summary.overdue_8_14_days_count.to_string()),
        CsvValue::Number(summary.overdue_15_30_days_count.to_string()),
        CsvValue::Number(summary.overdue_31_plus_days_count.to_string()),
        CsvValue::Number(summary.stale_task_count.to_string()),
        CsvValue::Number(summary.blocked_under_1_day_count.to_string()),
        CsvValue::Number(summary.blocked_1_3_days_count.to_string()),
        CsvValue::Number(summary.blocked_4_7_days_count.to_string()),
        CsvValue::Number(summary.blocked_8_14_days_count.to_string()),
        CsvValue::Number(summary.blocked_15_plus_days_count.to_string()),
        CsvValue::Number(summary.blocked_state_event_mismatch_count.to_string()),
        CsvValue::Number(summary.created_task_count.to_string()),
        CsvValue::Number(summary.first_completed_task_count.to_string()),
        CsvValue::Number(summary.repeated_completed_task_count.to_string()),
        CsvValue::Number(summary.on_time_eligible_count.to_string()),
        CsvValue::Number(summary.on_time_completed_count.to_string()),
        percentage_csv_value(summary.on_time_completion_percent),
        CsvValue::Number(summary.blocked_duration_ms.to_string()),
        CsvValue::Empty,
        CsvValue::Empty,
    ]);
    for bucket in &payload.trend {
        rows.push(vec![
            CsvValue::Text(scope_type.to_owned()),
            CsvValue::Number(scope_id.to_string()),
            CsvValue::Text(generated_at.clone()),
            CsvValue::Text(window.start_date.clone()),
            CsvValue::Text(window.end_date.clone()),
            CsvValue::Number(window.span_days.to_string()),
            CsvValue::Text(bucket.granularity.clone()),
            CsvValue::Text("trend".to_owned()),
            CsvValue::Text(bucket.bucket_start.clone()),
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Number(bucket.created_task_count.to_string()),
            CsvValue::Number(bucket.first_completed_task_count.to_string()),
            CsvValue::Number(bucket.repeated_completed_task_count.to_string()),
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
        ]);
    }
    for reason in &payload.blocked_reason_breakdown {
        rows.push(vec![
            CsvValue::Text(scope_type.to_owned()),
            CsvValue::Number(scope_id.to_string()),
            CsvValue::Text(generated_at.clone()),
            CsvValue::Text(window.start_date.clone()),
            CsvValue::Text(window.end_date.clone()),
            CsvValue::Number(window.span_days.to_string()),
            CsvValue::Text(granularity.to_owned()),
            CsvValue::Text("blocked_reason".to_owned()),
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Empty,
            CsvValue::Text(reason.reason.clone()),
            CsvValue::Number(reason.task_count.to_string()),
        ]);
    }
    if rows.len() > MAX_EXPORT_ROWS {
        return csv_failure(StatusCode::PAYLOAD_TOO_LARGE, "export_too_large");
    }
    let bytes = match encode_csv(&headers, &rows) {
        Ok(bytes) => bytes,
        Err(CsvError::TooManyRows | CsvError::TooLarge) => {
            return csv_failure(StatusCode::PAYLOAD_TOO_LARGE, "export_too_large");
        }
        Err(CsvError::ColumnCountMismatch) => {
            return csv_failure(StatusCode::INTERNAL_SERVER_ERROR, "csv_encoding_failed");
        }
    };
    let response = csv_response(
        &format!("{filename_prefix}-{scope_id}-{timestamp}.csv"),
        bytes,
    )?;
    if record_export_event(
        cx,
        ExportAuditEvent {
            actor_id,
            export_type,
            scope_type,
            scope_id,
            record_count: rows.len(),
            filters: json!({
                "start_date": window.start_date,
                "end_date": window.end_date,
                "span_days": window.span_days,
                "granularity": granularity,
            }),
            timestamp,
        },
    )
    .await
    .is_err()
    {
        return csv_failure(
            StatusCode::SERVICE_UNAVAILABLE,
            "audit_export_record_failed",
        );
    }
    Ok(response)
}

/// 导出与个人时间统计 API 使用同一上海窗口和趋势粒度的 CSV。
/// 查询路径与 JSON 接口共享，避免重复实现日期和趋势聚合。
#[route(GET "/api/analytics/personal/time.csv")]
pub async fn export_personal_temporal_analytics_csv(cx: &Cx) -> Result<Response> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => return csv_failure(StatusCode::UNAUTHORIZED, "unauthenticated"),
        Err(_) => {
            return csv_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            );
        }
    };
    let query = query_params::<PersonalTemporalAnalyticsQuery>(cx)?;
    let outcome = query_personal_temporal_analytics(cx, session.user_id, query).await?;
    temporal_analytics_csv(
        cx,
        outcome,
        "personal_temporal_analytics",
        "user",
        session.user_id,
        session.user_id,
        "personal-time-analytics",
    )
    .await
}

/// 导出与团队时间统计 API 使用同一成员/权限 Scope、窗口和趋势粒度的 CSV。
/// 审计操作者 ID 与被导出的团队范围 ID 分开记录。
#[route(GET "/api/teams/{team_id}/analytics/time.csv")]
pub async fn export_team_temporal_analytics_csv(cx: &Cx) -> Result<Response> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => return csv_failure(StatusCode::UNAUTHORIZED, "unauthenticated"),
        Err(_) => {
            return csv_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            );
        }
    };
    let team_id = match path_id(cx, "team_id") {
        Some(value) if value > 0 => value,
        _ => return csv_failure(StatusCode::BAD_REQUEST, "invalid_team_id"),
    };
    let query = query_params::<PersonalTemporalAnalyticsQuery>(cx)?;
    let outcome =
        query_scoped_temporal_analytics(cx, session.user_id, "team", team_id, query).await?;
    temporal_analytics_csv(
        cx,
        outcome,
        "team_temporal_analytics",
        "team",
        team_id,
        session.user_id,
        "team-time-analytics",
    )
    .await
}

/// 导出与项目时间统计 API 使用同一 Project/Team Scope、窗口和趋势粒度的 CSV。
#[route(GET "/api/projects/{project_id}/analytics/time.csv")]
pub async fn export_project_temporal_analytics_csv(cx: &Cx) -> Result<Response> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => return csv_failure(StatusCode::UNAUTHORIZED, "unauthenticated"),
        Err(_) => {
            return csv_failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            );
        }
    };
    let project_id = match path_id(cx, "project_id") {
        Some(value) if value > 0 => value,
        _ => return csv_failure(StatusCode::BAD_REQUEST, "invalid_project_id"),
    };
    let query = query_params::<PersonalTemporalAnalyticsQuery>(cx)?;
    let outcome =
        query_scoped_temporal_analytics(cx, session.user_id, "project", project_id, query).await?;
    temporal_analytics_csv(
        cx,
        outcome,
        "project_temporal_analytics",
        "project",
        project_id,
        session.user_id,
        "project-time-analytics",
    )
    .await
}

#[cfg(test)]
/// 时间统计 JSON 与 CSV 路径行为的单元测试。
mod analytics_tests {
    use super::*;

    #[test]
    fn personal_window_defaults_to_thirty_days_and_accepts_shortcuts() {
        let now = 1_798_128_000_000_i64;
        let default_query = PersonalTemporalAnalyticsQuery::default();
        let default_window =
            resolve_personal_temporal_window(&default_query, now).expect("default window");

        assert_eq!(default_window.start_date.to_iso_string(), "2026-11-26");
        assert_eq!(default_window.end_date.to_iso_string(), "2026-12-25");
        assert_eq!(default_window.span_days, 30);

        for days in [7, 30, 90] {
            let query = PersonalTemporalAnalyticsQuery {
                days: Some(days),
                ..PersonalTemporalAnalyticsQuery::default()
            };
            let window = resolve_personal_temporal_window(&query, now).expect("supported shortcut");
            assert_eq!(window.span_days, days);
            assert_eq!(window.end_date, default_window.end_date);
        }
    }

    #[test]
    fn personal_window_accepts_365_custom_days_and_rejects_366() {
        let max_query = PersonalTemporalAnalyticsQuery {
            start_date: Some("2025-12-26".to_owned()),
            end_date: Some("2026-12-25".to_owned()),
            ..PersonalTemporalAnalyticsQuery::default()
        };
        let max_window = resolve_personal_temporal_window(&max_query, 1_798_128_000_000_i64)
            .expect("365-day custom range");
        assert_eq!(max_window.span_days, 365);

        let oversized_query = PersonalTemporalAnalyticsQuery {
            start_date: Some("2025-12-25".to_owned()),
            end_date: Some("2026-12-25".to_owned()),
            ..PersonalTemporalAnalyticsQuery::default()
        };
        assert_eq!(
            resolve_personal_temporal_window(&oversized_query, 1_798_128_000_000_i64),
            Err(AnalyticsWindowError::WindowTooLarge)
        );
    }

    #[test]
    fn personal_window_rejects_partial_mixed_and_unsupported_parameters() {
        let partial_range = PersonalTemporalAnalyticsQuery {
            start_date: Some("2026-12-01".to_owned()),
            ..PersonalTemporalAnalyticsQuery::default()
        };
        assert_eq!(
            resolve_personal_temporal_window(&partial_range, 1_798_128_000_000_i64),
            Err(AnalyticsWindowError::InvalidRange)
        );

        let mixed_range_and_shortcut = PersonalTemporalAnalyticsQuery {
            start_date: Some("2026-12-01".to_owned()),
            end_date: Some("2026-12-25".to_owned()),
            days: Some(7),
            ..PersonalTemporalAnalyticsQuery::default()
        };
        assert_eq!(
            resolve_personal_temporal_window(&mixed_range_and_shortcut, 1_798_128_000_000_i64),
            Err(AnalyticsWindowError::InvalidRange)
        );

        let unsupported_shortcut = PersonalTemporalAnalyticsQuery {
            days: Some(14),
            ..PersonalTemporalAnalyticsQuery::default()
        };
        assert_eq!(
            resolve_personal_temporal_window(&unsupported_shortcut, 1_798_128_000_000_i64),
            Err(AnalyticsWindowError::InvalidRange)
        );

        let invalid_date = PersonalTemporalAnalyticsQuery {
            start_date: Some("2026-02-30".to_owned()),
            end_date: Some("2026-03-01".to_owned()),
            ..PersonalTemporalAnalyticsQuery::default()
        };
        assert_eq!(
            resolve_personal_temporal_window(&invalid_date, 1_798_128_000_000_i64),
            Err(AnalyticsWindowError::InvalidDate)
        );
    }

    #[test]
    fn analytics_granularity_defaults_to_daily_and_rejects_unknown_values() {
        let mut query = PersonalTemporalAnalyticsQuery::default();
        assert_eq!(resolve_analytics_granularity(&query), Ok("day"));
        query.granularity = Some("week".to_owned());
        assert_eq!(resolve_analytics_granularity(&query), Ok("week"));
        query.granularity = Some("month".to_owned());
        assert_eq!(resolve_analytics_granularity(&query), Ok("month"));
        query.granularity = Some("quarter".to_owned());
        assert_eq!(
            resolve_analytics_granularity(&query),
            Err(AnalyticsWindowError::InvalidRange)
        );
    }

    #[test]
    fn optional_percentages_use_fixed_two_decimal_places() {
        assert_eq!(
            percentage_csv_value(Some(42.346)),
            CsvValue::Number("42.35".to_owned())
        );
        assert_eq!(
            percentage_csv_value(Some(42.344)),
            CsvValue::Number("42.34".to_owned())
        );
        assert_eq!(percentage_csv_value(None), CsvValue::Empty);
    }

    #[test]
    fn weighted_progress_is_reported_as_percent_not_fraction() {
        assert_eq!(
            calculate_weighted_progress_percent(5_000, 10_000),
            Some(50.0)
        );
        assert_eq!(calculate_weighted_progress_percent(0, 0), None);
        assert_eq!(calculate_weighted_progress_percent(1, 0), None);
    }
}
