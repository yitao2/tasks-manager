#!/usr/bin/env bash
set -euo pipefail

# Workers Builds 的 Build 与 Deploy 命令运行于不同 shell；显式恢复 rustup PATH。
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"

if [[ "${TEAMWORK_REMOTE_DEPLOY_APPROVED:-}" != "YES" ]]; then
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
if (!d1 || !/^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i.test(d1.database_id ?? "")) {
  throw new Error("phase0 必须配置有效的 teamwork-phase0-poc D1 database_id，拒绝部署。");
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

# D1 必须已由用户在 Dashboard 创建；先验证远程数据库并应用 migrations。
# 任何数据库检查或迁移失败都会中止脚本，不会发布 Worker。
npx wrangler d1 info teamwork-phase0-poc --env phase0
npx wrangler d1 migrations apply teamwork-phase0-poc --remote --env phase0 --force

# 迁移成功后才部署，避免新 Worker 先于 schema 更新。
npx wrangler deploy --env phase0

echo "Phase 0 远程 D1 迁移及 Worker 部署完成。"
