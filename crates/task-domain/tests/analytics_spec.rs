use teamwork_task_domain::{
    BlockedDurationError, ProjectProgressError, TaskEvent, TaskEventType, TaskProgressSample,
    TaskStatus, calculate_blocked_duration_ms, calculate_project_progress,
};

#[test]
fn project_progress_uses_active_tasks_and_estimate_weighting() {
    let samples = [
        TaskProgressSample {
            status: TaskStatus::Todo,
            progress: 0,
            estimate_minutes: Some(60),
            is_archived: false,
        },
        TaskProgressSample {
            status: TaskStatus::InProgress,
            progress: 50,
            estimate_minutes: Some(120),
            is_archived: false,
        },
        TaskProgressSample {
            status: TaskStatus::Done,
            progress: 100,
            estimate_minutes: Some(60),
            is_archived: false,
        },
        TaskProgressSample {
            status: TaskStatus::Cancelled,
            progress: 100,
            estimate_minutes: Some(20),
            is_archived: false,
        },
        TaskProgressSample {
            status: TaskStatus::Done,
            progress: 100,
            estimate_minutes: Some(100),
            is_archived: true,
        },
    ];

    let summary = calculate_project_progress(&samples).expect("有效项目任务应能计算项目进度");
    assert_eq!(summary.active_task_count, 3);
    assert_eq!(summary.completed_task_count, 1);
    assert_eq!(summary.cancelled_task_count, 1);
    assert_eq!(summary.estimated_task_count, 3);
    assert_eq!(summary.task_completion_percent, Some(100.0 / 3.0));
    assert_eq!(summary.estimate_coverage_percent, Some(100.0));
    assert_eq!(summary.weighted_progress_percent, Some(50.0));
    assert!(!summary.is_partial_estimate);
}

#[test]
fn project_progress_marks_partial_estimate_coverage() {
    let samples = [
        TaskProgressSample {
            status: TaskStatus::InProgress,
            progress: 50,
            estimate_minutes: Some(100),
            is_archived: false,
        },
        TaskProgressSample {
            status: TaskStatus::Done,
            progress: 100,
            estimate_minutes: None,
            is_archived: false,
        },
    ];

    let summary = calculate_project_progress(&samples).expect("部分工时估算应能返回估算值和覆盖率");
    assert_eq!(summary.active_task_count, 2);
    assert_eq!(summary.completed_task_count, 1);
    assert_eq!(summary.task_completion_percent, Some(50.0));
    assert_eq!(summary.estimate_coverage_percent, Some(50.0));
    assert_eq!(summary.weighted_progress_percent, Some(50.0));
    assert!(summary.is_partial_estimate);
}

#[test]
fn project_progress_without_estimates_returns_no_weighted_value() {
    let samples = [
        TaskProgressSample {
            status: TaskStatus::Todo,
            progress: 0,
            estimate_minutes: None,
            is_archived: false,
        },
        TaskProgressSample {
            status: TaskStatus::Blocked,
            progress: 30,
            estimate_minutes: None,
            is_archived: false,
        },
    ];

    let summary = calculate_project_progress(&samples).expect("没有工时估算时仍可计算任务数进度");
    assert_eq!(summary.task_completion_percent, Some(0.0));
    assert_eq!(summary.estimate_coverage_percent, Some(0.0));
    assert_eq!(summary.weighted_progress_percent, None);
    assert!(summary.is_partial_estimate);
}

#[test]
fn empty_or_only_cancelled_and_archived_projects_have_no_completion_ratio() {
    let samples = [
        TaskProgressSample {
            status: TaskStatus::Cancelled,
            progress: 0,
            estimate_minutes: Some(10),
            is_archived: false,
        },
        TaskProgressSample {
            status: TaskStatus::Done,
            progress: 100,
            estimate_minutes: Some(10),
            is_archived: true,
        },
    ];

    let summary = calculate_project_progress(&samples).expect("无有效任务的项目应返回空统计");
    assert_eq!(summary.active_task_count, 0);
    assert_eq!(summary.task_completion_percent, None);
    assert_eq!(summary.estimate_coverage_percent, None);
    assert_eq!(summary.weighted_progress_percent, None);
    assert!(!summary.is_partial_estimate);
    let empty_summary = calculate_project_progress(&[]).expect("空项目应返回空统计");
    assert_eq!(empty_summary.active_task_count, 0);
    assert_eq!(empty_summary.cancelled_task_count, 0);
    assert_eq!(empty_summary.task_completion_percent, None);
    assert_eq!(empty_summary.estimate_coverage_percent, None);
    assert_eq!(empty_summary.weighted_progress_percent, None);
    assert!(!empty_summary.is_partial_estimate);
}

