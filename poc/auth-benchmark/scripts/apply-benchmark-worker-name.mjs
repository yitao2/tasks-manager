import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

/**
 * 把当前 GitHub Run ID、Run Attempt 和算法编码进唯一的临时 Wrangler Worker 名称。
 * @param {string} configText 原始 Wrangler TOML 文本。
 * @param {string | undefined} workerName 工作流为当前 Run/算法生成的名称。
 * @returns {string} 只替换 name 行后的 Wrangler TOML。
 */
export function applyBenchmarkWorkerName(configText, workerName) {
  if (!/^teamwork-auth-benchmark-\d+-[1-9]\d*-(argon2id|pbkdf2-webcrypto)$/.test(workerName ?? "")) {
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
