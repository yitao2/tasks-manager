#!/usr/bin/env bash
set -euo pipefail

port="${PASSWORD_CHANGE_TEST_PORT:-8789}"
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
    echo "Password-change D1 Batch smoke failed; Wrangler log tail:" >&2
    tail -n 200 "$log_file" >&2 || true
    if [[ -d "$state_dir" ]]; then
      find "$state_dir" -maxdepth 2 -type f -printf '%P (%s bytes)\\n' 2>/dev/null | sort >&2 || true
    fi
  fi
  stop_wrangler
  rm -rf "$state_dir"
  rm -f "$log_file"
}
trap cleanup EXIT

if ! grep -Fq 'poc-password-change-tests = []' "$worker_dir/Cargo.toml"; then
  echo "poc-password-change-tests must remain an explicit, non-default Cargo feature." >&2
  exit 1
fi
if ! grep -Fq '#[cfg(feature = "poc-password-change-tests")]' "$worker_dir/src/app.rs"; then
  echo "The password-change HTTP test module must be compile-time gated." >&2
  exit 1
fi
if ! grep -Fq 'D1PasswordChangeRepository::new(cx)' "$worker_dir/src/password_change_test_api.rs"; then
  echo "The isolated route must call the production D1PasswordChangeRepository." >&2
  exit 1
fi
if ! grep -Fq 'BarrierPasswordChangeCredentialRepository' "$worker_dir/src/password_change_test_api.rs"; then
  echo "The concurrent password-change test must hold both credential snapshots behind the D1 read barrier." >&2
  exit 1
fi
if ! grep -Fq 'poc_password_change_read_barrier' "$worker_dir/src/password_change_test_api.rs"; then
  echo "The concurrent password-change test must use its isolated D1 read-barrier table." >&2
  exit 1
fi
if ! grep -Fq '.batch(vec![update, audit, revoke_sessions])' "$worker_dir/src/password_change_repository.rs"; then
  echo "The production password-change repository must keep update, audit and Session revoke in one D1 batch." >&2
  exit 1
fi

npx wrangler d1 migrations apply DB --local --persist-to "$state_dir"

now_ms="$(date +%s%3N)"
expires_at="$((now_ms + 3600000))"
cat > "$state_dir/password-change-fixture.sql" <<SQL
INSERT INTO users
  (id, username, username_normalized, display_name, password_hash, status, force_password_reset, auth_version, created_at, updated_at)
VALUES
  (910002001, 'password-change-audit-failure', 'password-change-audit-failure', '改密审计故障注入账号', 'poc-old-password-hash', 'pending', 1, 0, $now_ms, $now_ms),
  (910002002, 'password-change-revoke-failure', 'password-change-revoke-failure', 'Session 撤销故障注入账号', 'poc-old-password-hash', 'pending', 1, 0, $now_ms, $now_ms),
  (910002003, 'password-change-success', 'password-change-success', '改密成功路径账号', 'poc-old-password-hash', 'pending', 1, 0, $now_ms, $now_ms),
  (910002004, 'password-change-concurrent', 'password-change-concurrent', '并发改密竞争账号', 'poc-old-password-hash', 'pending', 1, 0, $now_ms, $now_ms);

INSERT INTO sessions
  (id, user_id, token_hash, auth_version, expires_at, revoked_at, created_at)
VALUES
  (910002011, 910002001, X'1111111111111111111111111111111111111111111111111111111111111111', 0, $expires_at, NULL, $now_ms),
  (910002012, 910002001, X'1212121212121212121212121212121212121212121212121212121212121212', 0, $expires_at, NULL, $now_ms),
  (910002021, 910002002, X'2121212121212121212121212121212121212121212121212121212121212121', 0, $expires_at, NULL, $now_ms),
  (910002022, 910002002, X'2222222222222222222222222222222222222222222222222222222222222222', 0, $expires_at, NULL, $now_ms),
  (910002031, 910002003, X'3131313131313131313131313131313131313131313131313131313131313131', 0, $expires_at, NULL, $now_ms),
  (910002032, 910002003, X'3232323232323232323232323232323232323232323232323232323232323232', 0, $expires_at, NULL, $now_ms),
  (910002041, 910002004, X'4141414141414141414141414141414141414141414141414141414141414141', 0, $expires_at, NULL, $now_ms),
  (910002042, 910002004, X'4242424242424242424242424242424242424242424242424242424242424242', 0, $expires_at, NULL, $now_ms);

