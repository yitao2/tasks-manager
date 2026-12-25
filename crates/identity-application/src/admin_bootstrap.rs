//! 首个系统管理员初始化用例。

use crate::account_creation::{CredentialIssueError, InitialCredentialIssuer};

/// 首个管理员初始化仓储错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdminBootstrapRepositoryError {
    /// 数据库已初始化，不能再次接管。
    AlreadyInitialized,
    /// 初始化状态查询或原子写入不可用。
    Unavailable,
}

/// 首个管理员初始化持久化端口。
#[allow(async_fn_in_trait)]
pub trait AdminBootstrapRepository {
    /// 检查系统是否已存在任何用户账号。
    async fn is_initialized(&self) -> Result<bool, AdminBootstrapRepositoryError>;

    /// 原子创建首个 pending 系统管理员、全局角色和初始化审计。
    async fn create_first_admin_atomic(
        &mut self,
        username: &str,
        username_normalized: &str,
        display_name: &str,
        email: Option<&str>,
        password_hash: &str,
        now_ms: i64,
    ) -> Result<i64, AdminBootstrapRepositoryError>;
}

/// 首个管理员初始化请求。
pub struct AdminBootstrapRequest {
    /// 管理员登录用户名。
    pub username: String,
    /// 管理员显示名称。
    pub display_name: String,
    /// 可选联系邮箱。
    pub email: Option<String>,
}

/// 首个管理员初始化结果；初始密码仅允许在本次响应中返回一次。
pub struct AdminBootstrapResult {
    /// 新建管理员用户 ID。
    pub user_id: i64,
    /// 规范化用户名。
    pub username: String,
    /// 管理员显示名称。
    pub display_name: String,
    /// 一次性初始密码。
    pub initial_password: String,
}

/// 首个管理员初始化用例错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdminBootstrapError {
    /// 用户名、显示名称或时间不合法。
    InvalidRequest,
    /// 系统已经初始化，不能重复创建或接管管理员。
    AlreadyInitialized,
    /// 初始密码生成或 KDF 服务不可用。
    CredentialUnavailable,
    /// D1 或审计原子写入不可用。
    StorageUnavailable,
}

/// 只允许在空数据库中创建首个系统管理员的应用服务。
pub struct AdminBootstrapService<R, C> {
    repository: R,
    credential_issuer: C,
}

impl<R, C> AdminBootstrapService<R, C>
where
    R: AdminBootstrapRepository,
    C: InitialCredentialIssuer,
{
    /// 使用初始化仓储与经批准的初始凭据签发器构造服务。
    pub fn new(repository: R, credential_issuer: C) -> Self {
        Self {
            repository,
            credential_issuer,
        }
    }

    /// 初始化首个系统管理员；任何已存在的用户都会永久关闭此用例。
    pub async fn initialize(
        &mut self,
        request: AdminBootstrapRequest,
        now_ms: i64,
    ) -> Result<AdminBootstrapResult, AdminBootstrapError> {
        let username = request.username.trim();
        let display_name = request.display_name.trim();
        let email = request
            .email
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());

        if now_ms < 0
            || username.is_empty()
            || username.len() > 128
            || username.to_lowercase().len() > 128
            || username.chars().any(char::is_control)
            || display_name.is_empty()
            || display_name.chars().count() > 120
            || display_name.chars().any(char::is_control)
            || email.is_some_and(|value| value.len() > 320 || value.chars().any(char::is_control))
        {
            return Err(AdminBootstrapError::InvalidRequest);
        }

        if self
            .repository
            .is_initialized()
            .await
            .map_err(map_repository_error)?
        {
            return Err(AdminBootstrapError::AlreadyInitialized);
        }

        let credential = self
            .credential_issuer
            .issue()
            .await
            .map_err(|error| match error {
                CredentialIssueError::Unavailable => AdminBootstrapError::CredentialUnavailable,
            })?;
        if credential.password_hash.is_empty() || credential.password_hash.len() > 4_096 {
            return Err(AdminBootstrapError::CredentialUnavailable);
        }

        let username_normalized = username.to_lowercase();
        let user_id = self
            .repository
            .create_first_admin_atomic(
                username,
                &username_normalized,
                display_name,
                email,
                &credential.password_hash,
                now_ms,
            )
            .await
            .map_err(map_repository_error)?;

        Ok(AdminBootstrapResult {
            user_id,
            username: username.to_owned(),
            display_name: display_name.to_owned(),
            initial_password: credential.initial_password,
        })
    }
}

