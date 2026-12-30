import assert from "node:assert/strict";
import test from "node:test";

import { applyBenchmarkWorkerName } from "./apply-benchmark-worker-name.mjs";

const baseConfig = [
  'name = "teamwork-auth-benchmark"',
  'main = "build/worker/shim.mjs"',
  'compatibility_date = "2026-12-28"',
  "workers_dev = false",
  "preview_urls = false",
  "",
].join("\n");

test("replaces only the base name with the current Run ID, Attempt and PBKDF2 algorithm", () => {
  const updated = applyBenchmarkWorkerName(
    baseConfig,
    "teamwork-auth-benchmark-52215952173-2-pbkdf2-webcrypto",
  );

  assert.match(updated, /^name = "teamwork-auth-benchmark-52215952173-2-pbkdf2-webcrypto"$/m);
  assert.match(updated, /^main = "build\/worker\/shim\.mjs"$/m);
  assert.match(updated, /^workers_dev = false$/m);
  assert.match(updated, /^preview_urls = false$/m);
});

test("rejects a worker name from another run, missing Run Attempt or retired algorithm", () => {
  assert.throws(
    () => applyBenchmarkWorkerName(baseConfig, "teamwork-auth-benchmark-123-2-scrypt"),
    /白名单/,
  );
  assert.throws(
    () => applyBenchmarkWorkerName(baseConfig, "teamwork-auth-benchmark-123-pbkdf2-webcrypto"),
    /白名单/,
  );
  assert.throws(
    () => applyBenchmarkWorkerName(baseConfig, "teamwork-auth-benchmark-123-2-pbkdf2-webcrypto-extra"),
    /白名单/,
  );
});

test("rejects a missing or duplicated base name instead of guessing", () => {
  assert.throws(
    () => applyBenchmarkWorkerName('main = "worker.mjs"\n', "teamwork-auth-benchmark-123-2-pbkdf2-webcrypto"),
    /必须且只能出现一次/,
  );
  const duplicated = baseConfig + 'name = "teamwork-auth-benchmark"\n';
  assert.throws(
    () => applyBenchmarkWorkerName(duplicated, "teamwork-auth-benchmark-123-2-pbkdf2-webcrypto"),
    /必须且只能出现一次/,
  );
});


test("isolates workflow reruns by their distinct Run Attempt", () => {
  const attemptOne = applyBenchmarkWorkerName(baseConfig, "teamwork-auth-benchmark-52215952173-1-pbkdf2-webcrypto");
  const attemptTwo = applyBenchmarkWorkerName(baseConfig, "teamwork-auth-benchmark-52215952173-2-pbkdf2-webcrypto");
  assert.notEqual(attemptOne, attemptTwo);
  assert.match(attemptOne, /52215952173-1-pbkdf2-webcrypto/);
  assert.match(attemptTwo, /52215952173-2-pbkdf2-webcrypto/);
});
