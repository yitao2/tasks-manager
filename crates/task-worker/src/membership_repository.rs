use serde::Deserialize;
use topcoat::context::Cx;
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use teamwork_identity_application::membership_management::{
    MembershipRecord, MembershipRepository, MembershipRepositoryError, MembershipStatus,
};
use teamwork_identity_domain::authorization::ResourceScope;

/// 使用 D1 条件写入与数据库触发器原子管理团队/项目成员关系。
pub struct D1MembershipRepository<'a> {
    cx: &'a Cx,
}

/// D1 成员关系变更命令。
struct MembershipMutation<'a> {
    sql: &'a str,
    scope: ResourceScope,
    actor_id: i64,
    user_id: i64,
    now: i64,
    expected_status: MembershipStatus,
}

impl<'a> D1MembershipRepository<'a> {
    /// 使用当前 Worker 请求上下文构造成员关系仓储。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }

    async fn mutate(
        &self,
        mutation: MembershipMutation<'_>,
    ) -> Result<MembershipRecord, MembershipRepositoryError> {
        let MembershipMutation {
            sql,
            scope,
            actor_id,
            user_id,
            now,
            expected_status,
        } = mutation;
        let scope_id = scope_id_value(scope);
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| MembershipRepositoryError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let scope_value = scope_id.to_string();
        let user_value = user_id.to_string();
        let now_value = now.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let scope_parameter = D1Type::Text(scope_value.as_str());
        let user = D1Type::Text(user_value.as_str());
        let now = D1Type::Text(now_value.as_str());

        let statement = db
            .prepare(sql)
            .bind_refs([&actor, &scope_parameter, &user, &now])
            .map_err(|_| MembershipRepositoryError::Unavailable)?;
        let results = db
            .batch(vec![statement])
            .into_send()
            .await
            .map_err(|_| MembershipRepositoryError::Unavailable)?;
        if results.len() != 1 || results.iter().any(|result| !result.success()) {
            return Err(MembershipRepositoryError::Unavailable);
        }
        // D1 meta.changes 采用 SQLite sqlite3_total_changes()，会包含审计触发器等间接写入。
        // 不能把它当成当前表受影响行数；通过同一授权 Scope 的快照确认最终成员状态。
        let record = self.load_record(scope, actor_id, scope_id, user_id).await?;
        if record.status != expected_status {
            return Err(MembershipRepositoryError::NotFound);
        }
        Ok(record)
    }

    async fn load_record(
        &self,
        scope: ResourceScope,
        actor_id: i64,
        scope_id: i64,
        user_id: i64,
    ) -> Result<MembershipRecord, MembershipRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| MembershipRepositoryError::Unavailable)?,
        );
        let actor_value = actor_id.to_string();
        let scope_value = scope_id.to_string();
        let user_value = user_id.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let scope_id = D1Type::Text(scope_value.as_str());
        let user = D1Type::Text(user_value.as_str());

        let sql = match scope {
            ResourceScope::Team(_) => TEAM_MEMBERSHIP_SNAPSHOT_SQL,
            ResourceScope::Project(_) => PROJECT_MEMBERSHIP_SNAPSHOT_SQL,
            ResourceScope::Global => return Err(MembershipRepositoryError::Conflict),
        };
        let row = db
            .prepare(sql)
            .bind_refs([&actor, &scope_id, &user])
            .map_err(|_| MembershipRepositoryError::Unavailable)?
            .first::<MembershipRow>(None)
            .into_send()
            .await
            .map_err(|_| MembershipRepositoryError::Unavailable)?
            .ok_or(MembershipRepositoryError::NotFound)?;
        let status = match row.status.as_str() {
            "active" => MembershipStatus::Active,
            "inactive" => MembershipStatus::Inactive,
            _ => return Err(MembershipRepositoryError::Unavailable),
        };
        let scope = match row.scope_type.as_str() {
            "team" => ResourceScope::Team(row.scope_id),
            "project" => ResourceScope::Project(row.scope_id),
            _ => return Err(MembershipRepositoryError::Unavailable),
        };
        Ok(MembershipRecord {
            scope,
            user_id: row.user_id,
            status,
            joined_at: row.joined_at,
            left_at: row.left_at,
        })
    }
}

fn scope_id_value(scope: ResourceScope) -> i64 {
    match scope {
        ResourceScope::Team(id) | ResourceScope::Project(id) => id,
        ResourceScope::Global => 0,
    }
}

#[derive(Deserialize)]
struct MembershipRow {
    scope_type: String,
    scope_id: i64,
    user_id: i64,
    status: String,
    joined_at: i64,
    left_at: Option<i64>,
}

const TEAM_ADD_SQL: &str = include_str!("../../task-domain/queries/team_member_add.sql");

const TEAM_REMOVE_SQL: &str = include_str!("../../task-domain/queries/team_member_remove.sql");

const PROJECT_ADD_SQL: &str = include_str!("../../task-domain/queries/project_member_add.sql");

const PROJECT_REMOVE_SQL: &str =
    include_str!("../../task-domain/queries/project_member_remove.sql");

const TEAM_MEMBERSHIP_SNAPSHOT_SQL: &str =
    include_str!("../../task-domain/queries/team_membership_snapshot.sql");

const PROJECT_MEMBERSHIP_SNAPSHOT_SQL: &str =
    include_str!("../../task-domain/queries/project_membership_snapshot.sql");

impl MembershipRepository for D1MembershipRepository<'_> {
    async fn add_team_member_atomic(
        &mut self,
        actor_id: i64,
        team_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<MembershipRecord, MembershipRepositoryError> {
        self.mutate(MembershipMutation {
            sql: TEAM_ADD_SQL,
            scope: ResourceScope::Team(team_id),
            actor_id,
            user_id,
            now,
            expected_status: MembershipStatus::Active,
        })
        .await
    }

    async fn remove_team_member_atomic(
        &mut self,
        actor_id: i64,
        team_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<MembershipRecord, MembershipRepositoryError> {
        self.mutate(MembershipMutation {
            sql: TEAM_REMOVE_SQL,
            scope: ResourceScope::Team(team_id),
            actor_id,
            user_id,
            now,
            expected_status: MembershipStatus::Inactive,
        })
        .await
    }

    async fn add_project_member_atomic(
        &mut self,
        actor_id: i64,
        project_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<MembershipRecord, MembershipRepositoryError> {
        self.mutate(MembershipMutation {
            sql: PROJECT_ADD_SQL,
            scope: ResourceScope::Project(project_id),
            actor_id,
            user_id,
            now,
            expected_status: MembershipStatus::Active,
        })
        .await
    }

    async fn remove_project_member_atomic(
        &mut self,
        actor_id: i64,
        project_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<MembershipRecord, MembershipRepositoryError> {
        self.mutate(MembershipMutation {
            sql: PROJECT_REMOVE_SQL,
            scope: ResourceScope::Project(project_id),
            actor_id,
            user_id,
            now,
            expected_status: MembershipStatus::Inactive,
        })
        .await
    }
}
