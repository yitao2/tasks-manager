#!/usr/bin/env bash
set -euo pipefail

# Topcoat adapter forwards arguments after "--" to worker-build's Cargo invocation.
# Enable only the feature-gated local Session/password-change failure-injection routes.
if [[ "${1:-}" == "--version" || "${1:-}" == "--help" ]]; then
  exec worker-build "$@"
fi

exec worker-build "$@" --features poc-session-tests,poc-password-change-tests
