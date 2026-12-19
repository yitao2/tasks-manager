use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, raw_path_params, route},
};
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use crate::identity_repository::authenticate_current_session;
use teamwork_identity_domain::SessionPurpose;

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

/// 将工时加权进度分子转换成百分比；没有分母时保留空值。
fn calculate_weighted_progress_percent(numerator: i64, denominator: i64) -> Option<f64> {
    (denominator > 0).then(|| numerator as f64 / denominator as f64 * 100.0)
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
        .then(|| row.completed_task_count as f64 / row.active_task_count as f64 * 100.0);
    let estimate_coverage_percent = (row.active_task_count > 0)
        .then(|| row.estimated_task_count as f64 / row.active_task_count as f64 * 100.0);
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

#[cfg(test)]
mod analytics_tests {
    use super::*;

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
