//! 登录应用服务与共享限流、凭据验证和 Session 签发编排。

use teamwork_identity_domain::UserStatus;

/// 登录限流仓储错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoginRateLimitRepositoryError {
    /// 共享限流存储或 HMAC 密钥不可用。
    Unavailable,
}

/// 登录限流持久化端口。
///
/// 实现必须只保存使用独立 Secret 计算的 HMAC 摘要，不得保存原始账号或来源地址。
#[allow(async_fn_in_trait)]
pub trait LoginRateLimitRepository {
    /// 为可信 Cloudflare 请求来源预留一次额度。
    async fn reserve_source(
        &self,
        trusted_source_key: &str,
        now_ms: i64,
        window_ms: i64,
        maximum_attempts: u32,
    ) -> Result<bool, LoginRateLimitRepositoryError>;

    /// 为服务端规范化后的账号键预留一次额度。
    async fn reserve_account(
        &self,
        normalized_username: &str,
        now_ms: i64,
        window_ms: i64,
        maximum_attempts: u32,
    ) -> Result<bool, LoginRateLimitRepositoryError>;
}

/// 登录凭据快照。
///
/// password_hash 是内部凭据数据，不得实现 Debug、序列化到响应或记录日志。
#[derive(Clone, Eq, PartialEq)]
pub struct LoginCredential {
    /// 用户主键。
    pub user_id: i64,
    /// 用户登录名，仅用于成功响应。
    pub username: String,
    /// 用户显示名称，仅用于成功响应。
    pub display_name: String,
    /// 数据库中的规范化用户名。
    pub username_normalized: String,
    /// 带算法与参数版本的密码哈希编码。
    pub password_hash: String,
    /// 当前账号生命周期状态。
    pub status: UserStatus,
    /// 是否必须先修改密码。
    pub force_password_reset: bool,
    /// 当前账号认证版本。
    pub auth_version: i64,
}

/// 登录凭据读取错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoginCredentialRepositoryError {
    /// D1 或凭据查询不可用。
    Unavailable,
}

/// 登录凭据读取端口。
#[allow(async_fn_in_trait)]
pub trait LoginCredentialRepository {
    /// 按服务端规范化用户名读取 active/pending 账号的内部凭据快照。
    ///
    /// disabled、archived 和未知账号必须返回 None，不得暴露不同的外部语义。
    async fn find_eligible_credential(
        &self,
        normalized_username: &str,
    ) -> Result<Option<LoginCredential>, LoginCredentialRepositoryError>;
}

/// 密码验证错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PasswordVerificationError {
    /// 数据库存储的哈希编码损坏或参数超出允许范围。
    InvalidEncoding,
    /// 密码派生运行时不可用。
    Unavailable,
}

/// 密码验证端口。
///
/// 生产实现必须使用获准的、带算法/参数版本的 KDF。stored_hash 为 None 时，
/// 必须执行与正常密码验证等成本的 dummy KDF，然后返回 false，避免账号枚举。
#[allow(async_fn_in_trait)]
pub trait PasswordVerifier {
    /// 验证密码；stored_hash 为 None 表示未知、禁用或归档账号。
    async fn verify_password(
        &self,
        password: &[u8],
        stored_hash: Option<&str>,
    ) -> Result<bool, PasswordVerificationError>;
}

/// Session 签发端口错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoginSessionIssueError {
    /// 凭据读取后，账号状态或 auth_version 已变化。
    Conflict,
    /// Session 或创建审计无法持久化。
    Unavailable,
}

/// 登录成功后的 Session 签发端口。
///
/// Worker 适配器负责生成高熵 Token、设置 HttpOnly Cookie，并调用 D1 Session issue service。
#[allow(async_fn_in_trait)]
pub trait LoginSessionIssuer {
    /// 为已验证账号签发 Session；pending/强制改密账号也签发受限 ChangePassword Session。
    async fn issue_session(
        &self,
        user_id: i64,
        expected_auth_version: i64,
    ) -> Result<(), LoginSessionIssueError>;
}

/// 登录共享限流策略。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LoginRateLimitPolicy {
    /// 来源维度固定窗口长度，毫秒。
    pub source_window_ms: i64,
    /// 来源维度窗口内最多允许的尝试次数。
    pub source_maximum_attempts: u32,
    /// 账号维度固定窗口长度，毫秒。
    pub account_window_ms: i64,
    /// 账号维度窗口内最多允许的尝试次数。
    pub account_maximum_attempts: u32,
}

