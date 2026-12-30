//! Cloudflare Workers PBKDF2-HMAC-SHA256 基准入口。
//!
//! 此入口只使用硬编码的合成测试向量，不接受用户提交的密码。

use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use worker::*;

/// PBKDF2-HMAC-SHA256 / 60,000 iterations 的独立固定参考输出。
const PBKDF2_ITERATIONS: u32 = 60_000;
const PBKDF2_REFERENCE_OUTPUT: [u8; 32] = [
    0x81, 0xc3, 0x42, 0xfe, 0xe7, 0x9f, 0x9f, 0xb0, 0xd3, 0x56, 0xc5, 0x7b, 0xad, 0x68, 0x4f, 0x18,
    0x17, 0xf1, 0x11, 0x1f, 0x0e, 0x8f, 0xfe, 0x51, 0xdf, 0x4a, 0x55, 0x15, 0xe6, 0xf9, 0x40, 0x3e,
];

/// 比较本次 Preview 请求令牌，避免普通字符串比较提前暴露首个不匹配位置。
fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    let mut difference = u8::from(left.len() != right.len());
    let max_len = left.len().max(right.len());
    for index in 0..max_len {
        let left_byte = left.get(index).copied().unwrap_or_default();
        let right_byte = right.get(index).copied().unwrap_or_default();
        difference |= left_byte ^ right_byte;
    }
    difference == 0
}

/// Preview 配置要求请求认证时，缺失 Secret 必须 fail closed。
fn authorize_preview_request(request: &Request, env: &Env) -> Result<Option<Response>> {
    let require_auth = env
        .var("BENCHMARK_REQUIRE_AUTH")
        .ok()
        .map(|value| value.to_string());
    if !crate::preview_auth_configured(require_auth.as_deref()) {
        return Ok(Some(Response::error(
            "benchmark authentication must be explicitly enabled",
            503,
        )?));
    }

    let expires_at = env
        .var("BENCHMARK_AUTH_EXPIRES_AT")
        .ok()
        .and_then(|value| value.to_string().parse::<u64>().ok());
    let now_seconds = (js_sys::Date::now() / 1_000.0) as u64;
    if expires_at.is_none_or(|deadline| now_seconds >= deadline) {
        return Ok(Some(Response::error(
            "benchmark authentication has expired or is not configured",
            503,
        )?));
    }

    let expected = match env.secret("BENCHMARK_BEARER_TOKEN") {
        Ok(secret) => secret.to_string(),
        Err(_) => {
            return Ok(Some(Response::error(
                "benchmark authentication is not configured",
                503,
            )?));
        }
    };
    let supplied = request.headers().get("Authorization")?.unwrap_or_default();
    let expected_header = format!("Bearer {expected}");
    if !constant_time_eq(supplied.as_bytes(), expected_header.as_bytes()) {
        return Ok(Some(Response::error("unauthorized", 401)?));
    }
    Ok(None)
}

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
        &JsValue::from_f64(f64::from(PBKDF2_ITERATIONS)),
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

    let output = Uint8Array::new(&bits).to_vec();
    if output.as_slice() != PBKDF2_REFERENCE_OUTPUT.as_slice() {
        // 此路由仅处理固定合成输入；输出派生值便于区分输入/运行时/参考向量问题。
        let actual_hex = output
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        let expected_hex = PBKDF2_REFERENCE_OUTPUT
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        return Err(format!(
            "Workers Web Crypto PBKDF2 reference vector mismatch; actual={actual_hex}; expected={expected_hex}"
        ));
    }
    Ok(output)
}

/// 只允许执行 PBKDF2 固定合成向量；其他路径一律返回 404。
#[event(fetch)]
pub async fn main(request: Request, env: Env, _context: Context) -> Result<Response> {
    let path = request.url()?.path().to_owned();
    if path != "/bench/pbkdf2-webcrypto" {
        return Response::error("not found", 404);
    }

    if let Some(response) = authorize_preview_request(&request, &env)? {
        return Ok(response);
    }

    let password = b"synthetic-password-for-benchmark-only";
    let salt = b"teamwork-benchmark-salt";
    let started = web_time::Instant::now();
    let result = derive_pbkdf2_webcrypto(password, salt).await;
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;

    match result {
        Ok(output) => Response::ok(format!(
            "ok, iterations={}, output_bytes={}, wall_time_ms={elapsed_ms:.3}\n",
            PBKDF2_ITERATIONS,
            output.len()
        )),
        Err(error) => Response::error(error, 500),
    }
}
