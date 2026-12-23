//! 团队与项目资源生命周期应用服务。

use teamwork_identity_domain::authorization::{AuthorizationSnapshot, ResourceScope};

use crate::authorization::{AuthorizationRepository, AuthorizationRepositoryError};

/// 资源生命周期仓储错误。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OrganizationResourceRepositoryError {
    /// 目标资源或初始化负责人不存在。
    NotFound,
    /// 唯一键冲突、资源状态变化或版本冲突。
    Conflict,
    /// 仓储重新校验时发现权限已失效。
    Forbidden,
    /// D1 或审计存储不可用。
    Unavailable,
}

/// 团队/项目资源生命周期原子持久化端口。
///
/// 所有写操作必须在一个 D1 Batch 中提交资源、成员、角色、代理撤销事件和审计。
#[allow(async_fn_in_trait)]
pub trait OrganizationResourceRepository {
    /// 查询项目所属团队 ID；实现必须只读并在 D1 中按 project_id 查询。
    async fn load_project_team_id(
        &self,
        project_id: i64,
    ) -> Result<i64, OrganizationResourceRepositoryError>;

    /// 创建团队、初始团队经理成员关系、team_manager 角色和审计。
    async fn create_team_atomic(
        &mut self,
        actor_id: i64,
        team_key: &str,
        name: &str,
        description: Option<&str>,
        initial_manager_id: i64,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError>;

    /// 更新 active 团队名称/说明并递增版本。
    async fn update_team_atomic(
        &mut self,
        actor_id: i64,
        team_id: i64,
        expected_version: i64,
        name: &str,
        description: Option<&str>,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError>;

    /// 归档团队、全部子项目，并级联终止成员和 Scope 授权。
    async fn archive_team_atomic(
        &mut self,
        actor_id: i64,
        team_id: i64,
        expected_version: i64,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError>;

    /// 恢复团队资源并创建新的初始经理授权，不恢复历史成员或权限。
    async fn restore_team_atomic(
        &mut self,
        actor_id: i64,
        team_id: i64,
        expected_version: i64,
        new_manager_id: i64,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError>;

    /// 在 active 团队下创建项目；可选在同批次创建项目负责人关系和角色。
    async fn create_project_atomic(
        &mut self,
        actor_id: i64,
        team_id: i64,
        project_key: &str,
        name: &str,
        description: Option<&str>,
        initial_project_leader_id: Option<i64>,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError>;

    /// 更新 active 项目名称/说明并递增版本。
    async fn update_project_atomic(
        &mut self,
        actor_id: i64,
        project_id: i64,
        expected_version: i64,
        name: &str,
        description: Option<&str>,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError>;

    /// 归档项目并永久终止其成员和 Project Scope 授权。
    async fn archive_project_atomic(
        &mut self,
        actor_id: i64,
        project_id: i64,
        expected_version: i64,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError>;

    /// 恢复项目资源；不恢复历史项目成员、角色或代理。
    async fn restore_project_atomic(
        &mut self,
        actor_id: i64,
        project_id: i64,
        expected_version: i64,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError>;
}

/// 团队创建命令。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CreateTeamCommand<'a> {
    /// 全局唯一且创建后不可变的团队标识。
    pub team_key: &'a str,
    /// 团队名称。
    pub name: &'a str,
    /// 团队说明。
    pub description: Option<&'a str>,
    /// 初始团队经理用户 ID。
    pub initial_manager_id: i64,
}

/// 团队元数据更新命令。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UpdateTeamCommand<'a> {
    /// 团队 ID。
    pub team_id: i64,
    /// 客户端读取团队时的版本号。
    pub expected_version: i64,
    /// 新团队名称。
    pub name: &'a str,
    /// 新团队说明。
    pub description: Option<&'a str>,
}

/// 团队恢复命令。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RestoreTeamCommand {
    /// 团队 ID。
    pub team_id: i64,
    /// 客户端读取归档团队时的版本号。
    pub expected_version: i64,
    /// 新的 active 初始团队经理 ID。
    pub new_manager_id: i64,
}

/// 项目创建命令。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CreateProjectCommand<'a> {
    /// 所属团队 ID。
    pub team_id: i64,
    /// 团队内唯一且创建后不可变的项目标识。
    pub project_key: &'a str,
    /// 项目名称。
    pub name: &'a str,
    /// 项目说明。
    pub description: Option<&'a str>,
    /// 可选的初始项目负责人；仅系统管理员可指定。
    pub initial_project_leader_id: Option<i64>,
}

/// 项目元数据更新命令。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UpdateProjectCommand<'a> {
    /// 项目 ID。
    pub project_id: i64,
    /// 客户端读取项目时的版本号。
    pub expected_version: i64,
    /// 新项目名称。
    pub name: &'a str,
    /// 新项目说明。
    pub description: Option<&'a str>,
}

/// 资源生命周期用例失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OrganizationResourceError {
    /// 用户、资源、版本、文本或 key 格式无效。
    InvalidInput,
    /// 当前用户没有目标资源操作权限。
    Forbidden,
    /// 授权快照中的用户与当前 Session 不一致。
    InvalidAuthorizationContext,
    /// 资源或初始负责人不存在。
    NotFound,
    /// 唯一键冲突、资源状态不符或版本过期。
    Conflict,
    /// 认证、资源、成员、授权或审计存储不可用。
    StorageUnavailable,
}

/// 编排团队与项目资源权限、输入校验及原子持久化的应用服务。
pub struct OrganizationResourceService<A, R> {
    authorization_repository: A,
    resource_repository: R,
}

impl<A, R> OrganizationResourceService<A, R>
where
    A: AuthorizationRepository,
    R: OrganizationResourceRepository,
{
    /// 使用授权快照和资源生命周期仓储构造服务。
    pub fn new(authorization_repository: A, resource_repository: R) -> Self {
        Self {
            authorization_repository,
            resource_repository,
        }
    }

    /// 创建团队；只有系统管理员可以创建并指定初始团队经理。
    pub async fn create_team(
        &mut self,
        actor_id: i64,
        command: CreateTeamCommand<'_>,
        now: i64,
    ) -> Result<(), OrganizationResourceError> {
        validate_actor(actor_id, now)?;
        validate_key(command.team_key)?;
        validate_name(command.name)?;
        validate_description(command.description)?;
        if command.initial_manager_id <= 0 {
            return Err(OrganizationResourceError::InvalidInput);
        }
        let authorization = self.load_authorization(actor_id).await?;
        require_system_admin(&authorization)?;
        self.resource_repository
            .create_team_atomic(
                actor_id,
                command.team_key,
                command.name.trim(),
                normalize_description(command.description),
                command.initial_manager_id,
                now,
            )
            .await
            .map_err(map_repository_error)
    }

    /// 修改 active 团队名称/说明；key 不允许修改。
    pub async fn update_team(
        &mut self,
        actor_id: i64,
        command: UpdateTeamCommand<'_>,
        now: i64,
    ) -> Result<(), OrganizationResourceError> {
        validate_actor(actor_id, now)?;
        validate_resource_version(command.team_id, command.expected_version)?;
        validate_name(command.name)?;
        validate_description(command.description)?;
        let authorization = self.load_authorization(actor_id).await?;
        if !is_system_admin(&authorization)
            && !authorization.has_permission(
                "team:manage",
                ResourceScope::Team(command.team_id),
            )
        {
            return Err(OrganizationResourceError::Forbidden);
        }
        self.resource_repository
            .update_team_atomic(
                actor_id,
                command.team_id,
                command.expected_version,
                command.name.trim(),
                normalize_description(command.description),
                now,
            )
            .await
            .map_err(map_repository_error)
    }

    /// 归档团队；只有系统管理员可执行高影响级联归档。
    pub async fn archive_team(
        &mut self,
        actor_id: i64,
        team_id: i64,
        expected_version: i64,
        now: i64,
    ) -> Result<(), OrganizationResourceError> {
        validate_actor(actor_id, now)?;
        validate_resource_version(team_id, expected_version)?;
        let authorization = self.load_authorization(actor_id).await?;
        require_system_admin(&authorization)?;
        self.resource_repository
            .archive_team_atomic(actor_id, team_id, expected_version, now)
            .await
            .map_err(map_repository_error)
    }

    /// 恢复团队并显式建立新的初始经理授权；不会恢复任何历史权限。
    pub async fn restore_team(
        &mut self,
        actor_id: i64,
        command: RestoreTeamCommand,
        now: i64,
    ) -> Result<(), OrganizationResourceError> {
        validate_actor(actor_id, now)?;
        validate_resource_version(command.team_id, command.expected_version)?;
        if command.new_manager_id <= 0 {
            return Err(OrganizationResourceError::InvalidInput);
        }
        let authorization = self.load_authorization(actor_id).await?;
        require_system_admin(&authorization)?;
        self.resource_repository
            .restore_team_atomic(
                actor_id,
                command.team_id,
                command.expected_version,
                command.new_manager_id,
                now,
            )
            .await
            .map_err(map_repository_error)
    }

    /// 在 active 团队下创建项目；可选指定初始负责人仅限系统管理员。
    pub async fn create_project(
        &mut self,
        actor_id: i64,
        command: CreateProjectCommand<'_>,
        now: i64,
    ) -> Result<(), OrganizationResourceError> {
        validate_actor(actor_id, now)?;
        if command.team_id <= 0
            || command
                .initial_project_leader_id
                .is_some_and(|user_id| user_id <= 0)
        {
            return Err(OrganizationResourceError::InvalidInput);
        }
        validate_key(command.project_key)?;
        validate_name(command.name)?;
        validate_description(command.description)?;
        let authorization = self.load_authorization(actor_id).await?;
        let is_admin = is_system_admin(&authorization);
        if !is_admin
            && !authorization.has_permission(
                "team:manage",
                ResourceScope::Team(command.team_id),
            )
        {
            return Err(OrganizationResourceError::Forbidden);
        }
        if command.initial_project_leader_id.is_some() && !is_admin {
            return Err(OrganizationResourceError::Forbidden);
        }
        self.resource_repository
            .create_project_atomic(
                actor_id,
                command.team_id,
                command.project_key,
                command.name.trim(),
                normalize_description(command.description),
                command.initial_project_leader_id,
                now,
            )
            .await
            .map_err(map_repository_error)
    }

    /// 修改 active 项目名称/说明；项目 key 和 team_id 不允许修改。
    pub async fn update_project(
        &mut self,
        actor_id: i64,
        command: UpdateProjectCommand<'_>,
        now: i64,
    ) -> Result<(), OrganizationResourceError> {
        validate_actor(actor_id, now)?;
        validate_resource_version(command.project_id, command.expected_version)?;
        validate_name(command.name)?;
        validate_description(command.description)?;
        let authorization = self.load_authorization(actor_id).await?;
        let project_team_id = self
            .resource_repository
            .load_project_team_id(command.project_id)
            .await
            .map_err(map_repository_error)?;
        if !is_system_admin(&authorization)
            && !authorization.has_permission(
                "project:manage",
                ResourceScope::Project(command.project_id),
            )
            && !authorization.has_permission(
                "team:manage",
                ResourceScope::Team(project_team_id),
            )
        {
            return Err(OrganizationResourceError::Forbidden);
        }
        self.resource_repository
            .update_project_atomic(
                actor_id,
                command.project_id,
                command.expected_version,
                command.name.trim(),
                normalize_description(command.description),
                now,
            )
            .await
            .map_err(map_repository_error)
    }

    /// 归档项目并永久终止项目 Scope 成员授权；团队负责人和项目负责人可管理其 Scope。
    pub async fn archive_project(
        &mut self,
        actor_id: i64,
        project_id: i64,
        expected_version: i64,
        now: i64,
    ) -> Result<(), OrganizationResourceError> {
        validate_actor(actor_id, now)?;
        validate_resource_version(project_id, expected_version)?;
        let authorization = self.load_authorization(actor_id).await?;
        let project_team_id = self
            .resource_repository
            .load_project_team_id(project_id)
            .await
            .map_err(map_repository_error)?;
        if !is_system_admin(&authorization)
            && !authorization.has_permission(
                "project:manage",
                ResourceScope::Project(project_id),
            )
            && !authorization.has_permission(
                "team:manage",
                ResourceScope::Team(project_team_id),
            )
        {
            return Err(OrganizationResourceError::Forbidden);
        }
        self.resource_repository
            .archive_project_atomic(actor_id, project_id, expected_version, now)
            .await
            .map_err(map_repository_error)
    }

    /// 恢复项目资源；不恢复任何项目成员、角色或代理。
    pub async fn restore_project(
        &mut self,
        actor_id: i64,
        project_id: i64,
        expected_version: i64,
        now: i64,
    ) -> Result<(), OrganizationResourceError> {
        validate_actor(actor_id, now)?;
        validate_resource_version(project_id, expected_version)?;
        let authorization = self.load_authorization(actor_id).await?;
        let project_team_id = self
            .resource_repository
            .load_project_team_id(project_id)
            .await
            .map_err(map_repository_error)?;
        if !is_system_admin(&authorization)
            && !authorization.has_permission(
                "project:manage",
                ResourceScope::Project(project_id),
            )
            && !authorization.has_permission(
                "team:manage",
                ResourceScope::Team(project_team_id),
            )
        {
            return Err(OrganizationResourceError::Forbidden);
        }
        self.resource_repository
            .restore_project_atomic(actor_id, project_id, expected_version, now)
            .await
            .map_err(map_repository_error)
    }

    async fn load_authorization(
        &self,
        actor_id: i64,
    ) -> Result<AuthorizationSnapshot, OrganizationResourceError> {
        let authorization = self
            .authorization_repository
            .load_authorization(actor_id)
            .await
            .map_err(map_authorization_error)?;
        if authorization.user_id != actor_id {
            return Err(OrganizationResourceError::InvalidAuthorizationContext);
        }
        Ok(authorization)
    }
}

fn validate_actor(actor_id: i64, now: i64) -> Result<(), OrganizationResourceError> {
    if actor_id <= 0 || now < 0 {
        Err(OrganizationResourceError::InvalidInput)
    } else {
        Ok(())
    }
}

fn validate_resource_version(
    resource_id: i64,
    expected_version: i64,
) -> Result<(), OrganizationResourceError> {
    if resource_id <= 0 || expected_version <= 0 || expected_version == i64::MAX {
        Err(OrganizationResourceError::InvalidInput)
    } else {
        Ok(())
    }
}

fn validate_key(value: &str) -> Result<(), OrganizationResourceError> {
    let value = value.trim();
    let valid = (1..=48).contains(&value.len())
        && value.is_ascii()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        && value
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && value
            .as_bytes()
            .last()
            .is_some_and(u8::is_ascii_alphanumeric);
    if valid {
        Ok(())
    } else {
        Err(OrganizationResourceError::InvalidInput)
    }
}

fn validate_name(value: &str) -> Result<(), OrganizationResourceError> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > 120 || value.chars().any(char::is_control) {
        Err(OrganizationResourceError::InvalidInput)
    } else {
        Ok(())
    }
}

fn validate_description(value: Option<&str>) -> Result<(), OrganizationResourceError> {
    if value.is_some_and(|text| {
        text.chars().count() > 2_000 || text.chars().any(|character| character == '\0')
    }) {
        Err(OrganizationResourceError::InvalidInput)
    } else {
        Ok(())
    }
}

fn normalize_description(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|text| !text.is_empty())
}

fn is_system_admin(authorization: &AuthorizationSnapshot) -> bool {
    authorization.has_permission("system:admin", ResourceScope::Global)
}

fn require_system_admin(
    authorization: &AuthorizationSnapshot,
) -> Result<(), OrganizationResourceError> {
    if is_system_admin(authorization) {
        Ok(())
    } else {
        Err(OrganizationResourceError::Forbidden)
    }
}

fn map_authorization_error(error: AuthorizationRepositoryError) -> OrganizationResourceError {
    match error {
        AuthorizationRepositoryError::Unavailable => OrganizationResourceError::StorageUnavailable,
    }
}

fn map_repository_error(
    error: OrganizationResourceRepositoryError,
) -> OrganizationResourceError {
    match error {
        OrganizationResourceRepositoryError::NotFound => OrganizationResourceError::NotFound,
        OrganizationResourceRepositoryError::Conflict => OrganizationResourceError::Conflict,
        OrganizationResourceRepositoryError::Forbidden => OrganizationResourceError::Forbidden,
        OrganizationResourceRepositoryError::Unavailable => {
            OrganizationResourceError::StorageUnavailable
        }
    }
}
