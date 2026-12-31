import assert from "node:assert/strict";
import { chromium } from "playwright";

const [baseUrlArgument, pendingToken, activeToken, adminToken] = process.argv.slice(2);
assert.ok(baseUrlArgument, "必须传入本地 Wrangler Worker URL");
assert.ok(pendingToken, "必须传入仅用于本地 smoke 的 pending Session Token");
assert.ok(activeToken, "必须传入仅用于本地 smoke 的 active Session Token");
assert.ok(adminToken, "必须传入仅用于本地 smoke 的 system_admin Session Token");

const baseUrl = new URL(baseUrlArgument);
assert.equal(baseUrl.hostname, "localhost",
  "认证导航浏览器 smoke 必须使用 Secure Cookie 可信的 localhost origin");
for (const [label, token] of [["pending", pendingToken], ["active", activeToken], ["system_admin", adminToken]]) {
  assert.match(token, /^[A-Za-z0-9_-]{43}=$/,
    label + " Session 必须是合成的 256-bit padded base64url Token");
}

const browser = await chromium.launch({
  headless: true,
  args: ["--host-resolver-rules=MAP localhost 127.0.0.1"],
});

async function newContext(token, label) {
  const context = await browser.newContext();
  const page = await context.newPage();
  if (token) {
    const cdp = await context.newCDPSession(page);
    const result = await cdp.send("Network.setCookie", {
      name: "__Host-session",
      value: token,
      url: baseUrl.href,
      httpOnly: true,
      secure: true,
      sameSite: "Lax",
    });
    await cdp.detach();
    assert.equal(result.success, true, label + " Secure __Host-session Cookie 必须写入成功");
    const cookies = await context.cookies(baseUrl.href);
    assert.equal(cookies.filter((cookie) => cookie.name === "__Host-session").length, 1);
  }
  return { context, page };
}

async function navigateAndSettle(page, path, expectedPath = path) {
  await page.goto(new URL(path, baseUrl).href, { waitUntil: "domcontentloaded" });
  await page.waitForFunction(
    (expected) => window.location.pathname === expected,
    expectedPath,
    { timeout: 10_000 },
  );
  await page.waitForLoadState("domcontentloaded");
}

