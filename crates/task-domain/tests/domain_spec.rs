use teamwork_task_domain::{
    TaskStatus::{Blocked, Cancelled, Done, InProgress, Review, Todo},
    TransitionError, validate_transition,
};

#[test]
fn specification_allows_only_documented_transitions() {
    let cases = [
        (Todo, InProgress, false, false, None, true),
        (Todo, Cancelled, false, false, None, true),
        (InProgress, Blocked, false, false, None, true),
        (InProgress, Cancelled, false, false, None, true),
        (InProgress, Review, true, false, None, true),
        (InProgress, Done, false, false, None, true),
        (Blocked, InProgress, false, false, None, true),
        (Blocked, Cancelled, false, false, None, true),
        (Review, Done, true, false, None, true),
        (Review, InProgress, true, false, Some("验收退回"), true),
        (Done, InProgress, false, true, Some("重新打开"), true),
        (Cancelled, Todo, false, true, Some("重新启动"), true),
        (Todo, Done, false, false, None, false),
        (Blocked, Done, false, false, None, false),
        (Cancelled, InProgress, false, true, Some("重新启动"), false),
    ];

    for (current, target, requires_review, can_reopen, reason, allowed) in cases {
        let result = validate_transition(current, target, requires_review, can_reopen, reason);
        assert_eq!(
            result.is_ok(),
            allowed,
            "transition {current:?} -> {target:?} should be allowed={allowed}"
        );
    }
}

#[test]
fn specification_requires_review_before_completion_when_configured() {
    assert_eq!(
        validate_transition(InProgress, Done, true, false, None),
        Err(TransitionError::InvalidTransition)
    );
}

#[test]
fn specification_requires_reason_when_review_is_rejected() {
    assert_eq!(
        validate_transition(Review, InProgress, true, false, None),
        Err(TransitionError::ReasonRequired)
    );
}

#[test]
fn specification_enforces_progress_range_and_terminal_invariants() {
    use teamwork_task_domain::{ProgressError, validate_progress};

    assert_eq!(validate_progress(Todo, -1), Err(ProgressError::OutOfRange));
    assert_eq!(
        validate_progress(InProgress, 101),
        Err(ProgressError::OutOfRange)
    );
    assert_eq!(
        validate_progress(Done, 99),
        Err(ProgressError::DoneMustBeComplete)
    );
    assert_eq!(validate_progress(Done, 100), Ok(()));
    assert_eq!(
        validate_progress(Todo, 1),
        Err(ProgressError::TodoMustBeZero)
    );
}

#[test]
fn specification_accepts_only_real_iso_calendar_dates() {
    use teamwork_task_domain::{DateError, validate_iso_date};

    assert_eq!(validate_iso_date("2024-02-29"), Ok(()));
    assert_eq!(validate_iso_date("1900-02-29"), Err(DateError::OutOfRange));
    assert_eq!(validate_iso_date("2025-04-31"), Err(DateError::OutOfRange));
    assert_eq!(
        validate_iso_date("2025-4-30"),
        Err(DateError::InvalidFormat)
    );
}

#[test]
fn specification_rejects_invalid_task_drafts() {
    use teamwork_task_domain::{TaskDraft, TaskDraftError, validate_task_draft};

    assert_eq!(
        validate_task_draft(&TaskDraft {
            title: " ",
            estimate_minutes: None,
        }),
        Err(TaskDraftError::EmptyTitle)
    );
    assert_eq!(
        validate_task_draft(&TaskDraft {
            title: "任务",
            estimate_minutes: Some(0),
        }),
        Err(TaskDraftError::InvalidEstimate)
    );
    assert_eq!(
        validate_task_draft(&TaskDraft {
            title: "任务",
            estimate_minutes: Some(20),
        }),
        Ok(())
    );
}

#[test]
fn specification_validates_task_schedule_dates_and_order() {
    use teamwork_task_domain::{TaskSchedule, TaskScheduleError, validate_task_schedule};

    assert_eq!(
        validate_task_schedule(&TaskSchedule {
            start_date: Some("2026-12-18"),
            due_date: Some("2026-12-18"),
        }),
        Ok(())
    );
    assert_eq!(
        validate_task_schedule(&TaskSchedule {
            start_date: Some("2026-12-18"),
            due_date: Some("2026-12-19"),
        }),
        Ok(())
    );
    assert_eq!(
        validate_task_schedule(&TaskSchedule {
            start_date: Some("2026-12-20"),
            due_date: Some("2026-12-19"),
        }),
        Err(TaskScheduleError::StartAfterDueDate)
    );
    assert_eq!(
        validate_task_schedule(&TaskSchedule {
            start_date: Some("2026-02-30"),
            due_date: Some("2026-03-01"),
        }),
        Err(TaskScheduleError::InvalidStartDate(
            teamwork_task_domain::DateError::OutOfRange
        ))
    );
    assert_eq!(
        validate_task_schedule(&TaskSchedule {
            start_date: None,
            due_date: Some("2026-02-30"),
        }),
        Err(TaskScheduleError::InvalidDueDate(
            teamwork_task_domain::DateError::OutOfRange
        ))
    );
    assert_eq!(
        validate_task_schedule(&TaskSchedule {
            start_date: None,
            due_date: None,
        }),
        Ok(())
    );
}

