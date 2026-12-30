import assert from "node:assert/strict";
import test from "node:test";

import { validateAnalytics } from "./validate-cloudflare-analytics.mjs";

const expectedScriptName = "teamwork-auth-benchmark-424242-2-pbkdf2-webcrypto";

function validAnalytics() {
  return {
    data: {
      viewer: {
        accounts: [
          {
            workersInvocationsAdaptive: [
              {
                dimensions: {
                  scriptName: expectedScriptName,
                  previewSlug: "preview-424242-2",
                  status: "success",
                },
                avg: { sampleInterval: 1 },
                sum: { requests: 541, errors: 0 },
                quantiles: {
                  cpuTimeP50: 3200,
                  cpuTimeP95: 6500,
                  cpuTimeP99: 7000,
                  wallTimeP50: 4,
                  wallTimeP95: 8,
                  wallTimeP99: 9,
                  memoryUsageBytesP999: 64 * 1024 * 1024,
                },
                max: { cpuTime: 9000 },
              },
            ],
          },
        ],
      },
    },
  };
}

const options = {
  algorithm: "pbkdf2-webcrypto",
  expectedScriptName,
};

test("accepts a complete unique success group under all resource limits", () => {
  const metrics = validateAnalytics(validAnalytics(), options);

  assert.equal(metrics.algorithm, "pbkdf2-webcrypto");
  assert.equal(metrics.scriptName, expectedScriptName);
  assert.equal(metrics.requests, 541);
  assert.equal(metrics.errors, 0);
  assert.equal(metrics.cpuTimeUs.p95, 6500);
  assert.equal(metrics.cpuTimeUs.max, 9000);
  assert.equal(metrics.memoryUsageBytesP999, 64 * 1024 * 1024);
});

test("rejects Cloudflare GraphQL errors", () => {
  const data = validAnalytics();
  data.errors = [{ message: "synthetic GraphQL error" }];
  assert.throws(() => validateAnalytics(data, options), /GraphQL 返回错误/);
});

test("rejects a missing or duplicated Analytics status group", () => {
  const missing = validAnalytics();
  missing.data.viewer.accounts[0].workersInvocationsAdaptive = [];
  assert.throws(() => validateAnalytics(missing, options), /状态分组/);

  const duplicated = validAnalytics();
  duplicated.data.viewer.accounts[0].workersInvocationsAdaptive.push(
    structuredClone(duplicated.data.viewer.accounts[0].workersInvocationsAdaptive[0]),
  );
  assert.throws(() => validateAnalytics(duplicated, options), /状态分组/);
});

test("rejects a missing Preview slug", () => {
  const data = validAnalytics();
  delete data.data.viewer.accounts[0].workersInvocationsAdaptive[0].dimensions.previewSlug;
  assert.throws(() => validateAnalytics(data, options), /Preview slug/);
});

test("rejects a Worker name that does not match this exact run and algorithm", () => {
  const data = validAnalytics();
  data.data.viewer.accounts[0].workersInvocationsAdaptive[0].dimensions.scriptName =
    "teamwork-auth-benchmark-424242-1-pbkdf2-webcrypto";
  assert.throws(() => validateAnalytics(data, options), /Worker 名称不匹配/);
});

test("rejects any non-success invocation group", () => {
  const data = validAnalytics();
  data.data.viewer.accounts[0].workersInvocationsAdaptive[0].dimensions.status = "cpu_exceeded";
  assert.throws(() => validateAnalytics(data, options), /非 success invocation/);
});

test("rejects fewer than 541 requests", () => {
  const data = validAnalytics();
  data.data.viewer.accounts[0].workersInvocationsAdaptive[0].sum.requests = 540;
  assert.throws(() => validateAnalytics(data, options), /请求样本不足/);
});

test("rejects missing or non-zero error counts", () => {
  const missing = validAnalytics();
  delete missing.data.viewer.accounts[0].workersInvocationsAdaptive[0].sum.errors;
  assert.throws(() => validateAnalytics(missing, options), /Analytics errors 缺失/);

  const nonZero = validAnalytics();
  nonZero.data.viewer.accounts[0].workersInvocationsAdaptive[0].sum.errors = 1;
  assert.throws(() => validateAnalytics(nonZero, options), /errors 非零/);
});

test("rejects incomplete Analytics sampling", () => {
  const data = validAnalytics();
  data.data.viewer.accounts[0].workersInvocationsAdaptive[0].avg.sampleInterval = 2;
  assert.throws(() => validateAnalytics(data, options), /sampleInterval 不为 1/);
});

test("rejects CPU P95 above the 7 ms target or missing", () => {
  const excessive = validAnalytics();
  excessive.data.viewer.accounts[0].workersInvocationsAdaptive[0].quantiles.cpuTimeP95 = 7001;
  assert.throws(() => validateAnalytics(excessive, options), /CPU P95 超过/);

  const missing = validAnalytics();
  delete missing.data.viewer.accounts[0].workersInvocationsAdaptive[0].quantiles.cpuTimeP95;
  assert.throws(() => validateAnalytics(missing, options), /CPU P95 缺失/);
});

