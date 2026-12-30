import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const ROOT_KEYS = new Set(["name", "main", "compatibility_date", "workers_dev", "preview_urls"]);

/**
 * 校验 KDF benchmark 的 Wrangler 配置只包含无资源绑定的根配置与 Preview Observability 开关。
 * @param {string} configText Wrangler TOML 文本。
 * @returns {true} 配置通过白名单校验。
 */
export function validateBenchmarkWranglerConfig(configText) {
  if (typeof configText !== "string") throw new Error("Wrangler 配置必须是文本");

  const root = new Map();
  let section = null;
  let observabilitySectionSeen = false;
  let previewEnabledSeen = false;

  for (const [index, rawLine] of configText.split(/\r?\n/).entries()) {
    const line = rawLine.trim();
    if (line === "" || line.startsWith("#")) continue;

    if (line.startsWith("[")) {
      if (line !== "[previews.observability]" || observabilitySectionSeen) {
        throw new Error("KDF POC 只允许唯一的 [previews.observability] section（第 " + (index + 1) + " 行）");
      }
      observabilitySectionSeen = true;
      section = "previews.observability";
      continue;
    }

    const match = /^([A-Za-z_][A-Za-z0-9_-]*)\s*=\s*(.*?)\s*$/.exec(line);
    if (!match) throw new Error("KDF POC 出现无法识别的 TOML 配置（第 " + (index + 1) + " 行）");
    const [, key, value] = match;

    if (section === null) {
      if (!ROOT_KEYS.has(key) || root.has(key)) {
        throw new Error("KDF POC 出现未批准或重复的根配置项（第 " + (index + 1) + " 行）");
      }
      root.set(key, value);
      continue;
    }

    if (key !== "enabled" || previewEnabledSeen || value !== "true") {
      throw new Error("Preview Observability 只允许 enabled = true（第 " + (index + 1) + " 行）");
    }
    previewEnabledSeen = true;
  }

  for (const key of ROOT_KEYS) {
    if (!root.has(key)) throw new Error("KDF POC 缺少必需根配置项：" + key);
  }
  if (root.get("name") !== '"teamwork-auth-benchmark"') {
    throw new Error("benchmark Worker 基础名称必须保持固定白名单值");
  }
  if (root.get("main") !== '"build/worker/shim.mjs"') {
    throw new Error("benchmark Worker main 路径不在白名单内");
  }
  if (!/^"\d{4}-\d{2}-\d{2}"$/.test(root.get("compatibility_date") ?? "")) {
    throw new Error("benchmark Worker compatibility_date 格式无效");
  }
  if (root.get("workers_dev") !== "false") throw new Error("必须关闭 workers_dev");
  if (root.get("preview_urls") !== "false") throw new Error("必须关闭 preview_urls");
  if (!observabilitySectionSeen || !previewEnabledSeen) {
    throw new Error("必须且只能显式启用 [previews.observability] enabled = true");
  }
  return true;
}

/**
 * 将当前 GitHub Run ID、Run Attempt 和算法编码进唯一临时 Worker 名称。
 * 写入前再次验证 Wrangler 文件没有 D1/KV/R2/Service 等资源 binding。
 * @param {string} configText 原始 Wrangler TOML 文本。
 * @param {string | undefined} workerName 工作流为当前 Run/算法生成的名称。
 * @returns {string} 只替换 name 行后的 Wrangler TOML。
 */
export function applyBenchmarkWorkerName(configText, workerName) {
  validateBenchmarkWranglerConfig(configText);
  if (!/^teamwork-auth-benchmark-\d+-[1-9]\d*-(pbkdf2-webcrypto)$/.test(workerName ?? "")) {
    throw new Error("临时 Worker 名称不在当前 run/算法白名单内");
  }

  const lines = configText.split(/\r?\n/);
  const nameLines = lines
    .map((line, index) => ({ line, index }))
    .filter(({ line }) => /^name\s*=\s*"teamwork-auth-benchmark"\s*$/.test(line));

  if (nameLines.length !== 1) {
    throw new Error("Wrangler 基础 Worker name 必须且只能出现一次");
  }

  const configuredName = 'name = "' + workerName + '"';
  lines[nameLines[0].index] = configuredName;
  const updated = lines.join("\n");

  if (!updated.split("\n").includes(configuredName)) {
    throw new Error("临时 Worker name 替换结果校验失败");
  }

  return updated;
}

const invokedPath = process.argv[1] ? pathToFileURL(resolve(process.argv[1])).href : "";
if (invokedPath && import.meta.url === invokedPath) {
  const configPath = resolve("wrangler.toml");
  const currentConfig = readFileSync(configPath, "utf8");
  const workerName = process.env.BENCHMARK_WORKER_NAME;
  const updatedConfig = applyBenchmarkWorkerName(currentConfig, workerName);
  writeFileSync(configPath, updatedConfig, "utf8");
}
