//! 仅供隔离 Worker Runtime smoke 验证生产 PBKDF2 候选适配器。

use js_sys::{Object, Promise, Reflect, Uint8Array};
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
use wasm_bindgen::{closure::Closure, JsValue};
use worker::send::SendWrapper;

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
    /// CSPRNG 抛出异常时，密码哈希与初始凭据签发均 fail closed。
    csprng_failure_unavailable: bool,
    /// SubtleCrypto.importKey 拒绝时，密码验证与哈希生成均 fail closed。
    import_key_failure_unavailable: bool,
    /// SubtleCrypto.deriveBits 拒绝时，密码验证与哈希生成均 fail closed。
    derive_bits_failure_unavailable: bool,
}

/// 通过真实 Workers Web Crypto 与 CSPRNG 检查生产 PBKDF2 候选适配器。
///
/// 该入口仅在显式启用 poc-kdf-tests feature 的隔离 Worker 中存在；
/// 输入为固定合成数据，响应不回显密码、随机 Salt、哈希或初始凭据。
#[route(GET "/__test/kdf-candidate")]
pub async fn test_kdf_candidate_runtime(
    _cx: &Cx,
) -> Result<(StatusCode, Json<KdfCandidateSmokeResponse>)> {
    let candidate = WorkerPbkdf2Candidate::default();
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

    // 先由真实 Runtime 生成有效哈希，故障注入只替换后续 Web Crypto 调用。
    let failure_test_hash = match candidate.hash_password(password).await {
        Ok(hash) => hash,
        Err(_) => return smoke_failure(),
    };

    // 故障注入回调由 Wasm 编译期 Closure 提供；Workers 请求阶段禁止动态 new Function。
    let csprng_mock = SendWrapper::new(mock_crypto(
        get_random_values_failure_mock(),
        resolved_import_key_mock(),
        resolved_derive_bits_mock(),
    ));
    let csprng_candidate =
        WorkerPbkdf2Candidate::with_crypto_for_test(csprng_mock.0.crypto.clone());
    let csprng_failure_unavailable = matches!(
        csprng_candidate.hash_password(password).await,
        Err(teamwork_identity_application::password_change::PasswordHashError::Unavailable)
    ) && matches!(
        csprng_candidate.issue().await,
        Err(teamwork_identity_application::account_creation::CredentialIssueError::Unavailable)
    );

    let import_key_mock = SendWrapper::new(mock_crypto(
        get_random_values_fill_mock(7),
        rejected_import_key_mock("mock importKey failure"),
        resolved_derive_bits_mock(),
    ));
    let import_key_candidate =
        WorkerPbkdf2Candidate::with_crypto_for_test(import_key_mock.0.crypto.clone());
    let import_key_failure_unavailable = matches!(
        import_key_candidate
            .verify_password(password, Some(&failure_test_hash))
            .await,
        Err(PasswordVerificationError::Unavailable)
    ) && matches!(
        import_key_candidate.hash_password(password).await,
        Err(teamwork_identity_application::password_change::PasswordHashError::Unavailable)
    );

    let derive_bits_mock = SendWrapper::new(mock_crypto(
        get_random_values_fill_mock(9),
        resolved_import_key_mock(),
        rejected_derive_bits_mock("mock deriveBits failure"),
    ));
    let derive_bits_candidate =
        WorkerPbkdf2Candidate::with_crypto_for_test(derive_bits_mock.0.crypto.clone());
    let derive_bits_failure_unavailable = matches!(
        derive_bits_candidate
            .verify_password(password, Some(&failure_test_hash))
            .await,
        Err(PasswordVerificationError::Unavailable)
    ) && matches!(
        derive_bits_candidate.hash_password(password).await,
        Err(teamwork_identity_application::password_change::PasswordHashError::Unavailable)
    );

    let response = KdfCandidateSmokeResponse {
        ok: randomized_salt
            && versioned_hash_format
            && correct_password_verified
            && incorrect_password_rejected
            && unknown_account_dummy_verification
            && corrupt_hash_rejected
            && initial_credential_round_trip
            && csprng_failure_unavailable
            && import_key_failure_unavailable
            && derive_bits_failure_unavailable,
        randomized_salt,
        versioned_hash_format,
        correct_password_verified,
        incorrect_password_rejected,
        unknown_account_dummy_verification,
        corrupt_hash_rejected,
        initial_credential_round_trip,
        csprng_failure_unavailable,
        import_key_failure_unavailable,
        derive_bits_failure_unavailable,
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
            csprng_failure_unavailable: false,
            import_key_failure_unavailable: false,
            derive_bits_failure_unavailable: false,
        }),
    ))
}
/// 隔离测试中可由 Worker Runtime 安全调用的编译期 Web Crypto mock。
struct MockCrypto {
    /// 提供给候选适配器的替代 Crypto 对象。
    crypto: JsValue,
    /// 保留 getRandomValues 闭包，确保异步调用期间回调仍然有效。
    _get_random_values: GetRandomValuesMock,
    /// 保留 importKey 闭包。
    _import_key: ImportKeyMock,
    /// 保留 deriveBits 闭包。
    _derive_bits: DeriveBitsMock,
}

