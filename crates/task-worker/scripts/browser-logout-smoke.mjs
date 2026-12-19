import assert from "node:assert/strict";
import { chromium } from "playwright";

const [baseUrl, adminToken] = process.argv.slice(2);
assert.ok(baseUrl, "必须传入本地 Wrangler Worker URL");
assert.ok(adminToken, "必须传入仅供本地 smoke 的管理员 Session Token");

const browser = await chromium.launch({ headless: true });
try {
  const context = await browser.newContext();
  await context.addCookies([
    {
      name: "__Host-session",
      value: adminToken,
      url: baseUrl,
      path: "/",
      httpOnly: true,
      secure: true,
      sameSite: "Lax",
    },
  ]);

  const page = await context.newPage();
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

  const [logoutResponse] = await Promise.all([
    page.waitForResponse(
      (item) =>
        new URL(item.url()).pathname === "/api/auth/logout" &&
        item.request().method() === "POST",
    ),
    page.locator("#logout-button").click(),
  ]);
  assert.equal(logoutResponse.status(), 200, "退出接口必须成功");
  const logoutBody = await logoutResponse.json();
  assert.equal(logoutBody.ok, true);
  assert.equal(logoutBody.error, null);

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
