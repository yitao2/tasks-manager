//! 账号终态归档的应用服务与原子持久化端口。

use teamwork_identity_domain::{
    UserStatus,
    account_archive::{
        AccountArchiveActor, AccountArchiveDecision, AccountArchivePolicyError,
        AccountArchiveTarget, decide_account_archive,
    },
};

/// 账号归档仓储错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountArchiveRepositoryError {
    /// 账号状态、认证版本或授权在并发期间发生变化。
    Conflict,
    /// 目标账号不存在。
    NotFound,
    /// D1、Session 或审计存储不可用。
    Unavailable,
}

/// 账号归档前读取的操作者与目标账号快照。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountArchiveContext {
    /// 从已验证 Session 取得的操作者信息。
    pub actor: AccountArchiveActor,
    /// 目标账号状态、认证版本及归档前置条件。
    pub target: AccountArchiveTarget,
}

/// 账号归档快照读取与原子写入端口。
///
/// 实现必须在单一 D1 Batch 中归档账号、递增 auth_version、撤销 Session、终止当前
/// 团队/项目成员关系、撤销 Team/Project Scope 角色与双向代理，并追加不可变审计。
/// 任一语句失败都必须使整个 Batch 回滚；批次内必须重新校验归档前置条件。
#[allow(async_fn_in_trait)]
pub trait AccountArchiveRepository {
    /// 读取操作者权限、目标账号和归档前置条件。
    async fn load_context(
        &self,
        actor_id: i64,
        target_user_id: i64,
    ) -> Result<AccountArchiveContext, AccountArchiveRepositoryError>;

    /// 原子执行归档决策及所有关联授权撤销。
    async fn archive_account_atomic(
        &mut self,
        decision: AccountArchiveDecision,
        now: i64,
    ) -> Result<(), AccountArchiveRepositoryError>;
}

/// 账号归档成功回执。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountArchiveResult {
    /// 已归档的用户 ID。
    pub user_id: i64,
}

/// 账号归档用例失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountArchiveError {
    /// 用户标识或当前时间无效。
    InvalidIdentifier,
    /// 仓储返回的操作者身份与已验证 Session 不一致。
    InvalidActorContext,
    /// 领域规则拒绝归档请求。
    Forbidden(AccountArchivePolicyError),
    /// 目标账号不存在。
    TargetNotFound,
    /// 账号状态、认证版本或授权发生并发冲突。
    Conflict,
    /// D1 或审计存储失败。
    StorageUnavailable,
}

/// 编排账号归档前置校验和原子 D1 持久化的应用服务。
pub struct AccountArchiveService<R> {
    repository: R,
}

impl<R> AccountArchiveService<R>
where
    R: AccountArchiveRepository,
{
    /// 使用账号归档仓储构造应用服务。
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// 归档已禁用的目标账号；actor_id 必须来自服务端已验证 Session。
    pub async fn archive(
        &mut self,
        actor_id: i64,
        target_user_id: i64,
        now: i64,
    ) -> Result<AccountArchiveResult, AccountArchiveError> {
        if actor_id <= 0 || target_user_id <= 0 || now < 0 {
            return Err(AccountArchiveError::InvalidIdentifier);
        }

        let context = self
            .repository
            .load_context(actor_id, target_user_id)
            .await
            .map_err(map_repository_error)?;
        if context.actor.user_id != actor_id {
            return Err(AccountArchiveError::InvalidActorContext);
        }

        let decision = decide_account_archive(context.actor, context.target)
            .map_err(AccountArchiveError::Forbidden)?;

        self.repository
            .archive_account_atomic(decision, now)
            .await
            .map_err(map_repository_error)?;

        Ok(AccountArchiveResult {
            user_id: decision.target_user_id,
        })
    }
}

fn map_repository_error(error: AccountArchiveRepositoryError) -> AccountArchiveError {
    match error {
        AccountArchiveRepositoryError::Conflict => AccountArchiveError::Conflict,
        AccountArchiveRepositoryError::NotFound => AccountArchiveError::TargetNotFound,
        AccountArchiveRepositoryError::Unavailable => AccountArchiveError::StorageUnavailable,
    }
}

/// 账号状态归档后必须保持为不可逆终态。
pub fn is_terminal_archive_status(status: UserStatus) -> bool {
    status == UserStatus::Archived
}
