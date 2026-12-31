import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const [baseUrlArgument, secretsPath, adminSessionPath, memberSessionPath] = process.argv.slice(2);
assert.ok(baseUrlArgument, "必须传入本地 Wrangler Worker URL");
assert.ok(secretsPath, "必须传入仅用于本地 smoke 的合成 Secret 文件");
assert.ok(adminSessionPath, "必须传入本地合成管理员 Session 文件");
assert.ok(memberSessionPath, "必须传入本地合成成员 Session 文件");

const baseUrl = new URL(baseUrlArgument);
assert.equal(baseUrl.hostname, "127.0.0.1",
  "认证边界 smoke 只能访问本地 Wrangler Worker");

const secrets = JSON.parse(await readFile(secretsPath, "utf8"));
const adminSessionToken = (await readFile(adminSessionPath, "utf8")).trim();
const memberSessionToken = (await readFile(memberSessionPath, "utf8")).trim();
assert.match(adminSessionToken, /^[A-Za-z0-9_-]{43}=$/,
  "本地管理员 Session 必须是合成的 256-bit padded base64url Token");
assert.match(memberSessionToken, /^[A-Za-z0-9_-]{43}=$/,
  "本地成员 Session 必须是合成的 256-bit padded base64url Token");
const syntheticPassword = "synthetic-never-valid-password";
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
      password: syntheticPassword,
    }),
  });
  const raw = await response.text();
  let body;
  try {
    body = JSON.parse(raw);
  } catch (error) {
    throw new Error(`登录限流 smoke 必须返回 JSON，HTTP ${response.status}`, { cause: error });
  }
  assert.equal(response.status, 401,
    "错误/未知账号密码必须统一拒绝且不得签发 Session");
  assert.equal(body.ok, false);
  assert.equal(body.error, "invalid_credentials");
  assert.equal(response.headers.get("cache-control"), "no-store");
  assert.equal(response.headers.get("set-cookie"), null,
    "无效凭据不得签发 Session Cookie");
  assert.ok(!raw.includes(syntheticPassword),
    "登录错误响应不得回显用户密码");
  assert.ok(!raw.includes(secrets.bootstrap));
  assert.ok(!raw.includes(secrets.rate_limit));
}

await checkLoginSourceBucket("rate-limit-http-user-a", "203.0.113.11");
await checkLoginSourceBucket("rate-limit-http-user-b", "203.0.113.12");

const protectedResponseHeaders = [
  ["x-content-type-options", "nosniff"],
  ["referrer-policy", "strict-origin-when-cross-origin"],
  ["x-frame-options", "DENY"],
  ["permissions-policy", "camera=(), microphone=(), geolocation=()"],
  ["cross-origin-opener-policy", "same-origin"],
  ["cross-origin-resource-policy", "same-origin"],
];

async function checkDynamicSecurityResponse(label, path, options, expectedStatus) {
  const response = await fetch(new URL(path, baseUrl), {
    ...options,
    redirect: "manual",
  });
  const raw = await response.text();

  assert.equal(response.status, expectedStatus, label + " HTTP 状态不符合预期");
  assert.equal(response.headers.get("cache-control"), "no-store",
    label + " 必须只有一个规范化 no-store Cache-Control");
  for (const [name, value] of protectedResponseHeaders) {
    assert.equal(response.headers.get(name), value,
      label + " 必须返回 " + name + ": " + value);
  }
  assert.equal(response.headers.get("set-cookie"), null,
    label + " 不得意外签发或清理 Session Cookie");
  assert.ok(!raw.includes(secrets.bootstrap), label + " 不得泄露 Bootstrap Secret");
  assert.ok(!raw.includes(secrets.rate_limit), label + " 不得泄露登录限流 Secret");
  assert.ok(!raw.includes(syntheticPassword), label + " 不得泄露测试密码");
}

await checkDynamicSecurityResponse("匿名 Session 查询", "/api/auth/session", {}, 401);
await checkDynamicSecurityResponse("匿名管理员目录", "/api/admin/users?limit=1", {}, 401);
await checkDynamicSecurityResponse("匿名任务详情", "/api/tasks/1", {}, 401);
await checkDynamicSecurityResponse(
  "跨站通知写入",
  "/api/notifications/read",
  {
    method: "POST",
    headers: {
      "origin": "https://attacker.invalid",
      "sec-fetch-site": "cross-site",
      "content-type": "application/json",
    },
    body: JSON.stringify({ notification_id: 1 }),
  },
  403,
);
await checkDynamicSecurityResponse(
  "同源但未认证的通知写入",
  "/api/notifications/read",
  {
    method: "POST",
    headers: {
      "origin": baseUrl.origin,
      "sec-fetch-site": "same-origin",
      "content-type": "application/json",
    },
    body: JSON.stringify({ notification_id: 1 }),
  },
  401,
);
const protectedApiRoutes = [
  "/api/teams",
  "/api/teams/1/members",
  "/api/teams/1/membership-candidates",
  "/api/projects",
  "/api/projects/1/members",
  "/api/projects/1/membership-candidates",
  "/api/analytics/personal",
  "/api/analytics/personal.csv",
  "/api/teams/1/analytics/workload.csv",
  "/api/projects/1/analytics/progress.csv",
  "/api/admin/audit",
  "/api/admin/audit.csv",
  "/api/admin/users",
  "/api/auth/session",
  "/api/manager/users?team_id=1",
  "/api/admin/settings/status",
  "/api/admin/backup/status",
  "/api/admin/backup/runbook",
  "/api/notifications",
  "/api/notifications/unread-count",
  "/api/me/permissions",
  "/api/delegations",
  "/api/tasks/1",
];

