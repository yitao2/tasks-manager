import fs from "node:fs";
const [input, output] = process.argv.slice(2);
if (!input || !output) throw new Error("input/output required");
let log = fs.readFileSync(input, "utf8");
for (const value of [process.env.CLOUDFLARE_API_TOKEN, process.env.CLOUDFLARE_ACCOUNT_ID].filter(v => typeof v === "string" && v.length >= 6)) log = log.split(value).join("[REDACTED_SECRET]");
log = log.replace(/\bBearer\s+\S+/gi, "Bearer [REDACTED]").replace(/https?:\/\/[^\s"'<>]+/gi, "[REDACTED_URL]").replace(/\b(?:api[_-]?token|access[_-]?token|secret)\s*[:=]\s*[^\s,;]+/gi, "[REDACTED_CREDENTIAL]");
fs.writeFileSync(output, log, {mode:0o600});
