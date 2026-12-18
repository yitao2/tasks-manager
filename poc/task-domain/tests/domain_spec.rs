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
