#!/usr/bin/env bash
set -euo pipefail
script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"; rm -f "$script_dir/../wrangler.preview.generated.$GITHUB_RUN_ID.$GITHUB_RUN_ATTEMPT.toml"' EXIT
bin="$tmp/bin"; mkdir -p "$bin"
cat > "$bin/npx" <<'NPX'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$PREVIEW_TRACE"
case "$*" in
  *"preview --config"*"--json"*)
    if [[ "${FAKE_CREATE_FAIL:-}" == true ]]; then
      echo '{"preview":{"urls":["https://kdf-4242-teamwork-auth-benchmark-4242-1-pbkdf2-webcrypto.example.workers.dev"]}}'
      exit 17
    fi
    echo '{"preview":{"urls":["https://kdf-4242-teamwork-auth-benchmark-4242-1-pbkdf2-webcrypto.example.workers.dev"]}}'
    ;;
  *"preview secret put"*)
    cat > "$PREVIEW_SECRET_CAPTURE"
    if [[ "${FAKE_SECRET_FAIL:-}" == true ]]; then exit 1; fi
    touch "$PREVIEW_SECRET_SET"
    ;;
  *"preview secret delete"*)
    if [[ "${FAKE_SECRET_ALREADY_MISSING:-}" == true ]]; then echo 'This Worker does not exist on your account. [code: 10007]' >&2; exit 1; fi
    touch "$PREVIEW_SECRET_REVOKED"
    ;;
  *"preview delete"*)
    if [[ "${FAKE_PREVIEW_ALREADY_MISSING:-}" == true ]]; then echo 'This Worker does not exist on your account. [code: 10007]' >&2; exit 1; fi
    if [[ "${FAKE_DELETE_FAIL:-}" == true ]]; then echo 'simulated API failure' >&2; exit 1; fi
    touch "$PREVIEW_DELETED"
    ;;
  *"delete --name"*)
    if [[ "${FAKE_WORKER_ALREADY_MISSING:-}" == true ]]; then echo 'This Worker does not exist on your account. [code: 10007]' >&2; exit 1; fi
    if [[ "${FAKE_WORKER_DELETE_FAIL:-}" == true ]]; then echo 'simulated API failure' >&2; exit 1; fi
    touch "$WORKER_DELETED"
    ;;
  *) echo "unexpected npx args" >&2; exit 90 ;;
esac
NPX
cat > "$bin/curl" <<'CURL'
#!/usr/bin/env bash
output=""; url=""; api_url=""; auth=""
while (($#)); do
  case "$1" in
    --output) output="$2"; shift 2 ;;
    --write-out) shift 2 ;;
    --header) auth="$2"; shift 2; if [[ "$auth" == @* ]]; then auth="$(cat "${auth#@}")"; fi ;;
    https://api.cloudflare.com/client/v4/accounts/*/workers/scripts/*) api_url="$1"; shift ;;
    https://*.workers.dev/*) url="$1"; shift ;;
    *) shift ;;
  esac
done
if [[ -n "$api_url" ]]; then
  if [[ -f "$WORKER_DELETED" || "${FAKE_WORKER_ALREADY_MISSING:-}" == true ]]; then printf '404'; else printf '200'; fi
  exit 0
fi
if [[ -f "$WORKER_DELETED" || "${FAKE_URL_GONE:-}" == true ]]; then printf '404'; exit 0; fi
if [[ -f "$PREVIEW_SECRET_REVOKED" ]]; then printf '503'; exit 0; fi
if [[ -f "$PREVIEW_DELETED" ]]; then printf '503'; exit 0; fi
if [[ -z "$auth" ]]; then
  if [[ -f "$PREVIEW_SECRET_SET" ]]; then printf '401'; else printf '503'; fi
  exit 0
fi
if [[ "$auth" != "Authorization: Bearer "* ]]; then printf '401'; exit 0; fi
token="${auth#Authorization: Bearer }"
if [[ "$token" == invalid-preview-token ]]; then printf '401'; exit 0; fi
if [[ -n "$output" && "$output" != /dev/null ]]; then
  echo 'ok, iterations=60000, output_bytes=32, wall_time_ms=1' > "$output"
