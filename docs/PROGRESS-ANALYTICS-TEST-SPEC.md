# TeamWork 进度统计独立测试 Spec

> 版本：0.1.0
> 日期：2026-12-17
> 状态：待评审冻结
> 依据：`docs/PROGRESS-ANALYTICS-SPEC.md`

## 1. 数据集

测试至少包含：
- T1、T2 两个团队。
- P1（T1 主团队）、P2（跨团队协作）。
- 用户 A、B 属于 T1；用户 C 属于 T2；用户 D 同时属于 T1/T2，但直属上级只有一个。
- 任务覆盖 todo、in_progress、blocked、review、done、cancelled、archived。
- 任务覆盖有/无 original_due_date、有/无 estimate_minutes、首次完成后重新打开再完成。

所有时间固定，禁止依赖测试运行当天的系统时间。

## 2. 当前状态统计

1. 每种状态数量与 tasks 当前状态一致。
2. review 不得计入 done。
3. cancelled 单独展示，不进入正常完成率分母。
4. archived 不进入默认工作量统计。
5. 无任务项目的完成比例返回 null/空状态，不返回 0%。
6. 当前逾期只统计 due_date 早于业务时区当前日期且状态不是 done/cancelled。
7. due_date 等于业务时区当天时不算逾期。

## 3. 新增与完成趋势

1. task.created 按事件时间计入对应日期/周/月。
2. 修改任务 updated_at 不改变历史新增时间。
3. 首次进入 done 产生唯一 task.completed_first。
4. 重新打开后再次进入 done 产生 task.completed_again，不覆盖首次完成事件。
5. 首次完成量按 task.completed_first 统计；重复完成量按 task.completed_again 统计。
6. 当前 done 数量按 tasks.status 统计，与历史完成次数区分。
7. 取消任务不计入正常完成量。
8. 跨业务时区日/月边界按转换后的 UTC 窗口正确归属。

## 4. 按时完成率

1. original_due_date 为空的任务不进入分母。
2. 首次完成时间早于截止日业务时区日末 -> 按时。
3. 首次完成时间恰好等于截止日业务时区日末 -> 按时。
4. 首次完成时间晚于截止日业务时区日末 -> 逾期完成。
5. 重新打开后重复完成不改变首次按时结果。
6. 统计周期内没有符合分母的任务 -> null/无样本状态。
7. cancelled 任务不进入分子或分母。

## 5. 阻塞时长

1. blocked 事件与后续 unblocked 事件按 task_id 配对。
2. 一个任务多次阻塞时，各区间累计。
3. 统计截止时仍 blocked，区间结束时间取统计截止时刻。
4. unblocked 早于 blocked、重复 unblocked、缺少任务 ID、重复 blocked、事件乱序、混入其他任务事件或截止时间早于最后事件等异常数据标记数据质量问题。
5. 时间差按 UTC Unix 毫秒计算，服务层转换为秒/分钟，不受服务器本地时区影响。
6. 多次 blocked/unblocked 区间累计；统计截止时仍 blocked 的区间延伸到 cutoff。

## 6. 工时加权进度

1. 所有有效任务均有 estimate_minutes 时，按工时加权。
2. estimate_minutes 缺失时，显示覆盖率并标记部分估算。
3. estimate_minutes 为 0/负数时数据写入应被拒绝。
4. 所有任务均无工时估算时，加权进度返回 null；任务数进度仍可显示。
5. cancelled 任务不进入有效任务工时分母。
6. done 任务进度为 100；blocked 任务保留阻塞前进度。
7. 浮点计算的舍入规则统一，避免不同 API/页面显示不一致。

## 7. 资源范围与查询隔离

1. T1 团队负责人不能查询 T2 独立任务统计。
2. D 属于 T1/T2 时，仅按当前授权 scope 返回数据。
3. P2 跨团队项目成员不能借项目身份读取无授权团队的非项目任务。
4. 所有统计 SQL 在数据库查询层应用 scope。
5. 用户不能通过篡改 team_id/project_id 参数扩大统计范围。

## 8. 性能与边界

- 固定数据集下统计结果可重复。
- 空结果、单条记录、大批量分页边界正确。
- 日期边界覆盖闰年、跨月、跨年和适用的夏令时变化。
- 趋势查询限制最大时间范围，避免全表无界扫描。
- 查询计划验证常用过滤条件命中预期索引。
