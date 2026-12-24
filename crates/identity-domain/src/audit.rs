//! 审计事件类型与字段校验。

/// 审计动作。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuditAction {
    /// 创建公司账号。
    AccountCreated,
    /// 禁用公司账号。
    AccountDisabled,
    /// 归档公司账号。
    AccountArchived,
    /// 管理员重置密码。
    PasswordReset,
    /// 撤销登录会话。
    SessionRevoked,
    /// 授予角色或权限。
    RoleGranted,
    /// 撤销角色或权限。
    RoleRevoked,
    /// 创建团队。
    TeamCreated,
    /// 添加团队成员。
    TeamMemberAdded,
    /// 移除团队成员。
    TeamMemberRemoved,
    /// 创建项目。
    ProjectCreated,
    /// 添加项目成员。
    ProjectMemberAdded,
    /// 移除项目成员。
    ProjectMemberRemoved,
    /// 创建任务。
    TaskCreated,
    /// 更新任务字段。
    TaskUpdated,
    /// 变更任务状态。
    TaskStatusChanged,
    /// 更新任务进度。
    TaskProgressUpdated,
    /// 导出审计记录或统计数据。
    AuditExported,
}

impl AuditAction {
    /// 返回数据库中持久化的稳定动作标识。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AccountCreated => "account.created",
            Self::AccountDisabled => "account.disabled",
            Self::AccountArchived => "account.archived",
            Self::PasswordReset => "password.reset",
            Self::SessionRevoked => "session.revoked",
            Self::RoleGranted => "role.granted",
            Self::RoleRevoked => "role.revoked",
            Self::TeamCreated => "team.created",
            Self::TeamMemberAdded => "team.member_added",
            Self::TeamMemberRemoved => "team.member_removed",
            Self::ProjectCreated => "project.created",
            Self::ProjectMemberAdded => "project.member_added",
            Self::ProjectMemberRemoved => "project.member_removed",
            Self::TaskCreated => "task.created",
            Self::TaskUpdated => "task.updated",
            Self::TaskStatusChanged => "task.status_changed",
            Self::TaskProgressUpdated => "task.progress_updated",
            Self::AuditExported => "audit.exported",
        }
    }
}

/// 审计目标类型。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuditTargetType {
    /// 公司用户账号。
    User,
    /// 登录会话。
    Session,
    /// 团队。
    Team,
    /// 项目。
    Project,
    /// 任务。
    Task,
}

impl AuditTargetType {
    /// 返回数据库中持久化的稳定目标标识。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Session => "session",
            Self::Team => "team",
            Self::Project => "project",
            Self::Task => "task",
        }
    }
}

/// 待持久化的审计事件。
///
/// metadata_json 只允许写入经过 allowlist 筛选的业务元数据；
/// 禁止包含密码、原始 Session Token、TokenHash、Cookie 或密钥。
#[derive(Clone, Eq, PartialEq)]
pub struct AuditEvent {
    /// 执行动作的已认证用户 ID。
    pub actor_id: i64,
    /// 审计动作。
    pub action: AuditAction,
    /// 被操作资源类型。
    pub target_type: AuditTargetType,
    /// 被操作资源 ID。
    pub target_id: i64,
    /// 面向管理员的简短说明。
    pub summary: String,
    /// 已脱敏的 JSON 元数据。
    pub metadata_json: String,
    /// 事件时间，UTC Unix 毫秒。
    pub created_at: i64,
}

/// 审计事件字段校验失败原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuditEventError {
    /// 操作者或目标资源标识无效。
    InvalidIdentifier,
    /// 说明文本不能为空。
    EmptySummary,
    /// 元数据 JSON 不能为空。
    EmptyMetadata,
    /// 事件时间无效。
    InvalidTimestamp,
}

/// 校验审计事件的通用字段约束。
///
/// JSON 语法、外键、动作白名单和目标类型白名单由 D1 schema 再次约束。
pub fn validate_audit_event(event: &AuditEvent) -> Result<(), AuditEventError> {
    if event.actor_id <= 0 || event.target_id <= 0 {
        return Err(AuditEventError::InvalidIdentifier);
    }
    if event.created_at < 0 {
        return Err(AuditEventError::InvalidTimestamp);
    }
    if event.summary.trim().is_empty() {
        return Err(AuditEventError::EmptySummary);
    }
    if event.metadata_json.trim().is_empty() {
        return Err(AuditEventError::EmptyMetadata);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event() -> AuditEvent {
        AuditEvent {
            actor_id: 1,
            action: AuditAction::AccountCreated,
            target_type: AuditTargetType::User,
            target_id: 2,
            summary: "创建成员账号".to_owned(),
            metadata_json: r#"{"team_id":10}"#.to_owned(),
            created_at: 100,
        }
    }

    #[test]
    fn valid_event_has_stable_storage_identifiers() {
        let event = event();
        assert_eq!(validate_audit_event(&event), Ok(()));
        assert_eq!(event.action.as_str(), "account.created");
        assert_eq!(event.target_type.as_str(), "user");
    }

    #[test]
    fn invalid_identifiers_and_empty_fields_are_rejected() {
        let mut invalid = event();
        invalid.actor_id = 0;
        assert_eq!(
            validate_audit_event(&invalid),
            Err(AuditEventError::InvalidIdentifier)
        );

        let mut invalid = event();
        invalid.target_id = -1;
        assert_eq!(
            validate_audit_event(&invalid),
            Err(AuditEventError::InvalidIdentifier)
        );

        let mut invalid = event();
        invalid.summary = "  ".to_owned();
        assert_eq!(
            validate_audit_event(&invalid),
            Err(AuditEventError::EmptySummary)
        );

        let mut invalid = event();
        invalid.metadata_json = " ".to_owned();
        assert_eq!(
            validate_audit_event(&invalid),
            Err(AuditEventError::EmptyMetadata)
        );
    }

    #[test]
    fn negative_timestamp_is_rejected() {
        let mut invalid = event();
        invalid.created_at = -1;
        assert_eq!(
            validate_audit_event(&invalid),
            Err(AuditEventError::InvalidTimestamp)
        );
    }
}
