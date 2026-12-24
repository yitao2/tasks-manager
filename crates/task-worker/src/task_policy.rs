use serde::Deserialize;
use topcoat::context::Cx;
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use crate::authorization_repository::D1AuthorizationRepository;
use teamwork_identity_application::authorization::EffectiveAuthorizationRepository;
use teamwork_identity_domain::authorization::ResourceScope;
use teamwork_task_application::{
    TaskPolicy, TaskPolicyError, can_reopen_task_with_scoped_permissions,
    creation::{TaskCreationGrant, TaskCreationMode, TaskCreationPolicy, TaskCreationPolicyError},
    edit::{TaskDetailsEditGrant, TaskDetailsEditPolicy, TaskDetailsEditPolicyError},
};
use teamwork_task_domain::{Task, TaskSource, TaskStatus};

/// 基于有效 Session 用户、团队/项目成员关系和统一 RBAC 表执行任务创建授权。
pub struct D1TaskCreationPolicy<'a> {
    cx: &'a Cx,
}

impl<'a> D1TaskCreationPolicy<'a> {
    /// 使用当前 Worker 请求上下文创建任务授权策略。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }
}

#[derive(Deserialize)]
struct TaskCreationAuthorizationRow {
    actor_is_active_member: i64,
    assignee_is_active_member: i64,
    project_is_valid: i64,
    actor_is_project_member: i64,
    assignee_is_project_member: i64,
    is_system_admin: i64,
    can_create_team: i64,
    can_assign_team: i64,
    can_create_project: i64,
    can_assign_project: i64,
}