fn map_repository_error(error: AdminBootstrapRepositoryError) -> AdminBootstrapError {
    match error {
        AdminBootstrapRepositoryError::AlreadyInitialized => {
            AdminBootstrapError::AlreadyInitialized
        }
        AdminBootstrapRepositoryError::Unavailable => AdminBootstrapError::StorageUnavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account_creation::InitialCredential;
    use std::{
        cell::{Cell, RefCell},
        future::Future,
        task::{Context, Poll, Waker},
    };

    struct FakeRepository {
        initialized: Cell<bool>,
        initialization_checks: Cell<u32>,
        calls: Cell<u32>,
        saved_username: RefCell<Option<String>>,
        saved_hash: RefCell<Option<String>>,
    }

    impl AdminBootstrapRepository for FakeRepository {
        async fn is_initialized(&self) -> Result<bool, AdminBootstrapRepositoryError> {
            self.initialization_checks
                .set(self.initialization_checks.get() + 1);
            Ok(self.initialized.get())
        }

        async fn create_first_admin_atomic(
            &mut self,
            username: &str,
            _username_normalized: &str,
            _display_name: &str,
            _email: Option<&str>,
            password_hash: &str,
            _now_ms: i64,
        ) -> Result<i64, AdminBootstrapRepositoryError> {
            self.calls.set(self.calls.get() + 1);
            if self.initialized.replace(true) {
                return Err(AdminBootstrapRepositoryError::AlreadyInitialized);
            }
            *self.saved_username.borrow_mut() = Some(username.to_owned());
            *self.saved_hash.borrow_mut() = Some(password_hash.to_owned());
            Ok(1)
        }
    }

    struct FakeCredentialIssuer {
        calls: Cell<u32>,
    }

    impl InitialCredentialIssuer for FakeCredentialIssuer {
        async fn issue(&self) -> Result<InitialCredential, CredentialIssueError> {
            self.calls.set(self.calls.get() + 1);
            Ok(InitialCredential {
                initial_password: "one-time-test-password".to_owned(),
                password_hash: "versioned-test-hash".to_owned(),
            })
        }
    }

    fn block_on<F: Future>(future: F) -> F::Output {
        let mut context = Context::from_waker(Waker::noop());
        let mut future = std::pin::pin!(future);
        loop {
            match future.as_mut().poll(&mut context) {
                Poll::Ready(output) => return output,
                Poll::Pending => std::thread::yield_now(),
            }
        }
    }

    fn service(initialized: bool) -> AdminBootstrapService<FakeRepository, FakeCredentialIssuer> {
        AdminBootstrapService::new(
            FakeRepository {
                initialized: Cell::new(initialized),
                initialization_checks: Cell::new(0),
                calls: Cell::new(0),
                saved_username: RefCell::new(None),
                saved_hash: RefCell::new(None),
            },
            FakeCredentialIssuer {
                calls: Cell::new(0),
            },
        )
    }

    fn request() -> AdminBootstrapRequest {
        AdminBootstrapRequest {
            username: " First.Admin ".to_owned(),
            display_name: " 首位管理员 ".to_owned(),
            email: Some(" admin@example.invalid ".to_owned()),
        }
    }

    fn assert_invalid_request(request: AdminBootstrapRequest, now_ms: i64, label: &str) {
        let mut service = service(false);
        let result = block_on(service.initialize(request, now_ms));
        assert!(
            matches!(result, Err(AdminBootstrapError::InvalidRequest)),
            "{label}"
        );
        assert_eq!(service.repository.initialization_checks.get(), 0, "{label}");
        assert_eq!(service.repository.calls.get(), 0, "{label}");
        assert_eq!(service.credential_issuer.calls.get(), 0, "{label}");
    }

    #[test]
    fn bootstrap_rejects_invalid_identifiers_before_database_or_credential_access() {
        let mut cases: Vec<(&str, AdminBootstrapRequest)> = Vec::new();
        let mut value = request();
        value.username = " \t ".to_owned();
        cases.push(("empty username", value));
        let mut value = request();
        value.username = "a".repeat(129);
        cases.push(("username longer than 128 bytes", value));
        let mut value = request();
        value.username = "İ".repeat(64);
        cases.push(("lowercase username expansion longer than 128 bytes", value));
        let mut value = request();
        value.username = "bad\nname".to_owned();
        cases.push(("username contains a control character", value));
        let mut value = request();
        value.display_name = " \t ".to_owned();
        cases.push(("empty display name", value));
        let mut value = request();
        value.display_name = "界".repeat(121);
        cases.push(("display name longer than 120 characters", value));
        let mut value = request();
        value.display_name = "bad\nname".to_owned();
        cases.push(("display name contains a control character", value));
        let mut value = request();
        value.email = Some("a".repeat(321));
        cases.push(("email longer than 320 bytes", value));
        let mut value = request();
        value.email = Some("person\n@example.invalid".to_owned());
        cases.push(("email contains a control character", value));
        for (label, value) in cases {
            assert_invalid_request(value, 1_000, label);
        }
        assert_invalid_request(request(), -1, "bootstrap time must not be negative");
    }

    #[test]
    fn first_admin_is_created_once_with_normalized_username_and_one_time_credential() {
        let mut service = service(false);
        let result = block_on(service.initialize(request(), 1_000)).unwrap();

        assert_eq!(result.user_id, 1);
        assert_eq!(result.username, "First.Admin");
        assert_eq!(result.display_name, "首位管理员");
        assert_eq!(result.initial_password, "one-time-test-password");
        assert_eq!(
            service.repository.saved_username.borrow().as_deref(),
            Some("First.Admin")
        );
        assert_eq!(
            service.repository.saved_hash.borrow().as_deref(),
            Some("versioned-test-hash")
        );
        assert_eq!(service.repository.calls.get(), 1);
        assert_eq!(service.credential_issuer.calls.get(), 1);
    }

    #[test]
    fn initialized_database_does_not_issue_credentials_or_write_again() {
        let mut service = service(true);
        assert!(matches!(
            block_on(service.initialize(request(), 1_000)),
            Err(AdminBootstrapError::AlreadyInitialized)
        ));
        assert_eq!(service.repository.initialization_checks.get(), 1);
        assert_eq!(service.repository.calls.get(), 0);
        assert_eq!(service.credential_issuer.calls.get(), 0);
    }

    #[test]
    fn invalid_input_does_not_read_database_or_issue_credentials() {
        let mut service = service(false);
        let mut invalid = request();
        invalid.username = "  ".to_owned();
        assert!(matches!(
            block_on(service.initialize(invalid, 1_000)),
            Err(AdminBootstrapError::InvalidRequest)
        ));
        assert_eq!(service.repository.initialization_checks.get(), 0);
        assert_eq!(service.repository.calls.get(), 0);
        assert_eq!(service.credential_issuer.calls.get(), 0);
    }
}
