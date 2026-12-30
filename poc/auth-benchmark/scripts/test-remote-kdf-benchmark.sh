#!/usr/bin/env bash
set -euo pipefail
# 独立本地 stub harness：不连接 Cloudflare，验证 541 请求矩阵和失败进程清理。
script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
work="$tmp/work"; temp="$tmp/temp"; bin="$tmp/bin"; mkdir -p "$work/scripts" "$temp" "$bin"
cp "$script_dir/apply-benchmark-worker-name.mjs" "$script_dir/run-remote-kdf-benchmark.sh" "$script_dir/sanitize-wrangler-log.mjs" "$work/scripts/"
printf '%s\n' 'name = "teamwork-auth-benchmark"' 'main = "build/worker/shim.mjs"' 'compatibility_date = "2026-12-28"' 'workers_dev = false' 'preview_urls = false' '[previews.observability]' 'enabled = true' > "$temp/auth-benchmark-wrangler.base.toml"
cat > "$bin/npx" <<'NPX'
#!/usr/bin/env bash
echo "$BASHPID" >> "$NPX_PID_TRACE"
if [[ "${FAKE_EXIT:-}" == yes ]]; then
  sleep 300 &
  echo "$!" >> "$DESCENDANT_PID_TRACE"
  echo "startup Bearer test-secret https://temporary.workers.dev"
  exit 37