try {
  // 匿名访问受保护页面和改密页都必须被前端会话守卫送到登录页。
  {
    const { context, page } = await newContext(null, "匿名用户");
    await navigateAndSettle(page, "/my-tasks", "/login");
    await page.locator("#login-form").waitFor({ state: "visible" });
    await navigateAndSettle(page, "/change-password", "/login");
    await page.locator("#login-form").waitFor({ state: "visible" });
    await context.close();
  }

  // pending 用户只能进入改密流程；不得借由 /login 或业务页面绕过首次改密。
  {
    const { context, page } = await newContext(pendingToken, "pending 用户");
    await navigateAndSettle(page, "/my-tasks", "/change-password");
    await page.locator("#change-password-form").waitFor({ state: "visible" });
    const session = await page.evaluate(async () => {
      const response = await fetch("/api/auth/session", {
        credentials: "same-origin",
        cache: "no-store",
        headers: { accept: "application/json" },
      });
      return { status: response.status, headers: Object.fromEntries(response.headers), body: await response.json() };
    });
    assert.equal(session.status, 200);
    assert.equal(session.body.ok, true);
    assert.equal(session.body.user.status, "pending");
    assert.equal(session.body.next_action, "change_password");
    assert.equal(session.headers["cache-control"], "no-store");
    await navigateAndSettle(page, "/login", "/change-password");
    await page.locator("#change-password-form").waitFor({ state: "visible" });
    await context.close();
  }

  // active 用户访问 /login 应进入工作台；主动改密页面仍然允许访问。
  {
    const { context, page } = await newContext(activeToken, "active 用户");
    await navigateAndSettle(page, "/login", "/");
    assert.equal(new URL(page.url()).pathname, "/");
    await navigateAndSettle(page, "/change-password", "/change-password");
    await page.locator("#change-password-form").waitFor({ state: "visible" });
    await context.close();
  }

  // Session API 不可用时，前端不能猜测身份或错误地重定向用户。
  {
    const { context, page } = await newContext(null, "认证查询不可用");
    await page.route("**/api/auth/session", async (route) => {
      await route.fulfill({
        status: 503,
        headers: { "content-type": "application/json", "cache-control": "no-store" },
        body: JSON.stringify({ ok: false, error: "authentication_unavailable", user: null }),
      });
    });
    const unavailableSessionResponse = page.waitForResponse((response) =>
      new URL(response.url()).pathname === "/api/auth/session" && response.status() === 503
    );
    await page.goto(new URL("/my-tasks", baseUrl).href, { waitUntil: "domcontentloaded" });
    const response = await unavailableSessionResponse;
    assert.equal(response.headers()["cache-control"], "no-store");
    await page.waitForTimeout(100);
    assert.equal(new URL(page.url()).pathname, "/my-tasks",
      "Session 查询不可用时不得猜测身份或重定向");
    await context.close();
  }

  // 错误或未知账号必须统一拒绝，且浏览器恢复登录表单并避免回显密码。
  {
    const { context, page } = await newContext(null, "无效凭据登录");
    await navigateAndSettle(page, "/login", "/login");
    await page.locator("#login-username").fill("synthetic-invalid-navigation-user");
    const submittedPassword = "synthetic-invalid-password-never-echo";
    await page.locator("#login-password").fill(submittedPassword);
    const responsePromise = page.waitForResponse((response) =>
      new URL(response.url()).pathname === "/api/auth/login"
    );
    await page.locator("#login-submit").click();
    const response = await responsePromise;
    assert.equal(response.status(), 401);
    const body = await response.json();
    assert.deepEqual(
      { ok: body.ok, error: body.error, user: body.user, next_action: body.next_action },
      { ok: false, error: "invalid_credentials", user: null, next_action: null },
    );
    assert.equal(response.headers()["cache-control"], "no-store");
    assert.equal(response.headers()["set-cookie"] ?? null, null);
    await page.waitForFunction(() => {
      const message = document.querySelector("#login-message");
      const submit = document.querySelector("#login-submit");
      return message?.textContent?.includes("账号或密码错误") && submit?.disabled === false;
    });
    const message = await page.locator("#login-message").textContent();
    assert.ok(!message.includes(submittedPassword), "登录错误提示不得回显密码");
    assert.ok(!JSON.stringify(body).includes(submittedPassword));
    assert.equal((await context.cookies(baseUrl.href)).some((cookie) => cookie.name === "__Host-session"), false);
    await context.close();
  }

  // pending 用户用正确初始密码完成首次改密，账号激活并撤销旧 Session。
  {
    const { context, page } = await newContext(pendingToken, "首次改密");
    await navigateAndSettle(page, "/change-password", "/change-password");
    const currentPassword = "fixture-current-password";
    const newPassword = "synthetic-new-password-12";
    await page.locator("#change-password-current").fill(currentPassword);
    await page.locator("#change-password-new").fill(newPassword);
    await page.locator("#change-password-confirm").fill(newPassword);
    let responseBody;
    await page.route("**/api/auth/change-password", async (route) => {
      const upstream = await route.fetch();
      responseBody = await upstream.json();
      await route.fulfill({ response: upstream, body: JSON.stringify(responseBody) });
    });
    const responsePromise = page.waitForResponse((response) => {
      return new URL(response.url()).pathname === "/api/auth/change-password";
    });
    await page.locator("#change-password-submit").click();
    const response = await responsePromise;
    assert.equal(response.status(), 200);
    const body = responseBody;
    assert.ok(body, "改密响应必须在浏览器跳转前被测试路由完整读取");
    assert.equal(body.ok, true);
    assert.equal(body.error, null);
    assert.equal(body.next_action, "login");
    assert.equal(Object.hasOwn(body, "auth_version"), false,
      "改密错误响应不得暴露 auth_version");
    assert.equal(response.headers()["cache-control"], "no-store");
    assert.equal(await page.waitForURL((url) => url.pathname === "/login"), undefined);
    await page.locator("#login-form").waitFor({ state: "visible" });
    assert.equal(JSON.stringify(body).includes(currentPassword), false);
    assert.equal(JSON.stringify(body).includes(newPassword), false);
    const session = await page.evaluate(async () => {
      const response = await fetch("/api/auth/session", {
        credentials: "same-origin",
        cache: "no-store",
        headers: { accept: "application/json" },
      });
      return { status: response.status, body: await response.json() };
    });
    assert.equal(session.status, 401);
    assert.equal(session.body.ok, false);
    assert.equal(session.body.error, "unauthenticated");
    await context.close();
  }

  // system_admin 的真实目录按钮成功重置密码，只在 UI 展示一次性凭据。
  {
    const { context, page } = await newContext(adminToken, "system_admin 管理员重置密码");
    const pageErrors = [];
    page.on("pageerror", (error) => pageErrors.push(error.message));
    await navigateAndSettle(page, "/admin/users", "/admin/users");
    await page.locator("#global-user-directory").waitFor({ state: "visible" });

    const searchResponsePromise = page.waitForResponse((response) => {
      const url = new URL(response.url());
      return url.pathname === "/api/admin/users"
        && response.request().method() === "GET"
        && url.searchParams.get("q") === "smoke-member";
    });
    await page.locator("#global-user-directory-search").fill("smoke-member");
    await page.locator("#global-user-directory-search-button").click();
    const searchResponse = await searchResponsePromise;
    assert.equal(searchResponse.status(), 200, "管理员账号目录搜索必须成功");
    const directoryBody = await searchResponse.json();
    assert.ok(directoryBody.ok, "管理员账号目录 API 必须返回 ok");
    const targetUser = directoryBody.users.find((user) => user.username === "smoke-member");
    assert.ok(targetUser, "账号目录搜索结果必须包含精确用户名 smoke-member");
    assert.equal(Number.isSafeInteger(targetUser.id) && targetUser.id > 0, true,
      "管理员账号目录必须返回有效的目标用户 ID");
    const rows = page.locator("#global-user-directory-list tbody tr");
    await page.waitForFunction((username) =>
      Array.from(document.querySelectorAll("#global-user-directory-list tbody tr"))
        .some((candidate) => candidate.cells[1]?.textContent?.trim() === username),
    targetUser.username);
    const matchingRowIndexes = await rows.evaluateAll((items, username) =>
      items.flatMap((candidate, index) =>
        candidate.cells[1]?.textContent?.trim() === username ? [index] : []
      ),
    targetUser.username);
    assert.equal(matchingRowIndexes.length, 1,
      "管理员账号目录 UI 必须且只能渲染一个精确用户名匹配行");
    const row = rows.nth(matchingRowIndexes[0]);
    const rowCells = row.locator("td");
    assert.equal(await rowCells.nth(0).innerText(), String(targetUser.id),
      "账号目录 UI 行 ID 必须与搜索 API 返回的目标账号 ID 一致");
    assert.equal(await rowCells.nth(1).innerText(), targetUser.username);
    const resetButton = row.getByRole("button", { name: "重置密码", exact: true });
    await resetButton.waitFor({ state: "visible" });
    assert.equal(await resetButton.isEnabled(), true);

    let confirmationMessage = "";
    page.once("dialog", async (dialog) => {
      confirmationMessage = dialog.message();
      await dialog.accept();
    });
    const expectedResetPath = `/api/admin/users/${targetUser.id}/reset-password`;
    const resetResponsePromise = page.waitForResponse((response) =>
      new URL(response.url()).pathname === expectedResetPath
      && response.request().method() === "POST"
    );
    await resetButton.click();
    const resetResponse = await resetResponsePromise;
    assert.match(confirmationMessage, /smoke-member|重置/);
    assert.equal(resetResponse.status(), 200, "MD5 认证可用时管理员密码重置必须成功");
    const resetBody = await resetResponse.json();
    assert.equal(resetBody.ok, true);
    assert.equal(resetBody.error, null);
    assert.equal(resetBody.user_id, targetUser.id);
    assert.match(resetBody.initial_password, /^[0-9a-f]{48}$/);
    assert.equal(resetResponse.headers()["cache-control"], "no-store");
    assert.equal(resetResponse.headers()["set-cookie"] ?? null, null);
    assert.equal(Object.hasOwn(resetBody, "password_hash"), false);
    assert.equal(Object.hasOwn(resetBody, "token"), false);
    await page.waitForFunction(() =>
      document.querySelector("#global-user-directory-message")?.textContent?.includes("密码已重置") === true
    );
    assert.equal(await resetButton.isEnabled(), true, "重置完成后账号目录按钮必须恢复可操作");
    assert.equal(await page.locator("#one-time-credential").isVisible(), true,
      "重置成功后必须显示一次性密码面板");
    assert.equal(await page.locator("#one-time-credential-username").textContent(), "smoke-member");
    assert.equal(await page.locator("#one-time-credential-password").textContent(), resetBody.initial_password);
    const cookies = await context.cookies(baseUrl.href);
    assert.deepEqual(
      cookies.filter((cookie) => cookie.name === "__Host-session").map((cookie) => cookie.value),
      [adminToken],
      "密码重置不得更换或清除现有管理员 Session Cookie",
    );
    assert.deepEqual(pageErrors, [], "管理员密码重置成功不应产生未处理 JavaScript 异常");
    await context.close();
  }

  process.stdout.write(
    "Auth navigation and MD5 credential browser smoke passed: anonymous/pending/active redirects, unavailable Session behavior, invalid-login rejection, first-password change and administrator reset UI.\n",
  );
} finally {
  await browser.close();
}
