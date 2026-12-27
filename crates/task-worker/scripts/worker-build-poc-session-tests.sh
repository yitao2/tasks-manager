#!/usr/bin/env bash
set -euo pipefail

# Topcoat adapter forwards arguments after "--" to worker-build's Cargo invocation.
# The feature is enabled only for this isolated smoke build.
if [[ "${1:-}" == "--version" || "${1:-}" == "--help" ]]; then
  exec worker-build "$@"
fi

exec worker-build "$@" --features poc-session-tests
