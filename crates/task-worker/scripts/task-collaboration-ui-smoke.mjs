import assert from "node:assert/strict";
import { chromium } from "playwright";

const [baseUrl, sessionToken, taskIdText, expectedRole] = process.argv.slice(2);
assert.ok(baseUrl, "必须传入本地 Wrangler Worker URL");
assert.ok(sessionToken, "必须传入本地合成成员 Session Token");
const taskId = Number(taskIdText);
assert.ok(Number.isSafeInteger(taskId) && taskId > 0, "任务 ID 必须为正整数");
assert.ok(["observer", "collaborator"].includes(expectedRole), "只允许验收 observer/collaborator");
assert.equal(new URL(baseUrl).hostname, "localhost", "浏览器 smoke 只能访问本地 Worker");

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
  assert.equal(cookie.success, true, "Chromium 必须接受合成 Session Cookie");

  const apiResponsePromise = page.waitForResponse((response) => {
    const url = new URL(response.url());
    return url.pathname === "/api/tasks/" + taskId
      && response.request().method() === "GET";
  });
  const pageResponse = await page.goto(
    new URL("/tasks/" + taskId, baseUrl).href,
    { waitUntil: "domcontentloaded" },
  );
  assert.equal(pageResponse?.status(), 200, "任务详情 SSR 页面必须正常返回");

  const apiResponse = await apiResponsePromise;
  assert.equal(apiResponse.status(), 200, "任务详情 API 必须允许当前任务参与者读取");
  const body = await apiResponse.json();
  assert.equal(body.task?.collaboration_role, expectedRole, "API 必须返回当前参与角色");

  const summary = page.locator("#task-detail-summary");
  await summary.locator(".detail-title").waitFor({ state: "visible" });
  await page.locator("#task-progress-form").waitFor({ state: "visible" });
  await page.locator("#task-status-form").waitFor({ state: "visible" });

  if (expectedRole === "observer") {
    assert.equal(
      await page.locator("#task-progress-form form").count(),
      0,
      "观察者不能看到进度提交表单",
    );
    assert.equal(
      await page.locator("#task-status-form form").count(),
      0,
      "观察者不能看到状态变更表单",
    );
    assert.match(
      await page.locator("#task-progress-form").innerText(),
      /观察者.*不能提交进展/,
    );
    assert.match(
      await page.locator("#task-status-form").innerText(),
      /观察者.*不能变更状态/,
    );
  } else {
    const progressForm = page.locator("#task-progress-form form");
    const statusForm = page.locator("#task-status-form form");
    await progressForm.waitFor({ state: "visible" });
    await statusForm.waitFor({ state: "visible" });
    const transitionValues = await statusForm.locator('select[name="target_status"] option')
      .evaluateAll((options) => options.map((option) => option.value));
    assert.deepEqual(
      transitionValues,
      ["in_progress"],
      "待处理任务上的协作者只能执行“开始任务”，不能取消或执行管理操作",
    );
    assert.equal(
      await page.locator("#task-edit-panel").count(),
      0,
      "普通协作者不能看到任务字段编辑面板",
    );
  }

  await context.close();
} finally {
  await browser.close();
}
