import assert from "node:assert/strict";
import { chromium } from "playwright";

const [baseUrl, sessionToken, username] = process.argv.slice(2);
assert.ok(baseUrl, "必须传入本地 Wrangler Worker URL");
assert.ok(sessionToken, "必须传入合成管理员 Session Token");
assert.ok(username, "必须传入本次测试专用用户名");
assert.equal(new URL(baseUrl).hostname, "localhost", "浏览器 smoke 只能访问本地 Worker");

const browser = await chromium.launch({
  headless: true,
  args: ["--host-resolver-rules=MAP localhost 127.0.0.1"],
});
try {
  const context = await browser.newContext();
  const page = await context.newPage();
  const pageErrors = [];
  page.on("pageerror", (error) => pageErrors.push(error.message));

  const cdp = await context.newCDPSession(page);
  const cookie = await cdp.send("Network.setCookie", {
    name: "__Host-session",
    value: sessionToken,
    url: baseUrl,
    httpOnly: true,
    secure: true,
    sameSite: "Lax",
  });
  await cdp.detach();
  assert.equal(cookie.success, true, "Chromium 必须接受本地合成管理员 Session Cookie");

  const createResponsePromise = page.waitForResponse((response) => {
    const url = new URL(response.url());
    return url.pathname === "/api/admin/users"
      && response.request().method() === "POST";
  });
  const pageResponse = await page.goto(
    new URL("/admin/users", baseUrl).href,
    { waitUntil: "domcontentloaded" },
  );
  assert.equal(pageResponse?.status(), 200, "管理员账号页面必须正常返回");

  const panel = page.locator("#account-create-panel");
  await panel.waitFor({ state: "visible" });
  await page.locator('#account-create-role option[value="member"]').waitFor({ state: "attached" });
  await page.locator("#account-create-username").fill(username);
  await page.locator("#account-create-display-name").fill("KDF 门禁浏览器回归");
  await page.locator("#account-create-email").fill("");
  await page.locator("#account-create-role").selectOption("member");
  await page.locator("#account-create-team").selectOption("");

  await page.locator("#account-create-submit").click();
  const response = await createResponsePromise;
  assert.equal(response.status(), 503, "KDF 未获准时账号创建必须 fail closed");
  const body = await response.json();
  assert.equal(body.ok, false);
  assert.equal(body.error, "password_kdf_unavailable");
  assert.equal(body.user_id, null, "失败响应不得返回账号 ID");
  assert.equal(body.initial_password, null, "失败响应不得返回一次性初始密码");

  await page.waitForFunction(() =>
    document.querySelector("#account-create-message")?.textContent?.includes(
      "生产密码 KDF 尚未完成 Workers Free 资源验收，账号凭据操作保持关闭。",
    ) === true,
  );
  const message = page.locator("#account-create-message");
  assert.match(
    await message.textContent(),
    /生产密码 KDF 尚未完成 Workers Free 资源验收，账号凭据操作保持关闭。/,
    "页面必须展示明确的 KDF 安全门禁提示",
  );
  assert.equal(await page.locator("#one-time-credential").isVisible(), false,
    "KDF Gate 拒绝后不得展示一次性凭据面板");
  assert.equal(await page.locator("#account-create-submit").isEnabled(), true,
    "失败后表单必须恢复可操作状态");
  assert.deepEqual(pageErrors, [], "账号创建失败提示不应产生未处理 JavaScript 异常");

  await context.close();
  console.log("Playwright admin account creation KDF fail-closed UX, no credential disclosure and form recovery passed.");
} finally {
  await browser.close();
}
