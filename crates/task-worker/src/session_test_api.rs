//! 仅供隔离 Worker HTTP 故障注入使用的 Session 签发入口。

use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, route},
};

use crate::identity_repository::start_and_persist_session;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionIssueTestRequest {
    user_id: i64,
    expected_auth_version: i64,
}

#[derive(Serialize)]
struct SessionIssueTestResponse {
    ok: bool,
    error: Option<&'static str>,
}

/// 仅在显式启用 `poc-session-tests` feature 的隔离 Worker 中调用生产 Session helper。
///
/// 该入口不执行密码验证，也不属于正式路由；不得在生产构建中启用此 feature。
#[route(POST "/__test/session-issue")]
pub async fn issue_session_for_test(
    cx: &Cx,
    Json(input): Json<SessionIssueTestRequest>,
) -> Result<(StatusCode, Json<SessionIssueTestResponse>)> {
    match start_and_persist_session(cx, input.user_id, input.expected_auth_version).await {
        Ok(()) => Ok((
            StatusCode::OK,
            Json(SessionIssueTestResponse {
                ok: true,
                error: None,
            }),
        )),
        Err(_) => Ok((
            StatusCode::SERVICE_UNAVAILABLE,
            Json(SessionIssueTestResponse {
                ok: false,
                error: Some("session_issue_failed"),
            }),
        )),
    }
}
