import assert from "node:assert/strict";

const [baseUrlArgument, scenario] = process.argv.slice(2);
assert.ok(baseUrlArgument, "必须传入本地 Wrangler Worker URL");
assert.ok(["cleanup", "reservation"].includes(scenario),
  "故障场景必须为 cleanup 或 reservation");

const baseUrl = new URL(baseUrlArgument);
assert.equal(baseUrl.hostname, "127.0.0.1",
  "限流 D1 Batch 故障注入只能访问本地 Wrangler Worker");

const username = `rate-limit-batch-${scenario}-failure-user`;
const syntheticPassword = "synthetic-never-valid-password";
const response = await fetch(new URL("/api/auth/login", baseUrl), {
  method: "POST",
  headers: {
    "content-type": "application/json",
    "x-forwarded-for": "203.0.113.222",
  },
  body: JSON.stringify({
    username,
    password: syntheticPassword,
  }),
});
const raw = await response.text();
let body;
try {
  body = JSON.parse(raw);
} catch (error) {
  throw new Error(
    `限流 D1 Batch ${scenario} 故障时必须返回 JSON，HTTP ${response.status}`,
    { cause: error },
  );
}

assert.equal(response.status, 503,
  `限流 D1 Batch ${scenario} 故障必须 fail closed`);
assert.deepEqual(body, {
  ok: false,
  error: "authentication_unavailable",
  user: null,
  next_action: null,
});
assert.equal(response.headers.get("cache-control"), "no-store");
assert.equal(response.headers.get("set-cookie"), null,
  "限流 D1 Batch 故障时不得签发 Session Cookie");
assert.ok(!raw.includes(username), "错误响应不得回显用户名");
assert.ok(!raw.includes(syntheticPassword), "错误响应不得回显密码");

process.stdout.write(
  `Login HTTP with D1 rate-limit ${scenario} failure returned fail-closed 503 without Cookie or credential output.\\n`,
);
