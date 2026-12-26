use serde::Deserialize;
use topcoat::context::Cx;
use worker::{
    d1::{D1Result, D1Type},
    send::{IntoSendFuture, SendWrapper},
};

use teamwork_task_application::creation::{NewTask, TaskCreationRepository};
use teamwork_task_application::{
    TaskProgressRepository, TaskRepository, TaskRepositoryError, edit::TaskDetailsEditRepository,
};
use teamwork_task_domain::{
    Task, TaskEventDraft, TaskPriority, TaskSchedule, TaskSource, TaskStatus, TaskUpdateDraft,
    validate_iso_date, validate_progress, validate_task_schedule,
};

/// 记录任务写事务的 D1 执行元数据；只输出固定步骤名称，不输出业务标识。
fn log_task_write_meta(step: &'static str, result: &D1Result) {
    match result.meta() {
        Ok(Some(meta)) => worker::console_log!(
            "d1_task_write step={} duration_ms={} rows_read={} rows_written={}",
            step,
            meta.duration.unwrap_or_default(),
            meta.rows_read.unwrap_or_default(),
            meta.rows_written.unwrap_or_default()
        ),
        Ok(None) => worker::console_warn!("d1_task_write step={} meta_missing=true", step),
        Err(_) => worker::console_warn!("d1_task_write step={} meta_error=true", step),
    }
}

/// Cloudflare D1 任务仓储。
///
/// 所有数据库 I/O 均为异步操作；状态与事件通过单个 D1 Batch 原子提交。
pub struct D1TaskRepository<'a> {
    cx: &'a Cx,
}

impl<'a> D1TaskRepository<'a> {
    /// 使用当前 Worker 请求上下文创建 D1 任务仓储。
    pub fn new(cx: &'a Cx) -> Self {
        Self { cx }
    }
}

#[derive(Deserialize)]
struct TaskRow {
    id: i64,
    task_no: String,
    title: String,
    description: Option<String>,
    team_id: i64,
    project_id: Option<i64>,
    creator_id: i64,
    assignee_id: i64,
    source: String,
    status: String,
    priority: String,
    progress: i64,
    start_date: Option<String>,
    due_date: Option<String>,
    original_due_date: Option<String>,
    estimate_minutes: Option<i64>,
    requires_review: i64,
    started_at: Option<i64>,
    completed_at: Option<i64>,
    version: i64,
    created_at: i64,
    updated_at: i64,
    archived_at: Option<i64>,
}

#[derive(Deserialize)]
struct CompletionCount {
    count: i64,
}

