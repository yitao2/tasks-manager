//! Password verifier selected for the Worker runtime.
//!
//! This implements the user's explicit MD5 decision with a fresh 128-bit salt
//! and a versioned encoding. MD5 is fast and unsuitable for password storage.
//! The risk is documented and accepted by the system owner. Keep the format
//! versioned so a future migration can identify and replace these hashes.

use js_sys::{Function, Uint8Array};
use md5::{Digest, Md5};
use subtle::ConstantTimeEq;
use wasm_bindgen::{JsCast, JsValue};

use teamwork_identity_application::{
    account_creation::{CredentialIssueError, InitialCredential, InitialCredentialIssuer},
    login::{PasswordVerificationError, PasswordVerifier},
    password_change::{PasswordHashError, PasswordHashGenerator},
};

const SALT_BYTES: usize = 16;
const DIGEST_BYTES: usize = 16;
const INITIAL_PASSWORD_BYTES: usize = 24;
const HASH_PREFIX: &str = "$teamwork$md5$v=1$";
const DUMMY_PASSWORD: &[u8] = b"teamwork-dummy-password-v1";
const DUMMY_SALT: [u8; SALT_BYTES] = [0x5a; SALT_BYTES];

/// MD5 password adapter, enabled by explicit product-owner decision.
#[derive(Default)]
pub struct WorkerKdfGate;

impl WorkerKdfGate {
    fn random_bytes(length: usize) -> Result<Vec<u8>, ()> {
        if length == 0 || length > 65_536 {
            return Err(());
        }
        let global = js_sys::global();
        let crypto = js_sys::Reflect::get(&global, &JsValue::from_str("crypto")).map_err(|_| ())?;
        let get_random_values =
            js_sys::Reflect::get(&crypto, &JsValue::from_str("getRandomValues"))
                .map_err(|_| ())?
                .dyn_into::<Function>()
                .map_err(|_| ())?;
        let bytes = Uint8Array::new_with_length(u32::try_from(length).map_err(|_| ())?);
        get_random_values
            .call1(&crypto, &bytes.clone().into())
            .map_err(|_| ())?;
        Ok(bytes.to_vec())
    }

    fn derive(password: &[u8], salt: &[u8]) -> Result<[u8; DIGEST_BYTES], ()> {
        if password.is_empty() || password.len() > 1_024 || salt.len() != SALT_BYTES {
            return Err(());
        }
        let mut hasher = Md5::new();
        hasher.update(b"teamwork-password-v1\0");
        hasher.update(salt);
        hasher.update(password);
        Ok(hasher.finalize().into())
    }

    fn encode_hex(bytes: &[u8]) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut output = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            output.push(char::from(HEX[usize::from(byte >> 4)]));
            output.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
        output
    }

    fn decode_hex<const N: usize>(value: &str) -> Option<[u8; N]> {
        let bytes = value.as_bytes();
        if bytes.len() != N * 2 {
            return None;
        }
        let mut output = [0_u8; N];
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

    fn parse_hash(value: &str) -> Result<([u8; SALT_BYTES], [u8; DIGEST_BYTES]), ()> {
        let mut parts = value.split('$');
        if parts.next() != Some("")
            || parts.next() != Some("teamwork")
            || parts.next() != Some("md5")
            || parts.next() != Some("v=1")
        {
            return Err(());
        }
        let salt = Self::decode_hex::<SALT_BYTES>(parts.next().ok_or(())?).ok_or(())?;
        let digest = Self::decode_hex::<DIGEST_BYTES>(parts.next().ok_or(())?).ok_or(())?;
        if parts.next().is_some() {
            return Err(());
        }
        Ok((salt, digest))
    }

    fn encode_password(password: &[u8]) -> Result<String, ()> {
        if password.len() < 12 || password.len() > 1_024 {
            return Err(());
        }
        let salt = Self::random_bytes(SALT_BYTES)?;
        let digest = Self::derive(password, &salt)?;
        Ok(format!(
            "{HASH_PREFIX}{}${}",
            Self::encode_hex(&salt),
            Self::encode_hex(&digest),
        ))
    }

    fn issue_initial_credential() -> Result<InitialCredential, ()> {
        let random = Self::random_bytes(INITIAL_PASSWORD_BYTES)?;
        let initial_password = Self::encode_hex(&random);
        let password_hash = Self::encode_password(initial_password.as_bytes())?;
        Ok(InitialCredential {
            initial_password,
            password_hash,
        })
    }
}

impl PasswordVerifier for WorkerKdfGate {
    async fn verify_password(
        &self,
        password: &[u8],
        stored_hash: Option<&str>,
    ) -> Result<bool, PasswordVerificationError> {
        let (password, salt, expected) = match stored_hash {
            Some(encoded) => {
                let (salt, expected) = Self::parse_hash(encoded)
                    .map_err(|_| PasswordVerificationError::InvalidEncoding)?;
                (password, salt, expected)
            }
            None => (DUMMY_PASSWORD, DUMMY_SALT, [0; DIGEST_BYTES]),
        };
        let actual =
            Self::derive(password, &salt).map_err(|_| PasswordVerificationError::Unavailable)?;
        if stored_hash.is_none() {
            return Ok(false);
        }
        Ok(bool::from(actual.ct_eq(&expected)))
    }
}

impl PasswordHashGenerator for WorkerKdfGate {
    async fn hash_password(&self, password: &[u8]) -> Result<String, PasswordHashError> {
        Self::encode_password(password).map_err(|_| PasswordHashError::Unavailable)
    }
}

impl InitialCredentialIssuer for WorkerKdfGate {
    async fn issue(&self) -> Result<InitialCredential, CredentialIssueError> {
        Self::issue_initial_credential().map_err(|_| CredentialIssueError::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_encoding_is_versioned_and_parser_is_strict() {
        let salt = [0xabu8; SALT_BYTES];
        let digest = [0xcdu8; DIGEST_BYTES];
        let encoded = format!(
            "{HASH_PREFIX}{}${}",
            WorkerKdfGate::encode_hex(&salt),
            WorkerKdfGate::encode_hex(&digest),
        );
        assert_eq!(WorkerKdfGate::parse_hash(&encoded), Ok((salt, digest)));
        assert!(WorkerKdfGate::parse_hash(&format!("{encoded}$extra")).is_err());
        assert!(WorkerKdfGate::parse_hash(&encoded.replace("md5", "md4")).is_err());
    }

    #[test]
    fn digest_uses_md5_and_is_salted() {
        let first = WorkerKdfGate::derive(b"example password", &[1; SALT_BYTES]).unwrap();
        let second = WorkerKdfGate::derive(b"example password", &[2; SALT_BYTES]).unwrap();
        assert_ne!(first, second);
        assert_eq!(first.len(), DIGEST_BYTES);
    }
}
