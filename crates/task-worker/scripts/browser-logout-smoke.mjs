import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { chromium } from "playwright";

const [baseUrl, adminToken, memberToken, membershipManagerToken, membershipTargetToken, archiveTargetToken] = process.argv.slice(2);
assert.ok(baseUrl, "必须传入本地 Wrangler Worker URL");
assert.ok(adminToken, "必须传入仅供本地 smoke 的管理员 Session Token");
assert.ok(memberToken, "必须传入独立的成员通知隔离 Session Token");
assert.ok(membershipManagerToken, "必须传入独立的团队经理成员管理 Session Token");
assert.ok(membershipTargetToken, "必须传入独立的直属下级 Session Token");
assert.ok(archiveTargetToken, "必须传入仅供本地 smoke 的待归档账号 Session Token");
assert.equal(new URL(baseUrl).hostname, "localhost", "浏览器 smoke 必须使用 Secure Cookie 可信的 localhost origin");

async function seedSessionCookie(context, page, token, identity) {
  const cdp = await context.newCDPSession(page);
  const result = await cdp.send("Network.setCookie", {
    name: "__Host-session",
    value: token,
    url: baseUrl,
    httpOnly: true,
    secure: true,
    sameSite: "Lax",
  });
  await cdp.detach();
  assert.equal(result.success, true, `Chromium 必须接受${identity}的 Secure __Host-session Cookie`);
  assert.ok(
    (await context.cookies(baseUrl)).some((cookie) => cookie.name === "__Host-session"),
    `Chromium 必须将${identity}的 Session Cookie 写入独立上下文`,
  );
}

const expectedSecurityHeaders = Object.freeze({
  "x-content-type-options": "nosniff",
  "referrer-policy": "strict-origin-when-cross-origin",
  "x-frame-options": "DENY",
  "permissions-policy": "camera=(), microphone=(), geolocation=()",
  "cross-origin-opener-policy": "same-origin",
  "cross-origin-resource-policy": "same-origin",
});

function assertSecurityHeaders(headers, context) {
  for (const [name, value] of Object.entries(expectedSecurityHeaders)) {
    assert.equal(
      headers[name],
      value,
      `${context} 必须返回 ${name}: ${value}`,
    );
  }
}

function assertNoStore(headers, context) {
  assert.equal(
    headers["cache-control"],
    "no-store",
    `${context} 必须返回且只返回 Cache-Control: no-store`,
  );
}