impl TaskRepository for D1TaskRepository<'_> {
    async fn find_task(&self, task_id: i64) -> Result<Option<Task>, TaskRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| TaskRepositoryError::Unavailable)?,
        );
        let task_id = task_id.to_string();
        let task_id = D1Type::Text(task_id.as_str());
        let result = db
            .prepare(
                "SELECT id, task_no, title, description, team_id, project_id, creator_id, assignee_id, source, status, priority, progress, start_date, due_date, original_due_date, estimate_minutes, requires_review, started_at, completed_at, version, created_at, updated_at, archived_at FROM tasks WHERE id = ? LIMIT 1",
            )
            .bind_refs([&task_id])
            .map_err(|_| TaskRepositoryError::Unavailable)?
            .first::<TaskRow>(None)
            .into_send()
            .await
            .map_err(|_| TaskRepositoryError::Unavailable)?;

        result.map(Task::try_from).transpose()
    }

    async fn has_previous_completion(&self, task_id: i64) -> Result<bool, TaskRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| TaskRepositoryError::Unavailable)?,
        );
        let task_id = task_id.to_string();
        let task_id = D1Type::Text(task_id.as_str());
        let result = db
            .prepare(
                "SELECT COUNT(*) AS count FROM task_events WHERE task_id = ? AND event_type = 'task.completed_first'",
            )
            .bind_refs([&task_id])
            .map_err(|_| TaskRepositoryError::Unavailable)?
            .first::<CompletionCount>(None)
            .into_send()
            .await
            .map_err(|_| TaskRepositoryError::Unavailable)?;

        Ok(result.is_some_and(|row| row.count > 0))
    }

    async fn commit_status_change(
        &mut self,
        expected_version: i64,
        updated_task: Task,
        events: Vec<TaskEventDraft>,
    ) -> Result<Task, TaskRepositoryError> {
        if events.is_empty() {
            return Err(TaskRepositoryError::Unavailable);
        }

        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| TaskRepositoryError::Unavailable)?,
        );

        let status = D1Type::Text(updated_task.status.as_str());
        let progress = D1Type::Integer(i32::from(updated_task.progress));
        let started_at_value = updated_task.started_at.map(|value| value.to_string());
        let started_at = optional_text(started_at_value.as_deref());
        let completed_at_value = updated_task.completed_at.map(|value| value.to_string());
        let completed_at = optional_text(completed_at_value.as_deref());
        let updated_at_value = updated_task.updated_at.to_string();
        let updated_at = D1Type::Text(updated_at_value.as_str());
        let task_id_value = updated_task.id.to_string();
        let task_id = D1Type::Text(task_id_value.as_str());
        let expected_version_value = expected_version.to_string();
        let expected_version = D1Type::Text(expected_version_value.as_str());

        let update = db
            .prepare(
                "UPDATE tasks SET status = ?, progress = ?, started_at = ?, completed_at = ?, updated_at = ?, version = version + 1 WHERE id = ? AND version = ? AND archived_at IS NULL",
            )
            .bind_refs([
                &status,
                &progress,
                &started_at,
                &completed_at,
                &updated_at,
                &task_id,
                &expected_version,
            ])
            .map_err(|_| TaskRepositoryError::Unavailable)?;

        let event_insert = db.prepare(
            "INSERT INTO task_events (task_id, actor_id, delegator_id, event_type, field_name, old_value, new_value, reason, created_at) SELECT ?, ?, ?, ?, ?, ?, ?, ?, ? WHERE changes() = 1",
        );

        let mut statements = Vec::with_capacity(events.len() + 1);
        statements.push(update);

        for event in &events {
            let task_id_value = event.task_id.to_string();
            let task_id = D1Type::Text(task_id_value.as_str());
            let actor_id_value = event.actor_id.to_string();
            let actor_id = D1Type::Text(actor_id_value.as_str());
            let delegator_id_value = event.delegator_id.map(|value| value.to_string());
            let delegator_id = optional_text(delegator_id_value.as_deref());
            let event_type = D1Type::Text(event.event_type.as_str());
            let field_name = optional_text(event.field_name.as_deref());
            let old_value = optional_text(event.old_value.as_deref());
            let new_value = optional_text(event.new_value.as_deref());
            let reason = optional_text(event.reason.as_deref());
            let created_at_value = event.created_at.to_string();
            let created_at = D1Type::Text(created_at_value.as_str());

            let statement = event_insert
                .bind_refs([
                    &task_id,
                    &actor_id,
                    &delegator_id,
                    &event_type,
                    &field_name,
                    &old_value,
                    &new_value,
                    &reason,
                    &created_at,
                ])
                .map_err(|_| TaskRepositoryError::Unavailable)?;
            statements.push(statement);
        }

        drop(event_insert);
        let results = db
            .batch(statements)
            .into_send()
            .await
            .map_err(|_| TaskRepositoryError::Unavailable)?;

        if results.len() != events.len() + 1 {
            return Err(TaskRepositoryError::Unavailable);
        }

        for result in &results {
            if !result.success() {
                return Err(TaskRepositoryError::Unavailable);
            }
        }

        let changed = results[0]
            .meta()
            .map_err(|_| TaskRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();

        if changed != 1 {
            return Err(TaskRepositoryError::Conflict);
        }

        Ok(updated_task)
    }
}

