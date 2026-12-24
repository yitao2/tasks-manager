import assert from "node:assert/strict";
import { createHash, randomBytes } from "node:crypto";
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { join } from "node:path";

const [stateDir, baseUrl] = process.argv.slice(2);
assert.ok(stateDir, "需要隔离 Wrangler D1 persist 目录");
assert.ok(baseUrl, "需要本地 Worker URL");

const userCount = 100;
const now = Date.now();
const expiresAt = now + 60 * 60 * 1000;
const sql = [];
const sessions = [];

function sqlText(value) {
  return "'" + String(value).replaceAll("'", "''") + "'";
}

for (let index = 0; index < userCount; index += 1) {
  const userId = 920000001 + index;
  const suffix = String(index + 1).padStart(3, "0");
  const username = `capacity-user-${suffix}`;
  const rawToken = randomBytes(32);
  // 与 Topcoat 0.9 Token::encode / URL_SAFE 完全一致：保留标准 Base64 padding。
  const token = rawToken.toString("base64").replaceAll("+", "-").replaceAll("/", "_");
  const decodedToken = Buffer.from(token.replaceAll("-", "+").replaceAll("_", "/"), "base64");
  assert.deepEqual(decodedToken, rawToken, "Session token 必须符合 Topcoat URL_SAFE 的 32 字节解码契约");
  const tokenHash = createHash("sha256").update(rawToken).digest("hex");

  sql.push(
    "INSERT INTO users (id, username, username_normalized, display_name, password_hash, status, force_password_reset, auth_version, created_at, updated_at) VALUES (" +
      userId + ", " + sqlText(username) + ", " + sqlText(username) + ", " +
      sqlText(`容量测试用户 ${suffix}`) +
      ", 'local-capacity-fixture-not-a-password-hash', 'active', 0, 0, " +
      now + ", " + now + ")",
  );
  sql.push(
    "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (" +
      userId + ", X'" + tokenHash + "', 0, " + expiresAt + ", " + now + ")",
  );
  sessions.push({ userId, username, token });
}

const fixturePath = join(stateDir, "session-load-fixtures.sql");
writeFileSync(fixturePath, sql.join(";\n") + ";\n", { mode: 0o600 });

execFileSync(
  "npx",
  [
    "wrangler",
    "d1",
    "execute",
    "DB",
    "--local",
    "--persist-to",
    stateDir,
    "--file",
    fixturePath,
    "--yes",
  ],
  { stdio: "inherit" },
);

const routeDefinitions = [
  {
    key: "session",
    path: "/api/auth/session",
    validate(body, session) {
      assert.equal(body.user.id, session.userId);
      assert.equal(body.user.username, session.username);
      assert.equal(body.user.status, "active");
      assert.equal(body.next_action, "continue");
      assert.equal(Object.hasOwn(body.user, "password_hash"), false);
      assert.equal(Object.hasOwn(body, "token"), false);
      assert.equal(Object.hasOwn(body, "token_hash"), false);
    },
  },
  {
    key: "personal-analytics",
    path: "/api/analytics/personal",
    validate(body) {
      assert.ok(body.summary && typeof body.summary === "object");
      for (const key of [
        "total_task_count", "todo_count", "in_progress_count",
        "blocked_count", "review_count", "done_count",
      ]) {
        assert.ok(Number.isSafeInteger(body.summary[key]), `个人统计字段 ${key} 必须为整数`);
      }
    },
  },
  {
    key: "task-list",
    path: "/api/tasks/query",
    options: {
      method: "POST",
      headers: {
        "content-type": "application/json",
        origin: baseUrl,
        "sec-fetch-site": "same-origin",
      },
      body: JSON.stringify({ mine_only: true, limit: 20 }),
    },
    validate(body, session) {
      assert.ok(Array.isArray(body.tasks));
      assert.ok(body.tasks.every((task) =>
        task.assignee_id === session.userId || task.creator_id === session.userId
      ), "mine_only 结果不得包含其他用户的任务");
    },
  },
  {
    key: "notification-unread-count",
    path: "/api/notifications/unread-count",
    validate(body) {
      assert.ok(Number.isSafeInteger(body.unread_count));
      assert.ok(body.unread_count >= 0);
    },
  },
];

async function requestRoute(session, route) {
  const startedAt = performance.now();
  const response = await fetch(`${baseUrl}${route.path}`, {
    ...route.options,
    headers: {
      cookie: `__Host-session=${session.token}`,
      ...(route.options?.headers ?? {}),
    },
    signal: AbortSignal.timeout(20_000),
  });
  assert.equal(
    response.status,
    200,
    `用户 ${session.username} 的 ${route.key} 请求应返回 HTTP 200，实际为 ${response.status}`,
  );
  const body = await response.json();
  assert.equal(body.ok, true, `用户 ${session.username} 的 ${route.key} 响应必须成功`);
  assert.equal(body.error, null);
  route.validate(body, session);
  return { route: route.key, elapsedMs: performance.now() - startedAt };
}

const batchStartedAt = performance.now();
const measurements = await Promise.all(
  sessions.flatMap((session) =>
    routeDefinitions.map((route) => requestRoute(session, route))
  ),
);
const elapsedMs = Math.round(performance.now() - batchStartedAt);
assert.equal(measurements.length, userCount * routeDefinitions.length);

for (const route of routeDefinitions) {
  const samples = measurements
    .filter((sample) => sample.route === route.key)
    .map((sample) => sample.elapsedMs)
    .sort((left, right) => left - right);
  assert.equal(samples.length, userCount);
  const percentile = (ratio) => samples[Math.min(
    samples.length - 1,
    Math.ceil(samples.length * ratio) - 1,
  )];
  console.log(
    `本地并发基线 ${route.key}: n=${samples.length}, p50=${percentile(0.50).toFixed(1)} ms, p95=${percentile(0.95).toFixed(1)} ms, max=${samples.at(-1).toFixed(1)} ms。`,
  );
}

console.log(
  `本地业务 API 容量 smoke 通过：${userCount} 个合成用户同时请求 ${routeDefinitions.length} 个只读 API，共 ${measurements.length} 个并发请求，用时 ${elapsedMs} ms。`,
);
console.log("该结果只作为 Wrangler 本地 D1/Worker 并发基线，不代表 Cloudflare 生产延迟、CPU、D1 资源余量或 KDF 性能。");
