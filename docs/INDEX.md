# TeamWork 文档索引

## 总体设计与执行

- [总体系统设计](TEAMWORK-SYSTEM-DESIGN.md)
- [完整产品开发计划](PRODUCT-DEVELOPMENT-PLAN.md)
- [详细执行计划](EXECUTION-PLAN.md)
- [当前执行状态](PHASE-0-CURRENT-STATUS.md)
- [待决事项与卡点](EXECUTION-BLOCKERS.md)
- [架构决策记录](DECISIONS.md)

## 账号、认证与组织

- [账号管理设计](ACCOUNT-MANAGEMENT-DESIGN.md)
- [账号管理独立测试 Spec](ACCOUNT-MANAGEMENT-TEST-SPEC.md)
- [账号/RBAC D1 Schema 草案](ACCOUNT-D1-SCHEMA-DRAFT.md)
- [认证 KDF 验证计划](PHASE-0-AUTHENTICATION-POC.md)
- [认证与 Session 测试 Spec](AUTHENTICATION-TEST-SPEC.md)
- [KDF Workers 远程验证 Runbook](AUTH-KDF-WORKERS-RUNBOOK.md)

## 任务、项目与通知

- [任务/项目领域 Spec](TASK-PROJECT-DOMAIN-SPEC.md)
- [任务/项目 D1 Schema](TASK-PROJECT-D1-SCHEMA.md)
- [进度统计 Spec](PROGRESS-ANALYTICS-SPEC.md)
- [进度统计独立测试 Spec](PROGRESS-ANALYTICS-TEST-SPEC.md)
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
