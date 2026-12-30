//! 尚未获批的 Web Crypto PBKDF2 候选适配器。
//!
//! 本实现固定为 PBKDF2-HMAC-SHA256 / 60,000 次迭代 / 32 字节输出，
//! 使用 Workers Web Crypto 与 CSPRNG，不接受数据库或客户端指定参数。
//! 在 BLK-001/013 的真实 Workers Free CPU/内存/并发验收和算法批准前，
//! 正式 API 必须继续注入 WorkerKdfGate，不得使用本候选适配器。

use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
use subtle::ConstantTimeEq;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use worker::send::SendFuture;
#[cfg(feature = "poc-kdf-tests")]
use worker::send::SendWrapper;

use teamwork_identity_application::{
    account_creation::{CredentialIssueError, InitialCredential, InitialCredentialIssuer},
    login::{PasswordVerificationError, PasswordVerifier},
    password_change::{PasswordHashError, PasswordHashGenerator},
};

const PBKDF2_ITERATIONS: u32 = 60_000;
const DERIVED_KEY_BYTES: usize = 32;
const SALT_BYTES: usize = 16;
const INITIAL_PASSWORD_BYTES: usize = 24;
const HASH_PREFIX: &str = "$teamwork$pbkdf2-sha256$v=1$i=60000$";
const DUMMY_PASSWORD: &[u8] = b"teamwork-dummy-password-v1";
const DUMMY_SALT: &[u8] = b"teamwork-dummy-auth-v1";

/// 固定参数的 Web Crypto PBKDF2 候选适配器；目前不接入正式 API。
#[derive(Default)]
pub(crate) struct WorkerPbkdf2Candidate {
    #[cfg(feature = "poc-kdf-tests")]
    crypto_override: Option<SendWrapper<JsValue>>,
}

impl WorkerPbkdf2Candidate {
    /// 为隔离 Runtime 故障注入构造带有替代 Web Crypto 对象的候选适配器。
    #[cfg(feature = "poc-kdf-tests")]
    pub(crate) fn with_crypto_for_test(crypto: JsValue) -> Self {
        Self {
            crypto_override: Some(SendWrapper::new(crypto)),
        }
    }

    /// 读取真实 Workers Web Crypto，或使用隔离测试提供的故障注入对象。
    fn crypto(&self) -> Result<JsValue, ()> {
        #[cfg(feature = "poc-kdf-tests")]
        if let Some(crypto) = &self.crypto_override {
            return Ok(crypto.0.clone());
        }

        let global = js_sys::global();
        Reflect::get(&global, &JsValue::from_str("crypto")).map_err(|_| ())
    }

    /// 使用 Workers CSPRNG 生成固定长度随机字节。
    async fn random_bytes(&self, length: usize) -> Result<Vec<u8>, ()> {
        if length == 0 || length > 65_536 {
            return Err(());
        }

        let crypto = self.crypto()?;
        let get_random_values = Reflect::get(&crypto, &JsValue::from_str("getRandomValues"))
            .map_err(|_| ())?
            .dyn_into::<Function>()
            .map_err(|_| ())?;
        let bytes = Uint8Array::new_with_length(u32::try_from(length).map_err(|_| ())?);
        let bytes_value: JsValue = bytes.clone().into();
        get_random_values
            .call1(&crypto, &bytes_value)
            .map_err(|_| ())?;
        Ok(bytes.to_vec())
    }

