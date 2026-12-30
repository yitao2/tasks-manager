import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

import { validateAnalytics } from "./validate-cloudflare-analytics.mjs";

const ENDPOINT = "https://api.cloudflare.com/client/v4/graphql";
const QUERY = `
query PreviewKdfMetrics(
  $accountTag: String!,
  $scriptName: String!,
  $start: Time!,
  $end: Time!
) {
  viewer {
    accounts(filter: { accountTag: $accountTag }) {
      workersInvocationsAdaptive(
        limit: 100,
        filter: {
          scriptName: $scriptName,
          isPreview: 1,
          datetime_geq: $start,
          datetime_leq: $end
        }
      ) {
        dimensions { datetime scriptName previewSlug status }
        avg { sampleInterval }
        sum { requests errors }
        quantiles {
          cpuTimeP50 cpuTimeP95 cpuTimeP99
          wallTimeP50 wallTimeP95 wallTimeP99
          memoryUsageBytesP999
        }
        max { cpuTime }
      }
    }
  }
}`;

/**
 * 按精确 Worker 名称和时间窗查询 Preview Metrics，并校验唯一 Preview slug。
 * @param {{accountTag:string,token:string,metadata:object,fetchImpl?:typeof fetch,sleepImpl?:(ms:number)=>Promise<void>,maxAttempts?:number}} options 查询配置。
 * @returns {Promise<object>} 通过资源门禁的指标摘要。
 */
export async function queryPreviewAnalytics({
  accountTag,
  token,
  metadata,
  fetchImpl = fetch,
  sleepImpl = (ms) => new Promise((resolveSleep) => setTimeout(resolveSleep, ms)),
  maxAttempts = 8,
}) {
  if (typeof accountTag !== "string" || !/^[a-f0-9]{32}$/i.test(accountTag)) {
    throw new Error("Cloudflare Account ID 缺失或格式无效");
  }
  if (typeof token !== "string" || token.length === 0) {
    throw new Error("Cloudflare Analytics Token 缺失");
  }
  const { workerName, previewSlug, startedAt, endedAt } = metadata ?? {};
  if (
    typeof workerName !== "string" ||
    !/^teamwork-auth-benchmark-\d+-[1-9]\d*-pbkdf2-webcrypto$/.test(workerName) ||
    typeof previewSlug !== "string" ||
    !/^kdf-\d+-[1-9]\d*$/.test(previewSlug) ||
    typeof startedAt !== "string" ||
    typeof endedAt !== "string" ||
    !Number.isFinite(Date.parse(startedAt)) ||
    !Number.isFinite(Date.parse(endedAt)) ||
    Date.parse(startedAt) >= Date.parse(endedAt)
  ) {
    throw new Error("Preview Analytics metadata 不完整或不匹配");
  }

  const variables = {
    accountTag,
    scriptName: workerName,
    start: startedAt,
    end: endedAt,
  };
  let lastRows = [];
  for (let attempt = 1; attempt <= maxAttempts; attempt += 1) {
    const response = await fetchImpl(ENDPOINT, {
      method: "POST",
      headers: {
        Authorization: "Bearer " + token,
        "Content-Type": "application/json",
      },
      body: JSON.stringify({ query: QUERY, variables }),
      signal: AbortSignal.timeout(30_000),
    });
    if (!response.ok) throw new Error("Cloudflare Analytics HTTP " + response.status);
    const payload = await response.json();
    if (Array.isArray(payload.errors) && payload.errors.length > 0) {
      throw new Error("Cloudflare Analytics GraphQL error: " + payload.errors.map((item) => item.message).join("; "));
    }
    lastRows = payload.data?.viewer?.accounts?.[0]?.workersInvocationsAdaptive ?? [];
    if (!Array.isArray(lastRows)) throw new Error("Cloudflare Analytics rows 格式无效");
    if (lastRows.length > 0) {
      return validateAnalytics(payload, {
        algorithm: "pbkdf2-webcrypto",
        expectedScriptName: workerName,
        expectedPreviewSlug: previewSlug,
      });
    }
    if (attempt < maxAttempts) await sleepImpl(15_000);
  }
  throw new Error("Preview Analytics 在重试窗口内没有匹配的 invocation rows；rows=" + lastRows.length);
}

const invokedPath = process.argv[1] ? pathToFileURL(resolve(process.argv[1])).href : "";
if (invokedPath && import.meta.url === invokedPath) {
  const metadataPath = process.env.PREVIEW_METADATA_FILE;
  const outputPath = process.env.ANALYTICS_OUTPUT_FILE;
  if (!metadataPath || !outputPath) throw new Error("PREVIEW_METADATA_FILE / ANALYTICS_OUTPUT_FILE 缺失");
  const metadata = JSON.parse(readFileSync(resolve(metadataPath), "utf8"));
  const metrics = await queryPreviewAnalytics({
    accountTag: process.env.CLOUDFLARE_ACCOUNT_ID,
    token: process.env.CLOUDFLARE_API_TOKEN,
    metadata,
  });
  writeFileSync(resolve(outputPath), JSON.stringify(metrics, null, 2) + "\n", { mode: 0o600 });
  process.stdout.write(JSON.stringify(metrics) + "\n");
}
