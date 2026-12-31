//! Synthetic Runtime smoke for the production MD5 password adapter.

use serde::Serialize;
use teamwork_identity_application::{
    account_creation::InitialCredentialIssuer, login::PasswordVerifier,
    password_change::PasswordHashGenerator,
};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, route},
};

use crate::auth_kdf_gate::WorkerKdfGate;

#[derive(Serialize)]
struct KdfSmokeResponse {
    ok: bool,
    randomized_salt: bool,
    versioned_hash_format: bool,
    correct_password_verified: bool,
    incorrect_password_rejected: bool,
    unknown_account_rejected: bool,
    corrupt_hash_rejected: bool,
    initial_credential_round_trip: bool,
}

/// Check the production MD5 adapter using only fixed synthetic passwords.
/// The isolated route never includes passwords, salts, hashes, or credentials
/// in its response and is available only with `poc-kdf-tests` enabled.
#[route(GET "/__test/kdf-candidate")]
pub async fn test_kdf_candidate_runtime(_cx: &Cx) -> Result<(StatusCode, Json<KdfSmokeResponse>)> {
    let adapter = WorkerKdfGate;
    let password = b"synthetic-md5-round-trip-password-v1";
    let incorrect_password = b"synthetic-md5-incorrect-password-v1";
    let (first_hash, second_hash) = match (
        adapter.hash_password(password).await,
        adapter.hash_password(password).await,
    ) {
        (Ok(first), Ok(second)) => (first, second),
        _ => return smoke_failure(),
    };
    let parts: Vec<&str> = first_hash.split('$').collect();
    let versioned_hash_format = parts.len() == 6
        && parts[1] == "teamwork"
        && parts[2] == "md5"
        && parts[3] == "v=1"
        && parts[4].len() == 32
        && parts[5].len() == 32
        && parts[4]
            .bytes()
            .chain(parts[5].bytes())
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    let randomized_salt = first_hash != second_hash;
    let correct_password_verified = matches!(
        adapter.verify_password(password, Some(&first_hash)).await,
        Ok(true)
    );
    let incorrect_password_rejected = matches!(
        adapter
            .verify_password(incorrect_password, Some(&first_hash))
            .await,
        Ok(false)
    );
    let unknown_account_rejected =
        matches!(adapter.verify_password(password, None).await, Ok(false));
    let corrupt_hash_rejected = matches!(
        adapter
            .verify_password(password, Some("$corrupt$hash"))
            .await,
        Err(teamwork_identity_application::login::PasswordVerificationError::InvalidEncoding)
    );
    let initial_credential_round_trip = match adapter.issue().await {
        Ok(credential) => {
            credential.initial_password.len() == 48
                && matches!(
                    adapter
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

    let response = KdfSmokeResponse {
        ok: randomized_salt
            && versioned_hash_format
            && correct_password_verified
            && incorrect_password_rejected
            && unknown_account_rejected
            && corrupt_hash_rejected
            && initial_credential_round_trip,
        randomized_salt,
        versioned_hash_format,
        correct_password_verified,
        incorrect_password_rejected,
        unknown_account_rejected,
        corrupt_hash_rejected,
        initial_credential_round_trip,
    };
    let status = if response.ok {
        StatusCode::OK
    } else {
        StatusCode::INTERNAL_SERVER_ERROR
    };
    Ok((status, Json(response)))
}

fn smoke_failure() -> Result<(StatusCode, Json<KdfSmokeResponse>)> {
    Ok((
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(KdfSmokeResponse {
            ok: false,
            randomized_salt: false,
            versioned_hash_format: false,
            correct_password_verified: false,
            incorrect_password_rejected: false,
            unknown_account_rejected: false,
            corrupt_hash_rejected: false,
            initial_credential_round_trip: false,
        }),
    ))
}
