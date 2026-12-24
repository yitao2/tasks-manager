-- Return active team members eligible for project membership, including prior inactive members.
SELECT target.id, target.username, target.display_name, target.manager_id
FROM projects AS target_project
JOIN teams AS target_team
  ON target_team.id = target_project.team_id
 AND target_team.status = 'active'
JOIN team_members AS target_team_membership
  ON target_team_membership.team_id = target_team.id
 AND target_team_membership.status = 'active'
JOIN users AS target
  ON target.id = target_team_membership.user_id
 AND target.status = 'active'
WHERE target_project.id = ?2
  AND target_project.status = 'active'
  AND target.id <> ?1
  AND NOT EXISTS (
      SELECT 1
      FROM project_members AS existing_membership
      WHERE existing_membership.project_id = target_project.id
        AND existing_membership.user_id = target.id
        AND existing_membership.status = 'active'
  )
  AND (
      EXISTS (
          SELECT 1
          FROM user_roles AS admin_role
          JOIN roles AS admin_definition ON admin_definition.id = admin_role.role_id
          JOIN role_permissions AS admin_mapping ON admin_mapping.role_id = admin_definition.id
          JOIN permissions AS admin_permission ON admin_permission.id = admin_mapping.permission_id
          WHERE admin_role.user_id = ?1
            AND admin_role.scope_type = 'global'
            AND admin_role.scope_id IS NULL
            AND admin_role.revoked_at IS NULL
            AND admin_permission.permission_key = 'system:admin'
      )
      OR (
          EXISTS (
              SELECT 1
              FROM team_members AS actor_team_membership
              WHERE actor_team_membership.team_id = target_project.team_id
                AND actor_team_membership.user_id = ?1
                AND actor_team_membership.status = 'active'
          )
          AND EXISTS (
              SELECT 1
              FROM project_members AS actor_project_membership
              WHERE actor_project_membership.project_id = target_project.id
                AND actor_project_membership.user_id = ?1
                AND actor_project_membership.status = 'active'
          )
          AND EXISTS (
              SELECT 1
              FROM user_roles AS actor_role
              JOIN role_permissions AS actor_mapping ON actor_mapping.role_id = actor_role.role_id
              JOIN permissions AS actor_permission ON actor_permission.id = actor_mapping.permission_id
              WHERE actor_role.user_id = ?1
                AND actor_role.scope_type = 'project'
                AND actor_role.scope_id = target_project.id
                AND actor_role.revoked_at IS NULL
                AND actor_permission.permission_key = 'project:manage_members'
          )
      )
  )
ORDER BY target.display_name, target.id;
