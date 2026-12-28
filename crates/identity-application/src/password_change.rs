//! 首次登录、管理员重置后和用户主动修改密码的应用服务。
//!
//! 本模块只编排凭据验证、密码哈希和原子持久化；不实现具体 KDF、随机数或 Cookie。

use crate::login::{PasswordVerificationError, PasswordVerifier};
use teamwork_identity_domain::UserStatus;

/// 修改密码前读取的凭据快照。
///
/// password_hash 仅供服务端验证，不得实现 Debug、序列化或写入日志。
pub struct PasswordChangeCredential {
    /// 账号 ID。
    pub user_id: i64,
    /// 当前版本化密码哈希。
    pub password_hash: String,
    /// 账号生命周期状态。
    pub status: UserStatus,
    /// 当前认证版本。
    pub auth_version: i64,
}

/// 修改密码凭据读取错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PasswordChangeCredentialError {
    /// D1 凭据读取不可用。
    Unavailable,
}

/// 修改密码前读取凭据的仓储端口。
#[allow(async_fn_in_trait)]
pub trait PasswordChangeCredentialRepository {
    /// 按服务端认证得到的用户 ID 读取当前凭据快照。
    async fn find_password_credential(
        &self,
        user_id: i64,
    ) -> Result<Option<PasswordChangeCredential>, PasswordChangeCredentialError>;
}

/// 新密码派生错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PasswordHashError {
    /// KDF 配置、凭据编码或运行时不可用。
    Unavailable,
}

/// 生产密码哈希端口。
///
/// 生产实现只能使用通过 Workers 真实资源验证的 KDF 与参数；不得回退到弱参数。
#[allow(async_fn_in_trait)]
pub trait PasswordHashGenerator {
    /// 使用新的随机 salt 派生并返回版本化密码哈希。
    async fn hash_password(&self, password: &[u8]) -> Result<String, PasswordHashError>;
}

/// 原子密码变更仓储错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PasswordChangeRepositoryError {
    /// 当前 auth_version 或账号状态已变化。
    Conflict,
    /// 密码、审计或 Session 撤销事务不可用。
    Unavailable,
}

/// 密码变更的原子持久化端口。
///
/// 实现必须在同一个 D1 Batch 中执行 guarded credential update、
/// password.changed append-only audit 和全部旧 Session 撤销。
#[allow(async_fn_in_trait)]
pub trait PasswordChangeRepository {
    /// 原子更新密码、递增 auth_version、审计并撤销所有旧 Session。
    async fn commit_password_change(
        &self,
        user_id: i64,
        session_id: i64,
        expected_auth_version: i64,
        password_hash: &str,
        now_ms: i64,
    ) -> Result<(), PasswordChangeRepositoryError>;
}

/// 修改密码请求。
///
/// user_id 不属于请求体，必须由 Worker 从已验证的 ChangePassword Session 注入。
pub struct PasswordChangeRequest {
    /// 当前密码。
    pub current_password: String,
    /// 新密码。
    pub new_password: String,
    /// 当前 UTC Unix 毫秒。
    pub now_ms: i64,
}

/// 密码变更成功结果。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PasswordChangeResult {
    /// 已变更密码的账号 ID。
    pub user_id: i64,
    /// 变更后的认证版本。
    pub auth_version: i64,
}

/// 密码变更用例错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PasswordChangeError {
    /// 用户 ID、时间或密码输入边界无效。
    InvalidRequest,
    /// 当前密码错误、凭据不存在或账号不允许改密。
    AuthenticationFailed,
    /// 凭据读取、KDF 或持久化服务不可用。
    StorageUnavailable,
    /// 读取凭据后账号版本/状态发生并发变化。
    Conflict,
}

/// 编排当前密码验证、新密码哈希与原子凭据更新的应用服务。
pub struct PasswordChangeService<C, V, H, R> {
    credential_repository: C,
    password_verifier: V,
    password_hasher: H,
    change_repository: R,
}