impl TaskCreationPolicy for D1TaskCreationPolicy<'_> {
    async fn authorize_create(
        &self,
        actor_id: i64,
        team_id: i64,
        project_id: Option<i64>,
        requested_assignee_id: Option<i64>,
    ) -> Result<TaskCreationGrant, TaskCreationPolicyError> {
        if actor_id <= 0
            || team_id <= 0
            || project_id.is_some_and(|id| id <= 0)
            || requested_assignee_id.is_some_and(|id| id <= 0)
        {
            return Err(TaskCreationPolicyError::Denied);
        }

        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| TaskCreationPolicyError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let team_value = team_id.to_string();
        let assignee_value = requested_assignee_id.unwrap_or(actor_id).to_string();
        let project_value = project_id.map(|id| id.to_string());
        let actor = D1Type::Text(actor_value.as_str());
        let team = D1Type::Text(team_value.as_str());
        let assignee = D1Type::Text(assignee_value.as_str());
        let project = optional_text(project_value.as_deref());

        let row = db
            .prepare(
                "SELECT                     EXISTS(SELECT 1 FROM team_members tm JOIN teams t ON t.id = tm.team_id AND t.status = 'active' WHERE tm.team_id = ? AND tm.user_id = ? AND tm.status = 'active') AS actor_is_active_member,                     EXISTS(SELECT 1 FROM users u JOIN team_members tm ON tm.user_id = u.id AND tm.status = 'active' AND tm.team_id = ? JOIN teams t ON t.id = tm.team_id AND t.status = 'active' WHERE u.id = ? AND u.status = 'active') AS assignee_is_active_member,                     CASE WHEN ? IS NULL THEN 1 ELSE EXISTS(SELECT 1 FROM projects p WHERE p.id = ? AND p.team_id = ? AND p.status = 'active') END AS project_is_valid,                     CASE WHEN ? IS NULL THEN 1 ELSE EXISTS(SELECT 1 FROM project_members pm JOIN projects p ON p.id = pm.project_id AND p.status = 'active' WHERE pm.project_id = ? AND pm.user_id = ? AND pm.status = 'active') END AS actor_is_project_member,                     CASE WHEN ? IS NULL THEN 1 ELSE EXISTS(SELECT 1 FROM project_members pm JOIN projects p ON p.id = pm.project_id AND p.status = 'active' WHERE pm.project_id = ? AND pm.user_id = ? AND pm.status = 'active') END AS assignee_is_project_member,                     EXISTS(SELECT 1 FROM users u JOIN user_roles ur ON ur.user_id = u.id AND ur.scope_type = 'global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL JOIN roles r ON r.id = ur.role_id AND r.role_key = 'system_admin' WHERE u.id = ? AND u.status = 'active') AS is_system_admin,                     EXISTS(SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = ? AND ur.scope_type = 'team' AND ur.scope_id = ? AND ur.revoked_at IS NULL AND p.permission_key = 'task:create') AS can_create_team,                     EXISTS(SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = ? AND ur.scope_type = 'team' AND ur.scope_id = ? AND ur.revoked_at IS NULL AND p.permission_key = 'task:assign') AS can_assign_team,                     CASE WHEN ? IS NULL THEN 0 ELSE EXISTS(SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = ? AND ur.scope_type = 'project' AND ur.scope_id = ? AND ur.revoked_at IS NULL AND p.permission_key = 'task:create:project') END AS can_create_project,                     CASE WHEN ? IS NULL THEN 0 ELSE EXISTS(SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id JOIN role_permissions rp ON rp.role_id = r.id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = ? AND ur.scope_type = 'project' AND ur.scope_id = ? AND ur.revoked_at IS NULL AND p.permission_key = 'task:assign:project') END AS can_assign_project                  FROM users u WHERE u.id = ? AND u.status = 'active' LIMIT 1",
            )
            .bind_refs([
                &team, &actor,
                &team, &assignee,
                &project, &project, &team,
                &project, &project, &actor,
                &project, &project, &assignee,
                &actor,
                &actor, &team,
                &actor, &team,
                &project, &actor, &project,
                &project, &actor, &project,
                &actor,
            ])
            .map_err(|_| TaskCreationPolicyError::Unavailable)?
            .first::<TaskCreationAuthorizationRow>(None)
            .into_send()
            .await
            .map_err(|_| TaskCreationPolicyError::Unavailable)?
            .ok_or(TaskCreationPolicyError::Denied)?;

        let authorization = D1AuthorizationRepository::new(self.cx)
            .load_effective_authorization(actor_id)
            .await
            .map_err(|_| TaskCreationPolicyError::Unavailable)?;
        let mut row = row;
        row.can_assign_team =
            i64::from(authorization.has_permission("task:assign", ResourceScope::Team(team_id)));
        row.can_assign_project = i64::from(project_id.is_some_and(|id| {
            authorization.has_permission("task:assign:project", ResourceScope::Project(id))
        }));

        let is_admin = row.is_system_admin != 0;
        if (!is_admin && row.actor_is_active_member == 0)
            || row.assignee_is_active_member == 0
            || row.project_is_valid == 0
            || (!is_admin && row.actor_is_project_member == 0)
            || row.assignee_is_project_member == 0
        {
            return Err(TaskCreationPolicyError::Denied);
        }

        let mode = if requested_assignee_id.is_some() {
            if !is_admin && row.can_assign_team == 0 && row.can_assign_project == 0 {
                return Err(TaskCreationPolicyError::Denied);
            }
            TaskCreationMode::ManagerAssigned
        } else {
            if !is_admin && row.can_create_team == 0 && row.can_create_project == 0 {
                return Err(TaskCreationPolicyError::Denied);
            }
            TaskCreationMode::SelfCreated
        };

        let delegator_id = if requested_assignee_id.is_some() && !is_admin {
            let has_direct_assignment = authorization
                .has_direct_permission("task:assign", ResourceScope::Team(team_id))
                || project_id.is_some_and(|id| {
                    authorization
                        .has_direct_permission("task:assign:project", ResourceScope::Project(id))
                });
            if has_direct_assignment {
                None
            } else {
                project_id
                    .and_then(|id| {
                        authorization
                            .delegated_by("task:assign:project", ResourceScope::Project(id))
                    })
                    .or_else(|| {
                        authorization.delegated_by("task:assign", ResourceScope::Team(team_id))
                    })
            }
        } else {
            None
        };

        Ok(TaskCreationGrant { mode, delegator_id })
    }
}

