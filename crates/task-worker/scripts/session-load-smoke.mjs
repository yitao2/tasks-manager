import assert from "node:assert/strict";
import { createHash, randomBytes } from "node:crypto";
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { join } from "node:path";

const [stateDir, baseUrl] = process.argv.slice(2);
assert.ok(stateDir, "需要隔离 Wrangler D1 persist 目录");
assert.ok(baseUrl, "需要本地 Worker URL");

const userCount = Number(process.env.TASK_LOAD_USER_COUNT ?? 100);
const fixtureOffset = Number(process.env.TASK_LOAD_FIXTURE_OFFSET ?? 0);
const rounds = Number(process.env.TASK_LOAD_ROUNDS ?? 3);
assert.ok(Number.isInteger(userCount) && userCount >= 1 && userCount <= 100, "并发用户数必须在 1–100 之间");
assert.ok(Number.isSafeInteger(fixtureOffset) && fixtureOffset >= 0, "合成数据偏移必须为非负整数");
assert.ok(Number.isInteger(rounds) && rounds >= 1 && rounds <= 10, "测试轮数必须在 1–10 之间");
const now = Date.now();
const expiresAt = now + 60 * 60 * 1000;
const sql = [];
const sessions = [];

function sqlText(value) {
  return "'" + String(value).replaceAll("'", "''") + "'";
}

for (let index = 0; index < userCount; index += 1) {
  const userId = 920000001 + fixtureOffset + index;
  const suffix = `${String(fixtureOffset).padStart(5, "0")}-${String(index + 1).padStart(3, "0")}`;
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
  sessions.push({ userId, username, token, taskId: 920300001 + fixtureOffset + index });
}

// 准备一组真实 Scope 授权和业务数据，避免统计、任务列表和通知 API 只测空结果。
const teamId = 920900001 + fixtureOffset;
sql.push(
  "INSERT INTO teams (id, team_key, name, status, created_by, created_at, updated_at) VALUES (" +
    teamId + ", " + sqlText("capacity-load-smoke-" + fixtureOffset + "-" + now) + ", " +
    sqlText("百用户本地容量测试团队") + ", 'active', 910000001, " + now + ", " + now + ")",
);

for (let index = 0; index < userCount; index += 1) {
  const session = sessions[index];
  const suffix = `${String(fixtureOffset).padStart(5, "0")}-${String(index + 1).padStart(3, "0")}`;
  const membershipId = 920100001 + fixtureOffset + index;
  const userRoleId = 920200001 + fixtureOffset + index;
  const taskId = session.taskId;
  sql.push(
    "INSERT INTO team_members (id, team_id, user_id, status, joined_at, joined_by, left_at) VALUES (" +
      membershipId + ", " + teamId + ", " + session.userId + ", 'active', " + now + ", 910000001, NULL)",
  );
  sql.push(
    "INSERT INTO user_roles (id, user_id, role_id, scope_type, scope_id, granted_by, created_at, revoked_at) VALUES (" +
      userRoleId + ", " + session.userId + ", 4, 'team', " + teamId + ", 910000001, " + now + ", NULL)",
  );
  sql.push(
    "INSERT INTO tasks (id, task_no, title, description, team_id, project_id, creator_id, assignee_id, source, status, priority, progress, estimate_minutes, requires_review, version, created_at, updated_at) VALUES (" +
      taskId + ", " + sqlText("LOAD-" + suffix) + ", " + sqlText("容量测试任务 " + suffix) + ", " +
      sqlText("仅用于 Wrangler 本地并发测试的合成任务") + ", " + teamId + ", NULL, 910000001, " +
      session.userId + ", 'manager_assigned', 'in_progress', 'normal', 35, 60, 0, 1, " + now + ", " + now + ")",
  );
  // task.assigned 事件通过正式 D1 trigger 为该用户生成一条未读站内通知。
  sql.push(
    "INSERT INTO task_events (task_id, actor_id, event_type, field_name, old_value, new_value, created_at) VALUES (" +
      taskId + ", 910000001, 'task.assigned', 'assignee_id', NULL, " + sqlText(String(session.userId)) + ", " + now + ")",
  );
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
      assert.equal(body.summary.total_task_count, 1, "每个合成用户必须能读取自己的任务");
      assert.equal(body.summary.in_progress_count, 1);
    },
  },
  {
    key: "personal-temporal-analytics",
    path: "/api/analytics/personal/time?days=30&granularity=day",
    validate(body) {
      assert.ok(body.window && typeof body.window === "object");
      assert.equal(body.window.span_days, 30);
      assert.ok(body.summary && typeof body.summary === "object");
      assert.ok(Array.isArray(body.trend));
      assert.ok(Array.isArray(body.blocked_reason_breakdown));
      for (const key of [
        "created_task_count",
        "first_completed_task_count",
        "repeated_completed_task_count",
        "blocked_duration_ms",
        "blocked_state_event_mismatch_count",
      ]) {
        assert.ok(Number.isSafeInteger(body.summary[key]), `时间统计字段 ${key} 必须为整数`);
      }
      assert.equal(body.summary.blocked_state_event_mismatch_count, 0);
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
      assert.equal(body.tasks.length, 1, "每个合成用户必须读取到一条本人任务");
      assert.equal(body.tasks[0].id, session.taskId);
      assert.equal(body.tasks[0].status, "in_progress");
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
      assert.equal(body.unread_count, 1, "每个合成用户必须只有一条本人未读通知");
    },
  },
];

