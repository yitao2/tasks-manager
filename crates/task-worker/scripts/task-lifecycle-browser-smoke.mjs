import assert from "node:assert/strict";
import { chromium } from "playwright";

const [
  baseUrl,
  adminSessionToken,
  memberSessionToken,
  managerSessionToken,
  teamIdText,
  assigneeIdText,
  managerIdText,
  supervisorSessionToken,
  leaderSessionToken,
  leafMemberSessionToken,
  supervisorIdText,
  leaderIdText,
  leafMemberIdText,
  supervisorGrantTargetIdText,
  leaderGrantTargetIdText,
] = process.argv.slice(2);
assert.ok(baseUrl, "必须传入本地 Wrangler Worker URL");
assert.ok(adminSessionToken, "必须传入本地合成管理员 Session Token");
assert.ok(memberSessionToken, "必须传入本地合成成员 Session Token");
assert.ok(managerSessionToken, "必须传入本地合成团队经理 Session Token");
assert.ok(supervisorSessionToken, "必须传入本地合成团队主管 Session Token");
assert.ok(leaderSessionToken, "必须传入本地合成团队组长 Session Token");
assert.ok(leafMemberSessionToken, "必须传入本地合成末级成员 Session Token");
const teamId = Number(teamIdText);
const assigneeId = Number(assigneeIdText);
const managerId = Number(managerIdText);
const supervisorId = Number(supervisorIdText);
const leaderId = Number(leaderIdText);
const leafMemberId = Number(leafMemberIdText);
const supervisorGrantTargetId = Number(supervisorGrantTargetIdText);
const leaderGrantTargetId = Number(leaderGrantTargetIdText);
assert.ok(Number.isSafeInteger(teamId) && teamId > 0, "Team ID 必须为正整数");
assert.ok(Number.isSafeInteger(assigneeId) && assigneeId > 0, "负责人 ID 必须为正整数");
assert.ok(Number.isSafeInteger(managerId) && managerId > 0, "团队经理 ID 必须为正整数");
assert.ok(Number.isSafeInteger(supervisorId) && supervisorId > 0, "团队主管 ID 必须为正整数");
assert.ok(Number.isSafeInteger(leaderId) && leaderId > 0, "团队组长 ID 必须为正整数");
assert.ok(Number.isSafeInteger(leafMemberId) && leafMemberId > 0, "末级成员 ID 必须为正整数");
assert.ok(Number.isSafeInteger(supervisorGrantTargetId) && supervisorGrantTargetId > 0, "主管角色授予目标 ID 必须为正整数");
assert.ok(Number.isSafeInteger(leaderGrantTargetId) && leaderGrantTargetId > 0, "组长角色授予目标 ID 必须为正整数");
assert.equal(new URL(baseUrl).hostname, "localhost", "任务生命周期浏览器 smoke 只能访问本地 Worker");

const browser = await chromium.launch({
  headless: true,
  args: ["--host-resolver-rules=MAP localhost 127.0.0.1"],
});

async function installSession(context, token) {
  const page = await context.newPage();
  const cdp = await context.newCDPSession(page);
  const cookie = await cdp.send("Network.setCookie", {
    name: "__Host-session",
    value: token,
    url: baseUrl,
    httpOnly: true,
    secure: true,
    sameSite: "Lax",
  });
  await cdp.detach();
  assert.equal(cookie.success, true, "Chromium 必须接受本地合成 Session Cookie");
  return page;
}

async function waitForSummaryText(page, expected) {
  await page.waitForFunction((text) => {
    const summary = document.querySelector("#task-detail-summary")?.innerText ?? "";
    const message = document.querySelector("#task-detail-message")?.textContent ?? "";
    return summary.includes(text)
      && message.includes("任务详情和历史记录已按当前用户权限加载。");
  }, expected);
}

async function submitStatus(page, targetStatus, expectedLabel, reason = "") {
  const form = page.locator("#task-status-form form");
  await form.waitFor({ state: "visible" });
  const select = form.locator('select[name="target_status"]');
  const options = await select.locator("option").evaluateAll((items) =>
    items.map((item) => ({ value: item.value, disabled: item.disabled })),
  );
  assert.ok(
    options.some((item) => item.value === targetStatus && !item.disabled),
    `当前任务状态不应提供可用流转：${targetStatus}; options=${JSON.stringify(options)}`,
  );
  await select.selectOption(targetStatus);
  if (reason) await form.locator('textarea[name="reason"]').fill(reason);
  const responsePromise = page.waitForResponse((response) =>
    new URL(response.url()).pathname === "/api/tasks/status"
    && response.request().method() === "POST",
  );
  await form.locator('button[type="submit"]').click();
  const response = await responsePromise;
  assert.equal(response.status(), 200, `任务状态变更 ${targetStatus} 必须成功`);
  await waitForSummaryText(page, expectedLabel);
}

