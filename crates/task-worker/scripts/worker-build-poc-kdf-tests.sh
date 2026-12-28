#!/usr/bin/env bash
set -euo pipefail

# Topcoat adapter 将 -- 后的参数转交给 worker-build；仅隔离 smoke 构建启用该 feature。
if [[ "\${1:-}" == "--version" || "\${1:-}" == "--help" ]]; then
  exec worker-build "$@"
fi

exec worker-build "$@" --features poc-kdf-tests