async function requestProgressWrite(session, round) {
  const expectedVersion = 1 + round - 1;
  const progress = 35 + round;
  const startedAt = performance.now();
  const response = await fetch(`${baseUrl}/api/tasks/progress`, {
    method: "POST",
    headers: {
      cookie: `__Host-session=${session.token}`,
      origin: baseUrl,
      "content-type": "application/json",
    },
    body: JSON.stringify({
      task_id: session.taskId,
      expected_version: expectedVersion,
      progress,
      content: `并发容量测试进展记录 round=${round}`,
      blocker: null,
      next_step: `并发容量测试下一步 round=${round}`,
    }),
    signal: AbortSignal.timeout(20_000),
  });
  const responseText = await response.text();
  if (response.status !== 200) {
    throw new Error(
      `用户 ${session.username} 的 task-progress-write 请求返回 HTTP ${response.status}，响应体：${responseText.slice(0, 2_000)}`,
    );
  }
  let body;
  try {
    body = JSON.parse(responseText);
  } catch {
    throw new Error(
      `用户 ${session.username} 的 task-progress-write 返回非 JSON 响应：${responseText.slice(0, 2_000)}`,
    );
  }
  assert.equal(body.ok, true, `用户 ${session.username} 的任务进度写入必须成功：${body.error}`);
  assert.equal(body.error, null);
  assert.equal(body.task.id, session.taskId);
  assert.equal(body.task.version, expectedVersion + 1);
  assert.equal(body.task.progress, progress);
  return { route: "task-progress-write", elapsedMs: performance.now() - startedAt };
}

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
  const responseText = await response.text();
  if (response.status !== 200) {
    throw new Error(
      `用户 ${session.username} 的 ${route.key} 请求返回 HTTP ${response.status}，响应体：${responseText.slice(0, 2_000)}`,
    );
  }
  let body;
  try {
    body = JSON.parse(responseText);
  } catch {
    throw new Error(
      `用户 ${session.username} 的 ${route.key} 返回非 JSON 响应：${responseText.slice(0, 2_000)}`,
    );
  }
  assert.equal(body.ok, true, `用户 ${session.username} 的 ${route.key} 响应必须成功`);
  assert.equal(body.error, null);
  route.validate(body, session);
  return { route: route.key, elapsedMs: performance.now() - startedAt };
}

for (let round = 1; round <= rounds; round += 1) {
  const batchStartedAt = performance.now();
  // 每个模拟用户按真实请求序列执行 5 个只读 API 和 1 个写 API。
  // 用户之间并发，单个用户不同时发起 6 个请求，避免把 100 用户负载放大为 600 个并发请求。
  const settled = await Promise.allSettled(
    sessions.map(async (session) => {
      const userMeasurements = [];
      for (const route of routeDefinitions) {
        userMeasurements.push(await requestRoute(session, route));
      }
      userMeasurements.push(await requestProgressWrite(session, round));
      return userMeasurements;
    }),
  );
  const elapsedMs = Math.round(performance.now() - batchStartedAt);
  const measuredRoutes = [...routeDefinitions.map((route) => route.key), "task-progress-write"];
  assert.equal(settled.length, userCount);
  const measurements = settled
    .filter((result) => result.status === "fulfilled")
    .flatMap((result) => result.value);
  const failures = settled.filter((result) => result.status === "rejected");

  for (const routeKey of measuredRoutes) {
    const samples = measurements
      .filter((sample) => sample.route === routeKey)
      .map((sample) => sample.elapsedMs)
      .sort((left, right) => left - right);
    if (samples.length === 0) {
      console.log(`本地并发基线 users=${userCount} round=${round}/${rounds} route=${routeKey}: n=0，全部失败。`);
      continue;
    }
    const percentile = (ratio) => samples[Math.min(
      samples.length - 1,
      Math.ceil(samples.length * ratio) - 1,
    )];
    console.log(
      `本地并发基线 users=${userCount} round=${round}/${rounds} route=${routeKey}: n=${samples.length}, p50=${percentile(0.50).toFixed(1)} ms, p95=${percentile(0.95).toFixed(1)} ms, p99=${percentile(0.99).toFixed(1)} ms, max=${samples.at(-1).toFixed(1)} ms。`,
    );
  }

  if (failures.length > 0) {
    const details = failures.slice(0, 20).map((failure, index) =>
      `[${index + 1}] ${failure.reason?.stack ?? String(failure.reason)}`
    );
    throw new Error(
      `本地业务 API 容量 smoke 失败：users=${userCount}, round=${round}/${rounds}, ${failures.length}/${settled.length} 个用户请求序列失败，elapsed=${elapsedMs} ms。\n${details.join("\n")}`,
    );
  }

  console.log(
    `本地业务 API 容量 smoke 轮次通过：users=${userCount}, round=${round}/${rounds}, 并发请求数=${measurements.length}, elapsed=${elapsedMs} ms。`,
  );
}

console.log(
  `本地业务 API 容量 smoke 全部通过：${userCount} 个合成用户、${routeDefinitions.length} 个只读 API + 1 个任务进度写 API、${rounds} 轮。`,
);
console.log("该结果只作为 Wrangler 本地 D1/Worker 并发基线，不代表 Cloudflare 生产延迟、CPU、D1 资源余量或 KDF 性能。");
