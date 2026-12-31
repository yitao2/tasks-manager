#!/usr/bin/env bash
set -euo pipefail

action="${1:-}"
[[ "$action" == create || "$action" == cleanup ]] || { echo "usage: $0 create|cleanup" >&2; exit 64; }
: "${RUNNER_TEMP:?RUNNER_TEMP is required}"
[[ "${GITHUB_RUN_ID:-}" =~ ^[1-9][0-9]*$ ]] || { echo "invalid GITHUB_RUN_ID" >&2; exit 64; }
[[ "${GITHUB_RUN_ATTEMPT:-}" =~ ^[1-9][0-9]*$ ]] || { echo "invalid GITHUB_RUN_ATTEMPT" >&2; exit 64; }
[[ -n "${CLOUDFLARE_API_TOKEN:-}" && -n "${CLOUDFLARE_ACCOUNT_ID:-}" ]] || { echo "Cloudflare credentials missing" >&2; exit 64; }

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
base_config="$script_dir/../wrangler.preview.toml"
config="$script_dir/../wrangler.preview.generated.$GITHUB_RUN_ID.$GITHUB_RUN_ATTEMPT.toml"
metadata="$RUNNER_TEMP/teamwork-preview-kdf-metadata.json"
worker_name="teamwork-auth-benchmark-${GITHUB_RUN_ID}-${GITHUB_RUN_ATTEMPT}-pbkdf2-webcrypto"
preview_slug="kdf-${GITHUB_RUN_ID}-${GITHUB_RUN_ATTEMPT}"
preview_url=""
create_attempted=false
cleanup_done=false

benchmark_started_at=""
benchmark_ended_at=""
secret_installed=false
auth_expires_at=0
write_metadata() {
  node --input-type=module - "$metadata" "$worker_name" "$preview_slug" "$preview_url" "$benchmark_started_at" "$benchmark_ended_at" "$secret_installed" "$auth_expires_at" <<'NODE'
import fs from "node:fs";
const [path, workerName, previewSlug, previewUrl, startedAt, endedAt, secretInstalled, authExpiresAt] = process.argv.slice(2);
const tmp = path + ".tmp";
fs.writeFileSync(tmp, JSON.stringify({
  workerName, previewSlug, previewUrl, startedAt, endedAt, secretInstalled: secretInstalled === "true", authExpiresAt: Number(authExpiresAt)
}) + "\n", { mode: 0o600 });
fs.renameSync(tmp, path);
NODE
  chmod 600 "$metadata"
}

load_metadata() {
  [[ -f "$metadata" ]] || { echo "Preview metadata missing; cannot prove cleanup target" >&2; return 1; }
  readarray -t values < <(node --input-type=module - "$metadata" <<'NODE'
import fs from "node:fs";
const value = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
for (const key of ["workerName", "previewSlug", "previewUrl", "startedAt", "endedAt"]) {
  if (typeof value[key] !== "string") throw new Error("invalid Preview metadata");
  console.log(value[key]);
}
console.log(value.secretInstalled === true ? "true" : "false");
console.log(String(value.authExpiresAt ?? 0));
NODE
)
  worker_name="${values[0]}"
  preview_slug="${values[1]}"
  preview_url="${values[2]}"
  benchmark_started_at="${values[3]}"
  benchmark_ended_at="${values[4]}"
  secret_installed="${values[5]}"
  auth_expires_at="${values[6]}"
  [[ "$secret_installed" == true || "$secret_installed" == false ]]
  [[ "$auth_expires_at" =~ ^[1-9][0-9]{8,9}$ ]]
  [[ "$worker_name" == "teamwork-auth-benchmark-${GITHUB_RUN_ID}-${GITHUB_RUN_ATTEMPT}-pbkdf2-webcrypto" ]]
  [[ "$preview_slug" == "kdf-${GITHUB_RUN_ID}-${GITHUB_RUN_ATTEMPT}" ]]
}