fi
exec sleep 300
NPX
cat > "$bin/curl" <<'CURL'
#!/usr/bin/env bash
out=""; url=""
while (($#)); do case "$1" in --output) out="$2"; shift 2 ;; http://127.0.0.1:8787/bench/*) url="$1"; shift ;; *) shift ;; esac; done
echo "$url" >> "$TRACE"
algorithm="${url##*/}"
if [[ "${FAKE_PBKDF2_ITERATION_CAP:-}" == yes ]]; then
  echo "PBKDF2 JsValue(NotSupportedError: Pbkdf2 failed: iteration counts above 100000 are not supported (requested 600000)." > "$out"
  printf '500'
  exit 0
fi
if [[ "${FAKE_HTTP:-200}" != 200 ]]; then echo bad > "$out"; printf '%s' "$FAKE_HTTP"; exit 0; fi
if [[ "${FAKE_HTTP_AFTER_COLD:-}" == 503 ]]; then
  if ! mkdir "$TRACE.$algorithm.cold" 2>/dev/null; then
    echo overloaded > "$out"; printf 503; exit 0
  fi
fi
if [[ "${FAKE_EXIT:-}" == yes ]]; then echo bad > "$out"; printf 000; exit 0; fi
echo 'ok, iterations=60000, output_bytes=32, wall_time_ms=1' > "$out"; printf 200
CURL
chmod +x "$bin/npx" "$bin/curl"
(
 cd "$work"; PATH="$bin:$PATH" RUNNER_TEMP="$temp" BENCHMARK_RUN_ID=4242 BENCHMARK_RUN_ATTEMPT=1 NPX_PID_TRACE="$tmp/pids" TRACE="$tmp/trace" bash scripts/run-remote-kdf-benchmark.sh
)
test "$(wc -l < "$tmp/trace")" -eq 541
for f in "$temp"/wrangler-*.status; do grep -q session_stopped=true "$f"; done
while read -r pid; do kill -0 "$pid" 2>/dev/null && exit 1 || true; done < "$tmp/pids"
echo "Remote KDF 541-request success harness passed."

# Failure injection: HTTP 503 must fail closed and clean the session.
run_failure() {
  local label="$1"; shift
  local dir="$tmp/$label"; mkdir -p "$dir"
  cp "$temp/auth-benchmark-wrangler.base.toml" "$dir/auth-benchmark-wrangler.base.toml"
  set +e
  (cd "$work"; PATH="$bin:$PATH" RUNNER_TEMP="$dir" BENCHMARK_RUN_ID=4243 BENCHMARK_RUN_ATTEMPT=1 \
    NPX_PID_TRACE="$tmp/$label-pids" TRACE="$tmp/$label-trace" DESCENDANT_PID_TRACE="$tmp/$label-descendants" env "$@" bash scripts/run-remote-kdf-benchmark.sh) > "$tmp/$label-output" 2>&1
  local rc=$?; set -e
  test "$rc" -ne 0
  echo "$dir"
}
failure_dir="$(run_failure http503 FAKE_HTTP=503)"
grep -q '冷请求状态码或响应体不正确' "$tmp/http503-output" || { echo "HTTP 503 harness: missing cold-failure message"; cat "$tmp/http503-output"; exit 1; }
grep -q 'cold_request=failed http=503 response_excerpt=bad' "$tmp/http503-output" || { echo "HTTP 503 harness: missing HTTP/body report"; cat "$tmp/http503-output"; exit 1; }
grep -q session_stopped=true "$failure_dir/wrangler-pbkdf2-webcrypto.status" || { echo "HTTP 503 harness: session stop status missing"; cat "$failure_dir/wrangler-pbkdf2-webcrypto.status"; exit 1; }
while read -r pid; do if kill -0 "$pid" 2>/dev/null; then echo "HTTP 503 harness: process remains pid=$pid"; ps -o pid,ppid,pgid,stat,cmd -p "$pid" || true; cat "$failure_dir/wrangler-pbkdf2-webcrypto.status"; exit 1; fi; done < "$tmp/http503-pids"
echo "Remote KDF harness: HTTP 503 failure cleanup passed."

# Hosted Workers rejects PBKDF2 iteration counts greater than 100,000.
cap_dir="$(run_failure workers-iteration-cap FAKE_PBKDF2_ITERATION_CAP=yes)"
grep -q 'failure_class=workers_pbkdf2_iteration_cap' "$cap_dir/auth-benchmark-report.txt"
grep -q 'maximum_supported_iterations=100000' "$cap_dir/auth-benchmark-report.txt"
grep -q 'configured_iterations=60000' "$cap_dir/auth-benchmark-report.txt"
grep -q 'requested_iterations=600000' "$cap_dir/auth-benchmark-report.txt"
grep -q 'warm_matrix=not_started' "$cap_dir/auth-benchmark-report.txt"
test "$(wc -l < "$tmp/workers-iteration-cap-trace")" -eq 1
grep -q 'iteration counts above 100000 are not supported' "$tmp/workers-iteration-cap-output"
grep -q session_stopped=true "$cap_dir/wrangler-pbkdf2-webcrypto.status"
while read -r pid; do kill -0 "$pid" 2>/dev/null && { echo "PBKDF2 iteration-cap failure leaked process"; exit 1; } || true; done < "$tmp/workers-iteration-cap-pids"
echo "Remote KDF harness: 100k iteration-cap diagnostic passed."

# Warm-wave HTTP 503 must be recorded without truncating the other concurrency tiers or algorithm.
warm_failure_dir="$tmp/warm-http503"; mkdir -p "$warm_failure_dir"
cp "$temp/auth-benchmark-wrangler.base.toml" "$warm_failure_dir/auth-benchmark-wrangler.base.toml"
set +e
(cd "$work"; PATH="$bin:$PATH" RUNNER_TEMP="$warm_failure_dir" BENCHMARK_RUN_ID=4245 BENCHMARK_RUN_ATTEMPT=1 \
 NPX_PID_TRACE="$tmp/warm-pids" TRACE="$tmp/warm-trace" FAKE_HTTP_AFTER_COLD=503 \
 bash scripts/run-remote-kdf-benchmark.sh) > "$tmp/warm-output" 2>&1
warm_rc=$?; set -e
test "$warm_rc" -ne 0
test "$(wc -l < "$tmp/warm-trace")" -eq 541
grep -q 'actual_total_requests=541' "$warm_failure_dir/auth-benchmark-report.txt"
grep -q 'failed_requests=540' "$warm_failure_dir/auth-benchmark-report.txt"
grep -q 'algorithm=pbkdf2-webcrypto requests=541 failures=540 remote_session_stopped=true' "$warm_failure_dir/auth-benchmark-report.txt"
for f in "$warm_failure_dir"/wrangler-*.status; do grep -q session_stopped=true "$f"; done
while read -r pid; do kill -0 "$pid" 2>/dev/null && { echo "warm HTTP 503 leaked process"; exit 1; } || true; done < "$tmp/warm-pids"
echo "Remote KDF harness: warm-wave HTTP 503 accounting passed."

# Early Wrangler exit must preserve exit code and sanitize URL/token material.
crash_dir="$(run_failure crash FAKE_EXIT=yes CLOUDFLARE_API_TOKEN=test-secret CLOUDFLARE_ACCOUNT_ID=account-secret)"
grep -q 'exit_code=37' "$tmp/crash-output"
grep -q '\[REDACTED\]' "$tmp/crash-output"
! grep -q 'test-secret\|account-secret\|temporary.workers.dev' "$tmp/crash-output"
grep -q 'startup_exit_code=37' "$crash_dir/wrangler-pbkdf2-webcrypto.status"
while read -r pid; do
  for _ in $(seq 1 20); do
    state="$(ps -o stat= -p "$pid" 2>/dev/null | tr -d ' ' || true)"
    [[ -z "$state" || "$state" == Z* ]] && break
    sleep 0.1
  done
  state="$(ps -o stat= -p "$pid" 2>/dev/null | tr -d ' ' || true)"
  [[ -z "$state" || "$state" == Z* ]] || { echo "orphaned Wrangler descendant remains: $pid"; exit 1; }
done < "$tmp/crash-descendants"
echo "Remote KDF harness: Wrangler exit/redaction/process cleanup passed."

# Startup timeout must leave an explicit status and reap the process group.
timeout_dir="$tmp/timeout"; mkdir -p "$timeout_dir"
cp "$temp/auth-benchmark-wrangler.base.toml" "$timeout_dir/auth-benchmark-wrangler.base.toml"
set +e
(cd "$work"; PATH="$bin:$PATH" RUNNER_TEMP="$timeout_dir" BENCHMARK_RUN_ID=4244 BENCHMARK_RUN_ATTEMPT=1 \
 NPX_PID_TRACE="$tmp/timeout-pids" TRACE="$tmp/timeout-trace" FAKE_HTTP=000 \
 REMOTE_READY_ATTEMPTS=2 REMOTE_READY_INTERVAL_SECONDS=0.1 bash scripts/run-remote-kdf-benchmark.sh) > "$tmp/timeout-output" 2>&1
timeout_rc=$?; set -e
test "$timeout_rc" -ne 0
grep -q 'startup=timeout' "$timeout_dir/wrangler-pbkdf2-webcrypto.status"
grep -q session_stopped=true "$timeout_dir/wrangler-pbkdf2-webcrypto.status"
while read -r pid; do kill -0 "$pid" 2>/dev/null && { echo "timeout leaked process"; exit 1; } || true; done < "$tmp/timeout-pids"
echo "Remote KDF harness: startup timeout cleanup passed."
echo "Remote KDF failure harness passed: HTTP 503, PBKDF2 100k iteration cap, Wrangler exit 37, timeout, redaction and process cleanup."
