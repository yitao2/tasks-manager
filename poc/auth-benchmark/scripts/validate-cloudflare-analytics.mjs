import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

/**
 * 校验当前一次性 KDF Remote Dev 的 Cloudflare Analytics 汇总。
 * 缺少样本、混入其他 Worker、非成功调用或指标超限时一律失败关闭。
 *
 * @param {unknown} data Cloudflare GraphQL JSON 响应。
 * @param {{algorithm: string, expectedScriptName: string}} options 本次授权算法和精确 Worker 名称。
 * @returns {Record<string, unknown>} 可归档的最小指标摘要。
 */
export function validateAnalytics(data, { algorithm, expectedScriptName }) {
  if (!data || typeof data !== "object" || Array.isArray(data)) {
    throw new Error("Cloudflare Analytics 响应不是对象");
  }
  if (Array.isArray(data.errors) && data.errors.length > 0) {
    throw new Error("Cloudflare GraphQL 返回错误：" + JSON.stringify(data.errors));
  }
  if (!algorithm || !expectedScriptName) {
    throw new Error("缺少本次 benchmark 算法或精确 Worker 名称");
  }

  const rows = data.data?.viewer?.accounts?.[0]?.workersInvocationsAdaptive ?? [];
  if (!Array.isArray(rows) || rows.length !== 1) {
    throw new Error("Analytics 状态分组不唯一或缺失，不能合并计算 P95");
  }

  const row = rows[0];
  const dimensions = row?.dimensions ?? {};
  const sum = row?.sum ?? {};
  const quantiles = row?.quantiles ?? {};
  const max = row?.max ?? {};

  if (dimensions.scriptName !== expectedScriptName) {
    throw new Error("Analytics Worker 名称不匹配");
  }
  if (dimensions.status !== "success") {
    throw new Error("存在非 success invocation：" + String(dimensions.status));
  }

  const asFiniteNumber = (value, label) => {
    if (value === null || value === undefined || value === "") {
      throw new Error(label + " 缺失");
    }
    const number = Number(value);
    if (!Number.isFinite(number)) {
      throw new Error(label + " 不是有限数值");
    }
    return number;
  };

  const requests = asFiniteNumber(sum.requests, "Analytics requests");
  if (requests < 541) {
    throw new Error("Analytics 请求样本不足 541");
  }

  const errors = asFiniteNumber(sum.errors, "Analytics errors");
  if (errors !== 0) {
    throw new Error("Analytics errors 非零");
  }

  const sampleInterval = asFiniteNumber(row?.avg?.sampleInterval, "Analytics sampleInterval");
  if (sampleInterval !== 1) {
    throw new Error("Analytics sampleInterval 不为 1，不能证明完整样本");
  }

  const cpuP95 = asFiniteNumber(quantiles.cpuTimeP95, "CPU P95");
  if (cpuP95 > 7000) {
    throw new Error("CPU P95 超过 7 ms");
  }

  const maxCpu = asFiniteNumber(max.cpuTime, "最大 CPU");
  if (maxCpu > 10000) {
    throw new Error("最大 CPU 超过 10 ms");
  }

  const memoryBytesP999 = asFiniteNumber(
    quantiles.memoryUsageBytesP999,
    "isolate memory P999",
  );
  if (memoryBytesP999 > 134217728) {
    throw new Error("isolate memory P999 超过 128 MiB");
  }

  return {
    algorithm,
    scriptName: dimensions.scriptName,
    status: dimensions.status,
    sampleInterval,
    requests,
    errors,
    cpuTimeUs: {
      p50: quantiles.cpuTimeP50 ?? null,
      p95: cpuP95,
      p99: quantiles.cpuTimeP99 ?? null,
      max: maxCpu,
    },
    wallTimeUs: {
      p50: quantiles.wallTimeP50 ?? null,
      p95: quantiles.wallTimeP95 ?? null,
      p99: quantiles.wallTimeP99 ?? null,
    },
    memoryUsageBytesP999: memoryBytesP999,
  };
}

const invokedPath = process.argv[1] ? pathToFileURL(resolve(process.argv[1])).href : "";
if (invokedPath && import.meta.url === invokedPath) {
  const analyticsFile = process.env.ANALYTICS_FILE;
  const algorithm = process.env.ALGORITHM;
  const expectedScriptName = process.env.EXPECTED_SCRIPT_NAME;
  if (!analyticsFile) throw new Error("缺少 ANALYTICS_FILE");
  const data = JSON.parse(readFileSync(analyticsFile, "utf8"));
  const metrics = validateAnalytics(data, { algorithm, expectedScriptName });
  process.stdout.write(JSON.stringify(metrics) + "\n");
}