cleanup_preview() {
  local rc=0
  [[ "$create_attempted" == true ]] || return 0
  if [[ "$secret_installed" == true ]]; then
    local secret_delete_status=0
    set +e
    npx --yes wrangler@4.177.0 preview secret delete BENCHMARK_BEARER_TOKEN --config "$config" --name "$preview_slug" --worker-name "$worker_name" --skip-confirmation > "$RUNNER_TEMP/preview-secret-delete.log" 2>&1
    secret_delete_status=$?
    set -e
    if [[ "$secret_delete_status" -eq 0 ]]; then
      secret_installed=false
      write_metadata
    elif grep -q 'code: 10007' "$RUNNER_TEMP/preview-secret-delete.log"; then
      echo "Preview is already absent; its Preview-scoped secret cannot remain active."
      secret_installed=false
      write_metadata
    else
      echo "Preview secret deletion failed for a reason other than a missing Preview; continuing with resource deletion" >&2
      rc=1
    fi
    local revoked=false
    for _ in $(seq 1 12); do
      local revoked_status
      revoked_status="$(curl --silent --show-error --connect-timeout 3 --max-time 10 --output /dev/null --write-out "%{http_code}" "$preview_url/bench/pbkdf2-webcrypto" 2>/dev/null || true)"
      if [[ "$revoked_status" == 503 || "$revoked_status" == 404 || "$revoked_status" == 410 ]]; then revoked=true; break; fi
      sleep 5
    done
    [[ "$revoked" == true ]] || { echo "Preview secret revocation did not leave the route fail-closed or unavailable" >&2; rc=1; }
  fi
  # Wrangler reports API error 10007 when the exact Preview object is already absent.
  local preview_delete_status=0
  set +e
  npx --yes wrangler@4.177.0 preview delete --config "$config" --name "$preview_slug" --worker-name "$worker_name" --skip-confirmation > "$RUNNER_TEMP/preview-delete.log" 2>&1
  preview_delete_status=$?
  set -e
  if [[ "$preview_delete_status" -ne 0 ]]; then
    if grep -q 'code: 10007' "$RUNNER_TEMP/preview-delete.log"; then
      echo "Preview object is already absent; continue with unique Worker verification."
    else
      echo "Preview deletion failed for a reason other than missing resource" >&2
      rc=1
    fi
  fi
  # Preview deletion can leave a parent Worker script. Delete only the unique run-scoped Worker.
  local worker_delete_status=0
  set +e
  npx --yes wrangler@4.177.0 delete --name "$worker_name" --config "$config" --force > "$RUNNER_TEMP/worker-delete.log" 2>&1
  worker_delete_status=$?
  set -e
  if [[ "$worker_delete_status" -ne 0 ]]; then
    if grep -q 'code: 10007' "$RUNNER_TEMP/worker-delete.log"; then
      echo "Worker script is already absent; continue with URL verification."
    else
      echo "Worker deletion failed for a reason other than missing resource" >&2
      rc=1
    fi
  fi
  # Verify the parent Worker script independently; a missing Preview URL alone does not prove script deletion.
  local worker_removed=false
  local attempts="${PREVIEW_DELETE_VERIFY_ATTEMPTS:-12}"
  local interval="${PREVIEW_DELETE_VERIFY_INTERVAL:-5}"
  for _ in $(seq 1 "$attempts"); do
    local worker_status
    worker_status="$(curl --silent --show-error --connect-timeout 3 --max-time 10 \
      --header "Authorization: Bearer $CLOUDFLARE_API_TOKEN" \
      --header "Content-Type: application/json" \
      --output /dev/null --write-out "%{http_code}" \
      "https://api.cloudflare.com/client/v4/accounts/$CLOUDFLARE_ACCOUNT_ID/workers/scripts/$worker_name" 2>/dev/null || true)"
    if [[ "$worker_status" == 404 ]]; then worker_removed=true; break; fi
    sleep "$interval"
  done
  [[ "$worker_removed" == true ]] || { echo "Worker script deletion is not verified by the Cloudflare API" >&2; rc=1; }
  if [[ -z "$preview_url" ]]; then echo "Preview URL missing; deletion cannot be independently verified" >&2; return 1; fi
  local removed=false
  for _ in $(seq 1 "$attempts"); do
    local status
    status="$(curl --silent --show-error --connect-timeout 3 --max-time 10 --output /dev/null --write-out "%{http_code}" "$preview_url/bench/pbkdf2-webcrypto" 2>/dev/null || true)"
    if [[ "$status" == 404 || "$status" == 410 ]]; then removed=true; break; fi
    sleep "$interval"
  done
  [[ "$removed" == true ]] || { echo "Preview URL remained reachable after Preview and Worker deletion; cleanup unverified" >&2; rc=1; }
  [[ "$rc" -eq 0 ]] || return 1
  cleanup_done=true
  printf 'preview_cleanup=verified\n'
}