/// 基于任务归属和统一 RBAC scope 执行任务更新授权。
pub struct D1TaskPolicy<'a> {
    cx: &'a Cx,
}

impl<'a> D1TaskPolicy<'a> {
    /// 使用当前 Worker 请求上下文创建任务更新授权策略。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }

    async fn load_grants(
        &self,
        actor_id: i64,
        task: &Task,
    ) -> Result<
        (
            TaskAuthorizationRow,
            teamwork_identity_domain::delegation::EffectiveAuthorizationSnapshot,
        ),
        TaskPolicyError,
    > {
        if actor_id <= 0 || task.id <= 0 || task.team_id <= 0 {
            return Err(TaskPolicyError::Denied);
        }
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| TaskPolicyError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let team_value = task.team_id.to_string();
        let team = D1Type::Text(team_value.as_str());
        let project_value = task.project_id.map(|id| id.to_string());
        let project = optional_text(project_value.as_deref());
        let assignee_value = task.assignee_id.to_string();
        let assignee = D1Type::Text(assignee_value.as_str());
        let task_value = task.id.to_string();
        let task_id = D1Type::Text(task_value.as_str());
        let row = db.prepare(
            "SELECT                 EXISTS(SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id=ur.role_id JOIN permissions p ON p.id=rp.permission_id WHERE ur.user_id=? AND ur.scope_type='global' AND ur.scope_id IS NULL AND ur.revoked_at IS NULL AND p.permission_key='system:admin') AS is_admin,                 CASE WHEN ? = ? THEN 1 ELSE 0 END AS is_assignee,                 EXISTS(SELECT 1 FROM task_collaborators tc WHERE tc.task_id=? AND tc.user_id=? AND tc.role='collaborator') AS is_collaborator,                 EXISTS(SELECT 1 FROM team_members tm JOIN teams t ON t.id=tm.team_id AND t.status='active' WHERE tm.team_id=? AND tm.user_id=? AND tm.status='active') AS is_team_member,                 CASE WHEN ? IS NULL THEN 1 ELSE EXISTS(SELECT 1 FROM project_members pm JOIN projects pr ON pr.id=pm.project_id AND pr.status='active' WHERE pm.project_id=? AND pm.user_id=? AND pm.status='active') END AS is_project_member,                 EXISTS(SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id=ur.role_id JOIN permissions p ON p.id=rp.permission_id WHERE ur.user_id=? AND ur.scope_type='team' AND ur.scope_id=? AND ur.revoked_at IS NULL AND p.permission_key='task:update:own') AS can_update_own,                 EXISTS(SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id=ur.role_id JOIN permissions p ON p.id=rp.permission_id WHERE ur.user_id=? AND ur.scope_type='team' AND ur.scope_id=? AND ur.revoked_at IS NULL AND p.permission_key='task:manage') AS can_manage_team,                 CASE WHEN ? IS NULL THEN 0 ELSE EXISTS(SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id=ur.role_id JOIN permissions p ON p.id=rp.permission_id JOIN project_members pm ON pm.project_id=ur.scope_id AND pm.user_id=ur.user_id AND pm.status='active' JOIN projects pr ON pr.id=pm.project_id AND pr.status='active' WHERE ur.user_id=? AND ur.scope_type='project' AND ur.scope_id=? AND ur.revoked_at IS NULL AND p.permission_key='task:review') END AS can_review_project,                 EXISTS(SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id=ur.role_id JOIN permissions p ON p.id=rp.permission_id WHERE ur.user_id=? AND ur.scope_type='team' AND ur.scope_id=? AND ur.revoked_at IS NULL AND p.permission_key='task:reopen') AS can_reopen_team,                 CASE WHEN ? IS NULL THEN 0 ELSE EXISTS(SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id=ur.role_id JOIN permissions p ON p.id=rp.permission_id JOIN project_members pm ON pm.project_id=ur.scope_id AND pm.user_id=ur.user_id AND pm.status='active' JOIN projects pr ON pr.id=pm.project_id AND pr.status='active' WHERE ur.user_id=? AND ur.scope_type='project' AND ur.scope_id=? AND ur.revoked_at IS NULL AND p.permission_key='task:reopen:project') END AS can_reopen_project              FROM users u WHERE u.id=? AND u.status='active' LIMIT 1"
        )
        .bind_refs([
            &actor, &actor, &assignee, &task_id, &actor, &team, &actor,
            &project, &project, &actor,
            &actor, &team, &actor, &team,
            &project, &actor, &project,
            &actor, &team, &project, &actor, &project,
            &actor,
        ])
        .map_err(|_| TaskPolicyError::Unavailable)?
        .first::<TaskAuthorizationRow>(None)
        .into_send()
        .await
        .map_err(|_| TaskPolicyError::Unavailable)?
        .ok_or(TaskPolicyError::Denied)?;
        let authorization = D1AuthorizationRepository::new(self.cx)
            .load_effective_authorization(actor_id)
            .await
            .map_err(|_| TaskPolicyError::Unavailable)?;
        let mut row = row;
        row.can_manage_team = i64::from(
            authorization.has_permission("task:manage", ResourceScope::Team(task.team_id)),
        );
        row.can_reopen_team = i64::from(
            authorization.has_permission("task:reopen", ResourceScope::Team(task.team_id)),
        );
        if let Some(project_id) = task.project_id {
            row.can_review_project = i64::from(
                authorization.has_permission("task:review", ResourceScope::Project(project_id)),
            );
            row.can_reopen_project = i64::from(
                authorization
                    .has_permission("task:reopen:project", ResourceScope::Project(project_id)),
            );
        }
        Ok((row, authorization))
    }
}

