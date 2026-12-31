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
  assert.equal(response.status(), 201, "MD5 认证适配器可用时账号创建必须成功");
  const body = await response.json();
  assert.equal(body.ok, true);
  assert.equal(body.error, null);
  assert.ok(Number.isSafeInteger(body.user_id) && body.user_id > 0);
  assert.equal(body.username, username);
  assert.match(body.initial_password, /^[0-9a-f]{48}$/, "成功响应只返回一次性高熵初始密码");
  assert.equal(Object.hasOwn(body, "password_hash"), false, "不得返回存储哈希");

  await page.waitForFunction(() =>
    document.querySelector("#account-create-message")?.textContent?.includes(
      "账号已创建",
    ) === true,
  );
  assert.equal(await page.locator("#one-time-credential").isVisible(), true,
    "创建成功后必须展示一次性初始凭据");
  assert.equal(await page.locator("#one-time-credential-username").textContent(), username);
  assert.equal(await page.locator("#one-time-credential-password").textContent(), body.initial_password);
  assert.equal(await page.locator("#account-create-submit").isEnabled(), true,
    "失败后表单必须恢复可操作状态");

  // 系统管理员创建普通成员可不选团队；团队角色必须选择团队。
  const roleSelect = page.locator("#account-create-role");
  const teamSelect = page.locator("#account-create-team");
  await roleSelect.locator('option[value="team_leader"]').waitFor({ state: "attached" });
  for (const role of ["team_leader", "team_supervisor", "team_manager"]) {
    await roleSelect.selectOption(role);
    assert.equal(await teamSelect.evaluate((element) => element.required), true,
      `管理员选择 ${role} 时必须要求选择团队`);
  }
  await roleSelect.selectOption("member");
  assert.equal(await teamSelect.evaluate((element) => element.required), false,
    "管理员选择普通成员时允许不绑定团队");

  // 账号创建成功后页面会 reset 表单并派发 team change；复现这段真实 UI 状态恢复逻辑。
  await roleSelect.selectOption("team_leader");
  await page.locator("#account-create-form").evaluate((form) => {
    form.reset();
    document.querySelector("#account-create-team").dispatchEvent(new Event("change"));
  });
  assert.equal(await roleSelect.inputValue(), "member",
    "表单 reset 后角色必须恢复默认普通成员");
  assert.equal(await teamSelect.evaluate((element) => element.required), false,
    "表单 reset 后团队 required 状态必须同步恢复");

  assert.deepEqual(pageErrors, [], "账号创建失败与表单状态恢复不应产生未处理 JavaScript 异常");

  await context.close();
  console.log("Playwright MD5-backed account creation and one-time credential UX passed.");
} finally {
  await browser.close();
}
