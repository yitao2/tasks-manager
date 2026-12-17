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
        let result = validate_transition(
            current,
            target,
            requires_review,
            can_reopen,
            reason,
        );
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
