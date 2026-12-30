//! TeamWork PBKDF2-HMAC-SHA256 远程基准验证 crate。
//!
//! 本 crate 只提供合成 PBKDF2 测试入口，不处理真实用户凭据。
#[cfg(target_arch = "wasm32")]
mod runtime;
