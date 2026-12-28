//! 仅供隔离 Worker 验收 D1 改密 Batch 原子性使用的测试入口。

use serde::{Deserialize, Serialize};
use teamwork_identity_application::{
    login::{PasswordVerificationError, PasswordVerifier},
    password_change::{
        PasswordChangeError, PasswordChangeRequest, PasswordChangeService, PasswordHashError,
        PasswordHashGenerator,
    },
};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, route},
};

use crate::password_change_repository::D1PasswordChangeRepository;

/// 测试入口请求；身份 ID 仅用于本地合成数据，不能用于正式认证。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PasswordChangeTestRequest {
    user_id: i64,
    session_id: i64,
    current_password: String,
    new_password: String,
}

/// 隔离改密测试响应；不回显密码或密码哈希。
#[derive(Serialize)]
struct PasswordChangeTestResponse {
    ok: bool,
    error: Option<&'static str>,
    auth_version: Option<i64>,
}

/// 仅接受脚本固定的合成凭据，不实现任何生产密码算法。
struct TestPasswordVerifier;

impl PasswordVerifier for TestPasswordVerifier {
    async fn verify_password(
        &self,
        password: &[u8],
        stored_hash: Option<&str>,
    ) -> Result<bool, PasswordVerificationError> {
        match stored_hash {
            Some("poc-old-password-hash") => Ok(password == b"poc-current-password"),
            None => Ok(false),
            _ => Err(PasswordVerificationError::InvalidEncoding),
        }
    }
}

/// 返回固定测试哈希；不能被正式认证流程使用。
struct TestPasswordHashGenerator;

impl PasswordHashGenerator for TestPasswordHashGenerator {
    async fn hash_password(&self, password: &[u8]) -> Result<String, PasswordHashError> {
        if password == b"poc-new-password" {
            Ok("poc-new-password-hash".to_owned())
        } else {
            Err(PasswordHashError::Unavailable)
        }
    }
}

fn map_error(error: PasswordChangeError) -> (StatusCode, &'static str) {
    match error {
        PasswordChangeError::InvalidRequest => {
            (StatusCode::BAD_REQUEST, "invalid_password_request")
        }
        PasswordChangeError::AuthenticationFailed => {
            (StatusCode::UNAUTHORIZED, "current_password_invalid")
        }
        PasswordChangeError::StorageUnavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            "password_change_unavailable",
        ),
        PasswordChangeError::Conflict => (StatusCode::CONFLICT, "password_change_conflict"),
    }
}

/// 仅在显式启用 poc-password-change-tests 的本地 Worker 中调用生产 D1 改密仓储。
///
/// 该路由绕过正式 Session/KDF 认证，仅接受可丢弃的合成账号与固定测试密码。
/// 默认构建不包含此路由；不得启用该 Cargo feature 部署到任何远程环境。
#[route(POST "/__test/password-change")]
pub async fn change_password_for_test(
    cx: &Cx,
    Json(input): Json<PasswordChangeTestRequest>,
) -> Result<(StatusCode, Json<PasswordChangeTestResponse>)> {
    let service = PasswordChangeService::new(
        D1PasswordChangeRepository::new(cx),
        TestPasswordVerifier,
        TestPasswordHashGenerator,
        D1PasswordChangeRepository::new(cx),
    );
    let request = PasswordChangeRequest {
        current_password: input.current_password,
        new_password: input.new_password,
        now_ms: now_ms(),
    };

    match service
        .change_password(input.user_id, input.session_id, request)
        .await
    {
        Ok(result) => Ok((
            StatusCode::OK,
            Json(PasswordChangeTestResponse {
                ok: true,
                error: None,
                auth_version: Some(result.auth_version),
            }),
        )),
        Err(error) => {
            let (status, code) = map_error(error);
            Ok((
                status,
                Json(PasswordChangeTestResponse {
                    ok: false,
                    error: Some(code),
                    auth_version: None,
                }),
            ))
        }
    }
}

fn now_ms() -> i64 {
    let millis = web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    i64::try_from(millis).unwrap_or(i64::MAX)
}