for (const path of protectedApiRoutes) {
  await checkDynamicSecurityResponse("未认证动态 API " + path, path, {}, 401);
}

await checkDynamicSecurityResponse(
  "匿名账号归档 POST API",
  "/api/admin/users/1/archive",
  {
    method: "POST",
    headers: {
      "origin": baseUrl.origin,
      "sec-fetch-site": "same-origin",
      "content-type": "application/json",
    },
    body: "{}",
  },
  401,
);

const dynamicPageRoutes = [
  "/",
  "/login",
  "/change-password",
  "/my-tasks",
  "/work-logs",
  "/teams",
  "/projects",
  "/notifications",
  "/admin/users",
  "/reports",
  "/admin/settings",
  "/setup",
  "/tasks/1",
];

for (const path of dynamicPageRoutes) {
  await checkDynamicSecurityResponse("匿名动态页面 " + path, path, {}, 200);
}

// OriginLayer 对无 Origin / Fetch Metadata 的非浏览器请求按默认策略放行时，
// 仍必须由 Session 认证、RBAC 和 KDF Gate 分别完成后续安全判定。
const originlessAccountCreatePayload = {
  username: "originless-account-create-smoke",
  display_name: "Originless 请求安全边界回归",
  email: null,
  team_id: null,
  requested_manager_id: null,
  role: "member",
};

async function checkOriginlessAccountCreate(label, sessionToken, expectedStatus, expectedError) {
  const headers = { "content-type": "application/json" };
  if (sessionToken) headers.cookie = "__Host-session=" + sessionToken;
  const response = await fetch(new URL("/api/admin/users", baseUrl), {
    method: "POST",
    headers,
    body: JSON.stringify(originlessAccountCreatePayload),
  });
  const raw = await response.text();
  let body;
  try {
    body = JSON.parse(raw);
  } catch (error) {
    throw new Error(`${label} 必须返回 JSON，HTTP ${response.status}`, { cause: error });
  }
  assert.equal(response.status, expectedStatus, label + " HTTP 状态不符合预期");
  if (expectedStatus === 201) {
    assert.equal(body.ok, true, label + " 应成功创建账号");
    assert.equal(body.error, null, label + " 不得返回错误");
    assert.equal(body.username, originlessAccountCreatePayload.username);
    assert.ok(Number.isSafeInteger(body.user_id) && body.user_id > 0);
    assert.match(body.initial_password, /^[0-9a-f]{48}$/);
  } else {
    assert.equal(body.ok, false, label + " 不得创建账号");
    assert.equal(body.error, expectedError, label + " 错误码不符合预期");
    assert.equal(body.user_id, null, label + " 不得返回账号 ID");
    assert.equal(body.initial_password, null, label + " 不得签发初始密码");
  }
  assert.equal(response.headers.get("cache-control"), "no-store",
    label + " 必须返回 no-store");
  assert.equal(response.headers.get("set-cookie"), null,
    label + " 不得签发或清理 Session Cookie");
  for (const [name, value] of protectedResponseHeaders) {
    assert.equal(response.headers.get(name), value, label + " 必须返回 " + name);
  }
  assert.ok(!raw.includes(secrets.bootstrap), label + " 不得泄露 Bootstrap Secret");
  assert.ok(!raw.includes(secrets.rate_limit), label + " 不得泄露限流 Secret");
  assert.ok(!raw.includes(syntheticPassword), label + " 不得泄露测试密码");
}

await checkOriginlessAccountCreate("无 Origin/Fetch Metadata 且匿名", null, 401, "unauthenticated");
await checkOriginlessAccountCreate("无 Origin/Fetch Metadata 且普通成员", memberSessionToken, 403, "permission_denied");
await checkOriginlessAccountCreate("无 Origin/Fetch Metadata 且系统管理员", adminSessionToken, 201, null);

