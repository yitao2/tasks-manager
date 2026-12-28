#!/usr/bin/env bash
set -euo pipefail

port="${KDF_CANDIDATE_PORT:-8789}"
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
    echo "KDF candidate Worker Runtime smoke failed; Wrangler log tail:" >&2
    tail -n 200 "$log_file" >&2 || true
  fi
  stop_wrangler
  rm -rf "$state_dir"
  rm -f "$log_file"
}
trap cleanup EXIT

if ! grep -Fq 'poc-kdf-tests = []' "$worker_dir/Cargo.toml"; then
  echo "poc-kdf-tests must remain an explicit, non-default Cargo feature." >&2
  exit 1
fi
if ! grep -Fq '#[cfg(feature = "poc-kdf-tests")]' "$worker_dir/src/app.rs"; then
  echo "The KDF candidate HTTP test module must be compile-time gated." >&2
  exit 1
fi
if ! grep -Fq 'WorkerPbkdf2Candidate' "$worker_dir/src/kdf_test_api.rs"; then
  echo "The isolated KDF test route must call the production candidate adapter." >&2
  exit 1
fi
if ! grep -Fq 'closure::Closure' "$worker_dir/src/kdf_test_api.rs"; then
  echo "KDF failure-injection mocks must use compile-time wasm-bindgen Closures." >&2
  exit 1
fi
if grep -Eq 'Function::new(_no_args|_with_args)?\\(' "$worker_dir/src/kdf_test_api.rs"; then
  echo "KDF failure-injection mocks must not use dynamic JavaScript Function constructors in Workers." >&2
  exit 1
fi

npx wrangler d1 migrations apply DB --local --persist-to "$state_dir"

WORKER_BUILD_BIN="$script_dir/worker-build-poc-kdf-tests.sh" \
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
  echo "Feature-gated local KDF Worker did not become ready within 60 seconds." >&2
  exit 1
fi

node --input-type=commonjs - "$base_url" <<'NODE'
const assert = require("node:assert/strict");
const baseUrl = process.argv[2];

(async () => {
  const response = await fetch(new URL("/__test/kdf-candidate", baseUrl), {
    headers: { Accept: "application/json" },
  });
  const raw = await response.text();
  assert.equal(
    response.status,
    200,
    `KDF candidate Worker smoke must return HTTP 200; received ${response.status}: ${raw.slice(0, 4_000)}`,
  );
  assert.equal(response.headers.get("set-cookie"), null,
    "KDF candidate smoke must not issue a Session Cookie");
  assert.doesNotMatch(raw, /synthetic-kdf-round-trip-password-v1|\$teamwork\$pbkdf2/,
    "KDF candidate smoke must not expose synthetic plaintext or stored hashes");
  const body = JSON.parse(raw);
  const expected = [
    "randomized_salt",
    "versioned_hash_format",
    "correct_password_verified",
    "incorrect_password_rejected",
    "unknown_account_dummy_verification",
    "corrupt_hash_rejected",
    "initial_credential_round_trip",
    "csprng_failure_unavailable",
    "import_key_failure_unavailable",
    "derive_bits_failure_unavailable",
  ];
  assert.equal(body.ok, true, "all KDF candidate checks must pass");
  for (const field of expected) assert.equal(body[field], true, field + " must pass");
  assert.deepEqual(Object.keys(body).sort(), ["ok", ...expected].sort(),
    "KDF smoke response must contain only non-secret boolean checks");
  process.stdout.write("Production PBKDF2 candidate Worker Runtime round-trip smoke passed.\n");
})().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
NODE

stop_wrangler
