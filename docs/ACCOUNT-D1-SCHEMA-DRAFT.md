# TeamWork 账号与 RBAC D1 Schema 草案

> 版本：0.1.0
> 日期：2026-12-17
> 状态：设计草案，未生成生产迁移
> 依据：`docs/ACCOUNT-MANAGEMENT-DESIGN.md`、`docs/AUTHENTICATION-TEST-SPEC.md`

## 1. 当前设计一致性问题

现有文档同时出现：
- `users.global_role`
- `team_members.role`
- `project_members.role`
- `roles / permissions / user_roles / role_permissions`

如果同时保留上述角色字段和完整 RBAC 关联表，会形成多个权限事实来源。角色升级/撤销时容易出现字段与权限表不一致。

## 2. 推荐模型：角色定义统一，成员关系独立

推荐由 RBAC 表作为唯一授权事实来源；团队/项目成员表只表达成员关系，不再保存 role 字段。

### roles

- `id` INTEGER PRIMARY KEY
- `key` TEXT UNIQUE NOT NULL
- `name` TEXT NOT NULL
- `scope_type` TEXT NOT NULL CHECK (`global` / `team` / `project`)
- `is_system` INTEGER NOT NULL DEFAULT 1

建议初始角色：`system_admin`（global）、`employee`（global）、`team_leader`（team）、`team_member`（team）、`project_leader`（project）、`project_member`（project）。

### permissions

- `id` INTEGER PRIMARY KEY
- `key` TEXT UNIQUE NOT NULL，例如 `user:create:direct_report`
- `scope_type` TEXT NOT NULL
- `description` TEXT NOT NULL

### role_permissions

- `role_id` INTEGER NOT NULL REFERENCES roles(id)
- `permission_id` INTEGER NOT NULL REFERENCES permissions(id)
- PRIMARY KEY (`role_id`, `permission_id`)

### user_roles

- `id` INTEGER PRIMARY KEY
- `user_id` INTEGER NOT NULL REFERENCES users(id)
- `role_id` INTEGER NOT NULL REFERENCES roles(id)
- `scope_type` TEXT NOT NULL
- `scope_id` INTEGER NULL
- `granted_by` INTEGER NOT NULL REFERENCES users(id)
- `created_at` INTEGER NOT NULL
- global scope 的 `scope_id` 必须为 NULL；team/project scope 必须非 NULL。
- 用唯一表达式索引防止同一用户重复获得同一资源范围角色。
- 插入时由服务端校验 role.scope_type 与 user_roles.scope_type 一致，并校验 scope_id 指向有效资源。

### team_members / project_members

只保存：
- `id`
- `team_id` / `project_id`
- `user_id`
- `status`
- `joined_at`

分别对 `(team_id, user_id)`、`(project_id, user_id)` 建唯一约束。成员角色由同一 scope 下的 `user_roles` 表达。用户加入多个团队/项目，不会产生多个 manager_id。

### users

保留：
- `id`
- `username`、`username_normalized`、`email`、`display_name`
- `password_hash`
- `status`
- `force_password_reset`
- `manager_id`、`created_by`
- `auth_version`
- `created_at`、`updated_at`

移除 `global_role`，避免与 user_roles 重复。用户名规范化规则必须在服务端统一执行，数据库唯一索引兜底。

### sessions

- `id`
- `user_id`
- `token_hash` UNIQUE
- `auth_version`
- `expires_at`
- `revoked_at`
- `created_at`
- `last_seen_at`

只存 TokenHash。查询按唯一 token_hash 索引；用户禁用/密码重置通过 auth_version 失效旧 Session。

### audit_logs

- `id`
- `actor_id`
- `action`
- `target_type`
- `target_id`
- `scope_type`
- `scope_id`
- `metadata_json`（白名单字段）
- `created_at`

禁止将密码、初始凭据、Token、Cookie、密码哈希写入 metadata_json。

## 3. 权限判断顺序

1. 从有效 Session 解析 actor_id。
2. 读取 users.status 与 auth_version，拒绝 disabled/archived 或版本不一致。
3. 读取 actor 对应 role assignment。
4. 将 permission key 与目标资源 scope 匹配。
5. 对团队负责人创建直属下级，额外校验 team_members active、team_leader 角色、`user:create:direct_report` 权限、目标团队 active。
6. 服务端强制写入 manager_id=actor.id、普通成员角色；不信任请求体的 manager_id/role。
7. 创建 users、team_members、user_roles 和 audit_logs 的原子写入语义必须由 D1 批次验证；若最终采纳方案 B，则角色写入落在 team_members.role，不得同时保留两套角色事实来源。

## 4. 角色授予安全规则

- 只有系统管理员可授予/撤销 `system_admin`、`team_leader` 等管理角色。
- 团队负责人只能创建普通成员；不能通过用户创建 API 为新账号写入管理角色。
- 团队负责人权限不因 manager_id 汇报关系自动继承。
- 项目负责人只拥有项目 scope；不得推导为团队或全局权限。
- 用户加入团队不自动获得团队负责人角色；加入项目不自动获得项目负责人角色。
- 同一团队允许多名 team_leader（本草案默认）；不创建唯一负责人索引。该策略仍需用户在 BLK-008 中确认。

## 5. 需冻结事项

1. 是否采纳统一 RBAC 事实来源，移除 `global_role` 和成员表 role 字段。
2. 团队负责人多负责人策略（BLK-008）。
3. 管理员角色授予是否要求二次确认/额外审计字段。
4. D1 批次写入与审计失败的回滚语义。
5. `metadata_json` 是否使用固定 JSON schema，避免任意内容写入。

## 6. 迁移实施约束

- 当前仅为 schema 草案，不能直接应用到既有远程 D1。
- 先通过 Spec Review 冻结，再由独立测试 Spec 覆盖约束和权限矩阵。
- 生成 migration 前必须检查现有 POC D1 表结构，避免重名/不兼容。
- 所有测试使用隔离 SQLite/D1 local，不使用真实员工账号。
- 远程 D1 migration 需要单独明确授权。