impl Default for LoginRateLimitPolicy {
    fn default() -> Self {
        Self {
            source_window_ms: 5 * 60 * 1_000,
            source_maximum_attempts: 200,
            account_window_ms: 15 * 60 * 1_000,
            account_maximum_attempts: 8,
        }
    }
}

/// 登录请求。
///
/// trusted_source_key 必须由 Worker 从可信 CF-Connecting-IP 读取，不能取自请求体或 X-Forwarded-For。
/// password 不得记录日志、审计或持久化。
pub struct LoginRequest {
    /// 用户提交的用户名。
    pub username: String,
    /// 用户提交的密码。
    pub password: String,
    /// Worker 从 Cloudflare 请求上下文取得的可信来源键。
    pub trusted_source_key: String,
    /// 当前 UTC Unix 毫秒。
    pub now_ms: i64,
}

/// 登录成功后的导航动作。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoginNextAction {
    /// 账号已激活且无需修改密码，可进入普通业务页面。
    Continue,
    /// pending 或强制改密账号只能进入首次/强制改密页面。
    ChangePassword,
}

/// 登录成功结果。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoginResult {
    /// 已通过凭据验证的用户 ID。
    pub user_id: i64,
    /// 登录名；只在 Session 签发成功后返回。
    pub username: String,
    /// 用户显示名称；只在 Session 签发成功后返回。
    pub display_name: String,
    /// 登录后允许进入的下一步。
    pub next_action: LoginNextAction,
}

/// 登录用例错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoginError {
    /// 限流窗口配置无效。
    InvalidConfiguration,
    /// 请求时间或可信来源上下文无效。
    InvalidRequest,
    /// 账号不存在、状态不允许、密码错误或凭据并发变化。
    AuthenticationFailed,
    /// 来源或账号共享额度已耗尽。
    RateLimited,
    /// 密码 KDF 运行时不可用；不得签发 Session。
    KdfUnavailable,
    /// D1、HMAC 或 Session 持久化不可用。
    StorageUnavailable,
}

/// 编排登录限流、凭据查询、密码验证和 Session 签发的应用服务。
///
/// 本服务不实现具体 KDF、HMAC 或 Cookie；生产 Worker 必须注入经过独立验证的适配器。
pub struct LoginService<L, C, V, S> {
    rate_limiter: L,
    credential_repository: C,
    password_verifier: V,
    session_issuer: S,
    policy: LoginRateLimitPolicy,
}

