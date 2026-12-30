import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const ROOT_KEYS = new Set([
  "name",
  "main",
  "compatibility_date",
  "workers_dev",
  "preview_urls",
]);

/**
 * 严格校验 Preview 专用 Wrangler 配置，不允许任何业务资源绑定。
 * @param {string} text Wrangler TOML 文本。
 * @returns {true} 配置通过白名单。
 */
export function validatePreviewWranglerConfig(text) {
  if (typeof text !== "string") throw new Error("Preview Wrangler 配置必须是文本");

  const root = new Map();
  const sections = new Map();
  let section = null;

  for (const [index, rawLine] of text.split(/\r?\n/).entries()) {
    const line = rawLine.trim();
    if (line === "" || line.startsWith("#")) continue;

    if (line.startsWith("[")) {
      if (!/^\[[a-z][a-z0-9_.]*\]$/.test(line)) {
        throw new Error("Preview Wrangler section 格式无效（第 " + (index + 1) + " 行）");
      }
      section = line.slice(1, -1);
      if (!["previews.vars", "previews.observability"].includes(section) || sections.has(section)) {
        throw new Error("Preview Wrangler 出现未批准或重复的 section（第 " + (index + 1) + " 行）");
      }
      sections.set(section, new Map());
      continue;
    }

    const match = /^([A-Za-z_][A-Za-z0-9_-]*)\s*=\s*(.*?)\s*$/.exec(line);
    if (!match) throw new Error("Preview Wrangler 出现无法识别的 TOML 配置（第 " + (index + 1) + " 行）");
    const [, key, value] = match;
    const target = section === null ? root : sections.get(section);
    if (!target || target.has(key)) {
      throw new Error("Preview Wrangler 出现重复或无效配置项（第 " + (index + 1) + " 行）");
    }
    target.set(key, value);

    if (section === null && !ROOT_KEYS.has(key)) {
      throw new Error("Preview Wrangler 出现未批准的根配置项（第 " + (index + 1) + " 行）");
    }
    if (section === "previews.vars" && !["BENCHMARK_REQUIRE_AUTH", "BENCHMARK_AUTH_EXPIRES_AT"].includes(key)) {
      throw new Error("Preview vars 只允许认证开关与过期时间");
    }
    if (section === "previews.observability" && key !== "enabled") {
      throw new Error("Preview observability 只允许 enabled");
    }
  }

  for (const key of ROOT_KEYS) {
    if (!root.has(key)) throw new Error("Preview Wrangler 缺少必需根配置项：" + key);
  }
  if (root.get("name") !== '"teamwork-auth-benchmark"') throw new Error("Preview Worker name 不匹配");
  if (root.get("main") !== '"build/worker/shim.mjs"') throw new Error("Preview Worker main 路径不匹配");
  if (!/^"\d{4}-\d{2}-\d{2}"$/.test(root.get("compatibility_date") ?? "")) {
    throw new Error("Preview compatibility_date 格式无效");
  }
  if (root.get("workers_dev") !== "false") throw new Error("Preview 必须关闭 workers_dev");
  if (root.get("preview_urls") !== "true") throw new Error("Preview 必须显式启用 Preview URL");
  const vars = sections.get("previews.vars");
  if (
    vars?.size !== 2 ||
    vars.get("BENCHMARK_REQUIRE_AUTH") !== '"true"' ||
    !/^"\d{1,10}"$/.test(vars.get("BENCHMARK_AUTH_EXPIRES_AT") ?? "")
  ) {
    throw new Error("Preview 必须强制 Bearer 认证并配置 Unix 过期时间");
  }
  const observability = sections.get("previews.observability");
  if (observability?.size !== 1 || observability.get("enabled") !== "true") {
    throw new Error("Preview 必须且只能启用 Observability");
  }
  if (sections.size !== 2) throw new Error("Preview 必须且只能包含两个批准的配置 section");
  return true;
}

const invokedPath = process.argv[1] ? pathToFileURL(resolve(process.argv[1])).href : "";
if (invokedPath && import.meta.url === invokedPath) {
  const configPath = process.argv[2] ?? "wrangler.preview.toml";
  validatePreviewWranglerConfig(readFileSync(resolve(configPath), "utf8"));
  process.stdout.write("Worker Preview Wrangler configuration passed the strict allowlist.\n");
}
