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
    use teamwork_task_domain::{
        TaskSchedule, TaskScheduleError, validate_task_schedule,
    };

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
