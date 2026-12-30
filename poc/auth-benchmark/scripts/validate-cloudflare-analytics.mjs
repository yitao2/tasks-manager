import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const ALLOWED_ALGORITHMS = new Set(["pbkdf2-webcrypto"]);
const WORKER_NAME_PATTERN = /^teamwork-auth-benchmark-\d+-[1-9]\d*-(pbkdf2-webcrypto)$/;

/**
 * 校验当前一次性 KDF Remote Dev 的 Cloudflare Analytics 汇总。
 * 缺少样本、混入其他 Worker、非成功调用或指标超限时一律失败关闭。
 *
 * @param {unknown} data Cloudflare GraphQL JSON 响应。
 * @param {{algorithm: string, expectedScriptName: string}} options 本次授权算法和精确 Worker 名称。
 * @returns {Record<string, unknown>} 可归档的最小指标摘要。
 */
export function validateAnalytics(data, { algorithm, expectedScriptName, expectedPreviewSlug } = {}) {
  if (!data || typeof data !== "object" || Array.isArray(data)) {
    throw new Error("Cloudflare Analytics 响应不是对象");
  }
  if (data.errors !== null && data.errors !== undefined && !Array.isArray(data.errors)) {
    throw new Error("Cloudflare GraphQL errors 字段格式异常");
  }
  if (Array.isArray(data.errors) && data.errors.length > 0) {
    throw new Error("Cloudflare GraphQL 返回错误：" + JSON.stringify(data.errors));
  }
  if (
    typeof algorithm !== "string" ||
    !ALLOWED_ALGORITHMS.has(algorithm) ||
    typeof expectedScriptName !== "string"
  ) {
    throw new Error("缺少本次 benchmark 的有效算法或精确 Worker 名称");
  }

  const nameMatch = WORKER_NAME_PATTERN.exec(expectedScriptName);
  if (!nameMatch || nameMatch[1] !== algorithm) {
    throw new Error("预期 Worker 名称与算法不匹配");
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
  if (typeof dimensions.previewSlug !== "string" || dimensions.previewSlug.trim() === "") {
    throw new Error("Analytics Preview slug 缺失");
  }
  if (expectedPreviewSlug !== undefined && dimensions.previewSlug !== expectedPreviewSlug) {
    throw new Error("Analytics Preview slug 与本次运行不匹配");
  }
  if (dimensions.status !== "success") {
    throw new Error("存在非 success invocation：" + String(dimensions.status));
  }

  const asNonNegativeNumber = (value, label) => {
    if (value === null || value === undefined || value === "") {
      throw new Error(label + " 缺失");
    }
    if (typeof value !== "number" || !Number.isFinite(value) || value < 0) {
      throw new Error(label + " 必须是非负有限数值");
    }
    return value;
  };

  const asNonNegativeInteger = (value, label) => {
    if (value === null || value === undefined || value === "") {
      throw new Error(label + " 缺失");
    }
    if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 0) {
      throw new Error(label + " 必须是非负安全整数");
    }
    return value;
  };

  const requests = asNonNegativeInteger(sum.requests, "Analytics requests");
  if (requests < 541) {
    throw new Error("Analytics 请求样本不足 541");
  }

  const errors = asNonNegativeInteger(sum.errors, "Analytics errors");
  if (errors !== 0) {
    throw new Error("Analytics errors 非零");
  }

  const sampleInterval = asNonNegativeNumber(
    row?.avg?.sampleInterval,
    "Analytics sampleInterval",
  );
  if (sampleInterval !== 1) {
    throw new Error("Analytics sampleInterval 不为 1，不能证明完整样本");
  }

  const cpuP95 = asNonNegativeNumber(quantiles.cpuTimeP95, "CPU P95");
  if (cpuP95 > 7000) {
    throw new Error("CPU P95 超过 7 ms");
  }

  const maxCpu = asNonNegativeNumber(max.cpuTime, "最大 CPU");
  if (maxCpu > 10000) {
    throw new Error("最大 CPU 超过 10 ms");
  }

  const memoryBytesP999 = asNonNegativeNumber(
    quantiles.memoryUsageBytesP999,
    "isolate memory P999",
  );
  if (memoryBytesP999 > 134217728) {
    throw new Error("isolate memory P999 超过 128 MiB");
  }

  return {
    algorithm,
    scriptName: dimensions.scriptName,
    previewSlug: dimensions.previewSlug,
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
