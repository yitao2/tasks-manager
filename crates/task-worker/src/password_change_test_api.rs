//! 仅供隔离 Worker 验收 D1 改密 Batch 原子性使用的测试入口。

use std::time::Duration;

use serde::{Deserialize, Serialize};
use teamwork_identity_application::{
    login::{PasswordVerificationError, PasswordVerifier},
    password_change::{
        PasswordChangeCredential, PasswordChangeCredentialError,
        PasswordChangeCredentialRepository, PasswordChangeError, PasswordChangeRequest,
        PasswordChangeService, PasswordHashError, PasswordHashGenerator,
    },
};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, route},
};
use worker::{
    Delay,
    d1::D1Type,
    send::{IntoSendFuture, SendFuture, SendWrapper},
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
    /// 仅供并发竞争屏障使用；普通故障/成功用例必须省略。
    #[serde(default)]
    barrier_slot: Option<i64>,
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

const CONCURRENT_PASSWORD_CHANGE_USER_ID: i64 = 910002004;

#[derive(Deserialize)]
struct ReadBarrierCountRow {
    waiter_count: i64,
}

/// 仅供本地并发测试的凭据仓储包装器。
///
/// 每个请求先读取真实 D1 凭据快照，再登记唯一屏障槽位；两个请求都读取旧快照后才会返回。
struct BarrierPasswordChangeCredentialRepository<'a> {
    cx: &'a Cx,
    slot: i64,
}

impl PasswordChangeCredentialRepository for BarrierPasswordChangeCredentialRepository<'_> {
    async fn find_password_credential(
        &self,
        user_id: i64,
    ) -> std::result::Result<Option<PasswordChangeCredential>, PasswordChangeCredentialError> {
        if user_id != CONCURRENT_PASSWORD_CHANGE_USER_ID || !(1..=2).contains(&self.slot) {
            return Err(PasswordChangeCredentialError::Unavailable);
        }

        let credential = D1PasswordChangeRepository::new(self.cx)
            .find_password_credential(user_id)
            .await?;
        if credential.is_none() {
            return Ok(None);
        }

        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| PasswordChangeCredentialError::Unavailable)?,
        );
        let user_id_text = user_id.to_string();
        let slot_text = self.slot.to_string();
        let user_id_param = D1Type::Text(user_id_text.as_str());
        let slot_param = D1Type::Text(slot_text.as_str());

        let inserted_slot = db
            .prepare(
                "INSERT INTO poc_password_change_read_barrier (user_id, slot) VALUES (?1, ?2) RETURNING slot",
            )
            .bind_refs([&user_id_param, &slot_param])
            .map_err(|_| PasswordChangeCredentialError::Unavailable)?
            .first::<i64>(Some("slot"))
            .into_send()
            .await
            .map_err(|_| PasswordChangeCredentialError::Unavailable)?;
        if inserted_slot != Some(self.slot) {
            return Err(PasswordChangeCredentialError::Unavailable);
        }

        // 每次 D1 await 都让出事件循环；另一请求插入自己的槽位后，两边才继续。
        for _ in 0..256 {
            let count = db
                .prepare(
                    "SELECT COUNT(*) AS waiter_count FROM poc_password_change_read_barrier WHERE user_id = ?1",
                )
                .bind_refs([&user_id_param])
                .map_err(|_| PasswordChangeCredentialError::Unavailable)?
                .first::<ReadBarrierCountRow>(None)
                .into_send()
                .await
                .map_err(|_| PasswordChangeCredentialError::Unavailable)?;

            if count.is_some_and(|row| row.waiter_count == 2) {
                return Ok(credential);
            }

            // Yield to the Worker event loop so the concurrent request can finish its own
            // credential read and insert the second barrier slot before this request times out.
            SendFuture::new(async move {
                Delay::from(Duration::from_millis(2)).await;
            })
            .await;
        }

        Err(PasswordChangeCredentialError::Unavailable)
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
async fn execute_password_change<C>(
    cx: &Cx,
    user_id: i64,
    session_id: i64,
    current_password: String,
    new_password: String,
    credential_repository: C,
) -> Result<(StatusCode, Json<PasswordChangeTestResponse>)>
where
    C: PasswordChangeCredentialRepository,
{
    let service = PasswordChangeService::new(
        credential_repository,
        TestPasswordVerifier,
        TestPasswordHashGenerator,
        D1PasswordChangeRepository::new(cx),
    );
    let request = PasswordChangeRequest {
        current_password,
        new_password,
        now_ms: now_ms(),
    };

    match service.change_password(user_id, session_id, request).await {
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

/// 仅在显式启用 poc-password-change-tests 的本地 Worker 中调用生产 D1 改密仓储。
///
/// 该路由绕过正式 Session/KDF 认证，仅接受可丢弃的合成账号与固定测试密码。
/// 默认构建不包含此路由；不得启用该 Cargo feature 部署到任何远程环境。
#[route(POST "/__test/password-change")]
pub async fn change_password_for_test(
    cx: &Cx,
    Json(input): Json<PasswordChangeTestRequest>,
) -> Result<(StatusCode, Json<PasswordChangeTestResponse>)> {
    let PasswordChangeTestRequest {
        user_id,
        session_id,
        current_password,
        new_password,
        barrier_slot,
    } = input;

    if let Some(slot) = barrier_slot {
        return execute_password_change(
            cx,
            user_id,
            session_id,
            current_password,
            new_password,
            BarrierPasswordChangeCredentialRepository { cx, slot },
        )
        .await;
    }

    execute_password_change(
        cx,
        user_id,
        session_id,
        current_password,
        new_password,
        D1PasswordChangeRepository::new(cx),
    )
    .await
}

fn now_ms() -> i64 {
    let millis = web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    i64::try_from(millis).unwrap_or(i64::MAX)
}