impl TaskProgressRepository for D1TaskRepository<'_> {
    async fn commit_progress_update(
        &mut self,
        expected_version: i64,
        updated_task: Task,
        update: TaskUpdateDraft,
        events: Vec<TaskEventDraft>,
    ) -> Result<Task, TaskRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| TaskRepositoryError::Unavailable)?,
        );

        let progress = D1Type::Integer(i32::from(updated_task.progress));
        let updated_at_value = updated_task.updated_at.to_string();
        let updated_at = D1Type::Text(updated_at_value.as_str());
        let task_id_value = updated_task.id.to_string();
        let task_id = D1Type::Text(task_id_value.as_str());
        let expected_version_value = expected_version.to_string();
        let expected_version = D1Type::Text(expected_version_value.as_str());

        let task_update = db.prepare(
            "UPDATE tasks SET progress = ?, updated_at = ?, version = version + 1 WHERE id = ? AND version = ? AND archived_at IS NULL",
        ).bind_refs([&progress, &updated_at, &task_id, &expected_version])
            .map_err(|_| TaskRepositoryError::Unavailable)?;

        let update_task_id_value = update.task_id.to_string();
        let update_task_id = D1Type::Text(update_task_id_value.as_str());
        let author_id_value = update.author_id.to_string();
        let author_id = D1Type::Text(author_id_value.as_str());
        let progress_before = D1Type::Integer(i32::from(update.progress_before));
        let progress_after = D1Type::Integer(i32::from(update.progress_after));
        let content = D1Type::Text(update.content.as_str());
        let blocker = optional_text(update.blocker.as_deref());
        let next_step = optional_text(update.next_step.as_deref());
        let created_at_value = update.created_at.to_string();
        let created_at = D1Type::Text(created_at_value.as_str());
        let update_insert = db.prepare(
            "INSERT INTO task_updates (task_id, author_id, progress_before, progress_after, content, blocker, next_step, created_at) SELECT ?, ?, ?, ?, ?, ?, ?, ? WHERE changes() = 1",
        ).bind_refs([
            &update_task_id, &author_id, &progress_before, &progress_after,
            &content, &blocker, &next_step, &created_at,
        ]).map_err(|_| TaskRepositoryError::Unavailable)?;

        let event_insert = db.prepare(
            "INSERT INTO task_events (task_id, actor_id, delegator_id, event_type, field_name, old_value, new_value, reason, created_at) SELECT ?, ?, ?, ?, ?, ?, ?, ?, ? WHERE changes() = 1",
        );
        let mut statements = Vec::with_capacity(events.len() + 2);
        statements.push(task_update);
        statements.push(update_insert);
        for event in &events {
            let task_id_value = event.task_id.to_string();
            let task_id = D1Type::Text(task_id_value.as_str());
            let actor_id_value = event.actor_id.to_string();
            let actor_id = D1Type::Text(actor_id_value.as_str());
            let delegator_id_value = event.delegator_id.map(|value| value.to_string());
            let delegator_id = optional_text(delegator_id_value.as_deref());
            let event_type = D1Type::Text(event.event_type.as_str());
            let field_name = optional_text(event.field_name.as_deref());
            let old_value = optional_text(event.old_value.as_deref());
            let new_value = optional_text(event.new_value.as_deref());
            let reason = optional_text(event.reason.as_deref());
            let created_at_value = event.created_at.to_string();
            let created_at = D1Type::Text(created_at_value.as_str());
            statements.push(
                event_insert
                    .bind_refs([
                        &task_id,
                        &actor_id,
                        &delegator_id,
                        &event_type,
                        &field_name,
                        &old_value,
                        &new_value,
                        &reason,
                        &created_at,
                    ])
                    .map_err(|_| TaskRepositoryError::Unavailable)?,
            );
        }
        drop(event_insert);

        let results = db
            .batch(statements)
            .into_send()
            .await
            .map_err(|_| TaskRepositoryError::Unavailable)?;
        if results.len() != events.len() + 2 || results.iter().any(|result| !result.success()) {
            return Err(TaskRepositoryError::Unavailable);
        }
        log_task_write_meta("progress_update_task", &results[0]);
        log_task_write_meta("progress_insert_update", &results[1]);
        for event_result in results.iter().skip(2) {
            log_task_write_meta("progress_insert_event", event_result);
        }
        let changed = results[0]
            .meta()
            .map_err(|_| TaskRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        if changed != 1 {
            return Err(TaskRepositoryError::Conflict);
        }
        Ok(updated_task)
    }
}

