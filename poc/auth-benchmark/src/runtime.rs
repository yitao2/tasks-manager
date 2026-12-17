//! Cloudflare Workers 基准测试入口。
//!
//! 此入口仅使用硬编码的合成测试向量，不接受用户提交的密码。

use crate::{KdfAlgorithm, derive};
use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use worker::*;

/// 使用 Cloudflare Workers 原生 Web Crypto 执行 PBKDF2-HMAC-SHA256。
async fn derive_pbkdf2_webcrypto(
    password: &[u8],
    salt: &[u8],
) -> std::result::Result<Vec<u8>, String> {
    let global = js_sys::global();
    let crypto = Reflect::get(&global, &JsValue::from_str("crypto"))
        .map_err(|error| format!("读取 crypto 失败：{error:?}"))?;
    let subtle = Reflect::get(&crypto, &JsValue::from_str("subtle"))
        .map_err(|error| format!("读取 crypto.subtle 失败：{error:?}"))?;

    let import_key = Reflect::get(&subtle, &JsValue::from_str("importKey"))
        .map_err(|error| format!("读取 importKey 失败：{error:?}"))?
        .dyn_into::<Function>()
        .map_err(|error| format!("importKey 不是函数：{error:?}"))?;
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
        .map_err(|error| format!("导入 PBKDF2 密钥失败：{error:?}"))?;
    let base_key = JsFuture::from(Promise::from(key_promise))
        .await
        .map_err(|error| format!("等待 PBKDF2 密钥导入失败：{error:?}"))?;

    let algorithm = Object::new();
    Reflect::set(
        &algorithm,
        &JsValue::from_str("name"),
        &JsValue::from_str("PBKDF2"),
    )
    .map_err(|error| format!("设置算法名称失败：{error:?}"))?;
    Reflect::set(
        &algorithm,
        &JsValue::from_str("salt"),
        &Uint8Array::from(salt).into(),
    )
    .map_err(|error| format!("设置 salt 失败：{error:?}"))?;
    Reflect::set(
        &algorithm,
        &JsValue::from_str("iterations"),
        &JsValue::from_f64(600_000.0),
    )
    .map_err(|error| format!("设置迭代次数失败：{error:?}"))?;
    Reflect::set(
        &algorithm,
        &JsValue::from_str("hash"),
        &JsValue::from_str("SHA-256"),
    )
    .map_err(|error| format!("设置摘要算法失败：{error:?}"))?;

    let derive_bits = Reflect::get(&subtle, &JsValue::from_str("deriveBits"))
        .map_err(|error| format!("读取 deriveBits 失败：{error:?}"))?
        .dyn_into::<Function>()
        .map_err(|error| format!("deriveBits 不是函数：{error:?}"))?;
    let bits_promise = derive_bits
        .call3(&subtle, &algorithm, &base_key, &JsValue::from_f64(256.0))
        .map_err(|error| format!("调用 deriveBits 失败：{error:?}"))?;
    let bits = JsFuture::from(Promise::from(bits_promise))
        .await
        .map_err(|error| format!("等待 PBKDF2 派生失败：{error:?}"))?;

    Ok(Uint8Array::new(&bits).to_vec())
}

/// 根据路径分别执行单个算法，避免将多个 KDF 的 CPU/内存成本混在同一请求中。
#[event(fetch)]
pub async fn main(request: Request, _env: Env, _context: Context) -> Result<Response> {
    let path = request.url()?.path().to_owned();
    let password = b"synthetic-password-for-benchmark-only";
    let salt = b"teamwork-benchmark-salt";
    let started = web_time::Instant::now();

    let result = match path.as_str() {
        "/bench/argon2id" => derive(KdfAlgorithm::Argon2id, password, salt),
        "/bench/scrypt" => derive(KdfAlgorithm::Scrypt, password, salt),
        "/bench/pbkdf2-webcrypto" => derive_pbkdf2_webcrypto(password, salt).await,
        _ => {
            return Response::ok(
                "Auth benchmark POC\\nUse /bench/argon2id, /bench/scrypt, or /bench/pbkdf2-webcrypto.\\nOnly synthetic inputs are used. Wall time is not Cloudflare CPU time.\\n",
            );
        }
    };

    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    match result {
        Ok(output) => Response::ok(format!(
            "ok, output_bytes={}, wall_time_ms={elapsed_ms:.3}\\n",
            output.len()
        )),
        Err(error) => Response::error(error, 500),
    }
}
