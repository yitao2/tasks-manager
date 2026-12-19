import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { chromium } from "playwright";

const [baseUrl, adminToken, memberToken] = process.argv.slice(2);
assert.ok(baseUrl, "必须传入本地 Wrangler Worker URL");
assert.ok(adminToken, "必须传入仅供本地 smoke 的管理员 Session Token");
assert.ok(memberToken, "必须传入独立的成员通知隔离 Session Token");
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
  await page.locator("#logout-button").waitFor({ state: "visible" });
  assert.equal(
    (await page.locator("#logout-button").innerText()).trim(),
    "退出登录",
  );

  // 验证真实 TaskEvent 生成的站内通知可见、可逐条标记和批量标记已读。
  const notificationPageResponse = await page.goto(
    new URL("/notifications", baseUrl).href,
    { waitUntil: "domcontentloaded" },
  );
  assert.equal(notificationPageResponse?.status(), 200, "站内通知页面必须正常打开");
  await page.locator("#notification-list .notification-item").first().waitFor({ state: "visible" });
  await page.waitForFunction(() =>
    document.querySelector("#notification-unread-count")?.textContent?.trim() === "未读数量：2"
  );
  assert.equal(await page.locator("#notification-list .notification-item").count(), 2);

  // 先读取管理员通知 ID，再用完全独立的成员 Session 验证收件人隔离。
  const adminNotificationResponse = await page.request.get(
    new URL("/api/notifications?limit=20", baseUrl).href,
  );
  assert.equal(adminNotificationResponse.status(), 200);
  const adminNotificationBody = await adminNotificationResponse.json();
  assert.equal(adminNotificationBody.ok, true);
  assert.equal(adminNotificationBody.notifications.length, 2);
  const foreignNotificationId = adminNotificationBody.notifications[0].id;

  const memberContext = await browser.newContext();
  try {
    const memberPage = await memberContext.newPage();
    const memberPageErrors = [];
    memberPage.on("pageerror", (error) => memberPageErrors.push(error.message));
    await seedSessionCookie(memberContext, memberPage, memberToken, "成员");

    const memberPageResponse = await memberPage.goto(
      new URL("/notifications", baseUrl).href,
      { waitUntil: "domcontentloaded" },
    );
    assert.equal(memberPageResponse?.status(), 200, "成员通知页面必须正常打开");
    await memberPage.waitForFunction(() =>
      document.querySelector("#notification-unread-count")?.textContent?.trim() === "未读数量：0"
    );
    assert.equal(
      await memberPage.locator("#notification-list .notification-item").count(),
      0,
      "成员不能看到仅发送给管理员的通知",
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
      body: { ok: true, error: null, unread_count: 0 },
    });
    assert.deepEqual(adminUnreadCount, {
      status: 200,
      body: { ok: true, error: null, unread_count: 2 },
    }, "跨用户已读请求不得改变管理员未读数量");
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
  await page.waitForFunction(() =>
    document.querySelector("#notification-unread-count")?.textContent?.trim() === "未读数量：1"
  );
  assert.equal(await page.locator(".notification-read-button").count(), 1);

  await page.locator(".notification-read-all-button").click();
  await page.waitForFunction(() =>
    document.querySelector("#notification-unread-count")?.textContent?.trim() === "未读数量：0"
  );
  assert.equal(await page.locator(".notification-read-button").count(), 0);
  assert.deepEqual(
    (await page.locator(".notification-status").allTextContents()).map((value) => value.trim()),
    ["已读", "已读"],
    "单条和批量已读操作后，两条通知都必须显示为已读",
  );

  const adminPageResponse = await page.goto(
    new URL("/admin/users", baseUrl).href,
    { waitUntil: "domcontentloaded" },
  );
  assert.equal(adminPageResponse?.status(), 200, "返回管理员页面后仍必须保持有效 Session");

  // 管理员具备 audit:export；筛选导出应下载真实 CSV 文件而不是返回 JSON 错误。
  const auditExportButton = page.locator("#audit-export-button");
  await auditExportButton.waitFor({ state: "visible" });
  await page.locator("#audit-action").selectOption("account.disabled");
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
      line.includes("account.disabled") && line.includes("910000002")
    ),
    "按 account.disabled 过滤后应包含本轮账号禁用审计行",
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
