//! Cloudflare Workers 基准测试入口。
//!
//! 此入口仅使用硬编码的合成测试向量，不接受用户提交的密码。

use crate::{derive, KdfAlgorithm};
use worker::*;

/// 执行一次合成数据基准请求。
#[event(fetch)]
pub async fn main(_request: Request, _env: Env, _context: Context) -> Result<Response> {
    let password = b"synthetic-password-for-benchmark-only";
    let salt = b"teamwork-benchmark-salt";
    let candidates = [
        ("argon2id", KdfAlgorithm::Argon2id),
        ("scrypt", KdfAlgorithm::Scrypt),
        ("pbkdf2_sha256", KdfAlgorithm::Pbkdf2Sha256),
    ];

    let mut report = String::from(
        "POC only: wall-clock timings are not Cloudflare CPU-time measurements.\n",
    );

    for (name, algorithm) in candidates {
        let started = web_time::Instant::now();
        let result = derive(algorithm, password, salt);
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        match result {
            Ok(output) => {
                report.push_str(&format!(
                    "{name}: ok, output_bytes={}, wall_time_ms={elapsed_ms:.3}\n",
                    output.len()
                ));
            }
            Err(error) => {
                report.push_str(&format!("{name}: error={error}\n"));
            }
        }
    }

    Response::ok(report)
}