async function submitProgress(page, progress, content, blocker = "", nextStep = "") {
  const form = page.locator("#task-progress-form form");
  await form.waitFor({ state: "visible" });
  await form.locator('input[name="progress"]').fill(String(progress));
  await form.locator('textarea[name="content"]').fill(content);
  await form.locator('textarea[name="blocker"]').fill(blocker);
  await form.locator('textarea[name="next_step"]').fill(nextStep);
  const responsePromise = page.waitForResponse((response) =>
    new URL(response.url()).pathname === "/api/tasks/progress"
    && response.request().method() === "POST",
  );
  await form.locator('button[type="submit"]').click();
  const response = await responsePromise;
  assert.equal(response.status(), 200, `进度 ${progress}% 必须成功保存`);
  await waitForSummaryText(page, `${progress}%`);
}

async function assertHierarchicalAssignment(page, roleLabel, creatorId, assigneeId, recipientPage) {
  const home = await page.goto(new URL("/my-tasks", baseUrl).href, {
    waitUntil: "domcontentloaded",
  });
  assert.equal(home?.status(), 200, `${roleLabel} 我的任务页面必须正常返回`);
  const form = page.locator(".task-create-panel form");
  await form.waitFor({ state: "visible" });
  const teamSelect = form.locator('select[name="team_id"]');
  await teamSelect.locator(`option[value="${teamId}"]`).waitFor({ state: "attached" });
  await teamSelect.selectOption(String(teamId));
  const assigneeSelect = form.locator('select[name="assignee_id"]');
  await assigneeSelect.locator(`option[value="${assigneeId}"]`).waitFor({ state: "attached" });
  await assigneeSelect.selectOption(String(assigneeId));
  const title = `${roleLabel}逐级分配任务 ${Date.now()}`;
  await form.locator('input[name="title"]').fill(title);
  await form.locator('textarea[name="description"]').fill(`${roleLabel} 只能在同一 Team Scope 内向有效成员分配任务。`);
  await form.locator('select[name="priority"]').selectOption("normal");
  const responsePromise = page.waitForResponse((response) =>
    new URL(response.url()).pathname === "/api/tasks"
    && response.request().method() === "POST",
  );
  await form.getByRole("button", { name: "创建任务" }).click();
  const response = await responsePromise;
  assert.equal(response.status(), 201, `${roleLabel} 应能向同一 Team Scope 内有效成员分配任务`);
  const body = await response.json();
  assert.equal(body.ok, true);
  assert.equal(body.task?.source, "manager_assigned");
  assert.equal(Number(body.task?.creator_id), creatorId);
  assert.equal(Number(body.task?.assignee_id), assigneeId);
  assert.equal(Number(body.task?.team_id), teamId);
  const taskId = Number(body.task?.id);
  assert.ok(Number.isSafeInteger(taskId) && taskId > 0);

  const detailResponse = await recipientPage.request.get(new URL(`/api/tasks/${taskId}`, baseUrl).href);
  assert.equal(detailResponse.status(), 200, `${roleLabel} 分配的任务必须可由负责人读取`);
  const detail = await detailResponse.json();
  assert.equal(Number(detail.task?.assignee_id), assigneeId);
  assert.equal(detail.task?.requires_review, true, `${roleLabel} 分配任务必须遵循默认验收策略`);

  const notificationsResponse = await recipientPage.request.get(new URL("/api/notifications?limit=100", baseUrl).href);
  assert.equal(notificationsResponse.status(), 200);
  const notifications = await notificationsResponse.json();
  assert.deepEqual(
    notifications.notifications
      .filter((notification) => Number(notification.task_id) === taskId)
      .map((notification) => notification.notification_type),
    ["task_assigned"],
    `${roleLabel} 分配任务必须只向负责人发送 task_assigned 通知`,
  );
}

async function requestRoleGrant(page, payload) {
  return page.evaluate(async (request) => {
    const response = await fetch("/api/roles/grant", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(request),
    });
    return { status: response.status, body: await response.json() };
  }, payload);
}

