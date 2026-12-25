//! 账号创建应用服务及初始凭据签发端口。

use std::collections::HashSet;
use teamwork_identity_domain::account::{
    AccountActor, AccountPolicyError, AccountRole, CreateAccountCommand, authorize_account_creation,
};

/// 账号创建授权所需的服务端上下文。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountCreationContext {
    /// 从服务端 Session 解析出的操作者及其授权范围。
    pub actor: AccountActor,
    /// 当前有效团队 ID 集合。
    pub active_team_ids: HashSet<i64>,
    /// 当前有效用户 ID 集合。
    pub active_user_ids: HashSet<i64>,
}

/// 账号创建请求。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CreateAccountRequest {
    /// 新账号用户名。
    pub username: String,
    /// 新账号显示名称。
    pub display_name: String,
    /// 可选联系邮箱。
    pub email: Option<String>,
    /// 新账号所属团队；团队负责人必须指定自己负责的团队。
    pub team_id: Option<i64>,
    /// 请求指定的直属上级；团队负责人不能覆盖为其他用户。
    pub requested_manager_id: Option<i64>,
    /// 请求授予的角色。
    pub requested_role: AccountRole,
}

/// 已签发的初始凭据。
///
/// initial_password 只允许在创建成功后返回给有权创建账号的操作者；
/// password_hash 只允许进入密码存储，不得记录到日志。
pub struct InitialCredential {
    /// 仅展示一次的初始密码。
    pub initial_password: String,
    /// 按已批准 KDF 参数生成的密码哈希。
    pub password_hash: String,
}

/// 初始凭据签发失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CredentialIssueError {
    /// 密码生成或 KDF 服务不可用。
    Unavailable,
}

/// 初始凭据签发端口。
///
/// 生产实现必须使用通过 Workers 资源验收的密码 KDF；
/// 在 BLK-001/BLK-013 关闭前不得提供生产实现。
#[allow(async_fn_in_trait)]
pub trait InitialCredentialIssuer {
    /// 生成高熵初始密码并返回其密码哈希。
    async fn issue(&self) -> Result<InitialCredential, CredentialIssueError>;
}

/// 待原子持久化的新账号。
///
/// 仓储必须在同一个 D1 Batch 中创建用户、团队成员关系、角色/权限授予和审计记录；
/// 必须在写入时重新校验当前授权状态、用户名唯一性和上级/团队有效性。
pub struct NewAccount {
    /// 原始用户名。
    pub username: String,
    /// 新账号显示名称。
    pub display_name: String,
    /// 可选联系邮箱。
    pub email: Option<String>,
    /// 新账号团队范围。
    pub team_id: Option<i64>,
    /// 服务端确定的直属上级。
    pub manager_id: Option<i64>,
    /// 服务端确定的角色。
    pub role: AccountRole,
    /// 初始密码哈希。
    pub password_hash: String,
    /// 创建者用户 ID。
    pub created_by: i64,
    /// 创建时间，UTC Unix 毫秒。
    pub created_at: i64,
}

/// 账号创建仓储错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountRepositoryError {
    /// D1 仓储再次校验时发现账号字段不符合应用契约。
    InvalidInput,
    /// 用户名或邮箱已被占用，或并发创建冲突。
    Conflict,
    /// 账号、团队、权限或审计数据暂时不可用。
    Unavailable,
}

/// 账号创建持久化端口。
#[allow(async_fn_in_trait)]
pub trait AccountCreationRepository {
    /// 读取操作者、有效团队和有效用户的服务端授权上下文。
    async fn load_context(
        &self,
        actor_id: i64,
    ) -> Result<AccountCreationContext, AccountRepositoryError>;

    /// 原子创建账号、团队成员关系、授权和审计记录，返回新账号 ID。
    async fn create_account_atomic(
        &mut self,
        account: NewAccount,
    ) -> Result<i64, AccountRepositoryError>;
}

