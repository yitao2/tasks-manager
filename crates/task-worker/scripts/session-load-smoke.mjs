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

const startedAt = performance.now();
const responses = await Promise.all(
  sessions.map(async (session) => {
    const response = await fetch(`${baseUrl}/api/auth/session`, {
      headers: { cookie: `__Host-session=${session.token}` },
      signal: AbortSignal.timeout(20_000),
    });
    assert.equal(
      response.status,
      200,
      `用户 ${session.username} 的 Session 查询应返回 HTTP 200，实际为 ${response.status}`,
    );
    const body = await response.json();
    assert.equal(body.ok, true);
    assert.equal(body.error, null);
    assert.equal(body.user.id, session.userId);
    assert.equal(body.user.username, session.username);
    assert.equal(body.user.status, "active");
    assert.equal(body.next_action, "continue");
    assert.equal(Object.hasOwn(body, "password_hash"), false);
    assert.equal(Object.hasOwn(body, "token"), false);
    assert.equal(Object.hasOwn(body, "token_hash"), false);
    return body.user.id;
  }),
);
const elapsedMs = Math.round(performance.now() - startedAt);
assert.equal(new Set(responses).size, userCount, "每个并发 Session 必须映射到不同用户");
assert.equal(responses.length, userCount);

console.log(
  `本地 Session 容量 smoke 通过：${userCount} 个合成用户并发请求，身份隔离完整，用时 ${elapsedMs} ms。`,
);
console.log("该结果只作为 Wrangler 本地 D1 并发基线，不代表 Cloudflare 生产负载或 KDF 性能。");