CREATE TABLE poc_password_change_read_barrier (
    user_id INTEGER NOT NULL,
    slot INTEGER NOT NULL CHECK (slot IN (1, 2)),
    PRIMARY KEY (user_id, slot)
);
CREATE TRIGGER poc_abort_password_change_audit
BEFORE INSERT ON audit_logs
WHEN NEW.target_id = 910002001 AND NEW.action = 'password.changed'
BEGIN
  SELECT RAISE(ABORT, 'injected password.changed audit failure');
END;

CREATE TRIGGER poc_abort_password_change_revoke
BEFORE UPDATE OF revoked_at ON sessions
WHEN OLD.user_id = 910002002 AND OLD.revoked_at IS NULL AND NEW.revoked_at IS NOT NULL
BEGIN
  SELECT RAISE(ABORT, 'injected password-change Session revoke failure');
END;
SQL
npx wrangler d1 execute DB --local --persist-to "$state_dir" --file "$state_dir/password-change-fixture.sql" --yes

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

node --input-type=commonjs - "$base_url" "$state_dir" <<'NODE'
const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");
const baseUrl = process.argv[2];
const stateDir = process.argv[3];

function snapshot() {
  const sql = `
    SELECT
      (SELECT json_group_array(json_object(
        'id', id, 'status', status, 'password_hash', password_hash,
        'force_password_reset', force_password_reset, 'auth_version', auth_version
      )) FROM users WHERE id IN (910002001, 910002002, 910002003, 910002004)) AS users_json,
      (SELECT json_group_array(json_object(
        'id', id, 'user_id', user_id, 'auth_version', auth_version, 'revoked_at', revoked_at
      )) FROM sessions WHERE user_id IN (910002001, 910002002, 910002003, 910002004)) AS sessions_json,
      (SELECT COUNT(*) FROM audit_logs
        WHERE action = 'password.changed' AND target_id IN (910002001, 910002002, 910002003, 910002004)
      ) AS password_change_audits,
      (SELECT COUNT(*) FROM poc_password_change_read_barrier
        WHERE user_id = 910002004
      ) AS password_change_barrier_entries
  `;
  const output = execFileSync("npx", [
    "wrangler", "d1", "execute", "DB", "--local",
    "--persist-to", stateDir, "--command", sql, "--json",
  ], { encoding: "utf8" });
  const batches = JSON.parse(output);
  const rows = batches.flatMap((batch) => batch.results ?? []);
  assert.equal(rows.length, 1, "D1 state snapshot must return one row");
  const row = rows[0];
  return {
    users: JSON.parse(row.users_json).sort((a, b) => a.id - b.id),
    sessions: JSON.parse(row.sessions_json).sort((a, b) => a.id - b.id),
    password_change_audits: Number(row.password_change_audits),
    password_change_barrier_entries: Number(row.password_change_barrier_entries),
  };
}

async function changePassword(userId, sessionId, label, expectedStatus, barrierSlot = null) {
  const requestBody = {
    user_id: userId,
    session_id: sessionId,
    current_password: "poc-current-password",
    new_password: "poc-new-password",
  };
  if (barrierSlot !== null) requestBody.barrier_slot = barrierSlot;

  const response = await fetch(new URL("/__test/password-change", baseUrl), {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Origin: baseUrl,
      "Sec-Fetch-Site": "same-origin",
    },
    body: JSON.stringify(requestBody),
  });
  if (expectedStatus !== null) assert.equal(response.status, expectedStatus, label + " HTTP status");
  assert.equal(response.headers.has("set-cookie"), false, label + " must not issue a Cookie");
  const body = await response.json();
  assert.equal(body.ok, response.status === 200, label + " success field");
  if (response.status === 503) {
    assert.equal(body.error, "password_change_unavailable", label + " stable error");
    assert.equal(body.auth_version, null, label + " must not return an auth_version on failure");
  } else if (response.status === 409) {
    assert.equal(body.error, "password_change_conflict", label + " stable conflict");
    assert.equal(body.auth_version, null, label + " conflict must not return an auth_version");
  } else {
    assert.equal(response.status, 200, label + " must be success, conflict or unavailable");
    assert.equal(body.error, null, label + " error field");
    assert.equal(body.auth_version, 1, label + " increments auth_version exactly once");
  }
  assert.equal(JSON.stringify(body).includes("poc-current-password"), false, label + " must not echo current password");
  assert.equal(JSON.stringify(body).includes("poc-new-password"), false, label + " must not echo new password");
  return { status: response.status, body };
}

