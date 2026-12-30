# 2026-12-31 Cloudflare D1 容量复测一次性触发标记

用户于 2026-12-30 明确授权本轮 Cloudflare D1 生产 Schema 初始化与合成容量测量。本标记用于在每日 Free rows-read 配额重置后完成剩余远程测量。

## 单次执行范围

- 目标 workflow：`.github/workflows/d1-remote-capacity.yml`。
- 唯一定时窗口：2026-12-31 00:05 UTC（北京时间 2026-12-31 08:05，UTC+8），在 D1 每日额度 00:00 UTC 重置后留出 5 分钟。
- 只检查已迁移的 `teamwork-production` migration ledger；容量测试仅使用本次 Run ID + Attempt 独立临时数据库。
- 注入合成数据；每虚拟用户每档只执行一条查询；混合 task_list / personal_metrics / team_metrics，负载档 20、50、100；总读取预算硬限制 4,200,000 rows。
- 临时容量库只在确认由本次 Run 创建后才删除；生产 D1 不注入合成业务数据、不删除/覆盖现有数据。
- 不部署 Worker、不打开 workers.dev / Preview / 自定义域名、不连接真实员工数据、不执行生产备份/恢复。
- 若 GitHub Schedule 事件延迟到 2026-12-31 以外，Job 日期条件不放行；若 quota guard 发现未到重置时间，立即终止且不执行任何 D1 API 查询。

## 授权与触发

- 本文件只代表当前会话已授权的这一次 D1 容量复测；不扩展到 Worker 部署、公网访问或生产灾备。
- 普通 push 不触发 D1；手动 workflow_dispatch 仍受 quota guard 约束。
- schedule 仅配置为每年 12 月 31 日 00:05 UTC，但 Job 条件只允许 2026-12-31，其他年份自动跳过，不进行远程 D1 操作。


## 2026-12-30 安全边界收紧：生产 D1 只读

- 本轮容量复测不创建、不迁移、不写入、不删除 production D1。Provision 只从数据库列表读取既有 teamwork-production，再只读查询 sqlite_schema 和 d1_migrations.name，并与仓库 migrations 文件名逐项比较。
- 如果 production DB 不存在、ledger 缺失、存在 pending/unknown migrations 或只读查询失败，均只写入诊断报告并继续隔离容量测试；不得自动创建 production DB 或应用任何 production migration。
- 仅本次 Run ID + Attempt 唯一容量库允许创建、迁移、写入合成数据和自动删除。

## 2026-12-30 最终安全边界

- production D1 仅只读核对 sqlite_schema 与 d1_migrations.name；即使发现 pending/unknown migration 也只报告，不自动创建或迁移生产库。
- 只有 Run ID + Attempt 唯一的临时容量库允许应用 30 个本地 migration 文件、写入合成数据并在完成后删除。
- 手动 workflow_dispatch 需要 main 分支并将 confirm_capacity_test 显式设为 true（默认 false）；定时触发仍仅 2026-12-31 00:05 UTC 放行。