impl TaskCreationRepository for D1TaskRepository<'_> {
    async fn create_task(&mut self, task: NewTask) -> Result<Task, TaskRepositoryError> {
        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| TaskRepositoryError::Unavailable)?,
        );

        let title = D1Type::Text(task.title.as_str());
        let description = optional_text(task.description.as_deref());
        let team_id_value = task.team_id.to_string();
        let team_id = D1Type::Text(team_id_value.as_str());
        let project_id_value = task.project_id.map(|value| value.to_string());
        let project_id = optional_text(project_id_value.as_deref());
        let creator_id_value = task.creator_id.to_string();
        let creator_id = D1Type::Text(creator_id_value.as_str());
        let assignee_id_value = task.assignee_id.to_string();
        let assignee_id = D1Type::Text(assignee_id_value.as_str());
        let source = D1Type::Text(task.source.as_str());
        let priority = D1Type::Text(task.priority.as_str());
        let start_date = optional_text(task.start_date.as_deref());
        let due_date = optional_text(task.due_date.as_deref());
        let original_due_date = optional_text(task.original_due_date.as_deref());
        let estimate_value = task.estimate_minutes.map(|value| value.to_string());
        let estimate = optional_text(estimate_value.as_deref());
        let requires_review = D1Type::Integer(if task.requires_review { 1 } else { 0 });
        let created_at_value = task.created_at.to_string();
        let created_at = D1Type::Text(created_at_value.as_str());

        // 先用数据库随机值占位，再在同一 Batch 中改成由自增 ID 派生的稳定任务编号。
        let insert = db
            .prepare(
                "INSERT INTO tasks (task_no, title, description, team_id, project_id, creator_id, assignee_id, source, status, priority, progress, start_date, due_date, original_due_date, estimate_minutes, requires_review, version, created_at, updated_at) VALUES ('pending-' || lower(hex(randomblob(16))), ?, ?, ?, ?, ?, ?, ?, 'todo', ?, 0, ?, ?, ?, ?, ?, 1, ?, ?)",
            )
            .bind_refs([
                &title,
                &description,
                &team_id,
                &project_id,
                &creator_id,
                &assignee_id,
                &source,
                &priority,
                &start_date,
                &due_date,
                &original_due_date,
                &estimate,
                &requires_review,
                &created_at,
                &created_at,
            ])
            .map_err(|_| TaskRepositoryError::Unavailable)?;

        let finalize_number = db.prepare(
            "UPDATE tasks SET task_no = 'TW-' || id WHERE id = last_insert_rowid() AND task_no LIKE 'pending-%'",
        );
        let actor_id = D1Type::Text(creator_id_value.as_str());
        let delegator_id_value = task.delegator_id.map(|value| value.to_string());
        let delegator_id = optional_text(delegator_id_value.as_deref());
        let event_created_at = D1Type::Text(created_at_value.as_str());
        let created_event = db
            .prepare(
                "INSERT INTO task_events (task_id, actor_id, delegator_id, event_type, field_name, old_value, new_value, reason, created_at) SELECT last_insert_rowid(), ?, ?, 'task.created', NULL, NULL, NULL, NULL, ? WHERE changes() = 1",
            )
            .bind_refs([&actor_id, &delegator_id, &event_created_at])
            .map_err(|_| TaskRepositoryError::Unavailable)?;

        let needs_assignment_notification = task.source == TaskSource::ManagerAssigned;
        let mut statements = vec![insert, finalize_number, created_event];
        if needs_assignment_notification {
            let recipient_id = D1Type::Text(assignee_id_value.as_str());
            statements.push(
                db.prepare(
                    "INSERT INTO notifications (recipient_id, actor_id, task_id, event_id, notification_type, read_at, created_at) SELECT ?, ?, task_id, id, 'task_assigned', NULL, ? FROM task_events WHERE id = last_insert_rowid() AND changes() = 1",
                )
                .bind_refs([&recipient_id, &actor_id, &event_created_at])
                .map_err(|_| TaskRepositoryError::Unavailable)?,
            );
            statements.push(
                db.prepare(
                    "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'task.created', 'task', task_id, '创建任务', json_object('source', 'manager_assigned', 'task_no', (SELECT task_no FROM tasks WHERE id = task_id)), ? FROM notifications WHERE id = last_insert_rowid() AND changes() = 1",
                )
                .bind_refs([&actor_id, &event_created_at])
                .map_err(|_| TaskRepositoryError::Unavailable)?,
            );
        } else {
            statements.push(
                db.prepare(
                    "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'task.created', 'task', task_id, '创建任务', json_object('source', 'self_created', 'task_no', (SELECT task_no FROM tasks WHERE id = task_id)), ? FROM task_events WHERE id = last_insert_rowid() AND changes() = 1",
                )
                .bind_refs([&actor_id, &event_created_at])
                .map_err(|_| TaskRepositoryError::Unavailable)?,
            );
        }

        let results = db
            .batch(statements)
            .into_send()
            .await
            .map_err(|_| TaskRepositoryError::Unavailable)?;

        let expected_results = if needs_assignment_notification { 5 } else { 4 };
        if results.len() != expected_results || results.iter().any(|result| !result.success()) {
            return Err(TaskRepositoryError::Unavailable);
        }
        for result in &results {
            let changed = result
                .meta()
                .map_err(|_| TaskRepositoryError::Unavailable)?
                .and_then(|meta| meta.changes)
                .unwrap_or_default();
            if changed != 1 {
                return Err(TaskRepositoryError::Unavailable);
            }
        }

        let id = results[0]
            .meta()
            .map_err(|_| TaskRepositoryError::Unavailable)?
            .and_then(|meta| meta.last_row_id)
            .ok_or(TaskRepositoryError::Unavailable)?;

        Ok(Task {
            id,
            task_no: format!("TW-{id}"),
            title: task.title,
            description: task.description,
            team_id: task.team_id,
            project_id: task.project_id,
            creator_id: task.creator_id,
            assignee_id: task.assignee_id,
            source: task.source,
            status: TaskStatus::Todo,
            priority: task.priority,
            progress: 0,
            start_date: task.start_date,
            due_date: task.due_date.clone(),
            original_due_date: task.original_due_date,
            estimate_minutes: task.estimate_minutes,
            requires_review: task.requires_review,
            started_at: None,
            completed_at: None,
            version: 1,
            created_at: task.created_at,
            updated_at: task.created_at,
            archived_at: None,
        })
    }
}