fn task_event(
    task_id: i64,
    event_type: teamwork_task_domain::TaskEventType,
    created_at: i64,
) -> teamwork_task_domain::TaskEvent {
    teamwork_task_domain::TaskEvent {
        id: created_at,
        task_id,
        actor_id: 1,
        delegator_id: None,
        event_type,
        field_name: None,
        old_value: None,
        new_value: None,
        reason: None,
        created_at,
    }
}

#[test]
fn specification_calculates_multiple_and_open_blocked_intervals() {
    use teamwork_task_domain::{TaskEventType, calculate_blocked_duration_ms};

    let events = [
        task_event(10, TaskEventType::Created, 100),
        task_event(10, TaskEventType::Blocked, 200),
        task_event(10, TaskEventType::Unblocked, 500),
        task_event(10, TaskEventType::Blocked, 700),
    ];

    assert_eq!(calculate_blocked_duration_ms(&events, 1_000), Ok(600));
}

#[test]
fn specification_rejects_invalid_blocked_event_sequences() {
    use teamwork_task_domain::{
        BlockedDurationError, TaskEventType, calculate_blocked_duration_ms,
    };

    let unblocked_first = [task_event(10, TaskEventType::Unblocked, 100)];
    assert_eq!(
        calculate_blocked_duration_ms(&unblocked_first, 200),
        Err(BlockedDurationError::UnblockedWithoutBlocked)
    );

    let repeated_blocked = [
        task_event(10, TaskEventType::Blocked, 100),
        task_event(10, TaskEventType::Blocked, 200),
    ];
    assert_eq!(
        calculate_blocked_duration_ms(&repeated_blocked, 300),
        Err(BlockedDurationError::RepeatedBlocked)
    );

    let out_of_order = [
        task_event(10, TaskEventType::Blocked, 200),
        task_event(10, TaskEventType::Unblocked, 100),
    ];
    assert_eq!(
        calculate_blocked_duration_ms(&out_of_order, 300),
        Err(BlockedDurationError::EventsOutOfOrder)
    );

    let mixed_tasks = [
        task_event(10, TaskEventType::Blocked, 100),
        task_event(11, TaskEventType::Unblocked, 200),
    ];
    assert_eq!(
        calculate_blocked_duration_ms(&mixed_tasks, 300),
        Err(BlockedDurationError::MultipleTasks)
    );

    let cutoff_before_last = [task_event(10, TaskEventType::Created, 200)];
    assert_eq!(
        calculate_blocked_duration_ms(&cutoff_before_last, 100),
        Err(BlockedDurationError::CutoffBeforeLastEvent)
    );
}

#[test]
fn specification_rejects_blocked_duration_integer_overflow() {
    use teamwork_task_domain::{
        BlockedDurationError, TaskEventType, calculate_blocked_duration_ms,
    };

    let events = [
        task_event(10, TaskEventType::Blocked, i64::MIN),
        task_event(10, TaskEventType::Unblocked, i64::MAX),
    ];
    assert_eq!(
        calculate_blocked_duration_ms(&events, i64::MAX),
        Err(BlockedDurationError::DurationOverflow)
    );
}

#[test]
fn specification_returns_zero_when_no_blocked_events_exist() {
    use teamwork_task_domain::{TaskEventType, calculate_blocked_duration_ms};

    let events = [
        task_event(10, TaskEventType::Created, 100),
        task_event(10, TaskEventType::ProgressUpdated, 200),
    ];
    assert_eq!(calculate_blocked_duration_ms(&events, 300), Ok(0));
}

#[test]
fn specification_has_a_stable_notification_type_for_reopened_tasks() {
    use teamwork_task_domain::TaskNotificationType;

    assert_eq!(TaskNotificationType::TaskReopened.as_str(), "task_reopened");
}

