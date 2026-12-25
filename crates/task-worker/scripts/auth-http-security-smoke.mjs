import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const [baseUrlArgument, secretsPath] = process.argv.slice(2);
assert.ok(baseUrlArgument, "必须传入本地 Wrangler Worker URL");
assert.ok(secretsPath, "必须传入仅用于本地 smoke 的合成 Secret 文件");

const baseUrl = new URL(baseUrlArgument);
assert.equal(baseUrl.hostname, "127.0.0.1",
  "认证边界 smoke 只能访问本地 Wrangler Worker");

const secrets = JSON.parse(await readFile(secretsPath, "utf8"));
assert.match(secrets.bootstrap, /^[0-9a-f]{64}$/,
  "Bootstrap smoke Secret 必须为 32 字节 CSPRNG 十六进制值");
assert.match(secrets.rate_limit, /^[0-9a-f]{64}$/,
  "限流 smoke Secret 必须为独立 32 字节 CSPRNG 十六进制值");
assert.notEqual(secrets.bootstrap, secrets.rate_limit,
  "Bootstrap 与登录限流必须使用相互独立的 Secret");

const bootstrapPayload = {
  username: "bootstrap-hmac-smoke",
  display_name: "Bootstrap HMAC 本地验收",
  email: null,
};

async function checkBootstrap(label, token, expectedStatus, expectedError) {
  const headers = { "content-type": "application/json" };
  if (token !== undefined) headers["x-teamwork-bootstrap-token"] = token;

  const response = await fetch(new URL("/api/auth/bootstrap", baseUrl), {
    method: "POST",
    headers,
    body: JSON.stringify(bootstrapPayload),
  });
  const raw = await response.text();
  let body;
  try {
    body = JSON.parse(raw);
  } catch (error) {
    throw new Error(`${label} 必须返回 JSON，HTTP ${response.status}`, { cause: error });
  }

  assert.equal(response.status, expectedStatus,
    `${label} HTTP 状态不符合预期`);
  assert.equal(response.headers.get("cache-control"), "no-store",
    `${label} 必须只返回 Cache-Control: no-store`);
  assert.equal(body.ok, false, `${label} 不得创建首位管理员`);
  assert.equal(body.error, expectedError, `${label} 错误码不符合预期`);
  assert.equal(body.user_id, null, `${label} 不得返回 user_id`);
  assert.equal(body.username, null, `${label} 不得返回 username`);
  assert.equal(body.initial_password, null, `${label} 不得签发或返回初始密码`);
  assert.equal(response.headers.get("set-cookie"), null,
    `${label} 不得签发 Session Cookie`);
  assert.ok(!raw.includes(secrets.bootstrap), `${label} 响应不得泄露 Bootstrap Secret`);
  assert.ok(!raw.includes(secrets.rate_limit), `${label} 响应不得泄露限流 Secret`);
  if (token !== undefined) {
    assert.ok(!raw.includes(token), `${label} 响应不得回显 Header Token`);
  }
}

await checkBootstrap("缺失 Bootstrap Header", undefined, 401, "bootstrap_unauthorized");
await checkBootstrap("过短 Bootstrap Header", "short", 401, "bootstrap_unauthorized");
const wrongToken = `${secrets.bootstrap[0] === "0" ? "1" : "0"}${secrets.bootstrap.slice(1)}`;
await checkBootstrap("错误 Bootstrap Header", wrongToken, 401, "bootstrap_unauthorized");
await checkBootstrap("超长 Bootstrap Header", "x".repeat(513), 401, "bootstrap_unauthorized");
// 本地 D1 已含合成用户；只有 HMAC 正确才会进入应用服务并返回 already_initialized。
await checkBootstrap("正确 Bootstrap HMAC", secrets.bootstrap, 409, "already_initialized");

async function checkLoginSourceBucket(username, forwardedFor) {
  const response = await fetch(new URL("/api/auth/login", baseUrl), {
    method: "POST",
    headers: {
      "content-type": "application/json",
      "x-forwarded-for": forwardedFor,
    },
    body: JSON.stringify({
      username,
      password: "synthetic-never-valid-password",
    }),
  });
  const raw = await response.text();
  let body;
  try {
    body = JSON.parse(raw);
  } catch (error) {
    throw new Error(`登录限流 smoke 必须返回 JSON，HTTP ${response.status}`, { cause: error });
  }
  assert.equal(response.status, 503,
    "WorkerKdfGate 必须保持 fail closed，不能在本地测试中接受凭据");
  assert.equal(body.ok, false);
  assert.equal(body.error, "authentication_unavailable");
  assert.equal(response.headers.get("cache-control"), "no-store");
  assert.equal(response.headers.get("set-cookie"), null,
    "KDF 不可用时不得签发 Session Cookie");
  assert.ok(!raw.includes("synthetic-never-valid-password"),
    "登录错误响应不得回显用户密码");
  assert.ok(!raw.includes(secrets.bootstrap));
  assert.ok(!raw.includes(secrets.rate_limit));
}

await checkLoginSourceBucket("rate-limit-http-user-a", "203.0.113.11");
await checkLoginSourceBucket("rate-limit-http-user-b", "203.0.113.12");

process.stdout.write(
  "Bootstrap Header HMAC matrix and trusted CF-Connecting-IP/X-Forwarded-For isolation smoke passed.\n",
);
