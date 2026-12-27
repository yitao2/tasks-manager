import assert from "node:assert/strict";
import { chromium } from "playwright";
import { randomBytes } from "node:crypto";

const [baseUrl, adminToken, managerToken, managerIdRaw, projectLeaderToken, projectLeaderIdRaw] = process.argv.slice(2);
if (!baseUrl || !adminToken || !managerToken || !managerIdRaw || !projectLeaderToken || !projectLeaderIdRaw) {
  throw new Error("Usage: node organization-resource-lifecycle-browser-smoke.mjs <base-url> <admin-token> <manager-token> <manager-id> <project-leader-token> <project-leader-id>");
}
const managerId = Number(managerIdRaw);
const projectLeaderId = Number(projectLeaderIdRaw);
assert.ok(Number.isSafeInteger(managerId) && managerId > 0, "manager id must be a positive integer");
assert.ok(Number.isSafeInteger(projectLeaderId) && projectLeaderId > 0, "project leader id must be a positive integer");

async function seedSessionCookie(context, token) {
  const page = await context.newPage();
  const session = await context.newCDPSession(page);
  const result = await session.send("Network.setCookie", {
    name: "__Host-session",
    value: token,
    url: baseUrl,
    httpOnly: true,
    secure: true,
    sameSite: "Lax",
    path: "/",
  });
  assert.equal(result.success, true, "session cookie must be installed");
  await session.detach();
  await page.close();
}

async function openContext(token) {
  const context = await browser.newContext();
  await seedSessionCookie(context, token);
  const page = await context.newPage();
  page.on("dialog", async (dialog) => {
    await dialog.accept();
  });
  return { context, page };
}

async function expectMutation(page, method, path, action) {
  const [response] = await Promise.all([
    page.waitForResponse((candidate) => {
      const url = new URL(candidate.url());
      return url.pathname === path && candidate.request().method() === method;
    }),
    action(),
  ]);
  assert.ok(response.status() >= 200 && response.status() < 300,
    `${method} ${path} expected success, got ${response.status()}`);
  return response;
}

async function apiJson(page, path) {
  const response = await page.request.get(new URL(path, baseUrl).toString());
  assert.equal(response.status(), 200, `GET ${path} expected 200, got ${response.status()}`);
  const body = await response.json();
  assert.equal(body.ok, true, `GET ${path} must return ok=true`);
  return body;
}

async function cardFor(page, directory, key) {
  const card = page.locator(`${directory} article.directory-card`).filter({ hasText: key }).first();
  await card.waitFor({ state: "visible" });
  return card;
}

async function selectStatus(page, formSelector, selectSelector, status, endpoint) {
  await page.locator(selectSelector).selectOption(status);
  const [response] = await Promise.all([
    page.waitForResponse((candidate) => {
      const url = new URL(candidate.url());
      return url.pathname === endpoint
        && url.searchParams.get("status") === status
        && candidate.request().method() === "GET";
    }),
    page.locator(`${formSelector} button[type="submit"]`).click(),
  ]);
  assert.equal(response.status(), 200, `status filter ${status} must succeed`);
}

async function createProject(page, teamId, projectKey, projectName, initialLeaderId = null) {
  await page.goto(new URL("/projects", baseUrl).toString(), { waitUntil: "domcontentloaded" });
  const form = page.locator("#project-resource-create-form");
  await form.waitFor({ state: "visible" });
  await page.locator("#project-resource-team").selectOption(String(teamId));
  await page.locator("#project-resource-key").fill(projectKey);
  await page.locator("#project-resource-name").fill(projectName);
  await page.locator("#project-resource-description").fill("Synthetic browser lifecycle acceptance fixture");
  if (initialLeaderId !== null) {
    assert.equal(await page.locator("#project-resource-leader-field").isVisible(), true,
      "system administrator must be able to choose an initial project leader");
    await page.locator("#project-resource-leader").selectOption(String(initialLeaderId));
  } else {
    assert.equal(await page.locator("#project-resource-leader-field").isVisible(), false,
      "team manager must not choose an arbitrary initial project leader");
  }
  await expectMutation(
    page,
    "POST",
    `/api/teams/${teamId}/projects`,
    () => form.locator('button[type="submit"]').click(),
  );
  const projects = (await apiJson(page, "/api/projects?status=active")).projects;
  const project = projects.find((candidate) => candidate.project_key === projectKey);
  assert.ok(project, `created project ${projectKey} must be returned by the authorized project directory`);
  return project;
}

