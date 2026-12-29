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
  (910001002, 'session-audit-failure', 'session-audit-failure', 'Session audit failure fixture', 'local-smoke-only-not-a-password-hash', 'active', 0, 0, $now_ms, $now_ms),
  (910001003, 'session-cookie-success', 'session-cookie-success', 'Session Cookie success fixture', 'local-smoke-only-not-a-password-hash', 'active', 0, 0, $now_ms, $now_ms);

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

async function issueSession(userId) {
  return fetch(new URL("/__test/session-issue", baseUrl), {
    method: "POST",
    headers: { "Content-Type": "application/json", Origin: baseUrl },
    body: JSON.stringify({ user_id: userId, expected_auth_version: 0 }),
  });
}

async function checkFailure(userId, label) {
  const response = await issueSession(userId);
  assert.equal(response.status, 503);
  const body = await response.json();
  assert.equal(body.ok, false);
  assert.equal(body.error, "session_issue_failed");
  const cookies = response.headers.getSetCookie().filter((value) => value.startsWith("__Host-session="));
  for (const cookie of cookies) {
    const pair = cookie.split(";", 1)[0];
    assert.equal(pair.slice("__Host-session=".length), "",
      label + " must not emit an active, unpersisted Session token");
  }
}

async function checkSuccessfulCookie() {
  const response = await issueSession(910001003);
  assert.equal(response.status, 200);
  const body = await response.json();
  assert.deepEqual(body, { ok: true, error: null });
  const cookies = response.headers.getSetCookie().filter((value) => value.startsWith("__Host-session="));
  assert.equal(cookies.length, 1);
  const [pair, ...rawAttributes] = cookies[0].split(";").map((value) => value.trim());
  const cookieValue = pair.slice("__Host-session=".length);
  const token = decodeURIComponent(cookieValue);
  assert.match(token, /^[A-Za-z0-9_-]{43}=$/);
  assert.equal(encodeURIComponent(token), cookieValue);
  const attrs = rawAttributes.map((value) => value.toLowerCase());
  assert.ok(attrs.includes("path=/"));
  assert.ok(attrs.includes("secure"));
  assert.ok(attrs.includes("httponly"));
  assert.ok(attrs.includes("samesite=lax"));
  assert.equal(attrs.some((value) => value.startsWith("domain=")), false);
  const maxAge = attrs.find((value) => value.startsWith("max-age="));
  assert.ok(maxAge);
  assert.equal(Number(maxAge.slice("max-age=".length)), 30 * 24 * 60 * 60);

  const current = await fetch(new URL("/api/auth/session", baseUrl), { headers: { Cookie: pair } });
  assert.equal(current.status, 200);
  assert.equal(current.headers.get("cache-control"), "no-store");
  const session = await current.json();
  assert.equal(session.ok, true);
  assert.equal(session.user?.id, 910001003);
  assert.equal(session.user?.status, "active");
  assert.equal(session.next_action, "continue");
}

(async () => {
  await checkFailure(910001001, "Session INSERT trigger failure");
  await checkFailure(910001002, "session.created audit trigger failure");
  await checkSuccessfulCookie();
  process.stdout.write("Session Cookie success and failure paths passed.\n");
})().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
NODE

npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT (SELECT COUNT(*) FROM sessions WHERE user_id IN (910001001, 910001002)) AS failed_session_rows, (SELECT COUNT(*) FROM audit_logs WHERE action = 'session.created' AND actor_id IN (910001001, 910001002)) AS failed_session_audits, (SELECT COUNT(*) FROM sessions WHERE user_id = 910001003) AS successful_session_rows, (SELECT COUNT(*) FROM audit_logs WHERE action = 'session.created' AND actor_id = 910001003) AS successful_session_audits, (SELECT expires_at - created_at FROM sessions WHERE user_id = 910001003 LIMIT 1) AS successful_lifetime_ms, (SELECT length(token_hash) FROM sessions WHERE user_id = 910001003 LIMIT 1) AS successful_hash_len" \
  --json > "$state_dir/session-failure-snapshot.json"
node --input-type=commonjs - "$state_dir/session-failure-snapshot.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const batches = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const rows = batches.flatMap((batch) => batch.results ?? []);
assert.equal(rows[0]?.failed_session_rows, 0);
assert.equal(rows[0]?.failed_session_audits, 0);
assert.equal(rows[0]?.successful_session_rows, 1);
assert.equal(rows[0]?.successful_session_audits, 1);
assert.ok(rows[0]?.successful_lifetime_ms > 0);
assert.ok(rows[0]?.successful_lifetime_ms <= 30 * 24 * 60 * 60 * 1000);
assert.equal(rows[0]?.successful_hash_len, 32);
process.stdout.write("Session D1 success/failure state and hash-only persistence passed.\n");
NODE

stop_wrangler
