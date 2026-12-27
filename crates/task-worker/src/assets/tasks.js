// 首个管理员初始化依赖独立 Worker Secret；Secret 仅通过请求头传输，不写入请求体或日志。
const adminBootstrapForm = document.querySelector("#admin-bootstrap-form");
if (adminBootstrapForm) {
  const tokenInput = document.querySelector("#admin-bootstrap-token");
  const usernameInput = document.querySelector("#admin-bootstrap-username");
  const displayNameInput = document.querySelector("#admin-bootstrap-display-name");
  const emailInput = document.querySelector("#admin-bootstrap-email");
  const submitButton = document.querySelector("#admin-bootstrap-submit");
  const statusMessage = document.querySelector("#admin-bootstrap-message");
  const credentialPanel = document.querySelector("#admin-bootstrap-credential");
  const credentialUsername = document.querySelector("#admin-bootstrap-username-result");
  const credentialPassword = document.querySelector("#admin-bootstrap-password-result");
  const copyButton = document.querySelector("#admin-bootstrap-copy");

  adminBootstrapForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!adminBootstrapForm.reportValidity()) return;
    if (new TextEncoder().encode(tokenInput.value).length < 32) {
      statusMessage.textContent = "初始化令牌必须至少包含 32 字节随机材料。";
      statusMessage.dataset.state = "error";
      tokenInput.focus();
      return;
    }

    submitButton.disabled = true;
    statusMessage.textContent = "正在验证一次性初始化令牌并创建首个管理员…";
    statusMessage.dataset.state = "info";
    if (credentialPanel) credentialPanel.hidden = true;
    try {
      const response = await fetch("/api/auth/bootstrap", {
        method: "POST",
        credentials: "same-origin",
        headers: {
          accept: "application/json",
          "content-type": "application/json",
          "X-TeamWork-Bootstrap-Token": tokenInput.value,
        },
        body: JSON.stringify({
          username: usernameInput.value.trim(),
          display_name: displayNameInput.value.trim(),
          email: emailInput.value.trim() || null,
        }),
      });
      let result;
      try {
        result = await response.json();
      } catch {
        throw new Error("初始化服务返回了无效响应。");
      }
      if (!response.ok || result.ok !== true) {
        const messages = {
          bootstrap_unauthorized: "初始化令牌不正确。",
          bootstrap_secret_unavailable: "Worker 未配置有效的 AUTH_BOOTSTRAP_TOKEN Secret。",
          already_initialized: "系统已经创建过账号，初始化入口已永久关闭。",
          password_kdf_unavailable: "生产密码 KDF 尚未通过 Workers Free 资源验收，当前不能签发初始凭据。",
          bootstrap_storage_unavailable: "初始化数据库暂时不可用，请检查服务端状态。",
        };
        const error = new Error(messages[result.error] || result.error || ("初始化失败（HTTP " + response.status + "）"));
        error.status = response.status;
        throw error;
      }
      credentialUsername.textContent = result.username;
      credentialPassword.textContent = result.initial_password;
      credentialPanel.hidden = false;
      statusMessage.textContent = "首个系统管理员账号已创建。请立即保存一次性初始密码，并从安全渠道交付。";
      statusMessage.dataset.state = "success";
      usernameInput.disabled = true;
      displayNameInput.disabled = true;
      emailInput.disabled = true;
      submitButton.disabled = true;
    } catch (error) {
      statusMessage.textContent = error instanceof Error ? error.message : "初始化失败，请检查配置后重试。";
      statusMessage.dataset.state = error?.status === 401 ? "error" : "warning";
      submitButton.disabled = false;
    } finally {
      // 无论成功、服务端拒绝或网络异常，都不在页面中保留初始化 Secret。
      tokenInput.value = "";
    }
  });

  if (copyButton && credentialPassword) {
    copyButton.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(credentialPassword.textContent || "");
        copyButton.textContent = "已复制";
      } catch {
        copyButton.textContent = "复制失败，请手动选择密码";
      }
    });
  }
}

// 登录与会话导航由服务端 Session 状态驱动，不根据 Cookie 是否存在推断身份。
const loginForm = document.querySelector("#login-form");
if (loginForm) {
  const usernameInput = document.querySelector("#login-username");
  const passwordInput = document.querySelector("#login-password");
  const submitButton = document.querySelector("#login-submit");
  const statusMessage = document.querySelector("#login-message");

  loginForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!loginForm.reportValidity()) return;

    submitButton.disabled = true;
    statusMessage.textContent = "正在验证账号凭据…";
    statusMessage.dataset.state = "info";
    try {
      const response = await fetch("/api/auth/login", {
        method: "POST",
        credentials: "same-origin",
        headers: { accept: "application/json", "content-type": "application/json" },
        body: JSON.stringify({
          username: usernameInput.value.trim(),
          password: passwordInput.value,
        }),
      });
      let result;
      try {
        result = await response.json();
      } catch {
        throw new Error("登录服务返回了无效响应。");
      }
      if (!response.ok || result.ok !== true) {
        const messages = {
          invalid_credentials: "账号或密码错误。",
          login_rate_limited: "登录尝试过于频繁，请稍后再试。",
          password_kdf_unavailable: "生产密码 KDF 尚未完成 Workers Free 资源验收，登录入口保持关闭。",
          authentication_unavailable: "认证服务暂时不可用，请稍后重试。",
        };
        const error = new Error(messages[result.error] || result.error || ("登录失败（HTTP " + response.status + "）"));
        error.status = response.status;
        throw error;
      }
      passwordInput.value = "";
      window.location.assign(result.next_action === "change_password" ? "/change-password" : "/");
    } catch (error) {
      statusMessage.textContent = error instanceof Error ? error.message : "登录失败，请重试。";
      statusMessage.dataset.state = error?.status === 401 ? "error" : "warning";
      submitButton.disabled = false;
    }
  });
}

// 首次登录与主动改密共用同一入口；Session actor 与 Session ID 均由服务端解析。
const changePasswordForm = document.querySelector("#change-password-form");
if (changePasswordForm) {
  const currentPasswordInput = document.querySelector("#change-password-current");
  const newPasswordInput = document.querySelector("#change-password-new");
  const confirmPasswordInput = document.querySelector("#change-password-confirm");
  const submitButton = document.querySelector("#change-password-submit");
  const statusMessage = document.querySelector("#change-password-message");

  changePasswordForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!changePasswordForm.reportValidity()) return;
    if (newPasswordInput.value !== confirmPasswordInput.value) {
      statusMessage.textContent = "两次输入的新密码不一致。";
      statusMessage.dataset.state = "error";
      confirmPasswordInput.focus();
      return;
    }
    if (new TextEncoder().encode(newPasswordInput.value).length < 12) {
      statusMessage.textContent = "新密码至少需要 12 字节。";
      statusMessage.dataset.state = "error";
      newPasswordInput.focus();
      return;
    }

    submitButton.disabled = true;
    statusMessage.textContent = "正在验证当前密码并更新凭据…";
    statusMessage.dataset.state = "info";
    try {
      const response = await fetch("/api/auth/change-password", {
        method: "POST",
        credentials: "same-origin",
        headers: { accept: "application/json", "content-type": "application/json" },
        body: JSON.stringify({
          current_password: currentPasswordInput.value,
          new_password: newPasswordInput.value,
        }),
      });
      let result;
      try {
        result = await response.json();
      } catch {
        throw new Error("密码服务返回了无效响应。");
      }
      if (!response.ok || result.ok !== true) {
        const messages = {
          current_password_invalid: "当前密码不正确。",
          new_password_policy_violation: "新密码不符合密码策略。",
          password_change_unavailable: "密码修改服务暂时不可用；可能是生产 KDF 门禁或数据库服务未就绪。",
          password_change_conflict: "账号凭据或当前会话已变化，请重新登录后重试。",
          authentication_unavailable: "认证服务暂时不可用，请稍后重试。",
        };
        throw new Error(messages[result.error] || result.error || ("修改密码失败（HTTP " + response.status + "）"));
      }
      currentPasswordInput.value = "";
      newPasswordInput.value = "";
      confirmPasswordInput.value = "";
      statusMessage.textContent = "密码已修改，旧会话已撤销。请使用新密码重新登录。";
      statusMessage.dataset.state = "success";
      window.location.assign("/login");
    } catch (error) {
      statusMessage.textContent = error instanceof Error ? error.message : "修改密码失败，请重试。";
      statusMessage.dataset.state = "warning";
      submitButton.disabled = false;
    }
  });
}

// 页面导航仅使用当前服务器认证响应；KDF 门禁不会被前端导航逻辑绕过。
(async function enforceSessionNavigation() {
  const path = window.location.pathname;
  const onLoginPage = path === "/login";
  const onSetupPage = path === "/setup";
  try {
    const response = await fetch("/api/auth/session", {
      method: "GET",
      credentials: "same-origin",
      headers: { accept: "application/json" },
      cache: "no-store",
    });
    if (response.status === 401) {
      if (!onLoginPage && !onSetupPage) window.location.replace("/login");
      return;
    }
    if (!response.ok) return;

    const result = await response.json();
    if (result.ok !== true) {
      if (!onLoginPage && !onSetupPage) window.location.replace("/login");
      return;
    }
    if (result.next_action === "change_password" && path !== "/change-password") {
      window.location.replace("/change-password");
      return;
    }
    if (onLoginPage || onSetupPage) {
      window.location.replace(result.next_action === "change_password" ? "/change-password" : "/");
    }
  } catch {
    // 认证状态查询不可用时不猜测身份；业务 API 自身继续 fail closed。
  }
})();

const logoutButton = document.querySelector("#logout-button");
const logoutMessage = document.querySelector("#logout-message");
const changePasswordLink = document.querySelector("#change-password-link");

if (logoutButton && logoutMessage) {
  let logoutInFlight = false;

  async function revealLogoutForAuthenticatedSession() {
    try {
      const response = await fetch("/api/auth/session", {
        method: "GET",
        credentials: "same-origin",
        headers: { accept: "application/json" },
      });
      if (!response.ok) return;

      const result = await response.json();
      logoutButton.hidden = result.ok !== true;
      if (changePasswordLink) {
        changePasswordLink.hidden = result.ok !== true || result.next_action === "change_password";
      }
    } catch {
      // Session 状态查询失败时保持隐藏；不根据 Cookie 是否存在推断身份。
      logoutButton.hidden = true;
      if (changePasswordLink) changePasswordLink.hidden = true;
    }
  }

  logoutButton.addEventListener("click", async () => {
    if (logoutInFlight || !window.confirm("确认退出当前账号？")) return;

    logoutInFlight = true;
    logoutButton.disabled = true;
    logoutMessage.hidden = true;
    logoutMessage.textContent = "";

    try {
      const response = await fetch("/api/auth/logout", {
        method: "POST",
        credentials: "same-origin",
      });
      const result = await response.json();
      if (!response.ok || result.ok !== true) {
        throw new Error(result.error || `退出登录失败（HTTP ${response.status}）`);
      }

      window.location.assign("/");
    } catch (error) {
      logoutMessage.textContent =
        error instanceof Error ? error.message : "退出登录失败，请重试。";
      logoutMessage.hidden = false;
      logoutButton.disabled = false;
      logoutInFlight = false;
    }
  });

  void revealLogoutForAuthenticatedSession();
}

const dashboard = document.querySelector("#dashboard-metrics");
const dashboardMessage = document.querySelector("#dashboard-message");

if (dashboard && dashboardMessage) {
  async function loadDashboard() {
    dashboardMessage.textContent = "正在读取个人工作台…";
    try {
      const response = await fetch("/api/analytics/personal", {
        method: "GET",
        credentials: "same-origin",
        headers: { accept: "application/json" },
      });

      if (response.status === 401) {
        dashboardMessage.textContent = "当前没有有效登录会话。认证服务完成前，工作台不会展示真实统计。";
        dashboardMessage.dataset.state = "warning";
        return;
      }

      if (response.status === 403) {
        dashboardMessage.textContent = "当前账号没有查看个人工作台的权限。";
        dashboardMessage.dataset.state = "error";
        return;
      }

      if (!response.ok) {
        throw new Error(`工作台查询失败（HTTP ${response.status}）`);
      }

      const result = await response.json();
      if (!result.ok || !result.summary) {
        throw new Error(result.error || "工作台统计暂时不可用");
      }

      for (const [key, value] of Object.entries(result.summary)) {
        const target = dashboard.querySelector(`[data-summary="${key}"]`);
        if (target) target.textContent = String(value);
      }
      dashboardMessage.textContent = "统计数据已按当前登录用户的权限范围加载。";
      dashboardMessage.dataset.state = "success";
    } catch (error) {
      dashboardMessage.textContent = error instanceof Error ? error.message : "工作台统计暂时不可用。";
      dashboardMessage.dataset.state = "error";
    }
  }

  loadDashboard();
}

const listBody = document.querySelector("#task-list-body");
const statusFilter = document.querySelector("#task-status");
const teamFilter = document.querySelector("#task-team");
const projectFilter = document.querySelector("#task-project");
const priorityFilter = document.querySelector("#task-priority");
const dueDateFromFilter = document.querySelector("#task-due-date-from");
const dueDateToFilter = document.querySelector("#task-due-date-to");
const dueDateClearButton = document.querySelector("#task-due-date-clear");
const dueDateFilterHint = document.querySelector("#task-due-date-hint");
const message = document.querySelector("#task-list-message");
const loadMoreButton = document.querySelector("#task-load-more");

if (listBody && statusFilter && teamFilter && projectFilter && priorityFilter
  && dueDateFromFilter && dueDateToFilter && dueDateClearButton && dueDateFilterHint
  && message && loadMoreButton) {
  let nextCursor = null;
  let loading = false;
  let pendingReload = false;
  let queryVersion = 0;
  let dueDateReloadTimer = null;

  const statusLabels = {
    todo: "待处理",
    in_progress: "进行中",
    blocked: "已阻塞",
    review: "待验收",
    done: "已完成",
    cancelled: "已取消",
  };

  const priorityLabels = {
    urgent: "紧急",
    high: "高",
    normal: "普通",
    low: "低",
  };

  function setMessage(text, state = "info") {
    message.textContent = text;
    message.dataset.state = state;
  }

  function appendCell(row, value) {
    const cell = document.createElement("td");
    cell.textContent = value == null || value === "" ? "—" : String(value);
    row.append(cell);
    return cell;
  }

  function renderTask(task) {
    const row = document.createElement("tr");
    appendCell(row, task.task_no);

    const titleCell = document.createElement("td");
    titleCell.classList.add("task-title-cell");
    const titleLink = document.createElement("a");
    titleLink.className = "task-title-link";
    titleLink.href = `/tasks/${encodeURIComponent(task.id)}`;
    titleLink.textContent = task.title;
    titleCell.append(titleLink);
    row.append(titleCell);

    const statusCell = appendCell(row, statusLabels[task.status] ?? task.status);
    statusCell.dataset.status = task.status;

    appendCell(row, priorityLabels[task.priority] ?? task.priority);

    const progressCell = document.createElement("td");
    const progress = document.createElement("progress");
    progress.max = 100;
    progress.value = Math.max(0, Math.min(100, Number(task.progress) || 0));
    progress.setAttribute("aria-label", `任务进度 ${progress.value}%`);
    const progressText = document.createElement("span");
    progressText.textContent = `${progress.value}%`;
    progressCell.append(progress, progressText);
    row.append(progressCell);

    appendCell(row, task.due_date);
    return row;
  }

  async function loadTasks({ append = false } = {}) {
    if (loading) {
      if (!append) pendingReload = true;
      return;
    }
    const requestVersion = queryVersion;
    loading = true;
    if (!append) nextCursor = null;
    loadMoreButton.disabled = true;
    setMessage(append ? "正在加载更多任务…" : "正在加载任务…");

    const body = {
      team_id: teamFilter.value ? Number(teamFilter.value) : null,
      project_id: projectFilter.value ? Number(projectFilter.value) : null,
      assignee_id: null,
      mine_only: true,
      status: statusFilter.value || null,
      priority: priorityFilter.value || null,
      due_date_from: dueDateFromFilter.value || null,
      due_date_to: dueDateToFilter.value || null,
      cursor_updated_at: append ? nextCursor?.updated_at ?? null : null,
      cursor_id: append ? nextCursor?.id ?? null : null,
      limit: 30,
    };

    try {
      const response = await fetch("/api/tasks/query", {
        method: "POST",
        credentials: "same-origin",
        headers: { "content-type": "application/json" },
        body: JSON.stringify(body),
      });

      // 筛选条件已变化时，丢弃旧请求响应，避免旧结果短暂覆盖新筛选结果。
      if (requestVersion !== queryVersion) return;

      if (response.status === 401) {
        if (!append) listBody.replaceChildren();
        nextCursor = null;
        loadMoreButton.hidden = true;
        setMessage("当前没有有效登录会话。认证服务完成前，任务数据不会展示。", "warning");
        return;
      }

      if (response.status === 403) {
        if (!append) listBody.replaceChildren();
        nextCursor = null;
        loadMoreButton.hidden = true;
        setMessage("当前账号没有查看这些任务的权限。", "error");
        return;
      }

      if (!response.ok) {
        throw new Error(`任务查询失败（HTTP ${response.status}）`);
      }

      const result = await response.json();
      if (requestVersion !== queryVersion) return;
      if (!result.ok) {
        throw new Error(result.error || "任务查询失败");
      }

      const rows = result.tasks.map(renderTask);
      if (append) {
        listBody.append(...rows);
      } else {
        listBody.replaceChildren(...rows);
      }

      nextCursor = result.next_cursor;
      loadMoreButton.hidden = !nextCursor;
      setMessage(rows.length === 0 && !append ? "当前筛选条件下没有任务。" : `已加载 ${listBody.children.length} 条任务。`);
    } catch (error) {
      if (requestVersion === queryVersion) {
        if (!append) listBody.replaceChildren();
        nextCursor = null;
        loadMoreButton.hidden = true;
        setMessage(error instanceof Error ? error.message : "任务查询暂时不可用。", "error");
      }
    } finally {
      loading = false;
      if (pendingReload) {
        pendingReload = false;
        void loadTasks();
      } else {
        loadMoreButton.disabled = !nextCursor;
      }
    }
  }

  async function loadTaskFilters() {
    try {
      const [teamsResult, projectsResult] = await Promise.all([
        requestDirectoryJson("/api/teams"),
        requestDirectoryJson("/api/projects"),
      ]);
      for (const team of teamsResult.teams) {
        const option = document.createElement("option");
        option.value = String(team.id);
        option.textContent = team.name;
        teamFilter.append(option);
      }
      for (const project of projectsResult.projects) {
        const option = document.createElement("option");
        option.value = String(project.id);
        option.textContent = project.name;
        projectFilter.append(option);
      }
    } catch (error) {
      setMessage(
        error instanceof Error ? "筛选项加载失败：" + error.message : "团队和项目筛选项暂时不可用。",
        error?.status === 401 ? "warning" : "error",
      );
    }
  }

  // 任务创建表单只提交当前页面可选的团队；负责人由服务端按自主创建规则确定。
  const createPanel = document.createElement("section");
  createPanel.className = "detail-card task-create-panel";
  const createHeading = document.createElement("h2");
  createHeading.textContent = "创建任务";
  const createMessage = document.createElement("p");
  createMessage.className = "dashboard-message";
  createMessage.setAttribute("role", "status");
  createMessage.setAttribute("aria-live", "polite");
  createMessage.textContent = "正在读取可用团队…";
  const createForm = document.createElement("form");
  createForm.className = "task-create-form";
  const createField = (labelText, control) => {
    const wrapper = document.createElement("label");
    wrapper.className = "task-form-field";
    const caption = document.createElement("span");
    caption.textContent = labelText;
    wrapper.append(caption, control);
    createForm.append(wrapper);
    return control;
  };
  const teamSelect = document.createElement("select");
  teamSelect.required = true;
  teamSelect.name = "team_id";
  createField("所属团队", teamSelect);
  const projectSelect = document.createElement("select");
  projectSelect.name = "project_id";
  const noProject = document.createElement("option");
  noProject.value = "";
  noProject.textContent = "不关联项目";
  projectSelect.append(noProject);
  createField("所属项目", projectSelect);
  const assigneeSelect = document.createElement("select");
  assigneeSelect.name = "assignee_id";
  const selfAssignee = document.createElement("option");
  selfAssignee.value = "";
  selfAssignee.textContent = "由我负责（自主创建）";
  assigneeSelect.append(selfAssignee);
  createField("负责人", assigneeSelect);
  const titleInput = document.createElement("input");
  titleInput.type = "text";
  titleInput.name = "title";
  titleInput.required = true;
  titleInput.maxLength = 200;
  titleInput.placeholder = "输入任务标题";
  createField("任务标题", titleInput);
  const descriptionInput = document.createElement("textarea");
  descriptionInput.name = "description";
  descriptionInput.rows = 3;
  descriptionInput.maxLength = 10000;
  descriptionInput.placeholder = "补充任务背景和交付要求（可选）";
  createField("任务描述", descriptionInput);
  const prioritySelect = document.createElement("select");
  prioritySelect.name = "priority";
  for (const [value, label] of [["normal", "普通"], ["low", "低"], ["high", "高"], ["urgent", "紧急"]]) {
    const option = document.createElement("option");
    option.value = value;
    option.textContent = label;
    prioritySelect.append(option);
  }
  createField("优先级", prioritySelect);
  const dueDateInput = document.createElement("input");
  dueDateInput.type = "date";
  dueDateInput.name = "due_date";
  createField("截止日期", dueDateInput);
  const estimateInput = document.createElement("input");
  estimateInput.type = "number";
  estimateInput.name = "estimate_minutes";
  estimateInput.min = "1";
  estimateInput.max = "1000000";
  estimateInput.placeholder = "分钟，可留空";
  createField("预计工时（分钟）", estimateInput);
  const createButton = document.createElement("button");
  createButton.type = "submit";
  createButton.textContent = "创建任务";
  createForm.append(createButton);

  let taskTargetsRequestVersion = 0;
  let projectAssigneeRequestVersion = 0;

  async function refreshTaskTargets() {
    const requestVersion = ++taskTargetsRequestVersion;
    projectAssigneeRequestVersion += 1;
    const teamId = Number(teamSelect.value);
    projectSelect.replaceChildren(noProject);
    assigneeSelect.replaceChildren(selfAssignee);
    if (!Number.isSafeInteger(teamId) || teamId <= 0) return;
    try {
      const [teamMembers, projects] = await Promise.all([
        requestDirectoryJson("/api/teams/" + encodeURIComponent(teamId) + "/members"),
        requestDirectoryJson("/api/projects"),
      ]);
      if (requestVersion !== taskTargetsRequestVersion || Number(teamSelect.value) !== teamId) return;
      const availableProjects = projects.projects.filter((project) => Number(project.team_id) === teamId);
      for (const project of availableProjects) {
        const option = document.createElement("option");
        option.value = String(project.id);
        option.textContent = project.name;
        projectSelect.append(option);
      }
      for (const member of teamMembers.members) {
        const option = document.createElement("option");
        option.value = String(member.id);
        option.textContent = member.display_name;
        assigneeSelect.append(option);
      }
      createMessage.textContent = "可自主创建，也可在服务端授权范围内指定团队成员为负责人。";
      createMessage.dataset.state = "info";
    } catch (error) {
      if (requestVersion === taskTargetsRequestVersion) {
        createMessage.textContent = error instanceof Error ? error.message : "团队成员列表暂时不可用。";
        createMessage.dataset.state = error?.status === 401 ? "warning" : "error";
      }
    }
  }

  projectSelect.addEventListener("change", async () => {
    const requestVersion = ++projectAssigneeRequestVersion;
    const projectId = Number(projectSelect.value);
    if (!projectId) {
      await refreshTaskTargets();
      return;
    }
    try {
      const result = await requestDirectoryJson("/api/projects/" + encodeURIComponent(projectId) + "/members");
      if (requestVersion !== projectAssigneeRequestVersion || Number(projectSelect.value) !== projectId) return;
      assigneeSelect.replaceChildren(selfAssignee);
      for (const member of result.members) {
        const option = document.createElement("option");
        option.value = String(member.id);
        option.textContent = member.display_name;
        assigneeSelect.append(option);
      }
    } catch (error) {
      if (requestVersion === projectAssigneeRequestVersion) {
        createMessage.textContent = error instanceof Error ? error.message : "项目成员列表暂时不可用。";
        createMessage.dataset.state = error?.status === 401 ? "warning" : "error";
      }
    }
  });
  teamSelect.addEventListener("change", refreshTaskTargets);

  createForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!createForm.reportValidity()) return;
    createButton.disabled = true;
    createMessage.textContent = "正在提交任务…";
    createMessage.dataset.state = "info";
    const estimate = estimateInput.value.trim();
    try {
      const result = await postDirectoryJson("/api/tasks", {
        team_id: Number(teamSelect.value),
        project_id: projectSelect.value ? Number(projectSelect.value) : null,
        assignee_id: assigneeSelect.value ? Number(assigneeSelect.value) : null,
        title: titleInput.value.trim(),
        description: descriptionInput.value.trim() || null,
        priority: prioritySelect.value,
        start_date: null,
        due_date: dueDateInput.value || null,
        estimate_minutes: estimate ? Number(estimate) : null,
      });
      createForm.reset();
      createMessage.textContent = `任务 ${result.task?.task_no ?? ""} 已创建；负责人由服务端按当前权限和请求确定。`;
      createMessage.dataset.state = "success";
      await loadTasks();
    } catch (error) {
      createMessage.textContent = error instanceof Error ? error.message : "任务创建失败。";
      createMessage.dataset.state = error?.status === 401 ? "warning" : "error";
    } finally {
      createButton.disabled = false;
    }
  });
  createPanel.append(createHeading, createMessage, createForm);
  listBody.closest(".task-panel")?.prepend(createPanel);

  (async () => {
    try {
      const result = await requestDirectoryJson("/api/teams");
      for (const team of result.teams) {
        const option = document.createElement("option");
        option.value = String(team.id);
        option.textContent = team.name;
        teamSelect.append(option);
      }
      if (result.teams.length === 0) {
        createMessage.textContent = "当前账号没有可创建任务的团队。";
        createButton.disabled = true;
      } else {
        await refreshTaskTargets();
      }
    } catch (error) {
      createMessage.textContent = error instanceof Error ? error.message : "团队列表暂时不可用。";
      createMessage.dataset.state = error?.status === 401 ? "warning" : "error";
      createButton.disabled = true;
    }
  })();

  function reloadTasks() {
    if (dueDateReloadTimer !== null) {
      window.clearTimeout(dueDateReloadTimer);
      dueDateReloadTimer = null;
    }
    queryVersion += 1;
    void loadTasks();
  }

  function scheduleDueDateReload() {
    queryVersion += 1;
    const requestVersion = queryVersion;
    if (dueDateReloadTimer !== null) window.clearTimeout(dueDateReloadTimer);
    dueDateFilterHint.hidden = !dueDateFromFilter.value && !dueDateToFilter.value;
    dueDateReloadTimer = window.setTimeout(() => {
      dueDateReloadTimer = null;
      if (requestVersion === queryVersion) void loadTasks();
    }, 250);
  }

  dueDateFromFilter.addEventListener("input", scheduleDueDateReload);
  dueDateToFilter.addEventListener("input", scheduleDueDateReload);
  dueDateClearButton.addEventListener("click", () => {
    dueDateFromFilter.value = "";
    dueDateToFilter.value = "";
    dueDateFilterHint.hidden = true;
    reloadTasks();
  });

  statusFilter.addEventListener("change", reloadTasks);
  teamFilter.addEventListener("change", reloadTasks);
  projectFilter.addEventListener("change", reloadTasks);
  priorityFilter.addEventListener("change", reloadTasks);
  loadMoreButton.addEventListener("click", () => loadTasks({ append: true }));
  void loadTaskFilters();
  loadTasks();
}