#[derive(Deserialize)]
struct TaskAuthorizationRow {
    is_admin: i64,
    is_assignee: i64,
    is_collaborator: i64,
    is_team_member: i64,
    is_project_member: i64,
    can_update_own: i64,
    can_manage_team: i64,
    can_review_project: i64,
    can_reopen_team: i64,
    can_reopen_project: i64,
}

impl TaskPolicy for D1TaskPolicy<'_> {
    async fn authorize_progress_update(
        &self,
        actor_id: i64,
        task: &Task,
    ) -> Result<Option<i64>, TaskPolicyError> {
        let (grants, authorization) = self.load_grants(actor_id, task).await?;
        let is_admin = grants.is_admin != 0;
        let team_scope = ResourceScope::Team(task.team_id);
        let has_direct_manager_permission =
            authorization.has_direct_permission("task:manage", team_scope);
        let manager_delegator = if has_direct_manager_permission {
            None
        } else {
            authorization.delegated_by("task:manage", team_scope)
        };
        let is_manager = grants.is_team_member != 0 && grants.can_manage_team != 0;
        let is_assignee = can_assignee_update_task(
            task.status,
            grants.is_assignee,
            grants.is_team_member,
            grants.is_project_member,
            grants.can_update_own,
            task.project_id.is_some(),
        );
        let is_collaborator = can_collaborator_update_task(
            task.status,
            None,
            grants.is_collaborator,
            grants.is_team_member,
            grants.is_project_member,
            task.project_id.is_some(),
        );
        if is_admin || is_assignee || is_collaborator {
            Ok(None)
        } else if is_manager {
            Ok(manager_delegator)
        } else {
            Err(TaskPolicyError::Denied)
        }
    }

    async fn authorize_status_change(
        &self,
        actor_id: i64,
        task: &Task,
        target_status: TaskStatus,
    ) -> Result<teamwork_task_application::StatusChangeGrant, TaskPolicyError> {
        let (grants, authorization) = self.load_grants(actor_id, task).await?;
        let is_admin = grants.is_admin != 0;
        let team_scope = ResourceScope::Team(task.team_id);
        let has_direct_manager_permission =
            authorization.has_direct_permission("task:manage", team_scope);
        let manager_delegator = if has_direct_manager_permission {
            None
        } else {
            authorization.delegated_by("task:manage", team_scope)
        };
        let is_manager = grants.is_team_member != 0 && grants.can_manage_team != 0;
        let is_assignee = can_assignee_update_task(
            task.status,
            grants.is_assignee,
            grants.is_team_member,
            grants.is_project_member,
            grants.can_update_own,
            task.project_id.is_some(),
        );
        let is_collaborator = can_collaborator_update_task(
            task.status,
            Some(target_status),
            grants.is_collaborator,
            grants.is_team_member,
            grants.is_project_member,
            task.project_id.is_some(),
        );
        let project_scope = task.project_id.map(ResourceScope::Project);
        let reviewer_delegator = project_scope.and_then(|scope| {
            if authorization.has_direct_permission("task:review", scope) {
                None
            } else {
                authorization.delegated_by("task:review", scope)
            }
        });
        let is_project_reviewer = grants.can_review_project != 0
            && has_task_scope_membership(grants.is_team_member, grants.is_project_member, true)
            && task.status == TaskStatus::Review
            && matches!(target_status, TaskStatus::Done | TaskStatus::InProgress);
        let has_team_reopen = grants.is_team_member != 0 && grants.can_reopen_team != 0;
        let has_project_reopen = task.project_id.is_some()
            && grants.can_reopen_project != 0
            && has_task_scope_membership(grants.is_team_member, grants.is_project_member, true);
        let team_reopen_direct = authorization.has_direct_permission("task:reopen", team_scope);
        let team_reopen_delegator = if team_reopen_direct {
            None
        } else {
            authorization.delegated_by("task:reopen", team_scope)
        };
        let project_reopen_delegator = project_scope.and_then(|scope| {
            if authorization.has_direct_permission("task:reopen:project", scope) {
                None
            } else {
                authorization.delegated_by("task:reopen:project", scope)
            }
        });
        let can_reopen = can_reopen_task_with_scoped_permissions(
            is_admin,
            grants.is_team_member != 0,
            grants.is_project_member != 0,
            task.project_id.is_some(),
            has_team_reopen,
            has_project_reopen,
        );
        let reopen_delegator = if has_project_reopen {
            project_reopen_delegator
        } else if has_team_reopen {
            team_reopen_delegator
        } else {
            None
        };
        let is_reopen = matches!(task.status, TaskStatus::Done | TaskStatus::Cancelled)
            && matches!(target_status, TaskStatus::Todo | TaskStatus::InProgress)
            && can_reopen;
        if !(is_admin
            || is_manager
            || is_assignee
            || is_collaborator
            || is_project_reviewer
            || is_reopen)
        {
            return Err(TaskPolicyError::Denied);
        }
        let delegator_id = if is_admin || is_assignee || is_collaborator {
            None
        } else if is_reopen {
            reopen_delegator
        } else if is_project_reviewer {
            reviewer_delegator
        } else if is_manager {
            manager_delegator
        } else {
            None
        };
        Ok(teamwork_task_application::StatusChangeGrant {
            can_reopen,
            delegator_id,
        })
    }
}

