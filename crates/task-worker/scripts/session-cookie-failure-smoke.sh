#!/usr/bin/env bash
set -euo pipefail

port="${SESSION_FAILURE_PORT:-8788}"
base_url="http://127.0.0.1:${port}"
script_dir="$(cd "$(dirname "$0")" && pwd)"
worker_dir="$(cd "$script_dir/.." && pwd)"
state_dir="$(mktemp -d)"
log_file="$(mktemp)"
wrangler_pid=""

stop_wrangler() {
  if [[ -n "$wrangler_pid" ]]; then
    kill -- "-$wrangler_pid" >/dev/null 2>&1 || true
    wait "$wrangler_pid" >/dev/null 2>&1 || true
    wrangler_pid=""
  fi
}

cleanup() {
  local status=$?
  if [[ "$status" -ne 0 ]]; then
    echo "Session HTTP Cookie failure smoke failed; Wrangler log tail:" >&2
    tail -n 200 "$log_file" >&2 || true
    if [[ -d "$state_dir" ]]; then
      find "$state_dir" -maxdepth 2 -type f -printf '%P (%s bytes)\n' 2>/dev/null | sort >&2 || true
    fi
  fi
  stop_wrangler
  rm -rf "$state_dir"
  rm -f "$log_file"
}
trap cleanup EXIT

if ! grep -Fq 'poc-session-tests = []' "$worker_dir/Cargo.toml"; then
  echo "poc-session-tests must remain an explicit, non-default Cargo feature." >&2
  exit 1
fi
if ! grep -Fq '#[cfg(feature = "poc-session-tests")]' "$worker_dir/src/app.rs"; then
  echo "The Session HTTP test module must be compile-time gated." >&2
  exit 1
fi
if ! grep -Fq 'start_and_persist_session' "$worker_dir/src/session_test_api.rs"; then
  echo "The test-only route must call the production Session helper." >&2
  exit 1
fi

npx wrangler d1 migrations apply DB --local --persist-to "$state_dir"

now_ms="$(date +%s%3N)"
cat > "$state_dir/session-failure-fixture.sql" <<SQL
INSERT INTO users
  (id, username, username_normalized, display_name, password_hash, status, force_password_reset, auth_version, created_at, updated_at)
VALUES
  (910001001, 'session-insert-failure', 'session-insert-failure', 'Session INSERT failure fixture', 'local-smoke-only-not-a-password-hash', 'active', 0, 0, $now_ms, $now_ms),
  (910001002, 'session-audit-failure', 'session-audit-failure', 'Session audit failure fixture', 'local-smoke-only-not-a-password-hash', 'active', 0, 0, $now_ms, $now_ms);

CREATE TRIGGER poc_abort_session_insert
BEFORE INSERT ON sessions
WHEN NEW.user_id = 910001001
BEGIN
  SELECT RAISE(ABORT, 'injected Session INSERT failure');
END;

CREATE TRIGGER poc_abort_session_audit
BEFORE INSERT ON audit_logs
WHEN NEW.actor_id = 910001002 AND NEW.action = 'session.created'
BEGIN
  SELECT RAISE(ABORT, 'injected session.created audit failure');
END;
SQL
npx wrangler d1 execute DB --local --persist-to "$state_dir" --file "$state_dir/session-failure-fixture.sql" --yes

WORKER_BUILD_BIN="$script_dir/worker-build-poc-session-tests.sh" \
  setsid npx wrangler dev --local --ip 127.0.0.1 --port "$port" --persist-to "$state_dir" \
  >"$log_file" 2>&1 &
wrangler_pid=$!

ready=false
for _ in $(seq 1 60); do
  if curl --silent --show-error --fail "$base_url/health" >/dev/null; then
    ready=true
    break
  fi
  if ! kill -0 "$wrangler_pid" >/dev/null 2>&1; then
    cat "$log_file" >&2
    exit 1
  fi
  sleep 1
done
if [[ "$ready" != true ]]; then
  cat "$log_file" >&2
  echo "Feature-gated local Worker did not become ready within 60 seconds." >&2
  exit 1
fi

node --input-type=commonjs - "$base_url" <<'NODE'
const assert = require("node:assert/strict");
const baseUrl = process.argv[2];

async function checkFailure(userId, label) {
  const response = await fetch(new URL("/__test/session-issue", baseUrl), {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Origin: baseUrl,
    },
    body: JSON.stringify({ user_id: userId, expected_auth_version: 0 }),
  });
  assert.equal(response.status, 503, label + " must fail with HTTP 503");
  const body = await response.json();
  assert.equal(body.ok, false, label + " must return a failure response");
  assert.equal(body.error, "session_issue_failed", label + " must use a stable error code");

  const setCookie = response.headers.get("set-cookie") ?? "";
  const sessionCookies = setCookie
    .split(/,(?=[^;,]+=)/)
    .map((value) => value.trim())
    .filter((value) => value.startsWith("__Host-session="));
  for (const cookie of sessionCookies) {
    const pair = cookie.split(";", 1)[0];
    assert.equal(
      pair.slice("__Host-session=".length),
      "",
      label + " must never emit an active, unpersisted Session token",
    );
  }
  assert.doesNotMatch(setCookie, /__Host-session=[A-Za-z0-9_-]{20,}/,
    label + " response must not contain a non-empty Session token");
}

(async () => {
  await checkFailure(910001001, "Session INSERT trigger failure");
  await checkFailure(910001002, "session.created audit trigger failure");
  process.stdout.write("Feature-gated Worker HTTP Session Cookie cleanup failure responses passed.\n");
})().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
NODE

npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT (SELECT COUNT(*) FROM sessions WHERE user_id IN (910001001, 910001002)) AS session_rows, (SELECT COUNT(*) FROM audit_logs WHERE action = 'session.created' AND actor_id IN (910001001, 910001002)) AS session_audits" \
  --json > "$state_dir/session-failure-snapshot.json"
node --input-type=commonjs - "$state_dir/session-failure-snapshot.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const batches = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const rows = batches.flatMap((batch) => batch.results ?? []);
assert.equal(rows[0]?.session_rows, 0, "failed D1 Batch must leave no Session rows");
assert.equal(rows[0]?.session_audits, 0, "failed D1 Batch must leave no session.created audit rows");
process.stdout.write("Session INSERT and audit INSERT failures left no partial D1 state.\n");
NODE

stop_wrangler
