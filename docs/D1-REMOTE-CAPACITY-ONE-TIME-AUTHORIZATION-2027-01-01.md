# 2027-01-01 Cloudflare D1 容量复测一次性触发标记

本次 D1 容量复测沿用用户已给出的范围条件：先核对 D1 免费日额度，不触碰生产业务数据，在额度安全时继续重新测试。2026-12-31 只读预检 Run #52913949469 因账户写入用量超过准入门槛而拒绝后续步骤，本次没有创建容量库或写入。

## 单次执行范围

- 目标 workflow：`.github/workflows/d1-remote-capacity.yml`。
- 唯一定时窗口：2027-01-01 00:15 UTC（北京时间 2027-01-01 08:15），D1 UTC 日额度重置 15 分钟后执行。
- 先读取当天账户级 D1 Insights 用量，排除最近 5 分钟未完整摄取的窗口；API 失败、窗口不完整、达到结果上限或 observed rows_read 超过 250,000 / rows_written 超过 5,000 时 fail closed。
- 只有预检通过才创建 Run ID + Attempt 唯一临时 D1、应用 migrations、写入合成数据并测量 20/50/100 虚拟用户档；SQL rows_read 测试硬预算 2,500,000，另留 500,000 rows 处理遥测延迟/并发活动和 250,000 rows 处理临时库准备。
- 生产 `teamwork-production` 只读核对 migration ledger；不应用生产 migration、不注入生产业务数据、不删除生产库。
- 无论容量测试通过或失败，均清理且验证仅本次创建的临时容量库。
- 不部署 Worker、不创建 route/公开 URL、不设置 Secret、不进行生产备份/恢复。

## 授权边界

- 该次执行只在 2027-01-01 日期窗口运行。schedule 延迟至其他 UTC 日期时 job 自动跳过。
- 若额度预检失败，Run 仅归档只读报告，不创建 D1、不运行 migrations、不写入合成数据。
- 普通 push 不会启动 D1 工作流；本文件变更不会通过 commit message 触发远程容量运行。
- 该范围不扩展为生产 Worker 部署、生产 D1 写入、生产 Secret 修改、入口开放或 M5 验收。