    /// 使用 Workers 原生 SubtleCrypto 执行 60,000 次 PBKDF2-HMAC-SHA256 测试参数。
    async fn derive(&self, password: &[u8], salt: &[u8]) -> Result<[u8; DERIVED_KEY_BYTES], ()> {
        let crypto = self.crypto()?;
        SendFuture::new(async move {
            if password.is_empty()
                || password.len() > 1_024
                || salt.len() < SALT_BYTES
                || salt.len() > 64
            {
                return Err(());
            }

            let subtle = Reflect::get(&crypto, &JsValue::from_str("subtle")).map_err(|_| ())?;

            let import_key = Reflect::get(&subtle, &JsValue::from_str("importKey"))
                .map_err(|_| ())?
                .dyn_into::<Function>()
                .map_err(|_| ())?;
            let usages = Array::new();
            usages.push(&JsValue::from_str("deriveBits"));
            let key_promise = import_key
                .call5(
                    &subtle,
                    &JsValue::from_str("raw"),
                    &Uint8Array::from(password).into(),
                    &JsValue::from_str("PBKDF2"),
                    &JsValue::FALSE,
                    &usages.into(),
                )
                .map_err(|_| ())?;
            let base_key = JsFuture::from(Promise::from(key_promise))
                .await
                .map_err(|_| ())?;

            let algorithm = Object::new();
            Reflect::set(
                &algorithm,
                &JsValue::from_str("name"),
                &JsValue::from_str("PBKDF2"),
            )
            .map_err(|_| ())?;
            Reflect::set(
                &algorithm,
                &JsValue::from_str("salt"),
                &Uint8Array::from(salt).into(),
            )
            .map_err(|_| ())?;
            Reflect::set(
                &algorithm,
                &JsValue::from_str("iterations"),
                &JsValue::from_f64(f64::from(PBKDF2_ITERATIONS)),
            )
            .map_err(|_| ())?;
            Reflect::set(
                &algorithm,
                &JsValue::from_str("hash"),
                &JsValue::from_str("SHA-256"),
            )
            .map_err(|_| ())?;

            let derive_bits = Reflect::get(&subtle, &JsValue::from_str("deriveBits"))
                .map_err(|_| ())?
                .dyn_into::<Function>()
                .map_err(|_| ())?;
            let bits_promise = derive_bits
                .call3(
                    &subtle,
                    &algorithm,
                    &base_key,
                    &JsValue::from_f64((DERIVED_KEY_BYTES * 8) as f64),
                )
                .map_err(|_| ())?;
            let bits = JsFuture::from(Promise::from(bits_promise))
                .await
                .map_err(|_| ())?;
            let output = Uint8Array::new(&bits).to_vec();
            output.try_into().map_err(|_| ())
        })
        .await
    }

    /// 将固定长度字节编码为小写十六进制。
    fn encode_hex(bytes: &[u8]) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut output = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            output.push(char::from(HEX[usize::from(byte >> 4)]));
            output.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
        output
    }

    /// 严格解析小写十六进制；不接受空白、分隔符或长度变化。
    fn decode_hex<const N: usize>(value: &str) -> Option<[u8; N]> {
        let bytes = value.as_bytes();
        if bytes.len() != N * 2 {
            return None;
        }

        let mut output = [0_u8; N];
        // 长度已按 N * 2 校验；仍拒绝残余字节，避免后续调整时静默忽略尾部。
        let (pairs, remainder) = bytes.as_chunks::<2>();
        if !remainder.is_empty() {
            return None;
        }
        for (index, pair) in pairs.iter().enumerate() {
            let high = Self::hex_nibble(pair[0])?;
            let low = Self::hex_nibble(pair[1])?;
            output[index] = (high << 4) | low;
        }
        Some(output)
    }

    fn hex_nibble(value: u8) -> Option<u8> {
        match value {
            b'0'..=b'9' => Some(value - b'0'),
            b'a'..=b'f' => Some(value - b'a' + 10),
            _ => None,
        }
    }

    /// 只接受唯一固定版本、算法与工作因子的哈希编码。
    fn parse_hash(value: &str) -> Result<([u8; SALT_BYTES], [u8; DERIVED_KEY_BYTES]), ()> {
        let mut parts = value.split('$');
        if parts.next() != Some("")
            || parts.next() != Some("teamwork")
            || parts.next() != Some("pbkdf2-sha256")
            || parts.next() != Some("v=1")
            || parts.next() != Some("i=60000")
        {
            return Err(());
        }

        let salt = Self::decode_hex::<SALT_BYTES>(parts.next().ok_or(())?).ok_or(())?;
        let expected = Self::decode_hex::<DERIVED_KEY_BYTES>(parts.next().ok_or(())?).ok_or(())?;
        if parts.next().is_some() {
            return Err(());
        }
        Ok((salt, expected))
    }

    /// 使用随机 salt 和固定参数生成版本化哈希文本。
    async fn encode_password(&self, password: &[u8]) -> Result<String, ()> {
        if password.len() < 12 || password.len() > 1_024 {
            return Err(());
        }
        let salt = self.random_bytes(SALT_BYTES).await?;
        let derived = self.derive(password, &salt).await?;
        let mut encoded = String::from(HASH_PREFIX);
        encoded.push_str(&Self::encode_hex(&salt));
        encoded.push('$');
        encoded.push_str(&Self::encode_hex(&derived));
        Ok(encoded)
    }

    /// 生成一次性高熵初始密码；明文只交给当前 HTTP 成功响应。
    async fn issue_initial_credential(&self) -> Result<InitialCredential, ()> {
        let random = self.random_bytes(INITIAL_PASSWORD_BYTES).await?;
        let initial_password = Self::encode_hex(&random);
        let password_hash = self.encode_password(initial_password.as_bytes()).await?;
        Ok(InitialCredential {
            initial_password,
            password_hash,
        })
    }
}

