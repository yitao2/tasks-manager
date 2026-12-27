SELECT
    d.id,
    d.delegator_id,
    d.delegatee_id,
    p.permission_key,
    d.scope_type,
    d.scope_id,
    d.starts_at,
    d.expires_at,
    d.revoked_at,
    d.created_at,
    CASE
        WHEN d.revoked_at IS NULL
         AND d.starts_at <= ?1
         AND d.expires_at > ?1
         AND p.delegable = 1
         AND EXISTS (
             SELECT 1 FROM users delegator
             WHERE delegator.id = d.delegator_id
               AND delegator.status = 'active'
         )
         AND EXISTS (
             SELECT 1 FROM users delegatee
             WHERE delegatee.id = d.delegatee_id
               AND delegatee.status = 'active'
         )
         AND EXISTS (
             SELECT 1
             FROM user_roles ur
             JOIN role_permissions rp ON rp.role_id = ur.role_id
             WHERE ur.user_id = d.delegator_id
               AND ur.scope_type = d.scope_type
               AND ur.scope_id = d.scope_id
               AND ur.revoked_at IS NULL
               AND rp.permission_id = d.permission_id
         )
         AND (
             (
                 d.scope_type = 'team'
                 AND EXISTS (
                     SELECT 1
                     FROM teams t
                     JOIN team_members dm
                       ON dm.team_id = t.id
                      AND dm.user_id = d.delegator_id
                      AND dm.status = 'active'
                     JOIN team_members em
                       ON em.team_id = t.id
                      AND em.user_id = d.delegatee_id
                      AND em.status = 'active'
                     WHERE t.id = d.scope_id
                       AND t.status = 'active'
                 )
             )
             OR
             (
                 d.scope_type = 'project'
                 AND EXISTS (
                     SELECT 1
                     FROM projects pr
                     JOIN project_members dm
                       ON dm.project_id = pr.id
                      AND dm.user_id = d.delegator_id
                      AND dm.status = 'active'
                     JOIN project_members em
                       ON em.project_id = pr.id
                      AND em.user_id = d.delegatee_id
                      AND em.status = 'active'
                     WHERE pr.id = d.scope_id
                       AND pr.status = 'active'
                 )
             )
         )
        THEN 1
        ELSE 0
    END AS is_effective
FROM permission_delegations d
JOIN permissions p ON p.id = d.permission_id
WHERE d.delegator_id = ?2 OR d.delegatee_id = ?2
ORDER BY d.created_at DESC, d.id DESC
LIMIT 100;
