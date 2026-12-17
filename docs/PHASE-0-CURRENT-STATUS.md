# Phase 0：Cloudflare 远程当前状态

> 核查日期：2026-12-17  
> 状态：Worker 私有部署成功；身份认证方案已切换为应用内账号；远程功能验收未完成。

## 1. 已确认状态

| 项目 | 当前状态 | 证据/说明 |
|---|---|---|
| Cloudflare Worker | Production Ready | `teamwork-topcoat-poc-phase0`；最新确认版本 `38abf3ba`，承载 100% 流量 |
| Git 来源 | 已连接 | `yitao2/tasks-manager`，production branch：`main` |
| 构建目录 | 已配置 | `poc/topcoat-worker` |
| Build command | 已配置 | `bash scripts/cloudflare-build.sh` |
| Deploy command | 已配置 | `npm run deploy:phase0` |
| Push-to-deploy | 已开启 | 推送 main 会触发构建/部署 |
| D1 Binding | 已配置 | `DB` → `teamwork-phase0-poc` |
| workers.dev | 关闭 | 当前没有公网生产 URL |
| Preview URLs | 关闭 | 不生成预览公网 URL |
| Custom Domain / Route | 未配置 | 符合当前 POC 范围 |
| Worker-level Access | 不再作为第一版依赖 | 决定采用 TeamWork 应用内认证；不创建 Zero Trust 组织 |
| Zero Trust Free 激活 | 不再推进 | 应用内认证方案不依赖 Zero Trust；不提交付款资料或超额扣费授权 |
| Workers Logs / Traces | 关闭 | 远程 CPU/请求观测尚无证据 |

Cloudflare Dashboard 只读核查确认：提交 `767e19b` 对应 Build `0a7b259f-10f4-4f2a-a935-56953934c3a1` 已 Success，生成当前生产版本 `7ac0ae42` 并承载约 100% 流量。随后提交 `3f68b100` 的构建被跳过；提交 `4760ee78` 的构建在最近一次核查时仍处于 In Progress，尚未产生新版本。

## 2. 安全边界

- 当前 Worker 没有公网入口，保持私有状态是预期结果。
- 不得在真实账号认证、权限、CSRF 和限流完成前开启 `workers.dev` 或 Preview URLs。
- 第一版不设置 `TEAMWORK_ACCESS_PROTECTION_CONFIRMED=YES`，不配置 Cloudflare Access。公网开放前必须完成应用内认证安全验收。
- 原先确认的 `960441337@qq.com` 仅用于此前 Access 方案讨论，不再作为 Worker 唯一允许邮箱；应用账号由系统管理员创建并管理。
- 不得代替用户提供付款方式、账单地址，或勾选超额用量扣费授权。
- D1 只使用合成测试数据，不导入真实员工或生产数据。
- `DB_RESTORE` 是本地导出恢复测试绑定，远程环境无需配置。

## 3. Zero Trust 方案调整

此前检查发现 Zero Trust Free 激活流程要求：

1. 选择 PayPal、信用卡或银行账户等付款方式；
2. 填写账单地址；
3. 同意服务条款；
4. 勾选授权 Cloudflare 对超出免费额度的使用量按月扣费，直到取消。

本轮未提交付款信息，也未勾选扣费授权。用户决定不采用 Cloudflare Access，改为 TeamWork 应用内认证，因此不再继续 Zero Trust 激活。

## 4. 构建与观测

- Workers Builds 当前配置了 `SKIP_DEPENDENCY_INSTALL=1` 和 `TEAMWORK_REMOTE_DEPLOY_APPROVED=YES`。
- 当前尚未配置 `TEAMWORK_ACCESS_PROTECTION_CONFIRMED`，与 Access 尚未启用的状态一致。
- Push-to-deploy 已开启；Build Watch 已调整并经页面刷新确认：Include=`poc/topcoat-worker/*`、Exclude 为空。后续仅仓库该目录下的文件变更会匹配构建监视规则；README、docs 等其他目录的独立变更不会触发构建。Root directory=`poc/topcoat-worker` 仍只决定命令执行目录。注意：该设置是路径过滤，不是语义判断；Worker 目录内的每次匹配变更仍会触发构建。
- Workers Logs 和 Traces 当前关闭。启用前核对 Free 计划可用性、保留期限和费用，不得意外启用付费功能。

## 5. 后续执行顺序

身份与账号管理补充决策：
- 不开放自助注册。
- 系统管理员可创建全公司账号。
- 团队负责人可在自己负责的团队内创建直属普通成员账号；新账号默认将创建者设为直属上级。
- 下级只有在被正式授予团队负责人身份和账号创建权限后，才能创建自己的直属下级。
- 项目负责人仅能管理已有用户的项目成员关系，不能仅凭项目角色创建公司登录账号。
- 汇报关系 `users.manager_id`、团队成员关系 `team_members`、项目成员关系和 RBAC 权限分开建模。
- 详细规则见 `docs/ACCOUNT-MANAGEMENT-DESIGN.md`。


1. 完成应用内账号认证设计：密码派生算法、管理员初始化、密码重置、登录限流。
2. 将模拟用户 ID Session 路由从公网构建中移除或严格隔离为仅本地测试。
3. 实现登录/登出、用户禁用、会话撤销和权限中间件。
4. 完成 CSRF、Origin 校验、登录限流、审计日志和安全错误响应测试。
5. 完成应用认证安全验收后，再开放受控的 `workers.dev`；Preview URLs 继续关闭。
6. 执行远程 SSR、POST、D1 CRUD、真实登录、双用户隔离、并发 Token 轮换测试。
7. 获取平台 CPU、请求和 D1 使用量证据，核查 Free 计划额度。
8. 更新 Phase 0 验收矩阵；全部门槛通过后才宣布 Phase 0 完成。

## 6. 当前阻塞项

当前不再有 Zero Trust 财务授权待办。新的主要技术卡点是应用内密码哈希算法在 Cloudflare Workers CPU 限额下的安全性与可行性，以及当前模拟用户 ID 路由不能暴露到公网。