impl PasswordVerifier for WorkerPbkdf2Candidate {
    async fn verify_password(
        &self,
        password: &[u8],
        stored_hash: Option<&str>,
    ) -> Result<bool, PasswordVerificationError> {
        let Some(stored_hash) = stored_hash else {
            // 未知/禁用/归档账号使用固定 dummy salt 执行相同工作因子。
            self.derive(DUMMY_PASSWORD, DUMMY_SALT)
                .await
                .map_err(|_| PasswordVerificationError::Unavailable)?;
            return Ok(false);
        };

        let (salt, expected) = Self::parse_hash(stored_hash)
            .map_err(|_| PasswordVerificationError::InvalidEncoding)?;
        let actual = self
            .derive(password, &salt)
            .await
            .map_err(|_| PasswordVerificationError::Unavailable)?;
        Ok(bool::from(actual[..].ct_eq(&expected[..])))
    }
}

impl PasswordHashGenerator for WorkerPbkdf2Candidate {
    async fn hash_password(&self, password: &[u8]) -> Result<String, PasswordHashError> {
        self.encode_password(password)
            .await
            .map_err(|_| PasswordHashError::Unavailable)
    }
}

impl InitialCredentialIssuer for WorkerPbkdf2Candidate {
    async fn issue(&self) -> Result<InitialCredential, CredentialIssueError> {
        self.issue_initial_credential()
            .await
            .map_err(|_| CredentialIssueError::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_hash() -> String {
        let salt = [0xab; SALT_BYTES];
        let derived = [0xcd; DERIVED_KEY_BYTES];
        format!(
            "{HASH_PREFIX}{}${}",
            WorkerPbkdf2Candidate::encode_hex(&salt),
            WorkerPbkdf2Candidate::encode_hex(&derived),
        )
    }

    #[test]
    fn hex_encoding_round_trips_fixed_length_bytes() {
        let bytes = [0x00, 0x12, 0xab, 0xff];
        let encoded = WorkerPbkdf2Candidate::encode_hex(&bytes);

        assert_eq!(encoded, "0012abff");
        assert_eq!(
            WorkerPbkdf2Candidate::decode_hex::<4>(&encoded),
            Some(bytes),
        );
    }

    #[test]
    fn hex_decoder_rejects_uppercase_invalid_and_wrong_lengths() {
        for value in ["00AB", "00xz", "0", "000000"] {
            assert_eq!(
                WorkerPbkdf2Candidate::decode_hex::<2>(value),
                None,
                "必须拒绝非规范十六进制：{value}",
            );
        }
    }

    #[test]
    fn hash_parser_accepts_only_the_fixed_algorithm_parameters_and_lengths() {
        let valid = valid_hash();
        let salt = [0xab; SALT_BYTES];
        let derived = [0xcd; DERIVED_KEY_BYTES];
        assert_eq!(
            WorkerPbkdf2Candidate::parse_hash(&valid),
            Ok((salt, derived)),
        );

        let salt_hex = WorkerPbkdf2Candidate::encode_hex(&salt);
        let derived_hex = WorkerPbkdf2Candidate::encode_hex(&derived);
        let invalid_values = [
            valid.replace("pbkdf2-sha256", "scrypt"),
            valid.replace("v=1", "v=2"),
            valid.replace("i=60000", "i=60001"),
            format!("{HASH_PREFIX}00${derived_hex}"),
            format!("{HASH_PREFIX}{salt_hex}00${derived_hex}"),
            format!("{HASH_PREFIX}{salt_hex}$00"),
            format!(
                "{HASH_PREFIX}{}${derived_hex}",
                salt_hex.to_ascii_uppercase(),
            ),
            format!("{HASH_PREFIX}{}${derived_hex}", "z".repeat(SALT_BYTES * 2)),
            format!("{valid}$extra"),
        ];

        for invalid in invalid_values {
            assert!(
                WorkerPbkdf2Candidate::parse_hash(&invalid).is_err(),
                "必须拒绝不兼容哈希编码：{invalid}",
            );
        }
    }
}