const browser = await chromium.launch({
  headless: true,
  args: ["--host-resolver-rules=MAP localhost 127.0.0.1"],
});
try {
  const context = await browser.newContext();
  const page = await context.newPage();
  await seedSessionCookie(context, page, adminToken, "管理员");
  const pageErrors = [];
  page.on("pageerror", (error) => pageErrors.push(error.message));
  page.on("dialog", async (dialog) => {
    assert.equal(dialog.type(), "confirm");
    await dialog.accept();
  });

  const response = await page.goto(new URL("/admin/users", baseUrl).href, {
    waitUntil: "domcontentloaded",
  });
  assert.equal(response?.status(), 200, "管理员账号页面必须正常打开");
  assertSecurityHeaders(response.headers(), "管理员 SSR 页面");
  assertNoStore(response.headers(), "管理员 SSR 页面");
  const cssAssetUrl = await page.locator('link[rel="stylesheet"]').first().getAttribute("href");
  assert.ok(cssAssetUrl, "SSR 页面必须引用 CSS 静态资源");
  const cssAssetResponse = await page.request.get(new URL(cssAssetUrl, baseUrl).href);
  assert.equal(cssAssetResponse.status(), 200, "CSS 静态资源必须正常返回");
  assertSecurityHeaders(cssAssetResponse.headers(), "CSS 静态资源");
  const missingRouteResponse = await page.request.get(
    new URL("/__security_headers_smoke_not_found__", baseUrl).href,
  );
  assert.equal(missingRouteResponse.status(), 404, "未知路由必须返回 404");
  assertSecurityHeaders(missingRouteResponse.headers(), "404 路由响应");
  assertNoStore(missingRouteResponse.headers(), "404 路由响应");

  const sessionStatusResponse = await page.request.get(
    new URL("/api/auth/session", baseUrl).href,
  );
  assert.equal(sessionStatusResponse.status(), 200, "有效 Session 必须可读取当前状态");
  assertNoStore(sessionStatusResponse.headers(), "认证 Session API");

  // 本地 smoke 只配置本次运行生成的临时合成 Secret；该请求不带 Header，必须拒绝且不泄露一次性凭据。
  const bootstrapWithoutSecret = await page.request.post(
    new URL("/api/auth/bootstrap", baseUrl).href,
    {
      data: {
        username: "bootstrap-security-smoke",
        display_name: "Bootstrap 安全边界测试",
        email: null,
      },
    },
  );
  assert.ok(
    [401, 503].includes(bootstrapWithoutSecret.status()),
    `未配置或未提供初始化 Secret 时必须拒绝 Bootstrap：HTTP ${bootstrapWithoutSecret.status()}`,
  );
  const bootstrapWithoutSecretBody = await bootstrapWithoutSecret.json();
  assert.equal(bootstrapWithoutSecretBody.ok, false);
  assert.ok([
    "bootstrap_unauthorized",
    "bootstrap_secret_unavailable",
  ].includes(bootstrapWithoutSecretBody.error));
  assert.equal(bootstrapWithoutSecretBody.user_id, null);
  assert.equal(bootstrapWithoutSecretBody.username, null);
  assert.equal(bootstrapWithoutSecretBody.initial_password, null,
    "Bootstrap 未授权响应不得包含一次性初始密码");
  assertNoStore(bootstrapWithoutSecret.headers(), "Bootstrap 未授权响应");

  // 同源请求必须正常进入路由；无 Origin/Fetch Metadata 的非浏览器请求遵循 Topcoat 默认策略。
  const sameOriginLoginStatus = await page.evaluate(async () => {
    const response = await fetch("/api/auth/login", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: "{}",
    });
    return response.status;
  });
  assert.notEqual(sameOriginLoginStatus, 403, "同源 POST 不得被 OriginPolicy 拒绝");

  const nonBrowserLoginResponse = await page.request.post(
    new URL("/api/auth/login", baseUrl).href,
    { data: "{}", headers: { "content-type": "application/json" } },
  );
  assert.notEqual(nonBrowserLoginResponse.status(), 403,
    "缺少 Origin/Fetch Metadata 的非浏览器请求应遵循 Topcoat 默认策略");

  const crossSiteLoginResponse = await page.request.post(
    new URL("/api/auth/login", baseUrl).href,
    {
      data: "{}",
      headers: {
        "content-type": "application/json",
        origin: "https://attacker.example",
        "sec-fetch-site": "cross-site",
      },
    },
  );
  assert.equal(crossSiteLoginResponse.status(), 403,
    "跨站登录 POST 必须在身份验证前由 OriginPolicy 拒绝");
  assertNoStore(crossSiteLoginResponse.headers(), "跨站登录拒绝响应");

  // 身份/账号路由的 8 KiB 上限必须返回 413，普通业务 API 不受此窄范围限制。
  const oversizedIdentityBody = JSON.stringify({ padding: "x".repeat(9 * 1024) });
  const oversizedIdentityResults = await page.evaluate(async (body) => {
    const paths = ["/api/auth/login", "/api/admin/users", "/api/manager/users"];
    return Promise.all(paths.map(async (path) => {
      const response = await fetch(path, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body,
      });
      return { path, status: response.status };
    }));
  }, oversizedIdentityBody);
  for (const result of oversizedIdentityResults) {
    assert.equal(result.status, 413,
      `${result.path} 超过 8 KiB 必须返回 413`);
  }

  const withinLimitPrefix = '{"username":"","password":"","padding":"';
  const withinLimitSuffix = '"}';
  const withinLimitBody = withinLimitPrefix
    + "x".repeat(8 * 1024 - withinLimitPrefix.length - withinLimitSuffix.length)
    + withinLimitSuffix;
  assert.equal(withinLimitBody.length, 8 * 1024,
    "8 KiB 边界请求必须按字节精确构造");
  const withinLimitResponse = await page.request.post(
    new URL("/api/auth/login", baseUrl).href,
    { data: withinLimitBody, headers: { "content-type": "application/json" } },
  );
  assert.notEqual(withinLimitResponse.status(), 413,
    "请求体恰好 8 KiB 时不得被识别为超限");

  const oversizedBusinessResponse = await page.request.post(
    new URL("/api/work-logs/query", baseUrl).href,
    {
      data: JSON.stringify({
        before_id: null,
        limit: 1,
        padding: "x".repeat(9 * 1024),
      }),
      headers: { "content-type": "application/json" },
    },
  );
  assert.notEqual(oversizedBusinessResponse.status(), 413,
    "8 KiB 身份路由限制不得误伤普通业务 API");
  await page.locator("#logout-button").waitFor({ state: "visible" });
  assert.equal(
    (await page.locator("#logout-button").innerText()).trim(),
    "退出登录",
  );

  // 管理员可通过账号目录编辑显示名称/邮箱；邮箱不出现在目录 GET 响应中。
  const profileUserId = 940000004;
  const profileUsername = "smoke-browser-member";
  const profileDisplayName = "通知隔离测试成员-资料更新";
  const profileRow = () => page.locator("#global-user-directory-list tbody tr")
    .filter({ hasText: profileUsername });
  await profileRow().waitFor({ state: "visible" });
  assert.equal(
    await profileRow().getByRole("button", { name: "编辑资料" }).count(),
    1,
    "具有 user:update:all 的系统管理员必须看到编辑资料操作",
  );

  async function saveProfileChange({ displayName, email, clearEmail = false }) {
    const row = profileRow();
    await row.getByRole("button", { name: "编辑资料" }).click();
    const form = page.locator(
      `form[data-account-profile-user-id="${profileUserId}"]`,
    );
    await form.waitFor({ state: "visible" });
    if (displayName !== undefined) {
      await form.locator('input[name="display_name"]').fill(displayName);
    }
    if (email !== undefined) {
      await form.locator('input[name="email"]').fill(email);
    }
    if (clearEmail) {
      await form.locator('input[name="clear_email"]').check();
    }

    const [patchResponse] = await Promise.all([
      page.waitForResponse((item) =>
        new URL(item.url()).pathname === `/api/admin/users/${profileUserId}`
        && item.request().method() === "PATCH"),
      form.getByRole("button", { name: "保存资料" }).click(),
    ]);
    const patchBody = await patchResponse.json();
    assert.equal(
      patchResponse.status(),
      200,
      `管理员资料 PATCH 必须成功：${JSON.stringify(patchBody)}`,
    );
    assert.deepEqual(patchBody, {
      ok: true,
      error: null,
      user_id: profileUserId,
      changed: true,
    }, "资料更新响应不得暴露邮箱或其他账号敏感字段");
  }

  await saveProfileChange({ displayName: profileDisplayName });
  await page.locator("#global-user-directory-list").getByText(profileDisplayName).waitFor({
    state: "visible",
  });
  await saveProfileChange({ email: "profile-smoke@example.invalid" });
  await saveProfileChange({ clearEmail: true });
  await page.locator("#global-user-directory-list").getByText(profileDisplayName).waitFor({
    state: "visible",
  });

  const crossSiteProfilePatch = await page.request.patch(
    new URL(`/api/admin/users/${profileUserId}`, baseUrl).href,
    {
      data: JSON.stringify({ display_name: profileDisplayName }),
      headers: {
        "content-type": "application/json",
        origin: "https://attacker.example",
        "sec-fetch-site": "cross-site",
      },
    },
  );
  assert.equal(crossSiteProfilePatch.status(), 403,
    "跨站账号资料 PATCH 必须被 OriginPolicy 拒绝");
  assertNoStore(crossSiteProfilePatch.headers(), "跨站账号资料 PATCH 拒绝响应");

  // 管理员账号详情必须返回完整组织关系，但不得暴露凭据、认证版本或 Session。
  const [adminDetailResponse] = await Promise.all([
    page.waitForResponse((response) =>
      new URL(response.url()).pathname === `/api/admin/users/${profileUserId}`
      && response.request().method() === "GET"),
    profileRow().getByRole("button", { name: "查看详情" }).click(),
  ]);
  assert.equal(adminDetailResponse.status(), 200, "管理员详情 API 必须成功");
  assertNoStore(adminDetailResponse.headers(), "管理员账号详情 API");
  const adminDetailBody = await adminDetailResponse.json();
  assert.equal(adminDetailBody.ok, true);
  assert.equal(adminDetailBody.user.username, profileUsername);
  assert.equal(adminDetailBody.user.display_name, profileDisplayName);
  assert.equal(adminDetailBody.user.email, null, "显式清除邮箱后，管理员详情应返回 null");
  assert.deepEqual(Object.keys(adminDetailBody.user).sort(), [
    "created_at", "created_by", "display_name", "email", "id", "manager_id",
    "projects", "roles", "status", "teams", "username",
  ].sort(), "管理员详情只能返回 Spec 定义的非敏感字段");
  assert.ok(Array.isArray(adminDetailBody.user.teams));
  assert.ok(Array.isArray(adminDetailBody.user.projects));
  assert.ok(Array.isArray(adminDetailBody.user.roles));
  const adminDetailRow = page.locator(
    `#global-user-directory-list tr.account-detail-row[data-user-id="${profileUserId}"]`,
  );
  await adminDetailRow.locator(".account-detail-section").nth(2).waitFor({ state: "visible" });
  assert.equal(await adminDetailRow.locator(".account-detail-section").count(), 3,
    "管理员详情 UI 必须展示团队、项目和角色记录三个区段");
  assert.match(await adminDetailRow.innerText(), /账号详情：/);
  assert.equal(await profileRow().getByRole("button", { name: "收起详情" }).count(), 1);
  await profileRow().getByRole("button", { name: "收起详情" }).click();
  assert.equal(await page.locator(
    `#global-user-directory-list tr.account-detail-row[data-user-id="${profileUserId}"]`,
  ).count(), 0, "管理员详情必须支持收起");

  // 通过真实 Chromium 管理界面执行账号终态归档，而不是只验证 API。
  const archiveTargetId = 910000005;
  const archiveTargetUsername = "smoke-archive-target";
  const archiveTargetRow = () => page.locator("#global-user-directory-list tbody tr")
    .filter({ hasText: archiveTargetUsername });
  const accountStatusFilter = page.locator("#global-user-directory-status");
  await accountStatusFilter.selectOption("disabled");
  const [disabledDirectoryResponse] = await Promise.all([
    page.waitForResponse((response) =>
      new URL(response.url()).pathname === "/api/admin/users"
      && new URL(response.url()).searchParams.get("status") === "disabled"),
    page.locator("#global-user-directory-filter").evaluate((form) => form.requestSubmit()),
  ]);
  assert.equal(disabledDirectoryResponse.status(), 200,
    "管理员必须能按 disabled 状态筛选账号目录");
  await archiveTargetRow().waitFor({ state: "visible" });
  assert.match(await archiveTargetRow().innerText(), /已禁用/,
    "归档前目录必须显示目标账号为已禁用");
  const archiveButton = archiveTargetRow().getByRole("button", { name: "归档账号" });
  assert.equal(await archiveButton.count(), 1,
    "系统管理员必须对已禁用账号看到归档操作");
  const [archiveResponse] = await Promise.all([
    page.waitForResponse((response) =>
      new URL(response.url()).pathname === `/api/admin/users/${archiveTargetId}/archive`
      && response.request().method() === "POST"),
    archiveButton.click(),
  ]);
  assert.equal(archiveResponse.status(), 200, "账号目录 UI 归档请求必须成功");
  const archiveBody = await archiveResponse.json();
  assert.deepEqual(archiveBody, {
    ok: true,
    error: null,
    user_id: archiveTargetId,
    status: "archived",
  }, "归档 UI 响应不得泄露 Session 或凭据字段");
  await page.waitForFunction(() =>
    document.querySelector("#global-user-directory-message")?.textContent?.includes("已终态归档"),
  );
  await accountStatusFilter.selectOption("archived");
  const [archivedDirectoryResponse] = await Promise.all([
    page.waitForResponse((response) =>
      new URL(response.url()).pathname === "/api/admin/users"
      && new URL(response.url()).searchParams.get("status") === "archived"),
    page.locator("#global-user-directory-filter").evaluate((form) => form.requestSubmit()),
  ]);
  assert.equal(archivedDirectoryResponse.status(), 200,
    "管理员必须能查询归档账号目录");
  await archiveTargetRow().waitFor({ state: "visible" });
  assert.match(await archiveTargetRow().innerText(), /已归档/,
    "归档后目录必须显示终态状态");
  assert.equal(await archiveTargetRow().getByRole("button", { name: "归档账号" }).count(), 0,
    "归档账号不得再次出现归档操作");
  const archiveReplayResponse = await page.request.post(
    new URL(`/api/admin/users/${archiveTargetId}/archive`, baseUrl).href,
    { data: {} },
  );
  assert.equal(archiveReplayResponse.status(), 409,
    "归档后的重复请求必须在仍有效的管理员 Session 下返回 409");
  assert.equal((await archiveReplayResponse.json()).error, "archived_account_immutable");

  // 归档后，原目标 Session 必须立即失效；使用独立浏览器上下文避免管理员 Cookie 污染。
  const archiveTargetContext = await browser.newContext();
  try {
    const archiveTargetPage = await archiveTargetContext.newPage();
    await seedSessionCookie(archiveTargetContext, archiveTargetPage, archiveTargetToken, "待归档账号");
    const revokedSessionResponse = await archiveTargetPage.request.get(
      new URL("/api/auth/session", baseUrl).href,
    );
    assert.equal(revokedSessionResponse.status(), 401,
      "账号归档后旧 Session 必须立即失效");
    assert.equal((await revokedSessionResponse.json()).error, "unauthenticated");
  } finally {
    await archiveTargetContext.close();
  }

  // 管理员系统设置只允许读取非敏感状态和 Runbook；页面不触发远程写操作。
  const settingsRequests = [];
  page.on("request", (request) => {
    const path = new URL(request.url()).pathname;
    if ([
      "/api/admin/settings/status",
      "/api/admin/backup/status",
      "/api/admin/backup/runbook",
    ].includes(path)) {
      settingsRequests.push(`${request.method()} ${path}`);
    }
  });
  const settingsPageResponse = await page.goto(
    new URL("/admin/settings", baseUrl).href,
    { waitUntil: "domcontentloaded" },
  );
  assert.equal(settingsPageResponse?.status(), 200, "系统设置页面必须正常打开");
  await page.waitForFunction(() =>
    document.querySelector("#settings-message")?.dataset.state === "success"
  );
  assert.deepEqual(
    settingsRequests.sort(),
    [
      "GET /api/admin/backup/runbook",
      "GET /api/admin/backup/status",
      "GET /api/admin/settings/status",
    ],
    "系统设置页只能读取三个只读 API，不得发起任何备份、恢复或部署写请求",
  );
  assert.equal(
    await page.locator("#admin-settings button").count(),
    1,
    "系统设置页只能提供刷新按钮，不应出现远程运维操作按钮",
  );
  const settingsText = await page.locator("#admin-settings").innerText();
  assert.ok(settingsText.includes("Manifest 登记"), "页面必须显示 manifest 登记状态");
  assert.ok(settingsText.includes("未登记"), "未连接登记仓储时必须明确显示未登记");
  assert.ok(
    settingsText.includes("浏览器远程 D1 导出"),
    "Runbook 必须明确列出禁止通过浏览器执行的远程 D1 操作",
  );

  // 验证真实 TaskEvent 生成的站内通知可见、可逐条标记和批量标记已读。
  const notificationPageResponse = await page.goto(
    new URL("/notifications", baseUrl).href,
    { waitUntil: "domcontentloaded" },
  );
  assert.equal(notificationPageResponse?.status(), 200, "站内通知页面必须正常打开");
  await page.locator("#notification-list .notification-item").first().waitFor({ state: "visible" });

  // 其他 smoke 任务也会产生通知；只对本次专用任务断言两条事件通知。
  const notificationFixtureTaskId = 910000101;
  const adminNotificationResponse = await page.request.get(
    new URL("/api/notifications?limit=100", baseUrl).href,
  );
  assert.equal(adminNotificationResponse.status(), 200);
  const adminNotificationBody = await adminNotificationResponse.json();
  assert.equal(adminNotificationBody.ok, true);
  const fixtureTaskNotifications = adminNotificationBody.notifications.filter(
    (notification) => notification.task_id === notificationFixtureTaskId,
  );
  assert.equal(fixtureTaskNotifications.length, 2,
    `专用通知任务应产生两条 TaskEvent 通知：${JSON.stringify(adminNotificationBody)}`);
  assert.deepEqual(
    fixtureTaskNotifications.map((notification) => notification.notification_type).sort(),
    ["task_blocked", "task_progress_updated"],
    "进展更新和阻塞事件必须分别生成对应类型通知",
  );
  assert.ok(
    fixtureTaskNotifications.every((notification) => notification.read_at == null),
    "专用通知任务生成的两条通知都应初始未读",
  );

  const unreadCountResponse = await page.request.get(
    new URL("/api/notifications/unread-count", baseUrl).href,
  );
  assert.equal(unreadCountResponse.status(), 200);
  const unreadCountBody = await unreadCountResponse.json();
  assert.equal(unreadCountBody.ok, true);
  const initialUnreadCount = unreadCountBody.unread_count;
  const unreadNotifications = adminNotificationBody.notifications.filter(
    (notification) => notification.read_at == null,
  );
  assert.equal(initialUnreadCount, unreadNotifications.length,
    `未读数量 API 必须与当前管理员通知列表中的未读记录一致：${JSON.stringify({ unreadCountBody, notifications: adminNotificationBody.notifications })}`);

  try {
    await page.waitForFunction(
      (expected) => document.querySelector("#notification-unread-count")?.textContent?.trim() === expected,
      `未读数量：${unreadCountBody.unread_count}`,
      { timeout: 5_000 },
    );
  } catch (error) {
    const displayedCount = await page.locator("#notification-unread-count").textContent();
    const notificationStatus = await page.locator("#notification-message").innerText();
    throw new Error(
      `通知页未显示服务端未读数量；displayed=${JSON.stringify(displayedCount)}, status=${JSON.stringify(notificationStatus)}, pageErrors=${JSON.stringify(pageErrors)}, api=${JSON.stringify(unreadCountBody)}`,
      { cause: error },
    );
  }
  assert.equal(await page.locator("#notification-list .notification-item").count(), Math.min(adminNotificationBody.notifications.length, 20));

  // 用管理员通知 ID 再以完全独立的成员 Session 验证收件人隔离。
  const foreignNotificationId = fixtureTaskNotifications[0].id;

  const memberContext = await browser.newContext();
  try {
    const memberPage = await memberContext.newPage();
    const memberPageErrors = [];
    memberPage.on("pageerror", (error) => memberPageErrors.push(error.message));
    await seedSessionCookie(memberContext, memberPage, memberToken, "成员");

    // 先导航到应用同源页面，确保相对 fetch URL 具有有效的 document base URL。
    const memberPageResponse = await memberPage.goto(
      new URL("/notifications", baseUrl).href,
      { waitUntil: "domcontentloaded" },
    );
    assert.equal(memberPageResponse?.status(), 200, "成员通知页面必须正常打开");

    const unauthorizedSettingsRead = await memberPage.evaluate(async () => {
      const response = await fetch("/api/admin/settings/status", {
        method: "GET",
        credentials: "same-origin",
      });
      return {
        status: response.status,
        body: await response.json(),
        securityHeaders: Object.fromEntries(
          [...["x-content-type-options","referrer-policy","x-frame-options","permissions-policy","cross-origin-opener-policy","cross-origin-resource-policy","cache-control"]].map((name) => [name, response.headers.get(name)]),
        ),
      };
    });
    assert.equal(unauthorizedSettingsRead.status, 403,
      "普通成员不能读取系统管理员设置和运行状态");
    assert.equal(unauthorizedSettingsRead.body.error, "permission_denied");
    assertSecurityHeaders(unauthorizedSettingsRead.securityHeaders, "API 403 响应");
    assertNoStore(unauthorizedSettingsRead.securityHeaders, "API 403 响应");

    const unauthorizedProfileUpdate = await memberPage.evaluate(async (userId) => {
      const response = await fetch(`/api/admin/users/${userId}`, {
        method: "PATCH",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ display_name: "不允许的越权修改" }),
      });
      return { status: response.status, body: await response.json() };
    }, 940000004);
    assert.equal(unauthorizedProfileUpdate.status, 403,
      "普通成员不能调用系统管理员账号资料更新接口");
    assert.equal(unauthorizedProfileUpdate.body.error, "permission_denied");

    const unauthorizedAccountDetail = await memberPage.request.get(
      new URL("/api/admin/users/940000004", baseUrl).href,
    );
    assert.equal(unauthorizedAccountDetail.status(), 403,
      "普通成员不能读取系统管理员账号详情");
    const unauthorizedAccountDetailBody = await unauthorizedAccountDetail.json();
    assert.equal(unauthorizedAccountDetailBody.error, "permission_denied");
    assert.equal(unauthorizedAccountDetailBody.user, null,
      "无权限详情响应不得返回任何账号资料");

    // 成员可能已有自己的通知；验证收件人隔离，不把“成员收件箱必须为空”当作产品规则。
    const memberNotificationsResponse = await memberPage.request.get(
      new URL("/api/notifications?limit=100", baseUrl).href,
    );
    assert.equal(memberNotificationsResponse.status(), 200,
      "成员只能读取自己的通知列表");
    const memberNotificationsBody = await memberNotificationsResponse.json();
    assert.equal(memberNotificationsBody.ok, true);
    assert.ok(
      memberNotificationsBody.notifications.every((notification) =>
        notification.id !== foreignNotificationId
        && notification.task_id !== notificationFixtureTaskId),
      "成员通知列表不得包含管理员专用通知或其任务事件",
    );
    const memberUnreadCountResponse = await memberPage.request.get(
      new URL("/api/notifications/unread-count", baseUrl).href,
    );
    assert.equal(memberUnreadCountResponse.status(), 200);
    const memberUnreadCountBody = await memberUnreadCountResponse.json();
    assert.equal(memberUnreadCountBody.ok, true);
    const initialMemberUnreadCount = memberUnreadCountBody.unread_count;

    try {
      await memberPage.waitForFunction(
        (expected) =>
          document.querySelector("#notification-unread-count")?.textContent?.trim() === expected,
        `未读数量：${initialMemberUnreadCount}`,
        { timeout: 10_000 },
      );
    } catch (error) {
      const displayedCount = await memberPage.locator("#notification-unread-count").textContent();
      const notificationStatus = await memberPage.locator("#notification-message").innerText();
      throw new Error(
        `成员通知页未显示自身 API 未读数量；displayed=${JSON.stringify(displayedCount)}, status=${JSON.stringify(notificationStatus)}, pageErrors=${JSON.stringify(memberPageErrors)}, api=${JSON.stringify({ memberNotificationsBody, memberUnreadCountBody })}`,
        { cause: error },
      );
    }
    assert.equal(
      await memberPage.locator("#notification-list .notification-item").count(),
      Math.min(memberNotificationsBody.notifications.length, 20),
      "成员通知页必须只渲染其自己的分页通知列表",
    );

    const foreignRead = await memberPage.evaluate(async (notificationId) => {
      const response = await fetch("/api/notifications/read", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ notification_id: notificationId }),
      });
      return { status: response.status, body: await response.json() };
    }, foreignNotificationId);
    assert.deepEqual(
      foreignRead,
      { status: 200, body: { ok: true, error: null, updated: false } },
      "成员尝试读取管理员通知必须返回不泄露存在性的幂等结果",
    );

    // 本人进展页面只读取 Session actor 的记录；请求体伪造其他 user_id 不能切换查询身份。
    const workLogsPageResponse = await memberPage.goto(
      new URL("/work-logs", baseUrl).href,
      { waitUntil: "domcontentloaded" },
    );
    assert.equal(workLogsPageResponse?.status(), 200,
      "普通成员必须能够打开本人进展记录页面");
    await memberPage.waitForFunction(() =>
      document.querySelector("#work-logs-message")?.dataset.state === "success"
    );
    const workLogItems = memberPage.locator("#work-logs-list .history-item");
    const ownFixtureItems = workLogItems.filter({ hasText: "本人进展记录测试内容" });
    assert.equal(await ownFixtureItems.count(), 1,
      "本人进展页面必须展示当前成员的专属合成记录");
    const visibleWorkLogTexts = await workLogItems.allTextContents();
    assert.ok(visibleWorkLogTexts.length >= 1,
      "本人进展页面必须展示当前成员自己的进展记录");
    assert.ok(visibleWorkLogTexts.every((value) => !value.includes("其他作者的进度记录")),
      "本人进展页面不得泄露同一任务的其他作者记录");
    const ownWorkLogText = await ownFixtureItems.first().innerText();
    assert.ok(ownWorkLogText.includes("等待外部依赖"));
    assert.ok(ownWorkLogText.includes("完成最终验收"));
    assert.equal(
      await ownFixtureItems.first().locator("a").getAttribute("href"),
      "/tasks/940000101",
      "本人进展记录必须链接到其所属任务详情",
    );

    const forgedWorkLogsStatus = await memberPage.evaluate(async (forgedUserId) => {
      const response = await fetch("/api/work-logs/query", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        credentials: "same-origin",
        body: JSON.stringify({
          before_id: null,
          limit: 50,
          user_id: forgedUserId,
        }),
      });
      return response.status;
    }, 910000001);
    assert.equal(forgedWorkLogsStatus, 400,
      "本人进展查询必须拒绝客户端伪造 user_id 字段");

    // 390px 窄屏回归：导航、本人进展和任务列表不能造成整页横向溢出。
    await memberPage.setViewportSize({ width: 390, height: 844 });
    const mobileWorkLogsLayout = await memberPage.evaluate(() => {
      const shell = document.querySelector(".app-shell");
      const list = document.querySelector("#work-logs-list");
      const rect = list?.getBoundingClientRect();
      return {
        viewportWidth: window.innerWidth,
        documentWidth: document.documentElement.scrollWidth,
        shellDisplay: shell ? getComputedStyle(shell).display : null,
        navItems: document.querySelectorAll(".nav-list .nav-item").length,
        listRight: rect?.right ?? null,
      };
    });
    assert.equal(mobileWorkLogsLayout.viewportWidth, 390);
    assert.equal(mobileWorkLogsLayout.shellDisplay, "block",
      "窄屏应切换为单列应用壳");
    assert.ok(mobileWorkLogsLayout.navItems >= 5,
      "窄屏仍应显示主要导航入口");
    assert.ok(mobileWorkLogsLayout.documentWidth <= 390,
      "本人进展记录页面不得产生整页横向滚动");
    assert.ok(Number.isFinite(mobileWorkLogsLayout.listRight),
      "移动端本人进展列表必须真实渲染");
    assert.ok(mobileWorkLogsLayout.listRight <= 390,
      "本人进展列表不得超出移动端视口");

    const mobileTasksResponse = await memberPage.goto(
      new URL("/my-tasks", baseUrl).href,
      { waitUntil: "domcontentloaded" },
    );
    assert.equal(mobileTasksResponse?.status(), 200,
      "移动端必须能够打开我的任务列表");
    const mobileTasksLayout = await memberPage.evaluate(() => ({
      documentWidth: document.documentElement.scrollWidth,
      viewportWidth: window.innerWidth,
      taskTableWrap: Boolean(document.querySelector(".task-table-wrap")),
    }));
    assert.ok(mobileTasksLayout.documentWidth <= mobileTasksLayout.viewportWidth,
      "我的任务列表在移动端不得产生整页横向滚动");

    const memberUnreadCount = await memberPage.evaluate(async () => {
      const response = await fetch("/api/notifications/unread-count");
      return { status: response.status, body: await response.json() };
    });
    const adminUnreadCount = await page.evaluate(async () => {
      const response = await fetch("/api/notifications/unread-count");
      return { status: response.status, body: await response.json() };
    });
    assert.deepEqual(memberUnreadCount, {
      status: 200,
      body: { ok: true, error: null, unread_count: initialMemberUnreadCount },
    }, "成员读取管理员专用通知不得改变成员自己的未读数量");
    assert.deepEqual(adminUnreadCount, {
      status: 200,
      body: { ok: true, error: null, unread_count: initialUnreadCount },
    }, "跨用户已读请求不得改变管理员未读数量");

    const unauthorizedTeamMutation = await memberPage.evaluate(async () => {
      const response = await fetch("/api/teams/910000201/members/930000006", {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
      });
      return { status: response.status, body: await response.json() };
    });
    assert.equal(unauthorizedTeamMutation.status, 403,
      "普通成员不能管理团队成员关系");
    assert.equal(unauthorizedTeamMutation.body.error, "permission_denied");

    const unauthorizedProjectMutation = await memberPage.evaluate(async () => {
      const response = await fetch("/api/projects/910000203/members/930000006", {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
      });
      return { status: response.status, body: await response.json() };
    });
    assert.equal(unauthorizedProjectMutation.status, 403,
      "普通成员不能管理项目成员关系");
    assert.equal(unauthorizedProjectMutation.body.error, "permission_denied");
    assert.deepEqual(memberPageErrors, []);
  } finally {
    await memberContext.close();
  }

  assert.equal(
    (await page.locator(".notification-panel .directory-hint").innerText()).trim(),
    "站内通知由任务事件自动生成，可逐条或批量标记为已读。",
    "通知页面不得继续显示已过期的只读提示",
  );

  await page.locator(".notification-read-button").first().click();
  await page.waitForFunction(
    (expected) => document.querySelector("#notification-unread-count")?.textContent?.trim() === expected,
    `未读数量：${initialUnreadCount - 1}`,
  );
  assert.equal(
    await page.locator(".notification-read-button").count(),
    Math.max(0, initialUnreadCount - 1),
  );

  await page.locator(".notification-read-all-button").click();
  await page.waitForFunction(() =>
    document.querySelector("#notification-unread-count")?.textContent?.trim() === "未读数量：0"
  );
  assert.equal(await page.locator(".notification-read-button").count(), 0);
  const finalNotificationStatuses = (await page.locator(".notification-status").allTextContents())
    .map((value) => value.trim());
  assert.equal(finalNotificationStatuses.length, adminNotificationBody.notifications.length);
  assert.ok(
    finalNotificationStatuses.every((value) => value === "已读"),
    "单条和批量已读操作后，当前列表中的所有通知都必须显示为已读",
  );

  const adminPageResponse = await page.goto(
    new URL("/admin/users", baseUrl).href,
    { waitUntil: "domcontentloaded" },
  );
  assert.equal(adminPageResponse?.status(), 200, "返回管理员页面后仍必须保持有效 Session");

  // 使用真实 TeamManager/ProjectLeader Scope Session 验证团队与项目成员管理 UI/API。
  const membershipTeamId = 910000201;
  const foreignTeamId = 910000202;
  const membershipProjectId = 910000203;
  const membershipTargetId = 930000006;
  const membershipOutsiderId = 930000007;
  const membershipTargetName = "成员管理验收直属下级";
  const managerContext = await browser.newContext();
  try {
    const managerPage = await managerContext.newPage();
    const managerPageErrors = [];
    managerPage.on("pageerror", (error) => managerPageErrors.push(error.message));
    await seedSessionCookie(managerContext, managerPage, membershipManagerToken, "团队经理");

    const managementPageResponse = await managerPage.goto(
      new URL("/admin/users", baseUrl).href,
      { waitUntil: "domcontentloaded" },
    );
    assert.equal(managementPageResponse?.status(), 200,
      "团队经理必须能够打开组织成员管理页面");
    await managerPage.waitForFunction(({ teamId, projectId }) => {
      const teamScope = document.querySelector("#team-membership-scope");
      const projectScope = document.querySelector("#project-membership-scope");
      return teamScope && projectScope
        && Array.from(teamScope.options).some((option) => option.value === String(teamId))
        && Array.from(projectScope.options).some((option) => option.value === String(projectId))
        && !document.querySelector("#team-membership-panel")?.hidden
        && !document.querySelector("#project-membership-panel")?.hidden;
    }, { teamId: membershipTeamId, projectId: membershipProjectId });

    await managerPage.locator("#team-membership-scope").selectOption(String(membershipTeamId));
    await managerPage.waitForFunction((targetId) =>
      Array.from(document.querySelector("#team-membership-candidate")?.options ?? [])
        .some((option) => option.value === String(targetId)),
    membershipTargetId);
    const teamCandidateIds = await managerPage.locator("#team-membership-candidate").locator("option")
      .evaluateAll((options) => options.map((option) => Number(option.value)).filter(Number.isFinite));
    assert.ok(teamCandidateIds.includes(membershipTargetId),
      "团队候选列表必须包含当前经理的直属下级");
    assert.ok(!teamCandidateIds.includes(membershipOutsiderId),
      "团队候选列表不得包含非直属下级");

    const managerSessionResponse = await managerPage.request.get(
      new URL("/api/auth/session", baseUrl).href,
    );
    assert.equal(managerSessionResponse.status(), 200);
    const managerSessionBody = await managerSessionResponse.json();
    const managerPermissionsResponse = await managerPage.request.get(
      new URL("/api/me/permissions", baseUrl).href,
    );
    assert.equal(managerPermissionsResponse.status(), 200);
    const managerPermissionsBody = await managerPermissionsResponse.json();
    const teamMembershipPermission = managerPermissionsBody.permissions.find(
      (permission) => permission.permission_key === "team:manage_members"
        && permission.scope_type === "team"
        && permission.scope_id === membershipTeamId,
    );
    const candidateResponse = await managerPage.request.get(
      new URL(`/api/teams/${membershipTeamId}/membership-candidates`, baseUrl).href,
    );
    assert.equal(candidateResponse.status(), 200);
    const candidateBody = await candidateResponse.json();
    const directCandidate = candidateBody.candidates.find(
      (candidate) => candidate.id === membershipTargetId,
    );
    assert.equal(managerSessionBody.user.id, 930000005, "成员经理 Cookie 必须映射到合成经理账号");
    assert.ok(teamMembershipPermission, "经理 Session 必须持有对应团队的 team:manage_members 权限");
    assert.equal(directCandidate?.manager_id, 930000005,
      "候选查询必须返回真实直属上级关系");

    await managerPage.locator("#team-membership-candidate").selectOption(String(membershipTargetId));
    const [teamAddResponse] = await Promise.all([
      managerPage.waitForResponse((response) =>
        new URL(response.url()).pathname ===
          `/api/teams/${membershipTeamId}/members/${membershipTargetId}`
        && response.request().method() === "PUT"),
      managerPage.locator("#team-membership-add-button").click(),
    ]);
    const teamAddBody = await teamAddResponse.json();
    const membersAfterTeamAddResponse = await managerPage.request.get(
      new URL(`/api/teams/${membershipTeamId}/members`, baseUrl).href,
    );
    const membersAfterTeamAddBody = membersAfterTeamAddResponse.ok()
      ? await membersAfterTeamAddResponse.json()
      : { status: membersAfterTeamAddResponse.status() };
    const addDiagnosticContext = {
      managerId: managerSessionBody.user.id,
      managerPermission: teamMembershipPermission ?? null,
      directCandidate,
      candidates: candidateBody.candidates.map(({ id, manager_id }) => ({ id, manager_id })),
      membershipResponse: teamAddBody,
      membersAfterAttempt: membersAfterTeamAddBody.members?.map(({ id, user_id, status }) => ({ id, user_id, status })) ?? [],
    };
    assert.equal(
      teamAddResponse.status(),
      200,
      `直属下级加入团队必须成功：${JSON.stringify(addDiagnosticContext)}`,
    );
    assert.equal(teamAddBody.ok, true, JSON.stringify(teamAddBody));
    assert.equal(teamAddBody.status, "active", JSON.stringify(teamAddBody));
    await managerPage.waitForFunction((displayName) =>
      document.querySelector("#team-membership-list")?.textContent?.includes(displayName),
    membershipTargetName);

    // Manager 可授予直属下级 Supervisor，但不能跨级授予 Team Manager。
    await managerPage.locator("#role-scope-type").selectOption("team");
    await managerPage.locator("#role-scope-id").selectOption(String(membershipTeamId));
    await managerPage.waitForFunction(({ scopeId, targetId }) => {
      const scope = document.querySelector("#role-scope-id");
      const target = document.querySelector("#role-target-user");
      return Array.from(scope?.options ?? []).some((option) => option.value === String(scopeId))
        && Array.from(target?.options ?? []).some((option) => option.value === String(targetId));
    }, { scopeId: membershipTeamId, targetId: membershipTargetId });
    await managerPage.locator("#role-target-user").selectOption(String(membershipTargetId));
    await managerPage.waitForFunction(() => {
      const roles = Array.from(document.querySelector("#role-key")?.options ?? [])
        .map((option) => option.value);
      return roles.includes("team_supervisor")
        && !roles.includes("team_manager")
        && !document.querySelector("#role-grant-button")?.disabled;
    });
    await managerPage.locator("#role-key").selectOption("team_supervisor");
    const [supervisorGrantResponse] = await Promise.all([
      managerPage.waitForResponse((response) =>
        new URL(response.url()).pathname === "/api/roles/grant"
        && response.request().method() === "POST"),
      managerPage.locator("#role-grant-button").click(),
    ]);
    assert.equal(supervisorGrantResponse.status(), 200,
      "团队经理必须能将直属下级提升为团队主管");
    assert.deepEqual(await supervisorGrantResponse.json(), { ok: true, error: null });

    const requestRoleGrant = async (request) => managerPage.evaluate(async (payload) => {
      const response = await fetch("/api/roles/grant", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
      });
      return { status: response.status, body: await response.json() };
    }, request);

    const skipLevelRoleGrant = await requestRoleGrant({
      target_user_id: membershipTargetId,
      role_key: "team_leader",
      scope_type: "team",
      scope_id: membershipTeamId,
    });
    assert.equal(skipLevelRoleGrant.status, 403,
      "团队经理不能跳过主管层级直接授予 team_leader");
    assert.equal(skipLevelRoleGrant.body.error, "permission_denied");

    const nonDirectRoleGrant = await requestRoleGrant({
      target_user_id: membershipOutsiderId,
      role_key: "team_supervisor",
      scope_type: "team",
      scope_id: membershipTeamId,
    });
    assert.equal(nonDirectRoleGrant.status, 409,
      "D1 Repository 必须拒绝向非直属用户授予 team_supervisor");
    assert.equal(nonDirectRoleGrant.body.error, "role_assignment_conflict");

    const foreignScopeRoleGrant = await requestRoleGrant({
      target_user_id: membershipTargetId,
      role_key: "team_supervisor",
      scope_type: "team",
      scope_id: foreignTeamId,
    });
    assert.equal(foreignScopeRoleGrant.status, 403,
      "团队经理不能在未授权的 Team Scope 授予角色");
    assert.equal(foreignScopeRoleGrant.body.error, "permission_denied");

    const [supervisorRevokeResponse] = await Promise.all([
      managerPage.waitForResponse((response) =>
        new URL(response.url()).pathname === "/api/roles/revoke"
        && response.request().method() === "POST"),
      managerPage.locator("#role-revoke-button").click(),
    ]);
    assert.equal(supervisorRevokeResponse.status(), 200,
      "团队经理必须能撤销自己授权的团队主管角色");
    assert.deepEqual(await supervisorRevokeResponse.json(), { ok: true, error: null });

    // Scope role grants are written only after the corresponding membership is active.
    const teamRoleGrant = await page.evaluate(async (request) => {
      const response = await fetch("/api/roles/grant", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(request),
      });
      return { status: response.status, body: await response.json() };
    }, {
      target_user_id: membershipTargetId,
      role_key: "team_member",
      scope_type: "team",
      scope_id: membershipTeamId,
    });
    assert.equal(teamRoleGrant.status, 200, "有效团队成员关系建立后才能授予 team_member");
    assert.deepEqual(teamRoleGrant.body, { ok: true, error: null });

    // 团队管理者只能读取当前团队中的直属下级详情，且不得看到邮箱、全局角色或其他团队资料。
    await managerPage.locator("#manager-user-directory-team").selectOption(String(membershipTeamId));
    await managerPage.locator("#manager-user-directory-search-button").click();
    const managerAccountRow = () => managerPage.locator("#manager-user-directory-list tbody tr")
      .filter({ hasText: membershipTargetName });
    await managerAccountRow().waitFor({ state: "visible" });
    assert.equal(
      await managerAccountRow().getByRole("button", { name: "查看详情" }).count(),
      1,
      "具有 user:read:team 的管理者必须看到直属下级详情入口",
    );

    const managerDetailUrl = new URL(
      `/api/manager/users/${membershipTargetId}?team_id=${membershipTeamId}`,
      baseUrl,
    ).href;
    const managerDetailResponse = await managerPage.request.get(managerDetailUrl);
    assert.equal(managerDetailResponse.status(), 200, "管理者读取有效直属下级详情必须成功");
    const managerDetailBody = await managerDetailResponse.json();
    assert.equal(managerDetailBody.ok, true);
    assert.equal(managerDetailBody.user.id, membershipTargetId);
    assert.equal(managerDetailBody.user.email, null, "管理者详情必须隐藏邮箱");
    assert.deepEqual(Object.keys(managerDetailBody.user).sort(), [
      "created_at", "created_by", "display_name", "email", "id", "manager_id",
      "projects", "roles", "status", "teams", "username",
    ].sort(), "管理者详情只能返回最小化字段");
    assert.ok(managerDetailBody.user.teams.every((item) => item.team_id === membershipTeamId),
      "管理者详情只能返回当前团队成员关系");
    assert.ok(managerDetailBody.user.projects.every((item) => item.team_id === membershipTeamId),
      "管理者详情只能返回当前团队下的项目关系");
    assert.ok(managerDetailBody.user.roles.every((item) =>
      item.scope_type === "team" || item.scope_type === "project"),
    "管理者详情不能返回 global role");

    const nonDirectDetailResponse = await managerPage.request.get(
      new URL(
        `/api/manager/users/${membershipOutsiderId}?team_id=${membershipTeamId}`,
        baseUrl,
      ).href,
    );
    assert.equal(nonDirectDetailResponse.status(), 404,
      "管理者不能读取同团队范围内的非直属下级详情");
    assert.equal((await nonDirectDetailResponse.json()).user, null);

    const foreignTeamDetailResponse = await managerPage.request.get(
      new URL(
        `/api/manager/users/${membershipTargetId}?team_id=${foreignTeamId}`,
        baseUrl,
      ).href,
    );
    assert.equal(foreignTeamDetailResponse.status(), 403,
      "管理者不能通过篡改 team_id 扩大详情范围");
    assert.equal((await foreignTeamDetailResponse.json()).user, null);

    const missingTeamDetailResponse = await managerPage.request.get(
      new URL(`/api/manager/users/${membershipTargetId}`, baseUrl).href,
    );
    assert.equal(missingTeamDetailResponse.status(), 400,
      "管理者详情必须显式提供 team_id");

    // 延迟第一条详情响应，关闭并重新打开同一账号；旧响应晚到时不能覆盖新详情。
    const managerDetailPath = `/api/manager/users/${membershipTargetId}`;
    let releaseStaleDetail;
    let markStaleDetailStarted;
    let staleDetailDelayed = false;
    let staleDetailRequest;
    const staleDetailGate = new Promise((resolve) => {
      releaseStaleDetail = resolve;
    });
    const staleDetailStarted = new Promise((resolve) => {
      markStaleDetailStarted = resolve;
    });
    await managerPage.route(
      (url) => new URL(url).pathname === managerDetailPath
        && new URL(url).searchParams.get("team_id") === String(membershipTeamId),
      async (route) => {
        if (!staleDetailDelayed) {
          staleDetailDelayed = true;
          staleDetailRequest = route.request();
          markStaleDetailStarted();
          await staleDetailGate;
          const headers = {
            ...route.request().headers(),
            "x-smoke-stale-detail": "1",
          };
          await route.continue({ headers });
          return;
        }
        await route.continue();
      },
    );

    await managerAccountRow().getByRole("button", { name: "查看详情" }).click();
    await staleDetailStarted;
    assert.ok(staleDetailRequest, "必须捕获第一条被延迟的详情请求");
    await managerAccountRow().getByRole("button", { name: "收起详情" }).click();
    assert.equal(await managerPage.locator(
      `#manager-user-directory-list tr.account-detail-row[data-user-id="${membershipTargetId}"]`,
    ).count(), 0, "关闭尚未完成的详情请求必须立即移除旧面板");

    const freshDetailResponsePromise = managerPage.waitForResponse((response) =>
      response.request().method() === "GET"
      && new URL(response.url()).pathname === managerDetailPath
      && new URL(response.url()).searchParams.get("team_id") === String(membershipTeamId)
      && response.request() !== staleDetailRequest);
    await managerAccountRow().getByRole("button", { name: "查看详情" }).click();
    const freshDetailResponse = await freshDetailResponsePromise;
    assert.equal(freshDetailResponse.status(), 200,
      "重新打开详情必须使用新的请求正常加载");
    const managerDetailRow = managerPage.locator(
      `#manager-user-directory-list tr.account-detail-row[data-user-id="${membershipTargetId}"]`,
    );
    await managerDetailRow.locator(".account-detail-section").nth(2).waitFor({ state: "visible" });
    const managerDetailText = await managerDetailRow.innerText();
    assert.match(managerDetailText, /直属下级详情/);
    assert.doesNotMatch(managerDetailText, /联系邮箱|email/i,
      "管理者详情 UI 不得显示邮箱字段");
    assert.match(managerDetailText, new RegExp(String(membershipTeamId)),
      "管理者详情 UI 必须显示当前团队成员关系");

    const staleDetailResponsePromise = managerPage.waitForResponse(
      (response) => response.request().headers()["x-smoke-stale-detail"] === "1",
    );
    releaseStaleDetail();
    const staleDetailResponse = await staleDetailResponsePromise;
    assert.equal(staleDetailResponse.status(), 200,
      "被关闭的旧详情请求允许正常返回，但不能重新写入页面");
    await managerPage.waitForTimeout(50);
    assert.equal(await managerPage.locator(
      `#manager-user-directory-list tr.account-detail-row[data-user-id="${membershipTargetId}"]`,
    ).count(), 1, "旧响应晚到不能重复创建或覆盖账号详情面板");
    assert.equal(await managerDetailRow.locator(".account-detail-section").count(), 3,
      "旧响应晚到不能覆盖新请求已经渲染的三个详情区段");
    assert.match(await managerDetailRow.innerText(), /直属下级详情/,
      "旧响应晚到后仍必须保留当前团队范围详情");

    await managerAccountRow().getByRole("button", { name: "收起详情" }).click();
    assert.equal(await managerPage.locator(
      `#manager-user-directory-list tr.account-detail-row[data-user-id="${membershipTargetId}"]`,
    ).count(), 0, "管理者详情必须支持收起");
    await managerPage.unrouteAll();

    const nonDirectResponse = await managerPage.evaluate(async ({ teamId, userId }) => {
      const response = await fetch(`/api/teams/${teamId}/members/${userId}`, {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
      });
      return { status: response.status, body: await response.json() };
    }, { teamId: membershipTeamId, userId: membershipOutsiderId });
    assert.equal(nonDirectResponse.status, 404,
      "经理不得将非直属下级加入授权团队");
    assert.equal(nonDirectResponse.body.error, "membership_not_found");

    const foreignTeamResponse = await managerPage.evaluate(async ({ teamId, userId }) => {
      const response = await fetch(`/api/teams/${teamId}/members/${userId}`, {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
      });
      return { status: response.status, body: await response.json() };
    }, { teamId: foreignTeamId, userId: membershipOutsiderId });
    assert.equal(foreignTeamResponse.status, 403,
      "团队经理不得管理未授权的其他团队");
    assert.equal(foreignTeamResponse.body.error, "permission_denied");

    await managerPage.reload({ waitUntil: "domcontentloaded" });
    await managerPage.waitForFunction(({ teamId, projectId }) => {
      const teamScope = document.querySelector("#team-membership-scope");
      const projectScope = document.querySelector("#project-membership-scope");
      return Array.from(teamScope?.options ?? []).some((option) => option.value === String(teamId))
        && Array.from(projectScope?.options ?? []).some((option) => option.value === String(projectId));
    }, { teamId: membershipTeamId, projectId: membershipProjectId });
    await managerPage.locator("#team-membership-scope").selectOption(String(membershipTeamId));
    await managerPage.locator("#project-membership-scope").selectOption(String(membershipProjectId));
    await managerPage.waitForFunction((targetId) =>
      Array.from(document.querySelector("#project-membership-candidate")?.options ?? [])
        .some((option) => option.value === String(targetId)),
    membershipTargetId);
    await managerPage.locator("#project-membership-candidate").selectOption(String(membershipTargetId));
    const [projectAddResponse] = await Promise.all([
      managerPage.waitForResponse((response) =>
        new URL(response.url()).pathname ===
          `/api/projects/${membershipProjectId}/members/${membershipTargetId}`
        && response.request().method() === "PUT"),
      managerPage.locator("#project-membership-add-button").click(),
    ]);
    assert.equal(projectAddResponse.status(), 200, "项目负责人加入团队内成员必须成功");
    assert.equal((await projectAddResponse.json()).status, "active");
    await managerPage.waitForFunction((displayName) =>
      document.querySelector("#project-membership-list")?.textContent?.includes(displayName),
    membershipTargetName);

    const projectRoleGrant = await requestRoleGrant({
      target_user_id: membershipTargetId,
      role_key: "project_member",
      scope_type: "project",
      scope_id: membershipProjectId,
    });
    assert.equal(projectRoleGrant.status, 200,
      "持有对应 Project Scope 权限的项目负责人必须能授予 project_member");
    assert.deepEqual(projectRoleGrant.body, { ok: true, error: null });

    const foreignProjectRoleGrant = await requestRoleGrant({
      target_user_id: membershipTargetId,
      role_key: "project_member",
      scope_type: "project",
      scope_id: 910000205,
    });
    assert.equal(foreignProjectRoleGrant.status, 403,
      "项目负责人不能在未授权的 Project Scope 授予 project_member");
    assert.equal(foreignProjectRoleGrant.body.error, "permission_denied");

    // Project removal revokes its role; rejoining the project must not restore that role.
    managerPage.on("dialog", async (dialog) => {
      if (dialog.type() === "confirm") await dialog.accept();
      else await dialog.dismiss();
    });
    const projectTargetRow = managerPage.locator("#project-membership-list li")
      .filter({ hasText: membershipTargetName });
    const [projectRemoveResponse] = await Promise.all([
      managerPage.waitForResponse((response) =>
        new URL(response.url()).pathname ===
          `/api/projects/${membershipProjectId}/members/${membershipTargetId}`
        && response.request().method() === "DELETE"),
      projectTargetRow.locator("button").click(),
    ]);
    assert.equal(projectRemoveResponse.status(), 200, "项目成员移除必须成功");
    assert.equal((await projectRemoveResponse.json()).status, "inactive");
    await managerPage.waitForFunction((targetId) =>
      Array.from(document.querySelector("#project-membership-list")?.querySelectorAll("li") ?? [])
        .every((item) => !item.textContent?.includes(String(targetId))),
    membershipTargetId);
    await managerPage.waitForFunction((targetId) =>
      Array.from(document.querySelector("#project-membership-candidate")?.options ?? [])
        .some((option) => option.value === String(targetId)),
    membershipTargetId);

    const crossSiteProjectDelete = await managerPage.request.delete(
      new URL(
        `/api/projects/${membershipProjectId}/members/${membershipTargetId}`,
        baseUrl,
      ).href,
      {
        headers: {
          origin: "https://attacker.example",
          "sec-fetch-site": "cross-site",
        },
      },
    );
    assert.equal(crossSiteProjectDelete.status(), 403,
      "跨站项目成员 DELETE 必须被 OriginPolicy 拒绝");
    assertNoStore(crossSiteProjectDelete.headers(),
      "跨站项目成员 DELETE 拒绝响应");

    await managerPage.locator("#project-membership-candidate").selectOption(String(membershipTargetId));
    const [projectRejoinResponse] = await Promise.all([
      managerPage.waitForResponse((response) =>
        new URL(response.url()).pathname ===
          `/api/projects/${membershipProjectId}/members/${membershipTargetId}`
        && response.request().method() === "PUT"),
      managerPage.locator("#project-membership-add-button").click(),
    ]);
    assert.equal(projectRejoinResponse.status(), 200, "项目成员关系可重新加入");
    assert.equal((await projectRejoinResponse.json()).status, "active");
    await managerPage.waitForFunction((displayName) =>
      document.querySelector("#project-membership-list")?.textContent?.includes(displayName),
    membershipTargetName);

    // Team removal must cascade into child project membership and revoke both Scope roles.
    const teamTargetRow = managerPage.locator("#team-membership-list li")
      .filter({ hasText: membershipTargetName });
    const [teamRemoveResponse] = await Promise.all([
      managerPage.waitForResponse((response) =>
        new URL(response.url()).pathname ===
          `/api/teams/${membershipTeamId}/members/${membershipTargetId}`
        && response.request().method() === "DELETE"),
      teamTargetRow.locator("button").click(),
    ]);
    assert.equal(teamRemoveResponse.status(), 200, "团队成员移除必须成功");
    assert.equal((await teamRemoveResponse.json()).status, "inactive");
    await managerPage.waitForFunction((targetId) =>
      Array.from(document.querySelector("#team-membership-list")?.querySelectorAll("li") ?? [])
        .every((item) => !item.textContent?.includes(String(targetId))),
    membershipTargetId);

    await managerPage.reload({ waitUntil: "domcontentloaded" });
    await managerPage.waitForFunction(({ teamId, projectId }) =>
      Array.from(document.querySelector("#team-membership-scope")?.options ?? [])
        .some((option) => option.value === String(teamId))
      && Array.from(document.querySelector("#project-membership-scope")?.options ?? [])
        .some((option) => option.value === String(projectId)),
    { teamId: membershipTeamId, projectId: membershipProjectId });
    await managerPage.locator("#team-membership-scope").selectOption(String(membershipTeamId));
    await managerPage.locator("#project-membership-scope").selectOption(String(membershipProjectId));
    assert.ok(
      !(await managerPage.locator("#project-membership-list").innerText()).includes(membershipTargetName),
      "移出团队后，目标用户不得继续出现在项目成员列表",
    );

    await managerPage.waitForFunction((targetId) =>
      Array.from(document.querySelector("#team-membership-candidate")?.options ?? [])
        .some((option) => option.value === String(targetId)),
    membershipTargetId);
    await managerPage.locator("#team-membership-candidate").selectOption(String(membershipTargetId));
    const [teamRejoinResponse] = await Promise.all([
      managerPage.waitForResponse((response) =>
        new URL(response.url()).pathname ===
          `/api/teams/${membershipTeamId}/members/${membershipTargetId}`
        && response.request().method() === "PUT"),
      managerPage.locator("#team-membership-add-button").click(),
    ]);
    assert.equal(teamRejoinResponse.status(), 200, "团队成员关系可重新加入");
    assert.equal((await teamRejoinResponse.json()).status, "active");
    await managerPage.reload({ waitUntil: "domcontentloaded" });
    await managerPage.waitForFunction(({ teamId, projectId }) =>
      Array.from(document.querySelector("#team-membership-scope")?.options ?? [])
        .some((option) => option.value === String(teamId))
      && Array.from(document.querySelector("#project-membership-scope")?.options ?? [])
        .some((option) => option.value === String(projectId)),
    { teamId: membershipTeamId, projectId: membershipProjectId });
    await managerPage.locator("#team-membership-scope").selectOption(String(membershipTeamId));
    await managerPage.locator("#project-membership-scope").selectOption(String(membershipProjectId));
    await managerPage.waitForFunction((targetId) =>
      Array.from(document.querySelector("#team-membership-list")?.querySelectorAll("li") ?? [])
        .some((item) => item.textContent?.includes(String(targetId))),
    membershipTargetId);
    await managerPage.waitForFunction((targetId) =>
      Array.from(document.querySelector("#project-membership-candidate")?.options ?? [])
        .some((option) => option.value === String(targetId)),
    membershipTargetId);
    assert.ok(
      !(await managerPage.locator("#project-membership-list").innerText()).includes(membershipTargetName),
      "重新加入团队不得自动恢复历史项目成员关系",
    );

    // 经理通过真实 UI 委派团队任务分配权限，并验证代理人 Session 的有效权限实时变化。
    await managerPage.locator("#delegation-scope-type").selectOption("team");
    await managerPage.locator("#delegation-scope-id").selectOption(String(membershipTeamId));
    await managerPage.waitForFunction(({ scopeId, targetId }) => {
      const scope = document.querySelector("#delegation-scope-id");
      const target = document.querySelector("#delegation-target-user");
      const permission = document.querySelector("#delegation-permission");
      return Array.from(scope?.options ?? []).some((option) => option.value === String(scopeId))
        && Array.from(target?.options ?? []).some((option) => option.value === String(targetId))
        && Array.from(permission?.options ?? []).some((option) => option.value === "task:assign");
    }, { scopeId: membershipTeamId, targetId: membershipTargetId });

    const localDateTime = (timestamp) => {
      const date = new Date(timestamp);
      return new Date(timestamp - date.getTimezoneOffset() * 60_000).toISOString().slice(0, 19);
    };
    await managerPage.locator("#delegation-target-user").selectOption(String(membershipTargetId));
    await managerPage.locator("#delegation-permission").selectOption("task:assign");
    await managerPage.locator("#delegation-start").evaluate((input) => { input.step = "1"; });
    await managerPage.locator("#delegation-expiry").evaluate((input) => { input.step = "1"; });
    await managerPage.locator("#delegation-start").fill(localDateTime(Date.now() + 5_000));
    await managerPage.locator("#delegation-expiry").fill(localDateTime(Date.now() + 10 * 60_000));

    const [delegationCreateResponse] = await Promise.all([
      managerPage.waitForResponse((response) =>
        new URL(response.url()).pathname === "/api/delegations"
        && response.request().method() === "POST"),
      managerPage.locator("#delegation-create-button").click(),
    ]);
    assert.equal(delegationCreateResponse.status(), 201, "团队经理必须能委派本人直接持有的 task:assign 权限");
    const delegationCreateBody = await delegationCreateResponse.json();
    assert.equal(delegationCreateBody.ok, true);
    assert.ok(Number.isSafeInteger(delegationCreateBody.delegation_id));

    const delegatedContext = await browser.newContext();
    try {
      const delegatedPage = await delegatedContext.newPage();
      await seedSessionCookie(delegatedContext, delegatedPage, membershipTargetToken, "直属下级代理权限验证");
      await delegatedPage.goto(new URL("/health", baseUrl).href, { waitUntil: "domcontentloaded" });
      const readDelegatedPermissionSnapshot = async () => delegatedPage.evaluate(
        async ({ teamId, delegatorId }) => {
          const response = await fetch("/api/me/permissions", {
            cache: "no-store",
            credentials: "same-origin",
          });
          if (!response.ok) {
            throw new Error(`代理人权限查询失败：HTTP ${response.status}`);
          }
          const body = await response.json();
          return body.permissions.filter((permission) =>
            permission.permission_key === "task:assign"
            && permission.scope_type === "team"
            && permission.scope_id === teamId
            && permission.source === "delegated"
            && permission.delegator_id === delegatorId
          );
        },
        { teamId: membershipTeamId, delegatorId: 930000005 },
      );
      let effectiveBeforeRevoke = [];
      for (let attempt = 0; attempt < 40; attempt += 1) {
        effectiveBeforeRevoke = await readDelegatedPermissionSnapshot();
        if (effectiveBeforeRevoke.length > 0) break;
        await delegatedPage.waitForTimeout(250);
      }
      assert.deepEqual(effectiveBeforeRevoke, [{
        permission_key: "task:assign",
        scope_type: "team",
        scope_id: membershipTeamId,
        source: "delegated",
        delegator_id: 930000005,
      }], `代理人权限快照必须标明 delegated 来源及唯一 delegator；actual=${JSON.stringify(effectiveBeforeRevoke)}`);

      const targetPermissions = async () => delegatedPage.evaluate(async () => {
        const response = await fetch("/api/me/permissions", {
          cache: "no-store",
          credentials: "same-origin",
        });
        if (!response.ok) throw new Error(`代理人权限查询失败：HTTP ${response.status}`);
        const body = await response.json();
        return body.permissions;
      });

      const deniedRevoke = await delegatedPage.evaluate(async (delegationId) => {
        const response = await fetch("/api/delegations/revoke", {
          method: "POST",
          cache: "no-store",
          credentials: "same-origin",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ delegation_id: delegationId }),
        });
        return { status: response.status, body: await response.json() };
      }, delegationCreateBody.delegation_id);
      assert.equal(deniedRevoke.status, 403, "代理人不能撤销授予自己的代理授权");
      assert.equal(deniedRevoke.body.error, "delegation_revoke_denied");
      const permissionsAfterDeniedRevoke = await targetPermissions();
      assert.ok(permissionsAfterDeniedRevoke.some((permission) =>
        permission.permission_key === "task:assign"
        && permission.scope_type === "team"
        && permission.scope_id === membershipTeamId
        && permission.source === "delegated"
        && permission.delegator_id === 930000005
      ), "被拒绝的撤销请求不得改变代理人的有效权限");

      const delegationRow = managerPage.locator("#delegation-list li").filter({ hasText: "task:assign" });
      const [delegationRevokeResponse] = await Promise.all([
        managerPage.waitForResponse((response) =>
          new URL(response.url()).pathname === "/api/delegations/revoke"
          && response.request().method() === "POST"),
        delegationRow.getByRole("button", { name: "撤销授权" }).click(),
      ]);
      assert.equal(delegationRevokeResponse.status(), 200, "委派者必须能撤销自己创建的代理授权");
      const delegationRevokeBody = await delegationRevokeResponse.json();
      assert.equal(delegationRevokeBody.ok, true);
      assert.equal(delegationRevokeBody.delegation_id, delegationCreateBody.delegation_id);
      await managerPage.waitForFunction(() =>
        document.querySelector("#delegation-list")?.textContent?.includes("已撤销"),
      );

      const effectiveAfterRevoke = await targetPermissions();
      assert.ok(!effectiveAfterRevoke.some((permission) =>
        permission.permission_key === "task:assign"
        && permission.scope_type === "team"
        && permission.scope_id === membershipTeamId
        && permission.source === "delegated"
        && permission.delegator_id === 930000005
      ), "代理撤销后，代理人的下一次权限查询必须立即失去该权限");
    } finally {
      await delegatedContext.close();
    }
    assert.deepEqual(managerPageErrors, []);
  } finally {
    await managerContext.close();
  }

  // 管理员具备 audit:export；筛选导出应下载真实 CSV 文件而不是返回 JSON 错误。
  const auditExportButton = page.locator("#audit-export-button");
  await auditExportButton.waitFor({ state: "visible" });
  await page.locator("#audit-action").selectOption("account.updated");
  const [auditFilterResponse] = await Promise.all([
    page.waitForResponse((response) => {
      const url = new URL(response.url());
      return url.pathname === "/api/admin/audit"
        && url.searchParams.get("action") === "account.updated";
    }),
    page.locator("#audit-search-button").click(),
  ]);
  assert.equal(auditFilterResponse.status(), 200,
    "account.updated 必须可通过审计列表 API 筛选");
  await page.waitForFunction(() =>
    document.querySelector("#audit-list")?.textContent?.includes("account.updated")
  );

  const [auditDownload] = await Promise.all([
    page.waitForEvent("download"),
    auditExportButton.click(),
  ]);
  assert.match(
    auditDownload.suggestedFilename(),
    /^audit-log-\d+\.csv$/,
    "审计导出文件名必须符合受控命名格式",
  );
  const auditFilePath = await auditDownload.path();
  assert.ok(auditFilePath, "浏览器必须实际接收到审计 CSV 文件");
  const auditBytes = await readFile(auditFilePath);
  assert.deepEqual(
    auditBytes.subarray(0, 3),
    Buffer.from([0xef, 0xbb, 0xbf]),
    "CSV 必须包含 UTF-8 BOM",
  );
  const auditCsv = auditBytes.subarray(3).toString("utf8");
  const auditLines = auditCsv.split("\r\n").filter(Boolean);
  assert.equal(
    auditLines[0],
    "audit_id,created_at,actor_id,actor_name,action,target_type,target_id,summary,metadata_json",
    "审计 CSV 必须使用固定列顺序",
  );
  assert.ok(
    auditLines.slice(1).some((line) =>
      line.includes("account.updated") && line.includes("940000004")
    ),
    "按 account.updated 过滤后应包含本轮账号资料 PATCH 审计行",
  );
  assert.doesNotMatch(
    auditCsv,
    /password_hash|token_hash|raw_password|session_token/i,
    "审计 CSV 不得包含凭据、Token 或 TokenHash 字段",
  );

  const exportAuditResponse = await page.request.get(
    new URL("/api/admin/audit?action=audit.exported&limit=100", baseUrl).href,
  );
  assert.equal(exportAuditResponse.status(), 200);
  const exportAuditBody = await exportAuditResponse.json();
  assert.equal(exportAuditBody.ok, true);
  assert.ok(
    exportAuditBody.events.some((event) => event.action === "audit.exported"),
    "成功导出 CSV 后必须追加 audit.exported 审计事件",
  );

  // 统计分析三类 CSV 都必须从真实页面触发浏览器下载，并验证 BOM、文件名和列顺序。
  await page.goto(new URL("/reports", baseUrl).href, { waitUntil: "domcontentloaded" });
  await page.locator("#reports-personal-csv").waitFor({ state: "visible" });
  await page.waitForFunction(({ teamId, projectId }) =>
    Array.from(document.querySelector("#reports-team-csv-scope")?.options ?? [])
      .some((option) => option.value === String(teamId))
    && Array.from(document.querySelector("#reports-project-csv-scope")?.options ?? [])
      .some((option) => option.value === String(projectId)),
  { teamId: 910000201, projectId: 910000203 });

  // 统计筛选控件必须驱动真实 API 请求，并同步更新窗口元数据与趋势桶。
  const personalWindowSelect = page.locator("#reports-personal-window");
  const trendGranularitySelect = page.locator("#reports-trend-granularity");
  const personalTimeSummary = page.locator("#reports-personal-time-summary");
  const personalTrend = page.locator("#reports-personal-time-trend");
  await personalTimeSummary.locator(".metric-card").first().waitFor({ state: "visible" });
  await personalTrend.locator("table tbody tr").first().waitFor({ state: "visible" });

  const [weeklyResponse] = await Promise.all([
    page.waitForResponse((response) => {
      const url = new URL(response.url());
      return url.pathname === "/api/analytics/personal/time"
        && url.searchParams.get("days") === "7"
        && url.searchParams.get("granularity") === "week";
    }),
    (async () => {
      await personalWindowSelect.selectOption("7");
      await trendGranularitySelect.selectOption("week");
    })(),
  ]);
  assert.equal(weeklyResponse.status(), 200, "7 天/按周统计 API 必须成功");
  const weeklyBody = await weeklyResponse.json();
  assert.equal(weeklyBody.ok, true);
  assert.equal(weeklyBody.window.span_days, 7);
  assert.ok(weeklyBody.trend.length > 0, "周趋势必须保留零值桶");
  assert.ok(weeklyBody.trend.every((bucket) => bucket.granularity === "week"));
  await page.getByText(/7 个上海自然日，按周（周一起始）/).waitFor({ state: "visible" });
  await personalTrend.locator("table tbody tr").first().waitFor({ state: "visible" });

  const [monthlyResponse] = await Promise.all([
    page.waitForResponse((response) => {
      const url = new URL(response.url());
      return url.pathname === "/api/analytics/personal/time"
        && url.searchParams.get("days") === "90"
        && url.searchParams.get("granularity") === "month";
    }),
    (async () => {
      await personalWindowSelect.selectOption("90");
      await trendGranularitySelect.selectOption("month");
    })(),
  ]);
  assert.equal(monthlyResponse.status(), 200, "90 天/按月统计 API 必须成功");
  const monthlyBody = await monthlyResponse.json();
  assert.equal(monthlyBody.ok, true);
  assert.equal(monthlyBody.window.span_days, 90);
  assert.ok(monthlyBody.trend.length > 0, "月趋势必须保留零值桶");
  assert.ok(monthlyBody.trend.every((bucket) => bucket.granularity === "month"));
  await page.getByText(/90 个上海自然日，按月/).waitFor({ state: "visible" });
  await personalTrend.locator("table tbody tr").first().waitFor({ state: "visible" });

  // CSV 测试使用默认窗口，避免前面的 UI 筛选污染导出参数。
  const [defaultWindowResponse] = await Promise.all([
    page.waitForResponse((response) => {
      const url = new URL(response.url());
      return url.pathname === "/api/analytics/personal/time"
        && url.searchParams.get("days") === "30"
        && url.searchParams.get("granularity") === "day";
    }),
    (async () => {
      await personalWindowSelect.selectOption("30");
      await trendGranularitySelect.selectOption("day");
    })(),
  ]);
  assert.equal(defaultWindowResponse.status(), 200, "默认 30 天/按日统计 API 必须成功");
  const defaultWindowBody = await defaultWindowResponse.json();
  assert.equal(defaultWindowBody.window.span_days, 30);
  assert.ok(defaultWindowBody.trend.length > 0);
  assert.ok(defaultWindowBody.trend.every((bucket) => bucket.granularity === "day"));
  await page.getByText(/30 个上海自然日，按日/).waitFor({ state: "visible" });

  async function assertAnalyticsCsvDownload(button, filenamePattern, headerLine) {
    const [download] = await Promise.all([
      page.waitForEvent("download"),
      button.click(),
    ]);
    assert.match(download.suggestedFilename(), filenamePattern);
    const downloadPath = await download.path();
    assert.ok(downloadPath, "统计 CSV 必须由浏览器实际接收为下载文件");
    const bytes = await readFile(downloadPath);
    assert.deepEqual(
      bytes.subarray(0, 3),
      Buffer.from([0xef, 0xbb, 0xbf]),
      "统计 CSV 必须包含 UTF-8 BOM",
    );
    const csv = bytes.subarray(3).toString("utf8");
    const lines = csv.split(/\r?\n/).filter(Boolean);
    assert.equal(lines[0], headerLine, "统计 CSV 必须保持稳定列顺序");
    assert.ok(lines.length >= 2, "统计 CSV 必须至少包含一行汇总或成员数据");
    return csv;
  }

  await assertAnalyticsCsvDownload(
    page.locator("#reports-personal-csv"),
    /^personal-task-summary-\d+\.csv$/,
    "user_id,display_name,generated_at,total_task_count,todo_count,in_progress_count,blocked_count,review_count,done_count",
  );

  await page.locator("#reports-team-csv-scope").selectOption("910000201");
  await page.locator("#reports-team-csv").waitFor({ state: "visible" });
  assert.equal(await page.locator("#reports-team-csv").isDisabled(), false);
  await assertAnalyticsCsvDownload(
    page.locator("#reports-team-csv"),
    /^team-workload-910000201-\d+\.csv$/,
    "team_id,team_name,user_id,display_name,generated_at,active_task_count,estimated_minutes,estimated_task_count,todo_count,in_progress_count,blocked_count,review_count",
  );

  await page.locator("#reports-project-csv-scope").selectOption("910000203");
  await page.locator("#reports-project-csv").waitFor({ state: "visible" });
  assert.equal(await page.locator("#reports-project-csv").isDisabled(), false);
  await assertAnalyticsCsvDownload(
    page.locator("#reports-project-csv"),
    /^project-progress-910000203-\d+\.csv$/,
    "project_id,project_name,team_id,team_name,generated_at,active_task_count,completed_task_count,cancelled_task_count,estimated_task_count,estimated_minutes_total,task_completion_percent,estimate_coverage_percent,weighted_progress_percent,is_partial_estimate",
  );

  // 任务生命周期浏览器 E2E：管理员分配、成员进展/验收、管理员通过验收。
  const taskMemberContext = await browser.newContext();
  try {
    const taskMemberPage = await taskMemberContext.newPage();
    const taskMemberPageErrors = [];
    taskMemberPage.on("pageerror", (error) => taskMemberPageErrors.push(error.message));
    await seedSessionCookie(taskMemberContext, taskMemberPage, memberToken, "任务负责人");

    async function waitForTaskDetail(pageToCheck) {
      await pageToCheck.locator("#task-detail-message").waitFor({ state: "visible" });
      await pageToCheck.waitForFunction(() =>
        document.querySelector("#task-detail-message")?.textContent?.includes(
          "任务详情和历史记录已按当前用户权限加载。",
        ),
      );
    }

    async function changeTaskStatus(pageToChange, targetStatus, reason = null) {
      const select = pageToChange.locator("#task-status-form select[name=target_status]");
      await select.locator(`option[value="${targetStatus}"]`).waitFor({ state: "attached" });
      await select.selectOption(targetStatus);
      if (reason != null) {
        await pageToChange.locator("#task-status-form textarea[name=reason]").fill(reason);
      }
      const [response] = await Promise.all([
        pageToChange.waitForResponse((item) =>
          new URL(item.url()).pathname === "/api/tasks/status"
          && item.request().method() === "POST"
        ),
        pageToChange.locator("#task-status-form button[type=submit]").click(),
      ]);
      assert.equal(response.status(), 200, `任务状态变更为 ${targetStatus} 必须成功`);
      const body = await response.json();
      assert.equal(body.ok, true);
      assert.equal(body.error, null);
      assert.equal(body.task.status, targetStatus);
      await waitForTaskDetail(pageToChange);
      return body.task;
    }

    async function createTaskFromUi(pageToCreate, assigneeId, title) {
      const panel = pageToCreate.locator(".task-create-panel");
      await panel.waitFor({ state: "visible" });
      const teamSelect = panel.locator('select[name="team_id"]');
      await teamSelect.locator('option[value="910000101"]').waitFor({ state: "attached" });
      await teamSelect.selectOption("910000101");
      const assigneeSelect = panel.locator('select[name="assignee_id"]');
      if (assigneeId == null) {
        await assigneeSelect.locator('option[value=""]').waitFor({ state: "attached" });
        await assigneeSelect.selectOption("");
      } else {
        await assigneeSelect.locator(`option[value="${assigneeId}"]`).waitFor({ state: "attached" });
        await assigneeSelect.selectOption(String(assigneeId));
      }
      await panel.locator('input[name="title"]').fill(title);
      await panel.locator('textarea[name="description"]').fill("仅用于本地 Worker 任务生命周期浏览器验收。");
      const [response] = await Promise.all([
        pageToCreate.waitForResponse((item) =>
          new URL(item.url()).pathname === "/api/tasks"
          && item.request().method() === "POST"
        ),
        panel.locator('button[type=submit]').click(),
      ]);
      assert.equal(response.status(), 201, "任务创建必须返回 HTTP 201");
      const body = await response.json();
      assert.equal(body.ok, true);
      assert.equal(body.error, null);
      assert.ok(body.task?.id > 0);
      assert.equal(body.task.status, "todo");
      return body.task;
    }

    await page.goto(new URL("/my-tasks", baseUrl).href, { waitUntil: "domcontentloaded" });
    const managerTask = await createTaskFromUi(
      page,
      940000004,
      "Browser Smoke 主管分配任务",
    );
    assert.equal(managerTask.creator_id, 910000001);
    assert.equal(managerTask.assignee_id, 940000004);
    assert.equal(managerTask.source, "manager_assigned");

    // 管理员必须能在任务详情中完整管理协作者；每次提交都验证真实 API 响应和页面刷新结果。
    await page.goto(new URL(`/tasks/${managerTask.id}`, baseUrl).href, {
      waitUntil: "domcontentloaded",
    });
    await waitForTaskDetail(page);
    const collaboratorPanel = page.locator("#task-collaborators-panel");
    await collaboratorPanel.waitFor({ state: "visible" });
    const collaboratorSelect = collaboratorPanel.locator('select[name="user_id"]');
    await collaboratorSelect.locator('option[value="910000002"]').waitFor({ state: "attached" });
    await collaboratorSelect.selectOption("910000002");
    await collaboratorPanel.locator('select[name="role"]').selectOption("observer");
    const [collaboratorAddResponse] = await Promise.all([
      page.waitForResponse((item) =>
        new URL(item.url()).pathname === "/api/tasks/collaborators/add"
        && item.request().method() === "POST"
      ),
      collaboratorPanel.getByRole("button", { name: "添加或更新角色" }).click(),
    ]);
    assert.equal(collaboratorAddResponse.status(), 200, "管理员必须能从详情页添加观察者");
    await collaboratorPanel.locator(".directory-list-item").filter({
      hasText: "观察者",
    }).waitFor({ state: "visible" });

    await collaboratorSelect.selectOption("910000002");
    await collaboratorPanel.locator('select[name="role"]').selectOption("collaborator");
    const [collaboratorRoleResponse] = await Promise.all([
      page.waitForResponse((item) =>
        new URL(item.url()).pathname === "/api/tasks/collaborators/add"
        && item.request().method() === "POST"
      ),
      collaboratorPanel.getByRole("button", { name: "添加或更新角色" }).click(),
    ]);
    assert.equal(collaboratorRoleResponse.status(), 200, "管理员必须能更新协作者角色");
    await collaboratorPanel.locator(".directory-list-item").filter({
      hasText: "协作者",
    }).waitFor({ state: "visible" });

    const [collaboratorRemoveResponse] = await Promise.all([
      page.waitForResponse((item) =>
        new URL(item.url()).pathname === "/api/tasks/collaborators/remove"
        && item.request().method() === "POST"
      ),
      collaboratorPanel.locator(".directory-list-item")
        .getByRole("button", { name: "移除" })
        .click(),
    ]);
    assert.equal(collaboratorRemoveResponse.status(), 200, "管理员必须能从详情页移除协作者");
    await collaboratorPanel.locator(".directory-empty")
      .filter({ hasText: "当前没有其他协作者。" })
      .waitFor({ state: "visible" });

    await taskMemberPage.goto(
      new URL(`/tasks/${managerTask.id}`, baseUrl).href,
      { waitUntil: "domcontentloaded" },
    );
    await waitForTaskDetail(taskMemberPage);
    const startedTask = await changeTaskStatus(taskMemberPage, "in_progress");
    assert.equal(startedTask.status, "in_progress");

    const blockedTask = await changeTaskStatus(taskMemberPage, "blocked");
    assert.equal(blockedTask.status, "blocked");
    await taskMemberPage.locator("#task-events .history-item strong").filter({
      hasText: "task.blocked",
    }).waitFor({ state: "visible" });
    const unblockedTask = await changeTaskStatus(taskMemberPage, "in_progress");
    assert.equal(unblockedTask.status, "in_progress");
    await taskMemberPage.locator("#task-events .history-item strong").filter({
      hasText: "task.unblocked",
    }).waitFor({ state: "visible" });

    const taskProgressPanel = taskMemberPage.locator("#task-progress-form");
    await taskProgressPanel.locator('input[name="progress"]').fill("100");
    await taskProgressPanel.locator('textarea[name="content"]').fill("Browser Smoke 已完成主要实现与自测。");
    await taskProgressPanel.locator('textarea[name="next_step"]').fill("提交验收并由管理员确认。");
    const [progressResponse] = await Promise.all([
      taskMemberPage.waitForResponse((item) =>
        new URL(item.url()).pathname === "/api/tasks/progress"
        && item.request().method() === "POST"
      ),
      taskProgressPanel.locator('button[type=submit]').click(),
    ]);
    assert.equal(progressResponse.status(), 200, "成员进度更新必须成功");
    const progressBody = await progressResponse.json();
    assert.equal(progressBody.ok, true);
    assert.equal(progressBody.task.progress, 100);
    assert.equal(progressBody.task.status, "in_progress");
    await waitForTaskDetail(taskMemberPage);
    await taskMemberPage.locator("#task-updates .history-item").filter({
      hasText: "Browser Smoke 已完成主要实现与自测。",
    }).waitFor({ state: "visible" });

    const reviewTask = await changeTaskStatus(taskMemberPage, "review");
    assert.equal(reviewTask.status, "review");

    await page.goto(new URL(`/tasks/${managerTask.id}`, baseUrl).href, {
      waitUntil: "domcontentloaded",
    });
    await waitForTaskDetail(page);
    const completedTask = await changeTaskStatus(page, "done");
    assert.equal(completedTask.status, "done");
    await page.locator("#task-events .history-item strong").filter({
      hasText: "task.completed_first",
    }).waitFor({ state: "visible" });
    await page.locator("#task-updates .history-item").filter({
      hasText: "Browser Smoke 已完成主要实现与自测。",
    }).waitFor({ state: "visible" });

    const reopenedTask = await changeTaskStatus(
      page,
      "in_progress",
      "浏览器验收：管理员按方案 A 重新打开已完成任务，必须记录原因。",
    );
    assert.equal(reopenedTask.status, "in_progress");
    await page.locator("#task-events .history-item strong").filter({
      hasText: "task.reopened",
    }).waitFor({ state: "visible" });

    // 管理员已完成并重开任务后，成员详情仍持有旧 version；验证 409 提示与显式刷新恢复。
    const staleProgressForm = taskMemberPage.locator("#task-progress-form");
    const staleProgressRequestPromise = taskMemberPage.waitForRequest((request) =>
      new URL(request.url()).pathname === "/api/tasks/progress"
      && request.method() === "POST"
    );
    const [staleProgressResponse] = await Promise.all([
      taskMemberPage.waitForResponse((response) =>
        new URL(response.url()).pathname === "/api/tasks/progress"
        && response.request().method() === "POST"
      ),
      (async () => {
        await staleProgressForm.locator('input[name="progress"]').fill("100");
        await staleProgressForm.locator('textarea[name="content"]').fill("Browser Smoke 旧版本冲突提交。");
        await staleProgressForm.locator('button[type="submit"]').click();
      })(),
    ]);
    const staleProgressRequest = await staleProgressRequestPromise;
    assert.equal(
      staleProgressRequest.postDataJSON().expected_version,
      reviewTask.version,
      "成员页面必须提交其最后读取的旧任务版本",
    );
    assert.ok(
      reopenedTask.version > reviewTask.version,
      "管理员完成并重开任务后，服务端任务版本必须高于成员页面快照",
    );
    assert.equal(staleProgressResponse.status(), 409,
      "旧 expected_version 的成员进度提交必须返回 HTTP 409");
    const staleProgressBody = await staleProgressResponse.json();
    assert.equal(staleProgressBody.error, "task_conflict");
    await staleProgressForm.locator(".dashboard-message").filter({
      hasText: "任务已被其他操作更新，请刷新页面后重新提交。",
    }).waitFor({ state: "visible" });
    assert.equal(
      await staleProgressForm.locator('button[type="submit"]').isDisabled(),
      false,
      "冲突提示后不得永久禁用提交按钮",
    );

    await taskMemberPage.reload({ waitUntil: "domcontentloaded" });
    await waitForTaskDetail(taskMemberPage);
    const refreshedProgressForm = taskMemberPage.locator("#task-progress-form");
    await refreshedProgressForm.waitFor({ state: "visible" });
    assert.equal(
      (await refreshedProgressForm.locator(".dashboard-message").innerText()).trim(),
      "提交后将写入任务进度历史。",
      "显式刷新后必须重新读取任务版本并清除旧冲突提示",
    );

    const cancelledTask = await changeTaskStatus(page, "cancelled");
    assert.equal(cancelledTask.status, "cancelled");
    await page.locator("#task-events .history-item strong").filter({
      hasText: "task.cancelled",
    }).waitFor({ state: "visible" });
    const reopenedCancelledTask = await changeTaskStatus(
      page,
      "todo",
      "浏览器验收：管理员按方案 A 重新打开已取消任务，必须记录原因。",
    );
    assert.equal(reopenedCancelledTask.status, "todo");
    assert.equal(reopenedCancelledTask.progress, 0,
      "取消任务重新打开后必须重置进度为 0");
    assert.equal(
      await page.locator("#task-events .history-item strong").filter({
        hasText: "task.reopened",
      }).count(),
      2,
      "完成任务与取消任务分别重新打开后，必须保留两条独立 task.reopened 历史",
    );

    const memberTaskNotificationsResponse = await taskMemberPage.request.get(
      new URL("/api/notifications?limit=50", baseUrl).href,
    );
    assert.equal(memberTaskNotificationsResponse.status(), 200);
    const memberTaskNotificationBody = await memberTaskNotificationsResponse.json();
    assert.deepEqual(
      memberTaskNotificationBody.notifications
        .filter((notification) => notification.task_id === managerTask.id)
        .map((notification) => notification.notification_type)
        .sort(),
      ["task_assigned", "task_reopened", "task_reopened"],
      "被分配成员应收到分配通知，以及完成/取消任务两次重新打开通知",
    );

    const creatorTaskNotificationsResponse = await page.request.get(
      new URL("/api/notifications?limit=50", baseUrl).href,
    );
    assert.equal(creatorTaskNotificationsResponse.status(), 200);
    const creatorTaskNotificationBody = await creatorTaskNotificationsResponse.json();
    assert.deepEqual(
      creatorTaskNotificationBody.notifications
        .filter((notification) => notification.task_id === managerTask.id)
        .map((notification) => notification.notification_type)
        .sort(),
      ["task_blocked", "task_progress_updated", "task_review_requested"].sort(),
      "任务创建者应收到成员阻塞、进度与验收申请通知，不应收到自己的分配通知",
    );

    await taskMemberPage.goto(new URL("/my-tasks", baseUrl).href, {
      waitUntil: "domcontentloaded",
    });
    const selfTask = await createTaskFromUi(
      taskMemberPage,
      null,
      "Browser Smoke 成员自主创建任务",
    );
    assert.equal(selfTask.creator_id, 940000004);
    assert.equal(selfTask.assignee_id, 940000004);
    assert.equal(selfTask.source, "self_created");
    const memberNotificationsAfterSelfCreate = await taskMemberPage.request.get(
      new URL("/api/notifications?limit=50", baseUrl).href,
    );
    assert.equal(memberNotificationsAfterSelfCreate.status(), 200);
    const afterSelfCreateBody = await memberNotificationsAfterSelfCreate.json();
    assert.equal(
      afterSelfCreateBody.notifications.filter((notification) => notification.task_id === selfTask.id).length,
      0,
      "员工自主创建任务不能给自己发送任务分配通知",
    );
    // Team/Project resource lifecycle UI + real BusinessApi Session E2E.
    const teamKey = "browser-resource-lifecycle";
    const teamName = "Browser Smoke 资源生命周期团队";
    const editedTeamName = "Browser Smoke 资源生命周期团队（已编辑）";
    await page.goto(new URL("/teams", baseUrl).href, { waitUntil: "domcontentloaded" });
    await page.locator("#team-resource-create-form").waitFor({ state: "visible" });
    try {
      await page.locator("#team-resource-manager option[value='930000005']").waitFor({
        state: "attached",
        timeout: 10000,
      });
    } catch (error) {
      const diagnostics = await page.evaluate(async () => {
        const [permissionResponse, userResponse] = await Promise.all([
          fetch("/api/me/permissions"),
          fetch("/api/admin/users?status=active&limit=100"),
        ]);
        const [permissionBody, userBody] = await Promise.all([
          permissionResponse.json(),
          userResponse.json(),
        ]);
        const select = document.querySelector("#team-resource-manager");
        return {
          permissionStatus: permissionResponse.status,
          systemAdminGrants: (permissionBody.permissions || []).filter((item) =>
            item.permission_key === "system:admin"
          ),
          userDirectoryStatus: userResponse.status,
          userDirectoryOk: userBody.ok,
          managerCandidate: (userBody.users || []).find((item) => item.id === 930000005) || null,
          activeUserIds: (userBody.users || []).map((item) => item.id),
          managerOptions: select ? Array.from(select.options).map((item) => item.value) : null,
          panelHidden: document.querySelector("#team-resource-management")?.hidden ?? null,
          formHidden: document.querySelector("#team-resource-create-form")?.hidden ?? null,
        };
      });
      console.error("Team resource manager candidate diagnostics:", JSON.stringify(diagnostics));
      console.error("Browser page errors before resource form:", JSON.stringify(pageErrors));
      throw error;
    }
    await page.locator("#team-resource-key").fill(teamKey);
    await page.locator("#team-resource-name").fill(teamName);
    await page.locator("#team-resource-description").fill("资源生命周期浏览器验收团队");
    await page.locator("#team-resource-manager").selectOption("930000005");
    const [teamCreateResponse] = await Promise.all([
      page.waitForResponse((item) =>
        new URL(item.url()).pathname === "/api/teams" && item.request().method() === "POST"
      ),
      page.locator("#team-resource-create-button").click(),
    ]);
    assert.equal(teamCreateResponse.status(), 201, "团队创建 UI 必须创建资源并初始化团队经理");
    await page.locator(".directory-card").filter({ hasText: teamKey }).waitFor({ state: "visible" });
    const teamBody = await page.evaluate(async (key) => {
      const response = await fetch("/api/teams");
      const body = await response.json();
      return body.teams.find((team) => team.team_key === key) ?? null;
    }, teamKey);
    assert.ok(teamBody?.id > 0);
    assert.equal(teamBody.status, "active");
    assert.equal(teamBody.version, 1);

    const teamCard = page.locator(".directory-card").filter({ hasText: teamKey }).first();
    const teamEditor = teamCard.locator("form.task-create-form").first();
    await teamEditor.locator("input").first().fill(editedTeamName);
    await teamEditor.locator("textarea").fill("资源生命周期元数据更新已通过浏览器验收");
    const [teamUpdateResponse] = await Promise.all([
      page.waitForResponse((item) =>
        new URL(item.url()).pathname === `/api/teams/${teamBody.id}`
        && item.request().method() === "PATCH"
      ),
      teamEditor.locator('button[type="submit"]').click(),
    ]);
    assert.equal(teamUpdateResponse.status(), 200, "团队元数据更新必须成功");
    await page.locator(".directory-card").filter({ hasText: editedTeamName }).waitFor({ state: "visible" });
    const updatedTeam = await page.evaluate(async (key) => {
      const response = await fetch("/api/teams");
      const body = await response.json();
      return body.teams.find((team) => team.team_key === key) ?? null;
    }, teamKey);
    assert.equal(updatedTeam.version, 2);

    const projectKey = "browser-resource-lifecycle-project";
    await page.goto(new URL("/projects", baseUrl).href, { waitUntil: "domcontentloaded" });
    await page.locator("#project-resource-create-form").waitFor({ state: "visible" });
    await page.locator("#project-resource-team option[value='" + teamBody.id + "']").waitFor({ state: "attached" });
    await page.locator("#project-resource-team").selectOption(String(teamBody.id));
    await page.locator("#project-resource-leader option[value='930000005']").waitFor({ state: "attached" });
    await page.locator("#project-resource-key").fill(projectKey);
    await page.locator("#project-resource-name").fill("Browser Smoke 资源生命周期项目");
    await page.locator("#project-resource-description").fill("项目创建与归档恢复浏览器验收");
    await page.locator("#project-resource-leader").selectOption("930000005");
    const [projectCreateResponse] = await Promise.all([
      page.waitForResponse((item) =>
        new URL(item.url()).pathname === `/api/teams/${teamBody.id}/projects`
        && item.request().method() === "POST"
      ),
      page.locator("#project-resource-create-button").click(),
    ]);
    assert.equal(projectCreateResponse.status(), 201, "项目创建 UI 必须成功创建项目与初始项目负责人");
    await page.locator(".directory-card").filter({ hasText: projectKey }).waitFor({ state: "visible" });
    const projectBody = await page.evaluate(async (key) => {
      const response = await fetch("/api/projects");
      const body = await response.json();
      return body.projects.find((project) => project.project_key === key) ?? null;
    }, projectKey);
    assert.ok(projectBody?.id > 0);
    assert.equal(projectBody.team_id, teamBody.id);
    assert.equal(projectBody.version, 1);
    const projectCard = page.locator(".directory-card").filter({ hasText: projectKey }).first();
    const projectEditor = projectCard.locator("form.task-create-form").first();
    await projectEditor.locator("input").first().fill("Browser Smoke 资源生命周期项目（已编辑）");
    await projectEditor.locator("textarea").fill("项目元数据更新已通过浏览器验收");
    const [projectUpdateResponse] = await Promise.all([
      page.waitForResponse((item) =>
        new URL(item.url()).pathname === `/api/projects/${projectBody.id}`
        && item.request().method() === "PATCH"
      ),
      projectEditor.locator('button[type="submit"]').click(),
    ]);
    assert.equal(projectUpdateResponse.status(), 200, "项目元数据更新必须成功");
    await page.locator(".directory-card").filter({ hasText: "项目（已编辑）" }).waitFor({ state: "visible" });
    const updatedProject = await page.evaluate(async (key) => {
      const response = await fetch("/api/projects");
      const body = await response.json();
      return body.projects.find((project) => project.project_key === key) ?? null;
    }, projectKey);
    assert.equal(updatedProject.version, 2);

    const updatedProjectCard = page.locator(".directory-card").filter({ hasText: projectKey }).first();
    const [projectArchiveResponse] = await Promise.all([
      page.waitForResponse((item) =>
        new URL(item.url()).pathname === `/api/projects/${projectBody.id}/archive`
        && item.request().method() === "POST"
      ),
      updatedProjectCard.getByRole("button", { name: "归档项目" }).click(),
    ]);
    if (projectArchiveResponse.status() !== 200) {
      const responseBody = await projectArchiveResponse.json();
      const diagnostics = await page.evaluate(async ({ projectId, teamId }) => {
        const [projectsResponse, teamsResponse, permissionsResponse] = await Promise.all([
          fetch("/api/projects"),
          fetch("/api/teams"),
          fetch("/api/me/permissions"),
        ]);
        const [projectsBody, teamsBody, permissionsBody] = await Promise.all([
          projectsResponse.json(),
          teamsResponse.json(),
          permissionsResponse.json(),
        ]);
        return {
          project: (projectsBody.projects || []).find((item) => item.id === projectId) || null,
          team: (teamsBody.teams || []).find((item) => item.id === teamId) || null,
          permissions: (permissionsBody.permissions || []).map((item) => ({
            permission_key: item.permission_key,
            scope_type: item.scope_type,
            scope_id: item.scope_id,
          })),
        };
      }, { projectId: projectBody.id, teamId: teamBody.id });
      console.error("Project archive request body:", JSON.stringify(projectArchiveResponse.request().postDataJSON()));
      console.error("Project archive response body:", JSON.stringify(responseBody));
      console.error("Project archive state diagnostics:", JSON.stringify(diagnostics));
    }
    assert.equal(projectArchiveResponse.status(), 200, "项目归档必须成功");
    await page.locator("#project-resource-status").selectOption("archived");
    const [archivedProjectsFilterResponse] = await Promise.all([
      page.waitForResponse((item) => {
        const url = new URL(item.url());
        return url.pathname === "/api/projects" && url.searchParams.get("status") === "archived";
      }),
      page.locator("#project-resource-filter-form").locator('button[type="submit"]').click(),
    ]);
    assert.equal(archivedProjectsFilterResponse.status(), 200, "归档项目筛选必须成功");
    const archivedProjectCard = page.locator(".directory-card").filter({ hasText: projectKey }).first();
    await archivedProjectCard.waitFor({ state: "visible" });
    assert.match(await archivedProjectCard.innerText(), /资源状态：已归档/);
    const [projectRestoreResponse] = await Promise.all([
      page.waitForResponse((item) =>
        new URL(item.url()).pathname === `/api/projects/${projectBody.id}/restore`
        && item.request().method() === "POST"
      ),
      archivedProjectCard.getByRole("button", { name: "恢复项目" }).click(),
    ]);
    assert.equal(projectRestoreResponse.status(), 200, "项目恢复只应恢复资源本身");
    await page.locator("#project-resource-status").selectOption("active");
    const [activeProjectsResponse] = await Promise.all([
      page.waitForResponse((item) => {
        const url = new URL(item.url());
        return url.pathname === "/api/projects" && url.searchParams.get("status") !== "archived";
      }),
      page.locator("#project-resource-filter-form").locator('button[type="submit"]').click(),
    ]);
    assert.equal(activeProjectsResponse.status(), 200, "有效项目筛选必须成功");
    await page.locator(".directory-card").filter({ hasText: projectKey }).waitFor({ state: "visible" });

    await page.goto(new URL("/teams", baseUrl).href, { waitUntil: "domcontentloaded" });
    const activeTeamCard = page.locator(".directory-card").filter({ hasText: teamKey }).first();
    const [teamArchiveResponse] = await Promise.all([
      page.waitForResponse((item) =>
        new URL(item.url()).pathname === `/api/teams/${teamBody.id}/archive`
        && item.request().method() === "POST"
      ),
      activeTeamCard.getByRole("button", { name: "归档团队" }).click(),
    ]);
    assert.equal(teamArchiveResponse.status(), 200, "团队归档必须成功并级联归档子项目");
    await page.locator("#team-resource-status").selectOption("archived");
    const [archivedTeamsResponse] = await Promise.all([
      page.waitForResponse((item) => {
        const url = new URL(item.url());
        return url.pathname === "/api/teams" && url.searchParams.get("status") === "archived";
      }),
      page.locator("#team-resource-filter-form").locator('button[type="submit"]').click(),
    ]);
    assert.equal(archivedTeamsResponse.status(), 200, "归档团队筛选必须成功");
    const archivedTeamCard = page.locator(".directory-card").filter({ hasText: teamKey }).first();
    await archivedTeamCard.waitFor({ state: "visible" });
    assert.match(await archivedTeamCard.innerText(), /资源状态：已归档/);
    const archivedProjectsResponse = await page.evaluate(async (key) => {
      const response = await fetch("/api/projects?status=archived");
      const body = await response.json();
      return body.projects.some((project) => project.project_key === key);
    }, projectKey);
    assert.equal(archivedProjectsResponse, true, "团队归档必须级联归档其子项目");

    const archivedVisibilityContext = await browser.newContext();
    try {
      const archivedVisibilityPage = await archivedVisibilityContext.newPage();
      await seedSessionCookie(archivedVisibilityContext, archivedVisibilityPage, memberToken, "普通成员归档目录隔离");
      await archivedVisibilityPage.goto(new URL("/teams", baseUrl).href, { waitUntil: "domcontentloaded" });
      const archivedVisibility = await archivedVisibilityPage.evaluate(async () => {
        const [teamsResponse, projectsResponse] = await Promise.all([
          fetch("/api/teams?status=archived"),
          fetch("/api/projects?status=archived"),
        ]);
        return {
          teams: { status: teamsResponse.status, body: await teamsResponse.json() },
          projects: { status: projectsResponse.status, body: await projectsResponse.json() },
        };
      });
      assert.equal(archivedVisibility.teams.status, 200);
      assert.deepEqual(archivedVisibility.teams.body.teams, [],
        "普通成员不能枚举系统管理员归档团队目录");
      assert.equal(archivedVisibility.projects.status, 200);
      assert.deepEqual(archivedVisibility.projects.body.projects, [],
        "普通成员不能枚举系统管理员归档项目目录");
    } finally {
      await archivedVisibilityContext.close();
    }

    const archivedTeamVersion = await page.evaluate(async (teamId) => {
      const response = await fetch("/api/teams?status=archived");
      const body = await response.json();
      return body.teams.find((team) => team.id === teamId)?.version ?? null;
    }, teamBody.id);
    assert.equal(archivedTeamVersion, 3, "团队归档后版本应从 2 增至 3");

    const restoreTeamForm = archivedTeamCard.locator("form.task-create-form").first();
    await restoreTeamForm.locator("select").selectOption("930000005");
    const [teamRestoreResponse] = await Promise.all([
      page.waitForResponse((item) =>
        new URL(item.url()).pathname === `/api/teams/${teamBody.id}/restore`
        && item.request().method() === "POST"
      ),
      restoreTeamForm.locator('button[type="submit"]').click(),
    ]);
    assert.equal(teamRestoreResponse.status(), 200, "团队恢复必须指定新团队经理且不复活旧授权");

    const staleRestoreReplay = await page.evaluate(async ({ teamId, expectedVersion }) => {
      const response = await fetch(`/api/teams/${teamId}/restore`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ expected_version: expectedVersion, new_manager_id: 930000006 }),
      });
      return { status: response.status, body: await response.json() };
    }, { teamId: teamBody.id, expectedVersion: archivedTeamVersion });
    assert.equal(staleRestoreReplay.status, 409,
      "旧 expected_version 的团队恢复重放必须返回 Conflict");

    const restoredTeamMembers = await page.evaluate(async (teamId) => {
      const response = await fetch(`/api/teams/${teamId}/members`);
      const body = await response.json();
      return body.members.map((member) => member.id).sort((left, right) => left - right);
    }, teamBody.id);
    assert.deepEqual(restoredTeamMembers, [930000005],
      "过期恢复重放不得为第二名经理新增成员关系或角色");

    await page.locator("#team-resource-status").selectOption("active");
    const [activeTeamsResponse] = await Promise.all([
      page.waitForResponse((item) => {
        const url = new URL(item.url());
        return url.pathname === "/api/teams" && url.searchParams.get("status") !== "archived";
      }),
      page.locator("#team-resource-filter-form").locator('button[type="submit"]').click(),
    ]);
    assert.equal(activeTeamsResponse.status(), 200, "有效团队筛选必须成功");
    await page.locator(".directory-card").filter({ hasText: teamKey }).waitFor({ state: "visible" });

    await page.goto(new URL("/projects", baseUrl).href, { waitUntil: "domcontentloaded" });
    await page.locator("#project-resource-status").selectOption("archived");
    await page.locator("#project-resource-filter-form").locator('button[type="submit"]').click();
    const projectAfterTeamRestore = page.locator(".directory-card").filter({ hasText: projectKey }).first();
    await projectAfterTeamRestore.waitFor({ state: "visible" });
    assert.match(await projectAfterTeamRestore.innerText(), /资源状态：已归档/,
      "恢复团队不能自动恢复其子项目");
    const [finalProjectRestore] = await Promise.all([
      page.waitForResponse((item) =>
        new URL(item.url()).pathname === `/api/projects/${projectBody.id}/restore`
        && item.request().method() === "POST"
      ),
      projectAfterTeamRestore.getByRole("button", { name: "恢复项目" }).click(),
    ]);
    assert.equal(finalProjectRestore.status(), 200, "团队恢复后必须允许独立恢复子项目");
    await page.locator("#project-resource-status").selectOption("active");
    await page.locator("#project-resource-filter-form").locator('button[type="submit"]').click();
    await page.locator(".directory-card").filter({ hasText: projectKey }).waitFor({ state: "visible" });
    assert.deepEqual(taskMemberPageErrors, []);
  } finally {
    await taskMemberContext.close();
  }

  await page.goto(new URL("/admin/users", baseUrl).href, { waitUntil: "domcontentloaded" });
  await page.locator("#logout-button").waitFor({ state: "visible" });

  const [logoutResponse] = await Promise.all([
    page.waitForResponse(
      (item) =>
        new URL(item.url()).pathname === "/api/auth/logout" &&
        item.request().method() === "POST",
    ),
    page.locator("#logout-button").click(),
  ]);
  assert.equal(logoutResponse.status(), 200, "退出接口必须成功");
  // The authenticated HTTP smoke already validates the complete JSON contract.
  // Do not read this response body after the browser starts navigating: Chromium
  // may discard the fetch body as the document unloads.
  await page.waitForURL(
    (url) => url.pathname === "/" && url.search === "",
    { waitUntil: "domcontentloaded" },
  );
  await page.waitForFunction(() => {
    const button = document.querySelector("#logout-button");
    return button instanceof HTMLButtonElement && button.hidden;
  });

  const cookiesAfterLogout = await context.cookies(baseUrl);
  assert.equal(
    cookiesAfterLogout.some((cookie) => cookie.name === "__Host-session"),
    false,
    "成功登出后浏览器必须清除 __Host-session Cookie",
  );

  const sessionResponse = await page.request.get(
    new URL("/api/auth/session", baseUrl).href,
  );
  assert.equal(sessionResponse.status(), 401);
  const sessionBody = await sessionResponse.json();
  assert.equal(sessionBody.ok, false);
  assert.equal(sessionBody.error, "unauthenticated");
  assert.doesNotMatch(JSON.stringify(sessionBody), /smoke-admin|910000001/);
  assert.deepEqual(pageErrors, []);

  await context.close();
  console.log("Playwright authenticated logout UI, Cookie clearing and immediate Session revocation passed.");
} finally {
  await browser.close();
}