type GetRandomValuesMock =
    Closure<dyn FnMut(JsValue) -> std::result::Result<JsValue, JsValue>>;
type ImportKeyMock =
    Closure<dyn FnMut(JsValue, JsValue, JsValue, JsValue, JsValue) -> Promise>;
type DeriveBitsMock = Closure<dyn FnMut(JsValue, JsValue, JsValue) -> Promise>;

/// 构造同步抛出异常的 CSPRNG mock，覆盖 getRandomValues 故障。
fn get_random_values_failure_mock() -> GetRandomValuesMock {
    Closure::new(|_array: JsValue| {
        Err(JsValue::from_str("mock getRandomValues failure"))
    })
}

/// 构造填充固定字节的 CSPRNG mock，仅用于后续 Web Crypto 故障注入。
fn get_random_values_fill_mock(fill_byte: u8) -> GetRandomValuesMock {
    Closure::new(move |array: JsValue| {
        let bytes = Uint8Array::new(&array);
        let length = bytes.length();
        bytes.fill(fill_byte, 0, length);
        Ok(array)
    })
}

/// 构造返回 rejected Promise 的 importKey mock。
fn rejected_import_key_mock(message: &'static str) -> ImportKeyMock {
    Closure::new(move |_, _, _, _, _| Promise::reject(&JsValue::from_str(message)))
}

/// 构造成功解析的 importKey mock，返回隔离 CryptoKey 占位对象。
fn resolved_import_key_mock() -> ImportKeyMock {
    Closure::new(|_, _, _, _, _| {
        let key: JsValue = Object::new().into();
        Promise::resolve(&key)
    })
}

/// 构造返回 rejected Promise 的 deriveBits mock。
fn rejected_derive_bits_mock(message: &'static str) -> DeriveBitsMock {
    Closure::new(move |_, _, _| Promise::reject(&JsValue::from_str(message)))
}

/// 构造成功解析的 deriveBits mock。
fn resolved_derive_bits_mock() -> DeriveBitsMock {
    Closure::new(|_, _, _| {
        let bits: JsValue = Uint8Array::new_with_length(32).into();
        Promise::resolve(&bits)
    })
}

/// 创建隔离 Web Crypto 对象，并持有全部回调生命周期直到故障断言结束。
fn mock_crypto(
    get_random_values: GetRandomValuesMock,
    import_key: ImportKeyMock,
    derive_bits: DeriveBitsMock,
) -> MockCrypto {
    let subtle = Object::new();
    Reflect::set(
        &subtle,
        &JsValue::from_str("importKey"),
        import_key.as_ref(),
    )
    .expect("必须设置隔离 importKey mock");
    Reflect::set(
        &subtle,
        &JsValue::from_str("deriveBits"),
        derive_bits.as_ref(),
    )
    .expect("必须设置隔离 deriveBits mock");

    let crypto = Object::new();
    Reflect::set(
        &crypto,
        &JsValue::from_str("getRandomValues"),
        get_random_values.as_ref(),
    )
    .expect("必须设置隔离 getRandomValues mock");
    Reflect::set(&crypto, &JsValue::from_str("subtle"), subtle.as_ref())
        .expect("必须设置隔离 SubtleCrypto mock");

    MockCrypto {
        crypto: crypto.into(),
        _get_random_values: get_random_values,
        _import_key: import_key,
        _derive_bits: derive_bits,
    }
}