test("rejects maximum CPU above 10 ms or missing", () => {
  const excessive = validAnalytics();
  excessive.data.viewer.accounts[0].workersInvocationsAdaptive[0].max.cpuTime = 10001;
  assert.throws(() => validateAnalytics(excessive, options), /最大 CPU 超过/);

  const missing = validAnalytics();
  delete missing.data.viewer.accounts[0].workersInvocationsAdaptive[0].max.cpuTime;
  assert.throws(() => validateAnalytics(missing, options), /最大 CPU 缺失/);
});

test("rejects isolate memory P999 above 128 MiB or missing", () => {
  const excessive = validAnalytics();
  excessive.data.viewer.accounts[0].workersInvocationsAdaptive[0].quantiles.memoryUsageBytesP999 =
    134217729;
  assert.throws(() => validateAnalytics(excessive, options), /memory P999 超过/);

  const missing = validAnalytics();
  delete missing.data.viewer.accounts[0].workersInvocationsAdaptive[0].quantiles.memoryUsageBytesP999;
  assert.throws(() => validateAnalytics(missing, options), /memory P999 缺失/);
});

test("rejects a non-object response and missing invocation metadata", () => {
  assert.throws(() => validateAnalytics(null, options), /响应不是对象/);
  assert.throws(() => validateAnalytics(validAnalytics(), {
    algorithm: "",
    expectedScriptName,
  }), /缺少本次 benchmark/);
});


test("rejects coercible, negative, fractional and non-finite metric values", () => {
  const invalidCases = [
    ["string request count", (data) => { data.data.viewer.accounts[0].workersInvocationsAdaptive[0].sum.requests = "541"; }, /非负安全整数/],
    ["fractional request count", (data) => { data.data.viewer.accounts[0].workersInvocationsAdaptive[0].sum.requests = 541.5; }, /非负安全整数/],
    ["boolean error count", (data) => { data.data.viewer.accounts[0].workersInvocationsAdaptive[0].sum.errors = false; }, /非负安全整数/],
    ["negative error count", (data) => { data.data.viewer.accounts[0].workersInvocationsAdaptive[0].sum.errors = -1; }, /非负安全整数/],
    ["string sample interval", (data) => { data.data.viewer.accounts[0].workersInvocationsAdaptive[0].avg.sampleInterval = "1"; }, /非负有限数值/],
    ["negative sample interval", (data) => { data.data.viewer.accounts[0].workersInvocationsAdaptive[0].avg.sampleInterval = -1; }, /非负有限数值/],
    ["string CPU P95", (data) => { data.data.viewer.accounts[0].workersInvocationsAdaptive[0].quantiles.cpuTimeP95 = "6500"; }, /非负有限数值/],
    ["negative CPU P95", (data) => { data.data.viewer.accounts[0].workersInvocationsAdaptive[0].quantiles.cpuTimeP95 = -1; }, /非负有限数值/],
    ["boolean maximum CPU", (data) => { data.data.viewer.accounts[0].workersInvocationsAdaptive[0].max.cpuTime = true; }, /非负有限数值/],
    ["negative maximum CPU", (data) => { data.data.viewer.accounts[0].workersInvocationsAdaptive[0].max.cpuTime = -1; }, /非负有限数值/],
    ["negative isolate memory P999", (data) => { data.data.viewer.accounts[0].workersInvocationsAdaptive[0].quantiles.memoryUsageBytesP999 = -1; }, /非负有限数值/],
    ["non-finite isolate memory P999", (data) => { data.data.viewer.accounts[0].workersInvocationsAdaptive[0].quantiles.memoryUsageBytesP999 = Infinity; }, /非负有限数值/],
  ];

  for (const [description, mutate, expectedError] of invalidCases) {
    const data = validAnalytics();
    mutate(data);
    assert.throws(() => validateAnalytics(data, options), expectedError, description);
  }
});

test("rejects retired algorithms and malformed or mismatched Worker names", () => {
  for (const algorithm of ["argon2id", "scrypt"]) {
    assert.throws(
      () => validateAnalytics(validAnalytics(), { algorithm, expectedScriptName }),
      /有效算法/,
    );
  }
  assert.throws(
    () => validateAnalytics(validAnalytics(), {
      algorithm: "pbkdf2-webcrypto",
      expectedScriptName: "teamwork-auth-benchmark-424242-2-argon2id",
    }),
    /Worker 名称/,
  );
});

test("rejects an Analytics row from another Preview slug", () => {
  assert.throws(
    () => validateAnalytics(validAnalytics(), {
      ...options,
      expectedPreviewSlug: "another-run-preview",
    }),
    /Preview slug 与本次运行不匹配/,
  );
  assert.doesNotThrow(
    () => validateAnalytics(validAnalytics(), {
      ...options,
      expectedPreviewSlug: "preview-424242-2",
    }),
  );
});