/// 判断负责人能否更新任务，统一校验团队/项目成员资格与自身更新权限。
fn can_assignee_update_task(
    status: TaskStatus,
    is_assignee: i64,
    is_team_member: i64,
    is_project_member: i64,
    can_update_own: i64,
    is_project_task: bool,
) -> bool {
    status != TaskStatus::Review
        && is_assignee != 0
        && has_task_scope_membership(is_team_member, is_project_member, is_project_task)
        && can_update_own != 0
}

/// 判断显式任务协作者能否提交进展或执行普通状态流转；观察者和待验收任务保持只读。
fn can_collaborator_update_task(
    status: TaskStatus,
    target_status: Option<TaskStatus>,
    is_collaborator: i64,
    is_team_member: i64,
    is_project_member: i64,
    is_project_task: bool,
) -> bool {
    !matches!(
        status,
        TaskStatus::Review | TaskStatus::Done | TaskStatus::Cancelled
    ) && !matches!(
        target_status,
        Some(TaskStatus::Review | TaskStatus::Cancelled)
    ) && is_collaborator != 0
        && has_task_scope_membership(is_team_member, is_project_member, is_project_task)
}

fn has_task_scope_membership(
    is_team_member: i64,
    is_project_member: i64,
    is_project_task: bool,
) -> bool {
    is_team_member != 0 && (!is_project_task || is_project_member != 0)
}

