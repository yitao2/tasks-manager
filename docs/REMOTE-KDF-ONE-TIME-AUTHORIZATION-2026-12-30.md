# 2026-12-30 Cloudflare Remote KDF 一次性授权标记

用户于 2026-12-30 明确确认新 Cloudflare Remote KDF Token 已配置、workers.dev 账户子域名已确认，并要求本轮持续执行 KDF 与 D1 并行验收。本文件只为本轮 Remote Dev 合成 KDF 测量提供一次性 CI 触发标记。

## 执行范围
- 仅运行 `teamwork-poc.yml` 的 `remote-auth-benchmark` Job。
- 只测量合成固定输入下的 Argon2id 与 PBKDF2-HMAC-SHA256；临时 Worker 名称按 GitHub Run ID + Attempt 隔离。
- 只建立临时 Wrangler Remote Dev Preview；不绑定生产 D1/KV/R2，不上传 Worker 版本、不执行部署、不配置自定义域名或 Route。
- 不读取或写入真实员工凭据、账号、任务或业务数据；不修改 `WorkerKdfGate`，不启用真实密码登录。
- 任何 HTTP 503、样本缺失或 CPU/Memory 超限均保持 fail closed；脚本完成剩余采样并尝试收集 Analytics。
- 运行结束后依 Runbook 清理临时资源，撤销一次性 Token 并删除 GitHub Secret。

## 触发限制
- 仅本文件 push 到 main 且 commit message 包含 `[remote-kdf-once]` 时触发本轮 Remote KDF。
- 普通 push、D1 workflow 变更和产品代码提交不会触发远程 KDF。
- 原有 `workflow_dispatch` 入口保留。
- `deploy-phase0` 仍要求 `workflow_dispatch` + `confirm_deploy=true`；本次 push 不可能触发部署。


本轮执行标记已在 2026-12-30 写入 main；仅对应下一次带 `[remote-kdf-once]` 的 main push，运行结束后立即关闭临时权限并清理 Secret。
