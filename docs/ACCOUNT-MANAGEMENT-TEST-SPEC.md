# TeamWork 账号管理与组织授权独立测试 Spec

> 版本：0.1.0
> 日期：2026-12-17
> 状态：账号规则已冻结；账号终态归档（BLK-035 方案 A）已于 2026-12-25 确认，自动化测试与 Worker/UI 验收持续补齐
> 依据：`docs/ACCOUNT-MANAGEMENT-DESIGN.md`
> 当前证据（2026-12-27）：Product Core #51981103018 success，覆盖 manager→supervisor→leader→member 逐级创建、禁止跳级、manager_id 防伪造和 D1 Batch 审计失败整体回滚；Product Worker #51954507518 通过管理员创建表单角色/团队必填矩阵，#51919367186/#51920376856 通过管理员与团队管理者账号创建 KDF fail-closed HTTP/D1 验收。真实创建成功/初始凭据发放仍受 WorkerKdfGate 阻断。

## 1. 测试约束

- 从账号管理 Spec 的外部行为和安全不变量推导测试，不依赖实现细节。
- 所有用例使用合成用户、团队、项目和密码。
- 测试环境不得连接生产 D1。
- 测试报告不得输出密码、初始凭据、Session Token 或密码哈希。
- 权限测试必须验证服务端响应和数据库最终状态；只检查 UI 是否隐藏按钮不合格。

## 2. 角色与授权夹具

至少构造：
- 系统管理员 A。
- T1 团队经理 B，拥有 `user:create:direct_report` 与 `role:assign:team_supervisor`。
- T1 团队主管 C，拥有 `user:create:direct_report` 与 `role:assign:team_leader`。
- T1 团队组长 D，拥有 `user:create:direct_report` 与 `role:assign:team_member`。
- T2 团队经理 E，用于跨团队隔离。
- T1 普通成员 F（后续可被授权成为组长）。
- T1 项目负责人 G（仅项目角色）。
- disabled 用户 H、archived 用户 I。
- 项目 P1（主团队 T1）和跨团队协作项目 P2。

每个请求均从服务端认证上下文确定 actor；禁止测试通过请求体 user_id 注入身份。

## 3. 创建权限矩阵

| 操作者 | 请求 | 授权策略预期 | 当前 HTTP 实际 |
|---|---|---|---|
| 匿名 | 创建任意账号 | 不允许 | 401 |
| 普通成员 F | 创建账号 | 不允许 | 403 |
| 项目负责人 G | 创建公司登录账号 | 不允许 | 403 |
| 系统管理员 A | 创建普通成员（团队可空） | 允许 | KDF Gate：503，无写入 |
| 系统管理员 A | 创建 team_manager / team_supervisor / team_leader（团队必填） | 允许 | KDF Gate：503，无写入 |
| 系统管理员 A | 通过普通账号创建接口创建 system_admin | 不允许 | 403 |
| 团队经理 B（T1 有效成员） | 在 T1 创建 team_supervisor | 允许，仅直属下一层 | KDF Gate：503，无写入 |
| 团队经理 B | 在 T1 创建 team_leader 或 member | 不允许，属于越级 | 403 |
| 团队主管 C（T1 有效成员） | 在 T1 创建 team_leader | 允许，仅直属下一层 | KDF Gate：503，无写入 |
| 团队主管 C | 在 T1 创建 member 或 team_manager | 不允许，属于越级/同级 | 403 |
| 团队组长 D（T1 有效成员） | 在 T1 创建 member | 允许，仅直属下一层 | KDF Gate：503，无写入 |
| 团队组长 D | 创建组长、主管或经理 | 不允许，属于同级/越级 | 403 |
| 团队管理者 B | 在 T2 创建账号 | 不允许，跨团队 | 403 |
| 仅有角色但不是目标 Team 有效成员的操作者 | 在该 Team 创建账号 | 不允许 | 403 |
| 团队管理者 | 伪造 manager_id 为其他用户 | 服务端固定为当前操作者或拒绝 | 不得改变最终直属上级 |
| disabled/archived 管理者 | 创建账号 | 不允许 | 401/403 |

