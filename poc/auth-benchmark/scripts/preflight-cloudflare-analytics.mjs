import process from "node:process";

const endpoint = "https://api.cloudflare.com/client/v4/graphql";
const accountId = process.env.CLOUDFLARE_ACCOUNT_ID;
const token = process.env.CLOUDFLARE_API_TOKEN;

if (!accountId || !/^[a-f0-9]{32}$/i.test(accountId)) {
  throw new Error("CLOUDFLARE_ACCOUNT_ID is missing or malformed");
}
if (!token) {
  throw new Error("CLOUDFLARE_PREVIEW_TEST_API_TOKEN is missing");
}

const query = [
  "query AnalyticsSchemaPreflight($account: String!, $scriptName: String!, $start: Time!, $end: Time!) {",
  "  viewer {",
  "    accounts(filter: { accountTag: $account }) {",
  "      workersInvocationsAdaptive(limit: 1, filter: { scriptName: $scriptName, isPreview: 1, datetime_geq: $start, datetime_leq: $end }) {",
  "        dimensions { scriptName previewSlug status }",
  "        avg { sampleInterval }",
  "        sum { requests errors }",
  "        quantiles { cpuTimeP50 cpuTimeP95 cpuTimeP99 wallTimeP50 wallTimeP95 wallTimeP99 memoryUsageBytesP999 }",
  "        max { cpuTime }",
  "      }",
  "    }",
  "  }",
  "}",
].join("\n");

const now = new Date();
const end = now.toISOString();
const start = new Date(now.getTime() - 60 * 60 * 1000).toISOString();
const variables = {
  account: accountId,
  // 不存在的哨兵名称只用于字段/权限预检，不对应本次工作流创建的 Worker。
  scriptName: "teamwork-auth-benchmark-schema-preflight-no-invocation",
  start,
  end,
};

const response = await fetch(endpoint, {
  method: "POST",
  headers: {
    Authorization: "Bearer " + token,
    "Content-Type": "application/json",
  },
  body: JSON.stringify({ query, variables }),
  signal: AbortSignal.timeout(30_000),
});

if (!response.ok) {
  throw new Error("Cloudflare Analytics preflight HTTP " + response.status);
}

const payload = await response.json();
if (Array.isArray(payload.errors) && payload.errors.length > 0) {
  const messages = payload.errors.map((error) => error.message ?? "unknown GraphQL error");
  throw new Error("Cloudflare Workers Analytics schema/read preflight failed: " + messages.join("; "));
}

const accounts = payload.data?.viewer?.accounts;
if (!Array.isArray(accounts) || accounts.length !== 1) {
  throw new Error("Cloudflare Analytics did not resolve exactly one account");
}
const rows = accounts[0]?.workersInvocationsAdaptive;
if (!Array.isArray(rows)) {
  throw new Error("Cloudflare workersInvocationsAdaptive dataset was not returned");
}
if (rows.length !== 0) {
  throw new Error("Schema preflight sentinel unexpectedly matched invocation data");
}

process.stdout.write("Cloudflare Workers Analytics GraphQL fields and Account Analytics read access validated; no Worker invocation matched the preflight sentinel.\n");
