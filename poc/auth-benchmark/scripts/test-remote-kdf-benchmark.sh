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

printf 'ok, output_bytes=32, wall_time_ms=1\n' > "$output_file"
printf '%s\n' "$url" >> "$CURL_TRACE"
printf '200'
CURL

chmod +x "$fake_bin/npx" "$fake_bin/curl"

(
  cd "$work_dir"
  PATH="$fake_bin:$PATH" \
  RUNNER_TEMP="$runner_temp" \
  BENCHMARK_RUN_ID="424242" \
  CURL_TRACE="$tmp_dir/curl-trace.log" \
  NPX_TRACE="$tmp_dir/npx-trace.log" \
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
grep -q '^name = "teamwork-auth-benchmark-424242-pbkdf2-webcrypto"$' "$work_dir/wrangler.toml"
grep -q '^workers_dev = false$' "$work_dir/wrangler.toml"
grep -q '^preview_urls = false$' "$work_dir/wrangler.toml"

echo "KDF Remote Dev harness simulation passed: 1082 requests, 2 synthetic sessions, 0 Cloudflare calls."
