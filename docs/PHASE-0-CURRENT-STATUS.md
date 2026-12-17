# Phase 0：Cloudflare 远程当前状态

> 核查日期：2026-12-17  
> 状态：Worker 私有部署成功；远程功能验收未完成。

## 1. 已确认状态

| 项目 | 当前状态 | 证据/说明 |
|---|---|---|
| Cloudflare Worker | 已存在，Production Ready | Worker：`teamwork-topcoat-poc-phase0`；版本：`30a908ef` |
| Git 来源 | 已连接 | `yitao2/tasks-manager`，production branch：`main` |
| 构建目录 | 已配置 | `poc/topcoat-worker` |
| Build command | 已配置 | `bash scripts/cloudflare-build.sh` |
| Deploy command | 已配置 | `npm run deploy:phase0` |
| Push-to-deploy | 已开启 | 推送 main 会触发构建/部署 |
| D1 Binding | 已配置 | `DB` → `teamwork-phase0-poc` |
| workers.dev | 关闭 | 当前没有公网生产 URL |
| Preview URLs | 关闭 | 不生成预览公网 URL |
| Custom Domain / Route | 未配置 | 符合当前 POC 范围 |
| Worker-level Access | 未启用 | Cloudflare 要求先完成 Zero Trust 组织及认证域名设置 |
| Workers Logs / Traces | 关闭 | 远程 CPU/请求观测尚无证据 |

以上 Cloudflare 状态来自 2026-12-17 Dashboard 只读核查；本次未修改任何设置、未触发部署。

## 2. 安全边界

- 当前 Worker 没有公网入口，保持私有状态是预期结果。
- 不得在 Access 保护确认前开启 `workers.dev` 或 Preview URLs。
- 不得设置 `TEAMWORK_ACCESS_PROTECTION_CONFIRMED=YES`，除非 Worker-level Access 已真实启用，并验证未授权请求被拒绝。
- Access 策略必须限制到用户明确指定的邮箱，不允许默认放行整个域或所有用户。
- D1 只使用合成测试数据，不导入真实员工或生产数据。
- `DB_RESTORE` 是本地导出恢复测试绑定，远程环境无需配置。

## 3. 已知配置差异与待核查项

- Workers Builds 当前环境变量包含 `SKIP_DEPENDENCY_INSTALL=1` 和 `TEAMWORK_REMOTE_DEPLOY_APPROVED=YES`。
- 当前尚未配置 `TEAMWORK_ACCESS_PROTECTION_CONFIRMED`，与 Access 尚未启用的状态一致。
- Dashboard 显示 Push-to-deploy 已开启；后续每次推送 main 都可能触发远程部署，涉及远程配置的提交必须先审查。
- Workers Logs 和 Traces 当前关闭。启用前先核对 Free 计划的可用性、保留期限和费用；不得因采集指标而意外启用付费功能。
- 仓库旧版 `docs/PHASE-0-CLOUDFLARE-REMOTE.md` 中部分“尚未创建 Worker/尚未部署”的文字已过期。本文件作为当前状态快照；后续应逐步将旧文档改为稳定流程说明，避免重复维护状态。

## 4. 后续执行顺序

1. 完成 Zero Trust 组织/认证域名设置，并配置 Worker-level Access。
2. Access 策略只允许用户确认的唯一测试邮箱。
3. 验证未授权请求被拒绝、授权用户可通过 Access。
4. 再设置 `TEAMWORK_ACCESS_PROTECTION_CONFIRMED=YES`，并仅开启受保护的 `workers.dev`；Preview URLs 继续关闭。
5. 执行远程 SSR、POST、D1 CRUD、Session、双用户隔离、并发 Token 轮换测试。
6. 获取平台 CPU、请求和 D1 使用量证据，核查 Free 计划额度。
7. 更新 Phase 0 验收矩阵；全部门槛通过后才宣布 Phase 0 完成。

## 5. 当前唯一需要用户确认的配置

Cloudflare 账号显示邮箱为 `960441337@qq.com`。请用户明确确认是否将该邮箱作为 Worker-level Access 唯一允许的测试邮箱。账号登录邮箱不自动等同于用户授权邮箱，因此在确认前不创建放行策略。
