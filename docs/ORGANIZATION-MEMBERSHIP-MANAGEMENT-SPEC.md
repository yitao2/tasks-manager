# TeamWork 团队与项目成员关系管理 Spec

> 版本：0.1.0
> 日期：2026-12-19
> 状态：成员读写 API、候选账号查询、D1 原子撤权和成员管理 UI 已落地；真实 Session 浏览器矩阵与 Worker smoke 在 Run 50787088635 通过
> 适用范围：正式 Worker / D1，多层级团队和项目成员管理

## 1. 目标与边界

本 Spec 定义已存在账号加入、退出团队或项目的生命周期。成员关系、直属汇报关系、永久 RBAC 角色和临时代理授权继续作为四类独立数据关系：

- `team_members` / `project_members` 只表达成员资格。
- `users.manager_id` 只表达唯一直属上级，不自动产生任何 Scope 权限。
- `user_roles` 表达显式授予的永久角色。
- `permission_delegations` 表达有期限、可撤销的临时权限代理。

成员 API 不接受客户端提供的 `actor_id`、`granted_by`、`created_by`、`status`、`joined_at` 或 `left_at`。这些字段由 Session 和服务端生成。

## 2. API 契约

成员关系操作采用明确的资源子路径，避免把 RBAC 授予/撤销误当成成员加入/移除：

| 方法 | 路径 | 语义 |
|---|---|---|
| PUT | `/api/teams/{team_id}/members/{user_id}` | 加入或重新加入团队 |
| DELETE | `/api/teams/{team_id}/members/{user_id}` | 移出团队 |
| PUT | `/api/projects/{project_id}/members/{user_id}` | 加入或重新加入项目 |
| DELETE | `/api/projects/{project_id}/members/{user_id}` | 移出项目 |
| GET | `/api/teams/{team_id}/membership-candidates` | 查询可加入团队的账号；普通管理者仅返回直属下级 |
| GET | `/api/projects/{project_id}/membership-candidates` | 查询可加入项目的账号；仅返回该项目所属团队的有效成员 |

响应至少包含 `ok`、稳定错误码和成员关系快照（`scope_type`、`scope_id`、`user_id`、`status`、`joined_at`、`left_at`）。重复加入/移除采用幂等语义，不产生重复审计记录；资源不存在或不属于当前授权范围时按统一的防枚举策略返回 404/403。

## 3. 授权规则

所有接口先认证 `SessionPurpose::BusinessApi`，用户必须为 active，数据库故障 fail closed。

### 3.1 团队成员管理

- 系统管理员可在任意 active team 中管理成员。
- 普通管理者必须在目标 team 中具备 `team:manage_members`，且目标账号必须是操作者的直属下级；仅有 `manager_id` 关系但没有该 team Scope 权限，不足以授权。
- `team:manage_members` 为新增 team-scope permission，授予 `team_manager`、`team_supervisor`、`team_leader`，不授予 `team_member`。目标用户的直属汇报关系约束确保经理、主管、组长只能管理自己的直接下级。
- 被加入账号必须存在且为 active；目标 team 必须为 active。服务端不允许管理者通过成员 API 创建账号或改变直属上级。
- 团队成员加入仅建立成员关系，不自动创建或修改 `user_roles`；角色授予仍走现有 RBAC 管理用例。成员关系与角色关系保持独立。

### 3.2 项目成员管理

- 系统管理员可管理 active project 的成员。
- 项目负责人必须在目标 project 中拥有有效 `project:manage_members`，且操作者自身仍是所属 team 的 active 成员；项目管理不能绕过任务 Scope 对 team membership 的要求。
- 被加入账号必须存在且为 active，并且必须已是该项目所属 team 的 active 成员；项目成员不能绕过团队成员关系。
- 项目成员加入仅建立 `project_members` 关系，不自动授予 `project_member` 或其他项目角色；角色授予仍走现有 RBAC 管理用例。

## 4. 成员移除必须终止历史 Scope 授权

只把成员关系改为 inactive 并不足够。当前授权解析会在成员 inactive 时过滤 Scope grant，但若旧 `user_roles` 或 `permission_delegations` 仍保持未撤销，成员重新加入后这些历史授权可能再次被解析为有效。因此移除必须执行永久撤销，重新加入不能复活旧授权。

### 4.1 移出项目

同一 D1 原子批次中完成：

1. 将目标 `project_members` 更新为 `status='inactive'`、`left_at=now`。
2. 将目标用户在该 project Scope 下所有未撤销的 `user_roles` 设置 `revoked_at=now`。
3. 撤销该 project Scope 下所有涉及目标用户的未撤销代理记录：目标用户是 `delegator_id` 或 `delegatee_id` 均须撤销，设置 `revoked_at=now`、`revoked_by=actor_id`。
4. 为每条被撤销的代理写入 `permission_delegation_events`（`delegation.revoked`），并写入成员移除审计记录及被撤销授权数量。
5. 任一 SQL 失败或影响行数不符合预期时，整个批次回滚。

### 4.2 移出团队

团队退出必须同时终止该 team 及其下属全部 project Scope 的成员资格和授权，不能只关闭 team row：

1. 将目标 `team_members` 更新为 inactive。
2. 将目标用户在该 team 下的 `project_members` 全部更新为 inactive，并写入各自 `left_at`。
3. 撤销目标用户在该 team Scope 下的全部未撤销 `user_roles`。
4. 撤销目标用户在该 team 下所有 project Scope 的未撤销 `user_roles`。
5. 撤销该 team Scope 及其全部 project Scope 中、以目标用户为 delegator 或 delegatee 的未撤销 `permission_delegations`，并为每条授权写入不可变 `permission_delegation_events`。
6. 写入 team 与 project membership audit 记录；成员关系、角色撤销、代理撤销和事件必须在同一 D1 原子批次完成。

