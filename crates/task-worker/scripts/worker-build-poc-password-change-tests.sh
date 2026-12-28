#!/usr/bin/env bash
set -euo pipefail

# Only this isolated local smoke build enables the password-change D1 Batch test route.
if [[ "${1:-}" == "--version" || "${1:-}" == "--help" ]]; then
  exec worker-build "$@"
fi

exec worker-build "$@" --features poc-password-change-tests
