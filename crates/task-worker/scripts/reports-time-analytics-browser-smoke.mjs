import assert from "node:assert/strict";
import { chromium } from "playwright";

const [baseUrl, sessionToken] = process.argv.slice(2);
assert.ok(baseUrl, "必须传入本地 Wrangler Worker URL");
assert.ok(sessionToken, "必须传入仅供本地 smoke 的管理员 Session Token");
assert.equal(new URL(baseUrl).hostname, "localhost", "统计浏览器 smoke 只能访问本地 Worker");

const browser = await chromium.launch({
  headless: true,
  args: ["--host-resolver-rules=MAP localhost 127.0.0.1"],
});
try {
  const context = await browser.newContext();
  const page = await context.newPage();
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
  assert.equal(cookie.success, true, "Chromium 必须接受本地管理员 Session Cookie");

  const pageErrors = [];
  page.on("pageerror", (error) => pageErrors.push(error.message));
  const initialAnalyticsPromise = page.waitForResponse((response) => {
    const url = new URL(response.url());
    return url.pathname === "/api/analytics/personal/time"
      && url.searchParams.get("days") === "30"
      && response.request().method() === "GET";
  });
  const pageResponse = await page.goto(new URL("/reports", baseUrl).href, {
    waitUntil: "domcontentloaded",
  });
  assert.equal(pageResponse?.status(), 200, "统计分析页面必须正常打开");

  const initialAnalyticsResponse = await initialAnalyticsPromise;
  assert.equal(initialAnalyticsResponse.status(), 200, "个人时间统计 API 必须成功");
  assert.equal(initialAnalyticsResponse.headers()["cache-control"], "no-store",
    "个人时间统计响应不得被共享缓存");
  const initialBody = await initialAnalyticsResponse.json();
  assert.equal(initialBody.ok, true);
  assert.equal(initialBody.error, null);
  assert.equal(initialBody.window.span_days, 30, "默认统计窗口必须包含最近 30 个上海自然日");
  assert.match(initialBody.window.start_date, /^\d{4}-\d{2}-\d{2}$/);
  assert.match(initialBody.window.end_date, /^\d{4}-\d{2}-\d{2}$/);
  for (const field of [
    "overdue_task_count",
    "created_task_count",
    "first_completed_task_count",
    "repeated_completed_task_count",
    "on_time_eligible_count",
    "on_time_completed_count",
    "blocked_duration_ms",
  ]) {
    assert.ok(Number.isSafeInteger(initialBody.summary[field]) && initialBody.summary[field] >= 0,
      `时间统计字段 ${field} 必须为非负整数`);
  }
  assert.ok(
    initialBody.summary.on_time_completion_percent === null
      || (typeof initialBody.summary.on_time_completion_percent === "number"
        && initialBody.summary.on_time_completion_percent >= 0
        && initialBody.summary.on_time_completion_percent <= 100),
    "按时完成率必须为 null 或 0–100 的百分比",
  );

  const periodSelect = page.locator("#reports-personal-window");
  await periodSelect.waitFor({ state: "visible" });
  assert.deepEqual(await periodSelect.locator("option").evaluateAll(
    (options) => options.map((option) => option.value),
  ), ["7", "30", "90"], "UI 仅提供 7/30/90 个上海自然日快捷窗口");
  await page.locator("#reports-personal-time-summary .metric-card").nth(6)
    .waitFor({ state: "visible" });
  const metricLabels = await page.locator("#reports-personal-time-summary .metric-label")
    .allTextContents();
  assert.deepEqual(metricLabels, [
    "当前逾期",
    "窗口新增任务",
    "首次完成",
    "重复完成",
    "按时完成率",
    "按时完成样本",
    "累计阻塞时长",
  ]);

  const sevenDayAnalyticsPromise = page.waitForResponse((response) => {
    const url = new URL(response.url());
    return url.pathname === "/api/analytics/personal/time"
      && url.searchParams.get("days") === "7"
      && response.request().method() === "GET";
  });
  await periodSelect.selectOption("7");
  const sevenDayResponse = await sevenDayAnalyticsPromise;
  assert.equal(sevenDayResponse.status(), 200, "切换 7 天窗口必须成功");
  const sevenDayBody = await sevenDayResponse.json();
  assert.equal(sevenDayBody.window.span_days, 7, "切换后 API 必须返回 7 天窗口");
  await page.waitForFunction(() =>
    document.querySelector("#reports-personal-time-window")?.textContent?.includes("7 个上海自然日"),
  );
  assert.deepEqual(pageErrors, [], "统计页面不应产生未处理的 JavaScript 异常");

  await context.close();
  console.log("Personal time-sensitive analytics report and 7/30/90-day selector smoke passed.");
} finally {
  await browser.close();
}