/// 创建成功后仅返回一次的账号信息。
///
/// initial_password 是敏感凭据，不实现 Debug，调用方不得写入日志或持久化明文。
pub struct CreatedAccount {
    /// 新账号 ID。
    pub id: i64,
    /// 新账号用户名。
    pub username: String,
    /// 新账号显示名称。
    pub display_name: String,
    /// 新账号团队范围。
    pub team_id: Option<i64>,
    /// 服务端确定的直属上级。
    pub manager_id: Option<i64>,
    /// 服务端确定的角色。
    pub role: AccountRole,
    /// 仅展示一次的初始密码。
    pub initial_password: String,
}

/// 账号创建用例失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CreateAccountError {
    /// 用户、团队或时间标识无效。
    InvalidIdentifier,
    /// 仓储返回的操作者上下文与当前身份不一致。
    InvalidAuthorizationContext,
    /// 账号创建策略拒绝请求。
    Forbidden(AccountPolicyError),
    /// 初始密码生成或哈希服务不可用。
    CredentialUnavailable,
    /// 用户名/邮箱冲突或并发创建冲突。
    Conflict,
    /// 账号或审计数据持久化失败。
    StorageUnavailable,
}

/// 编排账号创建授权、初始凭据签发和原子持久化的应用服务。
pub struct AccountCreationService<R, C> {
    repository: R,
    credential_issuer: C,
}

impl<R, C> AccountCreationService<R, C>
where
    R: AccountCreationRepository,
    C: InitialCredentialIssuer,
{
    /// 使用账号仓储和初始凭据签发端口构造服务。
    pub fn new(repository: R, credential_issuer: C) -> Self {
        Self {
            repository,
            credential_issuer,
        }
    }

    /// 创建账号；直属上级和角色均由服务端策略决定。
    pub async fn create(
        &mut self,
        actor_id: i64,
        request: CreateAccountRequest,
        now_ms: i64,
    ) -> Result<CreatedAccount, CreateAccountError> {
        let username = request.username.trim();
        let display_name = request.display_name.trim();
        let email = request
            .email
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());

        if actor_id <= 0
            || request.team_id.is_some_and(|id| id <= 0)
            || request.requested_manager_id.is_some_and(|id| id <= 0)
            || now_ms < 0
            || username.is_empty()
            || username.len() > 128
            || username.to_lowercase().len() > 128
            || username.chars().any(char::is_control)
            || display_name.is_empty()
            || display_name.chars().count() > 120
            || display_name.chars().any(char::is_control)
            || email.is_some_and(|value| value.len() > 320 || value.chars().any(char::is_control))
        {
            return Err(CreateAccountError::InvalidIdentifier);
        }

        let context = self
            .repository
            .load_context(actor_id)
            .await
            .map_err(map_account_repository_error)?;
        if context.actor.user_id != actor_id {
            return Err(CreateAccountError::InvalidAuthorizationContext);
        }

        let command = CreateAccountCommand {
            username: username.to_owned(),
            display_name: display_name.to_owned(),
            team_id: request.team_id,
            requested_manager_id: request.requested_manager_id,
            requested_role: request.requested_role,
        };
        let decision = authorize_account_creation(
            &context.actor,
            &command,
            &context.active_team_ids,
            &context.active_user_ids,
        )
        .map_err(CreateAccountError::Forbidden)?;

        let credential = self
            .credential_issuer
            .issue()
            .await
            .map_err(|_| CreateAccountError::CredentialUnavailable)?;
        let username = command.username;
        let display_name = command.display_name;
        let email = email.map(str::to_owned);
        let team_id = decision.team_id;
        let manager_id = decision.manager_id;
        let role = decision.role;

        let id = self
            .repository
            .create_account_atomic(NewAccount {
                username: username.clone(),
                display_name: display_name.clone(),
                email,
                team_id,
                manager_id,
                role,
                password_hash: credential.password_hash,
                created_by: actor_id,
                created_at: now_ms,
            })
            .await
            .map_err(map_account_repository_error)?;

        Ok(CreatedAccount {
            id,
            username,
            display_name,
            team_id,
            manager_id,
            role,
            initial_password: credential.initial_password,
        })
    }
}