当前 KDF Gate 下，允许策略的创建请求在凭据签发阶段统一返回 503；表格中的“授权策略允许”不是当前 HTTP 成功创建账号的证据。
## 4. 汇报关系

1. 团队负责人创建用户时，服务端强制 `manager_id=actor.id`。
2. 请求体伪造 manager_id 为其他用户、自己或下属，不得改变最终直属上级。
3. 普通成员不能修改自己的 manager_id。
4. 团队负责人不能修改自己或其他用户的 manager_id。
5. 只有系统管理员可执行汇报关系变更。
6. 修改为本人、本人下属或本人祖先形成环时拒绝。
7. 有效变更记录旧上级、新上级、操作者、原因和时间。
8. 汇报关系变更不自动增加/删除团队成员关系。
9. 汇报关系变更不自动授予/撤销 RBAC 角色。
10. 多团队成员关系不得导致一个用户拥有多个主要直属上级。

## 5. 逐级直属账号创建

1. 仅有 `manager_id` 汇报关系不能自动获得账号创建权限。
2. 仅有团队管理角色但没有同一 Team Scope 的 `user:create:direct_report` 和对应 `role:assign` 权限，仍不得创建账号。
3. `team_manager` 只能创建直属 `team_supervisor`；不得创建同级经理、组长或普通成员。
4. `team_supervisor` 只能创建直属 `team_leader`；不得创建经理、同级主管或越级普通成员。
5. `team_leader` 只能创建直属 `member`；不得创建组长或管理角色。
6. 创建请求的 `manager_id` 必须由服务端固定为当前 Session 用户；请求体伪造 manager_id 不得改变最终直属上级。
7. 角色授予权限不能跨 Team 继承；若管理者同时负责 T1/T2，只在 T1 有授权时，T2 创建必须拒绝。
8. 撤销创建权限后，已有 Session 也不能继续创建；每次请求必须重新校验当前权限。
9. 普通账号创建接口不得创建 `system_admin`；首个管理员走受控 bootstrap。
10. 当前 KDF Gate 下，以上允许策略的 HTTP 创建请求应 fail closed 503，且不写入 user、membership、role、audit，不返回初始密码或 Session Cookie。
## 6. 团队与项目关系

1. 一个用户可以同时属于 T1/T2，但只有一个 manager_id。
2. 加入 P1 不自动授予团队负责人或账号创建权限。
3. 项目负责人只能邀请已有用户加入授权项目。
4. 项目负责人不能通过 project_id 或 project role 创建新登录账号。
5. 项目邀请目标必须是有效用户。
6. 项目归档/禁用后，相关管理操作按生命周期策略拒绝。
7. 跨团队项目协作不能绕过团队 scope 访问其他团队用户数据。

## 7. 账号生命周期

1. 创建账号状态为 pending，且 force_password_reset=true。
2. 首次登录必须修改初始密码，修改前不能访问普通业务 API。
3. 初始密码只在创建响应中返回一次，后续列表/详情 API 不可重新读取。
4. disabled/archived 账号不能登录。
5. 禁用用户后已有 Session 即时失效。
6. 管理员重置密码后 auth_version 递增、旧 Session 全部失效、下次登录强制改密。
7. 重新启用账号不恢复之前 Session。
8. 普通团队负责人不能因为创建账号而自动获得 disable/reset 权限。
9. 若显式授予 disable/reset 权限，必须限制在该负责人的授权团队/下级范围。
10. 最后一个 active 系统管理员不得被禁用、归档或降权。


### 7.1 账号终态归档（BLK-035，用户确认方案 A）

归档是不可逆终态操作，不是禁用的别名。必须使用已禁用的合成账号和隔离 D1 验证以下行为：