on_exit() {
  local rc=$?
  trap - EXIT INT TERM
  rm -f "$RUNNER_TEMP/preview-auth-header"
  if [[ "$create_attempted" == true && "$cleanup_done" != true && "${PREVIEW_HARNESS_KEEP:-false}" != true ]]; then
    if cleanup_preview; then
      rm -f "$metadata" "$config"
    else
      rc=1
    fi
  fi
  exit "$rc"
}
trap on_exit EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

if [[ "$action" == cleanup ]]; then
  load_metadata
  [[ -f "$config" ]] || { echo "generated Preview config missing; cannot safely target cleanup" >&2; exit 1; }
  node "$script_dir/validate-preview-wrangler-config.mjs" "$config"
  create_attempted=true
  cleanup_preview
  rm -f "$metadata" "$config"
  exit 0
fi

[[ "${TEAMWORK_PREVIEW_TEST_AUTHORIZED:-}" == "true" ]] || { echo "TEAMWORK_PREVIEW_TEST_AUTHORIZED=true is required" >&2; exit 64; }
auth_expires_at="$(( $(date -u +%s) + 3600 ))"
sed "s/BENCHMARK_AUTH_EXPIRES_AT = \"0\"/BENCHMARK_AUTH_EXPIRES_AT = \"$auth_expires_at\"/" "$base_config" > "$config"
chmod 600 "$config"
node "$script_dir/validate-preview-wrangler-config.mjs" "$config"

write_metadata
create_attempted=true
parse_preview_url() {
  node --input-type=module - "$1" <<'NODE'
import fs from "node:fs";
const value = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const url = value.preview?.urls?.[0];
if (typeof url !== "string") throw new Error("Wrangler Preview JSON did not contain preview.urls[0]");
const parsed = new URL(url);
if (parsed.protocol !== "https:" || !parsed.hostname.endsWith(".workers.dev") || parsed.pathname !== "/") {
  throw new Error("Preview URL is outside the approved HTTPS workers.dev origin");
}
process.stdout.write(parsed.origin);
NODE
}

preview_json="$RUNNER_TEMP/preview-create.json"
preview_log="$RUNNER_TEMP/preview-create.log"
if ! npx --yes wrangler@4.177.0 preview --config "$config" --worker-name "$worker_name" --name "$preview_slug" --ignore-base-config --json > "$preview_json" 2> "$preview_log"; then
  if [[ -s "$preview_json" ]]; then
    preview_url="$(parse_preview_url "$preview_json" 2>/dev/null || true)"
    write_metadata
  fi
  echo "wrangler preview create failed; cleanup will be attempted" >&2
  exit 1
fi
preview_url="$(parse_preview_url "$preview_json")"
write_metadata

# 首次 Preview 没有 Secret，必须拒绝请求，避免 secret put 前存在开放的计算端点。
# Preview URL can become visible before its Worker deployment is routable. Treat 404 as
# propagation/not-ready only during a bounded wait; proceed only after the Worker itself
# proves that the exact benchmark route is fail-closed with HTTP 503.
initial_status=""
for _ in $(seq 1 12); do
  initial_status="$(curl --silent --show-error --connect-timeout 3 --max-time 10 --output "$RUNNER_TEMP/preview-initial.txt" --write-out "%{http_code}" "$preview_url/bench/pbkdf2-webcrypto" 2>/dev/null || true)"
  [[ "$initial_status" == 503 ]] && break
  [[ "$initial_status" == 404 ]] || { echo "initial Preview returned unexpected HTTP $initial_status" >&2; exit 1; }
  sleep 5