impl<L, C, V, S> LoginService<L, C, V, S>
where
    L: LoginRateLimitRepository,
    C: LoginCredentialRepository,
    V: PasswordVerifier,
    S: LoginSessionIssuer,
{
    /// 使用共享限流、凭据仓储、密码验证器、Session 签发器和限流策略构造服务。
    pub fn new(
        rate_limiter: L,
        credential_repository: C,
        password_verifier: V,
        session_issuer: S,
        policy: LoginRateLimitPolicy,
    ) -> Result<Self, LoginError> {
        if policy.source_window_ms <= 0
            || policy.source_maximum_attempts == 0
            || policy.account_window_ms <= 0
            || policy.account_maximum_attempts == 0
        {
            return Err(LoginError::InvalidConfiguration);
        }

        Ok(Self {
            rate_limiter,
            credential_repository,
            password_verifier,
            session_issuer,
            policy,
        })
    }

    /// 执行一次登录。
    ///
    /// 严格按来源额度 → 账号额度 → 凭据读取 → KDF → Session 签发顺序执行。
    /// 任一限流存储、凭据存储、KDF 或 Session 存储不可用时均 fail closed。
    pub async fn login(&self, request: LoginRequest) -> Result<LoginResult, LoginError> {
        if request.now_ms < 0
            || request.trusted_source_key.trim().is_empty()
            || request.trusted_source_key.len() > 128
        {
            return Err(LoginError::InvalidRequest);
        }

        let source_allowed = self
            .rate_limiter
            .reserve_source(
                request.trusted_source_key.trim(),
                request.now_ms,
                self.policy.source_window_ms,
                self.policy.source_maximum_attempts,
            )
            .await
            .map_err(|_| LoginError::StorageUnavailable)?;
        if !source_allowed {
            return Err(LoginError::RateLimited);
        }

        let normalized_username = request.username.trim().to_lowercase();
        if normalized_username.is_empty() || normalized_username.len() > 128 {
            self.verify_dummy_password().await?;
            return Err(LoginError::AuthenticationFailed);
        }

        let account_allowed = self
            .rate_limiter
            .reserve_account(
                &normalized_username,
                request.now_ms,
                self.policy.account_window_ms,
                self.policy.account_maximum_attempts,
            )
            .await
            .map_err(|_| LoginError::StorageUnavailable)?;
        if !account_allowed {
            return Err(LoginError::RateLimited);
        }

        if request.password.is_empty() || request.password.len() > 1_024 {
            self.verify_dummy_password().await?;
            return Err(LoginError::AuthenticationFailed);
        }

        let credential = self
            .credential_repository
            .find_eligible_credential(&normalized_username)
            .await
            .map_err(|_| LoginError::StorageUnavailable)?;

        let eligible_credential = credential.as_ref().filter(|record| {
            record.user_id > 0
                && record.auth_version >= 0
                && record.username_normalized == normalized_username
                && matches!(record.status, UserStatus::Active | UserStatus::Pending)
        });
        let stored_hash = eligible_credential.map(|record| record.password_hash.as_str());

        let verified = match self
            .password_verifier
            .verify_password(request.password.as_bytes(), stored_hash)
            .await
        {
            Ok(valid) => valid,
            Err(PasswordVerificationError::InvalidEncoding) if stored_hash.is_some() => {
                self.verify_dummy_password().await?;
                return Err(LoginError::AuthenticationFailed);
            }
            Err(PasswordVerificationError::InvalidEncoding) => {
                return Err(LoginError::StorageUnavailable);
            }
            Err(PasswordVerificationError::Unavailable) => {
                return Err(LoginError::KdfUnavailable);
            }
        };

        let Some(record) = eligible_credential else {
            return Err(LoginError::AuthenticationFailed);
        };
        if !verified {
            return Err(LoginError::AuthenticationFailed);
        }

        self.session_issuer
            .issue_session(record.user_id, record.auth_version)
            .await
            .map_err(|error| match error {
                LoginSessionIssueError::Conflict => LoginError::AuthenticationFailed,
                LoginSessionIssueError::Unavailable => LoginError::StorageUnavailable,
            })?;

        let next_action = if record.status == UserStatus::Pending || record.force_password_reset {
            LoginNextAction::ChangePassword
        } else {
            LoginNextAction::Continue
        };

        Ok(LoginResult {
            user_id: record.user_id,
            username: record.username.clone(),
            display_name: record.display_name.clone(),
            next_action,
        })
    }

    async fn verify_dummy_password(&self) -> Result<(), LoginError> {
        match self.password_verifier.verify_password(&[], None).await {
            Ok(_) => Ok(()),
            Err(PasswordVerificationError::InvalidEncoding) => Err(LoginError::StorageUnavailable),
            Err(PasswordVerificationError::Unavailable) => Err(LoginError::KdfUnavailable),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        future::Future,
        task::{Context, Poll, Waker},
    };

    struct FakeRateLimiter {
        source_allowed: bool,
        account_allowed: bool,
        unavailable: bool,
        calls: RefCell<Vec<&'static str>>,
    }

    impl LoginRateLimitRepository for FakeRateLimiter {
        async fn reserve_source(
            &self,
            _trusted_source_key: &str,
            _now_ms: i64,
            _window_ms: i64,
            _maximum_attempts: u32,
        ) -> Result<bool, LoginRateLimitRepositoryError> {
            self.calls.borrow_mut().push("source");
            if self.unavailable {
                return Err(LoginRateLimitRepositoryError::Unavailable);
            }
            Ok(self.source_allowed)
        }

        async fn reserve_account(
            &self,
            _normalized_username: &str,
            _now_ms: i64,
            _window_ms: i64,
            _maximum_attempts: u32,
        ) -> Result<bool, LoginRateLimitRepositoryError> {
            self.calls.borrow_mut().push("account");
            if self.unavailable {
                return Err(LoginRateLimitRepositoryError::Unavailable);
            }
            Ok(self.account_allowed)
        }
    }

    struct FakeCredentialRepository {
        result: Result<Option<LoginCredential>, LoginCredentialRepositoryError>,
        calls: Cell<u32>,
        last_username: RefCell<Option<String>>,
    }

    impl LoginCredentialRepository for FakeCredentialRepository {
        async fn find_eligible_credential(
            &self,
            normalized_username: &str,
        ) -> Result<Option<LoginCredential>, LoginCredentialRepositoryError> {
            self.calls.set(self.calls.get() + 1);
            *self.last_username.borrow_mut() = Some(normalized_username.to_owned());
            self.result.clone()
        }
    }

    struct FakePasswordVerifier {
        result: Result<bool, PasswordVerificationError>,
        dummy_result: Result<bool, PasswordVerificationError>,
        calls: Cell<u32>,
        last_hash: RefCell<Option<String>>,
        last_password: RefCell<Vec<u8>>,
    }

    impl PasswordVerifier for FakePasswordVerifier {
        async fn verify_password(
            &self,
            password: &[u8],
            stored_hash: Option<&str>,
        ) -> Result<bool, PasswordVerificationError> {
            self.calls.set(self.calls.get() + 1);
            *self.last_hash.borrow_mut() = stored_hash.map(str::to_owned);
            *self.last_password.borrow_mut() = password.to_vec();
            if stored_hash.is_some() {
                self.result
            } else {
                self.dummy_result
            }
        }
    }

    struct FakeSessionIssuer {
        result: Result<(), LoginSessionIssueError>,
        calls: RefCell<Vec<(i64, i64)>>,
    }

    impl LoginSessionIssuer for FakeSessionIssuer {
        async fn issue_session(
            &self,
            user_id: i64,
            expected_auth_version: i64,
        ) -> Result<(), LoginSessionIssueError> {
            self.calls
                .borrow_mut()
                .push((user_id, expected_auth_version));
            self.result
        }
    }

    fn credential(status: UserStatus, force_password_reset: bool) -> LoginCredential {
        LoginCredential {
            user_id: 7,
            username: "staff-7".to_owned(),
            display_name: "测试成员".to_owned(),
            username_normalized: "staff-7".to_owned(),
            password_hash: "versioned-test-hash".to_owned(),
            status,
            force_password_reset,
            auth_version: 4,
        }
    }

    fn request() -> LoginRequest {
        LoginRequest {
            username: "  Staff-7  ".to_owned(),
            password: "correct-test-password".to_owned(),
            trusted_source_key: "203.0.113.7".to_owned(),
            now_ms: 10_000,
        }
    }

    fn service(
        source_allowed: bool,
        account_allowed: bool,
        credential: Result<Option<LoginCredential>, LoginCredentialRepositoryError>,
        password_result: Result<bool, PasswordVerificationError>,
        session_result: Result<(), LoginSessionIssueError>,
    ) -> LoginService<
        FakeRateLimiter,
        FakeCredentialRepository,
        FakePasswordVerifier,
        FakeSessionIssuer,
    > {
        LoginService::new(
            FakeRateLimiter {
                source_allowed,
                account_allowed,
                unavailable: false,
                calls: RefCell::new(Vec::new()),
            },
            FakeCredentialRepository {
                result: credential,
                calls: Cell::new(0),
                last_username: RefCell::new(None),
            },
            FakePasswordVerifier {
                result: password_result,
                dummy_result: Ok(false),
                calls: Cell::new(0),
                last_hash: RefCell::new(None),
                last_password: RefCell::new(Vec::new()),
            },
            FakeSessionIssuer {
                result: session_result,
                calls: RefCell::new(Vec::new()),
            },
            LoginRateLimitPolicy::default(),
        )
        .expect("the default login rate-limit policy is valid")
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

    #[test]
    fn active_account_uses_source_then_account_limits_and_receives_session() {
        let service = service(
            true,
            true,
            Ok(Some(credential(UserStatus::Active, false))),
            Ok(true),
            Ok(()),
        );
        assert_eq!(
            block_on(service.login(request())),
            Ok(LoginResult {
                user_id: 7,
                username: "staff-7".to_owned(),
                display_name: "测试成员".to_owned(),
                next_action: LoginNextAction::Continue,
            })
        );
        assert_eq!(
            *service.rate_limiter.calls.borrow(),
            vec!["source", "account"]
        );
        assert_eq!(
            *service.credential_repository.last_username.borrow(),
            Some("staff-7".to_owned())
        );
        assert_eq!(
            *service.password_verifier.last_hash.borrow(),
            Some("versioned-test-hash".to_owned())
        );
        assert_eq!(*service.session_issuer.calls.borrow(), vec![(7, 4)]);
    }

    #[test]
    fn source_limit_is_reserved_first_and_stops_the_request() {
        let service = service(
            false,
            true,
            Ok(Some(credential(UserStatus::Active, false))),
            Ok(true),
            Ok(()),
        );
        assert_eq!(
            block_on(service.login(request())),
            Err(LoginError::RateLimited)
        );
        assert_eq!(*service.rate_limiter.calls.borrow(), vec!["source"]);
        assert_eq!(service.credential_repository.calls.get(), 0);
        assert_eq!(service.password_verifier.calls.get(), 0);
        assert!(service.session_issuer.calls.borrow().is_empty());
    }

    #[test]
    fn account_limit_is_checked_only_after_source_and_stops_before_lookup() {
        let service = service(
            true,
            false,
            Ok(Some(credential(UserStatus::Active, false))),
            Ok(true),
            Ok(()),
        );
        assert_eq!(
            block_on(service.login(request())),
            Err(LoginError::RateLimited)
        );
        assert_eq!(
            *service.rate_limiter.calls.borrow(),
            vec!["source", "account"]
        );
        assert_eq!(service.credential_repository.calls.get(), 0);
        assert_eq!(service.password_verifier.calls.get(), 0);
    }

    #[test]
    fn unknown_account_uses_dummy_verification_and_returns_generic_failure() {
        let service = service(true, true, Ok(None), Ok(false), Ok(()));
        assert_eq!(
            block_on(service.login(request())),
            Err(LoginError::AuthenticationFailed)
        );
        assert_eq!(*service.password_verifier.last_hash.borrow(), None);
        assert_eq!(service.password_verifier.calls.get(), 1);
        assert!(service.session_issuer.calls.borrow().is_empty());
    }

    #[test]
    fn blank_username_uses_source_limit_then_dummy_verification() {
        let service = service(true, true, Ok(None), Ok(false), Ok(()));

        let mut invalid = request();
        invalid.username = " \t ".to_owned();

        assert_eq!(
            block_on(service.login(invalid)),
            Err(LoginError::AuthenticationFailed)
        );
        assert_eq!(*service.rate_limiter.calls.borrow(), vec!["source"]);
        assert_eq!(service.credential_repository.calls.get(), 0);
        assert_eq!(service.password_verifier.calls.get(), 1);
        assert_eq!(*service.password_verifier.last_hash.borrow(), None);
        assert!(service.session_issuer.calls.borrow().is_empty());
    }

    #[test]
    fn pending_and_forced_reset_accounts_are_restricted_to_password_change() {
        for record in [
            credential(UserStatus::Pending, false),
            credential(UserStatus::Active, true),
        ] {
            let service = service(true, true, Ok(Some(record)), Ok(true), Ok(()));
            assert_eq!(
                block_on(service.login(request())),
                Ok(LoginResult {
                    user_id: 7,
                    username: "staff-7".to_owned(),
                    display_name: "测试成员".to_owned(),
                    next_action: LoginNextAction::ChangePassword,
                })
            );
        }
    }

    #[test]
    fn disabled_or_mismatched_credential_snapshots_use_dummy_verification() {
        let mut disabled = credential(UserStatus::Disabled, false);
        disabled.status = UserStatus::Disabled;
        let disabled_service = service(true, true, Ok(Some(disabled)), Ok(false), Ok(()));
        assert_eq!(
            block_on(disabled_service.login(request())),
            Err(LoginError::AuthenticationFailed)
        );
        assert_eq!(*disabled_service.password_verifier.last_hash.borrow(), None);
        assert!(disabled_service.session_issuer.calls.borrow().is_empty());

        let mut mismatched = credential(UserStatus::Active, false);
        mismatched.username_normalized = "another-user".to_owned();
        let mismatched_service = service(true, true, Ok(Some(mismatched)), Ok(false), Ok(()));
        assert_eq!(
            block_on(mismatched_service.login(request())),
            Err(LoginError::AuthenticationFailed)
        );
        assert_eq!(
            *mismatched_service.password_verifier.last_hash.borrow(),
            None
        );
    }

        let archived = credential(UserStatus::Archived, false);
        let archived_service = service(true, true, Ok(Some(archived)), Ok(false), Ok(()));
        assert_eq!(
            block_on(archived_service.login(request())),
            Err(LoginError::AuthenticationFailed)
        );
        assert_eq!(archived_service.password_verifier.calls.get(), 1);
        assert_eq!(*archived_service.password_verifier.last_hash.borrow(), None);
        assert!(archived_service.session_issuer.calls.borrow().is_empty());
    }

    #[test]
    fn incorrect_password_and_invalid_stored_hash_never_issue_a_session() {
        let incorrect_password = service(
            true,
            true,
            Ok(Some(credential(UserStatus::Active, false))),
            Ok(false),
            Ok(()),
        );
        assert_eq!(
            block_on(incorrect_password.login(request())),
            Err(LoginError::AuthenticationFailed)
        );
        assert_eq!(incorrect_password.password_verifier.calls.get(), 1);
        assert_eq!(
            *incorrect_password.password_verifier.last_hash.borrow(),
            Some("versioned-test-hash".to_owned())
        );
        assert!(incorrect_password.session_issuer.calls.borrow().is_empty());

        let invalid_stored_hash = service(
            true,
            true,
            Ok(Some(credential(UserStatus::Active, false))),
            Err(PasswordVerificationError::InvalidEncoding),
            Ok(()),
        );
        assert_eq!(
            block_on(invalid_stored_hash.login(request())),
            Err(LoginError::AuthenticationFailed)
        );
        assert_eq!(invalid_stored_hash.password_verifier.calls.get(), 2);
        assert_eq!(
            *invalid_stored_hash.password_verifier.last_hash.borrow(),
            None
        );
        assert!(invalid_stored_hash.session_issuer.calls.borrow().is_empty());

        let mut unavailable_dummy = service(
            true,
            true,
            Ok(Some(credential(UserStatus::Active, false))),
            Err(PasswordVerificationError::InvalidEncoding),
            Ok(()),
        );
        unavailable_dummy.password_verifier.dummy_result =
            Err(PasswordVerificationError::Unavailable);
        assert_eq!(
            block_on(unavailable_dummy.login(request())),
            Err(LoginError::KdfUnavailable)
        );
        assert_eq!(unavailable_dummy.password_verifier.calls.get(), 2);
        assert!(unavailable_dummy.session_issuer.calls.borrow().is_empty());
    }
    #[test]
    fn empty_password_runs_dummy_verification_after_both_rate_limits() {
        let service = service(
            true,
            true,
            Ok(Some(credential(UserStatus::Active, false))),
            Ok(false),
            Ok(()),
        );
        let mut invalid = request();
        invalid.password.clear();

        assert_eq!(
            block_on(service.login(invalid)),
            Err(LoginError::AuthenticationFailed)
        );
        assert_eq!(
            *service.rate_limiter.calls.borrow(),
            vec!["source", "account"]
        );
        assert_eq!(service.credential_repository.calls.get(), 0);
        assert_eq!(service.password_verifier.calls.get(), 1);
        assert_eq!(*service.password_verifier.last_hash.borrow(), None);
        assert!(service.password_verifier.last_password.borrow().is_empty());
        assert!(service.session_issuer.calls.borrow().is_empty());
    }

    #[test]
    fn empty_password_dummy_runtime_failure_fails_closed_without_session() {
        let mut service = service(true, true, Ok(None), Ok(false), Ok(()));
        service.password_verifier.dummy_result = Err(PasswordVerificationError::Unavailable);

        let mut invalid = request();
        invalid.password.clear();

        assert_eq!(
            block_on(service.login(invalid)),
            Err(LoginError::KdfUnavailable)
        );
        assert_eq!(service.password_verifier.calls.get(), 1);
        assert_eq!(*service.password_verifier.last_hash.borrow(), None);
        assert!(service.session_issuer.calls.borrow().is_empty());
    }

    #[test]
    fn malformed_password_runs_dummy_verification_after_both_rate_limits() {
        let service = service(
            true,
            true,
            Ok(Some(credential(UserStatus::Active, false))),
            Ok(false),
            Ok(()),
        );
        let mut invalid = request();
        invalid.password = "x".repeat(1_025);
        assert_eq!(
            block_on(service.login(invalid)),
            Err(LoginError::AuthenticationFailed)
        );
        assert_eq!(
            *service.rate_limiter.calls.borrow(),
            vec!["source", "account"]
        );
        assert_eq!(service.credential_repository.calls.get(), 0);
        assert_eq!(*service.password_verifier.last_hash.borrow(), None);
        assert!(service.password_verifier.last_password.borrow().is_empty());
    }

    #[test]
    fn rate_limit_storage_failure_fails_closed() {
        let mut service = service(true, true, Ok(None), Ok(false), Ok(()));
        service.rate_limiter.unavailable = true;
        assert_eq!(
            block_on(service.login(request())),
            Err(LoginError::StorageUnavailable)
        );
        assert_eq!(*service.rate_limiter.calls.borrow(), vec!["source"]);
        assert_eq!(service.credential_repository.calls.get(), 0);
    }

    #[test]
    fn credential_or_password_runtime_failure_fails_closed() {
        let credential_failure_service = service(
            true,
            true,
            Err(LoginCredentialRepositoryError::Unavailable),
            Ok(false),
            Ok(()),
        );
        assert_eq!(
            block_on(credential_failure_service.login(request())),
            Err(LoginError::StorageUnavailable)
        );
        assert_eq!(credential_failure_service.password_verifier.calls.get(), 0);

        let verifier_failure_service = service(
            true,
            true,
            Ok(Some(credential(UserStatus::Active, false))),
            Err(PasswordVerificationError::Unavailable),
            Ok(()),
        );
        assert_eq!(
            block_on(verifier_failure_service.login(request())),
            Err(LoginError::KdfUnavailable)
        );
        assert!(
            verifier_failure_service
                .session_issuer
                .calls
                .borrow()
                .is_empty()
        );
    }

    #[test]
    fn session_conflict_and_storage_failure_are_mapped_without_false_success() {
        let conflict = service(
            true,
            true,
            Ok(Some(credential(UserStatus::Active, false))),
            Ok(true),
            Err(LoginSessionIssueError::Conflict),
        );
        assert_eq!(
            block_on(conflict.login(request())),
            Err(LoginError::AuthenticationFailed)
        );

        let unavailable = service(
            true,
            true,
            Ok(Some(credential(UserStatus::Active, false))),
            Ok(true),
            Err(LoginSessionIssueError::Unavailable),
        );
        assert_eq!(
            block_on(unavailable.login(request())),
            Err(LoginError::StorageUnavailable)
        );
    }

    #[test]
    fn invalid_configuration_and_source_context_are_rejected() {
        let policy = LoginRateLimitPolicy {
            source_window_ms: 0,
            ..LoginRateLimitPolicy::default()
        };
        let invalid_service = LoginService::new(
            FakeRateLimiter {
                source_allowed: true,
                account_allowed: true,
                unavailable: false,
                calls: RefCell::new(Vec::new()),
            },
            FakeCredentialRepository {
                result: Ok(None),
                calls: Cell::new(0),
                last_username: RefCell::new(None),
            },
            FakePasswordVerifier {
                result: Ok(false),
                dummy_result: Ok(false),
                calls: Cell::new(0),
                last_hash: RefCell::new(None),
                last_password: RefCell::new(Vec::new()),
            },
            FakeSessionIssuer {
                result: Ok(()),
                calls: RefCell::new(Vec::new()),
            },
            policy,
        );
        assert!(matches!(
            invalid_service,
            Err(LoginError::InvalidConfiguration)
        ));

        let service = service(true, true, Ok(None), Ok(false), Ok(()));
        let mut invalid = request();
        invalid.trusted_source_key = "  ".to_owned();
        assert_eq!(
            block_on(service.login(invalid)),
            Err(LoginError::InvalidRequest)
        );
    }
}
