//! Workers Free KDF 资源门禁尚未关闭时使用的 fail-closed 认证适配器。
//!
//! 此模块确保认证 API 可以完成路由、Session、RBAC 和错误响应接线，
//! 但在生产 KDF 算法、参数和 Workers 真实 CPU/内存证据批准前不执行密码校验或派生。

use teamwork_identity_application::{
    account_creation::{CredentialIssueError, InitialCredential, InitialCredentialIssuer},
    login::{PasswordVerificationError, PasswordVerifier},
    password_change::{PasswordHashError, PasswordHashGenerator},
};

/// 尚未获准的 Worker 密码 KDF 占位适配器；所有操作明确失败关闭。
pub struct WorkerKdfGate;

impl PasswordVerifier for WorkerKdfGate {
    async fn verify_password(
        &self,
        _password: &[u8],
        _stored_hash: Option<&str>,
    ) -> Result<bool, PasswordVerificationError> {
        Err(PasswordVerificationError::Unavailable)
    }
}

impl PasswordHashGenerator for WorkerKdfGate {
    async fn hash_password(&self, _password: &[u8]) -> Result<String, PasswordHashError> {
        Err(PasswordHashError::Unavailable)
    }
}

impl InitialCredentialIssuer for WorkerKdfGate {
    async fn issue(&self) -> Result<InitialCredential, CredentialIssueError> {
        Err(CredentialIssueError::Unavailable)
    }
}
