import assert from "node:assert/strict";
import { chromium } from "playwright";

const [baseUrl, sessionToken, emptyScopeSessionToken] = process.argv.slice(2);
assert.ok(baseUrl, "必须传入本地 Wrangler Worker URL");
assert.ok(sessionToken, "必须传入仅供本地 smoke 的管理员 Session Token");
assert.ok(emptyScopeSessionToken, "必须传入无团队/项目范围的本地 smoke Session Token");
assert.equal(new URL(baseUrl).hostname, "localhost", "统计浏览器 smoke 只能访问本地 Worker");

const csvSummaryFields = [
  "overdue_task_count",
  "due_soon_task_count",
  "overdue_1_3_days_count",
  "overdue_4_7_days_count",
  "overdue_8_14_days_count",
  "overdue_15_30_days_count",
  "overdue_31_plus_days_count",
  "stale_task_count",
  "blocked_under_1_day_count",
  "blocked_1_3_days_count",
  "blocked_4_7_days_count",
  "blocked_8_14_days_count",
  "blocked_15_plus_days_count",
  "blocked_state_event_mismatch_count",
  "created_task_count",
  "first_completed_task_count",
  "repeated_completed_task_count",
  "on_time_eligible_count",
  "on_time_completed_count",
  "on_time_completion_percent",
  "blocked_duration_ms",
];

