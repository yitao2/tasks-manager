import assert from "node:assert/strict";
import test from "node:test";

import { applyBenchmarkWorkerName, validateBenchmarkWranglerConfig } from "./apply-benchmark-worker-name.mjs";

const baseConfig = [
  'name = "teamwork-auth-benchmark"',
  'main = "build/worker/shim.mjs"',
  'compatibility_date = "2026-12-28"',
  "workers_dev = false",
  "preview_urls = false",
  "",
  "[previews.observability]",
  "enabled = true",
  "",
].join("\n");

test("accepts the allowlisted Preview Observability switch without resource bindings", () => {
  assert.equal(validateBenchmarkWranglerConfig(baseConfig), true);
});

test("replaces only the base name with the current Run ID, Attempt and PBKDF2 algorithm", () => {
  const updated = applyBenchmarkWorkerName(
    baseConfig,
    "teamwork-auth-benchmark-52215952173-2-pbkdf2-webcrypto",
  );

  assert.match(updated, /^name = "teamwork-auth-benchmark-52215952173-2-pbkdf2-webcrypto"$/m);
  assert.match(updated, /^main = "build\/worker\/shim\.mjs"$/m);
  assert.match(updated, /^workers_dev = false$/m);
  assert.match(updated, /^preview_urls = false$/m);
  assert.match(updated, /^\[previews\.observability\]$/m);
  assert.match(updated, /^enabled = true$/m);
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
    () => applyBenchmarkWorkerName(baseConfig.replace(/^name = .*\n/m, ""), "teamwork-auth-benchmark-123-2-pbkdf2-webcrypto"),
    /缺少必需根配置项|必须且只能出现一次/,
  );
  const originalLines = baseConfig.split("\n");
  const duplicated = [
    originalLines[0],
    originalLines[0],
    ...originalLines.slice(1),
  ].join("\n");
  assert.throws(
    () => applyBenchmarkWorkerName(duplicated, "teamwork-auth-benchmark-123-2-pbkdf2-webcrypto"),
    /未批准或重复/,
  );
});

test("rejects any additional root setting, binding table or non-observability section", () => {
  const invalidConfigs = [
    baseConfig + 'vars = { TOKEN = "x" }\n',
    baseConfig + '\n[vars]\nENV = "preview"\n',
    baseConfig + '\n[[d1_databases]]\nbinding = "DB"\n',
    baseConfig + '\n[previews.d1_databases]\nbinding = "DB"\n',
    baseConfig + '\n[previews.observability.logs]\nenabled = true\n',
    baseConfig + '\n[previews.observability]\nenabled = true\n',
  ];
  for (const invalid of invalidConfigs) {
    assert.throws(() => validateBenchmarkWranglerConfig(invalid));
  }
});

test("requires Preview Observability to be enabled exactly once and without other settings", () => {
  assert.throws(
    () => validateBenchmarkWranglerConfig(baseConfig.replace("[previews.observability]\nenabled = true\n", "")),
    /必须且只能显式启用/,
  );
  assert.throws(
    () => validateBenchmarkWranglerConfig(baseConfig.replace("enabled = true", "enabled = false")),
    /enabled = true/,
  );
  assert.throws(
    () => validateBenchmarkWranglerConfig(baseConfig + "enabled = true\n"),
    /Preview Observability|enabled = true/,
  );
  assert.throws(
    () => validateBenchmarkWranglerConfig(baseConfig + "persist = true\n"),
    /Preview Observability|enabled = true/,
  );
});

test("isolates workflow reruns by their distinct Run Attempt", () => {
  const attemptOne = applyBenchmarkWorkerName(baseConfig, "teamwork-auth-benchmark-52215952173-1-pbkdf2-webcrypto");
  const attemptTwo = applyBenchmarkWorkerName(baseConfig, "teamwork-auth-benchmark-52215952173-2-pbkdf2-webcrypto");
  assert.notEqual(attemptOne, attemptTwo);
  assert.match(attemptOne, /52215952173-1-pbkdf2-webcrypto/);
  assert.match(attemptTwo, /52215952173-2-pbkdf2-webcrypto/);
});
