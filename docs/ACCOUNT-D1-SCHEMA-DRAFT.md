# TeamWork 账号与 RBAC D1 Schema 草案

> 版本：1.0.0
> 日期：2026-12-18
> 状态：方案 A 已冻结；本地/CI migration 已实现，远程 D1 仍未执行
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

## 5. 已冻结决策与仍待处理事项

1. **已决策：采用方案 A。** `roles`、`permissions`、`role_permissions`、`user_roles` 是唯一授权事实来源；移除 `users.global_role`、`team_members.role`、`project_members.role`。
2. **已决策：允许同一团队存在多名有效负责人。** 不创建唯一负责人索引；角色按 team scope 生效。
3. **已决策：支持任意深度的单直属上级汇报链。** `users.manager_id` 表达直属关系；不自动继承权限。
4. **已决策：支持限时代理管理。** 代理授权与汇报关系、永久角色分离，必须限定 scope/权限/有效期，可撤销且不可转授；具体代理表迁移待设计实现。
5. 系统管理员角色只能通过专门初始化/高权限流程授予；不能通过普通账号创建请求提升。
6. 关键业务写入与审计必须原子提交，沿用 DEC-0019。
7. `metadata_json` 只允许应用层明确 allowlist 字段；不得写入密码、凭据或 Token。

## 6. 已实现的本地/CI 迁移

- `0002_organization_rbac.sql`：创建 teams、team_members、projects、project_members、roles、permissions、role_permissions、user_roles。
- `team_members` / `project_members` 只表示成员关系，不存角色。
- `user_roles` 的 scope_type/scope_id 与角色定义一致；团队/项目角色必须对应有效团队/项目及有效成员关系。
- 角色授权不可通过更新原记录改变授权主体、角色或资源范围；撤销采用 revoked_at，重新授予保留历史记录。
- `role_permissions` 的权限范围必须与角色范围一致。
- 初始系统角色和权限目录由 migration seed；不自动授予任何用户系统管理员角色。
- SQLite 测试覆盖唯一授权来源、Scope 校验、重复授予/撤销重授、成员关系独立、跨团队成员、项目角色和权限范围一致性。
- 此 migration 仅在 SQLite/CI 验证；不表示已应用远程 D1。


## 7. 迁移实施约束

- D1 migration 的唯一执行目录为 `crates/task-worker/migrations/`，文件顺序为 `0001_identity.sql`、`0002_organization_rbac.sql`、`0003_task_domain.sql`。
- Wrangler 配置位于 `crates/task-worker/wrangler.jsonc`，本地数据库命令为 `npm run db:migrate:local` 与 `npm run db:migrations:list:local`。
- `workers_dev=false`、`preview_urls=false`；本地构建和本地 D1 迁移不等于部署，生产 D1 迁移/部署仍需逐次授权。

- 当前仅为 schema 草案，不能直接应用到既有远程 D1。
- 先通过 Spec Review 冻结，再由独立测试 Spec 覆盖约束和权限矩阵。
- 生成 migration 前必须检查现有 POC D1 表结构，避免重名/不兼容。
- 所有测试使用隔离 SQLite/D1 local，不使用真实员工账号。
- 远程 D1 migration 需要单独明确授权。


## 8. 多层级组织与代理授权补充决策（2026-12-18）

- 汇报关系支持任意深度，但不支持多直属上级/矩阵汇报。
- 多级管理人员通过独立 RBAC role assignment 获得各自 scope 的权限；汇报关系不自动授予资源权限。
- 代理授权不是永久角色授予，必须有独立数据记录、权限白名单、scope、有效期、撤销状态与审计。
- 代理授权禁止二次委派、系统管理员权限委派和跨 scope 执行。
- 任务 reopen 采用按资源 scope 授权：全局管理员可执行；团队任务使用 team scope 的 `task:reopen`；项目任务新增 project scope 的 `task:reopen:project`。权限 seed、角色映射和服务端校验需在后续迁移/代码中补齐。