1. 只有 active 且具备全局 `user:archive:all` 的 system_admin 可以归档；匿名、普通成员、无该权限的管理员和非 active 操作者均拒绝。
2. 目标账号必须为 `disabled`；`pending`、`active` 和已 `archived` 的账号不得归档。重复归档返回稳定冲突且不得追加第二条归档审计。
3. 目标仍有 active 直属下级时拒绝；只有所有 active 直属下级先被重新指定有效上级后才允许归档。归档 D1 写入必须重新检查该条件，避免预检查与提交之间的竞态。
4. 归档最后一名 active system_admin 必须拒绝；归档提交后仍至少有一名 active system_admin。
5. 成功时在单一 D1 原子批次中：状态改为 archived、auth_version 加一、全部活跃 Session 撤销、active team_members/project_members 结束、全部 Team/Project Scope 角色撤销、该用户作为 delegator 或 delegatee 的 active delegation 撤销并追加 delegation events。
6. 任务协作者关系随账号归档终止；每条被移除的关系必须写入 `task.updated` 审计，标记 `collaborator.revoked_by_account_archival`。
7. 保留任务本体、任务事件、原任务创建者/负责人 ID、原 manager_id 和既有审计；归档不得物理删除或改写历史任务。
8. 在归档 Batch 的账号审计、关系撤销、代理事件或协作者审计任一环节注入失败，必须验证所有此前写入回滚，账号仍为 disabled、Session/成员关系/代理/协作者仍保持原状态。
9. 已归档账号不能重新启用；不得提供普通 unarchive/restore API，也不得重新激活旧成员、角色或代理授权。

当前自动化覆盖基线：领域策略测试 7 项；真实 D1 SQL/SQLite 事务回归在本文件配套的 `test_account_archive_queries.py` 中执行。正式 Worker 管理页面操作、带有效 Session 的成功归档旅程、并发修改/归档竞争和 Chromium 端到端回归仍需单独验收，不能由 SQL 单测替代。

## 8. 并发、事务与审计

1. 并发创建相同规范化用户名，仅一个请求成功；其余返回稳定冲突。
2. 创建用户、team_members 关联、冻结后的角色关联和 audit_logs 必须原子成功或原子失败。
3. 若角色关联或审计写入失败，用户和团队成员记录也必须回滚。
4. 角色关联与审计记录必须符合事务策略；审计失败时高风险账号变更不能静默成功。
5. 并发修改同一用户 manager_id 时，不得产生汇报环或丢失审计。
6. 禁用/密码重置与并发业务请求竞争时，变更完成后的请求必须拒绝。
7. 用户名唯一性按规范化规则执行，大小写/空白绕过不能创建重复账号。
8. 所有账号创建、角色变化、manager 变更、禁用、归档、重置密码都必须有审计记录。
9. 审计不得记录密码、Token、Cookie、密码哈希或一次性初始凭据。

## 9. 查询与数据隔离

1. 管理员用户列表只允许系统管理员读取。
2. 团队负责人列表只能包含其授权团队和管理范围内的用户。
3. 普通成员不得调用管理 API 获取公司全员目录。
4. 项目负责人只能看到项目授权范围允许的用户基本资料。
5. 分页、筛选、排序不得绕过 scope 条件。
6. 无效、过期或伪造 Session 不能访问任何管理数据。
7. 用户状态、团队成员关系、项目成员关系和直属汇报关系必须分别验证，不得相互替代。

## 10. 发布门禁

以下全部通过后才允许进入真实员工试用：
- 创建权限矩阵。
- manager_id 服务端强制与环检测。
- 递归委派必须显式授权。
- 团队/项目 scope 隔离。
- 生命周期和 Session 撤销。
- 并发唯一约束和事务回滚。
- 审计完整性及秘密脱敏。
- 最后一个系统管理员保护。