impl TryFrom<TaskRow> for Task {
    type Error = TaskRepositoryError;

    fn try_from(row: TaskRow) -> Result<Self, Self::Error> {
        let status = match row.status.as_str() {
            "todo" => TaskStatus::Todo,
            "in_progress" => TaskStatus::InProgress,
            "blocked" => TaskStatus::Blocked,
            "review" => TaskStatus::Review,
            "done" => TaskStatus::Done,
            "cancelled" => TaskStatus::Cancelled,
            _ => return Err(TaskRepositoryError::Unavailable),
        };
        let priority = match row.priority.as_str() {
            "urgent" => TaskPriority::Urgent,
            "high" => TaskPriority::High,
            "normal" => TaskPriority::Normal,
            "low" => TaskPriority::Low,
            _ => return Err(TaskRepositoryError::Unavailable),
        };
        let source = match row.source.as_str() {
            "manager_assigned" => TaskSource::ManagerAssigned,
            "self_created" => TaskSource::SelfCreated,
            _ => return Err(TaskRepositoryError::Unavailable),
        };
        let progress = u8::try_from(row.progress).map_err(|_| TaskRepositoryError::Unavailable)?;

        let task = Self {
            id: row.id,
            task_no: row.task_no,
            title: row.title,
            description: row.description,
            team_id: row.team_id,
            project_id: row.project_id,
            creator_id: row.creator_id,
            assignee_id: row.assignee_id,
            source,
            status,
            priority,
            progress,
            start_date: row.start_date,
            due_date: row.due_date,
            original_due_date: row.original_due_date,
            estimate_minutes: row.estimate_minutes,
            requires_review: row.requires_review != 0,
            started_at: row.started_at,
            completed_at: row.completed_at,
            version: row.version,
            created_at: row.created_at,
            updated_at: row.updated_at,
            archived_at: row.archived_at,
        };

        validate_progress(task.status, i64::from(task.progress))
            .map_err(|_| TaskRepositoryError::Unavailable)?;
        validate_task_schedule(&TaskSchedule {
            start_date: task.start_date.as_deref(),
            due_date: task.due_date.as_deref(),
        })
        .map_err(|_| TaskRepositoryError::Unavailable)?;
        if let Some(original_due_date) = task.original_due_date.as_deref() {
            validate_iso_date(original_due_date).map_err(|_| TaskRepositoryError::Unavailable)?;
        }

        Ok(task)
    }
}

fn optional_text(value: Option<&str>) -> D1Type<'_> {
    match value {
        Some(value) => D1Type::Text(value),
        None => D1Type::Null,
    }
}

