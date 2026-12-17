//! TeamWork 密码派生算法基准验证库。
//!
//! 本 crate 只使用合成测试输入，不处理真实用户凭据。

use argon2::{Algorithm, Argon2, Params as Argon2Params, Version};
#[cfg(target_arch = "wasm32")]
mod runtime;

/// 密码派生算法候选。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KdfAlgorithm {
    /// Argon2id，使用 OWASP 建议的 19 MiB / t=2 / p=1 基线。
    Argon2id,
    /// scrypt，使用 OWASP 建议的 N=2^17 / r=8 / p=1 基线。
    Scrypt,
}

/// 使用固定的安全参数执行候选密码派生算法。
///
/// 该函数只用于 POC 基准测试；调用方必须提供合成密码和测试 salt。
/// 生产认证不得复用固定 salt，也不得将本函数直接作为生产凭据存储接口。
pub fn derive(algorithm: KdfAlgorithm, password: &[u8], salt: &[u8]) -> Result<Vec<u8>, String> {
    let mut output = vec![0_u8; 32];

    match algorithm {
        KdfAlgorithm::Argon2id => {
            let params = Argon2Params::new(19 * 1024, 2, 1, Some(output.len()))
                .map_err(|error| format!("Argon2id 参数无效：{error}"))?;
            let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
            argon2
                .hash_password_into(password, salt, &mut output)
                .map_err(|error| format!("Argon2id 派生失败：{error}"))?;
        }
        KdfAlgorithm::Scrypt => {
            let params = scrypt::Params::new(17, 8, 1)
                .map_err(|error| format!("scrypt 参数无效：{error}"))?;
            scrypt::scrypt(password, salt, &params, &mut output)
                .map_err(|error| format!("scrypt 派生失败：{error}"))?;
        }
    }

    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::{KdfAlgorithm, derive};

    const PASSWORD: &[u8] = b"synthetic-password-for-benchmark-only";
    const SALT: &[u8] = b"teamwork-benchmark-salt";

    #[test]
    fn each_candidate_returns_a_32_byte_derived_key() {
        for algorithm in [KdfAlgorithm::Argon2id, KdfAlgorithm::Scrypt] {
            let output =
                derive(algorithm, PASSWORD, SALT).expect("候选算法应能使用固定测试参数完成派生");
            assert_eq!(output.len(), 32);
        }
    }

    #[test]
    fn candidates_match_independent_reference_vectors() {
        let argon2id = derive(KdfAlgorithm::Argon2id, PASSWORD, SALT)
            .expect("Argon2id 参考向量应能完成派生");
        let scrypt = derive(KdfAlgorithm::Scrypt, PASSWORD, SALT)
            .expect("scrypt 参考向量应能完成派生");

        assert_eq!(
            to_hex(&argon2id),
            "f50c13ff1f0910601a7ea59057f5228d6cb21afd1d61c3997f91f894ce4a74ab"
        );
        assert_eq!(
            to_hex(&scrypt),
            "c2f0d5a2db595c5cf0c19417fbf88e8caf6f570ad167debacc6b7497003e5683"
        );
    }

    fn to_hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn same_inputs_produce_same_output_for_each_candidate() {
        for algorithm in [KdfAlgorithm::Argon2id, KdfAlgorithm::Scrypt] {
            let first = derive(algorithm, PASSWORD, SALT).expect("首次派生应成功");
            let second = derive(algorithm, PASSWORD, SALT).expect("重复派生应成功");
            assert_eq!(first, second);
        }
    }

    #[test]
    fn different_passwords_produce_different_outputs() {
        for algorithm in [KdfAlgorithm::Argon2id, KdfAlgorithm::Scrypt] {
            let first = derive(algorithm, PASSWORD, SALT).expect("首次派生应成功");
            let second = derive(algorithm, b"different-synthetic-password", SALT)
                .expect("不同密码派生应成功");
            assert_ne!(first, second);
        }
    }

    #[test]
    fn different_salts_produce_different_outputs() {
        for algorithm in [KdfAlgorithm::Argon2id, KdfAlgorithm::Scrypt] {
            let first = derive(algorithm, PASSWORD, b"salt-one").expect("首次派生应成功");
            let second = derive(algorithm, PASSWORD, b"salt-two").expect("重复派生应成功");
            assert_ne!(first, second);
        }
    }
}