(async () => {
  const before = snapshot();

  // 审计 INSERT 失败：此前的 users UPDATE 必须回滚，不能留下部分改密。
  await changePassword(910002001, 910002011, "password.changed audit failure", 503);
  assert.deepEqual(snapshot(), before, "audit failure must roll back the user update and Session state");

  // Session 撤销失败：用户更新与审计 INSERT 也必须一并回滚。
  await changePassword(910002002, 910002021, "Session revoke failure", 503);
  assert.deepEqual(snapshot(), before, "Session revoke failure must roll back user update, audit and Session changes");

  // 成功路径：pending 激活、固定测试哈希写入、审计追加，全部旧 Session 撤销。
  await changePassword(910002003, 910002031, "successful D1 Batch", 200);
  const after = snapshot();
  const user = after.users.find((item) => item.id === 910002003);
  assert.deepEqual(
    {
      status: user.status,
      password_hash: user.password_hash,
      force_password_reset: user.force_password_reset,
      auth_version: user.auth_version,
    },
    {
      status: "active",
      password_hash: "poc-new-password-hash",
      force_password_reset: 0,
      auth_version: 1,
    },
  );
  const sessions = after.sessions.filter((item) => item.user_id === 910002003);
  assert.equal(sessions.length, 2, "fixture must contain two old Sessions");
  assert.ok(sessions.every((item) => item.revoked_at !== null), "all old Sessions must be revoked");
  assert.equal(after.password_change_audits, 1, "successful password change appends one audit");
  // 两个请求先通过 D1 屏障确认都读取 auth_version=0，再同时竞争同一旧版本。
  const concurrentResults = await Promise.all([
    changePassword(910002004, 910002041, "concurrent password change slot 1", null, 1),
    changePassword(910002004, 910002042, "concurrent password change slot 2", null, 2),
  ]);
  const afterRace = snapshot();
  const concurrentResponseSummary = concurrentResults.map(({ status, body }) => ({
    status,
    error: body.error,
    auth_version: body.auth_version,
  }));
  const concurrentUserAfterRace = afterRace.users.find((item) => item.id === 910002004);
  assert.deepEqual(
    concurrentResults.map((item) => item.status).sort((a, b) => a - b),
    [200, 409],
    "same expected auth_version must produce exactly one winner and one Conflict; " + JSON.stringify({
      responses: concurrentResponseSummary,
      barrier_entries: afterRace.password_change_barrier_entries,
      auth_version: concurrentUserAfterRace?.auth_version ?? null,
      password_change_audits: afterRace.password_change_audits,
      revoked_old_sessions: afterRace.sessions
        .filter((item) => item.user_id === 910002004)
        .every((item) => item.revoked_at !== null),
    }),
  );
  const loser = concurrentResults.find((item) => item.status === 409);
  assert.ok(loser, "one concurrent request must lose with Conflict");
  assert.equal(loser.body.error, "password_change_conflict");
  assert.equal(loser.body.auth_version, null);
  const concurrentUser = afterRace.users.find((item) => item.id === 910002004);
  assert.deepEqual(
    {
      status: concurrentUser.status,
      password_hash: concurrentUser.password_hash,
      force_password_reset: concurrentUser.force_password_reset,
      auth_version: concurrentUser.auth_version,
    },
    {
      status: "active",
      password_hash: "poc-new-password-hash",
      force_password_reset: 0,
      auth_version: 1,
    },
    "concurrent race must commit exactly one credential version",
  );
  const concurrentSessions = afterRace.sessions.filter((item) => item.user_id === 910002004);
  assert.equal(concurrentSessions.length, 2, "concurrent fixture must contain two old Sessions");
  assert.ok(concurrentSessions.every((item) => item.revoked_at !== null),
    "the winning Batch must revoke every old Session");
  assert.equal(afterRace.password_change_audits, 2,
    "initial success and exactly one concurrent winner must append two audits");
  assert.equal(afterRace.password_change_barrier_entries, 2,
    "both concurrent requests must reach the read barrier before either can commit");
  process.stdout.write("Password-change D1 Batch rollback, success and concurrent single-winner smoke passed.\n");
})().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
NODE

stop_wrangler
