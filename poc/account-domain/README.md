# TeamWork Account Domain POC

纯 Rust 账号创建授权与直属汇报关系规则验证，不依赖 Workers、D1、密码 KDF 或 UI。

## 当前实现

- 账号状态校验：仅 active 操作者可以执行账号创建。
- 系统管理员普通账号创建：允许普通成员/团队负责人，系统管理员角色必须走专门高权限流程。
- 角色按资源范围表达：系统管理员为全局角色，团队负责人角色按 team_id 授予；用户可在不同团队持有不同角色。
- 团队负责人创建直属下级：必须同时是目标团队的有效成员、具备目标团队负责人角色，并拥有绑定到同一 team_id 的明确创建权限；成员关系、角色和权限分别校验，权限不会在其他团队之间自动继承。
- 团队负责人不能创建管理角色、不能指定任意 manager_id。
- 项目负责人和普通成员不能创建公司登录账号。
- 系统管理员指定的直属上级必须是 active 用户。
- 汇报关系变更环检测，拒绝自引用、祖先环和已有环。
- Session 生命周期校验：撤销、过期、账号禁用、auth_version 变化，以及首次改密前仅允许访问改密接口。
- 团队负责人角色与账号创建权限均绑定 team_id，不能跨团队继承。

## 本地验证

需要 Rust 1.98.1。

~~~bash
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
~~~

## 边界

- 本 crate 不验证真实 Session/RBAC 数据库查询；ActorContext 必须由未来服务端认证与授权层构造，不能从客户端请求体反序列化。
- 账号创建与 team_members/user_roles/audit_logs 的 D1 原子写入由后续应用层完成。
- 本 crate 不实现密码哈希；必须等待 Workers KDF 实测通过后才能接入生产凭据流程。