团队成员移除不删除任务、任务事件、进度历史或已完成审计。旧任务仍可由有权管理者重新分配给 active 成员；被移除用户不能因仍是历史负责人、创建者或协作者而绕过当前 Scope 检查。

## 5. 重新加入语义

- 对已 inactive 的关系重新加入时，更新成员关系状态、刷新 `joined_at`、清空 `left_at`。
- 重新加入不得恢复历史 `user_roles`、`permission_delegations` 或此前被级联停用的项目成员关系。
- 重新获得任务读取/管理能力必须由授权管理者重新授予永久角色；代理权限必须重新创建新的、独立审计的授权记录。
- 重新加入团队不自动重新加入任何项目。每个项目必须单独邀请；重新加入项目后仍需单独恢复项目角色。
- 重复加入 active 关系应为无副作用幂等成功，不更新原 `joined_at`，不重复创建审计记录。

## 6. 数据与并发约束

- 使用现有唯一键 `UNIQUE(team_id, user_id)`、`UNIQUE(project_id, user_id)`，禁止通过重复 INSERT 产生多条成员关系。
- 加入采用单条条件 INSERT/UPDATE；移除采用状态条件 UPDATE，并以 affected rows 区分首次变化与幂等重复请求。
- 操作开始时校验 team/project active、目标 user active、操作者权限和必要的直属汇报关系；写入 SQL 再重复关键条件，防止校验与写入之间状态变化。
- D1 batch 内所有后续授权撤销必须严格限定目标 user、scope、`revoked_at IS NULL`；不得影响同一团队/项目的其他用户。
- D1 batch 返回的每条结果均须检查 `success()` 和 affected rows；不允许只检查首条写入。
- 多个并发加入/移除请求必须保持幂等，不能出现 active membership 配合旧 role/delegation 仍然生效的中间状态。

## 7. 审计规则

- 成员关系发生真实状态变化时记录 `team.member_added`、`team.member_removed`、`project.member_added`、`project.member_removed`。
- 审计包含 actor、target user、scope、发生时间以及本次级联撤销的角色/代理数量；不记录密码、Session Token 或敏感凭据。
- 成员移除所触发的代理撤销必须保留 `permission_delegation_events`，actor 为实际执行移除的用户，delegator/delegatee 保留原授权双方。
- 不允许删除或覆盖历史审计事件；重复幂等请求不能伪造新的成员加入/移除事件。

## 8. 测试门禁

1. 系统管理员、team_manager、team_supervisor、team_leader 的正向授权矩阵；普通成员、跨 team 管理者、非直属下级、跨 project 管理者全部拒绝。
2. project leader 仅能管理自己授权 project；目标用户未加入所属 team、账号 inactive 或 project inactive 时拒绝加入。
3. 新增、重复加入、移除、重复移除、inactive 后重新加入的幂等与时间戳语义。
4. 移出 project 后，project-role 和该 Scope 下 delegator/delegatee 两类代理均永久撤销。
5. 移出 team 后，该 team 与所有下属 project 的成员关系、角色、代理均终止；其他 team/project 的授权不受影响。
6. 移出后重新加入 team/project，历史角色和代理仍为 revoked；旧 project membership 不自动恢复，必须重新加入项目并重新授予角色/代理。
7. 团队移除后，旧项目任务的详情、列表、事件和进度历史仍拒绝给已移出用户；任务记录和历史本身不被删除。
8. 成员状态变更与角色/代理并发操作、同一目标重复并发加入/移除、D1 batch 中间语句失败回滚。
9. 验证所有级联撤销都有审计记录，所有审计和代理事件不可更新/删除。

## 9. 实施顺序

1. 新增 `team:manage_members` 权限及角色映射；项目沿用既有 `project:manage_members`。
2. 新增 TeamMembership / ProjectMembership application service 和 repository port。
3. 新增 D1 adapter 与 PUT/DELETE Worker API；为服务端写入加条件约束并统一错误映射。
4. 实现成员移除的 team/project Scope 授权撤销、代理事件与审计原子批次。
5. 补齐 SQLite 迁移/仓储测试、Application 单元测试、Worker 未认证/越权 smoke 和真实 Session 浏览器 E2E。
6. 对 Rust 文件运行 `cargo fmt --all`、workspace tests、Clippy、Worker Wasm check，再由当前 head 的 GitHub Actions 取得正式证据。

## 10. 当前验收边界

BLK-028 的成员读写 API、候选账号查询、迁移/SQL 级联撤权、审计事件和成员管理 UI 已实现。commit `4ab255e` 的 Product Core 与 Product Worker CI 通过，Worker smoke 已验证成员写路由的未认证拒绝；真实 BusinessApi Session 下的直属下级/跨团队/项目成员浏览器 E2E 仍待认证流程完成。远程 D1 migration、Cloudflare 部署和公网开放仍受独立授权门禁约束。


## 11. 当前验收状态校准（2026-12-22）

本节覆盖此前“真实 Session E2E 待完成”的历史快照。Product Worker Run 50787088635 已通过本地 Wrangler + D1 + Chromium 验收：经理对直属下级加入/移除/重新加入；非直属下级拒绝；跨团队越权拒绝；移除后团队/项目成员关系、角色及代理永久撤销；重新加入不复活旧授权；D1 级联审计和代理事件 actor/delegator/delegatee 一致。此结果不等于远程 D1 migration 或生产部署。团队/项目资源自身 CRUD 另由 BLK-033 跟踪。
