import assert from "node:assert/strict";
import test from "node:test";

import { queryPreviewAnalytics } from "./query-preview-analytics.mjs";

const metadata = {
  workerName: "teamwork-auth-benchmark-4242-1-pbkdf2-webcrypto",
  previewSlug: "kdf-4242-1",
  previewUrl: "https://kdf-4242-teamwork-auth-benchmark-4242-1-pbkdf2-webcrypto.example.workers.dev",
  startedAt: "2026-12-30T13:00:00Z",
  endedAt: "2026-12-30T13:10:00Z",
};

function validPayload() {
  return {
    data: {
      viewer: {
        accounts: [{
          workersInvocationsAdaptive: [{
            dimensions: {
              datetime: "2026-12-30T13:05:00Z",
              scriptName: metadata.workerName,
              previewSlug: metadata.previewSlug,
              status: "success",
            },
            avg: { sampleInterval: 1 },
            sum: { requests: 541, errors: 0 },
            quantiles: {
              cpuTimeP50: 3000,
              cpuTimeP95: 6500,
              cpuTimeP99: 7000,
              wallTimeP50: 5,
              wallTimeP95: 8,
              wallTimeP99: 9,
              memoryUsageBytesP999: 64 * 1024 * 1024,
            },
            max: { cpuTime: 9000 },
          }],
        }],
      },
    },
  };
}

test("queries exact Preview Worker and validates the returned slug", async () => {
  let calls = 0;
  let requestBody;
  const metrics = await queryPreviewAnalytics({
    accountTag: "0123456789abcdef0123456789abcdef",
    token: "synthetic-token",
    metadata,
    maxAttempts: 2,
    sleepImpl: async () => {},
    fetchImpl: async (_url, init) => {
      calls += 1;
      requestBody = JSON.parse(init.body);
      return {
        ok: true,
        status: 200,
        json: async () => calls === 1
          ? { data: { viewer: { accounts: [{ workersInvocationsAdaptive: [] }] } } }
          : validPayload(),
      };
    },
  });
  assert.equal(calls, 2);
  assert.match(requestBody.query, /isPreview: 1/);
  assert.match(requestBody.query, /dimensions \\{ scriptName previewSlug status \\}/);
  assert.doesNotMatch(requestBody.query, /dimensions \\{[^}]*datetime/);
  assert.equal(requestBody.variables.scriptName, metadata.workerName);
  assert.equal(requestBody.variables.start, metadata.startedAt);
  assert.equal(requestBody.variables.end, metadata.endedAt);
  assert.equal(metrics.previewSlug, metadata.previewSlug);
  assert.equal(metrics.requests, 541);
});

test("fails closed when Preview Analytics remains empty", async () => {
  await assert.rejects(
    queryPreviewAnalytics({
      accountTag: "0123456789abcdef0123456789abcdef",
      token: "synthetic-token",
      metadata,
      maxAttempts: 2,
      sleepImpl: async () => {},
      fetchImpl: async () => ({
        ok: true,
        status: 200,
        json: async () => ({ data: { viewer: { accounts: [{ workersInvocationsAdaptive: [] }] } } }),
      }),
    }),
    /没有匹配的 invocation rows/,
  );
});

test("rejects malformed metadata and GraphQL errors", async () => {
  await assert.rejects(
    queryPreviewAnalytics({
      accountTag: "bad",
      token: "synthetic-token",
      metadata,
      fetchImpl: async () => { throw new Error("must not fetch"); },
    }),
    /Account ID/,
  );
  await assert.rejects(
    queryPreviewAnalytics({
      accountTag: "0123456789abcdef0123456789abcdef",
      token: "synthetic-token",
      metadata: { ...metadata, previewSlug: "other-preview" },
      fetchImpl: async () => { throw new Error("must not fetch"); },
    }),
    /metadata 不完整/,
  );
  await assert.rejects(
    queryPreviewAnalytics({
      accountTag: "0123456789abcdef0123456789abcdef",
      token: "synthetic-token",
      metadata,
      fetchImpl: async () => ({
        ok: true,
        status: 200,
        json: async () => ({ errors: [{ message: "denied" }] }),
      }),
    }),
    /GraphQL error/,
  );
});