const teamDirectory = document.querySelector("#team-directory");
const teamMessage = document.querySelector("#team-directory-message");
const projectDirectory = document.querySelector("#project-directory");
const projectMessage = document.querySelector("#project-directory-message");

async function requestDirectoryJson(url) {
  const response = await fetch(url, {
    method: "GET",
    credentials: "same-origin",
    headers: { accept: "application/json" },
  });

  if (response.status === 401 || response.status === 403) {
    const error = new Error(response.status === 401 ? "当前没有有效登录会话。" : "当前账号没有访问该资源的权限。");
    error.status = response.status;
    throw error;
  }

  if (!response.ok) {
    throw new Error(`请求失败（HTTP ${response.status}）`);
  }

  const result = await response.json();
  if (!result.ok) {
    throw new Error(result.error || "数据暂时不可用");
  }
  return result;
}

async function postDirectoryJson(url, body) {
  const response = await fetch(url, {
    method: "POST",
    credentials: "same-origin",
    headers: { accept: "application/json", "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  let result;
  try { result = await response.json(); }
  catch { throw new Error("请求失败（HTTP " + response.status + "）"); }
  if (response.status === 401 || response.status === 403) {
    const error = new Error(response.status === 401 ? "当前没有有效登录会话。" : "当前账号没有执行此操作的权限。");
    error.status = response.status;
    throw error;
  }
  if (!response.ok || !result.ok) {
    const error = new Error(result.error || "请求失败（HTTP " + response.status + "）");
    error.status = response.status;
    throw error;
  }
  return result;
}
async function patchDirectoryJson(url, body) {
  const response = await fetch(url, {
    method: "PATCH",
    credentials: "same-origin",
    headers: { accept: "application/json", "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  let result;
  try { result = await response.json(); }
  catch { throw new Error("请求失败（HTTP " + response.status + "）"); }
  if (response.status === 401 || response.status === 403) {
    const error = new Error(response.status === 401 ? "当前没有有效登录会话。" : "当前账号没有执行此操作的权限。");
    error.status = response.status;
    throw error;
  }
  if (!response.ok || result.ok !== true) {
    const error = new Error(result.error || "请求失败（HTTP " + response.status + "）");
    error.status = response.status;
    throw error;
  }
  return result;
}

let resourcePermissionsPromise;
let activeResourceUsersPromise;
async function resourcePermissions() {
  if (!resourcePermissionsPromise) {
    resourcePermissionsPromise = fetch("/api/me/permissions", {
      method: "GET",
      credentials: "same-origin",
      headers: { accept: "application/json" },
    }).then(async (response) => {
      if (!response.ok) {
        const error = new Error(response.status === 401 ? "当前没有有效登录会话。" : "权限信息暂时不可用。");
        error.status = response.status;
        throw error;
      }
      const result = await response.json();
      return Array.isArray(result.permissions) ? result.permissions : [];
    });
  }
  return resourcePermissionsPromise;
}
function resourceHasDirectPermission(grants, key, scopeType, scopeId = null) {
  return grants.some((grant) =>
    grant.source === "direct"
    && grant.permission_key === key
    && grant.scope_type === scopeType
    && (scopeType === "global"
      ? grant.scope_id == null
      : Number(grant.scope_id) === Number(scopeId))
  );
}
function resourceIsAdmin(grants) {
  return resourceHasDirectPermission(grants, "system:admin", "global");
}
async function activeResourceUsers() {
  if (!activeResourceUsersPromise) {
    activeResourceUsersPromise = requestDirectoryJson("/api/admin/users?status=active&limit=100")
      .then((result) => Array.isArray(result.users) ? result.users : []);
  }
  return activeResourceUsersPromise;
}
function fillResourceSelect(select, values, label, emptyLabel) {
  select.replaceChildren();
  const empty = document.createElement("option");
  empty.value = "";
  empty.textContent = emptyLabel;
  select.append(empty);
  for (const item of values) {
    const option = document.createElement("option");
    option.value = String(item.id);
    option.textContent = label(item);
    select.append(option);
  }
}
function resourceStatusLabel(status) {
  return status === "archived" ? "已归档" : "有效";
}
function resourceStatusNode(status) {
  const node = document.createElement("p");
  node.className = "directory-hint";
  node.textContent = "资源状态：" + resourceStatusLabel(status);
  return node;
}
function resourceButton(label, onClick, destructive = false) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = destructive ? "directory-action is-danger" : "directory-action";
  button.textContent = label;
  button.addEventListener("click", onClick);
  return button;
}
function resourceEditorForm(name, description, onSave) {
  const form = document.createElement("form");
  form.className = "task-create-form";
  const nameLabel = document.createElement("label");
  nameLabel.className = "task-form-field";
  const nameCaption = document.createElement("span");
  nameCaption.textContent = "名称";
  const nameInput = document.createElement("input");
  nameInput.maxLength = 120;
  nameInput.required = true;
  nameInput.value = name;
  nameLabel.append(nameCaption, nameInput);
  const descriptionLabel = document.createElement("label");
  descriptionLabel.className = "task-form-field";
  const descriptionCaption = document.createElement("span");
  descriptionCaption.textContent = "说明";
  const descriptionInput = document.createElement("textarea");
  descriptionInput.maxLength = 2000;
  descriptionInput.rows = 2;
  descriptionInput.value = description || "";
  descriptionLabel.append(descriptionCaption, descriptionInput);
  const save = document.createElement("button");
  save.type = "submit";
  save.textContent = "保存修改";
  const status = document.createElement("p");
  status.className = "dashboard-message";
  status.setAttribute("role", "status");
  status.setAttribute("aria-live", "polite");
  form.append(nameLabel, descriptionLabel, save, status);
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    save.disabled = true;
    status.textContent = "正在保存…";
    try {
      await onSave(nameInput.value, descriptionInput.value);
      status.textContent = "保存成功。";
      status.dataset.state = "success";
    } catch (error) {
      status.textContent = error instanceof Error ? error.message : "保存失败。";
      status.dataset.state = "error";
    } finally {
      save.disabled = false;
    }
  });
  return form;
}
function setDirectoryMessage(target, text, state = "info") {
  target.textContent = text;
  target.dataset.state = state;
}

function directoryError(target, error) {
  const state = error?.status === 401 ? "warning" : "error";
  setDirectoryMessage(
    target,
    error instanceof Error ? error.message : "数据暂时不可用。",
    state,
  );
}

function createDirectoryCard(title, key, description) {
  const card = document.createElement("article");
  card.className = "directory-card";

  const heading = document.createElement("h3");
  heading.textContent = title;
  card.append(heading);

  const code = document.createElement("p");
  code.className = "directory-key";
  code.textContent = key;
  card.append(code);

  if (description) {
    const summary = document.createElement("p");
    summary.className = "directory-description";
    summary.textContent = description;
    card.append(summary);
  }

  return card;
}

if (teamDirectory && teamMessage) {
  async function loadTeamMembers(team, detail, button) {
    button.disabled = true;
    detail.textContent = "正在读取团队成员与汇报关系…";
    try {
      const result = await requestDirectoryJson("/api/teams/" + encodeURIComponent(team.id) + "/members");
      const nodes = new Map(result.members.map((member) => [Number(member.id), { ...member, children: [] }]));
      const roots = [];
      let managerReferenceOutsideTeamCount = 0;
      let selfManagerReferenceCount = 0;
      for (const node of nodes.values()) {
        const parent = node.manager_id == null ? null : nodes.get(Number(node.manager_id));
        if (parent && Number(parent.id) !== Number(node.id)) parent.children.push(node);
        else {
          roots.push(node);
          if (node.manager_id != null) {
            if (Number(node.manager_id) === Number(node.id)) selfManagerReferenceCount += 1;
            else managerReferenceOutsideTeamCount += 1;
          }
        }
      }
      const visited = new Set();
      function renderMember(node) {
        if (visited.has(Number(node.id))) return null;
        visited.add(Number(node.id));
        const item = document.createElement("li");
        const name = document.createElement("strong");
        name.textContent = node.display_name;
        const meta = document.createElement("span");
        meta.className = "member-meta";
        meta.textContent = node.username + " · #" + node.id;
        item.append(name, meta);
        if (node.manager_id != null && Number(node.manager_id) === Number(node.id)) {
          const parentNote = document.createElement("span");
          parentNote.className = "member-meta";
          parentNote.textContent = "异常：直属上级指向本人";
          item.append(parentNote);
        } else if (node.manager_id != null && !nodes.has(Number(node.manager_id))) {
          const parentNote = document.createElement("span");
          parentNote.className = "member-meta";
          parentNote.textContent = "直属上级不在当前团队成员目录：#" + node.manager_id;
          item.append(parentNote);
        }
        if (node.children.length > 0) {
          const children = document.createElement("ul");
          for (const child of node.children) {
            const childItem = renderMember(child);
            if (childItem) children.append(childItem);
          }
          if (children.children.length > 0) item.append(children);
        }
        return item;
      }
      const tree = document.createElement("ul");
      tree.className = "organization-tree";
      for (const root of roots) {
        const item = renderMember(root);
        if (item) tree.append(item);
      }
      // 若数据中存在异常环，仍以 visited 防止递归；剩余节点作为孤立根节点展示。
      const cyclicOrOrphanedNodes = [...nodes.values()].filter(
        (node) => !visited.has(Number(node.id)),
      );
      for (const node of cyclicOrOrphanedNodes) {
        const item = renderMember(node);
        if (item) tree.append(item);
      }
      detail.replaceChildren(tree);
      if (
        managerReferenceOutsideTeamCount > 0
        || selfManagerReferenceCount > 0
        || cyclicOrOrphanedNodes.length > 0
      ) {
        const warning = document.createElement("p");
        warning.className = "dashboard-message";
        warning.dataset.state = "warning";
        warning.textContent =
          `组织关系提示：直属上级不在当前团队成员目录中的引用 ${managerReferenceOutsideTeamCount} 条，自指关系 ${selfManagerReferenceCount} 条，循环或孤立关系涉及 ${cyclicOrOrphanedNodes.length} 名成员。请管理员核对跨团队汇报关系及异常数据。`;
        detail.append(warning);
      }
      if (result.members.length === 0) detail.textContent = "当前团队没有有效成员。";
    } catch (error) {
      detail.textContent = error instanceof Error ? error.message : "团队成员暂时不可用。";
    } finally {
      button.disabled = false;
    }
  }

  async function loadTeamWorkload(team, detail, button) {
    button.disabled = true;
    detail.textContent = "正在读取成员工作量…";
    try {
      const result = await requestDirectoryJson(
        `/api/teams/${encodeURIComponent(team.id)}/analytics/workload`,
      );
      const table = document.createElement("table");
      table.className = "directory-table";
      const head = document.createElement("tr");
      for (const label of ["成员", "未完成任务", "阻塞", "预计工时（分钟）"]) {
        const cell = document.createElement("th");
        cell.textContent = label;
        head.append(cell);
      }
      const thead = document.createElement("thead");
      thead.append(head);
      table.append(thead);

      const tbody = document.createElement("tbody");
      for (const member of result.members) {
        const row = document.createElement("tr");
        for (const value of [
          member.display_name,
          member.active_task_count,
          member.blocked_count,
          member.estimated_minutes,
        ]) {
          const cell = document.createElement("td");
          cell.textContent = String(value);
          row.append(cell);
        }
        tbody.append(row);
      }
      table.append(tbody);
      detail.replaceChildren(table);
      if (result.members.length === 0) {
        detail.textContent = "当前团队没有可展示的成员工作量。";
      }
    } catch (error) {
      detail.textContent = error instanceof Error ? error.message : "团队工作量暂时不可用。";
    } finally {
      button.disabled = false;
    }
  }

  let teamDirectoryStatus = "active";
  const teamResourcePanel = document.querySelector("#team-resource-management");
  const teamResourceCreateForm = document.querySelector("#team-resource-create-form");
  const teamResourceKey = document.querySelector("#team-resource-key");
  const teamResourceName = document.querySelector("#team-resource-name");
  const teamResourceDescription = document.querySelector("#team-resource-description");
  const teamResourceManager = document.querySelector("#team-resource-manager");
  const teamResourceFilterForm = document.querySelector("#team-resource-filter-form");
  const teamResourceStatus = document.querySelector("#team-resource-status");
  const teamResourceActionMessage = document.querySelector("#team-resource-action-message");
  let teamResourceGrants = [];
  let teamResourceAdmin = false;
  let teamResourceUsers = [];

  async function initializeTeamResourceManagement() {
    try {
      teamResourceGrants = await resourcePermissions();
      teamResourceAdmin = resourceIsAdmin(teamResourceGrants);
      const canManageAnyTeam = teamResourceAdmin
        || teamResourceGrants.some((grant) =>
          grant.source === "direct" && grant.permission_key === "team:manage" && grant.scope_type === "team"
        );
      teamResourcePanel.hidden = !canManageAnyTeam;
      teamResourceCreateForm.hidden = !teamResourceAdmin;
      teamResourceFilterForm.hidden = !teamResourceAdmin;
      if (teamResourceAdmin) {
        teamResourceUsers = await activeResourceUsers();
        fillResourceSelect(
          teamResourceManager,
          teamResourceUsers,
          (user) => user.display_name + " · " + user.username,
          "选择初始经理",
        );
      }
      teamResourceCreateForm.addEventListener("submit", async (event) => {
        event.preventDefault();
        const button = document.querySelector("#team-resource-create-button");
        button.disabled = true;
        setDirectoryMessage(teamResourceActionMessage, "正在创建团队…");
        try {
          await postDirectoryJson("/api/teams", {
            team_key: teamResourceKey.value.trim(),
            name: teamResourceName.value.trim(),
            description: teamResourceDescription.value.trim() || null,
            initial_manager_id: Number(teamResourceManager.value),
          });
          teamResourceCreateForm.reset();
          fillResourceSelect(teamResourceManager, teamResourceUsers, (user) => user.display_name + " · " + user.username, "选择初始经理");
          setDirectoryMessage(teamResourceActionMessage, "团队创建成功。", "success");
          teamDirectoryStatus = "active";
          teamResourceStatus.value = "active";
          await loadTeams();
        } catch (error) {
          setDirectoryMessage(teamResourceActionMessage, error instanceof Error ? error.message : "创建团队失败。", "error");
        } finally {
          button.disabled = false;
        }
      });
      teamResourceFilterForm.addEventListener("submit", async (event) => {
        event.preventDefault();
        teamDirectoryStatus = teamResourceStatus.value === "archived" ? "archived" : "active";
        await loadTeams();
      });
    } catch (error) {
      teamResourcePanel.hidden = true;
      if (teamResourceActionMessage) directoryError(teamResourceActionMessage, error);
    }
  }

  async function loadTeams() {
    setDirectoryMessage(teamMessage, teamDirectoryStatus === "archived" ? "正在加载已归档团队…" : "正在加载授权团队…");
    try {
      const result = await requestDirectoryJson(
        teamDirectoryStatus === "archived" ? "/api/teams?status=archived" : "/api/teams",
      );
      const cards = result.teams.map((team) => {
        const card = createDirectoryCard(team.name, team.team_key, team.description);
        card.append(resourceStatusNode(team.status));
        if (team.status === "active") {
          const button = resourceButton("查看成员工作量", () => {});
          const detail = document.createElement("div");
          detail.className = "directory-detail";
          button.addEventListener("click", () => loadTeamWorkload(team, detail, button));
          const membersButton = resourceButton("查看组织关系", () => {});
          const membersDetail = document.createElement("div");
          membersDetail.className = "directory-detail";
          membersButton.addEventListener("click", () => loadTeamMembers(team, membersDetail, membersButton));
          card.append(button, detail, membersButton, membersDetail);
        }
        const canManageTeam = teamResourceAdmin
          || resourceHasDirectPermission(teamResourceGrants, "team:manage", "team", team.id);
        if (team.status === "active" && canManageTeam) {
          const editor = resourceEditorForm(team.name, team.description, async (name, description) => {
            await patchDirectoryJson("/api/teams/" + encodeURIComponent(team.id), {
              expected_version: team.version,
              name: name.trim(),
              description: description.trim() || null,
            });
            await loadTeams();
          });
          card.append(editor);
        }
        if (team.status === "active" && teamResourceAdmin) {
          card.append(resourceButton("归档团队", async () => {
            if (!window.confirm("归档团队将同时归档全部子项目，并永久终止该团队及子项目的成员关系、角色和代理授权。恢复时不会自动恢复旧成员与权限。确认归档？")) return;
            try {
              await postDirectoryJson("/api/teams/" + encodeURIComponent(team.id) + "/archive", {
                expected_version: team.version,
              });
              setDirectoryMessage(teamResourceActionMessage, "团队已归档，子项目和 Scope 授权已级联终止。", "success");
              await loadTeams();
            } catch (error) {
              setDirectoryMessage(teamResourceActionMessage, error instanceof Error ? error.message : "归档团队失败。", "error");
            }
          }, true));
        }
        if (team.status === "archived" && teamResourceAdmin) {
          const restoreForm = document.createElement("form");
          restoreForm.className = "task-create-form";
          const label = document.createElement("label");
          label.className = "task-form-field";
          const caption = document.createElement("span");
          caption.textContent = "指定新的初始团队经理";
          const select = document.createElement("select");
          select.required = true;
          fillResourceSelect(select, teamResourceUsers, (user) => user.display_name + " · " + user.username, "选择新的团队经理");
          label.append(caption, select);
          const button = document.createElement("button");
          button.type = "submit";
          button.textContent = "恢复团队";
          restoreForm.append(label, button);
          restoreForm.addEventListener("submit", async (event) => {
            event.preventDefault();
            button.disabled = true;
            try {
              await postDirectoryJson("/api/teams/" + encodeURIComponent(team.id) + "/restore", {
                expected_version: team.version,
                new_manager_id: Number(select.value),
              });
              setDirectoryMessage(teamResourceActionMessage, "团队已恢复，并已创建新的团队经理授权；子项目仍保持归档。", "success");
              await loadTeams();
            } catch (error) {
              setDirectoryMessage(teamResourceActionMessage, error instanceof Error ? error.message : "恢复团队失败。", "error");
            } finally {
              button.disabled = false;
            }
          });
          card.append(restoreForm);
        }
        return card;
      });
      teamDirectory.replaceChildren(...cards);
      setDirectoryMessage(
        teamMessage,
        cards.length === 0
          ? (teamDirectoryStatus === "archived" ? "没有可查看的归档团队。" : "当前账号没有可访问的团队。")
          : `已加载 ${cards.length} 个${teamDirectoryStatus === "archived" ? "归档" : "有效"}团队。`,
        "success",
      );
    } catch (error) {
      teamDirectory.replaceChildren();
      directoryError(teamMessage, error);
    }
  }

  void initializeTeamResourceManagement().then(loadTeams);
}


if (projectDirectory && projectMessage) {
  async function loadProjectMembers(project, detail, button) {
    button.disabled = true;
    detail.textContent = "正在读取项目成员…";
    try {
      const result = await requestDirectoryJson("/api/projects/" + encodeURIComponent(project.id) + "/members");
      const table = document.createElement("table");
      table.className = "directory-table";
      const head = document.createElement("tr");
      for (const label of ["成员", "账号", "直属上级 ID"]) {
        const cell = document.createElement("th");
        cell.textContent = label;
        head.append(cell);
      }
      const thead = document.createElement("thead");
      thead.append(head);
      table.append(thead);
      const tbody = document.createElement("tbody");
      for (const member of result.members) {
        const row = document.createElement("tr");
        for (const value of [member.display_name, member.username, member.manager_id ?? "—"]) {
          const cell = document.createElement("td");
          cell.textContent = String(value);
          row.append(cell);
        }
        tbody.append(row);
      }
      table.append(tbody);
      detail.replaceChildren(table);
      if (result.members.length === 0) detail.textContent = "当前项目没有有效成员。";
    } catch (error) {
      detail.textContent = error instanceof Error ? error.message : "项目成员暂时不可用。";
    } finally {
      button.disabled = false;
    }
  }

  async function loadProjectProgress(project, detail, button) {
    button.disabled = true;
    detail.textContent = "正在读取项目进度…";
    try {
      const result = await requestDirectoryJson(
        `/api/projects/${encodeURIComponent(project.id)}/analytics/progress`,
      );
      const summary = result.summary;
      if (!summary) {
        detail.textContent = "项目暂无可用进度数据。";
        return;
      }

      const rows = [
        ["有效任务", summary.active_task_count],
        ["已完成", summary.completed_task_count],
        ["已取消", summary.cancelled_task_count],
        ["任务完成率", summary.task_completion_percent == null ? "—" : `${summary.task_completion_percent}%`],
        ["预计工时覆盖率", summary.estimate_coverage_percent == null ? "—" : `${summary.estimate_coverage_percent}%`],
        ["工时加权进度", summary.weighted_progress_percent == null ? "—" : `${summary.weighted_progress_percent}%`],
      ];
      const list = document.createElement("dl");
      list.className = "directory-summary";
      for (const [label, value] of rows) {
        const term = document.createElement("dt");
        term.textContent = label;
        const description = document.createElement("dd");
        description.textContent = String(value);
        list.append(term, description);
      }
      detail.replaceChildren(list);
      if (summary.is_partial_estimate) {
        const note = document.createElement("p");
        note.className = "directory-hint";
        note.textContent = "部分任务未填写预计工时；工时加权进度仅代表已估算任务。";
        detail.append(note);
      }
    } catch (error) {
      detail.textContent = error instanceof Error ? error.message : "项目进度暂时不可用。";
    } finally {
      button.disabled = false;
    }
  }

  let projectDirectoryStatus = "active";
  const projectResourcePanel = document.querySelector("#project-resource-management");
  const projectResourceCreateForm = document.querySelector("#project-resource-create-form");
  const projectResourceTeam = document.querySelector("#project-resource-team");
  const projectResourceKey = document.querySelector("#project-resource-key");
  const projectResourceName = document.querySelector("#project-resource-name");
  const projectResourceDescription = document.querySelector("#project-resource-description");
  const projectResourceLeaderField = document.querySelector("#project-resource-leader-field");
  const projectResourceLeader = document.querySelector("#project-resource-leader");
  const projectResourceFilterForm = document.querySelector("#project-resource-filter-form");
  const projectResourceStatus = document.querySelector("#project-resource-status");
  const projectResourceActionMessage = document.querySelector("#project-resource-action-message");
  let projectResourceGrants = [];
  let projectResourceAdmin = false;
  let projectResourceTeams = [];

  async function updateProjectLeaderCandidates() {
    if (!projectResourceAdmin) return;
    const teamId = Number(projectResourceTeam.value);
    if (!teamId) {
      fillResourceSelect(projectResourceLeader, [], () => "", "不指定初始负责人");
      return;
    }
    try {
      const result = await requestDirectoryJson("/api/teams/" + encodeURIComponent(teamId) + "/members");
      fillResourceSelect(
        projectResourceLeader,
        result.members,
        (member) => member.display_name + " · " + member.username,
        "不指定初始负责人",
      );
    } catch (error) {
      setDirectoryMessage(projectResourceActionMessage, error instanceof Error ? error.message : "读取项目负责人候选失败。", "error");
    }
  }

  async function initializeProjectResourceManagement() {
    try {
      projectResourceGrants = await resourcePermissions();
      projectResourceAdmin = resourceIsAdmin(projectResourceGrants);
      const teamsResult = await requestDirectoryJson("/api/teams");
      projectResourceTeams = teamsResult.teams.filter((team) =>
        projectResourceAdmin || resourceHasDirectPermission(projectResourceGrants, "team:manage", "team", team.id)
      );
      const canCreateProject = projectResourceAdmin || projectResourceTeams.length > 0;
      const canManageAnyProject = canCreateProject || projectResourceGrants.some((grant) =>
        grant.source === "direct" && grant.permission_key === "project:manage" && grant.scope_type === "project"
      );
      projectResourcePanel.hidden = !canManageAnyProject;
      projectResourceCreateForm.hidden = !canCreateProject;
      projectResourceFilterForm.hidden = !canCreateProject;
      projectResourceLeaderField.hidden = !projectResourceAdmin;
      fillResourceSelect(projectResourceTeam, projectResourceTeams, (team) => team.name, "选择所属团队");
      if (projectResourceAdmin) await updateProjectLeaderCandidates();
      projectResourceTeam.addEventListener("change", updateProjectLeaderCandidates);
      projectResourceCreateForm.addEventListener("submit", async (event) => {
        event.preventDefault();
        const button = document.querySelector("#project-resource-create-button");
        button.disabled = true;
        setDirectoryMessage(projectResourceActionMessage, "正在创建项目…");
        try {
          const teamId = Number(projectResourceTeam.value);
          await postDirectoryJson("/api/teams/" + encodeURIComponent(teamId) + "/projects", {
            project_key: projectResourceKey.value.trim(),
            name: projectResourceName.value.trim(),
            description: projectResourceDescription.value.trim() || null,
            initial_project_leader_id: projectResourceAdmin && projectResourceLeader.value
              ? Number(projectResourceLeader.value)
              : null,
          });
          projectResourceCreateForm.reset();
          fillResourceSelect(projectResourceTeam, projectResourceTeams, (team) => team.name, "选择所属团队");
          fillResourceSelect(projectResourceLeader, [], () => "", "不指定初始负责人");
          setDirectoryMessage(projectResourceActionMessage, "项目创建成功。", "success");
          projectDirectoryStatus = "active";
          projectResourceStatus.value = "active";
          await loadProjects();
        } catch (error) {
          setDirectoryMessage(projectResourceActionMessage, error instanceof Error ? error.message : "创建项目失败。", "error");
        } finally {
          button.disabled = false;
        }
      });
      projectResourceFilterForm.addEventListener("submit", async (event) => {
        event.preventDefault();
        projectDirectoryStatus = projectResourceStatus.value === "archived" ? "archived" : "active";
        await loadProjects();
      });
    } catch (error) {
      projectResourcePanel.hidden = true;
      if (projectResourceActionMessage) directoryError(projectResourceActionMessage, error);
    }
  }

  async function loadProjects() {
    setDirectoryMessage(projectMessage, projectDirectoryStatus === "archived" ? "正在加载已归档项目…" : "正在加载授权项目…");
    try {
      const result = await requestDirectoryJson(
        projectDirectoryStatus === "archived" ? "/api/projects?status=archived" : "/api/projects",
      );
      const cards = result.projects.map((project) => {
        const card = createDirectoryCard(project.name, project.project_key, project.description);
        card.append(resourceStatusNode(project.status));
        if (project.status === "active") {
          const button = resourceButton("查看项目进度", () => {});
          const detail = document.createElement("div");
          detail.className = "directory-detail";
          button.addEventListener("click", () => loadProjectProgress(project, detail, button));
          const membersButton = resourceButton("查看项目成员", () => {});
          const membersDetail = document.createElement("div");
          membersDetail.className = "directory-detail";
          membersButton.addEventListener("click", () => loadProjectMembers(project, membersDetail, membersButton));
          card.append(button, detail, membersButton, membersDetail);
        }
        const isTeamManager = resourceHasDirectPermission(projectResourceGrants, "team:manage", "team", project.team_id);
        const isProjectManager = resourceHasDirectPermission(projectResourceGrants, "project:manage", "project", project.id);
        const canManageProject = projectResourceAdmin || isTeamManager || isProjectManager;
        if (project.status === "active" && canManageProject) {
          const editor = resourceEditorForm(project.name, project.description, async (name, description) => {
            await patchDirectoryJson("/api/projects/" + encodeURIComponent(project.id), {
              expected_version: project.version,
              name: name.trim(),
              description: description.trim() || null,
            });
            await loadProjects();
          });
          card.append(editor);
        }
        if (project.status === "active" && canManageProject) {
          card.append(resourceButton("归档项目", async () => {
            if (!window.confirm("归档项目将永久终止其成员关系、项目角色和相关代理授权；历史任务与事件会保留，恢复后需要重新加入成员和角色。确认归档？")) return;
            try {
              await postDirectoryJson("/api/projects/" + encodeURIComponent(project.id) + "/archive", {
                expected_version: project.version,
              });
              setDirectoryMessage(projectResourceActionMessage, "项目已归档，原成员和 Scope 授权已永久终止。", "success");
              await loadProjects();
            } catch (error) {
              setDirectoryMessage(projectResourceActionMessage, error instanceof Error ? error.message : "归档项目失败。", "error");
            }
          }, true));
        }
        if (project.status === "archived" && (projectResourceAdmin || isTeamManager)) {
          card.append(resourceButton("恢复项目", async () => {
            if (!window.confirm("恢复项目只恢复资源状态，不会恢复历史成员、角色或代理；请在恢复后重新配置成员和角色。确认恢复？")) return;
            try {
              await postDirectoryJson("/api/projects/" + encodeURIComponent(project.id) + "/restore", {
                expected_version: project.version,
              });
              setDirectoryMessage(projectResourceActionMessage, "项目已恢复；原成员和授权保持撤销。", "success");
              await loadProjects();
            } catch (error) {
              setDirectoryMessage(projectResourceActionMessage, error instanceof Error ? error.message : "恢复项目失败。", "error");
            }
          }));
        }
        return card;
      });
      projectDirectory.replaceChildren(...cards);
      setDirectoryMessage(
        projectMessage,
        cards.length === 0
          ? (projectDirectoryStatus === "archived" ? "没有可查看的归档项目。" : "当前账号没有可访问的项目。")
          : `已加载 ${cards.length} 个${projectDirectoryStatus === "archived" ? "归档" : "有效"}项目。`,
        "success",
      );
    } catch (error) {
      projectDirectory.replaceChildren();
      directoryError(projectMessage, error);
    }
  }

  void initializeProjectResourceManagement().then(loadProjects);
}



const taskDetail = document.querySelector("#task-detail");
if (taskDetail) {
  const taskId = Number(taskDetail.dataset.taskId);
  const detailStatusLabels = {
    todo: "待处理",
    in_progress: "进行中",
    blocked: "已阻塞",
    review: "待验收",
    done: "已完成",
    cancelled: "已取消",
  };
  const detailPriorityLabels = {
    urgent: "紧急",
    high: "高",
    normal: "普通",
    low: "低",
  };
  const message = document.querySelector("#task-detail-message");
  const summary = document.querySelector("#task-detail-summary");
  const eventsList = document.querySelector("#task-events");
  const updatesList = document.querySelector("#task-updates");

  const formatTime = (value) => {
    if (value == null) return "—";
    const date = new Date(Number(value));
    return Number.isNaN(date.getTime()) ? "—" : date.toLocaleString("zh-CN");
  };

  function appendDetailField(list, label, value) {
    const term = document.createElement("dt");
    term.textContent = label;
    const description = document.createElement("dd");
    description.textContent = value == null || value === "" ? "—" : String(value);
    list.append(term, description);
  }

  async function getTaskJson(url, options = {}) {
    const response = await fetch(url, { credentials: "same-origin", ...options });
    if (!response.ok) {
      const error = new Error(
        response.status === 401 ? "当前没有有效登录会话。"
          : response.status === 403 ? "当前账号没有查看该任务的权限。"
            : response.status === 404 ? "任务不存在或当前账号无权访问。"
              : `任务查询失败（HTTP ${response.status}）`,
      );
      error.status = response.status;
      throw error;
    }
    const result = await response.json();
    if (!result.ok) throw new Error(result.error || "任务查询失败");
    return result;
  }

  async function loadTaskDetail() {
    if (!Number.isSafeInteger(taskId) || taskId <= 0) {
      message.textContent = "任务编号无效。";
      message.dataset.state = "error";
      return;
    }

    message.textContent = "正在加载任务详情、事件和进度记录…";
    try {
      const detail = await getTaskJson(`/api/tasks/${encodeURIComponent(taskId)}`);
      if (!detail.task) throw new Error("任务详情为空");
      const task = detail.task;

      const title = document.createElement("h2");
      title.className = "detail-title";
      title.textContent = task.title;
      const number = document.createElement("p");
      number.className = "directory-key";
      number.textContent = task.task_no;
      const description = document.createElement("p");
      description.className = "detail-description";
      description.textContent = task.description || "暂无任务描述。";
      const fields = document.createElement("dl");
      fields.className = "detail-summary";
      for (const [label, value] of [
        ["状态", detailStatusLabels[task.status] ?? task.status],
        ["优先级", detailPriorityLabels[task.priority] ?? task.priority],
        ["进度", `${task.progress}%`],
        ["负责人", task.assignee_name],
        ["创建人", task.creator_name],
        ["参与角色", task.collaboration_role === "collaborator"
          ? "协作者"
          : task.collaboration_role === "observer" ? "观察者" : "—"],
        ["团队", task.team_name],
        ["项目", task.project_name ?? "未关联项目"],
        ["开始日期", task.start_date],
        ["截止日期", task.due_date],
        ["预计工时（分钟）", task.estimate_minutes],
        ["需要验收", task.requires_review ? "是" : "否"],
        ["最后更新", formatTime(task.updated_at)],
      ]) appendDetailField(fields, label, value);

      summary.replaceChildren(title, number, description, fields);

      // 进度更新使用详情响应中的 version，避免客户端覆盖并发修改。
      taskDetail.querySelector("#task-progress-form")?.remove();
      const progressPanel = document.createElement("section");
      progressPanel.className = "detail-card task-progress-panel";
      progressPanel.id = "task-progress-form";
      const progressHeading = document.createElement("h2");
      progressHeading.textContent = "提交工作进展";
      const progressMessage = document.createElement("p");
      progressMessage.className = "dashboard-message";
      progressMessage.setAttribute("role", "status");
      progressMessage.setAttribute("aria-live", "polite");
      progressMessage.textContent = "提交后将写入任务进度历史。";
      const progressForm = document.createElement("form");
      progressForm.className = "task-create-form";
      const addProgressField = (labelText, control) => {
        const wrapper = document.createElement("label");
        wrapper.className = "task-form-field";
        const caption = document.createElement("span");
        caption.textContent = labelText;
        wrapper.append(caption, control);
        progressForm.append(wrapper);
      };
      const progressInput = document.createElement("input");
      progressInput.type = "number";
      progressInput.name = "progress";
      progressInput.min = "0";
      progressInput.max = "100";
      progressInput.required = true;
      progressInput.value = String(task.progress);
      addProgressField("当前进度（0–100）", progressInput);
      const contentInput = document.createElement("textarea");
      contentInput.name = "content";
      contentInput.rows = 3;
      contentInput.required = true;
      contentInput.maxLength = 10000;
      contentInput.placeholder = "说明本次完成的工作";
      addProgressField("工作进展", contentInput);
      const blockerInput = document.createElement("textarea");
      blockerInput.name = "blocker";
      blockerInput.rows = 2;
      blockerInput.maxLength = 5000;
      blockerInput.placeholder = "没有阻塞可留空";
      addProgressField("阻塞原因", blockerInput);
      const nextStepInput = document.createElement("textarea");
      nextStepInput.name = "next_step";
      nextStepInput.rows = 2;
      nextStepInput.maxLength = 5000;
      nextStepInput.placeholder = "下一步计划（可选）";
      addProgressField("下一步计划", nextStepInput);
      const progressButton = document.createElement("button");
      progressButton.type = "submit";
      progressButton.textContent = "提交进展";
      progressForm.append(progressButton);
      progressForm.addEventListener("submit", async (event) => {
        event.preventDefault();
        if (!progressForm.reportValidity()) return;
        progressButton.disabled = true;
        progressMessage.textContent = "正在提交进展…";
        progressMessage.dataset.state = "info";
        try {
          await postDirectoryJson("/api/tasks/progress", {
            task_id: taskId,
            expected_version: task.version,
            progress: Number(progressInput.value),
            content: contentInput.value.trim(),
            blocker: blockerInput.value.trim() || null,
            next_step: nextStepInput.value.trim() || null,
          });
          progressMessage.textContent = "进展已保存，正在刷新任务和历史记录…";
          progressMessage.dataset.state = "success";
          await loadTaskDetail();
        } catch (error) {
          progressMessage.textContent = error?.status === 409
            ? "任务已被其他操作更新，请刷新页面后重新提交。"
            : error instanceof Error ? error.message : "进度更新失败。";
          progressMessage.dataset.state = error?.status === 401 ? "warning" : "error";
          progressButton.disabled = false;
        }
      });
      if (task.collaboration_role === "observer") {
        progressMessage.textContent = "你当前是任务观察者，只能查看任务和历史记录，不能提交进展。";
        progressPanel.append(progressHeading, progressMessage);
      } else {
        progressPanel.append(progressHeading, progressMessage, progressForm);
      }

      taskDetail.insertBefore(progressPanel, taskDetail.querySelector(".detail-columns"));

      // 状态操作入口按当前状态和有效授权快照生成；服务端仍是最终权限与状态机裁决方。
      taskDetail.querySelector("#task-status-form")?.remove();
      const statusPanel = document.createElement("section");
      statusPanel.className = "detail-card task-progress-panel";
      statusPanel.id = "task-status-form";
      const statusHeading = document.createElement("h2");
      statusHeading.textContent = "任务状态流转";
      const statusMessage = document.createElement("p");
      statusMessage.className = "dashboard-message";
      statusMessage.setAttribute("role", "status");
      statusMessage.setAttribute("aria-live", "polite");
      const statusForm = document.createElement("form");
      statusForm.className = "task-create-form";
      const statusLabel = document.createElement("label");
      statusLabel.className = "task-form-field";
      const statusCaption = document.createElement("span");
      statusCaption.textContent = "目标状态";
      const targetSelect = document.createElement("select");
      targetSelect.name = "target_status";
      statusLabel.append(statusCaption, targetSelect);
      const reasonLabel = document.createElement("label");
      reasonLabel.className = "task-form-field";
      const reasonCaption = document.createElement("span");
      reasonCaption.textContent = "操作原因（退回或重新打开时必填）";
      const reasonInput = document.createElement("textarea");
      reasonInput.name = "reason";
      reasonInput.rows = 2;
      reasonInput.maxLength = 1000;
      reasonLabel.append(reasonCaption, reasonInput);
      const statusButton = document.createElement("button");
      statusButton.type = "submit";
      statusButton.textContent = "提交状态变更";
      statusForm.append(statusLabel, reasonLabel, statusButton);
      let grants = [];
      try {
        const permissionResponse = await fetch("/api/me/permissions", {
          method: "GET",
          credentials: "same-origin",
          headers: { accept: "application/json" },
        });
        if (!permissionResponse.ok) throw new Error("权限快照不可用");
        const permissionResult = await permissionResponse.json();
        grants = Array.isArray(permissionResult.permissions) ? permissionResult.permissions : [];
      } catch {
        // 授权快照不可用时不展示需要额外权限的操作；普通操作仍由服务端再次校验。
      }
      const hasGrant = (key, scopeType, scopeId) => grants.some((grant) =>
        grant.permission_key === key
        && grant.scope_type === scopeType
        && (scopeId == null ? grant.scope_id == null : Number(grant.scope_id) === Number(scopeId))
      );
      const isAdmin = hasGrant("system:admin", "global", null);
      const canManageTeam = isAdmin || hasGrant("task:manage", "team", task.team_id);
      const canReviewProject = isAdmin || (task.project_id != null
        && hasGrant("task:review", "project", task.project_id));
      const canReopen = isAdmin
        || hasGrant("task:reopen", "team", task.team_id)
        || (task.project_id != null
          && hasGrant("task:reopen:project", "project", task.project_id));
      const collaboratorTransitions = {
        todo: [["in_progress", "开始执行"]],
        in_progress: [
          ["blocked", "标记阻塞"],
          ...(!task.requires_review ? [["done", "完成任务"]] : []),
        ],
        blocked: [["in_progress", "解除阻塞"]],
        review: [],
        done: [],
        cancelled: [],
      };
      const transitions = task.collaboration_role === "collaborator"
        ? collaboratorTransitions
        : {
        todo: [["in_progress", "开始执行"], ["cancelled", "取消任务"]],
        in_progress: [
          ["blocked", "标记阻塞"],
          ...(task.requires_review ? [["review", "提交验收"]] : [["done", "完成任务"]]),
          ["cancelled", "取消任务"],
        ],
        blocked: [["in_progress", "解除阻塞"], ["cancelled", "取消任务"]],
        review: canManageTeam || canReviewProject
          ? [["done", "验收通过"], ["in_progress", "验收退回"]]
          : [],
        done: canReopen ? [["in_progress", "重新打开任务"]] : [],
        cancelled: canReopen ? [["todo", "重新打开任务"]] : [],
      };
      const availableTransitions = transitions[task.status] ?? [];
      for (const [value, label] of availableTransitions) {
        const option = document.createElement("option");
        option.value = value;
        option.textContent = label;
        if (value === "done" && Number(task.progress) !== 100) {
          option.disabled = true;
          option.textContent += "（进度需达到 100%）";
        }
        targetSelect.append(option);
      }
      const needsReason = () =>
        (task.status === "review" && targetSelect.value === "in_progress")
        || (task.status === "done" && targetSelect.value === "in_progress")
        || (task.status === "cancelled" && targetSelect.value === "todo");
      targetSelect.addEventListener("change", () => {
        reasonInput.required = needsReason();
      });
      reasonInput.required = needsReason();
      if (task.collaboration_role === "observer") {
        statusMessage.textContent = "你当前是任务观察者，只能查看任务和历史记录，不能变更状态。";
        statusMessage.dataset.state = "info";
        statusPanel.append(statusHeading, statusMessage);
        taskDetail.insertBefore(statusPanel, taskDetail.querySelector(".detail-columns"));
      } else if (availableTransitions.length === 0) {
        statusMessage.textContent = "当前状态没有可用的状态操作，或当前账号缺少对应授权。";
        statusMessage.dataset.state = "info";
        statusButton.disabled = true;
        statusPanel.append(statusHeading, statusMessage, statusForm);
        taskDetail.insertBefore(statusPanel, taskDetail.querySelector(".detail-columns"));
      } else {
        statusMessage.textContent = "可用操作已按当前状态和权限快照筛选；提交时服务端仍会重新校验。";
      }
      statusForm.addEventListener("submit", async (event) => {
        event.preventDefault();
        if (!statusForm.reportValidity()) return;
        if (targetSelect.value === "done" && Number(task.progress) !== 100) {
          statusMessage.textContent = "任务进度必须先达到 100% 才能完成。";
          statusMessage.dataset.state = "error";
          return;
        }
        statusButton.disabled = true;
        statusMessage.textContent = "正在提交状态变更…";
        statusMessage.dataset.state = "info";
        try {
          await postDirectoryJson("/api/tasks/status", {
            task_id: taskId,
            expected_version: task.version,
            target_status: targetSelect.value,
            reason: reasonInput.value.trim() || null,
          });
          statusMessage.textContent = "状态已更新，正在刷新任务和历史记录…";
          statusMessage.dataset.state = "success";
          await loadTaskDetail();
        } catch (error) {
          statusMessage.textContent = error?.status === 409
            ? "任务已被其他操作更新，请刷新页面后重新提交。"
            : error instanceof Error ? error.message : "状态更新失败。";
          statusMessage.dataset.state = error?.status === 401 ? "warning" : "error";
          statusButton.disabled = false;
        }
      });

      if (task.collaboration_role !== "observer" && availableTransitions.length > 0) {
        statusPanel.append(statusHeading, statusMessage, statusForm);
        taskDetail.insertBefore(statusPanel, taskDetail.querySelector(".detail-columns"));
      }

      // 管理者和团队任务管理者可以编辑任务字段；所有写入仍由服务端 RBAC 复核。
      taskDetail.querySelector("#task-edit-panel")?.remove();
      if (canManageTeam) {
        const editPanel = document.createElement("section");
        editPanel.className = "detail-card task-progress-panel";
        editPanel.id = "task-edit-panel";
        const editHeading = document.createElement("h2");
        editHeading.textContent = "编辑任务";
        const editMessage = document.createElement("p");
        editMessage.className = "dashboard-message";
        editMessage.setAttribute("role", "status");
        editMessage.setAttribute("aria-live", "polite");
        editMessage.textContent = "修改后会检查任务版本，并记录任务审计。";
        const editForm = document.createElement("form");
        editForm.className = "task-create-form";
        const addEditField = (labelText, control) => {
          const wrapper = document.createElement("label");
          wrapper.className = "task-form-field";
          const caption = document.createElement("span");
          caption.textContent = labelText;
          wrapper.append(caption, control);
          editForm.append(wrapper);
        };

        const editTitle = document.createElement("input");
        editTitle.type = "text";
        editTitle.name = "title";
        editTitle.required = true;
        editTitle.maxLength = 200;
        editTitle.value = task.title;
        addEditField("任务标题", editTitle);

        const editDescription = document.createElement("textarea");
        editDescription.name = "description";
        editDescription.rows = 3;
        editDescription.maxLength = 10000;
        editDescription.value = task.description ?? "";
        addEditField("任务描述", editDescription);

        const editPriority = document.createElement("select");
        editPriority.name = "priority";
        for (const [value, label] of [
          ["urgent", "紧急"], ["high", "高"], ["normal", "普通"], ["low", "低"],
        ]) {
          const option = document.createElement("option");
          option.value = value;
          option.textContent = label;
          option.selected = value === task.priority;
          editPriority.append(option);
        }
        addEditField("优先级", editPriority);

        const editStartDate = document.createElement("input");
        editStartDate.type = "date";
        editStartDate.name = "start_date";
        editStartDate.value = task.start_date ?? "";
        addEditField("开始日期", editStartDate);

        const editDueDate = document.createElement("input");
        editDueDate.type = "date";
        editDueDate.name = "due_date";
        editDueDate.value = task.due_date ?? "";
        addEditField("截止日期", editDueDate);

        const editEstimate = document.createElement("input");
        editEstimate.type = "number";
        editEstimate.name = "estimate_minutes";
        editEstimate.min = "1";
        editEstimate.step = "1";
        editEstimate.value = task.estimate_minutes == null ? "" : String(task.estimate_minutes);
        addEditField("预计工时（分钟）", editEstimate);

        const editAssignee = document.createElement("select");
        editAssignee.name = "assignee_id";
        let members = [];
        try {
          const teamResult = await getTaskJson(
            `/api/teams/${encodeURIComponent(task.team_id)}/members`,
          );
          members = Array.isArray(teamResult.members) ? teamResult.members : [];
          if (task.project_id != null) {
            const projectResult = await getTaskJson(
              `/api/projects/${encodeURIComponent(task.project_id)}/members`,
            );
            const projectIds = new Set(
              (Array.isArray(projectResult.members) ? projectResult.members : [])
                .map((member) => Number(member.id)),
            );
            members = members.filter((member) => projectIds.has(Number(member.id)));
          }
        } catch {
          // 成员目录不可用时只保留当前负责人，服务端仍会校验改派目标。
        }
        if (!members.some((member) => Number(member.id) === Number(task.assignee_id))) {
          members.unshift({ id: task.assignee_id, display_name: task.assignee_name });
        }
        for (const member of members) {
          const option = document.createElement("option");
          option.value = String(member.id);
          option.textContent = `${member.display_name || member.username || "成员"}（ID ${member.id}）`;
          option.selected = Number(member.id) === Number(task.assignee_id);
          editAssignee.append(option);
        }
        const canAssignTask = isAdmin
          || hasGrant("task:assign", "team", task.team_id)
          || (task.project_id != null
            && hasGrant("task:assign:project", "project", task.project_id));
        editAssignee.disabled = !canAssignTask || task.source === "self_created"
          || members.length < 2;
        addEditField("负责人", editAssignee);
        if (task.source === "self_created") {
          const note = document.createElement("p");
          note.className = "dashboard-message";
          note.textContent = "自主创建任务的创建者与负责人保持一致，不能改派；其他字段仍可编辑。";
          editForm.append(note);
        } else if (!canAssignTask) {
          const note = document.createElement("p");
          note.className = "dashboard-message";
          note.textContent = "当前账号没有负责人改派权限，其他任务字段仍可编辑。";
          editForm.append(note);
        }

        const editButton = document.createElement("button");
        editButton.type = "submit";
        editButton.textContent = "保存任务修改";
        editForm.append(editButton);
        editForm.addEventListener("submit", async (event) => {
          event.preventDefault();
          if (!editForm.reportValidity()) return;
          const estimateText = editEstimate.value.trim();
          const estimateMinutes = estimateText === "" ? null : Number(estimateText);
          if (estimateMinutes !== null
            && (!Number.isSafeInteger(estimateMinutes) || estimateMinutes <= 0)) {
            editMessage.textContent = "预计工时必须是正整数。";
            editMessage.dataset.state = "error";
            return;
          }
          editButton.disabled = true;
          editMessage.textContent = "正在保存任务修改…";
          editMessage.dataset.state = "info";
          try {
            await postDirectoryJson("/api/tasks/edit", {
              task_id: taskId,
              expected_version: task.version,
              title: editTitle.value.trim(),
              description: editDescription.value.trim() || null,
              assignee_id: Number(editAssignee.value),
              priority: editPriority.value,
              start_date: editStartDate.value || null,
              due_date: editDueDate.value || null,
              estimate_minutes: estimateMinutes,
            });
            editMessage.textContent = "任务已更新，正在刷新详情和历史记录…";
            editMessage.dataset.state = "success";
            await loadTaskDetail();
          } catch (error) {
            editMessage.textContent = error?.status === 409
              ? "任务已被其他操作更新，请刷新详情后重新提交。"
              : error instanceof Error ? error.message : "任务修改失败。";
            editMessage.dataset.state = error?.status === 401 ? "warning" : "error";
            editButton.disabled = false;
          }
        });
        editPanel.append(editHeading, editMessage, editForm);
        taskDetail.insertBefore(editPanel, taskDetail.querySelector(".detail-columns"));

        // 协作者仅允许添加当前有效团队成员；项目任务还必须是项目成员。
        const collaboratorPanel = document.createElement("section");
        collaboratorPanel.className = "detail-card task-progress-panel";
        collaboratorPanel.id = "task-collaborators-panel";
        const collaboratorHeading = document.createElement("h2");
        collaboratorHeading.textContent = "任务协作者";
        const collaboratorMessage = document.createElement("p");
        collaboratorMessage.className = "dashboard-message";
        collaboratorMessage.setAttribute("role", "status");
        collaboratorMessage.setAttribute("aria-live", "polite");
        const collaboratorList = document.createElement("ul");
        collaboratorList.className = "directory-list";
        const collaboratorForm = document.createElement("form");
        collaboratorForm.className = "task-create-form";
        const addCollaboratorField = (captionText, control) => {
          const wrapper = document.createElement("label");
          wrapper.className = "task-form-field";
          const caption = document.createElement("span");
          caption.textContent = captionText;
          wrapper.append(caption, control);
          collaboratorForm.append(wrapper);
        };
        const collaboratorSelect = document.createElement("select");
        collaboratorSelect.name = "user_id";
        collaboratorSelect.required = true;
        const collaboratorRole = document.createElement("select");
        collaboratorRole.name = "role";
        for (const [value, label] of [
          ["collaborator", "协作者（可参与任务）"],
          ["observer", "观察者（仅跟进）"],
        ]) {
          const option = document.createElement("option");
          option.value = value;
          option.textContent = label;
          collaboratorRole.append(option);
        }
        addCollaboratorField("团队/项目成员", collaboratorSelect);
        addCollaboratorField("协作角色", collaboratorRole);
        const collaboratorSubmit = document.createElement("button");
        collaboratorSubmit.type = "submit";
        collaboratorSubmit.textContent = "添加或更新角色";
        collaboratorForm.append(collaboratorSubmit);

        let collaboratorCandidates = [];
        try {
          const teamResult = await getTaskJson(
            `/api/teams/${encodeURIComponent(task.team_id)}/members`,
          );
          collaboratorCandidates = Array.isArray(teamResult.members) ? teamResult.members : [];
          if (task.project_id != null) {
            const projectResult = await getTaskJson(
              `/api/projects/${encodeURIComponent(task.project_id)}/members`,
            );
            const projectIds = new Set(
              (Array.isArray(projectResult.members) ? projectResult.members : [])
                .map((member) => Number(member.id)),
            );
            collaboratorCandidates = collaboratorCandidates.filter((member) =>
              projectIds.has(Number(member.id))
            );
          }
        } catch (error) {
          collaboratorMessage.textContent = error instanceof Error
            ? error.message
            : "成员目录暂时不可用。";
          collaboratorMessage.dataset.state = "error";
        }

        const refreshCollaborators = async () => {
          const result = await postDirectoryJson("/api/tasks/collaborators/query", {
            task_id: taskId,
          });
          const collaborators = Array.isArray(result.collaborators)
            ? result.collaborators
            : [];
          collaboratorList.replaceChildren();
          collaboratorSelect.replaceChildren();
          const activeById = new Map(
            collaborators.map((collaborator) => [Number(collaborator.user_id), collaborator]),
          );
          for (const member of collaboratorCandidates) {
            const memberId = Number(member.id);
            if (memberId === Number(task.creator_id) || memberId === Number(task.assignee_id)) {
              continue;
            }
            const current = activeById.get(memberId);
            const option = document.createElement("option");
            option.value = String(memberId);
            option.textContent = current
              ? `${member.display_name || member.username}（已加入：${current.role === "observer" ? "观察者" : "协作者"}）`
              : `${member.display_name || member.username}（未加入）`;
            collaboratorSelect.append(option);
          }
          for (const collaborator of collaborators) {
            const item = document.createElement("li");
            item.className = "directory-list-item";
            const identity = document.createElement("span");
            identity.textContent = `${collaborator.display_name}（${collaborator.username}）· ${collaborator.role === "observer" ? "观察者" : "协作者"}`;
            const remove = document.createElement("button");
            remove.type = "button";
            remove.className = "button-secondary";
            remove.textContent = "移除";
            remove.addEventListener("click", async () => {
              remove.disabled = true;
              try {
                await postDirectoryJson("/api/tasks/collaborators/remove", {
                  task_id: taskId,
                  user_id: Number(collaborator.user_id),
                });
                collaboratorMessage.textContent = "协作者已移除。";
                collaboratorMessage.dataset.state = "success";
                await refreshCollaborators();
              } catch (error) {
                collaboratorMessage.textContent = error instanceof Error ? error.message : "移除协作者失败。";
                collaboratorMessage.dataset.state = "error";
                remove.disabled = false;
              }
            });
            item.append(identity, remove);
            collaboratorList.append(item);
          }
          if (collaborators.length === 0) {
            const empty = document.createElement("li");
            empty.className = "directory-empty";
            empty.textContent = "当前没有其他协作者。";
            collaboratorList.append(empty);
          }
          collaboratorSubmit.disabled = collaboratorSelect.options.length === 0;
          if (collaboratorSubmit.disabled) {
            collaboratorMessage.textContent = "当前没有可添加的其他有效成员。";
            collaboratorMessage.dataset.state = "info";
          }
        };

        collaboratorForm.addEventListener("submit", async (event) => {
          event.preventDefault();
          if (!collaboratorSelect.value) return;
          collaboratorSubmit.disabled = true;
          collaboratorMessage.textContent = "正在更新协作者…";
          collaboratorMessage.dataset.state = "info";
          try {
            await postDirectoryJson("/api/tasks/collaborators/add", {
              task_id: taskId,
              user_id: Number(collaboratorSelect.value),
              role: collaboratorRole.value,
            });
            collaboratorMessage.textContent = "协作者已更新。";
            collaboratorMessage.dataset.state = "success";
            await refreshCollaborators();
          } catch (error) {
            collaboratorMessage.textContent = error instanceof Error ? error.message : "更新协作者失败。";
            collaboratorMessage.dataset.state = error?.status === 403 ? "warning" : "error";
            collaboratorSubmit.disabled = false;
          }
        });

        try {
          await refreshCollaborators();
        } catch (error) {
          collaboratorMessage.textContent = error instanceof Error ? error.message : "协作者列表加载失败。";
          collaboratorMessage.dataset.state = "error";
        }
        collaboratorPanel.append(
          collaboratorHeading,
          collaboratorMessage,
          collaboratorForm,
          collaboratorList,
        );
        taskDetail.insertBefore(collaboratorPanel, taskDetail.querySelector(".detail-columns"));
      }



      const historyBody = JSON.stringify({ task_id: taskId, before_id: null, limit: 50 });
      const headers = { "content-type": "application/json" };
      const [events, updates] = await Promise.all([
        getTaskJson("/api/tasks/events/query", { method: "POST", headers, body: historyBody }),
        getTaskJson("/api/tasks/updates/query", { method: "POST", headers, body: historyBody }),
      ]);

      const eventItems = events.events.map((event) => {
        const item = document.createElement("li");
        item.className = "history-item";
        const heading = document.createElement("strong");
        heading.textContent = event.event_type;
        const meta = document.createElement("p");
        meta.className = "history-meta";
        meta.textContent = `${event.actor_name} · ${formatTime(event.created_at)}`;
        const detail = document.createElement("p");
        detail.textContent = [
          event.field_name,
          event.old_value == null ? null : `原值：${event.old_value}`,
          event.new_value == null ? null : `新值：${event.new_value}`,
          event.reason,
          event.delegator_name == null ? null : `代理授权人：${event.delegator_name}`,
        ].filter(Boolean).join("；");
        item.append(heading, meta);
        if (detail.textContent) item.append(detail);
        return item;
      });
      eventsList.replaceChildren(...eventItems);
      if (eventItems.length === 0) {
        const empty = document.createElement("li");
        empty.textContent = "暂无事件记录。";
        eventsList.append(empty);
      }

      const updateItems = updates.updates.map((update) => {
        const item = document.createElement("li");
        item.className = "history-item";
        const heading = document.createElement("strong");
        heading.textContent = `进度 ${update.progress_before}% → ${update.progress_after}%`;
        const meta = document.createElement("p");
        meta.className = "history-meta";
        meta.textContent = `${update.author_name} · ${formatTime(update.created_at)}`;
        const content = document.createElement("p");
        content.textContent = update.content;
        item.append(heading, meta, content);
        if (update.blocker) {
          const blocker = document.createElement("p");
          blocker.textContent = `阻塞原因：${update.blocker}`;
          item.append(blocker);
        }
        if (update.next_step) {
          const next = document.createElement("p");
          next.textContent = `下一步：${update.next_step}`;
          item.append(next);
        }
        return item;
      });
      updatesList.replaceChildren(...updateItems);
      if (updateItems.length === 0) {
        const empty = document.createElement("li");
        empty.textContent = "暂无进度更新。";
        updatesList.append(empty);
      }

      message.textContent = "任务详情和历史记录已按当前用户权限加载。";
      message.dataset.state = "success";
    } catch (error) {
      message.textContent = error instanceof Error ? error.message : "任务详情暂时不可用。";
      message.dataset.state = error?.status === 401 ? "warning" : "error";
      summary.replaceChildren();
      eventsList.replaceChildren();
      updatesList.replaceChildren();
    }
  }

  loadTaskDetail();
}

const notificationList = document.querySelector("#notification-list");
const notificationMessage = document.querySelector("#notification-message");
const notificationUnreadCount = document.querySelector("#notification-unread-count");
const notificationLoadMore = document.querySelector("#notification-load-more");

if (notificationList && notificationMessage && notificationUnreadCount && notificationLoadMore) {
  const notificationHint = notificationList.parentElement?.querySelector(".directory-hint");
  if (notificationHint) {
    notificationHint.textContent = "站内通知由任务事件自动生成，可逐条或批量标记为已读。";
  }

  let cursor = null;
  let loading = false;
  let pendingReload = false;
  let unreadCountRequestVersion = 0;

  function notificationStatus(text, state = "info") {
    notificationMessage.textContent = text;
    notificationMessage.dataset.state = state;
  }

  async function loadUnreadCount() {
    const requestVersion = ++unreadCountRequestVersion;
    try {
      const result = await requestDirectoryJson("/api/notifications/unread-count");
      if (requestVersion !== unreadCountRequestVersion) return;
      notificationUnreadCount.textContent = `未读数量：${result.unread_count}`;
    } catch (error) {
      if (requestVersion !== unreadCountRequestVersion) return;
      notificationUnreadCount.textContent = "未读数量：—";
      if (error?.status === 401) notificationStatus("当前没有有效登录会话。", "warning");
    }
  }

  function renderNotification(notification) {
    const item = document.createElement("li");
    item.className = "notification-item";
    const header = document.createElement("div");
    header.className = "notification-header";
    const type = document.createElement("strong");
    type.textContent = notification.notification_type;
    const state = document.createElement("span");
    state.className = "notification-status";
    state.textContent = notification.read_at == null ? "未读" : "已读";
    header.append(type, state);
    const taskLink = document.createElement("a");
    taskLink.className = "notification-task";
    taskLink.href = `/tasks/${encodeURIComponent(notification.task_id)}`;
    taskLink.textContent = `查看关联任务 #${notification.task_id}`;
    const meta = document.createElement("p");
    meta.className = "history-meta";
    const date = new Date(Number(notification.created_at));
    const time = Number.isNaN(date.getTime()) ? "—" : date.toLocaleString("zh-CN");
    meta.textContent = `${time} · 事件 #${notification.event_id}`;
    item.append(header, taskLink, meta);

    if (notification.read_at == null) {
      const readButton = document.createElement("button");
      readButton.type = "button";
      readButton.className = "notification-read-button";
      readButton.textContent = "标记已读";
      readButton.addEventListener("click", async () => {
        readButton.disabled = true;
        try {
          await postDirectoryJson("/api/notifications/read", { notification_id: Number(notification.id) });
          await loadNotifications();
          await loadUnreadCount();
        } catch (error) {
          readButton.disabled = false;
          notificationStatus(error instanceof Error ? error.message : "标记通知已读失败。", error?.status === 401 ? "warning" : "error");
        }
      });
      item.append(readButton);
    }
    return item;
  }

  async function loadNotifications({ append = false } = {}) {
    if (loading) {
      if (!append) pendingReload = true;
      return;
    }
    loading = true;
    notificationLoadMore.disabled = true;
    notificationStatus(append ? "正在加载更早的通知…" : "正在加载站内通知…");
    const params = new URLSearchParams({ limit: "20" });
    if (append && cursor) {
      params.set("cursor_created_at", String(cursor.created_at));
      params.set("cursor_id", String(cursor.id));
    }
    try {
      const result = await requestDirectoryJson(`/api/notifications?${params.toString()}`);
      const items = result.notifications.map(renderNotification);
      if (append) notificationList.append(...items);
      else notificationList.replaceChildren(...items);
      cursor = result.next_cursor;
      notificationLoadMore.hidden = !cursor;
      notificationStatus(
        items.length === 0 && !append ? "当前没有站内通知。" : `已加载 ${notificationList.children.length} 条通知。`,
        "success",
      );
    } catch (error) {
      if (!append) notificationList.replaceChildren();
      cursor = null;
      notificationLoadMore.hidden = true;
      notificationStatus(
        error instanceof Error ? error.message : "站内通知暂时不可用。",
        error?.status === 401 ? "warning" : "error",
      );
    } finally {
      loading = false;
      if (pendingReload) {
        pendingReload = false;
        void loadNotifications();
      } else {
        notificationLoadMore.disabled = !cursor;
      }
    }
  }

  const notificationToolbar = notificationUnreadCount.parentElement;
  const readAllButton = document.createElement("button");
  readAllButton.type = "button";
  readAllButton.className = "notification-read-all-button";
  readAllButton.textContent = "全部标记为已读";
  readAllButton.addEventListener("click", async () => {
    readAllButton.disabled = true;
    try {
      await postDirectoryJson("/api/notifications/read-all", {});
      await loadNotifications();
      await loadUnreadCount();
      notificationStatus("未读通知已全部标记为已读。", "success");
    } catch (error) {
      notificationStatus(error instanceof Error ? error.message : "批量标记通知已读失败。", error?.status === 401 ? "warning" : "error");
    } finally {
      readAllButton.disabled = false;
    }
  });
  notificationToolbar?.append(readAllButton);

  notificationLoadMore.addEventListener("click", () => loadNotifications({ append: true }));
  loadUnreadCount();
  loadNotifications();
}



const workLogsRoot = document.querySelector("#work-logs");
if (workLogsRoot) {
  const list = document.querySelector("#work-logs-list");
  const message = document.querySelector("#work-logs-message");
  const loadMoreButton = document.querySelector("#work-logs-load-more");
  let cursor = null;
  let loading = false;
  let requestVersion = 0;

  function renderWorkLog(log) {
    const item = document.createElement("li");
    item.className = "history-item";

    const taskLink = document.createElement("a");
    taskLink.className = "notification-task";
    taskLink.href = "/tasks/" + encodeURIComponent(String(log.task_id));
    taskLink.textContent = String(log.task_no) + " · " + String(log.task_title);

    const heading = document.createElement("strong");
    heading.textContent = "进度 " + log.progress_before + "% → " + log.progress_after + "%";

    const meta = document.createElement("p");
    meta.className = "history-meta";
    meta.textContent = new Date(Number(log.created_at)).toLocaleString("zh-CN", { hour12: false });

    const content = document.createElement("p");
    content.textContent = log.content;

    item.append(taskLink, heading, meta, content);
    if (log.blocker) {
      const blocker = document.createElement("p");
      blocker.textContent = "阻塞原因：" + log.blocker;
      item.append(blocker);
    }
    if (log.next_step) {
      const nextStep = document.createElement("p");
      nextStep.textContent = "下一步：" + log.next_step;
      item.append(nextStep);
    }
    return item;
  }

  async function loadWorkLogs({ append = false } = {}) {
    if (loading) return;
    loading = true;
    const version = ++requestVersion;
    loadMoreButton.disabled = true;

    if (!append) {
      cursor = null;
      list.replaceChildren();
      message.textContent = "正在读取本人提交的进度记录…";
      message.dataset.state = "info";
    }

    try {
      const result = await postDirectoryJson("/api/work-logs/query", {
        before_id: append ? cursor : null,
        limit: 50,
      });
      if (version !== requestVersion) return;

      const entries = result.logs.map(renderWorkLog);
      if (append) list.append(...entries);
      else list.replaceChildren(...entries);

      cursor = result.next_before_id;
      loadMoreButton.hidden = !result.has_more;
      message.textContent = entries.length === 0 && !append
        ? "暂无本人进度记录。"
        : "已加载 " + list.children.length + " 条本人进度记录。";
      message.dataset.state = "success";
    } catch (error) {
      if (version !== requestVersion) return;
      message.textContent = error instanceof Error ? error.message : "本人进度记录暂时不可用。";
      message.dataset.state = error?.status === 401 ? "warning" : "error";
      if (!append) list.replaceChildren();
      loadMoreButton.hidden = true;
    } finally {
      if (version === requestVersion) {
        loading = false;
        loadMoreButton.disabled = false;
      }
    }
  }

  loadMoreButton.addEventListener("click", () => void loadWorkLogs({ append: true }));
  void loadWorkLogs();
}


const reportsRoot = document.querySelector("#reports");
if (reportsRoot) {
  const reportsMessage = document.querySelector("#reports-message");
  const personalContainer = document.querySelector("#reports-personal-summary");
  const personalTimeContainer = document.querySelector("#reports-personal-time-summary");
  const personalTrendContainer = document.querySelector("#reports-personal-time-trend");
  const personalTimeWindowLabel = document.querySelector("#reports-personal-time-window");
  const personalWindowSelect = document.querySelector("#reports-personal-window");
  const trendGranularitySelect = document.querySelector("#reports-trend-granularity");
  const teamContainer = document.querySelector("#reports-team-summary");
  const projectContainer = document.querySelector("#reports-project-summary");
  const personalCsvButton = document.querySelector("#reports-personal-csv");
  const personalTimeCsvButton = document.querySelector("#reports-personal-time-csv");
  const teamTimeCsvButton = document.querySelector("#reports-team-time-csv");
  const projectTimeCsvButton = document.querySelector("#reports-project-time-csv");
  const teamCsvScope = document.querySelector("#reports-team-csv-scope");
  const teamCsvButton = document.querySelector("#reports-team-csv");
  const projectCsvScope = document.querySelector("#reports-project-csv-scope");
  const projectCsvButton = document.querySelector("#reports-project-csv");
  let reportsRequestVersion = 0;

  function beginCsvDownload(url) {
    const link = document.createElement("a");
    link.href = url;
    link.download = "";
    link.rel = "noopener";
    document.body.append(link);
    link.click();
    link.remove();
  }

  function fillReportScopeOptions(select, resources, labelFor) {
    if (!select) return;
    const previous = select.value;
    select.replaceChildren();
    const placeholder = document.createElement("option");
    placeholder.value = "";
    placeholder.textContent = "选择范围";
    select.append(placeholder);
    for (const resource of resources) {
      const option = document.createElement("option");
      option.value = String(resource.id);
      option.textContent = labelFor(resource);
      select.append(option);
    }
    if (resources.some((resource) => String(resource.id) === previous)) {
      select.value = previous;
    } else if (resources.length === 1) {
      select.value = String(resources[0].id);
    }
  }

  personalCsvButton?.addEventListener("click", () => {
    beginCsvDownload("/api/analytics/personal.csv");
  });
  function temporalCsvQuery() {
    const days = personalWindowSelect?.value || "30";
    const granularity = trendGranularitySelect?.value || "day";
    return `days=${encodeURIComponent(days)}&granularity=${encodeURIComponent(granularity)}`;
  }
  personalTimeCsvButton?.addEventListener("click", () => {
    beginCsvDownload(`/api/analytics/personal/time.csv?${temporalCsvQuery()}`);
  });
  personalWindowSelect?.addEventListener("change", () => void loadReports());
  trendGranularitySelect?.addEventListener("change", () => void loadReports());
  teamCsvScope?.addEventListener("change", () => {
    if (teamCsvButton) teamCsvButton.disabled = !teamCsvScope.value;
    if (teamTimeCsvButton) teamTimeCsvButton.disabled = !teamCsvScope.value;
  });
  teamCsvButton?.addEventListener("click", () => {
    const teamId = Number(teamCsvScope?.value);
    if (Number.isSafeInteger(teamId) && teamId > 0) {
      beginCsvDownload(
        `/api/teams/${encodeURIComponent(teamId)}/analytics/workload.csv`,
      );
    }
  });
  teamTimeCsvButton?.addEventListener("click", () => {
    const teamId = Number(teamCsvScope?.value);
    if (Number.isSafeInteger(teamId) && teamId > 0) {
      beginCsvDownload(
        `/api/teams/${encodeURIComponent(teamId)}/analytics/time.csv?${temporalCsvQuery()}`,
      );
    }
  });
  projectCsvScope?.addEventListener("change", () => {
    if (projectCsvButton) projectCsvButton.disabled = !projectCsvScope.value;
    if (projectTimeCsvButton) projectTimeCsvButton.disabled = !projectCsvScope.value;
  });
  projectCsvButton?.addEventListener("click", () => {
    const projectId = Number(projectCsvScope?.value);
    if (Number.isSafeInteger(projectId) && projectId > 0) {
      beginCsvDownload(
        `/api/projects/${encodeURIComponent(projectId)}/analytics/progress.csv`,
      );
    }
  });
  projectTimeCsvButton?.addEventListener("click", () => {
    const projectId = Number(projectCsvScope?.value);
    if (Number.isSafeInteger(projectId) && projectId > 0) {
      beginCsvDownload(
        `/api/projects/${encodeURIComponent(projectId)}/analytics/time.csv?${temporalCsvQuery()}`,
      );
    }
  });

  const refreshReportsButton = document.createElement("button");
  refreshReportsButton.type = "button";
  refreshReportsButton.className = "directory-action";
  refreshReportsButton.textContent = "刷新统计";
  refreshReportsButton.addEventListener("click", () => void loadReports());
  reportsMessage.insertAdjacentElement("afterend", refreshReportsButton);

  function reportMetric(label, value) {
    const card = document.createElement("article");
    card.className = "metric-card";
    const caption = document.createElement("div");
    caption.className = "metric-label";
    caption.textContent = label;
    const number = document.createElement("div");
    number.className = "metric-value";
    number.textContent = String(value ?? "—");
    card.append(caption, number);
    return card;
  }

  function reportCard(title, subtitle) {
    const card = document.createElement("article");
    card.className = "directory-card";
    const heading = document.createElement("h3");
    heading.textContent = title;
    card.append(heading);
    if (subtitle) {
      const note = document.createElement("p");
      note.className = "directory-key";
      note.textContent = subtitle;
      card.append(note);
    }
    return card;
  }

  function reportTable(headers, rows) {
    const table = document.createElement("table");
    table.className = "directory-table";
    const thead = document.createElement("thead");
    const headerRow = document.createElement("tr");
    for (const label of headers) {
      const cell = document.createElement("th");
      cell.textContent = label;
      headerRow.append(cell);
    }
    thead.append(headerRow);
    table.append(thead);
    const tbody = document.createElement("tbody");
    for (const values of rows) {
      const row = document.createElement("tr");
      for (const value of values) {
        const cell = document.createElement("td");
        cell.textContent = String(value ?? "—");
        row.append(cell);
      }
      tbody.append(row);
    }
    table.append(tbody);
    return table;
  }

  function reportSectionError(container, message) {
    const error = document.createElement("p");
    error.className = "dashboard-message";
    error.dataset.state = "error";
    error.textContent = message;
    container.replaceChildren(error);
  }

  function reportPercent(value) {
    return value == null ? "—" : `${Number(value).toFixed(1)}%`;
  }

  function reportDuration(milliseconds) {
    const value = Number(milliseconds);
    if (!Number.isFinite(value) || value < 0) return "—";
    const totalMinutes = Math.floor(value / 60_000);
    const hours = Math.floor(totalMinutes / 60);
    const minutes = totalMinutes % 60;
    return hours > 0 ? `${hours} 小时 ${minutes} 分钟` : `${minutes} 分钟`;
  }

  function reportTrendRows(trend) {
    return (Array.isArray(trend) ? trend : []).map((bucket) => [
      bucket.bucket_start,
      bucket.created_task_count,
      bucket.first_completed_task_count,
      bucket.repeated_completed_task_count,
    ]);
  }

  function reportBlockedReasonRows(breakdown) {
    return (Array.isArray(breakdown) ? breakdown : []).map((item) => [
      item.reason,
      item.task_count,
    ]);
  }

  function reportTemporalRows(summary) {
    return [
      ["当前逾期", summary.overdue_task_count],
      ["未来 3 天内到期（含今天）", summary.due_soon_task_count],
      ["逾期 1–3 天", summary.overdue_1_3_days_count],
      ["逾期 4–7 天", summary.overdue_4_7_days_count],
      ["逾期 8–14 天", summary.overdue_8_14_days_count],
      ["逾期 15–30 天", summary.overdue_15_30_days_count],
      ["逾期 31 天及以上", summary.overdue_31_plus_days_count],
      ["超过 7 天未更新", summary.stale_task_count],
      ["阻塞不足 1 天", summary.blocked_under_1_day_count],
      ["阻塞 1–3 天", summary.blocked_1_3_days_count],
      ["阻塞 4–7 天", summary.blocked_4_7_days_count],
      ["阻塞 8–14 天", summary.blocked_8_14_days_count],
      ["阻塞 15 天及以上", summary.blocked_15_plus_days_count],
      ["阻塞状态事件异常", summary.blocked_state_event_mismatch_count],
      ["窗口新增任务", summary.created_task_count],
      ["首次完成", summary.first_completed_task_count],
      ["重复完成", summary.repeated_completed_task_count],
      [
        "按时完成率",
        summary.on_time_completion_percent == null
          ? "暂无样本"
          : reportPercent(summary.on_time_completion_percent),
      ],
      [
        "按时完成样本",
        `${summary.on_time_completed_count}/${summary.on_time_eligible_count}`,
      ],
      ["累计阻塞时长", reportDuration(summary.blocked_duration_ms)],
    ];
  }

  async function loadReports() {
    const requestVersion = ++reportsRequestVersion;
    const isCurrent = () => requestVersion === reportsRequestVersion;
    reportsMessage.textContent = "正在读取当前用户可访问的统计数据…";
    reportsMessage.dataset.state = "info";
    personalContainer.replaceChildren();
    personalTimeContainer?.replaceChildren();
    personalTrendContainer?.replaceChildren();
    if (personalTimeWindowLabel) personalTimeWindowLabel.textContent = "";
    teamContainer.replaceChildren();
    projectContainer.replaceChildren();

    const selectedDays = personalWindowSelect?.value || "30";
    const selectedGranularity = trendGranularitySelect?.value || "day";
    const timeWindowQuery = `days=${encodeURIComponent(selectedDays)}&granularity=${encodeURIComponent(selectedGranularity)}`;
    const [personalOutcome, personalTimeOutcome, teamsOutcome, projectsOutcome] = await Promise.allSettled([
      requestDirectoryJson("/api/analytics/personal"),
      requestDirectoryJson(`/api/analytics/personal/time?${timeWindowQuery}`),
      requestDirectoryJson("/api/teams"),
      requestDirectoryJson("/api/projects"),
    ]);
    if (!isCurrent()) return;

    let hasErrors = false;
    if (personalOutcome.status === "fulfilled" && personalOutcome.value.summary) {
      const personal = personalOutcome.value.summary;
      personalContainer.replaceChildren(
        reportMetric("任务总数", personal.total_task_count),
        reportMetric("待处理", personal.todo_count),
        reportMetric("进行中", personal.in_progress_count),
        reportMetric("已阻塞", personal.blocked_count),
        reportMetric("待验收", personal.review_count),
        reportMetric("已完成", personal.done_count),
      );
    } else {
      hasErrors = true;
      const reason = personalOutcome.status === "rejected"
        ? personalOutcome.reason
        : new Error("个人统计数据暂时不可用。");
      reportSectionError(
        personalContainer,
        reason instanceof Error ? reason.message : "个人统计数据暂时不可用。",
      );
    }

    if (personalTimeOutcome.status === "fulfilled"
      && personalTimeOutcome.value.summary
      && personalTimeOutcome.value.window
      && personalTimeContainer) {
      const temporal = personalTimeOutcome.value.summary;
      const window = personalTimeOutcome.value.window;
      const granularityLabels = { day: "按日", week: "按周（周一起始）", month: "按月" };
      personalTimeWindowLabel.textContent =
        `统计窗口：${window.start_date} 至 ${window.end_date}（${window.span_days} 个上海自然日，${granularityLabels[selectedGranularity] || selectedGranularity}）`;
      personalTimeContainer.replaceChildren(
        reportMetric("当前逾期", temporal.overdue_task_count),
        reportMetric("未来 3 天内到期（含今天）", temporal.due_soon_task_count),
        reportMetric("逾期 1–3 天", temporal.overdue_1_3_days_count),
        reportMetric("逾期 4–7 天", temporal.overdue_4_7_days_count),
        reportMetric("逾期 8–14 天", temporal.overdue_8_14_days_count),
        reportMetric("逾期 15–30 天", temporal.overdue_15_30_days_count),
        reportMetric("逾期 31 天及以上", temporal.overdue_31_plus_days_count),
        reportMetric("超过 7 天未更新", temporal.stale_task_count),
        reportMetric("阻塞不足 1 天", temporal.blocked_under_1_day_count),
        reportMetric("阻塞 1–3 天", temporal.blocked_1_3_days_count),
        reportMetric("阻塞 4–7 天", temporal.blocked_4_7_days_count),
        reportMetric("阻塞 8–14 天", temporal.blocked_8_14_days_count),
        reportMetric("阻塞 15 天及以上", temporal.blocked_15_plus_days_count),
        reportMetric("阻塞状态事件异常", temporal.blocked_state_event_mismatch_count),
        reportMetric("窗口新增任务", temporal.created_task_count),
        reportMetric("首次完成", temporal.first_completed_task_count),
        reportMetric("重复完成", temporal.repeated_completed_task_count),
        reportMetric(
          "按时完成率",
          temporal.on_time_completion_percent == null
            ? "暂无样本"
            : reportPercent(temporal.on_time_completion_percent),
        ),
        reportMetric(
          "按时完成样本",
          `${temporal.on_time_completed_count}/${temporal.on_time_eligible_count}`,
        ),
        reportMetric("累计阻塞时长", reportDuration(temporal.blocked_duration_ms)),
      );
      personalTrendContainer?.replaceChildren(
        reportTable(
          ["周期开始", "新增任务", "首次完成", "重复完成"],
          reportTrendRows(personalTimeOutcome.value.trend),
        ),
        reportTable(
          ["当前阻塞原因", "阻塞任务数"],
          reportBlockedReasonRows(personalTimeOutcome.value.blocked_reason_breakdown),
        ),
      );
    } else {
      hasErrors = true;
      const reason = personalTimeOutcome.status === "rejected"
        ? personalTimeOutcome.reason
        : new Error("个人时间统计数据暂时不可用。");
      if (personalTimeContainer) {
        reportSectionError(
          personalTimeContainer,
          reason instanceof Error ? reason.message : "个人时间统计数据暂时不可用。",
        );
      }
    }

    if (teamsOutcome.status === "fulfilled" && Array.isArray(teamsOutcome.value.teams)) {
      const teams = teamsOutcome.value.teams;
      fillReportScopeOptions(teamCsvScope, teams, (team) => team.name);
      if (teamCsvButton) teamCsvButton.disabled = teams.length === 0 || !teamCsvScope?.value;
      if (teamTimeCsvButton) teamTimeCsvButton.disabled = teams.length === 0 || !teamCsvScope?.value;
      const [teamResults, teamTimeResults] = await Promise.all([
        Promise.allSettled(teams.map(async (team) => ({
          team,
          result: await requestDirectoryJson(
            `/api/teams/${encodeURIComponent(team.id)}/analytics/workload`,
          ),
        }))),
        Promise.allSettled(teams.map((team) => requestDirectoryJson(
          `/api/teams/${encodeURIComponent(team.id)}/analytics/time?${timeWindowQuery}`,
        ))),
      ]);
      if (!isCurrent()) return;

      const teamCards = [];
      for (let index = 0; index < teamResults.length; index += 1) {
        const outcome = teamResults[index];
        const team = teams[index];
        const timeOutcome = teamTimeResults[index];
        const card = reportCard(team.name, team.team_key);
        let members = [];

        if (outcome.status === "fulfilled") {
          members = Array.isArray(outcome.value.result.members) ? outcome.value.result.members : [];
          const totals = members.reduce((sum, member) => ({
            active: sum.active + Number(member.active_task_count || 0),
            blocked: sum.blocked + Number(member.blocked_count || 0),
            estimated: sum.estimated + Number(member.estimated_minutes || 0),
          }), { active: 0, blocked: 0, estimated: 0 });
          const summary = document.createElement("p");
          summary.className = "directory-description";
          summary.textContent = `未完成任务 ${totals.active} · 阻塞 ${totals.blocked} · 预计工时 ${totals.estimated} 分钟`;
          card.append(summary);
          card.append(reportTable(
            ["成员", "待处理", "进行中", "阻塞", "待验收", "预计工时（分钟）"],
            members.map((member) => [
              member.display_name,
              member.todo_count,
              member.in_progress_count,
              member.blocked_count,
              member.review_count,
              member.estimated_minutes,
            ]),
          ));
          if (members.length === 0) {
            const empty = document.createElement("p");
            empty.className = "directory-hint";
            empty.textContent = "当前团队没有有效成员或可统计任务。";
            card.append(empty);
          }
        } else {
          hasErrors = true;
          const error = document.createElement("p");
          error.className = "dashboard-message";
          error.dataset.state = "error";
          error.textContent = timeOutcome?.status === "fulfilled"
            ? "团队成员工作量暂时不可用；时间统计仍可查看。"
            : "团队成员工作量暂时不可用。";
          card.append(error);
        }

        if (timeOutcome?.status === "fulfilled"
          && timeOutcome.value.summary
          && timeOutcome.value.window) {
          const timeWindow = document.createElement("p");
          timeWindow.className = "directory-hint";
          timeWindow.textContent =
            `时间窗口：${timeOutcome.value.window.start_date} 至 ${timeOutcome.value.window.end_date}（上海自然日）`;
          card.append(timeWindow);
          card.append(reportTable(["团队时间指标", "数值"], reportTemporalRows(timeOutcome.value.summary)));
          card.append(reportTable(
            ["当前阻塞原因", "阻塞任务数"],
            reportBlockedReasonRows(timeOutcome.value.blocked_reason_breakdown),
          ));
          card.append(reportTable(
            ["周期开始", "新增任务", "首次完成", "重复完成"],
            reportTrendRows(timeOutcome.value.trend),
          ));
        } else {
          hasErrors = true;
          const timeError = document.createElement("p");
          timeError.className = "directory-hint";
          timeError.textContent = outcome.status === "fulfilled"
            ? "团队时间统计暂时不可用；成员工作量仍可查看。"
            : "团队时间统计暂时不可用。";
          card.append(timeError);
        }
        teamCards.push(card);
      }
      teamContainer.replaceChildren(...teamCards);
      if (teamCards.length === 0) {
        const empty = document.createElement("p");
        empty.className = "directory-hint";
        empty.textContent = "当前账号没有可访问的团队。";
        teamContainer.append(empty);
      }
    } else {
      hasErrors = true;
      const reason = teamsOutcome.status === "rejected"
        ? teamsOutcome.reason
        : new Error("团队列表响应格式无效。");
      reportSectionError(
        teamContainer,
        reason instanceof Error ? reason.message : "团队统计暂时不可用。",
      );
    }

    if (!isCurrent()) return;
    if (projectsOutcome.status === "fulfilled" && Array.isArray(projectsOutcome.value.projects)) {
      const projects = projectsOutcome.value.projects;
      fillReportScopeOptions(projectCsvScope, projects, (project) => project.name);
      if (projectCsvButton) projectCsvButton.disabled = projects.length === 0 || !projectCsvScope?.value;
      if (projectTimeCsvButton) projectTimeCsvButton.disabled = projects.length === 0 || !projectCsvScope?.value;
      const [projectResults, projectTimeResults] = await Promise.all([
        Promise.allSettled(projects.map(async (project) => ({
          project,
          result: await requestDirectoryJson(
            `/api/projects/${encodeURIComponent(project.id)}/analytics/progress`,
          ),
        }))),
        Promise.allSettled(projects.map((project) => requestDirectoryJson(
          `/api/projects/${encodeURIComponent(project.id)}/analytics/time?${timeWindowQuery}`,
        ))),
      ]);
      if (!isCurrent()) return;

      const projectCards = [];
      for (let index = 0; index < projectResults.length; index += 1) {
        const outcome = projectResults[index];
        const timeOutcome = projectTimeResults[index];
        const project = projects[index];
        const card = reportCard(project.name, project.project_key);

        if (outcome.status === "fulfilled") {
          const summary = outcome.value.result.summary;
          if (!summary) {
            const empty = document.createElement("p");
            empty.className = "directory-hint";
            empty.textContent = "当前项目暂无可用任务统计。";
            card.append(empty);
          } else {
            card.append(reportTable(
              ["指标", "数值"],
              [
                ["有效任务", summary.active_task_count],
                ["已完成", summary.completed_task_count],
                ["已取消", summary.cancelled_task_count],
                ["任务完成率", reportPercent(summary.task_completion_percent)],
                ["预计工时覆盖率", reportPercent(summary.estimate_coverage_percent)],
                ["工时加权进度", reportPercent(summary.weighted_progress_percent)],
              ],
            ));
            if (summary.is_partial_estimate) {
              const note = document.createElement("p");
              note.className = "directory-hint";
              note.textContent = "部分任务未填写预计工时；工时加权进度仅代表已估算任务。";
              card.append(note);
            }
          }
        } else {
          hasErrors = true;
          const error = document.createElement("p");
          error.className = "dashboard-message";
          error.dataset.state = "error";
          error.textContent = timeOutcome?.status === "fulfilled"
            ? "项目进度统计暂时不可用；项目时间统计仍可查看。"
            : "项目进度统计暂时不可用。";
          card.append(error);
        }

        if (timeOutcome?.status === "fulfilled"
          && timeOutcome.value.summary
          && timeOutcome.value.window) {
          const timeWindow = document.createElement("p");
          timeWindow.className = "directory-hint";
          timeWindow.textContent =
            `时间窗口：${timeOutcome.value.window.start_date} 至 ${timeOutcome.value.window.end_date}（上海自然日）`;
          card.append(timeWindow);
          card.append(reportTable(["项目时间指标", "数值"], reportTemporalRows(timeOutcome.value.summary)));
          card.append(reportTable(
            ["当前阻塞原因", "阻塞任务数"],
            reportBlockedReasonRows(timeOutcome.value.blocked_reason_breakdown),
          ));
          card.append(reportTable(
            ["周期开始", "新增任务", "首次完成", "重复完成"],
            reportTrendRows(timeOutcome.value.trend),
          ));
        } else {
          hasErrors = true;
          const timeError = document.createElement("p");
          timeError.className = "directory-hint";
          timeError.textContent = outcome.status === "fulfilled"
            ? "项目时间统计暂时不可用；项目进度仍可查看。"
            : "项目时间统计暂时不可用。";
          card.append(timeError);
        }
        projectCards.push(card);
      }
      projectContainer.replaceChildren(...projectCards);
      if (projectCards.length === 0) {
        const empty = document.createElement("p");
        empty.className = "directory-hint";
        empty.textContent = "当前账号没有可访问的项目。";
        projectContainer.append(empty);
      }
    } else {
      hasErrors = true;
      const reason = projectsOutcome.status === "rejected"
        ? projectsOutcome.reason
        : new Error("项目列表响应格式无效。");
      reportSectionError(
        projectContainer,
        reason instanceof Error ? reason.message : "项目统计暂时不可用。",
      );
    }

    if (!isCurrent()) return;
    reportsMessage.textContent = hasErrors
      ? "部分统计数据加载失败；已保留成功加载的统计维度，可刷新重试。"
      : "个人状态与时间统计、团队工作量和项目进度已更新。团队与项目分开展示，避免同一任务跨维度重复计数。";
    reportsMessage.dataset.state = hasErrors ? "warning" : "success";
  }

  void loadReports();
}

const adminManagement = document.querySelector("#admin-management");
if (adminManagement) {
  const adminMessage = document.querySelector("#admin-message");
  const roleForm = document.querySelector("#role-management-form");
  const roleScopeType = document.querySelector("#role-scope-type");
  const roleScopeId = document.querySelector("#role-scope-id");
  const roleTargetUser = document.querySelector("#role-target-user");
  const roleKey = document.querySelector("#role-key");
  const roleMessage = document.querySelector("#role-management-message");
  const roleGrantButton = document.querySelector("#role-grant-button");
  const roleRevokeButton = document.querySelector("#role-revoke-button");
  const delegationForm = document.querySelector("#delegation-management-form");
  const delegationScopeType = document.querySelector("#delegation-scope-type");
  const delegationScopeId = document.querySelector("#delegation-scope-id");
  const delegationTargetUser = document.querySelector("#delegation-target-user");
  const delegationPermission = document.querySelector("#delegation-permission");
  const delegationStart = document.querySelector("#delegation-start");
  const delegationExpiry = document.querySelector("#delegation-expiry");
  const delegationMessage = document.querySelector("#delegation-message");
  const delegationList = document.querySelector("#delegation-list");
  const managerPanel = document.querySelector("#manager-management");
  const managerScopeId = document.querySelector("#manager-scope-id");
  const managerTargetUser = document.querySelector("#manager-target-user");
  const managerNewManager = document.querySelector("#manager-new-manager");
  const managerReason = document.querySelector("#manager-change-reason");
  const managerMessage = document.querySelector("#manager-change-message");
  const adminDirectoryTeam = document.querySelector("#admin-directory-team");
  const adminDirectoryRefresh = document.querySelector("#admin-directory-refresh");
  const adminDirectoryMessage = document.querySelector("#admin-directory-message");
  const adminDirectoryMembers = document.querySelector("#admin-directory-members");
  const globalUserDirectoryPanel = document.querySelector("#global-user-directory");
  const globalUserDirectoryForm = document.querySelector("#global-user-directory-filter");
  const globalUserDirectoryStatus = document.querySelector("#global-user-directory-status");
  const globalUserDirectorySearch = document.querySelector("#global-user-directory-search");
  const globalUserDirectoryMessage = document.querySelector("#global-user-directory-message");
  const globalUserDirectoryList = document.querySelector("#global-user-directory-list");
  const globalUserDirectoryMore = document.querySelector("#global-user-directory-more");
  const managerUserDirectoryPanel = document.querySelector("#manager-user-directory");
  const managerUserDirectoryForm = document.querySelector("#manager-user-directory-filter");
  const managerUserDirectoryTeam = document.querySelector("#manager-user-directory-team");
  const managerUserDirectoryStatus = document.querySelector("#manager-user-directory-status");
  const managerUserDirectorySearch = document.querySelector("#manager-user-directory-search");
  const managerUserDirectoryMessage = document.querySelector("#manager-user-directory-message");
  const managerUserDirectoryList = document.querySelector("#manager-user-directory-list");
  const managerUserDirectoryMore = document.querySelector("#manager-user-directory-more");
  const membershipManagement = document.querySelector("#membership-management");
  const teamMembershipPanel = document.querySelector("#team-membership-panel");
  const teamMembershipForm = document.querySelector("#team-membership-form");
  const teamMembershipScope = document.querySelector("#team-membership-scope");
  const teamMembershipCandidate = document.querySelector("#team-membership-candidate");
  const teamMembershipAddButton = document.querySelector("#team-membership-add-button");
  const teamMembershipMessage = document.querySelector("#team-membership-message");
  const teamMembershipList = document.querySelector("#team-membership-list");
  const projectMembershipPanel = document.querySelector("#project-membership-panel");
  const projectMembershipForm = document.querySelector("#project-membership-form");
  const projectMembershipScope = document.querySelector("#project-membership-scope");
  const projectMembershipCandidate = document.querySelector("#project-membership-candidate");
  const projectMembershipAddButton = document.querySelector("#project-membership-add-button");
  const projectMembershipMessage = document.querySelector("#project-membership-message");
  const projectMembershipList = document.querySelector("#project-membership-list");
  const auditPanel = document.querySelector("#audit-management");
  const auditFilterForm = document.querySelector("#audit-filter-form");
  const auditFrom = document.querySelector("#audit-from");
  const auditTo = document.querySelector("#audit-to");
  const auditActorId = document.querySelector("#audit-actor-id");
  const auditTargetType = document.querySelector("#audit-target-type");
  const auditTargetId = document.querySelector("#audit-target-id");
  const auditAction = document.querySelector("#audit-action");
  const auditMessage = document.querySelector("#audit-message");
  const auditList = document.querySelector("#audit-list");
  const auditLoadMoreButton = document.querySelector("#audit-load-more");
  const auditExportButton = document.querySelector("#audit-export-button");
  const auditSearchButton = document.querySelector("#audit-search-button");
  const accountCreatePanel = document.querySelector("#account-create-panel");
  const accountCreateForm = document.querySelector("#account-create-form");
  const accountCreateUsername = document.querySelector("#account-create-username");
  const accountCreateDisplayName = document.querySelector("#account-create-display-name");
  const accountCreateEmail = document.querySelector("#account-create-email");
  const accountCreateTeam = document.querySelector("#account-create-team");
  const accountCreateManagerField = document.querySelector("#account-create-manager-field");
  const accountCreateManager = document.querySelector("#account-create-manager");
  const accountCreateRole = document.querySelector("#account-create-role");
  const accountCreateMessage = document.querySelector("#account-create-message");
  const accountCreateSubmit = document.querySelector("#account-create-submit");
  const oneTimeCredential = document.querySelector("#one-time-credential");
  const oneTimeCredentialUsername = document.querySelector("#one-time-credential-username");
  const oneTimeCredentialPassword = document.querySelector("#one-time-credential-password");
  const oneTimeCredentialCopy = document.querySelector("#one-time-credential-copy");

  let teams = [];
  let projects = [];
  let grants = [];
  let delegations = [];
  let adminDirectoryRequestVersion = 0;
  let globalUserDirectoryRequestVersion = 0;
  let managerUserDirectoryRequestVersion = 0;
  let globalUserDirectoryDetailRequestVersion = 0;
  let managerUserDirectoryDetailRequestVersion = 0;
  let globalUserDirectoryNextCursor = null;
  let managerUserDirectoryNextCursor = null;
  let roleMembersRequestVersion = 0;
  let delegationMembersRequestVersion = 0;
  let managerMembersRequestVersion = 0;
  let teamMembershipRequestVersion = 0;
  let projectMembershipRequestVersion = 0;
  let auditRequestVersion = 0;
  let auditNextCursorCreatedAt = null;
  let auditNextCursorId = null;

  async function managementGet(url) {
    const response = await fetch(url, {
      method: "GET",
      credentials: "same-origin",
      headers: { accept: "application/json" },
    });
    if (!response.ok) {
      const error = new Error(response.status === 401
        ? "当前没有有效登录会话。"
        : response.status === 403 ? "当前账号没有访问权限。" : `请求失败（HTTP ${response.status}）`);
      error.status = response.status;
      throw error;
    }
    return response.json();
  }

  async function managementPatch(url, body) {
    const response = await fetch(url, {
      method: "PATCH",
      credentials: "same-origin",
      headers: { accept: "application/json", "content-type": "application/json" },
      body: JSON.stringify(body),
    });
    let result;
    try { result = await response.json(); }
    catch { throw new Error(`请求失败（HTTP ${response.status}）`); }
    if (!response.ok || !result.ok) {
      const error = new Error(result.error || `请求失败（HTTP ${response.status}）`);
      error.status = response.status;
      throw error;
    }
    return result;
  }

  async function managementPost(url, body) {
    const response = await fetch(url, {
      method: "POST",
      credentials: "same-origin",
      headers: { accept: "application/json", "content-type": "application/json" },
      body: JSON.stringify(body),
    });
    let result;
    try { result = await response.json(); }
    catch { throw new Error("请求失败（HTTP " + response.status + "）"); }
    if (!response.ok || !result.ok) {
      const messages = {
        password_kdf_unavailable: "生产密码 KDF 尚未完成 Workers Free 资源验收，账号凭据操作保持关闭。",
        permission_denied: "当前账号没有执行此操作的权限。",
        account_conflict: "用户名或邮箱已被使用，或账号正在被并发创建。",
        user_not_found: "目标账号不存在。",
        archived_account_immutable: "已归档账号不能重置密码。",
      };
      const error = new Error(messages[result.error] || result.error || ("请求失败（HTTP " + response.status + "）"));
      error.status = response.status;
      error.code = result.error;
      throw error;
    }
    return result;
  }

  function managementStatus(target, message, state = "info") {
    target.textContent = message;
    target.dataset.state = state;
  }

  function fillOptions(select, items, label, includeEmpty = false) {
    select.replaceChildren();
    if (includeEmpty) {
      const empty = document.createElement("option");
      empty.value = "";
      empty.textContent = "无直属上级";
      select.append(empty);
    }
    for (const item of items) {
      const option = document.createElement("option");
      option.value = String(item.id);
      option.textContent = label(item);
      select.append(option);
    }
  }

  function resourcesFor(scopeType) {
    return scopeType === "team" ? teams : projects;
  }

  function permissionFor(key, scopeType, scopeId) {
    return grants.some((grant) =>
      grant.source === "direct"
      && grant.permission_key === key
      && grant.scope_type === scopeType
      && Number(grant.scope_id) === Number(scopeId)
    );
  }

  function isSystemAdmin() {
    return grants.some((grant) =>
      grant.source === "direct"
      && grant.permission_key === "system:admin"
      && grant.scope_type === "global"
    );
  }

  function updateRoleOptions() {
    const scopeType = roleScopeType.value;
    const scopeId = Number(roleScopeId.value);
    const admin = isSystemAdmin();
    const choices = scopeType === "team"
      ? [
          ["team_member", "团队成员", "role:assign:team_member"],
          ["team_leader", "组长", "role:assign:team_leader"],
          ["team_supervisor", "主管", "role:assign:team_supervisor"],
          ["team_manager", "经理", null],
        ]
      : [
          ["project_member", "项目成员", "project:manage_members"],
          ["project_leader", "项目负责人", null],
        ];
    const available = choices.filter(([, , permission]) =>
      admin || (permission != null && permissionFor(permission, scopeType, scopeId))
    );
    roleKey.replaceChildren();
    for (const [value, label] of available) {
      const option = document.createElement("option");
      option.value = value;
      option.textContent = label;
      roleKey.append(option);
    }
    roleGrantButton.disabled = available.length === 0 || !roleTargetUser.value;
    roleRevokeButton.disabled = available.length === 0 || !roleTargetUser.value;
  }

  async function loadScopedMembers(scopeType, scopeId, targetSelect, managerSelect = null, isCurrent = () => true) {
    const url = scopeType === "team"
      ? `/api/teams/${encodeURIComponent(scopeId)}/members`
      : `/api/projects/${encodeURIComponent(scopeId)}/members`;
    const result = await requestDirectoryJson(url);
    if (!isCurrent()) return [];
    const members = result.members;
    fillOptions(targetSelect, members, (member) => `${member.display_name}（#${member.id}）`);
    if (managerSelect) {
      managerSelect.replaceChildren();
      const placeholder = document.createElement("option");
      placeholder.value = "";
      placeholder.disabled = true;
      placeholder.selected = true;
      placeholder.textContent = "请选择新的直属上级";
      managerSelect.append(placeholder);

      const clearOption = document.createElement("option");
      clearOption.value = "__clear__";
      clearOption.textContent = "明确清空直属上级";
      managerSelect.append(clearOption);

      for (const member of members) {
        const option = document.createElement("option");
        option.value = String(member.id);
        option.textContent = `${member.display_name}（#${member.id}）`;
        managerSelect.append(option);
      }
    }
    return members;
  }

  async function refreshRoleMembers() {
    const requestVersion = ++roleMembersRequestVersion;
    if (!roleScopeId.value) {
      fillOptions(roleTargetUser, [], () => "");
      updateRoleOptions();
      return;
    }
    const scopeType = roleScopeType.value;
    const scopeId = roleScopeId.value;
    try {
      await loadScopedMembers(scopeType, scopeId, roleTargetUser, null, () => requestVersion === roleMembersRequestVersion);
      if (requestVersion !== roleMembersRequestVersion) return;
      updateRoleOptions();
    } catch (error) {
      if (requestVersion === roleMembersRequestVersion) {
        managementStatus(roleMessage, error instanceof Error ? error.message : "成员列表加载失败。", "error");
      }
    }
  }

  async function refreshDelegationMembers() {
    const requestVersion = ++delegationMembersRequestVersion;
    if (!delegationScopeId.value) {
      fillOptions(delegationTargetUser, [], () => "");
      updateDelegationPermissions();
      return;
    }
    const scopeType = delegationScopeType.value;
    const scopeId = delegationScopeId.value;
    try {
      await loadScopedMembers(scopeType, scopeId, delegationTargetUser, null, () => requestVersion === delegationMembersRequestVersion);
      if (requestVersion !== delegationMembersRequestVersion) return;
      updateDelegationPermissions();
    } catch (error) {
      if (requestVersion === delegationMembersRequestVersion) {
        managementStatus(delegationMessage, error instanceof Error ? error.message : "代理人列表加载失败。", "error");
      }
    }
  }

  function updateDelegationPermissions() {
    const scopeType = delegationScopeType.value;
    const scopeId = Number(delegationScopeId.value);
    const delegationKey = scopeType === "team" ? "permission:delegate" : "permission:delegate:project";
    const delegable = new Set([
      "task:manage",
      "task:assign",
      "task:assign:project",
      "task:reopen",
      "task:review",
      "task:reopen:project",
    ]);
    const available = grants.filter((grant) =>
      grant.source === "direct"
      && grant.scope_type === scopeType
      && Number(grant.scope_id) === scopeId
      && delegable.has(grant.permission_key)
      && permissionFor(delegationKey, scopeType, scopeId)
    );
    delegationPermission.replaceChildren();
    for (const grant of available) {
      const option = document.createElement("option");
      option.value = grant.permission_key;
      option.textContent = grant.permission_key;
      delegationPermission.append(option);
    }
    if (available.length === 0) {
      managementStatus(delegationMessage, "当前资源范围没有可委派的直接权限，或缺少 permission:delegate 授权。", "warning");
    } else {
      managementStatus(delegationMessage, "仅显示本人直接持有且允许代理的权限。", "info");
    }
  }

  function refreshResourceOptions(scopeType, resourceSelect) {
    fillOptions(resourceSelect, resourcesFor(scopeType), (resource) => resource.name);
  }

  function updateManagerChoices() {
    const selectedTarget = Number(managerTargetUser.value);
    for (const option of managerNewManager.options) {
      option.disabled = Boolean(option.value) && Number(option.value) === selectedTarget;
    }
  }

  async function refreshManagerTargets() {
    const requestVersion = ++managerMembersRequestVersion;
    if (!managerScopeId.value) {
      fillOptions(managerTargetUser, [], () => "");
      managerNewManager.replaceChildren();
      return;
    }
    const scopeId = managerScopeId.value;
    try {
      const members = await loadScopedMembers(
        "team",
        scopeId,
        managerTargetUser,
        managerNewManager,
        () => requestVersion === managerMembersRequestVersion,
      );
      if (requestVersion !== managerMembersRequestVersion) return;
      if (members.length === 0) {
        managementStatus(managerMessage, "当前团队没有可调整的成员。", "warning");
      }
      updateManagerChoices();
    } catch (error) {
      if (requestVersion === managerMembersRequestVersion) {
        managementStatus(
          managerMessage,
          error instanceof Error ? error.message : "成员列表加载失败。",
          "error",
        );
      }
    }
  }

  async function loadAdminDirectory() {
    const requestVersion = ++adminDirectoryRequestVersion;
    if (!adminDirectoryTeam.value) {
      adminDirectoryMembers.replaceChildren();
      managementStatus(adminDirectoryMessage, "当前账号没有可访问的团队。", "warning");
      adminDirectoryRefresh.disabled = false;
      return;
    }
    adminDirectoryRefresh.disabled = true;
    managementStatus(adminDirectoryMessage, "正在读取团队成员…", "info");
    try {
      const result = await requestDirectoryJson(
        `/api/teams/${encodeURIComponent(adminDirectoryTeam.value)}/members`,
      );
      if (requestVersion !== adminDirectoryRequestVersion) return;
      const table = document.createElement("table");
      table.className = "directory-table";
      const headers = ["用户 ID", "登录账号", "显示名称", "直属上级 ID"];
      const thead = document.createElement("thead");
      const headerRow = document.createElement("tr");
      for (const label of headers) {
        const cell = document.createElement("th");
        cell.textContent = label;
        headerRow.append(cell);
      }
      thead.append(headerRow);
      table.append(thead);
      const tbody = document.createElement("tbody");
      for (const member of result.members) {
        const row = document.createElement("tr");
        for (const value of [member.id, member.username, member.display_name, member.manager_id ?? "—"]) {
          const cell = document.createElement("td");
          cell.textContent = String(value);
          row.append(cell);
        }
        tbody.append(row);
      }
      table.append(tbody);
      adminDirectoryMembers.replaceChildren(table);
      managementStatus(
        adminDirectoryMessage,
        result.members.length === 0 ? "当前团队没有有效成员。" : `已加载 ${result.members.length} 名成员。`,
        "success",
      );
    } catch (error) {
      if (requestVersion === adminDirectoryRequestVersion) {
        adminDirectoryMembers.replaceChildren();
        managementStatus(adminDirectoryMessage, error instanceof Error ? error.message : "团队成员目录暂时不可用。", error?.status === 401 ? "warning" : "error");
      }
    } finally {
      if (requestVersion === adminDirectoryRequestVersion) {
        adminDirectoryRefresh.disabled = false;
      }
    }
  }

  function userStatusLabel(status) {
    return ({
      pending: "待激活",
      active: "正常",
      disabled: "已禁用",
      archived: "已归档",
    })[status] || status;
  }

  function renderUserDirectoryTable(
    container,
    users,
    append,
    canManageStatus = false,
    canManageProfile = false,
    canResetPassword = false,
    canArchiveAccount = false,
    canViewDetail = false,
    detailRequiresActive = false,
    directoryScope = "admin",
  ) {
    let table = append ? container.querySelector("table") : null;
    if (!table) {
      container.replaceChildren();
      table = document.createElement("table");
      table.className = "directory-table";
      const header = document.createElement("thead");
      const headerRow = document.createElement("tr");
      const hasActions = canManageStatus || canManageProfile || canResetPassword || canArchiveAccount || canViewDetail;
      const headers = ["用户 ID", "登录账号", "显示名称", "状态", "直属上级", "创建时间"];
      if (hasActions) headers.push("管理操作");
      for (const label of headers) {
        const cell = document.createElement("th");
        cell.textContent = label;
        headerRow.append(cell);
      }
      header.append(headerRow);
      table.append(header, document.createElement("tbody"));
      container.append(table);
    }
    const body = table.querySelector("tbody");
    for (const user of users) {
      const row = document.createElement("tr");
      const createdAt = new Date(Number(user.created_at));
      const createdLabel = Number.isFinite(createdAt.getTime())
        ? createdAt.toLocaleString("zh-CN", { hour12: false })
        : String(user.created_at);
      for (const value of [
        user.id,
        user.username,
        user.display_name,
        userStatusLabel(user.status),
        user.manager_id ?? "—",
        createdLabel,
      ]) {
        const cell = document.createElement("td");
        cell.textContent = String(value);
        row.append(cell);
      }
      if (canManageStatus || canManageProfile || canResetPassword || canArchiveAccount || canViewDetail) {
        const cell = document.createElement("td");
        if (canManageStatus) {
          if (user.status === "active" || user.status === "pending" || user.status === "disabled") {
            const action = user.status === "disabled" ? "enable" : "disable";
            const button = document.createElement("button");
            button.type = "button";
            button.className = "directory-action";
            button.textContent = action === "enable" ? "启用账号" : "禁用账号";
            button.addEventListener("click", () => {
              void changeAccountStatus(user, action, button);
            });
            cell.append(button);
          }
        }
        if (canManageProfile && user.status !== "archived") {
          const button = document.createElement("button");
          button.type = "button";
          button.className = "directory-action account-profile-edit-button";
          button.textContent = "编辑资料";
          button.addEventListener("click", () => {
            openAccountProfileEditor(user, row);
          });
          cell.append(button);
        }
        if (canViewDetail && (!detailRequiresActive || user.status === "active")) {
          const button = document.createElement("button");
          button.type = "button";
          button.className = "directory-action account-detail-open-button";
          button.textContent = "查看详情";
          button.addEventListener("click", () => {
            void toggleAccountDetail(user, row, button, directoryScope);
          });
          cell.append(button);
        }
        if (canArchiveAccount && user.status === "disabled") {
          const button = document.createElement("button");
          button.type = "button";
          button.className = "directory-action account-archive-button";
          button.textContent = "归档账号";
          button.addEventListener("click", () => {
            void archiveAccount(user, button);
          });
          cell.append(button);
        }
        if (canResetPassword && user.status !== "archived") {
          const button = document.createElement("button");
          button.type = "button";
          button.className = "directory-action";
          button.textContent = "重置密码";
          button.addEventListener("click", () => {
            void resetAccountPassword(user, button);
          });
          cell.append(button);
        }
        if (cell.childElementCount === 0) cell.textContent = "不可操作";
        row.append(cell);
      }
      body.append(row);
    }
    if (!append && users.length === 0) {
      const row = document.createElement("tr");
      const cell = document.createElement("td");
      cell.colSpan = canManageStatus || canManageProfile || canResetPassword || canArchiveAccount || canViewDetail ? 7 : 6;
      cell.textContent = "当前筛选条件没有账号记录。";
      row.append(cell);
      body.append(row);
    }
  }

  function appendAccountDetailSection(container, heading, records, fields, emptyLabel) {
    const section = document.createElement("section");
    section.className = "account-detail-section";
    const title = document.createElement("h4");
    title.textContent = heading;
    section.append(title);
    if (!Array.isArray(records) || records.length === 0) {
      const empty = document.createElement("p");
      empty.className = "directory-hint";
      empty.textContent = emptyLabel;
      section.append(empty);
      container.append(section);
      return;
    }

    const table = document.createElement("table");
    table.className = "directory-table";
    const thead = document.createElement("thead");
    const header = document.createElement("tr");
    for (const [, label] of fields) {
      const cell = document.createElement("th");
      cell.textContent = label;
      header.append(cell);
    }
    thead.append(header);
    table.append(thead);
    const tbody = document.createElement("tbody");
    for (const record of records) {
      const row = document.createElement("tr");
      for (const [key] of fields) {
        const cell = document.createElement("td");
        cell.textContent = record[key] == null || record[key] === ""
          ? "—"
          : String(record[key]);
        row.append(cell);
      }
      tbody.append(row);
    }
    table.append(tbody);
    section.append(table);
    container.append(section);
  }

  async function toggleAccountDetail(user, userRow, button, scopeType) {
    const isAdminDirectory = scopeType === "admin";
    const teamId = isAdminDirectory ? null : Number(managerUserDirectoryTeam.value);
    if (isAdminDirectory) {
      if (!hasDirectGlobalPermission("user:read:all")) return;
    } else if (
      !Number.isSafeInteger(teamId)
      || teamId <= 0
      || !permissionFor("user:read:team", "team", teamId)
    ) {
      return;
    }
    const body = userRow.parentElement;
    if (!body) return;
    const directoryControls = accountDirectoryControls(scopeType);
    const directoryRequestVersion = directoryControls.currentVersion();
    const detailRequestVersion = isAdminDirectory
      ? ++globalUserDirectoryDetailRequestVersion
      : ++managerUserDirectoryDetailRequestVersion;
    const isCurrentDetailRequest = () => (
      directoryRequestVersion === directoryControls.currentVersion()
      && detailRequestVersion === (
        isAdminDirectory
          ? globalUserDirectoryDetailRequestVersion
          : managerUserDirectoryDetailRequestVersion
      )
      && userRow.isConnected
      && detailRow.isConnected
      && (isAdminDirectory
        ? hasDirectGlobalPermission("user:read:all")
        : Number(managerUserDirectoryTeam.value) === teamId
          && permissionFor("user:read:team", "team", teamId))
    );
    const existing = body.querySelector(
      '.account-detail-row[data-user-id="' + String(user.id) + '"]',
    );
    if (existing) {
      existing.remove();
      button.textContent = "查看详情";
      return;
    }
    for (const row of body.querySelectorAll(".account-detail-row")) {
      const previous = row.previousElementSibling;
      const previousButton = previous?.querySelector(".account-detail-open-button");
      if (previousButton) previousButton.textContent = "查看详情";
      row.remove();
    }

    const detailRow = document.createElement("tr");
    detailRow.className = "account-detail-row";
    detailRow.dataset.userId = String(user.id);
    const cell = document.createElement("td");
    cell.colSpan = 7;
    const panel = document.createElement("section");
    panel.className = "detail-card";
    const heading = document.createElement("h3");
    heading.textContent = (isAdminDirectory ? "账号详情：" : "直属下级详情（当前团队范围）: ") + user.username;
    const status = document.createElement("p");
    status.className = "dashboard-message";
    status.setAttribute("role", "status");
    status.textContent = "正在读取账号资料、成员关系与角色记录…";
    panel.append(heading, status);
    cell.append(panel);
    detailRow.append(cell);
    userRow.after(detailRow);
    button.textContent = "收起详情";

    try {
      const endpoint = isAdminDirectory
        ? "/api/admin/users/" + encodeURIComponent(user.id)
        : "/api/manager/users/" + encodeURIComponent(user.id) + "?team_id=" + encodeURIComponent(teamId);
      const result = await managementGet(endpoint);
      if (!isCurrentDetailRequest()) return;
      if (result.ok !== true || !result.user) {
        throw new Error(result.error || "账号详情响应格式无效。");
      }
      const detail = result.user;
      const summary = document.createElement("dl");
      summary.className = "directory-summary";
      const definitions = [
        ["账号 ID", detail.id],
        ["登录用户名", detail.username],
        ["显示名称", detail.display_name],
        ...(isAdminDirectory ? [["联系邮箱", detail.email]] : []),
        ["账号状态", userStatusLabel(detail.status)],
        ["直属上级 ID", detail.manager_id],
        ["创建者 ID", detail.created_by],
        ["创建时间", new Date(Number(detail.created_at)).toLocaleString("zh-CN", { hour12: false })],
      ];
      for (const [label, value] of definitions) {
        const term = document.createElement("dt");
        term.textContent = label;
        const description = document.createElement("dd");
        description.textContent = value == null || value === "" ? "—" : String(value);
        summary.append(term, description);
      }
      panel.insertBefore(summary, status);
      appendAccountDetailSection(
        panel,
        "团队成员关系",
        (detail.teams || []).map((item) => ({
          team_id: item.team_id,
          team_name: item.team_name,
          status: item.status,
          joined_at: new Date(Number(item.joined_at)).toLocaleString("zh-CN", { hour12: false }),
          left_at: item.left_at == null ? "当前有效" : new Date(Number(item.left_at)).toLocaleString("zh-CN", { hour12: false }),
        })),
        [["team_id", "团队 ID"], ["team_name", "团队名称"], ["status", "关系状态"], ["joined_at", "加入时间"], ["left_at", "移出时间"]],
        "没有团队成员关系记录。",
      );
      appendAccountDetailSection(
        panel,
        "项目成员关系",
        (detail.projects || []).map((item) => ({
          project_id: item.project_id,
          project_name: item.project_name,
          team_id: item.team_id,
          status: item.status,
          joined_at: new Date(Number(item.joined_at)).toLocaleString("zh-CN", { hour12: false }),
          left_at: item.left_at == null ? "当前有效" : new Date(Number(item.left_at)).toLocaleString("zh-CN", { hour12: false }),
        })),
        [["project_id", "项目 ID"], ["project_name", "项目名称"], ["team_id", "所属团队"], ["status", "关系状态"], ["joined_at", "加入时间"], ["left_at", "移出时间"]],
        "没有项目成员关系记录。",
      );
      appendAccountDetailSection(
        panel,
        "角色授予与撤销记录",
        (detail.roles || []).map((item) => ({
          role_key: item.role_key,
          role_name: item.role_name,
          scope_type: item.scope_type,
          scope_id: item.scope_id,
          granted_at: new Date(Number(item.granted_at)).toLocaleString("zh-CN", { hour12: false }),
          revoked_at: item.revoked_at == null ? "当前有效" : new Date(Number(item.revoked_at)).toLocaleString("zh-CN", { hour12: false }),
        })),
        [["role_name", "角色"], ["role_key", "角色标识"], ["scope_type", "范围类型"], ["scope_id", "范围 ID"], ["granted_at", "授予时间"], ["revoked_at", "撤销时间"]],
        "没有角色授予记录。",
      );
      status.remove();
    } catch (error) {
      if (!isCurrentDetailRequest()) return;
      status.textContent = error instanceof Error ? error.message : "账号详情暂时不可用。";
      status.dataset.state = error?.status === 401 ? "warning" : "error";
    }
  }

  async function changeAccountStatus(user, action, button) {
    const operation = action === "enable" ? "启用" : "禁用";
    const consequence = action === "enable"
      ? "账号重新启用后，用户必须重新登录；历史 Session 不会恢复。"
      : "禁用后，用户当前所有活跃 Session 将立即失效。";
    if (!window.confirm(`确认${operation}账号“${user.username}”（ID：${user.id}）？${consequence}`)) {
      return;
    }

    button.disabled = true;
    const endpoint = `/api/admin/users/${encodeURIComponent(user.id)}/${action}`;
    try {
      await postDirectoryJson(endpoint, {});
      await loadAccountDirectory("admin");
      managementStatus(
        globalUserDirectoryMessage,
        `已${operation}账号“${user.username}”；所有旧 Session 均不会自动恢复。`,
        "success",
      );
    } catch (error) {
      managementStatus(
        globalUserDirectoryMessage,
        error instanceof Error ? error.message : `${operation}账号失败。`,
        error?.status === 401 ? "warning" : "error",
      );
    } finally {
      button.disabled = false;
    }
  }  

  async function archiveAccount(user, button) {
    if (!hasDirectGlobalPermission("user:archive:all") || user.status !== "disabled") return;
    const consequence = "账号归档不可恢复。所有 Session、团队/项目成员关系、范围角色和代理授权将被撤销；任务历史与审计记录保留。仍有在职直属下级的账号必须先调整汇报关系。";
    if (!window.confirm(`确认不可逆地归档账号“${user.username}”（ID：${user.id}）？${consequence}`)) {
      return;
    }

    button.disabled = true;
    try {
      await postDirectoryJson(`/api/admin/users/${encodeURIComponent(user.id)}/archive`, {});
      await loadAccountDirectory("admin");
      managementStatus(
        globalUserDirectoryMessage,
        `账号“${user.username}”已终态归档，旧 Session 和当前组织授权已撤销。`,
        "success",
      );
    } catch (error) {
      managementStatus(
        globalUserDirectoryMessage,
        error instanceof Error ? error.message : "归档账号失败。",
        error?.status === 401 ? "warning" : "error",
      );
    } finally {
      button.disabled = false;
    }
  }

  function showOneTimeCredential(username, password) {
    if (!oneTimeCredential || !oneTimeCredentialUsername || !oneTimeCredentialPassword) return;
    oneTimeCredentialUsername.textContent = username;
    oneTimeCredentialPassword.textContent = password;
    oneTimeCredential.hidden = false;
    oneTimeCredential.scrollIntoView({ behavior: "smooth", block: "nearest" });
  }

  async function resetAccountPassword(user, button) {
    if (!hasDirectGlobalPermission("user:reset_password:all") || user.status === "archived") return;
    if (!window.confirm("确认重置账号“" + user.username + "”的密码？所有旧会话将立即失效，新密码只显示一次。")) return;
    button.disabled = true;
    try {
      const result = await managementPost(
        "/api/admin/users/" + encodeURIComponent(user.id) + "/reset-password",
        {},
      );
      showOneTimeCredential(user.username, result.initial_password);
      managementStatus(
        globalUserDirectoryMessage,
        "账号“" + user.username + "”的密码已重置；请安全交付一次性初始密码。",
        "success",
      );
    } catch (error) {
      managementStatus(
        globalUserDirectoryMessage,
        error instanceof Error ? error.message : "重置账号密码失败。",
        error?.status === 401 ? "warning" : "error",
      );
    } finally {
      button.disabled = false;
    }
  }

  function openAccountProfileEditor(user, userRow) {
    if (!hasDirectGlobalPermission("user:update:all") || user.status === "archived") return;

    const body = userRow.parentElement;
    for (const existing of body.querySelectorAll(".account-profile-editor-row")) {
      existing.remove();
    }

    const editorRow = document.createElement("tr");
    editorRow.className = "account-profile-editor-row";
    editorRow.dataset.userId = String(user.id);
    const cell = document.createElement("td");
    cell.colSpan = 7;

    const form = document.createElement("form");
    form.className = "task-create-form account-profile-editor";
    form.dataset.accountProfileUserId = String(user.id);

    const displayNameLabel = document.createElement("label");
    displayNameLabel.className = "task-form-field";
    const displayNameText = document.createElement("span");
    displayNameText.textContent = "显示名称";
    const displayNameInput = document.createElement("input");
    displayNameInput.type = "text";
    displayNameInput.name = "display_name";
    displayNameInput.maxLength = 120;
    displayNameInput.required = true;
    displayNameInput.value = user.display_name;
    displayNameLabel.append(displayNameText, displayNameInput);

    const emailLabel = document.createElement("label");
    emailLabel.className = "task-form-field";
    const emailText = document.createElement("span");
    emailText.textContent = "邮箱（可选）";
    const emailInput = document.createElement("input");
    emailInput.type = "email";
    emailInput.name = "email";
    emailInput.maxLength = 320;
    emailInput.autocomplete = "off";
    emailInput.placeholder = "留空表示不修改";
    emailLabel.append(emailText, emailInput);

    const actions = document.createElement("div");
    actions.className = "account-profile-editor-actions";
    const clearLabel = document.createElement("label");
    clearLabel.className = "account-profile-clear-email";
    const clearEmail = document.createElement("input");
    clearEmail.type = "checkbox";
    clearEmail.name = "clear_email";
    const clearText = document.createElement("span");
    clearText.textContent = "清除现有邮箱";
    clearLabel.append(clearEmail, clearText);

    const saveButton = document.createElement("button");
    saveButton.type = "submit";
    saveButton.className = "directory-action";
    saveButton.textContent = "保存资料";

    const cancelButton = document.createElement("button");
    cancelButton.type = "button";
    cancelButton.className = "directory-action";
    cancelButton.textContent = "取消";
    cancelButton.addEventListener("click", () => editorRow.remove());

    actions.append(clearLabel, saveButton, cancelButton);

    const message = document.createElement("p");
    message.className = "dashboard-message account-profile-editor-message";
    message.setAttribute("role", "status");
    message.setAttribute("aria-live", "polite");

    clearEmail.addEventListener("change", () => {
      emailInput.disabled = clearEmail.checked;
      if (clearEmail.checked) emailInput.value = "";
    });

    form.append(displayNameLabel, emailLabel, actions, message);
    form.addEventListener("submit", async (event) => {
      event.preventDefault();
      if (!form.reportValidity()) return;
      if (!hasDirectGlobalPermission("user:update:all")) {
        managementStatus(message, "当前账号已不具有资料更新权限，请刷新页面。", "warning");
        return;
      }

      const nextDisplayName = displayNameInput.value.trim();
      if (!nextDisplayName || nextDisplayName.length > 120) {
        managementStatus(message, "显示名称不能为空且不能超过 120 个字符。", "error");
        return;
      }

      const payload = {};
      if (nextDisplayName !== user.display_name) payload.display_name = nextDisplayName;
      const nextEmail = emailInput.value.trim();
      if (clearEmail.checked) {
        payload.email = "";
      } else if (nextEmail) {
        payload.email = nextEmail;
      }
      if (Object.keys(payload).length === 0) {
        managementStatus(message, "没有检测到需要保存的资料变化。", "info");
        return;
      }

      saveButton.disabled = true;
      cancelButton.disabled = true;
      managementStatus(message, "正在保存账号资料…", "info");
      try {
        await managementPatch(
          `/api/admin/users/${encodeURIComponent(user.id)}`,
          payload,
        );
        editorRow.remove();
        await loadAccountDirectory("admin");
        managementStatus(
          globalUserDirectoryMessage,
          `账号“${user.username}”的资料已更新。`,
          "success",
        );
      } catch (error) {
        managementStatus(
          message,
          error instanceof Error ? error.message : "更新账号资料失败。",
          error?.status === 401 ? "warning" : "error",
        );
      } finally {
        saveButton.disabled = false;
        cancelButton.disabled = false;
      }
    });

    cell.append(form);
    editorRow.append(cell);
    userRow.after(editorRow);
  }

  function accountDirectoryControls(scopeType) {
    if (scopeType === "admin") {
      return {
        status: globalUserDirectoryStatus,
        search: globalUserDirectorySearch,
        message: globalUserDirectoryMessage,
        list: globalUserDirectoryList,
        more: globalUserDirectoryMore,
        nextCursor: () => globalUserDirectoryNextCursor,
        setNextCursor: (value) => { globalUserDirectoryNextCursor = value; },
        version: () => ++globalUserDirectoryRequestVersion,
        currentVersion: () => globalUserDirectoryRequestVersion,
        endpoint: "/api/admin/users",
      };
    }
    return {
      status: managerUserDirectoryStatus,
      search: managerUserDirectorySearch,
      message: managerUserDirectoryMessage,
      list: managerUserDirectoryList,
      more: managerUserDirectoryMore,
      nextCursor: () => managerUserDirectoryNextCursor,
      setNextCursor: (value) => { managerUserDirectoryNextCursor = value; },
      version: () => ++managerUserDirectoryRequestVersion,
      currentVersion: () => managerUserDirectoryRequestVersion,
      endpoint: "/api/manager/users",
    };
  }

  async function loadAccountDirectory(scopeType, { append = false } = {}) {
    const controls = accountDirectoryControls(scopeType);
    const requestVersion = controls.version();
    const params = new URLSearchParams();
    const status = controls.status.value;
    const search = controls.search.value.trim();
    if (status) params.set("status", status);
    if (search) params.set("q", search);
    if (scopeType === "manager") {
      const teamId = Number(managerUserDirectoryTeam.value);
      if (!Number.isSafeInteger(teamId) || teamId <= 0) {
        managementStatus(controls.message, "请先选择有账号读取权限的团队。", "warning");
        controls.list.replaceChildren();
        controls.more.hidden = true;
        return;
      }
      params.set("team_id", String(teamId));
    }
    params.set("limit", "50");
    if (append && controls.nextCursor() != null) {
      params.set("cursor_id", String(controls.nextCursor()));
    } else {
      controls.list.replaceChildren();
      controls.setNextCursor(null);
      append = false;
    }

    controls.more.disabled = true;
    managementStatus(controls.message, "正在从服务端读取账号目录…", "info");
    try {
      const result = await managementGet(`${controls.endpoint}?${params.toString()}`);
      if (requestVersion !== controls.currentVersion()) return;
      const users = Array.isArray(result.users) ? result.users : [];
      renderUserDirectoryTable(
        controls.list,
        users,
        append,
        scopeType === "admin" && hasDirectGlobalPermission("user:disable:all"),
        scopeType === "admin" && hasDirectGlobalPermission("user:update:all"),
        scopeType === "admin" && hasDirectGlobalPermission("user:reset_password:all"),
        scopeType === "admin" && hasDirectGlobalPermission("user:archive:all"),
        scopeType === "admin"
          ? hasDirectGlobalPermission("user:read:all")
          : permissionFor("user:read:team", "team", Number(managerUserDirectoryTeam.value)),
        scopeType === "manager",
        scopeType,
      );
      const nextCursor = Number(result.next_cursor_id);
      controls.setNextCursor(
        result.next_cursor_id != null && Number.isSafeInteger(nextCursor) && nextCursor > 0
          ? nextCursor
          : null,
      );
      controls.more.hidden = controls.nextCursor() == null;
      managementStatus(
        controls.message,
        `本页加载 ${users.length} 个账号。${controls.nextCursor() == null ? " 已到列表末尾。" : " 可继续加载下一页。"}`,
        "success",
      );
    } catch (error) {
      if (requestVersion !== controls.currentVersion()) return;
      if (!append) controls.list.replaceChildren();
      controls.more.hidden = true;
      managementStatus(
        controls.message,
        error instanceof Error ? error.message : "账号目录暂时不可用。",
        error?.status === 401 ? "warning" : "error",
      );
    } finally {
      if (requestVersion === controls.currentVersion()) controls.more.disabled = false;
    }
  }

  function initializeUserDirectories() {
    const canReadAll = hasDirectGlobalPermission("user:read:all");
    const readableTeams = teams.filter((team) =>
      permissionFor("user:read:team", "team", team.id)
    );
    globalUserDirectoryPanel.hidden = !canReadAll;
    managerUserDirectoryPanel.hidden = readableTeams.length === 0;
    fillOptions(managerUserDirectoryTeam, readableTeams, (team) => team.name);
    if (canReadAll) void loadAccountDirectory("admin");
    if (readableTeams.length > 0) void loadAccountDirectory("manager");
  }

  async function changeMembership(url, method) {
    const response = await fetch(url, {
      method,
      credentials: "same-origin",
      headers: { accept: "application/json" },
    });
    let result;
    try {
      result = await response.json();
    } catch {
      throw new Error(`成员关系操作失败（HTTP ${response.status}）`);
    }
    if (!response.ok || !result.ok) {
      const error = new Error(result.error === "permission_denied"
        ? "当前账号没有管理此资源成员的权限。"
        : result.error || `成员关系操作失败（HTTP ${response.status}）`);
      error.status = response.status;
      throw error;
    }
    return result;
  }

  function membershipScopeControls(scopeType) {
    if (scopeType === "team") {
      return {
        scopeSelect: teamMembershipScope,
        candidateSelect: teamMembershipCandidate,
        message: teamMembershipMessage,
        list: teamMembershipList,
        form: teamMembershipForm,
        button: teamMembershipAddButton,
        version: () => ++teamMembershipRequestVersion,
        currentVersion: () => teamMembershipRequestVersion,
        resources: teams,
        permission: "team:manage_members",
      };
    }
    return {
      scopeSelect: projectMembershipScope,
      candidateSelect: projectMembershipCandidate,
      message: projectMembershipMessage,
      list: projectMembershipList,
      form: projectMembershipForm,
      button: projectMembershipAddButton,
      version: () => ++projectMembershipRequestVersion,
      currentVersion: () => projectMembershipRequestVersion,
      resources: projects,
      permission: "project:manage_members",
    };
  }

  async function loadMembershipScope(scopeType) {
    const controls = membershipScopeControls(scopeType);
    const requestVersion = controls.version();
    const scopeId = Number(controls.scopeSelect.value);
    controls.list.replaceChildren();
    fillOptions(controls.candidateSelect, [], () => "");
    if (!Number.isSafeInteger(scopeId) || scopeId <= 0) {
      managementStatus(controls.message, "当前账号没有可管理的资源范围。", "warning");
      return;
    }

    const basePath = scopeType === "team"
      ? `/api/teams/${encodeURIComponent(scopeId)}`
      : `/api/projects/${encodeURIComponent(scopeId)}`;
    managementStatus(controls.message, "正在读取成员关系与可加入账号…", "info");
    try {
      const [membersResult, candidatesResult] = await Promise.all([
        requestDirectoryJson(basePath + "/members"),
        requestDirectoryJson(basePath + "/membership-candidates"),
      ]);
      if (requestVersion !== controls.currentVersion()
        || Number(controls.scopeSelect.value) !== scopeId) return;

      const members = Array.isArray(membersResult.members) ? membersResult.members : [];
      const candidates = Array.isArray(candidatesResult.candidates) ? candidatesResult.candidates : [];
      fillOptions(
        controls.candidateSelect,
        candidates,
        (member) => `${member.display_name}（${member.username}，#${member.id}）`,
      );

      if (members.length === 0) {
        const empty = document.createElement("li");
        empty.textContent = "当前资源范围没有有效成员。";
        controls.list.append(empty);
      }
      for (const member of members) {
        const item = document.createElement("li");
        item.className = "history-item";
        const label = document.createElement("strong");
        label.textContent = `${member.display_name}（${member.username}，#${member.id}）`;
        const removeButton = document.createElement("button");
        removeButton.type = "button";
        removeButton.className = "directory-action";
        removeButton.textContent = scopeType === "team" ? "移出团队" : "移出项目";
        removeButton.addEventListener("click", async () => {
          const warning = scopeType === "team"
            ? "移出团队会同时结束该用户在此团队下全部项目的成员关系，并永久撤销相关角色和代理权限。确认移出？"
            : "移出项目会永久撤销该用户在此项目下的角色和代理权限。确认移出？";
          if (!window.confirm(warning)) return;
          removeButton.disabled = true;
          try {
            await changeMembership(
              `${basePath}/members/${encodeURIComponent(member.id)}`,
              "DELETE",
            );
            await loadMembershipScope(scopeType);
            managementStatus(
              controls.message,
              `已将 ${member.display_name} 移出${scopeType === "team" ? "团队" : "项目"}。`,
              "success",
            );
          } catch (error) {
            removeButton.disabled = false;
            managementStatus(
              controls.message,
              error instanceof Error ? error.message : "移除成员失败。",
              error?.status === 401 ? "warning" : "error",
            );
          }
        });
        item.append(label, removeButton);
        controls.list.append(item);
      }
      managementStatus(
        controls.message,
        `有效成员 ${members.length} 人，可加入账号 ${candidates.length} 人。`,
        "success",
      );
      controls.button.disabled = candidates.length === 0;
    } catch (error) {
      if (requestVersion !== controls.currentVersion()) return;
      controls.list.replaceChildren();
      fillOptions(controls.candidateSelect, [], () => "");
      managementStatus(
        controls.message,
        error instanceof Error ? error.message : "成员目录加载失败。",
        error?.status === 401 ? "warning" : "error",
      );
      controls.button.disabled = true;
    }
  }

  async function addMembership(scopeType, event) {
    event.preventDefault();
    const controls = membershipScopeControls(scopeType);
    if (!controls.form.reportValidity()) return;
    const scopeId = Number(controls.scopeSelect.value);
    const userId = Number(controls.candidateSelect.value);
    if (!Number.isSafeInteger(scopeId) || scopeId <= 0
      || !Number.isSafeInteger(userId) || userId <= 0) return;

    const candidate = controls.candidateSelect.selectedOptions[0]?.textContent || `用户 #${userId}`;
    controls.button.disabled = true;
    managementStatus(controls.message, "正在提交成员关系变更…", "info");
    const basePath = scopeType === "team"
      ? `/api/teams/${encodeURIComponent(scopeId)}`
      : `/api/projects/${encodeURIComponent(scopeId)}`;
    try {
      await changeMembership(
        `${basePath}/members/${encodeURIComponent(userId)}`,
        "PUT",
      );
      await loadMembershipScope(scopeType);
      managementStatus(
        controls.message,
        `已将 ${candidate} 加入${scopeType === "team" ? "团队" : "项目"}。角色和代理权限需独立授予。`,
        "success",
      );
    } catch (error) {
      managementStatus(
        controls.message,
        error instanceof Error ? error.message : "加入成员失败。",
        error?.status === 401 ? "warning" : "error",
      );
    } finally {
      controls.button.disabled = false;
    }
  }

  async function initializeMembershipManagement() {
    const manageableTeams = teams.filter((team) =>
      isSystemAdmin() || permissionFor("team:manage_members", "team", team.id)
    );
    const manageableProjects = projects.filter((project) =>
      isSystemAdmin() || permissionFor("project:manage_members", "project", project.id)
    );
    fillOptions(teamMembershipScope, manageableTeams, (team) => team.name);
    fillOptions(projectMembershipScope, manageableProjects, (project) => project.name);
    teamMembershipPanel.hidden = manageableTeams.length === 0;
    projectMembershipPanel.hidden = manageableProjects.length === 0;
    membershipManagement.hidden = manageableTeams.length === 0 && manageableProjects.length === 0;

    await Promise.all([
      manageableTeams.length > 0 ? loadMembershipScope("team") : Promise.resolve(),
      manageableProjects.length > 0 ? loadMembershipScope("project") : Promise.resolve(),
    ]);
  }

  async function renderDelegations() {
    delegationList.replaceChildren();
    for (const delegation of delegations) {
      const item = document.createElement("li");
      item.className = "history-item";
      const heading = document.createElement("strong");
      heading.textContent = `${delegation.permission_key} · ${delegation.scope_type} #${delegation.scope_id}`;
      const detail = document.createElement("p");
      detail.className = "history-meta";
      detail.textContent = `被代理人 #${delegation.delegator_id} → 代理人 #${delegation.delegatee_id} · ${new Date(Number(delegation.starts_at)).toLocaleString("zh-CN")} 至 ${new Date(Number(delegation.expires_at)).toLocaleString("zh-CN")} · ${delegation.is_active ? "生效中" : delegation.revoked_at != null ? "已撤销" : "当前无效（未开始、已到期或授权条件不再满足）"}`;
      item.append(heading, detail);
      if (delegation.revoked_at == null && (delegation.can_revoke || isSystemAdmin())) {
        const revokeButton = document.createElement("button");
        revokeButton.type = "button";
        revokeButton.className = "directory-action";
        revokeButton.textContent = "撤销授权";
        revokeButton.addEventListener("click", async () => {
          revokeButton.disabled = true;
          try {
            await postDirectoryJson("/api/delegations/revoke", { delegation_id: Number(delegation.id) });
            delegations = await managementGet("/api/delegations").then((result) => result.delegations || []);
            await renderDelegations();
            managementStatus(delegationMessage, "代理授权已撤销。", "success");
          } catch (error) {
            revokeButton.disabled = false;
            managementStatus(delegationMessage, error instanceof Error ? error.message : "撤销代理授权失败。", error?.status === 401 ? "warning" : "error");
          }
        });
        item.append(revokeButton);
      }
      delegationList.append(item);
    }
    if (delegations.length === 0) {
      const empty = document.createElement("li");
      empty.textContent = "当前没有代理授权记录。";
      delegationList.append(empty);
    }
  }

  function hasDirectGlobalPermission(permissionKey) {
    return grants.some((grant) =>
      grant.source === "direct"
      && grant.permission_key === permissionKey
      && grant.scope_type === "global"
      && grant.scope_id == null
    );
  }

  function buildAuditQuery({ append = false, exporting = false } = {}) {
    const params = new URLSearchParams();
    const fromValue = auditFrom.value;
    const toValue = auditTo.value;
    if (Boolean(fromValue) !== Boolean(toValue)) {
      throw new Error("开始时间和结束时间必须同时填写。");
    }
    if (fromValue && toValue) {
      const from = new Date(fromValue).getTime();
      const to = new Date(toValue).getTime();
      if (!Number.isFinite(from) || !Number.isFinite(to)
        || from < 0 || to <= from || to - from > 366 * 24 * 60 * 60 * 1000) {
        throw new Error("审计时间范围无效，最大跨度为 366 天。");
      }
      params.set("from", String(from));
      params.set("to", String(to));
    }

    for (const [key, input] of [
      ["actor_id", auditActorId],
      ["target_id", auditTargetId],
    ]) {
      const value = input.value.trim();
      if (!value) continue;
      const numeric = Number(value);
      if (!Number.isSafeInteger(numeric) || numeric <= 0) {
        throw new Error("操作者 ID 和目标 ID 必须是正整数。");
      }
      params.set(key, String(numeric));
    }
    if (auditTargetType.value) params.set("target_type", auditTargetType.value);
    if (auditAction.value) params.set("action", auditAction.value);
    params.set("limit", exporting ? "5000" : "100");
    if (append && auditNextCursorCreatedAt != null && auditNextCursorId != null) {
      params.set("cursor_created_at", String(auditNextCursorCreatedAt));
      params.set("cursor_id", String(auditNextCursorId));
    }
    return params;
  }

  function renderAuditEvents(events, append) {
    if (!append) auditList.replaceChildren();
    for (const event of events) {
      const item = document.createElement("li");
      item.className = "history-item";

      const heading = document.createElement("strong");
      heading.textContent = event.summary || event.action;
      const detail = document.createElement("p");
      const createdAt = new Date(Number(event.created_at));
      const timestamp = Number.isFinite(createdAt.getTime())
        ? createdAt.toLocaleString("zh-CN", { hour12: false })
        : String(event.created_at);
      detail.textContent = `${timestamp} · ${event.action} · 操作者 ${event.actor_name || `#${event.actor_id}`} · ${event.target_type} #${event.target_id}`;
      const metadata = document.createElement("pre");
      metadata.className = "audit-metadata";
      metadata.textContent = JSON.stringify(event.metadata_json ?? {}, null, 2);
      item.append(heading, detail, metadata);
      auditList.append(item);
    }
  }

  async function loadAudit({ append = false } = {}) {
    if (!hasDirectGlobalPermission("audit:read")) {
      managementStatus(
        auditMessage,
        hasDirectGlobalPermission("audit:export")
          ? "当前账号有审计导出权限，但没有审计列表读取权限。请使用导出功能。"
          : "当前账号没有审计读取权限。",
        "warning",
      );
      return;
    }
    let params;
    try {
      params = buildAuditQuery({ append });
    } catch (error) {
      managementStatus(
        auditMessage,
        error instanceof Error ? error.message : "审计过滤条件无效。",
        "error",
      );
      return;
    }

    if (!append) {
      auditNextCursorCreatedAt = null;
      auditNextCursorId = null;
      auditList.replaceChildren();
    }
    const requestVersion = ++auditRequestVersion;
    auditSearchButton.disabled = true;
    auditLoadMoreButton.disabled = true;
    managementStatus(auditMessage, "正在查询审计记录…", "info");
    try {
      const result = await managementGet(`/api/admin/audit?${params.toString()}`);
      if (requestVersion !== auditRequestVersion) return;
      const events = Array.isArray(result.events) ? result.events : [];
      renderAuditEvents(events, append);
      auditNextCursorCreatedAt = result.next_cursor_created_at ?? null;
      auditNextCursorId = result.next_cursor_id ?? null;
      auditLoadMoreButton.hidden = auditNextCursorCreatedAt == null
        || auditNextCursorId == null;
      managementStatus(
        auditMessage,
        `本页加载 ${events.length} 条记录。${auditNextCursorCreatedAt == null ? " 已到记录末尾。" : ""}`,
        "success",
      );
    } catch (error) {
      if (requestVersion !== auditRequestVersion) return;
      managementStatus(
        auditMessage,
        error instanceof Error ? error.message : "审计记录暂时不可用。",
        error?.status === 401 ? "warning" : "error",
      );
    } finally {
      if (requestVersion === auditRequestVersion) {
        auditSearchButton.disabled = false;
        auditLoadMoreButton.disabled = false;
      }
    }
  }

  function initializeAuditManagement() {
    const canRead = hasDirectGlobalPermission("audit:read");
    const canExport = hasDirectGlobalPermission("audit:export");
    auditPanel.hidden = !canRead && !canExport;
    auditSearchButton.hidden = !canRead;
    auditList.hidden = !canRead;
    auditLoadMoreButton.hidden = true;
    auditExportButton.hidden = !canExport;
    if (canRead) {
      void loadAudit();
    } else if (canExport) {
      managementStatus(auditMessage, "当前账号可导出审计结果；列表读取权限未授予。", "info");
    }
  }

  async function initializeAccountCreation() {
    if (!accountCreatePanel || !accountCreateForm) return;
    const admin = isSystemAdmin();
    const creatableTeams = admin
      ? teams
      : teams.filter((team) =>
          permissionFor("user:create:direct_report", "team", team.id)
        );
    accountCreatePanel.hidden = !admin && creatableTeams.length === 0;
    if (accountCreatePanel.hidden) return;

    accountCreateTeam.replaceChildren();
    if (admin) {
      const optional = document.createElement("option");
      optional.value = "";
      optional.textContent = "不加入团队（创建顶层账号）";
      accountCreateTeam.append(optional);
    }
    for (const team of creatableTeams) {
      const option = document.createElement("option");
      option.value = String(team.id);
      option.textContent = team.name;
      accountCreateTeam.append(option);
    }
    accountCreateTeam.required = !admin;

    if (admin) {
      accountCreateManagerField.hidden = false;
      accountCreateManager.replaceChildren();
      const noManager = document.createElement("option");
      noManager.value = "";
      noManager.textContent = "无直属上级（顶层账号）";
      accountCreateManager.append(noManager);
      try {
        const directory = await managementGet("/api/admin/users?status=active&limit=100");
        for (const user of directory.users || []) {
          const option = document.createElement("option");
          option.value = String(user.id);
          option.textContent = user.display_name + "（" + user.username + "，ID " + user.id + "）";
          accountCreateManager.append(option);
        }
      } catch (error) {
        managementStatus(
          accountCreateMessage,
          "直属上级候选列表暂时不可用：" + (error instanceof Error ? error.message : "未知错误"),
          "warning",
        );
      }
    } else {
      accountCreateManagerField.hidden = true;
      accountCreateManager.replaceChildren();
    }

    function updateAccountRoleOptions() {
      const choices = admin
        ? [
            ["member", "普通成员"],
            ["team_leader", "团队组长"],
            ["team_supervisor", "团队主管"],
            ["team_manager", "团队经理"],
          ]
        : [
            ["team_supervisor", "团队主管", "role:assign:team_supervisor"],
            ["team_leader", "团队组长", "role:assign:team_leader"],
            ["member", "普通成员", "role:assign:team_member"],
          ].filter(([, , permission]) =>
            permissionFor(permission, "team", Number(accountCreateTeam.value))
          );
      accountCreateRole.replaceChildren();
      for (const [value, label] of choices) {
        const option = document.createElement("option");
        option.value = value;
        option.textContent = label;
        accountCreateRole.append(option);
      }
      accountCreateTeam.required = !admin || accountCreateRole.value !== "member";
      accountCreateSubmit.disabled = choices.length === 0;
      if (!admin && choices.length === 0) {
        managementStatus(accountCreateMessage, "所选团队没有可授予的直属下级角色权限。", "warning");
      }
    }

    accountCreateTeam.addEventListener("change", updateAccountRoleOptions);
    accountCreateRole.addEventListener("change", () => {
      accountCreateTeam.required = !admin || accountCreateRole.value !== "member";
    });
    updateAccountRoleOptions();
  }

  async function createAccount(event) {
    event.preventDefault();
    if (!accountCreateForm.reportValidity()) return;

    const admin = isSystemAdmin();
    const teamId = accountCreateTeam.value ? Number(accountCreateTeam.value) : null;
    if (!admin && (!Number.isSafeInteger(teamId) || teamId <= 0)) {
      managementStatus(accountCreateMessage, "请选择具有直属创建权限的团队。", "error");
      return;
    }

    const payload = {
      username: accountCreateUsername.value.trim(),
      display_name: accountCreateDisplayName.value.trim(),
      email: accountCreateEmail.value.trim() || null,
      team_id: teamId,
      requested_manager_id: admin && accountCreateManager.value
        ? Number(accountCreateManager.value)
        : null,
      role: accountCreateRole.value,
    };
    if (!payload.username || !payload.display_name) {
      managementStatus(accountCreateMessage, "登录用户名和显示名称不能为空。", "error");
      return;
    }

    accountCreateSubmit.disabled = true;
    managementStatus(accountCreateMessage, "正在校验授权并创建账号…", "info");
    if (oneTimeCredential) oneTimeCredential.hidden = true;
    try {
      const result = await managementPost(
        admin ? "/api/admin/users" : "/api/manager/users",
        payload,
      );
      showOneTimeCredential(result.username, result.initial_password);
      managementStatus(
        accountCreateMessage,
        "账号“" + result.username + "”已创建。请立即安全交付一次性初始密码。",
        "success",
      );
      accountCreateForm.reset();
      accountCreateTeam.dispatchEvent(new Event("change"));
      if (admin) await loadAccountDirectory("admin");
      else await loadAccountDirectory("manager");
    } catch (error) {
      managementStatus(
        accountCreateMessage,
        error instanceof Error ? error.message : "账号创建失败。",
        error?.status === 401 ? "warning" : "error",
      );
    } finally {
      accountCreateSubmit.disabled = false;
    }
  }

  if (accountCreateForm) {
    accountCreateForm.addEventListener("submit", createAccount);
  }
  if (oneTimeCredentialCopy && oneTimeCredentialPassword) {
    oneTimeCredentialCopy.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(oneTimeCredentialPassword.textContent || "");
        oneTimeCredentialCopy.textContent = "已复制";
      } catch {
        oneTimeCredentialCopy.textContent = "复制失败，请手动选择密码";
      }
    });
  }

  async function initializeManagement() {
    const [permissionsState, teamsState, projectsState, delegationState] = await Promise.allSettled([
      managementGet("/api/me/permissions"),
      requestDirectoryJson("/api/teams"),
      requestDirectoryJson("/api/projects"),
      managementGet("/api/delegations"),
    ]);
    const loadErrors = [];
    if (permissionsState.status === "fulfilled") {
      grants = Array.isArray(permissionsState.value.permissions) ? permissionsState.value.permissions : [];
    } else {
      grants = [];
      loadErrors.push("权限信息：" + (permissionsState.reason?.message || "暂时不可用"));
    }
    if (teamsState.status === "fulfilled") {
      teams = Array.isArray(teamsState.value.teams) ? teamsState.value.teams : [];
    } else {
      teams = [];
      loadErrors.push("团队目录：" + (teamsState.reason?.message || "暂时不可用"));
    }
    if (projectsState.status === "fulfilled") {
      projects = Array.isArray(projectsState.value.projects) ? projectsState.value.projects : [];
    } else {
      projects = [];
      loadErrors.push("项目目录：" + (projectsState.reason?.message || "暂时不可用"));
    }
    if (delegationState.status === "fulfilled") {
      delegations = Array.isArray(delegationState.value.delegations) ? delegationState.value.delegations : [];
    } else {
      delegations = [];
      loadErrors.push("代理记录：" + (delegationState.reason?.message || "暂时不可用"));
      managementStatus(delegationMessage, "代理记录暂时不可用，其他管理功能仍可使用。", "warning");
    }

    initializeAuditManagement();
    initializeUserDirectories();
    await initializeAccountCreation();
    await initializeMembershipManagement();
    refreshResourceOptions("team", roleScopeId);
    refreshResourceOptions("team", delegationScopeId);
    fillOptions(managerScopeId, teams, (team) => team.name);
    fillOptions(adminDirectoryTeam, teams, (team) => team.name);
    await Promise.all([refreshRoleMembers(), refreshDelegationMembers()]);
    updateDelegationPermissions();
    await renderDelegations();
    await loadAdminDirectory();

    const canChangeManager = grants.some((grant) =>
      grant.source === "direct"
      && grant.permission_key === "user:change_manager"
      && grant.scope_type === "global"
    );
    managerPanel.hidden = !canChangeManager;
    if (canChangeManager) refreshManagerTargets();

    if (loadErrors.length > 0) {
      managementStatus(adminMessage, "管理页面已部分加载：" + loadErrors.join("；") + "。可用模块仍可继续操作，写操作由服务端按当前 Session 和 RBAC 重新校验。", "warning");
    } else {
      managementStatus(adminMessage, "管理数据已加载；所有写操作仍由服务端按当前 Session 和 RBAC 重新校验。", "success");
    }
  }

  roleScopeType.addEventListener("change", async () => {
    refreshResourceOptions(roleScopeType.value, roleScopeId);
    await refreshRoleMembers();
  });
  roleScopeId.addEventListener("change", refreshRoleMembers);
  roleTargetUser.addEventListener("change", updateRoleOptions);
  roleForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!roleForm.reportValidity()) return;
    const body = {
      target_user_id: Number(roleTargetUser.value),
      role_key: roleKey.value,
      scope_type: roleScopeType.value,
      scope_id: Number(roleScopeId.value),
    };
    roleGrantButton.disabled = true;
    roleRevokeButton.disabled = true;
    try {
      await postDirectoryJson("/api/roles/grant", body);
      managementStatus(roleMessage, "角色已授予。", "success");
      await refreshRoleMembers();
    } catch (error) {
      managementStatus(roleMessage, error instanceof Error ? error.message : "角色授予失败。", error?.status === 401 ? "warning" : "error");
    } finally {
      updateRoleOptions();
    }
  });
  roleRevokeButton.addEventListener("click", async () => {
    if (!roleForm.reportValidity()) return;
    roleGrantButton.disabled = true;
    roleRevokeButton.disabled = true;
    try {
      await postDirectoryJson("/api/roles/revoke", {
        target_user_id: Number(roleTargetUser.value),
        role_key: roleKey.value,
        scope_type: roleScopeType.value,
        scope_id: Number(roleScopeId.value),
      });
      managementStatus(roleMessage, "角色已撤销。", "success");
      await refreshRoleMembers();
    } catch (error) {
      managementStatus(roleMessage, error instanceof Error ? error.message : "角色撤销失败。", error?.status === 401 ? "warning" : "error");
    } finally {
      updateRoleOptions();
    }
  });

  delegationScopeType.addEventListener("change", async () => {
    refreshResourceOptions(delegationScopeType.value, delegationScopeId);
    await refreshDelegationMembers();
    updateDelegationPermissions();
  });
  delegationScopeId.addEventListener("change", async () => {
    await refreshDelegationMembers();
    updateDelegationPermissions();
  });
  delegationForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!delegationForm.reportValidity()) return;
    const startsAt = new Date(delegationStart.value).getTime();
    const expiresAt = new Date(delegationExpiry.value).getTime();
    if (!Number.isFinite(startsAt) || !Number.isFinite(expiresAt) || expiresAt <= startsAt) {
      managementStatus(delegationMessage, "请设置有效的开始时间和到期时间。", "error");
      return;
    }
    const button = delegationForm.querySelector('button[type="submit"]');
    button.disabled = true;
    try {
      await postDirectoryJson("/api/delegations", {
        delegatee_id: Number(delegationTargetUser.value),
        permission_key: delegationPermission.value,
        scope_type: delegationScopeType.value,
        scope_id: Number(delegationScopeId.value),
        starts_at: startsAt,
        expires_at: expiresAt,
      });
      delegations = await managementGet("/api/delegations").then((result) => result.delegations || []);
      await renderDelegations();
      managementStatus(delegationMessage, "代理授权已创建。", "success");
    } catch (error) {
      managementStatus(delegationMessage, error instanceof Error ? error.message : "创建代理授权失败。", error?.status === 401 ? "warning" : "error");
    } finally {
      button.disabled = false;
    }
  });

  globalUserDirectoryForm.addEventListener("submit", (event) => {
    event.preventDefault();
    void loadAccountDirectory("admin");
  });
  managerUserDirectoryForm.addEventListener("submit", (event) => {
    event.preventDefault();
    void loadAccountDirectory("manager");
  });
  managerUserDirectoryTeam.addEventListener("change", () => {
    void loadAccountDirectory("manager");
  });
  globalUserDirectoryMore.addEventListener("click", () => {
    void loadAccountDirectory("admin", { append: true });
  });
  managerUserDirectoryMore.addEventListener("click", () => {
    void loadAccountDirectory("manager", { append: true });
  });
  adminDirectoryTeam.addEventListener("change", loadAdminDirectory);
  adminDirectoryRefresh.addEventListener("click", loadAdminDirectory);
  auditFilterForm.addEventListener("submit", (event) => {
    event.preventDefault();
    void loadAudit();
  });
  auditLoadMoreButton.addEventListener("click", () => {
    void loadAudit({ append: true });
  });
  auditExportButton.addEventListener("click", () => {
    if (!hasDirectGlobalPermission("audit:export")) return;
    let params;
    try {
      params = buildAuditQuery({ exporting: true });
    } catch (error) {
      managementStatus(
        auditMessage,
        error instanceof Error ? error.message : "审计过滤条件无效。",
        "error",
      );
      return;
    }
    const link = document.createElement("a");
    link.href = `/api/admin/audit.csv?${params.toString()}`;
    link.download = "";
    link.rel = "noopener";
    document.body.append(link);
    link.click();
    link.remove();
  });
  teamMembershipScope.addEventListener("change", () => loadMembershipScope("team"));
  projectMembershipScope.addEventListener("change", () => loadMembershipScope("project"));
  teamMembershipForm.addEventListener("submit", (event) => addMembership("team", event));
  projectMembershipForm.addEventListener("submit", (event) => addMembership("project", event));
  managerScopeId.addEventListener("change", refreshManagerTargets);
  managerTargetUser.addEventListener("change", updateManagerChoices);
  document.querySelector("#manager-change-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    const form = event.currentTarget;
    if (!form.reportValidity()) return;
    const targetId = Number(managerTargetUser.value);
    if (!managerNewManager.value) {
      managementStatus(managerMessage, "请选择新的直属上级，或明确选择清空直属上级。", "error");
      return;
    }
    const managerId = managerNewManager.value === "__clear__"
      ? null
      : Number(managerNewManager.value);
    const submitButton = form.querySelector('button[type="submit"]');
    submitButton.disabled = true;
    try {
      await managementPatch(`/api/users/${encodeURIComponent(targetId)}/manager`, {
        manager_id: managerId,
        clear_manager: managerId == null,
        reason: managerReason.value.trim(),
      });
      managementStatus(managerMessage, "直属上级已调整，审计事件已由服务端写入。", "success");
      await refreshManagerTargets();
    } catch (error) {
      managementStatus(managerMessage, error instanceof Error ? error.message : "直属上级调整失败。", error?.status === 401 ? "warning" : "error");
    } finally {
      submitButton.disabled = false;
    }
  });

  void initializeManagement();
}

