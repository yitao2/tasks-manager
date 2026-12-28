//! 仅供隔离 Worker Runtime smoke 验证生产 PBKDF2 候选适配器。

use serde::Serialize;
use teamwork_identity_application::{
    account_creation::InitialCredentialIssuer,
    login::{PasswordVerificationError, PasswordVerifier},
    password_change::PasswordHashGenerator,
};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, route},
};

use crate::auth_kdf_pbkdf2_candidate::WorkerPbkdf2Candidate;

#[derive(Serialize)]
struct KdfCandidateSmokeResponse {
    /// 整组候选正确性检查是否全部通过。
    ok: bool,
    /// 同一密码使用新的 CSPRNG Salt 得到不同的独立哈希。
    randomized_salt: bool,
    /// 哈希严格保持固定算法、版本、工作因子和字段长度。
    versioned_hash_format: bool,
    /// 正确密码可以验证通过。
    correct_password_verified: bool,
    /// 错误密码必须验证失败。
    incorrect_password_rejected: bool,
    /// 未知账号必须执行 dummy KDF 并返回 false。
    unknown_account_dummy_verification: bool,
    /// 损坏的哈希必须以 InvalidEncoding 分类。
    corrupt_hash_rejected: bool,
    /// 一次性初始凭据可通过同一候选哈希再次验证。
    initial_credential_round_trip: bool,
}

/// 通过真实 Workers Web Crypto 与 CSPRNG 检查生产 PBKDF2 候选适配器。
///
/// 该入口仅在显式启用 poc-kdf-tests feature 的隔离 Worker 中存在；
/// 输入为固定合成数据，响应不回显密码、随机 Salt、哈希或初始凭据。
#[route(GET "/__test/kdf-candidate")]
pub async fn test_kdf_candidate_runtime(
    _cx: &Cx,
) -> Result<(StatusCode, Json<KdfCandidateSmokeResponse>)> {
    let candidate = WorkerPbkdf2Candidate;
    let password = b"synthetic-kdf-round-trip-password-v1";
    let incorrect_password = b"synthetic-kdf-incorrect-password-v1";

    let (first_hash, second_hash) = match (
        candidate.hash_password(password).await,
        candidate.hash_password(password).await,
    ) {
        (Ok(first), Ok(second)) => (first, second),
        _ => return smoke_failure(),
    };

    let parts: Vec<&str> = first_hash.split('$').collect();
    let versioned_hash_format = parts.len() == 7
        && parts[1] == "teamwork"
        && parts[2] == "pbkdf2-sha256"
        && parts[3] == "v=1"
        && parts[4] == "i=600000"
        && parts[5].len() == 32
        && parts[6].len() == 64
        && parts[5]
            .bytes()
            .chain(parts[6].bytes())
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    let randomized_salt = first_hash != second_hash;
    let correct_password_verified = matches!(
        candidate.verify_password(password, Some(&first_hash)).await,
        Ok(true)
    );
    let incorrect_password_rejected = matches!(
        candidate
            .verify_password(incorrect_password, Some(&first_hash))
            .await,
        Ok(false)
    );
    let unknown_account_dummy_verification =
        matches!(candidate.verify_password(&[], None).await, Ok(false));
    let corrupt_hash_rejected = matches!(
        candidate
            .verify_password(password, Some("$corrupt$hash"))
            .await,
        Err(PasswordVerificationError::InvalidEncoding)
    );
    let initial_credential_round_trip = match candidate.issue().await {
        Ok(credential) => {
            let password_shape = credential.initial_password.len() == 48
                && credential
                    .initial_password
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
            password_shape
                && matches!(
                    candidate
                        .verify_password(
                            credential.initial_password.as_bytes(),
                            Some(&credential.password_hash),
                        )
                        .await,
                    Ok(true)
                )
        }
        Err(_) => false,
    };

    let response = KdfCandidateSmokeResponse {
        ok: randomized_salt
            && versioned_hash_format
            && correct_password_verified
            && incorrect_password_rejected
            && unknown_account_dummy_verification
            && corrupt_hash_rejected
            && initial_credential_round_trip,
        randomized_salt,
        versioned_hash_format,
        correct_password_verified,
        incorrect_password_rejected,
        unknown_account_dummy_verification,
        corrupt_hash_rejected,
        initial_credential_round_trip,
    };
    let status = if response.ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    Ok((status, Json(response)))
}

fn smoke_failure() -> Result<(StatusCode, Json<KdfCandidateSmokeResponse>)> {
    Ok((
        StatusCode::SERVICE_UNAVAILABLE,
        Json(KdfCandidateSmokeResponse {
            ok: false,
            randomized_salt: false,
            versioned_hash_format: false,
            correct_password_verified: false,
            incorrect_password_rejected: false,
            unknown_account_dummy_verification: false,
            corrupt_hash_rejected: false,
            initial_credential_round_trip: false,
        }),
    ))
}
