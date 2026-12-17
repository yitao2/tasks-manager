#!/usr/bin/env bash
set -euo pipefail

readonly CONFIG_FILE="wrangler.jsonc"
readonly PLACEHOLDER="SET_AFTER_CREATING_PHASE0_D1"

if ! grep -Fq "\"database_id\": \"$PLACEHOLDER\"" "$CONFIG_FILE"; then
  echo "检查 Phase 0 D1 database_id 配置。"
else
  echo "错误：请先在 Cloudflare Dashboard 创建 teamwork-phase0-poc D1，"
  echo "再将 Cloudflare 返回的 database_id 写入 $CONFIG_FILE 的 env.phase0.d1_databases[0]。"
  exit 1
fi

# 先应用迁移，确保 Worker 发布前数据库结构已经就绪。
npx wrangler d1 migrations apply teamwork-phase0-poc --remote --env phase0

# 只有迁移成功后才发布 Worker，避免发布后短暂出现缺表状态。
npx wrangler deploy --env phase0

echo "Phase 0 远程 D1 迁移及 Worker 部署完成。"
