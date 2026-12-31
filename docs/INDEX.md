# TeamWork 文档索引

## 总体设计与执行

- [总体系统设计](TEAMWORK-SYSTEM-DESIGN.md)
- [完整产品开发计划](PRODUCT-DEVELOPMENT-PLAN.md)
- [详细执行计划](EXECUTION-PLAN.md)
- [当前执行状态](EXECUTION-PLAN.md)
- [Phase 0 Cloudflare 远程状态（2026-12-18 历史快照）](PHASE-0-CURRENT-STATUS.md)
- [待决事项与卡点](EXECUTION-BLOCKERS.md)
- [Cloudflare 免费资源首次部署准备](CLOUDFLARE-DEPLOY-RUNBOOK.md)
- [架构决策记录](DECISIONS.md)

## 账号、认证与组织

- [账号管理设计](ACCOUNT-MANAGEMENT-DESIGN.md)
- [组织多层级与代理管理 Spec](ORGANIZATION-HIERARCHY-SPEC.md)
- [组织成员关系管理 Spec](ORGANIZATION-MEMBERSHIP-MANAGEMENT-SPEC.md)
- [团队与项目资源生命周期 Spec](ORGANIZATION-RESOURCE-LIFECYCLE-SPEC.md)
- [账号管理独立测试 Spec](ACCOUNT-MANAGEMENT-TEST-SPEC.md)
- [账号/RBAC D1 Schema 草案](ACCOUNT-D1-SCHEMA-DRAFT.md)
- [认证 KDF 验证计划](PHASE-0-AUTHENTICATION-POC.md)
- [认证与 Session 测试 Spec](AUTHENTICATION-TEST-SPEC.md)
- [正式 Worker 认证与账号生命周期 API Spec](AUTHENTICATION-WORKER-API-SPEC.md)
- [认证与账号生命周期集中验收待测清单](AUTHENTICATION-ACCEPTANCE-TEST-BACKLOG.md)
- [KDF Workers 远程验证 Runbook](AUTH-KDF-WORKERS-RUNBOOK.md)

## 管理员与员工使用手册

- [管理员操作手册（验收草稿）](ADMINISTRATOR-GUIDE.md)
- [员工快速上手手册（验收草稿）](EMPLOYEE-QUICKSTART.md)
- [常见问题与故障处理 Runbook（验收草稿）](FAQ-AND-INCIDENT-RUNBOOK.md)
- [内部试用计划与验收记录模板](INTERNAL-PILOT-PLAN.md)
- [M5 隔离环境人工验收矩阵](M5-ISOLATED-UAT-MATRIX.md)

## 任务、项目与通知

- [任务/项目领域 Spec](TASK-PROJECT-DOMAIN-SPEC.md)
- [任务列表截止日期筛选 Spec](TASK-LIST-DUE-DATE-FILTER-SPEC.md)
- [任务/项目 D1 Schema](TASK-PROJECT-D1-SCHEMA.md)
- [进度统计 Spec](PROGRESS-ANALYTICS-SPEC.md)
- [进度统计独立测试 Spec](PROGRESS-ANALYTICS-TEST-SPEC.md)
- [Cloudflare Workers Free / D1 容量与性能验收计划](CLOUDFLARE-FREE-CAPACITY-PLAN.md)
- [2027-01-01 D1 容量复测一次性范围](D1-REMOTE-CAPACITY-ONE-TIME-AUTHORIZATION-2027-01-01.md)
- [统计与审计 CSV 导出 Spec](ANALYTICS-AND-AUDIT-EXPORT-SPEC.md)
- [系统设置与 D1 备份恢复 Spec](ADMIN-SETTINGS-AND-BACKUP-RESTORE-SPEC.md)
- [站内通知 Spec](NOTIFICATION-SPEC.md)
- [站内通知独立测试 Spec](NOTIFICATION-TEST-SPEC.md)

## 独立 POC 代码

- [任务领域 POC](../poc/task-domain/README.md)
- [账号领域 POC](../poc/account-domain/README.md)
- [认证 KDF Benchmark POC](../poc/auth-benchmark/README.md)

## 决策流程

- 已确定决策记录在 DECISIONS.md。
- 尚未冻结的事项记录在 EXECUTION-BLOCKERS.md。
- B2 普通实现问题由执行过程自行修复，不要求用户介入。
- B1 产品/数据模型决策先提供选项和推荐，非依赖工作继续推进。
- B0 远程部署、凭据、权限或资源变更必须单独获得用户授权。


## 正式 Worker 本地开发

工作目录：`crates/task-worker`

- Rust 工具链不可用的环境可提交 `.rustfmt-patches/*.patch` + `commit-message.txt`；受限的 Rustfmt handoff 工作流只接受 `crates/**/*.rs`，在 GitHub Actions 中运行 Rustfmt 后才 amend 为正式 Rust commit，并手动派发 Product Core/Worker 验收。

```bash
npm ci
npm run build
npm run db:migrate:local
npm run db:migrations:list:local
npm run dev
```

- D1 migrations：`crates/task-worker/migrations/` 下全部 30 个 `.sql` 文件按 Wrangler ledger 实际顺序执行（版本前缀 `0001`–`0029`，其中 `0007` 有两个独立迁移）。最新迁移为 `0029_delegation_audit_triggers.sql`。锁文件已提交，使用 `npm ci` 保持依赖可复现。不要只手动应用前三项。
- `wrangler.jsonc` 关闭 workers.dev 与 preview URL；以上命令只操作本地 Worker 和本地 D1。
- 不要使用 `--remote`，除非已获得针对具体迁移/部署的单次明确授权。


## 文档静态检查

在仓库根目录执行：

```bash
python3 scripts/check-docs.py
```

脚本动态检查 README.md 与 docs/*.md 下全部 Markdown 文档的本地链接和 fenced code block；Product Worker CI 的 `Validate core Markdown documentation` 步骤会自动执行。此检查不替代实际操作演练。


## 真实业务数据统计复算

- 复算协议：`docs/ANALYTICS-REAL-DATA-RECALCULATION.md`。
- 仅接受经批准的匿名化样本；不导出姓名、邮箱、任务正文、密码哈希、Session Token 或 Secret。
- 真实数据复算与远程 D1/生产容量验收是两项独立工作；不得将合成 fixture 结果冒充真实业务结论。


## 真实统计样本校验

- 样本字段与复算规则：`docs/ANALYTICS-REAL-DATA-RECALCULATION.md`。
- 匿名样本目录可用 `python3 scripts/validate_analytics_sample.py <sample-directory>` 做严格列名、伪名、UTC 时间戳、枚举和关联完整性校验；不输出样本行值。