#[test]
fn project_progress_rejects_invalid_progress_and_estimates() {
    let invalid_progress = [TaskProgressSample {
        status: TaskStatus::InProgress,
        progress: 101,
        estimate_minutes: None,
        is_archived: false,
    }];
    assert_eq!(
        calculate_project_progress(&invalid_progress),
        Err(ProjectProgressError::InvalidProgress(
            teamwork_task_domain::ProgressError::OutOfRange
        ))
    );

    let invalid_estimate = [TaskProgressSample {
        status: TaskStatus::InProgress,
        progress: 20,
        estimate_minutes: Some(0),
        is_archived: false,
    }];
    assert_eq!(
        calculate_project_progress(&invalid_estimate),
        Err(ProjectProgressError::InvalidEstimate)
    );
}

#[test]
fn on_time_completion_uses_inclusive_business_deadline_and_skips_missing_deadlines() {
    use teamwork_task_domain::is_on_time_completion;

    assert_eq!(is_on_time_completion(Some(10_000), 10_000), Some(true));
    assert_eq!(is_on_time_completion(Some(10_000), 10_001), Some(false));
    assert_eq!(is_on_time_completion(Some(10_000), 9_999), Some(true));
    assert_eq!(is_on_time_completion(None, 9_999), None);
}


fn blocked_event(
    task_id: i64,
    id: i64,
    event_type: TaskEventType,
    created_at: i64,
) -> TaskEvent {
    TaskEvent {
        id,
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
fn blocked_duration_pairs_intervals_and_closes_open_interval_at_cutoff() {
    let events = [
        blocked_event(10, 1, TaskEventType::Blocked, 1_000),
        blocked_event(10, 2, TaskEventType::Unblocked, 2_500),
        blocked_event(10, 3, TaskEventType::Blocked, 4_000),
    ];

    assert_eq!(calculate_blocked_duration_ms(&events, 6_000), Ok(3_500));
}

#[test]
fn blocked_duration_rejects_repeated_blocked_and_unblocked_without_open_interval() {
    let repeated = [
        blocked_event(10, 1, TaskEventType::Blocked, 1_000),
        blocked_event(10, 2, TaskEventType::Blocked, 2_000),
    ];
    assert_eq!(
        calculate_blocked_duration_ms(&repeated, 3_000),
        Err(BlockedDurationError::RepeatedBlocked)
    );

    let unmatched = [blocked_event(10, 3, TaskEventType::Unblocked, 1_000)];
    assert_eq!(
        calculate_blocked_duration_ms(&unmatched, 2_000),
        Err(BlockedDurationError::UnblockedWithoutBlocked)
    );
}

#[test]
fn blocked_duration_rejects_mixed_tasks_out_of_order_and_early_cutoff() {
    let mixed_tasks = [
        blocked_event(10, 1, TaskEventType::Blocked, 1_000),
        blocked_event(11, 2, TaskEventType::Unblocked, 2_000),
    ];
    assert_eq!(
        calculate_blocked_duration_ms(&mixed_tasks, 3_000),
        Err(BlockedDurationError::MultipleTasks)
    );

    let out_of_order = [
        blocked_event(10, 1, TaskEventType::Blocked, 2_000),
        blocked_event(10, 2, TaskEventType::Unblocked, 1_000),
    ];
    assert_eq!(
        calculate_blocked_duration_ms(&out_of_order, 3_000),
        Err(BlockedDurationError::EventsOutOfOrder)
    );

    let early_cutoff = [blocked_event(10, 1, TaskEventType::Blocked, 2_000)];
    assert_eq!(
        calculate_blocked_duration_ms(&early_cutoff, 1_999),
        Err(BlockedDurationError::CutoffBeforeLastEvent)
    );
}
