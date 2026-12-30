# KDF #129 Cloudflare Analytics 单次只读复核

本标记仅用于补取已授权 KDF 合成测试 Run `52676195741` / Attempt `1` 的 Analytics 指标，不启动新的 Worker，不重放密码派生请求。

- 只读调用 Cloudflare Workers Analytics GraphQL。
- 对两个精确临时 Worker 名称分别查询 `isPreview: 1` 和不带 Preview 过滤器的结果，排查本次 Preview 指标为空的原因。
- 查询时间窗固定为 `2026-12-30T04:20:00Z` 至 `2026-12-30T04:35:00Z`。
- 结果仅保留本次 Run ID / Attempt 对应的精确 Worker 名称、status、requests/errors、CPU/wall-time quantiles、memory P999 和 previewSlug；不输出账户内其他 Worker 名称。
- 不创建、更新或删除 Worker；不访问 D1/KV/R2；不执行部署；不重放 KDF 请求。
- 使用现有 `CLOUDFLARE_REMOTE_TEST_API_TOKEN` 中的 Account Analytics:Read 权限。若 Secret 已不存在，Job 在本地参数检查处失败，不会执行 Cloudflare API 请求。
- 此次只读复核结束后，再执行本轮 KDF Token 撤销和 GitHub Secret 清理。

本次工作流只由上述唯一 marker 文件的路径过滤器触发，不使用 commit-message 条件，也不扩大远程操作范围。