try {
  const adminContext = await browser.newContext();
  const memberContext = await browser.newContext();
  const managerContext = await browser.newContext();
  const supervisorContext = await browser.newContext();
  const leaderContext = await browser.newContext();
  const leafMemberContext = await browser.newContext();
  const adminPage = await installSession(adminContext, adminSessionToken);
  const memberPage = await installSession(memberContext, memberSessionToken);
  const managerPage = await installSession(managerContext, managerSessionToken);
  const supervisorPage = await installSession(supervisorContext, supervisorSessionToken);
  const leaderPage = await installSession(leaderContext, leaderSessionToken);
  const leafMemberPage = await installSession(leafMemberContext, leafMemberSessionToken);

  // 逐级角色授予使用各级管理者自己的 Session，直接验证应用授权与 D1 Repository Guard。
  await supervisorPage.goto(new URL("/my-tasks", baseUrl).href, { waitUntil: "domcontentloaded" });
  await leaderPage.goto(new URL("/my-tasks", baseUrl).href, { waitUntil: "domcontentloaded" });

  const supervisorGrant = await requestRoleGrant(supervisorPage, {
    target_user_id: supervisorGrantTargetId,
    role_key: "team_leader",
    scope_type: "team",
    scope_id: teamId,
  });
  assert.equal(supervisorGrant.status, 200, "主管必须能向直属下级授予 team_leader");
  assert.deepEqual(supervisorGrant.body, { ok: true, error: null });

  const supervisorSkipLevelGrant = await requestRoleGrant(supervisorPage, {
    target_user_id: leafMemberId,
    role_key: "team_leader",
    scope_type: "team",
    scope_id: teamId,
  });
  assert.equal(supervisorSkipLevelGrant.status, 409,
    "主管不能越过组长向末级成员授予 team_leader");
  assert.equal(supervisorSkipLevelGrant.body.error, "role_assignment_conflict",
    "主管越级目标必须由 D1 Repository Guard 拒绝");

  const supervisorEscalationGrant = await requestRoleGrant(supervisorPage, {
    target_user_id: supervisorGrantTargetId,
    role_key: "team_supervisor",
    scope_type: "team",
    scope_id: teamId,
  });
  assert.equal(supervisorEscalationGrant.status, 403, "主管不能授予同级 team_supervisor");
  assert.equal(supervisorEscalationGrant.body.error, "permission_denied");

  const leaderGrant = await requestRoleGrant(leaderPage, {
    target_user_id: leaderGrantTargetId,
    role_key: "team_member",
    scope_type: "team",
    scope_id: teamId,
  });
  assert.equal(leaderGrant.status, 200, "组长必须能向直属下级授予 team_member");
  assert.deepEqual(leaderGrant.body, { ok: true, error: null });

  const leaderNonDirectGrant = await requestRoleGrant(leaderPage, {
    target_user_id: supervisorGrantTargetId,
    role_key: "team_member",
    scope_type: "team",
    scope_id: teamId,
  });
  assert.equal(leaderNonDirectGrant.status, 409, "组长不能向非直属用户授予 team_member");
  assert.equal(leaderNonDirectGrant.body.error, "role_assignment_conflict",
    "组长非直属目标必须由 D1 Repository Guard 拒绝");

  const leaderEscalationGrant = await requestRoleGrant(leaderPage, {
    target_user_id: leaderGrantTargetId,
    role_key: "team_leader",
    scope_type: "team",
    scope_id: teamId,
  });
  assert.equal(leaderEscalationGrant.status, 403, "组长不能向直属下级授予 team_leader");
  assert.equal(leaderEscalationGrant.body.error, "permission_denied");

  // 管理员通过正式创建表单给有效团队成员分配任务；该路径应自动要求验收。
  const adminHome = await adminPage.goto(new URL("/my-tasks", baseUrl).href, {
    waitUntil: "domcontentloaded",
  });
  assert.equal(adminHome?.status(), 200, "管理员我的任务页面必须正常返回");
  const createForm = adminPage.locator(".task-create-panel form");
  await createForm.waitFor({ state: "visible" });
  const teamSelect = createForm.locator('select[name="team_id"]');
  await teamSelect.locator(`option[value="${teamId}"]`).waitFor({ state: "attached" });
  await teamSelect.selectOption(String(teamId));
  const assigneeSelect = createForm.locator('select[name="assignee_id"]');
  await assigneeSelect.locator(`option[value="${assigneeId}"]`).waitFor({ state: "attached" });

  const title = `M5 浏览器任务生命周期 ${Date.now()}`;
  await assigneeSelect.selectOption(String(assigneeId));
  await createForm.locator('input[name="title"]').fill(title);
  await createForm.locator('textarea[name="description"]').fill("仅用于本地合成 Session 的任务 UI 生命周期验收。");
  await createForm.locator('select[name="priority"]').selectOption("high");

  const createResponsePromise = adminPage.waitForResponse((response) =>
    new URL(response.url()).pathname === "/api/tasks"
    && response.request().method() === "POST",
  );
  await createForm.getByRole("button", { name: "创建任务" }).click();
  const createResponse = await createResponsePromise;
  assert.equal(createResponse.status(), 201, "管理员分配任务必须返回 201");
  const createBody = await createResponse.json();
  assert.equal(createBody.ok, true);
  assert.equal(createBody.task?.source, "manager_assigned");
  assert.equal(Number(createBody.task?.assignee_id), assigneeId);
  const taskId = Number(createBody.task?.id);
  assert.ok(Number.isSafeInteger(taskId) && taskId > 0, "创建响应必须包含任务 ID");

  // 使用真实 team_manager Scope 角色执行同一分配表单，确认不是只有系统管理员能分配任务。
  const managerHome = await managerPage.goto(new URL("/my-tasks", baseUrl).href, {
    waitUntil: "domcontentloaded",
  });
  assert.equal(managerHome?.status(), 200, "团队经理我的任务页面必须正常返回");
  const managerCreateForm = managerPage.locator(".task-create-panel form");
  await managerCreateForm.waitFor({ state: "visible" });
  const managerTeamSelect = managerCreateForm.locator('select[name="team_id"]');
  await managerTeamSelect.locator(`option[value="${teamId}"]`).waitFor({ state: "attached" });
  await managerTeamSelect.selectOption(String(teamId));
  const managerAssigneeSelect = managerCreateForm.locator('select[name="assignee_id"]');
  await managerAssigneeSelect.locator(`option[value="${assigneeId}"]`).waitFor({ state: "attached" });
  await managerAssigneeSelect.selectOption(String(assigneeId));
  const managerAssignedTitle = `团队经理分配任务 ${Date.now()}`;
  await managerCreateForm.locator('input[name="title"]').fill(managerAssignedTitle);
  await managerCreateForm.locator('textarea[name="description"]').fill("团队经理通过 Team Scope task:create/task:assign 创建的合成验收任务。");
  await managerCreateForm.locator('select[name="priority"]').selectOption("normal");
  const managerCreateResponsePromise = managerPage.waitForResponse((response) =>
    new URL(response.url()).pathname === "/api/tasks"
    && response.request().method() === "POST",
  );
  await managerCreateForm.getByRole("button", { name: "创建任务" }).click();
  const managerCreateResponse = await managerCreateResponsePromise;
  assert.equal(managerCreateResponse.status(), 201, "team_manager 应能在授权 Team 内分配任务");
  const managerCreateBody = await managerCreateResponse.json();
  assert.equal(managerCreateBody.ok, true);
  assert.equal(managerCreateBody.task?.source, "manager_assigned");
  assert.equal(Number(managerCreateBody.task?.creator_id), managerId);
  assert.equal(Number(managerCreateBody.task?.assignee_id), assigneeId);
  assert.equal(Number(managerCreateBody.task?.team_id), teamId);
  const managerAssignedTaskId = Number(managerCreateBody.task?.id);
  assert.ok(Number.isSafeInteger(managerAssignedTaskId) && managerAssignedTaskId > 0);
  const managerAssignedTaskResponse = await memberPage.request.get(
    new URL(`/api/tasks/${managerAssignedTaskId}`, baseUrl).href,
  );
  assert.equal(managerAssignedTaskResponse.status(), 200,
    "团队经理分配的团队成员任务必须可由负责人读取");
  const managerAssignedTaskBody = await managerAssignedTaskResponse.json();
  assert.equal(Number(managerAssignedTaskBody.task?.assignee_id), assigneeId);
  assert.equal(managerAssignedTaskBody.task?.requires_review, true,
    "团队经理分配的任务必须遵循默认验收策略");

  const managerAssignedNotificationsResponse = await memberPage.request.get(
    new URL("/api/notifications?limit=100", baseUrl).href,
  );
  assert.equal(managerAssignedNotificationsResponse.status(), 200);
  const managerAssignedNotificationsBody = await managerAssignedNotificationsResponse.json();
  assert.deepEqual(
    managerAssignedNotificationsBody.notifications
      .filter((notification) => notification.task_id === managerAssignedTaskId)
      .map((notification) => notification.notification_type),
    ["task_assigned"],
    "团队经理分配任务必须向负责人发送 task_assigned 通知",
  );

  // 验证团队经理、主管和组长在同一 Team Scope 内分别向有效成员分配任务；汇报关系由账号创建与授权规则单独约束。
  await assertHierarchicalAssignment(supervisorPage, "团队主管", supervisorId, leaderId, leaderPage);
  await assertHierarchicalAssignment(leaderPage, "团队组长", leaderId, leafMemberId, leafMemberPage);

  await adminPage.locator(".task-create-panel").getByText(/已创建/).waitFor({ state: "visible" });
  const memberDetailPromise = memberPage.waitForResponse((response) =>
    new URL(response.url()).pathname === `/api/tasks/${taskId}`
    && response.request().method() === "GET",
  );
  const memberResponse = await memberPage.goto(new URL(`/tasks/${taskId}`, baseUrl).href, {
    waitUntil: "domcontentloaded",
  });
  assert.equal(memberResponse?.status(), 200, "成员任务详情 SSR 必须返回 200");
  const memberDetailResponse = await memberDetailPromise;
  assert.equal(memberDetailResponse.status(), 200, "被分配成员必须能读取任务详情");
  const initialDetail = await memberDetailResponse.json();
  assert.equal(initialDetail.task?.status, "todo");
  assert.equal(initialDetail.task?.requires_review, true);
  assert.equal(Number(initialDetail.task?.assignee_id), assigneeId);
  assert.equal(Number(initialDetail.task?.team_id), teamId);
  await memberPage.locator("#task-detail-summary .detail-title").waitFor({ state: "visible" });
  assert.equal(await memberPage.locator("#task-detail-summary .detail-title").innerText(), title);
  await memberPage.locator("#task-progress-form form").waitFor({ state: "visible" });

  // 成员完整执行开始、进度更新、阻塞、解除阻塞、提交验收。
  await submitStatus(memberPage, "in_progress", "进行中");
  await submitProgress(memberPage, 45, "已完成第一阶段交付。", "等待外部接口确认", "接口确认后完成集成测试");
  await submitStatus(memberPage, "blocked", "已阻塞");
  await submitStatus(memberPage, "in_progress", "进行中");
  await submitProgress(memberPage, 100, "全部交付项已完成，等待验收。", "", "等待负责人验收");
  await submitStatus(memberPage, "review", "待验收");

  // 只有具备管理/验收权限的管理员处理 review；通过后再验证终态 reopen 原因。
  const adminDetailPromise = adminPage.waitForResponse((response) =>
    new URL(response.url()).pathname === `/api/tasks/${taskId}`
    && response.request().method() === "GET",
  );
  const adminTaskResponse = await adminPage.goto(new URL(`/tasks/${taskId}`, baseUrl).href, {
    waitUntil: "domcontentloaded",
  });
  assert.equal(adminTaskResponse?.status(), 200, "管理员必须能读取授权任务详情");
  const adminDetailResponse = await adminDetailPromise;
  assert.equal(adminDetailResponse.status(), 200);
  const adminDetail = await adminDetailResponse.json();
  assert.equal(adminDetail.task?.status, "review");
  assert.equal(adminDetail.task?.progress, 100);
  await adminPage.locator("#task-detail-summary .detail-title").waitFor({ state: "visible" });
  assert.equal(await adminPage.locator("#task-detail-summary .detail-title").innerText(), title);
  // 验收退回必须回到进行中并要求原因；成员补充工作后可以再次提交验收。
  await submitStatus(adminPage, "in_progress", "进行中", "M5 隔离验收：验证验收退回");
  const resubmissionPage = await memberPage.goto(new URL(`/tasks/${taskId}`, baseUrl).href, {
    waitUntil: "domcontentloaded",
  });
  assert.equal(resubmissionPage?.status(), 200, "成员必须能重新打开被退回的任务");
  await submitProgress(memberPage, 100, "根据验收意见补充完成并复核。", "", "等待再次验收");
  await submitStatus(memberPage, "review", "待验收");
  const recheckDetailPromise = adminPage.waitForResponse((response) =>
    new URL(response.url()).pathname === `/api/tasks/${taskId}`
    && response.request().method() === "GET",
  );
  await adminPage.reload({ waitUntil: "domcontentloaded" });
  const recheckDetail = await recheckDetailPromise;
  assert.equal((await recheckDetail.json()).task?.status, "review");
  await submitStatus(adminPage, "done", "已完成");
  await submitStatus(adminPage, "in_progress", "进行中", "M5 隔离验收：验证完成任务重新打开");

  // 刷新页面后核对持久化的状态、事件与进展历史，而不是只检查前端成功提示。
  const refreshedDetailPromise = adminPage.waitForResponse((response) =>
    new URL(response.url()).pathname === `/api/tasks/${taskId}`
    && response.request().method() === "GET",
  );
  await adminPage.reload({ waitUntil: "domcontentloaded" });
  const refreshedDetail = await refreshedDetailPromise;
  const refreshedBody = await refreshedDetail.json();
  assert.equal(refreshedBody.task?.status, "in_progress");
  assert.equal(refreshedBody.task?.progress, 100);
  const updates = adminPage.locator("#task-updates");
  const events = adminPage.locator("#task-events");
  await updates.getByText("已完成第一阶段交付。").waitFor({ state: "visible" });
  await events.getByText("task.blocked", { exact: true }).waitFor({ state: "visible" });
  assert.ok(await events.locator("li").count() >= 7, "状态流转必须持久化为可读取事件历史");

  // 分配与重新打开均应通知当前负责人；单条已读和全部已读必须更新 UI 与未读数。
  const notificationListPromise = memberPage.waitForResponse((response) =>
    new URL(response.url()).pathname === "/api/notifications"
    && response.request().method() === "GET",
  );
  const notificationPageResponse = await memberPage.goto(new URL("/notifications", baseUrl).href, {
    waitUntil: "domcontentloaded",
  });
  assert.equal(notificationPageResponse?.status(), 200, "成员通知中心页面必须正常返回");
  const notificationListResponse = await notificationListPromise;
  assert.equal(notificationListResponse.status(), 200, "成员通知列表 API 必须成功");
  const taskNotificationLinks = memberPage.locator(
    `#notification-list a.notification-task[href="/tasks/${taskId}"]`,
  );
  await taskNotificationLinks.first().waitFor({ state: "visible" });
  assert.ok(await taskNotificationLinks.count() >= 2, "任务分配和重新打开必须各产生一条负责人通知");
  const unreadLabel = memberPage.locator("#notification-unread-count");
  await unreadLabel.waitFor({ state: "visible" });
  await memberPage.waitForFunction(
    () => /\d+/.test(document.querySelector("#notification-unread-count")?.textContent ?? ""),
  );
  const unreadBeforeText = await unreadLabel.innerText();
  const unreadBefore = Number(unreadBeforeText.match(/\d+/)?.[0]);
  assert.ok(Number.isSafeInteger(unreadBefore) && unreadBefore >= 2, "负责人至少应有两条未读任务通知");

  const firstTaskNotification = taskNotificationLinks.first().locator("xpath=..");
  const singleReadPromise = memberPage.waitForResponse((response) =>
    new URL(response.url()).pathname === "/api/notifications/read"
    && response.request().method() === "POST",
  );
  await firstTaskNotification.locator(".notification-read-button").click();
  const singleReadResponse = await singleReadPromise;
  assert.equal(singleReadResponse.status(), 200, "单条通知标记已读必须成功");
  await memberPage.waitForFunction(
    (count) => document.querySelector("#notification-unread-count")?.textContent === `未读数量：${count}`,
    unreadBefore - 1,
  );

  const readAllPromise = memberPage.waitForResponse((response) =>
    new URL(response.url()).pathname === "/api/notifications/read-all"
    && response.request().method() === "POST",
  );
  await memberPage.locator(".notification-read-all-button").click();
  const readAllResponse = await readAllPromise;
  assert.equal(readAllResponse.status(), 200, "全部标记已读必须成功");
  await memberPage.waitForFunction(
    () => document.querySelector("#notification-unread-count")?.textContent === "未读数量：0"
      && document.querySelectorAll("#notification-list .notification-read-button").length === 0,
  );
  const notificationStates = await memberPage.locator("#notification-list .notification-status")
    .allTextContents();
  assert.ok(notificationStates.length >= 2 && notificationStates.every((state) => state === "已读"),
    "批量已读后当前通知列表中的状态必须全部更新");

  // 额外验证取消终态只能由有 reopen 权限者带原因恢复为待处理。
  const secondCreatePage = await adminPage.goto(new URL("/my-tasks", baseUrl).href, {
    waitUntil: "domcontentloaded",
  });
  assert.equal(secondCreatePage?.status(), 200);
  const secondCreateForm = adminPage.locator(".task-create-panel form");
  await secondCreateForm.waitFor({ state: "visible" });
  const secondTeamSelect = secondCreateForm.locator('select[name="team_id"]');
  await secondTeamSelect.locator(`option[value="${teamId}"]`).waitFor({ state: "attached" });
  await secondTeamSelect.selectOption(String(teamId));
  const secondAssigneeSelect = secondCreateForm.locator('select[name="assignee_id"]');
  await secondAssigneeSelect.locator(`option[value="${assigneeId}"]`).waitFor({ state: "attached" });
  await secondAssigneeSelect.selectOption(String(assigneeId));
  const cancelledTaskTitle = `M5 取消后重开 ${Date.now()}`;
  await secondCreateForm.locator('input[name="title"]').fill(cancelledTaskTitle);
  await secondCreateForm.locator('textarea[name="description"]').fill("仅用于本地合成 Session 的取消与重新打开验收。");
  const secondCreateResponsePromise = adminPage.waitForResponse((response) =>
    new URL(response.url()).pathname === "/api/tasks"
    && response.request().method() === "POST",
  );
  await secondCreateForm.getByRole("button", { name: "创建任务" }).click();
  const secondCreateResponse = await secondCreateResponsePromise;
  assert.equal(secondCreateResponse.status(), 201, "取消旅程的初始任务必须创建成功");
  const secondCreateBody = await secondCreateResponse.json();
  const cancelledTaskId = Number(secondCreateBody.task?.id);
  assert.ok(Number.isSafeInteger(cancelledTaskId) && cancelledTaskId > 0);
  await adminPage.goto(new URL(`/tasks/${cancelledTaskId}`, baseUrl).href, {
    waitUntil: "domcontentloaded",
  });
  await submitStatus(adminPage, "cancelled", "已取消");
  await submitStatus(adminPage, "todo", "待处理", "M5 隔离验收：验证取消任务重新打开");
  const cancelledReopenDetailPromise = adminPage.waitForResponse((response) =>
    new URL(response.url()).pathname === `/api/tasks/${cancelledTaskId}`
    && response.request().method() === "GET",
  );
  await adminPage.reload({ waitUntil: "domcontentloaded" });
  const cancelledReopenDetail = await cancelledReopenDetailPromise;
  const cancelledReopenBody = await cancelledReopenDetail.json();
  assert.equal(cancelledReopenBody.task?.status, "todo");
  assert.equal(cancelledReopenBody.task?.progress, 0,
    "取消任务重新打开为待处理时进度必须清零");

  const cancelledTaskNotificationsResponse = await memberPage.request.get(
    new URL("/api/notifications?limit=100", baseUrl).href,
  );
  assert.equal(cancelledTaskNotificationsResponse.status(), 200);
  const cancelledTaskNotificationsBody = await cancelledTaskNotificationsResponse.json();
  assert.deepEqual(
    cancelledTaskNotificationsBody.notifications
      .filter((notification) => notification.task_id === cancelledTaskId)
      .map((notification) => notification.notification_type)
      .sort(),
    ["task_assigned", "task_reopened"],
    "取消后重新打开的任务必须向负责人发送分配与重开通知",
  );
  await memberPage.goto(new URL("/notifications", baseUrl).href, {
    waitUntil: "domcontentloaded",
  });
  await memberPage.locator(".notification-read-all-button").waitFor({ state: "visible" });
  const postCancellationReadAllPromise = memberPage.waitForResponse((response) =>
    new URL(response.url()).pathname === "/api/notifications/read-all"
    && response.request().method() === "POST",
  );
  await memberPage.locator(".notification-read-all-button").click();
  const postCancellationReadAllResponse = await postCancellationReadAllPromise;
  assert.equal(postCancellationReadAllResponse.status(), 200);
  await memberPage.waitForFunction(
    () => document.querySelector("#notification-unread-count")?.textContent === "未读数量：0",
  );

  // 普通成员再通过同一 UI 自主创建无需验收的任务，并验证创建者本人不会收到 task.created 通知。
  const memberHome = await memberPage.goto(new URL("/my-tasks", baseUrl).href, {
    waitUntil: "domcontentloaded",
  });
  assert.equal(memberHome?.status(), 200, "普通成员我的任务页面必须正常返回");
  const selfCreateForm = memberPage.locator(".task-create-panel form");
  await selfCreateForm.waitFor({ state: "visible" });
  const selfTeamSelect = selfCreateForm.locator('select[name="team_id"]');
  await selfTeamSelect.locator(`option[value="${teamId}"]`).waitFor({ state: "attached" });
  await selfTeamSelect.selectOption(String(teamId));
  const selfAssigneeSelect = selfCreateForm.locator('select[name="assignee_id"]');
  await selfAssigneeSelect.waitFor({ state: "visible" });
  assert.equal(await selfAssigneeSelect.inputValue(), "", "自主创建默认负责人必须是本人，不应伪装成管理者分配");
  const selfTaskTitle = `M5 员工自主创建 ${Date.now()}`;
  await selfCreateForm.locator('input[name="title"]').fill(selfTaskTitle);
  await selfCreateForm.locator('textarea[name="description"]').fill("仅用于本地合成 Session 的员工自主创建验收。");
  const selfCreateResponsePromise = memberPage.waitForResponse((response) =>
    new URL(response.url()).pathname === "/api/tasks"
    && response.request().method() === "POST",
  );
  await selfCreateForm.getByRole("button", { name: "创建任务" }).click();
  const selfCreateResponse = await selfCreateResponsePromise;
  assert.equal(selfCreateResponse.status(), 201, "普通成员自主创建任务必须返回 201");
  const selfCreateBody = await selfCreateResponse.json();
  assert.equal(selfCreateBody.task?.source, "self_created");
  assert.equal(Number(selfCreateBody.task?.assignee_id), assigneeId);
  const selfTaskId = Number(selfCreateBody.task?.id);
  assert.ok(Number.isSafeInteger(selfTaskId) && selfTaskId > 0);

  const selfTaskDetailPromise = memberPage.waitForResponse((response) =>
    new URL(response.url()).pathname === `/api/tasks/${selfTaskId}`
    && response.request().method() === "GET",
  );
  const selfTaskPage = await memberPage.goto(new URL(`/tasks/${selfTaskId}`, baseUrl).href, {
    waitUntil: "domcontentloaded",
  });
  assert.equal(selfTaskPage?.status(), 200);
  const selfTaskDetail = await selfTaskDetailPromise;
  const selfTaskBody = await selfTaskDetail.json();
  assert.equal(selfTaskBody.task?.source, "self_created");
  assert.equal(selfTaskBody.task?.requires_review, false, "员工自主创建任务默认不要求验收");
  await submitStatus(memberPage, "in_progress", "进行中");
  await submitProgress(memberPage, 100, "自主创建任务已完成。", "", "等待个人复核");
  await submitStatus(memberPage, "done", "已完成");

  const selfNotificationListPromise = memberPage.waitForResponse((response) =>
    new URL(response.url()).pathname === "/api/notifications"
    && response.request().method() === "GET",
  );
  await memberPage.goto(new URL("/notifications", baseUrl).href, { waitUntil: "domcontentloaded" });
  const selfNotificationList = await selfNotificationListPromise;
  assert.equal(selfNotificationList.status(), 200);
  await memberPage.waitForFunction(
    () => /\d+/.test(document.querySelector("#notification-unread-count")?.textContent ?? ""),
  );
  assert.equal(
    await memberPage.locator(`#notification-list a.notification-task[href="/tasks/${selfTaskId}"]`).count(),
    0,
    "自主创建者本人不应收到 task.created 通知",
  );
  assert.equal(await memberPage.locator("#notification-unread-count").innerText(), "未读数量：0");

  await adminContext.close();
  await memberContext.close();
  await managerContext.close();
  console.log("Playwright task lifecycle UI smoke passed: administrator, team-manager, team-supervisor and team-leader assignment; member progress/block/unblock, review rejection/resubmission/approval, completed-task reopen, cancelled-task reopen/reset, and persisted event/update history.");
} finally {
  await browser.close();
}