async function archiveProject(page, project, projectKey) {
  await page.goto(new URL("/projects", baseUrl).toString(), { waitUntil: "domcontentloaded" });
  const card = await cardFor(page, "#project-directory", projectKey);
  await expectMutation(
    page,
    "POST",
    `/api/projects/${project.id}/archive`,
    () => card.getByRole("button", { name: "归档项目" }).click(),
  );
  await card.waitFor({ state: "detached" });
}

async function restoreProject(page, project, projectKey) {
  const card = await cardFor(page, "#project-directory", projectKey);
  await expectMutation(
    page,
    "POST",
    `/api/projects/${project.id}/restore`,
    () => card.getByRole("button", { name: "恢复项目" }).click(),
  );
  await card.waitFor({ state: "detached" });
}

const browser = await chromium.launch({ headless: true });
let adminContext;
let managerContext;
let projectLeaderContext;
try {
  adminContext = await openContext(adminToken);
  managerContext = await openContext(managerToken);
  projectLeaderContext = await openContext(projectLeaderToken);
  const adminPage = adminContext.page;
  const managerPage = managerContext.page;
  const projectLeaderPage = projectLeaderContext.page;
  const suffix = randomBytes(5).toString("hex");
  const teamKey = `ui-lifecycle-${suffix}`;
  const managerProjectKey = `ui-manager-project-${suffix}`;
  const adminProjectKey = `ui-admin-project-${suffix}`;

  // 系统管理员通过真实表单创建 Team，并指定初始团队经理。
  await adminPage.goto(new URL("/teams", baseUrl).toString(), { waitUntil: "domcontentloaded" });
  const teamForm = adminPage.locator("#team-resource-create-form");
  await teamForm.waitFor({ state: "visible" });
  await adminPage.locator("#team-resource-key").fill(teamKey);
  await adminPage.locator("#team-resource-name").fill(`Lifecycle ${suffix}`);
  await adminPage.locator("#team-resource-description").fill("Synthetic team resource lifecycle browser fixture");
  await adminPage.locator("#team-resource-manager").selectOption(String(managerId));
  await expectMutation(adminPage, "POST", "/api/teams", () => teamForm.locator('button[type="submit"]').click());
  const teams = (await apiJson(adminPage, "/api/teams?status=active")).teams;
  const team = teams.find((candidate) => candidate.team_key === teamKey);
  assert.ok(team, "new Team must appear in the administrator directory");

  // 为独立 project_leader 建立新 Team 成员资格；项目归档后其 Project Scope 授权会按方案 A 撤销。
  const addProjectLeader = await adminPage.evaluate(async ({ teamId, userId }) => {
    const response = await fetch(`/api/teams/${teamId}/members/${userId}`, {
      method: "PUT",
      cache: "no-store",
      credentials: "same-origin",
    });
    return { status: response.status, body: await response.json() };
  }, { teamId: team.id, userId: projectLeaderId });
  assert.equal(addProjectLeader.status, 200, "system admin must add the synthetic project leader to the Team");
  assert.equal(addProjectLeader.body.ok, true);

  // 团队经理不能创建 Team 或归档 Team，但可以在授权 Team 内创建 Project。
  await managerPage.goto(new URL("/teams", baseUrl).toString(), { waitUntil: "domcontentloaded" });
  await managerPage.locator("#team-directory").waitFor({ state: "visible" });
  assert.equal(await managerPage.locator("#team-resource-create-form").isVisible(), false,
    "team manager must not see the system-admin-only Team create form");
  const managerTeamCard = await cardFor(managerPage, "#team-directory", teamKey);
  assert.equal(await managerTeamCard.getByRole("button", { name: "归档团队" }).count(), 0,
    "team manager must not receive Team archive controls");
  const teamEditor = managerTeamCard.locator("form.task-create-form").first();
  const editedTeamName = `Lifecycle Team Edited ${suffix}`;
  await teamEditor.locator("input").fill(editedTeamName);
  await teamEditor.locator("textarea").fill("Updated by authorized team manager");
  await expectMutation(
    managerPage,
    "PATCH",
    `/api/teams/${team.id}`,
    () => teamEditor.locator('button[type="submit"]').click(),
  );
  const editedTeam = (await apiJson(managerPage, "/api/teams?status=active")).teams
    .find((candidate) => candidate.team_key === teamKey);
  assert.equal(editedTeam?.name, editedTeamName, "team manager must be able to edit the authorized Team");

  await managerPage.goto(new URL("/projects", baseUrl).toString(), { waitUntil: "domcontentloaded" });
  await managerPage.locator("#project-resource-create-form").waitFor({ state: "visible" });
  assert.equal(await managerPage.locator("#project-resource-filter-form").isVisible(), true,
    "team manager must be able to filter archived Projects in their authorized Teams");
  const managerProject = await createProject(
    managerPage, team.id, managerProjectKey, `Manager Project ${suffix}`,
  );
  const managerProjectCard = await cardFor(managerPage, "#project-directory", managerProjectKey);
  const projectEditor = managerProjectCard.locator("form.task-create-form").first();
  const editedProjectName = `Manager Project Edited ${suffix}`;
  await projectEditor.locator("input").fill(editedProjectName);
  await projectEditor.locator("textarea").fill("Updated by authorized team manager");
  await expectMutation(
    managerPage,
    "PATCH",
    `/api/projects/${managerProject.id}`,
    () => projectEditor.locator('button[type="submit"]').click(),
  );
  const editedProject = (await apiJson(managerPage, "/api/projects?status=active")).projects
    .find((candidate) => candidate.project_key === managerProjectKey);
  assert.equal(editedProject?.name, editedProjectName, "team manager must be able to edit the authorized Project");

  // 团队经理归档后仍能筛选并恢复自己 Team 内的项目；外部 Team 的归档项目不应泄漏。
  await archiveProject(managerPage, managerProject, managerProjectKey);
  await selectStatus(
    managerPage, "#project-resource-filter-form", "#project-resource-status", "archived", "/api/projects",
  );
  await cardFor(managerPage, "#project-directory", managerProjectKey);
  const visibleArchivedProjects = (await apiJson(managerPage, "/api/projects?status=archived")).projects;
  assert.ok(visibleArchivedProjects.some((candidate) => candidate.project_key === managerProjectKey));
  assert.ok(!visibleArchivedProjects.some((candidate) => candidate.project_key === "membership-smoke-foreign-archived-project"),
    "team manager must not see archived Projects from another Team");
  await restoreProject(managerPage, managerProject, managerProjectKey);

  // 系统管理员创建一个带初始项目负责人的 Project，供级联归档/恢复验证成员与角色不复活。
  const adminProject = await createProject(
    adminPage, team.id, adminProjectKey, `Admin Project ${suffix}`, projectLeaderId,
  );
  const initialProjectMembers = (await apiJson(adminPage, `/api/projects/${adminProject.id}/members`)).members;
  assert.ok(initialProjectMembers.some((member) => Number(member.id) === projectLeaderId),
    "initial Project leader membership must be created");

  // 历史 project_leader 可以管理 active Project，但 Project 归档后其旧 Scope 角色被永久撤销，不能凭历史角色恢复。
  await archiveProject(managerPage, adminProject, adminProjectKey);
  const archivedAdminProject = (await apiJson(adminPage, "/api/projects?status=archived")).projects
    .find((candidate) => candidate.project_key === adminProjectKey);
  assert.ok(archivedAdminProject, "the manager-archived Project must be visible to the administrator");
  await projectLeaderPage.goto(new URL("/health", baseUrl).toString(), { waitUntil: "domcontentloaded" });
  const projectLeaderRestore = await projectLeaderPage.evaluate(async ({ projectId, expectedVersion }) => {
    const response = await fetch(`/api/projects/${projectId}/restore`, {
      method: "POST",
      cache: "no-store",
      credentials: "same-origin",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ expected_version: expectedVersion }),
    });
    return { status: response.status, body: await response.json() };
  }, { projectId: adminProject.id, expectedVersion: archivedAdminProject.version });
  assert.equal(projectLeaderRestore.status, 404,
    "former Project leader must not restore an archived Project after its Scope role and membership are revoked");
  assert.equal(projectLeaderRestore.body.error, "resource_not_found");

  // Team 归档必须级联归档所有子 Project；恢复 Team 不得自动恢复 Project。
  await adminPage.goto(new URL("/teams", baseUrl).toString(), { waitUntil: "domcontentloaded" });
  const activeTeamCard = await cardFor(adminPage, "#team-directory", teamKey);
  await expectMutation(
    adminPage,
    "POST",
    `/api/teams/${team.id}/archive`,
    () => activeTeamCard.getByRole("button", { name: "归档团队" }).click(),
  );
  await activeTeamCard.waitFor({ state: "detached" });

  await adminPage.goto(new URL("/teams", baseUrl).toString(), { waitUntil: "domcontentloaded" });
  await selectStatus(adminPage, "#team-resource-filter-form", "#team-resource-status", "archived", "/api/teams");
  const archivedTeamCard = await cardFor(adminPage, "#team-directory", teamKey);
  const restoreManagerSelect = archivedTeamCard.locator("form select").first();
  await restoreManagerSelect.selectOption(String(managerId));
  await expectMutation(
    adminPage,
    "POST",
    `/api/teams/${team.id}/restore`,
    () => archivedTeamCard.getByRole("button", { name: "恢复团队" }).click(),
  );
  await archivedTeamCard.waitFor({ state: "detached" });

  const restoredTeams = (await apiJson(adminPage, "/api/teams?status=active")).teams;
  assert.ok(restoredTeams.some((candidate) => candidate.team_key === teamKey && candidate.status === "active"));
  const restoredTeamMembers = (await apiJson(adminPage, `/api/teams/${team.id}/members`)).members;
  assert.ok(restoredTeamMembers.some((member) => Number(member.id) === managerId),
    "Team restore must create the selected new initial manager membership");

  const archivedProjectsAfterTeamRestore = (await apiJson(adminPage, "/api/projects?status=archived")).projects;
  assert.ok(archivedProjectsAfterTeamRestore.some((candidate) => candidate.project_key === managerProjectKey));
  assert.ok(archivedProjectsAfterTeamRestore.some((candidate) => candidate.project_key === adminProjectKey),
    "restoring a Team must not automatically restore its child Projects");

  // Team 恢复后，团队经理可筛选并逐个恢复 Project；历史 Project 成员/角色不得自动复活。
  await managerPage.goto(new URL("/projects", baseUrl).toString(), { waitUntil: "domcontentloaded" });
  await managerPage.locator("#project-resource-create-form").waitFor({ state: "visible" });
  assert.equal(await managerPage.locator("#project-resource-filter-form").isVisible(), true);
  await selectStatus(
    managerPage, "#project-resource-filter-form", "#project-resource-status", "archived", "/api/projects",
  );
  await cardFor(managerPage, "#project-directory", managerProjectKey);
  await cardFor(managerPage, "#project-directory", adminProjectKey);
  const managerArchivedProject = (await apiJson(managerPage, "/api/projects?status=archived")).projects
    .find((candidate) => candidate.project_key === managerProjectKey);
  const adminArchivedProject = (await apiJson(managerPage, "/api/projects?status=archived")).projects
    .find((candidate) => candidate.project_key === adminProjectKey);
  assert.ok(managerArchivedProject && adminArchivedProject,
    "team manager must see archived Projects only within the restored Team Scope");
  await restoreProject(managerPage, managerArchivedProject, managerProjectKey);
  await restoreProject(managerPage, adminArchivedProject, adminProjectKey);

  const finalProjects = (await apiJson(adminPage, "/api/projects?status=active")).projects;
  assert.ok(finalProjects.some((candidate) => candidate.project_key === managerProjectKey));
  assert.ok(finalProjects.some((candidate) => candidate.project_key === adminProjectKey));
  const finalAdminProjectMembers = (await apiJson(adminPage, `/api/projects/${adminProject.id}/members`)).members;
  assert.equal(finalAdminProjectMembers.length, 0,
    "Project restore must not revive historical Project membership or Project Scope roles");

  console.log(JSON.stringify({
    result: "passed",
    team_key: teamKey,
    manager_project_key: managerProjectKey,
    admin_project_key: adminProjectKey,
    assertions: [
      "admin Team create with initial manager",
      "team manager can edit the authorized Team",
      "team manager can edit the authorized Project",
      "team manager cannot create/archive Team",
      "team manager Project create/edit/archive/filter/restore",
      "archived Project directory Scope isolation",
      "Team archive cascades to child Projects",
      "Team restore requires a new manager and does not restore child Projects",
      "team manager can restore Projects after Team restore",
      "former Project leader cannot restore after archive revokes its Project Scope membership and role",
      "Project restore does not revive old members or Scope roles",
    ],
  }));
} finally {
  if (projectLeaderContext) await projectLeaderContext.context.close();
  if (managerContext) await managerContext.context.close();
  if (adminContext) await adminContext.context.close();
  await browser.close();
}