function fixedSizeJson(payload, targetBytes) {
  const json = JSON.stringify(payload);
  const currentBytes = Buffer.byteLength(json, "utf8");
  assert.ok(currentBytes <= targetBytes, "测试 JSON 基础负载不得超过目标字节数");
  return json + " ".repeat(targetBytes - currentBytes);
}

async function checkBodyLimit(label, path, body, expectedStatus) {
  assert.equal(Buffer.byteLength(body, "utf8") === body.length, true,
    label + " 测试负载只允许 ASCII，以确保字节长度可精确核对");
  const response = await fetch(new URL(path, baseUrl), {
    method: "POST",
    headers: {
      "origin": baseUrl.origin,
      "sec-fetch-site": "same-origin",
      "content-type": "application/json",
    },
    body,
  });
  const raw = await response.text();
  assert.equal(response.status, expectedStatus, label + " HTTP 状态不符合预期");
  assert.equal(response.headers.get("cache-control"), "no-store",
    label + " 必须返回 Cache-Control: no-store");
  for (const [name, value] of protectedResponseHeaders) {
    assert.equal(response.headers.get(name), value,
      label + " 必须返回 " + name + ": " + value);
  }
  assert.equal(response.headers.get("set-cookie"), null,
    label + " 不得签发或清理 Session Cookie");
  assert.ok(!raw.includes(secrets.bootstrap), label + " 不得泄露 Bootstrap Secret");
  assert.ok(!raw.includes(secrets.rate_limit), label + " 不得泄露登录限流 Secret");
  assert.ok(!raw.includes(syntheticPassword), label + " 不得泄露合成密码");
}

const bodyLimit = 8 * 1024;
const bodyLimitOver = bodyLimit + 1;
const bootstrapBoundaryBody = fixedSizeJson({
  username: "body-limit-boundary-bootstrap",
  display_name: "Body Limit Boundary",
  email: null,
}, bodyLimit);
const adminBoundaryBody = fixedSizeJson({
  username: "body-limit-boundary-admin",
  display_name: "Body Limit Boundary",
  email: null,
  team_id: null,
  requested_manager_id: null,
  role: "member",
}, bodyLimit);
const managerBoundaryBody = fixedSizeJson({
  username: "body-limit-boundary-manager",
  display_name: "Body Limit Boundary",
  email: null,
  team_id: 1,
  requested_manager_id: null,
  role: "member",
}, bodyLimit);
const loginOversizeBody = fixedSizeJson({
  username: "body-limit-oversize-login",
  password: syntheticPassword,
}, bodyLimitOver);
const adminOversizeBody = fixedSizeJson({
  username: "body-limit-oversize-admin",
  display_name: "Body Limit Oversize",
  email: null,
  team_id: null,
  requested_manager_id: null,
  role: "member",
}, bodyLimitOver);
const managerOversizeBody = fixedSizeJson({
  username: "body-limit-oversize-manager",
  display_name: "Body Limit Oversize",
  email: null,
  team_id: 1,
  requested_manager_id: null,
  role: "member",
}, bodyLimitOver);
const unscopedOversizeBody = fixedSizeJson({ notification_id: 1 }, bodyLimitOver);

assert.equal(Buffer.byteLength(bootstrapBoundaryBody, "utf8"), bodyLimit);
assert.equal(Buffer.byteLength(adminBoundaryBody, "utf8"), bodyLimit);
assert.equal(Buffer.byteLength(managerBoundaryBody, "utf8"), bodyLimit);
assert.equal(Buffer.byteLength(loginOversizeBody, "utf8"), bodyLimitOver);
assert.equal(Buffer.byteLength(adminOversizeBody, "utf8"), bodyLimitOver);
assert.equal(Buffer.byteLength(managerOversizeBody, "utf8"), bodyLimitOver);
assert.equal(Buffer.byteLength(unscopedOversizeBody, "utf8"), bodyLimitOver);

await checkBodyLimit("认证初始化恰好 8 KiB", "/api/auth/bootstrap", bootstrapBoundaryBody, 401);
await checkBodyLimit("管理员账号创建恰好 8 KiB", "/api/admin/users", adminBoundaryBody, 401);
await checkBodyLimit("团队管理者账号创建恰好 8 KiB", "/api/manager/users", managerBoundaryBody, 401);
await checkBodyLimit("登录请求超过 8 KiB", "/api/auth/login", loginOversizeBody, 413);
await checkBodyLimit("管理员账号创建超过 8 KiB", "/api/admin/users", adminOversizeBody, 413);
await checkBodyLimit("团队管理者账号创建超过 8 KiB", "/api/manager/users", managerOversizeBody, 413);
await checkBodyLimit("普通通知 API 不受身份路由 8 KiB 限制", "/api/notifications/read", unscopedOversizeBody, 401);
process.stdout.write(
  "Bootstrap HMAC, trusted login source, archive endpoint authentication, route-wide dynamic no-store security and 8 KiB scoped body-limit smoke passed.\n",
);
