import { writeFile } from "node:fs/promises";

const endpoint = "https://api.cloudflare.com/client/v4/graphql";
const accountId = process.env.CLOUDFLARE_ACCOUNT_ID;
const token = process.env.CLOUDFLARE_API_TOKEN;
const runId = process.env.TARGET_BENCHMARK_RUN_ID;
const attempt = process.env.TARGET_BENCHMARK_ATTEMPT;
const reportPath = process.env.REPORT_PATH ?? "/tmp/kdf-analytics-reconcile.json";
const start = "2026-12-30T04:20:00Z";
const end = "2026-12-30T04:35:00Z";

if (!accountId || !/^[a-f0-9]{32}$/i.test(accountId)) throw new Error("CLOUDFLARE_ACCOUNT_ID is missing or malformed");
if (!token) throw new Error("CLOUDFLARE_REMOTE_TEST_API_TOKEN is missing");
if (runId !== "52676195741" || attempt !== "1") throw new Error("Only Run 52676195741 Attempt 1 is allowed");

async function queryMetrics(algorithm, previewOnly) {
  const scriptName = "teamwork-auth-benchmark-" + runId + "-" + attempt + "-" + algorithm;
  const filters = ["scriptName: $scriptName", "datetime_geq: $start", "datetime_leq: $end"];
  if (previewOnly) filters.push("isPreview: 1");
  const query = [
    "query KdfAnalyticsReconcile($account: String!, $scriptName: String!, $start: Time!, $end: Time!) {",
    " viewer { accounts(filter: { accountTag: $account }) {",
    "  workersInvocationsAdaptive(limit: 100, filter: { " + filters.join(", ") + " }) {",
    "   dimensions { datetime scriptName previewSlug status }",
    "   avg { sampleInterval } sum { requests errors }",
    "   quantiles { cpuTimeP50 cpuTimeP95 cpuTimeP99 wallTimeP50 wallTimeP95 wallTimeP99 memoryUsageBytesP999 }",
    "   max { cpuTime }",
    "  }",
    " } }",
    "}"
  ].join("\\n");
  const response = await fetch(endpoint, {
    method: "POST",
    headers: { Authorization: "Bearer " + token, "Content-Type": "application/json" },
    body: JSON.stringify({ query, variables: { account: accountId, scriptName, start, end } }),
    signal: AbortSignal.timeout(30000),
  });
  const text = await response.text();
  if (!response.ok) return { algorithm, previewFilter: previewOnly, scriptName, httpStatus: response.status, rows: [], error: "HTTP request failed" };
  let payload;
  try { payload = JSON.parse(text); } catch { return { algorithm, previewFilter: previewOnly, scriptName, httpStatus: response.status, rows: [], error: "Response was not JSON" }; }
  if (Array.isArray(payload.errors) && payload.errors.length) {
    return { algorithm, previewFilter: previewOnly, scriptName, httpStatus: response.status, rows: [], error: payload.errors.map(x => x.message ?? "GraphQL error").slice(0, 5) };
  }
  const accounts = payload.data?.viewer?.accounts;
  if (!Array.isArray(accounts) || accounts.length !== 1) return { algorithm, previewFilter: previewOnly, scriptName, httpStatus: response.status, rows: [], error: "Account result count was not one" };
  const rows = accounts[0]?.workersInvocationsAdaptive;
  if (!Array.isArray(rows)) return { algorithm, previewFilter: previewOnly, scriptName, httpStatus: response.status, rows: [], error: "Analytics dataset missing" };
  const exactRows = rows.filter(row => row?.dimensions?.scriptName === scriptName).map(row => ({
    dimensions: row.dimensions, avg: row.avg, sum: row.sum, quantiles: row.quantiles, max: row.max,
  }));
  return { algorithm, previewFilter: previewOnly, scriptName, httpStatus: response.status, rowCount: exactRows.length, rows: exactRows };
}

const results = [];
for (const algorithm of ["argon2id", "pbkdf2-webcrypto"]) {
  results.push(await queryMetrics(algorithm, true));
  results.push(await queryMetrics(algorithm, false));
}
const report = { purpose: "read-only reconciliation of an already-authorized synthetic KDF run", runId, attempt, window: { start, end }, results };
await writeFile(reportPath, JSON.stringify(report, null, 2) + "\\n", { mode: 0o600 });
const matchedRows = results.reduce((sum, result) => sum + (result.rowCount ?? 0), 0);
process.stdout.write(JSON.stringify({ runId, attempt, queryCount: results.length, matchedRows, reportPath }) + "\\n");
if (matchedRows === 0) process.exitCode = 1;
