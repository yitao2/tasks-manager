#!/usr/bin/env bash
set -euo pipefail

# 使用 stub npx/curl 验证请求矩阵和清理流程；绝不连接 Cloudflare。
script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT

work_dir="$tmp_dir/work"
runner_temp="$tmp_dir/runner-temp"
fake_bin="$tmp_dir/fake-bin"
mkdir -p "$work_dir/scripts" "$runner_temp" "$fake_bin"

cp "$script_dir/apply-benchmark-worker-name.mjs" "$work_dir/scripts/"
cp "$script_dir/run-remote-kdf-benchmark.sh" "$work_dir/scripts/"

cat > "$runner_temp/auth-benchmark-wrangler.base.toml" <<'TOML'
name = "teamwork-auth-benchmark"
main = "build/worker/shim.mjs"
compatibility_date = "2026-12-28"
workers_dev = false
preview_urls = false
TOML

cat > "$fake_bin/npx" <<'NPX'
#!/usr/bin/env bash
set -euo pipefail
expected="wrangler dev --remote --ip 127.0.0.1 --port 8787"
if [[ "$*" != "$expected" ]]; then
  echo "unexpected npx invocation" >&2
  exit 2
fi
printf '%s\n' "$*" >> "$NPX_TRACE"
printf '%s\n' "$BASHPID" >> "$NPX_PID_TRACE"
exec sleep 300
NPX

cat > "$fake_bin/curl" <<'CURL'
#!/usr/bin/env bash
set -euo pipefail
output_file=""
url=""
while (($#)); do
  case "$1" in
    --output)
      output_file="$2"
      shift 2
      ;;
    http://127.0.0.1:8787/bench/*)
      url="$1"
      shift
      ;;
    *)
      shift
      ;;
  esac
done

[[ -n "$output_file" && -n "$url" ]]
case "$url" in
  http://127.0.0.1:8787/bench/argon2id|http://127.0.0.1:8787/bench/pbkdf2-webcrypto) ;;
  *)
    echo "unexpected benchmark URL: $url" >&2
    exit 3
    ;;
esac

printf '%s\n' "$url" >> "$CURL_TRACE"
if [[ "${FAKE_CURL_STATUS:-200}" != "200" ]]; then
  printf 'synthetic failure\n' > "$output_file"
  printf '%s' "$FAKE_CURL_STATUS"
  exit 0
fi
printf 'ok, output_bytes=32, wall_time_ms=1\n' > "$output_file"
printf '200'
CURL

chmod +x "$fake_bin/npx" "$fake_bin/curl"

(
  cd "$work_dir"
  PATH="$fake_bin:$PATH" \
  RUNNER_TEMP="$runner_temp" \
  BENCHMARK_RUN_ID="424242" \
  BENCHMARK_RUN_ATTEMPT="2" \
  CURL_TRACE="$tmp_dir/curl-trace.log" \
  NPX_TRACE="$tmp_dir/npx-trace.log" \
  NPX_PID_TRACE="$tmp_dir/success-pids.log" \
  bash "$work_dir/scripts/run-remote-kdf-benchmark.sh"
)

request_count="$(wc -l < "$tmp_dir/curl-trace.log")"
argon2_count="$(grep -c '/bench/argon2id$' "$tmp_dir/curl-trace.log")"
pbkdf2_count="$(grep -c '/bench/pbkdf2-webcrypto$' "$tmp_dir/curl-trace.log")"
remote_sessions="$(wc -l < "$tmp_dir/npx-trace.log")"

test "$request_count" -eq 1082
test "$argon2_count" -eq 541
test "$pbkdf2_count" -eq 541
test "$remote_sessions" -eq 2
grep -q '^expected_requests_per_algorithm=541$' "$runner_temp/auth-benchmark-report.txt"
grep -q '^expected_total_requests=1082$' "$runner_temp/auth-benchmark-report.txt"
grep -q '^name = "teamwork-auth-benchmark-424242-2-pbkdf2-webcrypto"$' "$work_dir/wrangler.toml"
grep -q '^workers_dev = false$' "$work_dir/wrangler.toml"
grep -q '^preview_urls = false$' "$work_dir/wrangler.toml"

while IFS= read -r pid; do
  if kill -0 "$pid" 2>/dev/null; then
    echo "successful benchmark left a Wrangler process running: $pid" >&2
    exit 1
  fi
done < "$tmp_dir/success-pids.log"

echo "KDF Remote Dev harness success-path simulation passed: 1082 requests, 2 synthetic sessions."

# 注入 HTTP 503，验证失败关闭并清理本地 Wrangler 进程组；不会调用 Cloudflare。
failure_work_dir="$tmp_dir/failure-work"
failure_runner_temp="$tmp_dir/failure-runner-temp"
mkdir -p "$failure_work_dir/scripts" "$failure_runner_temp"
cp "$script_dir/apply-benchmark-worker-name.mjs" "$failure_work_dir/scripts/"
cp "$script_dir/run-remote-kdf-benchmark.sh" "$failure_work_dir/scripts/"
cp "$runner_temp/auth-benchmark-wrangler.base.toml" "$failure_runner_temp/auth-benchmark-wrangler.base.toml"

set +e
(
  cd "$failure_work_dir"
  PATH="$fake_bin:$PATH" \
  RUNNER_TEMP="$failure_runner_temp" \
  BENCHMARK_RUN_ID="424243" \
  BENCHMARK_RUN_ATTEMPT="3" \
  CURL_TRACE="$tmp_dir/failure-curl-trace.log" \
  NPX_TRACE="$tmp_dir/failure-npx-trace.log" \
  NPX_PID_TRACE="$tmp_dir/failure-pids.log" \
  FAKE_CURL_STATUS="503" \
  bash "$failure_work_dir/scripts/run-remote-kdf-benchmark.sh"
) > "$tmp_dir/failure-run.log" 2>&1
failure_status=$?
set -e

test "$failure_status" -ne 0
grep -q "Remote Dev 已响应，但冷请求状态码或响应体不正确" "$tmp_dir/failure-run.log"
test "$(wc -l < "$tmp_dir/failure-pids.log")" -eq 1
failure_pid="$(cat "$tmp_dir/failure-pids.log")"
if kill -0 "$failure_pid" 2>/dev/null; then
  echo "failed benchmark left a Wrangler process running: $failure_pid" >&2
  exit 1
fi

echo "KDF Remote Dev failure-path simulation passed: HTTP 503 failed closed and the local Wrangler process was reaped; 0 Cloudflare calls."