impl TaskDetailsEditRepository for D1TaskRepository<'_> {
    async fn commit_details_edit(
        &mut self,
        actor_id: i64,
        delegator_id: Option<i64>,
        expected_version: i64,
        updated_task: Task,
        events: Vec<TaskEventDraft>,
        changed_fields: Vec<String>,
    ) -> Result<Task, TaskRepositoryError> {
        if actor_id <= 0 || changed_fields.is_empty() {
            return Err(TaskRepositoryError::Unavailable);
        }

        let db = SendWrapper::new(
            topcoat_cloudflare::env(self.cx)
                .d1("DB")
                .map_err(|_| TaskRepositoryError::Unavailable)?,
        );

        let title = D1Type::Text(updated_task.title.as_str());
        let description = optional_text(updated_task.description.as_deref());
        let assignee_value = updated_task.assignee_id.to_string();
        let assignee = D1Type::Text(assignee_value.as_str());
        let priority = D1Type::Text(updated_task.priority.as_str());
        let start_date = optional_text(updated_task.start_date.as_deref());
        let due_date = optional_text(updated_task.due_date.as_deref());
        let estimate_value = updated_task.estimate_minutes.map(|value| value.to_string());
        let estimate = optional_text(estimate_value.as_deref());
        let updated_at_value = updated_task.updated_at.to_string();
        let updated_at = D1Type::Text(updated_at_value.as_str());
        let task_id_value = updated_task.id.to_string();
        let task_id = D1Type::Text(task_id_value.as_str());
        let expected_version_value = expected_version.to_string();
        let expected_version = D1Type::Text(expected_version_value.as_str());

        let update = db
            .prepare(
                "UPDATE tasks SET title = ?, description = ?, assignee_id = ?, priority = ?, start_date = ?, due_date = ?, estimate_minutes = ?, updated_at = ?, version = version + 1 WHERE id = ? AND version = ? AND archived_at IS NULL",
            )
            .bind_refs([
                &title,
                &description,
                &assignee,
                &priority,
                &start_date,
                &due_date,
                &estimate,
                &updated_at,
                &task_id,
                &expected_version,
            ])
            .map_err(|_| TaskRepositoryError::Unavailable)?;

        let event_insert = db.prepare(
            "INSERT INTO task_events (task_id, actor_id, delegator_id, event_type, field_name, old_value, new_value, reason, created_at) SELECT ?, ?, ?, ?, ?, ?, ?, ?, ? WHERE changes() = 1",
        );
        let mut statements = Vec::with_capacity(events.len() + 2);
        statements.push(update);

        for event in &events {
            let event_task_id_value = event.task_id.to_string();
            let event_task_id = D1Type::Text(event_task_id_value.as_str());
            let event_actor_id_value = event.actor_id.to_string();
            let event_actor_id = D1Type::Text(event_actor_id_value.as_str());
            let event_delegator_id_value = event.delegator_id.map(|value| value.to_string());
            let event_delegator_id = optional_text(event_delegator_id_value.as_deref());
            let event_type = D1Type::Text(event.event_type.as_str());
            let field_name = optional_text(event.field_name.as_deref());
            let old_value = optional_text(event.old_value.as_deref());
            let new_value = optional_text(event.new_value.as_deref());
            let reason = optional_text(event.reason.as_deref());
            let event_created_at_value = event.created_at.to_string();
            let event_created_at = D1Type::Text(event_created_at_value.as_str());

            statements.push(
                event_insert
                    .bind_refs([
                        &event_task_id,
                        &event_actor_id,
                        &event_delegator_id,
                        &event_type,
                        &field_name,
                        &old_value,
                        &new_value,
                        &reason,
                        &event_created_at,
                    ])
                    .map_err(|_| TaskRepositoryError::Unavailable)?,
            );
        }
        drop(event_insert);

        let metadata_value = serde_json::json!({
            "fields": changed_fields,
            "delegator_id": delegator_id,
        })
        .to_string();
        let metadata = D1Type::Text(metadata_value.as_str());
        let actor_value = actor_id.to_string();
        let actor = D1Type::Text(actor_value.as_str());
        let audit_task_id_value = updated_task.id.to_string();
        let audit_task_id = D1Type::Text(audit_task_id_value.as_str());
        let audit_created_at_value = updated_task.updated_at.to_string();
        let audit_created_at = D1Type::Text(audit_created_at_value.as_str());
        let audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'task.updated', 'task', ?, '更新任务字段', json(?), ? WHERE changes() = 1",
            )
            .bind_refs([&actor, &audit_task_id, &metadata, &audit_created_at])
            .map_err(|_| TaskRepositoryError::Unavailable)?;
        statements.push(audit);

        let results = db
            .batch(statements)
            .into_send()
            .await
            .map_err(|_| TaskRepositoryError::Unavailable)?;
        if results.len() != events.len() + 2 || results.iter().any(|result| !result.success()) {
            return Err(TaskRepositoryError::Unavailable);
        }

        let changed = results[0]
            .meta()
            .map_err(|_| TaskRepositoryError::Unavailable)?
            .and_then(|meta| meta.changes)
            .unwrap_or_default();
        if changed != 1 {
            return Err(TaskRepositoryError::Conflict);
        }
        for result in results.iter().skip(1) {
            let inserted = result
                .meta()
                .map_err(|_| TaskRepositoryError::Unavailable)?
                .and_then(|meta| meta.changes)
                .unwrap_or_default();
            if inserted != 1 {
                return Err(TaskRepositoryError::Unavailable);
            }
        }

        Ok(updated_task)
    }
}
