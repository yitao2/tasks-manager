-- Task lifecycle permissions for the normalized RBAC model.
-- This is additive: do not rewrite 0002 after it may have been applied remotely.

INSERT INTO permissions (id, permission_key, scope_type, description, created_at) VALUES
    (22, 'task:manage', 'team', '管理授权团队内任务的状态与执行过程', 0),
    (23, 'task:review', 'project', '验收或退回授权项目内的任务', 0);

INSERT INTO role_permissions (role_id, permission_id, created_at)
VALUES (3, 22, 0);

INSERT INTO role_permissions (role_id, permission_id, created_at)
VALUES (5, 23, 0);

INSERT INTO permissions (id, permission_key, scope_type, description, created_at)
VALUES (24, 'task:reopen:project', 'project', '重新打开授权项目内的终态任务', 0);

INSERT INTO role_permissions (role_id, permission_id, created_at)
VALUES (3, 14, 0);

INSERT INTO role_permissions (role_id, permission_id, created_at)
VALUES (5, 24, 0);