// 系统设置页只读取非敏感状态和备份 Runbook，不触发远程运维操作。
const adminSettingsRoot = document.querySelector("#admin-settings");
if (adminSettingsRoot) {
  const settingsMessage = document.querySelector("#settings-message");
  const settingsRefresh = document.querySelector("#settings-refresh");
  const settingsSystemInfo = document.querySelector("#settings-system-info");
  const settingsBackupInfo = document.querySelector("#settings-backup-info");
  const settingsRunbook = document.querySelector("#settings-runbook");

  async function requestSettingsJson(url) {
    const response = await fetch(url, {
      method: "GET",
      credentials: "same-origin",
      headers: { accept: "application/json" },
    });
    let result;
    try {
      result = await response.json();
    } catch {
      throw new Error(`系统设置请求失败（HTTP ${response.status}）`);
    }
    if (!response.ok || !result.ok) {
      const error = new Error(result.error || `系统设置请求失败（HTTP ${response.status}）`);
      error.status = response.status;
      throw error;
    }
    return result;
  }

  function appendSettingsDefinition(list, label, value) {
    const term = document.createElement("dt");
    term.textContent = label;
    const detail = document.createElement("dd");
    detail.textContent = value == null || value === "" ? "—" : String(value);
    list.append(term, detail);
  }

  function renderSettingsStatus(result) {
    settingsSystemInfo.replaceChildren();
    appendSettingsDefinition(settingsSystemInfo, "应用版本", result.app_version);
    appendSettingsDefinition(settingsSystemInfo, "构建 Commit", result.build_commit);
    appendSettingsDefinition(settingsSystemInfo, "部署环境", result.deployment_environment);
    appendSettingsDefinition(settingsSystemInfo, "Worker Compatibility Date", result.compatibility_date);
    appendSettingsDefinition(
      settingsSystemInfo,
      "D1 DB Binding",
      result.database_binding_available ? "可用" : "不可用",
    );
    appendSettingsDefinition(
      settingsSystemInfo,
      "已应用迁移数",
      Array.isArray(result.applied_migrations) ? result.applied_migrations.length : 0,
    );
    appendSettingsDefinition(settingsSystemInfo, "最新迁移", result.latest_migration);
    if (Array.isArray(result.applied_migrations)) {
      const migrations = document.createElement("p");
      migrations.className = "history-meta";
      migrations.textContent = "Migration ledger：" + result.applied_migrations.join("、");
      settingsSystemInfo.append(migrations);
    }
  }

  function renderBackupStatus(result) {
    settingsBackupInfo.replaceChildren();
    appendSettingsDefinition(
      settingsBackupInfo,
      "Manifest 登记",
      result.manifest_registered ? "已登记" : "未登记",
    );
    appendSettingsDefinition(settingsBackupInfo, "最近备份时间", result.last_backup_at);
    appendSettingsDefinition(settingsBackupInfo, "加密制品", result.encrypted_artifact_name);
    appendSettingsDefinition(settingsBackupInfo, "密文校验状态", result.verification_status);
    appendSettingsDefinition(settingsBackupInfo, "最近恢复演练", result.last_restore_drill_at);
    const notice = document.createElement("p");
    notice.className = "directory-hint";
    notice.textContent = result.notice || "";
    settingsBackupInfo.append(notice);
  }

  function renderBackupRunbook(result) {
    settingsRunbook.replaceChildren();
    const scripts = document.createElement("dl");
    scripts.className = "directory-summary";
    appendSettingsDefinition(scripts, "运维文档", result.document_path);
    appendSettingsDefinition(scripts, "备份脚本", result.backup_script);
    appendSettingsDefinition(scripts, "密文核验脚本", result.verify_script);
    appendSettingsDefinition(scripts, "本地恢复演练脚本", result.local_restore_script);
    settingsRunbook.append(scripts);

    const stepsHeading = document.createElement("h3");
    stepsHeading.textContent = "手动操作步骤";
    const steps = document.createElement("ol");
    steps.className = "history-list";
    for (const step of result.steps || []) {
      const item = document.createElement("li");
      item.className = "history-item";
      item.textContent = step;
      steps.append(item);
    }
    settingsRunbook.append(stepsHeading, steps);

    const restrictionsHeading = document.createElement("h3");
    restrictionsHeading.textContent = "禁止由浏览器触发的操作";
    const restrictions = document.createElement("ul");
    restrictions.className = "history-list";
    for (const restriction of result.restricted_operations || []) {
      const item = document.createElement("li");
      item.className = "history-item";
      item.textContent = restriction;
      restrictions.append(item);
    }
    const notice = document.createElement("p");
    notice.className = "directory-hint";
    notice.textContent = result.notice || "";
    settingsRunbook.append(restrictionsHeading, restrictions, notice);
  }

  async function loadAdminSettings() {
    settingsRefresh.disabled = true;
    settingsMessage.textContent = "正在读取系统设置和备份登记状态…";
    settingsMessage.dataset.state = "info";
    const outcomes = await Promise.allSettled([
      requestSettingsJson("/api/admin/settings/status"),
      requestSettingsJson("/api/admin/backup/status"),
      requestSettingsJson("/api/admin/backup/runbook"),
    ]);
    const errors = [];
    if (outcomes[0].status === "fulfilled") {
      renderSettingsStatus(outcomes[0].value);
    } else {
      settingsSystemInfo.replaceChildren();
      errors.push("系统状态：" + (outcomes[0].reason?.message || "暂时不可用"));
    }
    if (outcomes[1].status === "fulfilled") {
      renderBackupStatus(outcomes[1].value);
    } else {
      settingsBackupInfo.replaceChildren();
      errors.push("备份状态：" + (outcomes[1].reason?.message || "暂时不可用"));
    }
    if (outcomes[2].status === "fulfilled") {
      renderBackupRunbook(outcomes[2].value);
    } else {
      settingsRunbook.replaceChildren();
      errors.push("运维 Runbook：" + (outcomes[2].reason?.message || "暂时不可用"));
    }
    settingsMessage.textContent = errors.length > 0
      ? "部分管理信息不可用：" + errors.join("；")
      : "系统状态和运维说明已加载。此页面为只读，不会执行远程数据库操作。";
    settingsMessage.dataset.state = errors.length > 0 ? "warning" : "success";
    settingsRefresh.disabled = false;
  }

  settingsRefresh.addEventListener("click", () => void loadAdminSettings());
  void loadAdminSettings();
}
