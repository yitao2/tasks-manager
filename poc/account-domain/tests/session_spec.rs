use teamwork_account_domain::{
    AccountStatus, SessionPurpose, SessionRecord, SessionValidationError, UserAuthState,
    validate_session,
};

fn session() -> SessionRecord {
    SessionRecord {
        id: 7,
        user_id: 42,
        token_hash: "synthetic-token-hash".to_owned(),
        auth_version: 5,
        expires_at: 20_000,
        revoked_at: None,
        created_at: 1_000,
        last_seen_at: None,
    }
}

fn active_user() -> UserAuthState {
    UserAuthState {
        status: AccountStatus::Active,
        auth_version: 5,
        force_password_reset: false,
    }
}

#[test]
fn revoked_expired_disabled_and_stale_sessions_are_rejected() {
    let mut revoked = session();
    revoked.revoked_at = Some(1_500);
    assert_eq!(
        validate_session(&revoked, active_user(), 2_000, SessionPurpose::BusinessApi),
        Err(SessionValidationError::Revoked)
    );

    let mut expired = session();
    expired.expires_at = 2_000;
    assert_eq!(
        validate_session(&expired, active_user(), 2_000, SessionPurpose::BusinessApi),
        Err(SessionValidationError::Expired)
    );

    let mut disabled = active_user();
    disabled.status = AccountStatus::Disabled;
    assert_eq!(
        validate_session(&session(), disabled, 1_500, SessionPurpose::BusinessApi),
        Err(SessionValidationError::UserInactive)
    );

    let mut changed_version = active_user();
    changed_version.auth_version += 1;
    assert_eq!(
        validate_session(
            &session(),
            changed_version,
            1_500,
            SessionPurpose::BusinessApi
        ),
        Err(SessionValidationError::AuthVersionMismatch)
    );
}

#[test]
fn pending_and_password_reset_sessions_are_restricted_to_password_change() {
    let mut pending = active_user();
    pending.status = AccountStatus::Pending;
    pending.force_password_reset = true;

    assert_eq!(
        validate_session(&session(), pending, 1_500, SessionPurpose::BusinessApi),
        Err(SessionValidationError::PasswordResetRequired)
    );
    assert_eq!(
        validate_session(&session(), pending, 1_500, SessionPurpose::ChangePassword),
        Ok(())
    );

    let mut reset_required = active_user();
    reset_required.force_password_reset = true;
    assert_eq!(
        validate_session(
            &session(),
            reset_required,
            1_500,
            SessionPurpose::BusinessApi
        ),
        Err(SessionValidationError::PasswordResetRequired)
    );
    assert_eq!(
        validate_session(
            &session(),
            reset_required,
            1_500,
            SessionPurpose::ChangePassword
        ),
        Ok(())
    );
}