impl<C, V, H, R> PasswordChangeService<C, V, H, R>
where
    C: PasswordChangeCredentialRepository,
    V: PasswordVerifier,
    H: PasswordHashGenerator,
    R: PasswordChangeRepository,
{
    /// 使用凭据仓储、验证器、哈希器和原子变更仓储构造服务。
    pub fn new(
        credential_repository: C,
        password_verifier: V,
        password_hasher: H,
        change_repository: R,
    ) -> Self {
        Self {
            credential_repository,
            password_verifier,
            password_hasher,
            change_repository,
        }
    }

    /// 为已通过 ChangePassword Session 认证的用户修改密码。
    ///
    /// 方法本身不接受客户端身份；调用方必须传入已验证 Session 中的用户 ID 和 Session ID。
    /// 成功后旧 Session 全部撤销，客户端必须重新登录。
    pub async fn change_password(
        &self,
        authenticated_user_id: i64,
        authenticated_session_id: i64,
        request: PasswordChangeRequest,
    ) -> Result<PasswordChangeResult, PasswordChangeError> {
        if authenticated_user_id <= 0
            || authenticated_session_id <= 0
            || request.now_ms < 0
            || request.current_password.is_empty()
            || request.current_password.len() > 1_024
            || request.new_password.len() < 12
            || request.new_password.len() > 1_024
        {
            return Err(PasswordChangeError::InvalidRequest);
        }

        let credential = self
            .credential_repository
            .find_password_credential(authenticated_user_id)
            .await
            .map_err(|_| PasswordChangeError::StorageUnavailable)?;

        let Some(credential) = credential.filter(|record| {
            record.user_id == authenticated_user_id
                && record.auth_version >= 0
                && !record.password_hash.is_empty()
                && matches!(record.status, UserStatus::Pending | UserStatus::Active)
        }) else {
            self.verify_dummy_password().await?;
            return Err(PasswordChangeError::AuthenticationFailed);
        };

        let verified = match self
            .password_verifier
            .verify_password(
                request.current_password.as_bytes(),
                Some(&credential.password_hash),
            )
            .await
        {
            Ok(value) => value,
            Err(PasswordVerificationError::InvalidEncoding) => {
                self.verify_dummy_password().await?;
                return Err(PasswordChangeError::AuthenticationFailed);
            }
            Err(PasswordVerificationError::Unavailable) => {
                return Err(PasswordChangeError::StorageUnavailable);
            }
        };
        if !verified {
            return Err(PasswordChangeError::AuthenticationFailed);
        }

        let new_hash = self
            .password_hasher
            .hash_password(request.new_password.as_bytes())
            .await
            .map_err(|_| PasswordChangeError::StorageUnavailable)?;
        if new_hash.is_empty() || new_hash.len() > 4_096 {
            return Err(PasswordChangeError::StorageUnavailable);
        }

        let auth_version = credential
            .auth_version
            .checked_add(1)
            .ok_or(PasswordChangeError::Conflict)?;

        self.change_repository
            .commit_password_change(
                authenticated_user_id,
                authenticated_session_id,
                credential.auth_version,
                &new_hash,
                request.now_ms,
            )
            .await
            .map_err(|error| match error {
                PasswordChangeRepositoryError::Conflict => PasswordChangeError::Conflict,
                PasswordChangeRepositoryError::Unavailable => {
                    PasswordChangeError::StorageUnavailable
                }
            })?;

        Ok(PasswordChangeResult {
            user_id: authenticated_user_id,
            auth_version,
        })
    }

    async fn verify_dummy_password(&self) -> Result<(), PasswordChangeError> {
        match self.password_verifier.verify_password(&[], None).await {
            Ok(_) => Ok(()),
            Err(PasswordVerificationError::InvalidEncoding)
            | Err(PasswordVerificationError::Unavailable) => {
                Err(PasswordChangeError::StorageUnavailable)
            }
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

    struct FakeCredentialRepository {
        result: RefCell<Option<PasswordChangeCredential>>,
        unavailable: bool,
        calls: Cell<u32>,
    }

    impl PasswordChangeCredentialRepository for FakeCredentialRepository {
        async fn find_password_credential(
            &self,
            _user_id: i64,
        ) -> Result<Option<PasswordChangeCredential>, PasswordChangeCredentialError> {
            self.calls.set(self.calls.get() + 1);
            if self.unavailable {
                return Err(PasswordChangeCredentialError::Unavailable);
            }
            Ok(self.result.borrow_mut().take())
        }
    }

    struct FakeVerifier {
        result: Result<bool, PasswordVerificationError>,
        dummy_result: Result<bool, PasswordVerificationError>,
        calls: Cell<u32>,
        dummy_calls: Cell<u32>,
    }

    impl PasswordVerifier for FakeVerifier {
        async fn verify_password(
            &self,
            _password: &[u8],
            stored_hash: Option<&str>,
        ) -> Result<bool, PasswordVerificationError> {
            if stored_hash.is_none() {
                self.dummy_calls.set(self.dummy_calls.get() + 1);
                self.dummy_result
            } else {
                self.calls.set(self.calls.get() + 1);
                self.result
            }
        }
    }

    struct FakeHasher {
        result: Result<String, PasswordHashError>,
        calls: Cell<u32>,
    }

    impl PasswordHashGenerator for FakeHasher {
        async fn hash_password(&self, _password: &[u8]) -> Result<String, PasswordHashError> {
            self.calls.set(self.calls.get() + 1);
            self.result.clone()
        }
    }

    struct FakeChangeRepository {
        result: Result<(), PasswordChangeRepositoryError>,
        calls: Cell<u32>,
        last_user: Cell<i64>,
        last_session: Cell<i64>,
        last_version: Cell<i64>,
        last_hash: RefCell<Option<String>>,
    }

    impl PasswordChangeRepository for FakeChangeRepository {
        async fn commit_password_change(
            &self,
            user_id: i64,
            session_id: i64,
            expected_auth_version: i64,
            password_hash: &str,
            _now_ms: i64,
        ) -> Result<(), PasswordChangeRepositoryError> {
            self.calls.set(self.calls.get() + 1);
            self.last_user.set(user_id);
            self.last_session.set(session_id);
            self.last_version.set(expected_auth_version);
            *self.last_hash.borrow_mut() = Some(password_hash.to_owned());
            self.result
        }
    }

    fn credential(status: UserStatus) -> PasswordChangeCredential {
        PasswordChangeCredential {
            user_id: 7,
            password_hash: "test-versioned-hash".to_owned(),
            status,
            auth_version: 3,
        }
    }

    fn request() -> PasswordChangeRequest {
        PasswordChangeRequest {
            current_password: "old password".to_owned(),
            new_password: "new password".to_owned(),
            now_ms: 2_000,
        }
    }

    type TestPasswordChangeService = PasswordChangeService<
        FakeCredentialRepository,
        FakeVerifier,
        FakeHasher,
        FakeChangeRepository,
    >;

    fn successful_service() -> TestPasswordChangeService {
        PasswordChangeService::new(
            FakeCredentialRepository {
                result: RefCell::new(Some(credential(UserStatus::Active))),
                unavailable: false,
                calls: Cell::new(0),
            },
            FakeVerifier {
                result: Ok(true),
                dummy_result: Ok(false),
                calls: Cell::new(0),
                dummy_calls: Cell::new(0),
            },
            FakeHasher {
                result: Ok("new-versioned-hash".to_owned()),
                calls: Cell::new(0),
            },
            FakeChangeRepository {
                result: Ok(()),
                calls: Cell::new(0),
                last_user: Cell::new(0),
                last_session: Cell::new(0),
                last_version: Cell::new(0),
                last_hash: RefCell::new(None),
            },
        )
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
    fn pending_account_changes_password_and_uses_atomic_repository() {
        let service = PasswordChangeService::new(
            FakeCredentialRepository {
                result: RefCell::new(Some(credential(UserStatus::Pending))),
                unavailable: false,
                calls: Cell::new(0),
            },
            FakeVerifier {
                result: Ok(true),
                dummy_result: Ok(false),
                calls: Cell::new(0),
                dummy_calls: Cell::new(0),
            },
            FakeHasher {
                result: Ok("new-versioned-hash".to_owned()),
                calls: Cell::new(0),
            },
            FakeChangeRepository {
                result: Ok(()),
                calls: Cell::new(0),
                last_user: Cell::new(0),
                last_session: Cell::new(0),
                last_version: Cell::new(0),
                last_hash: RefCell::new(None),
            },
        );
        let result = block_on(service.change_password(7, 11, request()));
        assert_eq!(
            result,
            Ok(PasswordChangeResult {
                user_id: 7,
                auth_version: 4,
            })
        );
        assert_eq!(service.credential_repository.calls.get(), 1);
        assert_eq!(service.password_verifier.calls.get(), 1);
        assert_eq!(service.password_hasher.calls.get(), 1);
        assert_eq!(service.change_repository.calls.get(), 1);
        assert_eq!(service.change_repository.last_user.get(), 7);
        assert_eq!(service.change_repository.last_session.get(), 11);
        assert_eq!(service.change_repository.last_version.get(), 3);
        assert_eq!(
            service.change_repository.last_hash.borrow().as_deref(),
            Some("new-versioned-hash")
        );
    }

    #[test]
    fn wrong_current_password_never_hashes_or_persists_new_password() {
        let service = PasswordChangeService::new(
            FakeCredentialRepository {
                result: RefCell::new(Some(credential(UserStatus::Active))),
                unavailable: false,
                calls: Cell::new(0),
            },
            FakeVerifier {
                result: Ok(false),
                dummy_result: Ok(false),
                calls: Cell::new(0),
                dummy_calls: Cell::new(0),
            },
            FakeHasher {
                result: Ok("unused".to_owned()),
                calls: Cell::new(0),
            },
            FakeChangeRepository {
                result: Ok(()),
                calls: Cell::new(0),
                last_user: Cell::new(0),
                last_session: Cell::new(0),
                last_version: Cell::new(0),
                last_hash: RefCell::new(None),
            },
        );
        assert_eq!(
            block_on(service.change_password(7, 11, request())),
            Err(PasswordChangeError::AuthenticationFailed)
        );
        assert_eq!(service.password_hasher.calls.get(), 0);
        assert_eq!(service.change_repository.calls.get(), 0);
    }

    #[test]
    fn invalid_requests_fail_before_any_credential_or_storage_access() {
        let service = successful_service();
        let over_limit = format!("{}ab", "界".repeat(341));
        assert_eq!(over_limit.len(), 1_025);

        let mut empty_current = request();
        empty_current.current_password.clear();

        let mut oversized_current = request();
        oversized_current.current_password = over_limit.clone();

        let mut empty_new = request();
        empty_new.new_password.clear();

        let mut short_new = request();
        short_new.new_password = format!("{}ab", "界".repeat(3));
        assert_eq!(short_new.new_password.len(), 11);

        let mut oversized_new = request();
        oversized_new.new_password = over_limit;

        let cases = [
            (7, 11, empty_current, "empty current password"),
            (7, 11, oversized_current, "current password over 1024 bytes"),
            (7, 11, empty_new, "empty new password"),
            (7, 11, short_new, "new password shorter than 12 bytes"),
            (7, 11, oversized_new, "new password over 1024 bytes"),
            (0, 11, request(), "non-positive user id"),
            (7, 0, request(), "non-positive Session id"),
        ];

        for (user_id, session_id, invalid, label) in cases {
            assert_eq!(
                block_on(service.change_password(user_id, session_id, invalid)),
                Err(PasswordChangeError::InvalidRequest),
                "{label}",
            );
        }

        let mut negative_time = request();
        negative_time.now_ms = -1;
        assert_eq!(
            block_on(service.change_password(7, 11, negative_time)),
            Err(PasswordChangeError::InvalidRequest),
            "negative timestamp",
        );

        assert_eq!(service.credential_repository.calls.get(), 0);
        assert_eq!(service.password_verifier.calls.get(), 0);
        assert_eq!(service.password_hasher.calls.get(), 0);
        assert_eq!(service.change_repository.calls.get(), 0);
    }

    #[test]
    fn password_byte_length_boundaries_are_inclusive() {
        let current_at_limit = format!("{}a", "界".repeat(341));
        let new_at_limit = format!("{}a", "界".repeat(341));
        assert_eq!(current_at_limit.len(), 1_024);
        assert_eq!(new_at_limit.len(), 1_024);

        let cases = [
            {
                let mut value = request();
                value.new_password = "界".repeat(4);
                assert_eq!(value.new_password.len(), 12);
                value
            },
            {
                let mut value = request();
                value.new_password = new_at_limit;
                value
            },
            {
                let mut value = request();
                value.current_password = current_at_limit;
                value
            },
        ];

        for (index, value) in cases.into_iter().enumerate() {
            let service = successful_service();
            assert_eq!(
                block_on(service.change_password(7, 11, value)),
                Ok(PasswordChangeResult {
                    user_id: 7,
                    auth_version: 4,
                }),
                "inclusive password byte boundary case {index}",
            );
        }
    }

    #[test]
    fn repository_conflicts_and_runtime_failures_are_not_reported_as_success() {
        let service = PasswordChangeService::new(
            FakeCredentialRepository {
                result: RefCell::new(Some(credential(UserStatus::Active))),
                unavailable: false,
                calls: Cell::new(0),
            },
            FakeVerifier {
                result: Ok(true),
                dummy_result: Ok(false),
                calls: Cell::new(0),
                dummy_calls: Cell::new(0),
            },
            FakeHasher {
                result: Ok("new-versioned-hash".to_owned()),
                calls: Cell::new(0),
            },
            FakeChangeRepository {
                result: Err(PasswordChangeRepositoryError::Conflict),
                calls: Cell::new(0),
                last_user: Cell::new(0),
                last_session: Cell::new(0),
                last_version: Cell::new(0),
                last_hash: RefCell::new(None),
            },
        );
        assert_eq!(
            block_on(service.change_password(7, 11, request())),
            Err(PasswordChangeError::Conflict)
        );
    }
}
