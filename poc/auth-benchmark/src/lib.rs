//! TeamWork PBKDF2-HMAC-SHA256 远程基准验证 crate。
//!
//! 本 crate 只提供合成 PBKDF2 测试入口，不处理真实用户凭据。
#[cfg(target_arch = "wasm32")]
mod runtime;

/// 只有显式设置为 true 才允许 Preview 基准路由进入后续认证流程。
fn preview_auth_configured(value: Option<&str>) -> bool {
    matches!(value, Some("true"))
}

#[cfg(test)]
mod tests {
    use super::preview_auth_configured;

    #[test]
    fn preview_auth_configuration_fails_closed() {
        assert!(!preview_auth_configured(None));
        assert!(!preview_auth_configured(Some("")));
        assert!(!preview_auth_configured(Some("false")));
        assert!(!preview_auth_configured(Some("TRUE")));
        assert!(preview_auth_configured(Some("true")));
    }
}
