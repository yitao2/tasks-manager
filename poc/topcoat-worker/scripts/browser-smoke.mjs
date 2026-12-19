import assert from "node:assert/strict";
import { chromium } from "playwright";

const baseUrl = process.env.TEAMWORK_BASE_URL ?? "http://127.0.0.1:8788";
const browser = await chromium.launch({ headless: true });

async function assertUnauthenticatedResponse(response, label) {
  const body = await response.text();
  assert.ok(
    response.status === 200 || response.status === 404,
    `${label}: 预期 HTTP 200 未认证页或 HTTP 404，实际为 ${response.status}；响应：${body}`,
  );
  if (response.status === 200) {
    assert.match(body, /无有效会话/, `${label}: HTTP 200 必须明确表示无有效会话`);
  }
  assert.doesNotMatch(
    body,
    /当前会话用户：\s*\d+/,
    `${label}: 无效 Session 不得返回已认证用户身份`,
  );
}

try {
  const uiContext = await browser.newContext();
  uiContext.on("requestfailed", (request) => {
    console.error(
      `[browser-smoke] 请求失败：${request.method()} ${request.url()}；${request.failure()?.errorText ?? "unknown"}`,
    );
  });
  uiContext.on("response", (response) => {
    if (response.status() >= 400) {
      console.log(
        `[browser-smoke] HTTP ${response.status()} ${response.request().method()} ${response.url()}`,
      );
    }
  });
  const uiPage = await uiContext.newPage();
  const homeResponse = await uiPage.goto(baseUrl);
  assert.equal(homeResponse?.status(), 200, "首页必须返回 HTTP 200");
  await uiPage.locator("#message").fill("真实浏览器交互验证");
  await Promise.all([
    uiPage.waitForURL("**/submit"),
    uiPage.getByRole("button", { name: "提交验证" }).click(),
  ]);
  assert.equal(await uiPage.locator("output").innerText(), "真实浏览器交互验证");

  const xssPayload = '<img src=x onerror=alert(1)>';
  const xssCreate = await uiContext.request.post(`${baseUrl}/create_item`, {
    form: { name: xssPayload },
  });
  assert.equal(xssCreate.status(), 200);
  await uiPage.goto(`${baseUrl}/items`);
  assert.equal(await uiPage.locator("img").count(), 0, "用户内容不能被解释为 HTML 元素");
  assert.match(await uiPage.locator("body").innerText(), /<img src=x onerror=alert\(1\)>/);

  await uiContext.close();

  const csrfContext = await browser.newContext();
  const csrfResponse = await csrfContext.request.post(`${baseUrl}/test/session/start`, {
    headers: { Origin: "https://attacker.example" },
    form: { user_id: "73" },
  });
  assert.ok(csrfResponse.status() >= 400, "跨站 POST 必须被 OriginPolicy 拒绝");
  await csrfContext.close();

  const contextA = await browser.newContext();
  const contextB = await browser.newContext();
  for (const context of [contextA, contextB]) {
    context.on("requestfailed", (request) => {
      console.error(
        `[browser-smoke] Session 请求失败：${request.method()} ${request.url()}；${request.failure()?.errorText ?? "unknown"}`,
      );
    });
    context.on("response", (response) => {
      if (response.status() >= 400) {
        console.log(
          `[browser-smoke] Session HTTP ${response.status()} ${response.request().method()} ${response.url()}`,
        );
      }
    });
  }

  const startA = await contextA.request.post(`${baseUrl}/test/session/start`, {
    form: { user_id: "2147483648" },
  });
  const startB = await contextB.request.post(`${baseUrl}/test/session/start`, {
    form: { user_id: "72" },
  });
  assert.equal(startA.status(), 200);
  assert.equal(startB.status(), 200);

  const cookiesA = await contextA.cookies(baseUrl);
  const cookieA = cookiesA.find((cookie) => cookie.name === "__Host-session");
  assert.ok(cookieA, "浏览器应保存 __Host-session Cookie");
  assert.equal(cookieA.httpOnly, true);
  assert.equal(cookieA.secure, true);
  assert.equal(cookieA.sameSite, "Lax");
  assert.equal(cookieA.path, "/");

  const pageA = await contextA.newPage();
  const pageB = await contextB.newPage();
  const sessionPageA = await pageA.goto(`${baseUrl}/test/session`);
  const sessionPageB = await pageB.goto(`${baseUrl}/test/session`);
  assert.equal(sessionPageA?.status(), 200);
  assert.equal(sessionPageB?.status(), 200);
  assert.match(await pageA.locator("body").innerText(), /当前会话用户：2147483648/);
  assert.match(await pageB.locator("body").innerText(), /当前会话用户：72/);

  const createA = await contextA.request.post(`${baseUrl}/test/session/items`, {
    form: { name: "Browser A private record" },
  });
  const createB = await contextB.request.post(`${baseUrl}/test/session/items`, {
    form: { name: "Browser B private record" },
  });
  assert.equal(createA.status(), 200);
  assert.equal(createB.status(), 200);

  await pageA.goto(`${baseUrl}/test/session/items`);
  await pageB.goto(`${baseUrl}/test/session/items`);
  const itemsA = await pageA.locator("body").innerText();
  const itemsB = await pageB.locator("body").innerText();
  assert.match(itemsA, /Browser A private record/);
  assert.doesNotMatch(itemsA, /Browser B private record/);
  assert.match(itemsB, /Browser B private record/);
  assert.doesNotMatch(itemsB, /Browser A private record/);

  const oldCookieHeader = `${cookieA.name}=${cookieA.value}`;
  const rotate = await contextA.request.post(`${baseUrl}/test/session/rotate`);
  assert.equal(rotate.status(), 200);
  const cookiesAfterRotate = await contextA.cookies(baseUrl);
  const rotatedCookie = cookiesAfterRotate.find((cookie) => cookie.name === "__Host-session");
  assert.ok(rotatedCookie);
  assert.notEqual(rotatedCookie.value, cookieA.value);
  console.log("[browser-smoke] 首次 Session Token 轮换通过");

  const oldTokenResponse = await fetch(`${baseUrl}/test/session`, {
    headers: { Cookie: oldCookieHeader },
  });
  await assertUnauthenticatedResponse(
    oldTokenResponse,
    "Token 轮换后的旧 Session",
  );

  const currentPageA = await pageA.goto(`${baseUrl}/test/session`);
  assert.equal(currentPageA?.status(), 200);
  assert.match(await pageA.locator("body").innerText(), /当前会话用户：2147483648/);

  const stop = await contextA.request.post(`${baseUrl}/test/session/stop`);
  assert.equal(stop.status(), 200, "登出端点必须成功撤销当前 Session");
  assert.match(await stop.text(), /Session 已退出/);
  console.log("[browser-smoke] Session 登出端点返回 HTTP 200");

  const postLogoutResponse = await fetch(`${baseUrl}/test/session`, {
    headers: { Cookie: `${rotatedCookie.name}=${rotatedCookie.value}` },
  });
  await assertUnauthenticatedResponse(postLogoutResponse, "登出后的 Session");

  const stillValidPageB = await pageB.goto(`${baseUrl}/test/session`);
  assert.equal(stillValidPageB?.status(), 200);
  assert.match(await pageB.locator("body").innerText(), /当前会话用户：72/);

  await contextA.close();
  await contextB.close();
  console.log("Playwright 浏览器 UI、Cookie 属性、Session 与用户隔离验证通过");
} finally {
  await browser.close();
}