function assertCsvSummaryMatchesJson(csvText, summary, scopeLabel) {
  const lines = csvText.replace(/^\uFEFF/, "").trimEnd().split(/\r?\n/);
  const headers = lines[0]?.split(",") ?? [];
  const summaryRow = lines
    .slice(1)
    .map((line) => line.split(","))
    .find((row) => row[7] === "summary");
  assert.ok(summaryRow, `${scopeLabel} CSV 必须包含 summary 行`);

  for (const field of csvSummaryFields) {
    const column = headers.indexOf(field);
    assert.notEqual(column, -1, `${scopeLabel} CSV 必须包含 ${field}`);
    const actual = summaryRow[column];
    if (field === "on_time_completion_percent") {
      if (summary[field] === null) {
        assert.equal(actual, "", `${scopeLabel} 无按时完成率样本时 CSV 必须留空`);
      } else {
        assert.ok(
          Number.isFinite(Number(actual))
            && Math.abs(Number(actual) - summary[field]) < 0.0051,
          `${scopeLabel} CSV 的 ${field} 必须与 JSON summary 在两位小数精度内一致`,
        );
      }
    } else {
      assert.equal(actual, String(summary[field]),
        `${scopeLabel} CSV 的 ${field} 必须与 JSON summary 一致`);
    }
  }
}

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
  const scopeAnalyticsRequests = [];
  page.on("pageerror", (error) => pageErrors.push(error.message));
  page.on("request", (request) => {
    const url = new URL(request.url());
    if (request.method() === "GET"
      && /^\/api\/(teams|projects)\/[^/]+\/analytics\/time$/.test(url.pathname)) {
      scopeAnalyticsRequests.push(url.href);
    }
  });
  const initialAnalyticsPromise = page.waitForResponse((response) => {
    const url = new URL(response.url());
    return url.pathname === "/api/analytics/personal/time"
      && url.searchParams.get("days") === "30"
      && url.searchParams.get("granularity") === "day"
      && response.request().method() === "GET";
  });
  const pageResponse = await page.goto(new URL("/reports", baseUrl).href, {
    waitUntil: "domcontentloaded",
  });
  assert.equal(pageResponse?.status(), 200, "统计分析页面必须正常打开");

  const initialAnalyticsResponse = await initialAnalyticsPromise;
  assert.equal(initialAnalyticsResponse.status(), 200, "个人时间统计 API 必须成功");
  const personalCsvResponse = await context.request.get(new URL(
    "/api/analytics/personal/time.csv?days=30&granularity=day",
    baseUrl,
  ).href);
  assert.equal(personalCsvResponse.status(), 200, "个人时间统计 CSV 必须成功");
  assert.match(personalCsvResponse.headers()["content-disposition"] || "", /personal-time-analytics/);
  const personalCsvText = await personalCsvResponse.text();
  assert.ok(personalCsvText.startsWith("\uFEFF"), "CSV 必须包含 UTF-8 BOM");
  assert.match(personalCsvText, /scope_type,scope_id,generated_at,window_start_date,window_end_date,window_span_days,granularity,row_type,bucket_start/);
  for (const field of [
    "due_soon_task_count",
    "overdue_1_3_days_count",
    "overdue_4_7_days_count",
    "overdue_8_14_days_count",
    "overdue_15_30_days_count",
    "overdue_31_plus_days_count",
    "stale_task_count",
    "blocked_under_1_day_count",
    "blocked_1_3_days_count",
    "blocked_4_7_days_count",
    "blocked_8_14_days_count",
    "blocked_15_plus_days_count",
    "blocked_state_event_mismatch_count",
    "blocked_reason",
    "blocked_reason_task_count",
  ]) {
    assert.ok(personalCsvText.includes(field), `CSV 必须导出风险统计字段 ${field}`);
  }
  assert.match(personalCsvText, /user,.*summary/);
  assert.match(personalCsvText, /user,.*trend/);
  const personalDownloadPromise = page.waitForEvent("download");
  await page.locator("#reports-personal-time-csv").click();
  const personalDownload = await personalDownloadPromise;
  assert.match(personalDownload.suggestedFilename(), /^personal-time-analytics-/);
  assert.equal(initialAnalyticsResponse.headers()["cache-control"], "no-store",
    "个人时间统计响应不得被共享缓存");
  const initialBody = await initialAnalyticsResponse.json();
  assert.equal(initialBody.ok, true);
  assert.equal(initialBody.error, null);
  assert.equal(initialBody.window.span_days, 30, "默认统计窗口必须包含最近 30 个上海自然日");
  assert.match(initialBody.window.start_date, /^\d{4}-\d{2}-\d{2}$/);
  assert.match(initialBody.window.end_date, /^\d{4}-\d{2}-\d{2}$/);
  assert.equal(initialBody.trend.length, 30, "每日趋势必须包含窗口内全部 30 个上海自然日");
  assert.ok(initialBody.trend.every((bucket) => bucket.granularity === "day"));
  assert.equal(initialBody.trend[0].bucket_start, initialBody.window.start_date);
  for (const field of [
    "overdue_task_count",
    "due_soon_task_count",
    "overdue_1_3_days_count",
    "overdue_4_7_days_count",
    "overdue_8_14_days_count",
    "overdue_15_30_days_count",
    "overdue_31_plus_days_count",
    "stale_task_count",
    "blocked_under_1_day_count",
    "blocked_1_3_days_count",
    "blocked_4_7_days_count",
    "blocked_8_14_days_count",
    "blocked_15_plus_days_count",
    "blocked_state_event_mismatch_count",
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
  assert.ok(Array.isArray(initialBody.blocked_reason_breakdown),
    "个人统计必须返回阻塞原因分布");
  assertCsvSummaryMatchesJson(personalCsvText, initialBody.summary, "个人");
  assert.ok(initialBody.blocked_reason_breakdown.every((item) =>
    typeof item.reason === "string" && Number.isSafeInteger(item.task_count) && item.task_count >= 0,
  ), "阻塞原因分布必须返回文本原因与非负任务数");

  const [teamsResponse, projectsResponse] = await Promise.all([
    context.request.get(new URL("/api/teams", baseUrl).href),
    context.request.get(new URL("/api/projects", baseUrl).href),
  ]);
  assert.equal(teamsResponse.status(), 200, "团队目录必须可用于报表范围选择");
  assert.equal(projectsResponse.status(), 200, "项目目录必须可用于报表范围选择");
  const teamsBody = await teamsResponse.json();
  const projectsBody = await projectsResponse.json();
  const teams = Array.isArray(teamsBody.teams) ? teamsBody.teams : [];
  const projects = Array.isArray(projectsBody.projects) ? projectsBody.projects : [];

  if (teams.length > 0) {
    const teamId = teams[0].id;
    await page.waitForFunction((count) =>
      document.querySelector("#reports-team-csv-scope")?.options.length >= count + 1,
    teams.length);
    assert.ok(
      scopeAnalyticsRequests.some((requestUrl) => {
        const url = new URL(requestUrl);
        return url.pathname === `/api/teams/${teamId}/analytics/time`
          && url.searchParams.get("days") === "30"
          && url.searchParams.get("granularity") === "day";
      }),
      "报表页面必须加载所选默认窗口的团队时间统计",
    );
    const csvResponse = await context.request.get(
      new URL(`/api/teams/${teamId}/analytics/time.csv?days=30&granularity=day`, baseUrl).href,
    );
    assert.equal(csvResponse.status(), 200, "团队时间统计 CSV 必须成功");
    const teamCsv = await csvResponse.text();
    assert.ok(teamCsv.startsWith("\uFEFF"));
    assert.match(teamCsv, /team,.*summary/);
    assert.match(teamCsv, /team,.*trend/);
    await page.locator("#reports-team-csv-scope").selectOption(String(teamId));
    const teamDownloadPromise = page.waitForEvent("download");
    await page.locator("#reports-team-time-csv").waitFor({ state: "visible" });
    assert.equal(await page.locator("#reports-team-time-csv").isEnabled(), true);
    await page.locator("#reports-team-time-csv").click();
    const teamDownload = await teamDownloadPromise;
    assert.match(teamDownload.suggestedFilename(), /^team-time-analytics-/);
    const response = await context.request.get(
      new URL(`/api/teams/${teamId}/analytics/time?days=30&granularity=day`, baseUrl).href,
    );
    assert.equal(response.status(), 200, "团队时间统计 API 必须成功");
    assert.equal(response.headers()["cache-control"], "no-store");
    const body = await response.json();
    assert.equal(body.ok, true);
    assert.equal(body.window.span_days, 30);
    assertCsvSummaryMatchesJson(teamCsv, body.summary, "团队");
    assert.ok(Number.isSafeInteger(body.summary.overdue_task_count));
    assert.ok(Number.isSafeInteger(body.summary.due_soon_task_count));
    assert.ok(Number.isSafeInteger(body.summary.overdue_31_plus_days_count));
    assert.ok(Number.isSafeInteger(body.summary.stale_task_count));
    assert.ok(Number.isSafeInteger(body.summary.blocked_under_1_day_count));
    assert.ok(Number.isSafeInteger(body.summary.blocked_15_plus_days_count));
    assert.ok(Number.isSafeInteger(body.summary.blocked_state_event_mismatch_count));
    assert.ok(Number.isSafeInteger(body.summary.blocked_duration_ms));
    assert.ok(Array.isArray(body.blocked_reason_breakdown));
    assert.ok(body.trend.length > 0 && body.trend.every((bucket) => bucket.granularity === "day"));
  }

  if (projects.length > 0) {
    const projectId = projects[0].id;
    await page.waitForFunction((count) =>
      document.querySelector("#reports-project-csv-scope")?.options.length >= count + 1,
    projects.length);
    assert.ok(
      scopeAnalyticsRequests.some((requestUrl) => {
        const url = new URL(requestUrl);
        return url.pathname === `/api/projects/${projectId}/analytics/time`
          && url.searchParams.get("days") === "30"
          && url.searchParams.get("granularity") === "day";
      }),
      "报表页面必须加载所选默认窗口的项目时间统计",
    );
    const csvResponse = await context.request.get(
      new URL(`/api/projects/${projectId}/analytics/time.csv?days=30&granularity=day`, baseUrl).href,
    );
    assert.equal(csvResponse.status(), 200, "项目时间统计 CSV 必须成功");
    const projectCsv = await csvResponse.text();
    assert.ok(projectCsv.startsWith("\uFEFF"));
    assert.match(projectCsv, /project,.*summary/);
    assert.match(projectCsv, /project,.*trend/);
    await page.locator("#reports-project-csv-scope").selectOption(String(projectId));
    const projectDownloadPromise = page.waitForEvent("download");
    await page.locator("#reports-project-time-csv").waitFor({ state: "visible" });
    assert.equal(await page.locator("#reports-project-time-csv").isEnabled(), true);
    await page.locator("#reports-project-time-csv").click();
    const projectDownload = await projectDownloadPromise;
    assert.match(projectDownload.suggestedFilename(), /^project-time-analytics-/);
    const response = await context.request.get(
      new URL(`/api/projects/${projectId}/analytics/time?days=30&granularity=day`, baseUrl).href,
    );
    assert.equal(response.status(), 200, "项目时间统计 API 必须成功");
    assert.equal(response.headers()["cache-control"], "no-store");
    const body = await response.json();
    assert.equal(body.ok, true);
    assert.equal(body.window.span_days, 30);
    assertCsvSummaryMatchesJson(projectCsv, body.summary, "项目");
    assert.ok(Number.isSafeInteger(body.summary.overdue_task_count));
    assert.ok(Number.isSafeInteger(body.summary.due_soon_task_count));
    assert.ok(Number.isSafeInteger(body.summary.overdue_31_plus_days_count));
    assert.ok(Number.isSafeInteger(body.summary.stale_task_count));
    assert.ok(Number.isSafeInteger(body.summary.blocked_under_1_day_count));
    assert.ok(Number.isSafeInteger(body.summary.blocked_15_plus_days_count));
    assert.ok(Number.isSafeInteger(body.summary.blocked_state_event_mismatch_count));
    assert.ok(Number.isSafeInteger(body.summary.blocked_duration_ms));
    assert.ok(Array.isArray(body.blocked_reason_breakdown));
    assert.ok(body.trend.length > 0 && body.trend.every((bucket) => bucket.granularity === "day"));
  }

  const periodSelect = page.locator("#reports-personal-window");
  await periodSelect.waitFor({ state: "visible" });
  assert.deepEqual(await periodSelect.locator("option").evaluateAll(
    (options) => options.map((option) => option.value),
  ), ["7", "30", "90"], "UI 仅提供 7/30/90 个上海自然日快捷窗口");
  await page.locator("#reports-personal-time-summary .metric-card").nth(19)
    .waitFor({ state: "visible" });
  const metricLabels = await page.locator("#reports-personal-time-summary .metric-label")
    .allTextContents();
  assert.deepEqual(metricLabels, [
    "当前逾期",
    "未来 3 天内到期（含今天）",
    "逾期 1–3 天",
    "逾期 4–7 天",
    "逾期 8–14 天",
    "逾期 15–30 天",
    "逾期 31 天及以上",
    "超过 7 天未更新",
    "阻塞不足 1 天",
    "阻塞 1–3 天",
    "阻塞 4–7 天",
    "阻塞 8–14 天",
    "阻塞 15 天及以上",
    "阻塞状态事件异常",
    "窗口新增任务",
    "首次完成",
    "重复完成",
    "按时完成率",
    "按时完成样本",
    "累计阻塞时长",
  ]);
  assert.match(
    await page.locator("#reports-personal-time-trend").textContent(),
    /当前阻塞原因/,
    "个人报表必须显示当前阻塞原因分布",
  );

  const reportScopeIds = {
    team: teams[0]?.id ?? null,
    project: projects[0]?.id ?? null,
  };
  function waitForScopeTimeAnalytics(scope, scopeId, days, granularity) {
    if (scopeId == null) return Promise.resolve(null);
    return page.waitForResponse((response) => {
      const url = new URL(response.url());
      return url.pathname === `/api/${scope}/${scopeId}/analytics/time`
        && url.searchParams.get("days") === String(days)
        && url.searchParams.get("granularity") === granularity
        && response.request().method() === "GET";
    }).then(async (response) => {
      assert.equal(response.status(), 200, `${scope} 时间统计 ${days} 天/${granularity} 必须成功`);
      const body = await response.json();
      assert.equal(body.ok, true);
      assert.equal(body.window.span_days, days);
      assert.ok(body.trend.length > 0);
      assert.ok(body.trend.every((bucket) => bucket.granularity === granularity));
      return body;
    });
  }

  const sevenDayAnalyticsPromise = page.waitForResponse((response) => {
    const url = new URL(response.url());
    return url.pathname === "/api/analytics/personal/time"
      && url.searchParams.get("days") === "7"
      && url.searchParams.get("granularity") === "day"
      && response.request().method() === "GET";
  });
  const sevenDayTeamPromise = waitForScopeTimeAnalytics("teams", reportScopeIds.team, 7, "day");
  const sevenDayProjectPromise = waitForScopeTimeAnalytics("projects", reportScopeIds.project, 7, "day");
  await periodSelect.selectOption("7");
  const [sevenDayResponse, sevenDayTeam, sevenDayProject] = await Promise.all([
    sevenDayAnalyticsPromise, sevenDayTeamPromise, sevenDayProjectPromise,
  ]);
  assert.equal(sevenDayResponse.status(), 200, "切换 7 天窗口必须成功");
  const sevenDayBody = await sevenDayResponse.json();
  assert.equal(sevenDayBody.window.span_days, 7, "切换后 API 必须返回 7 天窗口");
  await page.waitForFunction(() =>
    document.querySelector("#reports-personal-time-window")?.textContent?.includes("7 个上海自然日"),
  );
  if (sevenDayTeam) assert.equal(sevenDayTeam.window.span_days, 7);
  if (sevenDayProject) assert.equal(sevenDayProject.window.span_days, 7);

  const granularitySelect = page.locator("#reports-trend-granularity");
  assert.deepEqual(await granularitySelect.locator("option").evaluateAll(
    (options) => options.map((option) => option.value),
  ), ["day", "week", "month"], "趋势粒度必须提供日/周/月");
  const weeklyAnalyticsPromise = page.waitForResponse((response) => {
    const url = new URL(response.url());
    return url.pathname === "/api/analytics/personal/time"
      && url.searchParams.get("days") === "7"
      && url.searchParams.get("granularity") === "week"
      && response.request().method() === "GET";
  });
  const weeklyTeamPromise = waitForScopeTimeAnalytics("teams", reportScopeIds.team, 7, "week");
  const weeklyProjectPromise = waitForScopeTimeAnalytics("projects", reportScopeIds.project, 7, "week");
  await granularitySelect.selectOption("week");
  const [weeklyResponse, weeklyTeam, weeklyProject] = await Promise.all([
    weeklyAnalyticsPromise, weeklyTeamPromise, weeklyProjectPromise,
  ]);
  assert.equal(weeklyResponse.status(), 200, "周趋势 API 必须成功");
  const weeklyBody = await weeklyResponse.json();
  assert.ok(weeklyBody.trend.length > 0);
  assert.ok(weeklyBody.trend.every((bucket) => bucket.granularity === "week"));
  assert.ok(weeklyBody.trend.every((bucket) =>
    new Date(`${bucket.bucket_start}T00:00:00Z`).getUTCDay() === 1,
  ), "周趋势必须以周一作为桶起始日");
  if (weeklyTeam) assert.equal(weeklyTeam.window.span_days, 7);
  if (weeklyProject) assert.equal(weeklyProject.window.span_days, 7);

  const monthlyAnalyticsPromise = page.waitForResponse((response) => {
    const url = new URL(response.url());
    return url.pathname === "/api/analytics/personal/time"
      && url.searchParams.get("days") === "7"
      && url.searchParams.get("granularity") === "month"
      && response.request().method() === "GET";
  });
  const monthlyTeamPromise = waitForScopeTimeAnalytics("teams", reportScopeIds.team, 7, "month");
  const monthlyProjectPromise = waitForScopeTimeAnalytics("projects", reportScopeIds.project, 7, "month");
  await granularitySelect.selectOption("month");
  const [monthlyResponse, monthlyTeam, monthlyProject] = await Promise.all([
    monthlyAnalyticsPromise, monthlyTeamPromise, monthlyProjectPromise,
  ]);
  assert.equal(monthlyResponse.status(), 200, "月趋势 API 必须成功");
  const monthlyBody = await monthlyResponse.json();
  assert.ok(monthlyBody.trend.length > 0);
  assert.ok(monthlyBody.trend.every((bucket) => bucket.granularity === "month"));
  assert.ok(monthlyBody.trend.every((bucket) => bucket.bucket_start.endsWith("-01")),
    "月趋势必须使用自然月第一天作为桶起始日");
  if (monthlyTeam) assert.equal(monthlyTeam.window.span_days, 7);
  if (monthlyProject) assert.equal(monthlyProject.window.span_days, 7);
  if (reportScopeIds.team != null) {
    await page.waitForFunction(() =>
      document.querySelector("#reports-team-summary")?.textContent?.includes("时间窗口："),
    );
  }
  if (reportScopeIds.project != null) {
    await page.waitForFunction(() =>
      document.querySelector("#reports-project-summary")?.textContent?.includes("时间窗口："),
    );
  }

  // 单个 Team 时间统计 API 失败时，页面应保留其他成功维度和团队工作量摘要。
  if (reportScopeIds.team != null) {
    const failedTeamTimePath = `/api/teams/${reportScopeIds.team}/analytics/time`;
    const isFailedTeamTimeRequest = (url) => url.pathname === failedTeamTimePath;
    await page.route(isFailedTeamTimeRequest, async (route) => {
      await route.fulfill({
        status: 503,
        contentType: "application/json",
        body: JSON.stringify({ ok: false, error: "analytics_unavailable" }),
      });
    });
    const failedTeamTimeResponsePromise = page.waitForResponse((response) =>
      new URL(response.url()).pathname === failedTeamTimePath
        && response.request().method() === "GET");
    await page.reload({ waitUntil: "domcontentloaded" });
    const failedTeamTimeResponse = await failedTeamTimeResponsePromise;
    assert.equal(failedTeamTimeResponse.status(), 503,
      "故障注入必须只影响指定团队的时间统计 API");
    await page.getByText("部分统计数据加载失败；已保留成功加载的统计维度，可刷新重试。")
      .waitFor({ state: "visible" });
    const failedTeamCard = page.locator("#reports-team-summary .directory-card").first();
    await failedTeamCard.waitFor({ state: "visible" });
    await failedTeamCard.getByText("团队时间统计暂时不可用；成员工作量仍可查看。")
      .waitFor({ state: "visible" });
    assert.match(await failedTeamCard.textContent(), /未完成任务/,
      "团队时间统计失败不得清除仍成功的成员工作量摘要");
    assert.ok(await page.locator("#reports-personal-summary .metric-card").count() > 0,
      "团队时间统计失败不得清除个人状态统计");
    assert.ok(await page.locator("#reports-personal-time-summary .metric-card").count() > 0,
      "团队时间统计失败不得清除个人时间统计");
    await page.unroute(isFailedTeamTimeRequest);
  }

  // 反向故障注入：成员工作量/项目进度失败时，独立成功的时间统计仍必须展示。
  if (reportScopeIds.team != null && reportScopeIds.project != null) {
    const failedTeamWorkloadPath = `/api/teams/${reportScopeIds.team}/analytics/workload`;
    const failedProjectProgressPath = `/api/projects/${reportScopeIds.project}/analytics/progress`;
    const isFailedTeamWorkloadRequest = (url) => url.pathname === failedTeamWorkloadPath;
    const isFailedProjectProgressRequest = (url) => url.pathname === failedProjectProgressPath;
    const failWithUnavailable = async (route) => {
      await route.fulfill({
        status: 503,
        contentType: "application/json",
        body: JSON.stringify({ ok: false, error: "analytics_unavailable" }),
      });
    };
    await page.route(isFailedTeamWorkloadRequest, failWithUnavailable);
    await page.route(isFailedProjectProgressRequest, failWithUnavailable);
    const failedWorkloadPromise = page.waitForResponse((response) =>
      new URL(response.url()).pathname === failedTeamWorkloadPath);
    const failedProgressPromise = page.waitForResponse((response) =>
      new URL(response.url()).pathname === failedProjectProgressPath);
    await page.reload({ waitUntil: "domcontentloaded" });
    const [failedWorkloadResponse, failedProgressResponse] = await Promise.all([
      failedWorkloadPromise,
      failedProgressPromise,
    ]);
    assert.equal(failedWorkloadResponse.status(), 503);
    assert.equal(failedProgressResponse.status(), 503);
    await page.getByText("部分统计数据加载失败；已保留成功加载的统计维度，可刷新重试。")
      .waitFor({ state: "visible" });
    const teamCard = page.locator("#reports-team-summary .directory-card").first();
    await teamCard.getByText("团队成员工作量暂时不可用；时间统计仍可查看。")
      .waitFor({ state: "visible" });
    assert.match(await teamCard.textContent(), /团队时间指标/,
      "团队工作量失败时仍须展示成功的团队时间统计");
    const projectCard = page.locator("#reports-project-summary .directory-card").first();
    await projectCard.getByText("项目进度统计暂时不可用；项目时间统计仍可查看。")
      .waitFor({ state: "visible" });
    assert.match(await projectCard.textContent(), /项目时间指标/,
      "项目进度失败时仍须展示成功的项目时间统计");
    await page.unroute(isFailedTeamWorkloadRequest);
    await page.unroute(isFailedProjectProgressRequest);
  }

  // 防御性兼容：成功响应的可选 summary 缺失时，不应被误报为服务失败；同一项目时间统计仍须展示。
  if (reportScopeIds.project != null) {
    const emptyProjectProgressPath = `/api/projects/${reportScopeIds.project}/analytics/progress`;
    const isEmptyProjectProgressRequest = (url) => url.pathname === emptyProjectProgressPath;
    await page.route(isEmptyProjectProgressRequest, async (route) => {
      const response = await route.fetch();
      assert.equal(response.status(), 200, "空状态故障注入的基础项目统计请求必须成功");
      const body = await response.json();
      assert.equal(body.ok, true, "项目进度 API 应返回成功响应");
      assert.ok(Object.hasOwn(body, "summary"), "项目进度响应必须包含顶层 summary 字段");
      body.summary = null;
      await route.fulfill({ response, body: JSON.stringify(body) });
    });
    const emptyProjectProgressPromise = page.waitForResponse((response) =>
      new URL(response.url()).pathname === emptyProjectProgressPath);
    await page.reload({ waitUntil: "domcontentloaded" });
    const emptyProjectProgressResponse = await emptyProjectProgressPromise;
    assert.equal(emptyProjectProgressResponse.status(), 200);
    const emptyProjectCard = page.locator("#reports-project-summary .directory-card").first();
    await emptyProjectCard.getByText("当前项目暂无可用任务统计。").waitFor({ state: "visible" });
    assert.match(await emptyProjectCard.textContent(), /项目时间指标/,
      "项目进度为空时仍须展示独立成功的项目时间统计");
    await page.getByText("个人状态与时间统计、团队工作量和项目进度已更新。")
      .waitFor({ state: "visible" });
    await page.unroute(isEmptyProjectProgressRequest);
  }

  const invalidGranularityResponse = await context.request.get(
    new URL("/api/analytics/personal/time?days=7&granularity=quarter", baseUrl).href,
  );
  assert.equal(invalidGranularityResponse.status(), 400,
    "未知趋势粒度必须返回 400，而不是静默降级");
  assert.deepEqual(pageErrors, [], "统计页面不应产生未处理的 JavaScript 异常");

  await context.close();

  // 无 Team/Project Scope 的普通成员应保留个人统计，并显示明确空状态，不发起任何 Scope 统计请求。
  const emptyContext = await browser.newContext();
  const emptyPage = await emptyContext.newPage();
  const emptyCdp = await emptyContext.newCDPSession(emptyPage);
  const emptyCookie = await emptyCdp.send("Network.setCookie", {
    name: "__Host-session",
    value: emptyScopeSessionToken,
    url: baseUrl,
    httpOnly: true,
    secure: true,
    sameSite: "Lax",
  });
  await emptyCdp.detach();
  assert.equal(emptyCookie.success, true, "Chromium 必须接受无 Scope 用户 Session Cookie");
  const emptyPageErrors = [];
  const emptyScopeRequests = [];
  emptyPage.on("pageerror", (error) => emptyPageErrors.push(error.message));
  emptyPage.on("request", (request) => {
    const url = new URL(request.url());
    if (request.method() === "GET"
      && /^\/api\/(teams|projects)\/[^/]+\/analytics\/(time|workload|progress)$/.test(url.pathname)) {
      emptyScopeRequests.push(url.pathname);
    }
  });
  const emptyPersonalPromise = emptyPage.waitForResponse((response) =>
    new URL(response.url()).pathname === "/api/analytics/personal"
      && response.request().method() === "GET");
  const emptyTimePromise = emptyPage.waitForResponse((response) => {
    const url = new URL(response.url());
    return url.pathname === "/api/analytics/personal/time"
      && url.searchParams.get("days") === "30"
      && url.searchParams.get("granularity") === "day";
  });
  const emptyTeamsPromise = emptyPage.waitForResponse((response) =>
    new URL(response.url()).pathname === "/api/teams");
  const emptyProjectsPromise = emptyPage.waitForResponse((response) =>
    new URL(response.url()).pathname === "/api/projects");
  const emptyPageResponse = await emptyPage.goto(new URL("/reports", baseUrl).href, {
    waitUntil: "domcontentloaded",
  });
  assert.equal(emptyPageResponse?.status(), 200, "无 Scope 用户也应能打开个人报表页");
  const [emptyPersonalResponse, emptyTimeResponse, emptyTeamsResponse, emptyProjectsResponse] =
    await Promise.all([emptyPersonalPromise, emptyTimePromise, emptyTeamsPromise, emptyProjectsPromise]);
  for (const response of [emptyPersonalResponse, emptyTimeResponse, emptyTeamsResponse, emptyProjectsResponse]) {
    assert.equal(response.status(), 200, "无 Scope 用户的个人统计和 Scope 列表请求必须成功");
  }
  const [emptyPersonalBody, emptyTimeBody, emptyTeamsBody, emptyProjectsBody] = await Promise.all([
    emptyPersonalResponse.json(), emptyTimeResponse.json(), emptyTeamsResponse.json(), emptyProjectsResponse.json(),
  ]);
  assert.equal(emptyPersonalBody.ok, true);
  assert.equal(emptyPersonalBody.summary.total_task_count, 0);
  assert.equal(emptyTimeBody.ok, true);
  assert.equal(emptyTimeBody.window.span_days, 30);
  assert.deepEqual(emptyTeamsBody.teams, [], "无 Team Scope 用户不得看到团队");
  assert.deepEqual(emptyProjectsBody.projects, [], "无 Project Scope 用户不得看到项目");
  await emptyPage.getByText("当前账号没有可访问的团队。").waitFor({ state: "visible" });
  await emptyPage.getByText("当前账号没有可访问的项目。").waitFor({ state: "visible" });
  await emptyPage.getByText("个人状态与时间统计、团队工作量和项目进度已更新。").waitFor({ state: "visible" });
  assert.deepEqual(emptyScopeRequests, [], "无 Scope 用户不得触发任何团队/项目统计请求");

  // 即使用户手工构造 URL，也不能读取无权访问的团队/项目 JSON 或 CSV。
  async function assertForbiddenScopeExport(pathname) {
    const response = await emptyPage.request.get(new URL(pathname, baseUrl).href);
    assert.equal(response.status(), 403, `${pathname} 必须拒绝无 Scope 用户`);
    const body = await response.json();
    assert.equal(body.ok, false);
    assert.equal(body.error, "permission_denied");
    assert.equal(response.headers()["content-disposition"], undefined,
      "被拒绝的 CSV 请求不得返回可下载文件");
  }
  await Promise.all([
    assertForbiddenScopeExport("/api/teams/910000201/analytics/time?days=30&granularity=day"),
    assertForbiddenScopeExport("/api/projects/910000203/analytics/time?days=30&granularity=day"),
    assertForbiddenScopeExport("/api/teams/910000201/analytics/time.csv?days=30&granularity=day"),
    assertForbiddenScopeExport("/api/projects/910000203/analytics/time.csv?days=30&granularity=day"),
  ]);
  assert.deepEqual(emptyPageErrors, [], "无 Scope 用户统计页面不应产生未处理异常");
  await emptyContext.close();

  console.log("Personal/team/project time analytics scope and empty-state browser smoke passed.");
} finally {
  await browser.close();
}