fn sample_task() -> teamwork_task_domain::Task {
    use teamwork_task_domain::{TaskPriority, TaskSource, TaskStatus};

    teamwork_task_domain::Task {
        id: 1,
        task_no: "T-001".to_owned(),
        title: "示例任务".to_owned(),
        description: None,
        team_id: 10,
        project_id: Some(20),
        creator_id: 1,
        assignee_id: 2,
        source: TaskSource::ManagerAssigned,
        status: TaskStatus::InProgress,
        priority: TaskPriority::Normal,
        progress: 40,
        start_date: Some("2026-12-18".to_owned()),
        due_date: Some("2026-12-31".to_owned()),
        original_due_date: Some("2026-12-31".to_owned()),
        estimate_minutes: Some(120),
        requires_review: true,
        started_at: Some(1_000),
        completed_at: None,
        version: 1,
        created_at: 500,
        updated_at: 1_000,
        archived_at: None,
    }
}

#[test]
fn specification_derives_status_and_lifecycle_events() {
    use teamwork_task_domain::{TaskEventType, TaskStatus, derive_task_events};

    let before = sample_task();
    let mut blocked = before.clone();
    blocked.status = TaskStatus::Blocked;
    let events = derive_task_events(&before, &blocked, 2, 2_000, false, None)
        .expect("同一任务的状态更新应能生成事件");
    assert_eq!(
        events
            .iter()
            .map(|event| event.event_type)
            .collect::<Vec<_>>(),
        vec![TaskEventType::StatusChanged, TaskEventType::Blocked]
    );

    let mut cancelled_from_blocked = blocked.clone();
    cancelled_from_blocked.status = TaskStatus::Cancelled;
    let events = derive_task_events(&blocked, &cancelled_from_blocked, 2, 2_500, false, None)
        .expect("取消阻塞任务应同时记录解除阻塞");
    assert_eq!(
        events
            .iter()
            .map(|event| event.event_type)
            .collect::<Vec<_>>(),
        vec![
            TaskEventType::StatusChanged,
            TaskEventType::Unblocked,
            TaskEventType::Cancelled
        ]
    );

    let mut reopened = before.clone();
    reopened.status = TaskStatus::Done;
    reopened.progress = 100;
    let first_completion = derive_task_events(&before, &reopened, 2, 3_000, false, None)
        .expect("首次完成应能生成事件");
    assert_eq!(
        first_completion
            .iter()
            .map(|event| event.event_type)
            .collect::<Vec<_>>(),
        vec![
            TaskEventType::StatusChanged,
            TaskEventType::CompletedFirst,
            TaskEventType::ProgressUpdated
        ]
    );

    let repeated_completion =
        derive_task_events(&before, &reopened, 2, 4_000, true, None).expect("再次完成应能生成事件");
    assert_eq!(
        repeated_completion[1].event_type,
        TaskEventType::CompletedAgain
    );

    let mut reopened_task = reopened.clone();
    reopened_task.status = TaskStatus::InProgress;
    reopened_task.progress = 80;
    let events = derive_task_events(&reopened, &reopened_task, 2, 5_000, true, Some("  返工  "))
        .expect("重新打开应能生成事件");
    assert_eq!(events[1].event_type, TaskEventType::Reopened);
    assert_eq!(events[1].reason.as_deref(), Some("返工"));
}

#[test]
fn specification_derives_assignment_and_due_date_change_events() {
    use teamwork_task_domain::{TaskEventType, derive_task_events};

    let before = sample_task();
    let mut after = before.clone();
    after.assignee_id = 3;
    after.due_date = Some("2027-01-15".to_owned());

    let events = derive_task_events(&before, &after, 1, 2_000, false, None)
        .expect("负责人和截止日期变更应能生成事件");
    assert_eq!(
        events
            .iter()
            .map(|event| event.event_type)
            .collect::<Vec<_>>(),
        vec![TaskEventType::Assigned, TaskEventType::DueDateChanged]
    );
    assert_eq!(events[0].old_value.as_deref(), Some("2"));
    assert_eq!(events[0].new_value.as_deref(), Some("3"));
    assert_eq!(events[1].old_value.as_deref(), Some("2026-12-31"));
    assert_eq!(events[1].new_value.as_deref(), Some("2027-01-15"));
}

#[test]
fn specification_rejects_event_derivation_for_different_task_ids() {
    use teamwork_task_domain::{TaskEventDerivationError, derive_task_events};

    let before = sample_task();
    let mut after = before.clone();
    after.id = 2;
    assert_eq!(
        derive_task_events(&before, &after, 1, 2_000, false, None),
        Err(TaskEventDerivationError::TaskIdMismatch)
    );
}
