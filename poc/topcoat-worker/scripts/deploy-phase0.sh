#!/usr/bin/env bash
set -euo pipefail

# 先部署隔离的 Phase 0 Worker。Wrangler 会按 env.phase0 配置自动创建专用 D1。
npx wrangler deploy --env phase0

# 数据库创建后再应用迁移；此环境只允许写入合成验证数据。
npx wrangler d1 migrations apply teamwork-phase0-poc --remote --env phase0

echo "Phase 0 Worker 部署及远程 D1 迁移完成。"
