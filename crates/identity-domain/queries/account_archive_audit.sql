INSERT INTO audit_logs (
    actor_id, action, target_type, target_id, summary, metadata_json, created_at
)
SELECT
    ?1,
    'account.archived',
    'user',
    ?2,
    '终态归档公司账号',
    json_object(
        'previous_status', 'disabled',
        'new_status', 'archived',
        'previous_auth_version', CAST(?3 AS INTEGER),
        'new_auth_version', CAST(?4 AS INTEGER),
        'active_session_count', (
            SELECT COUNT(*) FROM sessions
            WHERE user_id = ?2 AND revoked_at IS NULL
        ),
        'active_team_membership_count', (
            SELECT COUNT(*) FROM team_members
            WHERE user_id = ?2 AND status = 'active'
        ),
        'active_project_membership_count', (
            SELECT COUNT(*) FROM project_members
            WHERE user_id = ?2 AND status = 'active'
        ),
        'active_scoped_role_count', (
            SELECT COUNT(*) FROM user_roles
            WHERE user_id = ?2 AND scope_type IN ('team', 'project')
              AND revoked_at IS NULL
        ),
        'active_delegation_count', (
            SELECT COUNT(*) FROM permission_delegations
            WHERE revoked_at IS NULL
              AND (delegator_id = ?2 OR delegatee_id = ?2)
        ),
        'task_collaborator_count', (
            SELECT COUNT(*) FROM task_collaborators
            WHERE user_id = ?2
        )
    ),
    ?5
WHERE changes() = 1;