#[derive(Deserialize)]
struct AssigneeMembershipRow {
    team_member: i64,
    project_member: i64,
}

impl TaskDetailsEditPolicy for D1TaskPolicy<'_> {
    async fn authorize_edit(
        &self,
        actor_id: i64,
        task: &Task,
        target_assignee_id: i64,
    ) -> Result<TaskDetailsEditGrant, TaskDetailsEditPolicyError> {
        if actor_id <= 0 || target_assignee_id <= 0 || task.id <= 0 || task.team_id <= 0 {
            return Err(TaskDetailsEditPolicyError::Denied);
        }

        let (grants, authorization) =
            self.load_grants(actor_id, task)
                .await
                .map_err(|error| match error {
                    TaskPolicyError::Denied => TaskDetailsEditPolicyError::Denied,
                    TaskPolicyError::Unavailable => TaskDetailsEditPolicyError::Unavailable,
                })?;
        let is_admin = grants.is_admin != 0;
        let is_manager = grants.is_team_member != 0
            && grants.can_manage_team != 0
            && has_task_scope_membership(
                grants.is_team_member,
                grants.is_project_member,
                task.project_id.is_some(),
            );
        if !is_admin && !is_manager {
            return Err(TaskDetailsEditPolicyError::Denied);
        }

        let assignment_changed = target_assignee_id != task.assignee_id;
        let team_scope = ResourceScope::Team(task.team_id);
        let project_scope = task.project_id.map(ResourceScope::Project);
        if assignment_changed {
            if task.source == TaskSource::SelfCreated {
                return Err(TaskDetailsEditPolicyError::Denied);
            }
            let can_assign = authorization.has_permission("task:assign", team_scope)
                || project_scope.is_some_and(|scope| {
                    authorization.has_permission("task:assign:project", scope)
                });
            if !is_admin && !can_assign {
                return Err(TaskDetailsEditPolicyError::Denied);
            }

            let db = SendWrapper::new(
                topcoat_cloudflare::env(self.cx)
                    .d1("DB")
                    .map_err(|_| TaskDetailsEditPolicyError::Unavailable)?,
            );
            let target_value = target_assignee_id.to_string();
            let target = D1Type::Text(target_value.as_str());
            let team_value = task.team_id.to_string();
            let team = D1Type::Text(team_value.as_str());
            let project_value = task.project_id.map(|value| value.to_string());
            let project = optional_text(project_value.as_deref());
            let row = db
                .prepare(
                    "SELECT EXISTS(SELECT 1 FROM users u JOIN team_members tm ON tm.user_id = u.id AND tm.team_id = ? AND tm.status = 'active' JOIN teams t ON t.id = tm.team_id AND t.status = 'active' WHERE u.id = ? AND u.status = 'active') AS team_member, CASE WHEN ? IS NULL THEN 1 ELSE EXISTS(SELECT 1 FROM users u JOIN project_members pm ON pm.user_id = u.id AND pm.project_id = ? AND pm.status = 'active' JOIN projects p ON p.id = pm.project_id AND p.team_id = ? AND p.status = 'active' WHERE u.id = ? AND u.status = 'active') END AS project_member",
                )
                .bind_refs([&team, &target, &project, &project, &team, &target])
                .map_err(|_| TaskDetailsEditPolicyError::Unavailable)?
                .first::<AssigneeMembershipRow>(None)
                .into_send()
                .await
                .map_err(|_| TaskDetailsEditPolicyError::Unavailable)?
                .ok_or(TaskDetailsEditPolicyError::Denied)?;
            if row.team_member == 0 || row.project_member == 0 {
                return Err(TaskDetailsEditPolicyError::Denied);
            }

            let has_direct_assignment = authorization
                .has_direct_permission("task:assign", team_scope)
                || project_scope.is_some_and(|scope| {
                    authorization.has_direct_permission("task:assign:project", scope)
                });
            let delegator_id = if is_admin || has_direct_assignment {
                None
            } else {
                project_scope
                    .and_then(|scope| authorization.delegated_by("task:assign:project", scope))
                    .or_else(|| authorization.delegated_by("task:assign", team_scope))
            };
            return Ok(TaskDetailsEditGrant { delegator_id });
        }

        let delegator_id =
            if is_admin || authorization.has_direct_permission("task:manage", team_scope) {
                None
            } else {
                authorization.delegated_by("task:manage", team_scope)
            };
        Ok(TaskDetailsEditGrant { delegator_id })
    }
}