fn map_account_repository_error(error: AccountRepositoryError) -> CreateAccountError {
    match error {
        AccountRepositoryError::InvalidInput => CreateAccountError::InvalidIdentifier,
        AccountRepositoryError::Conflict => CreateAccountError::Conflict,
        AccountRepositoryError::Unavailable => CreateAccountError::StorageUnavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::Cell,
        future::Future,
        task::{Context, Poll, Waker},
    };
    use teamwork_identity_domain::UserStatus;

    struct FakeRepository {
        context: AccountCreationContext,
        created: Option<NewAccount>,
        error: Option<AccountRepositoryError>,
    }

    impl AccountCreationRepository for FakeRepository {
        async fn load_context(
            &self,
            _actor_id: i64,
        ) -> Result<AccountCreationContext, AccountRepositoryError> {
            Ok(self.context.clone())
        }

        async fn create_account_atomic(
            &mut self,
            account: NewAccount,
        ) -> Result<i64, AccountRepositoryError> {
            if let Some(error) = self.error {
                return Err(error);
            }
            self.created = Some(account);
            Ok(42)
        }
    }

    struct FakeCredentialIssuer {
        called: Cell<bool>,
        error: bool,
    }

    impl InitialCredentialIssuer for FakeCredentialIssuer {
        async fn issue(&self) -> Result<InitialCredential, CredentialIssueError> {
            self.called.set(true);
            if self.error {
                return Err(CredentialIssueError::Unavailable);
            }
            Ok(InitialCredential {
                initial_password: "one-time-test-password".to_owned(),
                password_hash: "test-only-hash".to_owned(),
            })
        }
    }

    fn context() -> AccountCreationContext {
        AccountCreationContext {
            actor: AccountActor {
                user_id: 2,
                status: UserStatus::Active,
                is_system_admin: false,
                team_manager_team_ids: HashSet::new(),
                team_supervisor_team_ids: HashSet::new(),
                team_leader_team_ids: HashSet::from([10]),
                active_team_member_team_ids: HashSet::from([10]),
                permissions: HashSet::from([
                    teamwork_identity_domain::account::PermissionGrant {
                        permission:
                            teamwork_identity_domain::account::Permission::CreateDirectReport,
                        team_id: Some(10),
                    },
                    teamwork_identity_domain::account::PermissionGrant {
                        permission: teamwork_identity_domain::account::Permission::AssignTeamMember,
                        team_id: Some(10),
                    },
                ]),
            },
            active_team_ids: HashSet::from([10, 20]),
            active_user_ids: HashSet::from([1, 2, 3]),
        }
    }

    fn request() -> CreateAccountRequest {
        CreateAccountRequest {
            username: " new.member ".to_owned(),
            display_name: " 新成员 ".to_owned(),
            email: Some("new.member@example.test".to_owned()),
            team_id: Some(10),
            requested_manager_id: None,
            requested_role: AccountRole::Member,
        }
    }

    fn assert_invalid_request(
        actor_id: i64,
        request: CreateAccountRequest,
        now_ms: i64,
        label: &str,
    ) {
        let mut service = AccountCreationService::new(
            FakeRepository {
                context: context(),
                created: None,
                error: None,
            },
            FakeCredentialIssuer {
                called: Cell::new(false),
                error: false,
            },
        );
        let result = block_on(service.create(actor_id, request, now_ms));
        assert!(
            matches!(result, Err(CreateAccountError::InvalidIdentifier)),
            "{label}",
        );
        assert!(!service.credential_issuer.called.get(), "{label}");
        assert!(service.repository.created.is_none(), "{label}");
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
    fn repository_invalid_input_maps_to_invalid_identifier() {
        assert_eq!(
            map_account_repository_error(AccountRepositoryError::InvalidInput),
            CreateAccountError::InvalidIdentifier,
        );
    }

    #[test]
    fn team_leader_creates_direct_report_and_receives_one_time_password() {
        let issuer = FakeCredentialIssuer {
            called: Cell::new(false),
            error: false,
        };
        let mut service = AccountCreationService::new(
            FakeRepository {
                context: context(),
                created: None,
                error: None,
            },
            issuer,
        );
        let created = block_on(service.create(2, request(), 1_000)).unwrap();
        assert_eq!(created.id, 42);
        assert_eq!(created.username, "new.member");
        assert_eq!(created.manager_id, Some(2));
        assert_eq!(created.role, AccountRole::Member);
        assert_eq!(created.initial_password, "one-time-test-password");
        let persisted = service.repository.created.as_ref().unwrap();
        assert_eq!(persisted.created_by, 2);
        assert_eq!(persisted.manager_id, Some(2));
        assert_eq!(persisted.password_hash, "test-only-hash");
    }

    #[test]
    fn unauthorized_request_does_not_issue_credentials_or_write_account() {
        let mut invalid = request();
        invalid.team_id = Some(20);
        let issuer = FakeCredentialIssuer {
            called: Cell::new(false),
            error: false,
        };
        let mut service = AccountCreationService::new(
            FakeRepository {
                context: context(),
                created: None,
                error: None,
            },
            issuer,
        );
        assert!(matches!(
            block_on(service.create(2, invalid, 1_000)),
            Err(CreateAccountError::Forbidden(_))
        ));
        assert!(!service.credential_issuer.called.get());
        assert!(service.repository.created.is_none());
    }

    #[test]
    fn credential_and_storage_failures_fail_closed() {
        let issuer = FakeCredentialIssuer {
            called: Cell::new(false),
            error: true,
        };
        let mut service = AccountCreationService::new(
            FakeRepository {
                context: context(),
                created: None,
                error: None,
            },
            issuer,
        );
        assert!(matches!(
            block_on(service.create(2, request(), 1_000)),
            Err(CreateAccountError::CredentialUnavailable)
        ));
        assert!(service.repository.created.is_none());

        let mut service = AccountCreationService::new(
            FakeRepository {
                context: context(),
                created: None,
                error: Some(AccountRepositoryError::Conflict),
            },
            FakeCredentialIssuer {
                called: Cell::new(false),
                error: false,
            },
        );
        assert!(matches!(
            block_on(service.create(2, request(), 1_000)),
            Err(CreateAccountError::Conflict)
        ));
    }
    #[test]
    fn invalid_account_identifiers_fail_before_credential_issuance() {
        let mut cases: Vec<(&str, CreateAccountRequest)> = Vec::new();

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
        value.email = Some("person\n@example.test".to_owned());
        cases.push(("email contains a control character", value));

        let mut value = request();
        value.team_id = Some(0);
        cases.push(("team id must be positive", value));

        let mut value = request();
        value.requested_manager_id = Some(0);
        cases.push(("manager id must be positive", value));

        for (label, value) in cases {
            assert_invalid_request(2, value, 1_000, label);
        }
        assert_invalid_request(0, request(), 1_000, "actor id must be positive");
        assert_invalid_request(2, request(), -1, "creation time must not be negative");
    }

    #[test]
    fn blank_email_is_omitted_and_multibyte_display_name_uses_character_limit() {
        let mut value = request();
        value.email = Some(" \t ".to_owned());
        value.display_name = "界".repeat(120);
        let mut service = AccountCreationService::new(
            FakeRepository {
                context: context(),
                created: None,
                error: None,
            },
            FakeCredentialIssuer {
                called: Cell::new(false),
                error: false,
            },
        );

        let created = block_on(service.create(2, value, 1_000)).unwrap();
        assert_eq!(created.display_name.chars().count(), 120);
        let persisted = service.repository.created.as_ref().unwrap();
        assert_eq!(persisted.display_name.chars().count(), 120);
        assert_eq!(persisted.email, None);
    }
}
