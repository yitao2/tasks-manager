#!/usr/bin/env bash
set -euo pipefail
# 独立本地 stub harness：不连接 Cloudflare，验证 1,082 请求矩阵和失败进程清理。
script_dir="$(cd "$(dirname "\${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
work="$tmp/work"; temp="$tmp/temp"; bin="$tmp/bin"; mkdir -p "$work/scripts" "$temp" "$bin"
cp "$script_dir/apply-benchmark-worker-name.mjs" "$script_dir/run-remote-kdf-benchmark.sh" "$script_dir/sanitize-wrangler-log.mjs" "$work/scripts/"
printf '%s\n' 'name = "teamwork-auth-benchmark"' 'main = "build/worker/shim.mjs"' 'compatibility_date = "2026-12-28"' 'workers_dev = false' 'preview_urls = false' > "$temp/auth-benchmark-wrangler.base.toml"
cat > "$bin/npx" <<'NPX'
#!/usr/bin/env bash
echo "$BASHPID" >> "$NPX_PID_TRACE"
if [[ "\${FAKE_EXIT:-}" == yes ]]; then echo "startup Bearer test-secret https://temporary.workers.dev"; exit 37; fi
exec sleep 300
NPX
cat > "$bin/curl" <<'CURL'
#!/usr/bin/env bash
out=""; url=""
while (($#)); do case "$1" in --output) out="$2"; shift 2 ;; http://127.0.0.1:8787/bench/*) url="$1"; shift ;; *) shift ;; esac; done
echo "$url" >> "$TRACE"
if [[ "\${FAKE_HTTP:-200}" != 200 ]]; then echo bad > "$out"; printf '%s' "$FAKE_HTTP"; exit 0; fi
if [[ "\${FAKE_EXIT:-}" == yes ]]; then echo bad > "$out"; printf 000; exit 0; fi
echo 'ok, output_bytes=32, wall_time_ms=1' > "$out"; printf 200
CURL
chmod +x "$bin/npx" "$bin/curl"
(
 cd "$work"; PATH="$bin:$PATH" RUNNER_TEMP="$temp" BENCHMARK_RUN_ID=4242 BENCHMARK_RUN_ATTEMPT=1 NPX_PID_TRACE="$tmp/pids" TRACE="$tmp/trace" bash scripts/run-remote-kdf-benchmark.sh
)
test "$(wc -l < "$tmp/trace")" -eq 1082
for f in "$temp"/wrangler-*.status; do grep -q session_stopped=true "$f"; done
while read -r pid; do kill -0 "$pid" 2>/dev/null && exit 1 || true; done < "$tmp/pids"
echo "Remote KDF 1,082-request success harness passed."
