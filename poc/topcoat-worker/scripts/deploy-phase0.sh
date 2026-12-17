#!/usr/bin/env bash
set -euo pipefail

if [[ "\${TEAMWORK_REMOTE_DEPLOY_APPROVED:-}" != "YES" ]]; then
  echo "拒绝远程部署：需要在 Cloudflare Builds 中显式设置 TEAMWORK_REMOTE_DEPLOY_APPROVED=YES。"
  exit 64
fi

node --input-type=module <<'NODE'
import fs from "node:fs";

const config = JSON.parse(fs.readFileSync("wrangler.jsonc", "utf8"));
const phase0 = config.env?.phase0;

if (!phase0 || phase0.name !== "teamwork-topcoat-poc-phase0") {
  throw new Error("phase0 Worker 名称或环境配置不匹配，拒绝部署。");
}

const d1 = phase0.d1_databases?.find(
  (binding) =>
    binding.binding === "DB" &&
    binding.database_name === "teamwork-phase0-poc"
);
if (!d1) {
  throw new Error("phase0 必须绑定专用 D1 teamwork-phase0-poc，拒绝部署。");
}

const workersDev = phase0.workers_dev ?? true;
const previewUrls = phase0.preview_urls ?? workersDev;
if (
  (workersDev || previewUrls) &&
  process.env.TEAMWORK_ACCESS_PROTECTION_CONFIRMED !== "YES"
) {
  throw new Error(
    "拒绝公开 Worker：启用 workers.dev/Preview URL 前，必须先在 Cloudflare Dashboard 启用 Worker-level Access，并设置 TEAMWORK_ACCESS_PROTECTION_CONFIRMED=YES。"
  );
}
NODE

# 若远程 D1 已存在，先迁移再发布新代码，避免新 Worker 先于 schema 更新。
# 首次部署时 D1 尚不存在；Wrangler 4.142.0 会在 deploy 时按 database_name 自动创建。
if npx wrangler d1 info teamwork-phase0-poc --env phase0 >/dev/null 2>&1; then
  npx wrangler d1 migrations apply teamwork-phase0-poc --remote --env phase0
  npx wrangler deploy --env phase0
else
  # 初次部署必须保持 workers_dev=false、preview_urls=false，不创建公开访问入口。
  npx wrangler deploy --env phase0
  npx wrangler d1 migrations apply teamwork-phase0-poc --remote --env phase0
fi

echo "Phase 0 Worker 部署及远程 D1 迁移完成。"