fn optional_text(value: Option<&str>) -> D1Type<'_> {
    match value {
        Some(value) => D1Type::Text(value),
        None => D1Type::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        can_assignee_update_task, can_collaborator_update_task, has_task_scope_membership,
    };
    use teamwork_task_domain::TaskStatus;

    #[test]
    fn assignee_mutations_require_active_team_and_project_membership() {
        assert!(can_assignee_update_task(
            TaskStatus::InProgress,
            1,
            1,
            1,
            1,
            true,
        ));
        assert!(!can_assignee_update_task(
            TaskStatus::InProgress,
            1,
            1,
            0,
            1,
            true,
        ));
        assert!(!can_assignee_update_task(
            TaskStatus::InProgress,
            1,
            0,
            1,
            1,
            true,
        ));
        assert!(can_assignee_update_task(
            TaskStatus::InProgress,
            1,
            1,
            0,
            1,
            false,
        ));
        assert!(!can_assignee_update_task(
            TaskStatus::Review,
            1,
            1,
            1,
            1,
            true,
        ));
        assert!(!can_assignee_update_task(
            TaskStatus::InProgress,
            1,
            1,
            1,
            0,
            true,
        ));
    }

    #[test]
    fn collaborator_mutations_require_the_explicit_role_and_active_scope() {
        assert!(can_collaborator_update_task(
            TaskStatus::InProgress,
            None,
            1,
            1,
            1,
            true,
        ));
        assert!(!can_collaborator_update_task(
            TaskStatus::InProgress,
            None,
            0,
            1,
            1,
            true,
        ));
        assert!(!can_collaborator_update_task(
            TaskStatus::InProgress,
            None,
            1,
            0,
            1,
            true,
        ));
        assert!(!can_collaborator_update_task(
            TaskStatus::InProgress,
            None,
            1,
            1,
            0,
            true,
        ));
        assert!(can_collaborator_update_task(
            TaskStatus::InProgress,
            None,
            1,
            1,
            0,
            false,
        ));
        assert!(!can_collaborator_update_task(
            TaskStatus::Review,
            None,
            1,
            1,
            1,
            true,
        ));
    }

    #[test]
    fn collaborators_cannot_submit_for_review_or_reopen_terminal_tasks() {
        for terminal in [TaskStatus::Done, TaskStatus::Cancelled] {
            assert!(!can_collaborator_update_task(terminal, None, 1, 1, 1, true,));
            assert!(!can_collaborator_update_task(
                terminal,
                Some(TaskStatus::InProgress),
                1,
                1,
                1,
                true,
            ));
        }
        assert!(!can_collaborator_update_task(
            TaskStatus::InProgress,
            Some(TaskStatus::Review),
            1,
            1,
            1,
            true,
        ));
        assert!(!can_collaborator_update_task(
            TaskStatus::InProgress,
            Some(TaskStatus::Cancelled),
            1,
            1,
            1,
            true,
        ));
        assert!(can_collaborator_update_task(
            TaskStatus::InProgress,
            Some(TaskStatus::Blocked),
            1,
            1,
            1,
            true,
        ));
    }

    #[test]
    fn project_task_access_requires_both_active_team_and_project_membership() {
        assert!(has_task_scope_membership(1, 1, true));
        assert!(!has_task_scope_membership(0, 1, true));
        assert!(!has_task_scope_membership(1, 0, true));
    }

    #[test]
    fn team_task_access_requires_team_membership_only() {
        assert!(has_task_scope_membership(1, 0, false));
        assert!(!has_task_scope_membership(0, 1, false));
    }
}