done
[[ "$initial_status" == 503 ]] || { echo "initial Preview did not become fail-closed (last HTTP $initial_status)" >&2; exit 1; }

bearer_token="$(openssl rand -hex 32)"
# Mark the secret as possibly installed before the API call; cleanup will attempt revocation even on ambiguous CLI failure.
secret_installed=true
write_metadata
printf '%s' "$bearer_token" | npx --yes wrangler@4.177.0 preview secret put BENCHMARK_BEARER_TOKEN --config "$config" --name "$preview_slug" --worker-name "$worker_name" > "$RUNNER_TEMP/preview-secret-put.log" 2>&1
auth_header_file="$RUNNER_TEMP/preview-auth-header"
(umask 077; printf 'Authorization: Bearer %s\n' "$bearer_token" > "$auth_header_file")
chmod 600 "$auth_header_file"
unset bearer_token
# secret put creates a new Preview deployment; verify unauthenticated and wrong-token calls remain blocked.
unauth_status="$(curl --silent --show-error --connect-timeout 3 --max-time 10 --output /dev/null --write-out "%{http_code}" "$preview_url/bench/pbkdf2-webcrypto" 2>/dev/null || true)"
[[ "$unauth_status" == 401 ]] || { echo "unauthenticated Preview request was not rejected (HTTP $unauth_status)" >&2; exit 1; }
wrong_status="$(curl --silent --show-error --connect-timeout 3 --max-time 10 --header "Authorization: Bearer invalid-preview-token" --output /dev/null --write-out "%{http_code}" "$preview_url/bench/pbkdf2-webcrypto" 2>/dev/null || true)"
[[ "$wrong_status" == 401 ]] || { echo "wrong Preview token was not rejected (HTTP $wrong_status)" >&2; exit 1; }

# Analytics 时间窗从 541 个 KDF 请求之前开始，排除上面的 fail-closed/auth probes。
benchmark_started_at="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
write_metadata

request() {
  local response="$1"
  local status
  status="$(curl --silent --show-error --connect-timeout 3 --max-time 30 --header "@$auth_header_file" --output "$response" --write-out "%{http_code}" "$preview_url/bench/pbkdf2-webcrypto" 2>/dev/null || true)"
  [[ "$status" == 200 ]] && grep -Eq '^ok, iterations=60000, output_bytes=32, wall_time_ms=' "$response"
}
cold="$RUNNER_TEMP/preview-cold-response.txt"
request "$cold" || { echo "Preview cold request failed" >&2; exit 1; }
requests=1
failures=0
for concurrency in 1 2 5 10; do
  for wave in $(seq 1 30); do
    pids=()
    results=()
    for index in $(seq 1 "$concurrency"); do
      response="$RUNNER_TEMP/preview-$concurrency-$wave-$index.txt"
      result="$RUNNER_TEMP/preview-$concurrency-$wave-$index.status"
      (
        if request "$response"; then echo ok > "$result"; else echo fail > "$result"; fi
      ) &
      pids+=("$!")
      results+=("$result")
    done
    for pid in "${pids[@]}"; do wait "$pid" || true; done
    for result in "${results[@]}"; do
      requests=$((requests + 1))
      if [[ ! -f "$result" ]] || ! grep -q '^ok$' "$result"; then failures=$((failures + 1)); fi
    done
  done
done
rm -f "$auth_header_file"
benchmark_ended_at="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
write_metadata
printf 'worker_name=%s\npreview_slug=%s\nrequests=%s\nfailures=%s\n' "$worker_name" "$preview_slug" "$requests" "$failures" > "$RUNNER_TEMP/preview-kdf-report.txt"
[[ "$requests" -eq 541 && "$failures" -eq 0 ]] || { echo "Preview KDF matrix failed: requests=$requests failures=$failures" >&2; exit 1; }
PREVIEW_HARNESS_KEEP=true
printf 'Preview KDF matrix passed: requests=%s failures=%s\n' "$requests" "$failures"