fi
printf '200'
CURL
chmod +x "$bin/npx" "$bin/curl"
export PATH="$bin:$PATH" RUNNER_TEMP="$tmp" GITHUB_RUN_ID=4242 GITHUB_RUN_ATTEMPT=1
export CLOUDFLARE_API_TOKEN=synthetic CLOUDFLARE_ACCOUNT_ID=0123456789abcdef0123456789abcdef
export PREVIEW_TRACE="$tmp/trace" PREVIEW_SECRET_CAPTURE="$tmp/secret" PREVIEW_SECRET_SET="$tmp/secret-set" PREVIEW_SECRET_REVOKED="$tmp/secret-revoked" PREVIEW_DELETED="$tmp/deleted" WORKER_DELETED="$tmp/worker-deleted"
export TEAMWORK_PREVIEW_TEST_AUTHORIZED=true
(
  cd "$script_dir/.."
  bash scripts/run-preview-kdf-benchmark.sh create
)
grep -q 'requests=541' "$tmp/preview-kdf-report.txt"
grep -q 'failures=0' "$tmp/preview-kdf-report.txt"
test -s "$tmp/secret"
test ! -e "$tmp/preview-auth-header"
! grep -q 'synthetic' "$tmp/preview-kdf-report.txt"
bash "$script_dir/run-preview-kdf-benchmark.sh" cleanup
test -f "$PREVIEW_SECRET_REVOKED"
test -f "$PREVIEW_DELETED"
test -f "$WORKER_DELETED"
grep -q 'preview delete' "$PREVIEW_TRACE"
grep -q 'wrangler@4.177.0 delete' "$PREVIEW_TRACE"
grep -q -- '--force' "$PREVIEW_TRACE"
echo "Worker Preview lifecycle mock passed: fail-closed bootstrap, secret auth, 541 requests and verified cleanup."

# A create command that exits after returning its deployment URL must still be deleted.
rm -f "$PREVIEW_SECRET_SET" "$PREVIEW_SECRET_REVOKED" "$PREVIEW_DELETED" "$WORKER_DELETED"
set +e
FAKE_CREATE_FAIL=true bash "$script_dir/run-preview-kdf-benchmark.sh" create > "$tmp/create-fail-output" 2>&1
create_rc=$?
set -e
test "$create_rc" -ne 0
test -f "$PREVIEW_DELETED"
echo "Worker Preview partial-create failure cleanup mock passed."

# A secret injection failure must trigger automatic Preview deletion.
rm -f "$PREVIEW_SECRET_SET" "$PREVIEW_SECRET_REVOKED" "$PREVIEW_DELETED" "$WORKER_DELETED"
set +e
FAKE_SECRET_FAIL=true bash "$script_dir/run-preview-kdf-benchmark.sh" create > "$tmp/fail-output" 2>&1
rc=$?
set -e
test "$rc" -ne 0
test -f "$PREVIEW_SECRET_REVOKED"
test -f "$PREVIEW_DELETED"
test -f "$WORKER_DELETED"
echo "Worker Preview secret failure cleanup mock passed."

# A failed parent Worker deletion must not be reported as successful cleanup.
rm -f "$PREVIEW_SECRET_SET" "$PREVIEW_SECRET_REVOKED" "$PREVIEW_DELETED" "$WORKER_DELETED"
(
  cd "$script_dir/.."
  bash scripts/run-preview-kdf-benchmark.sh create
)
set +e
FAKE_WORKER_DELETE_FAIL=true PREVIEW_DELETE_VERIFY_ATTEMPTS=1 PREVIEW_DELETE_VERIFY_INTERVAL=0 bash "$script_dir/run-preview-kdf-benchmark.sh" cleanup > "$tmp/delete-fail-output" 2>&1
delete_rc=$?
set -e
test "$delete_rc" -ne 0
! test -f "$WORKER_DELETED"
test -f "$PREVIEW_SECRET_REVOKED"
test -f "$PREVIEW_DELETED"
echo "Worker Preview incomplete cleanup is reported as failure."


# Already-absent Preview and Worker are idempotent cleanup success only when URL verification is 404.
rm -f "$PREVIEW_SECRET_SET" "$PREVIEW_SECRET_REVOKED" "$PREVIEW_DELETED" "$WORKER_DELETED"
(
  cd "$script_dir/.."
  bash scripts/run-preview-kdf-benchmark.sh create
)
FAKE_SECRET_ALREADY_MISSING=true FAKE_PREVIEW_ALREADY_MISSING=true FAKE_WORKER_ALREADY_MISSING=true FAKE_URL_GONE=true PREVIEW_DELETE_VERIFY_ATTEMPTS=1 PREVIEW_DELETE_VERIFY_INTERVAL=0 \
  bash "$script_dir/run-preview-kdf-benchmark.sh" cleanup > "$tmp/already-missing-output" 2>&1
grep -q 'preview_cleanup=verified' "$tmp/already-missing-output"
echo "Worker Preview already-absent resource cleanup mock passed."
