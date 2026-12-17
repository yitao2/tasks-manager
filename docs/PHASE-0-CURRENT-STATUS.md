# Phase 0：Cloudflare 远程当前状态

> 核查日期：2026-12-17  
> 状态：Worker 私有部署成功；Access 配置被账单授权要求阻塞；远程功能验收未完成。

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
| Worker-level Access | 未启用 | Zero Trust 组织尚未创建 |
| Zero Trust Free 激活 | 被阻塞 | 结账页要求付款方式、账单地址，并要求授权超免费额度后的月度扣费 |
| Workers Logs / Traces | 关闭 | 远程 CPU/请求观测尚无证据 |

Cloudflare Dashboard 只读核查确认：提交 `767e19b` 对应 Build `0a7b259f-10f4-4f2a-a935-56953934c3a1` 已 Success，生成当前生产版本 `7ac0ae42` 并承载约 100% 流量。随后提交 `3f68b100` 的构建被跳过；提交 `4760ee78` 的构建在最近一次核查时仍处于 In Progress，尚未产生新版本。

## 2. 安全边界

- 当前 Worker 没有公网入口，保持私有状态是预期结果。
- 不得在 Access 保护确认前开启 `workers.dev` 或 Preview URLs。
- 不得设置 `TEAMWORK_ACCESS_PROTECTION_CONFIRMED=YES`，除非 Worker-level Access 已真实启用，并验证未授权请求被拒绝。
- 用户已明确授权将 `960441337@qq.com` 作为唯一允许的测试邮箱；策略必须精确匹配该邮箱，不得放行整个域或所有用户。
- 不得代替用户提供付款方式、账单地址，或勾选超额用量扣费授权。
- D1 只使用合成测试数据，不导入真实员工或生产数据。
- `DB_RESTORE` 是本地导出恢复测试绑定，远程环境无需配置。

## 3. Zero Trust 激活阻塞详情

Dashboard 的 Zero Trust Free 激活页面显示基础费用为 $0/月、最多 50 用户，但激活流程仍要求：

1. 选择 PayPal、信用卡或银行账户等付款方式；
2. 填写账单地址；
3. 同意服务条款；
4. 勾选授权 Cloudflare 对超出免费额度的使用量按月扣费，直到取消。

本轮没有提交付款信息，也没有勾选扣费授权。虽然用户已确认唯一允许邮箱，但这不等于授权潜在账单扣费。因此 Access 应用和策略尚未创建。

## 4. 构建与观测

- Workers Builds 当前配置了 `SKIP_DEPENDENCY_INSTALL=1` 和 `TEAMWORK_REMOTE_DEPLOY_APPROVED=YES`。
- 当前尚未配置 `TEAMWORK_ACCESS_PROTECTION_CONFIRMED`，与 Access 尚未启用的状态一致。
- Push-to-deploy 已开启；Build Watch 当前 Include=`*`、Exclude 为空，因此仓库任何路径的变更都会触发构建。Root directory=`poc/topcoat-worker` 只决定命令执行目录，不限制触发范围。建议将 Include Paths 设置为 `poc/topcoat-worker/*`，Exclude 保持为空；此项尚未修改，需在后续设置时核对 Cloudflare 匹配行为并验证 docs-only commit 被跳过。
- Workers Logs 和 Traces 当前关闭。启用前核对 Free 计划可用性、保留期限和费用，不得意外启用付费功能。

## 5. 后续执行顺序

1. 先核查是否存在不要求绑定付款方式/超额扣费授权的受支持 Access 启用路径；不得绕过 Cloudflare 计费授权。
2. 若仍必须授权潜在扣费，暂停 Zero Trust 激活，等待用户对该具体财务授权作出明确决定。
3. Access 策略仅允许 `960441337@qq.com`。
4. 验证未授权请求被拒绝、授权用户可通过 Access。
5. 再设置 `TEAMWORK_ACCESS_PROTECTION_CONFIRMED=YES`，并仅开启受保护的 `workers.dev`；Preview URLs 继续关闭。
6. 执行远程 SSR、POST、D1 CRUD、Session、双用户隔离、并发 Token 轮换测试。
7. 获取平台 CPU、请求和 D1 使用量证据，核查 Free 计划额度。
8. 更新 Phase 0 验收矩阵；全部门槛通过后才宣布 Phase 0 完成。

## 6. 当前阻塞项

唯一外部阻塞是 Cloudflare Zero Trust Free 激活页面要求提供付款方式并授权潜在超额月度扣费。未得到用户对该财务授权的明确批准前，不继续提交激活表单，不开放公网入口。
