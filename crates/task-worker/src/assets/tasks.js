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
const message = document.querySelector("#task-list-message");
const loadMoreButton = document.querySelector("#task-load-more");

if (listBody && statusFilter && message && loadMoreButton) {
  let nextCursor = null;
  let loading = false;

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

    const titleCell = appendCell(row, task.title);
    titleCell.classList.add("task-title-cell");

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
    if (loading) return;
    loading = true;
    loadMoreButton.disabled = true;
    setMessage(append ? "正在加载更多任务…" : "正在加载任务…");

    const body = {
      team_id: null,
      project_id: null,
      assignee_id: null,
      status: statusFilter.value || null,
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
      if (!append) listBody.replaceChildren();
      nextCursor = null;
      loadMoreButton.hidden = true;
      setMessage(error instanceof Error ? error.message : "任务查询暂时不可用。", "error");
    } finally {
      loading = false;
      loadMoreButton.disabled = !nextCursor;
    }
  }

  statusFilter.addEventListener("change", () => loadTasks());
  loadMoreButton.addEventListener("click", () => loadTasks({ append: true }));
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

  async function loadTeams() {
    setDirectoryMessage(teamMessage, "正在加载授权团队…");
    try {
      const result = await requestDirectoryJson("/api/teams");
      const cards = result.teams.map((team) => {
        const card = createDirectoryCard(team.name, team.team_key, team.description);
        const button = document.createElement("button");
        button.type = "button";
        button.className = "directory-action";
        button.textContent = "查看成员工作量";
        const detail = document.createElement("div");
        detail.className = "directory-detail";
        button.addEventListener("click", () => loadTeamWorkload(team, detail, button));
        card.append(button, detail);
        return card;
      });
      teamDirectory.replaceChildren(...cards);
      setDirectoryMessage(
        teamMessage,
        cards.length === 0 ? "当前账号没有可访问的团队。" : `已加载 ${cards.length} 个授权团队。`,
        "success",
      );
    } catch (error) {
      teamDirectory.replaceChildren();
      directoryError(teamMessage, error);
    }
  }

  loadTeams();
}

if (projectDirectory && projectMessage) {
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

  async function loadProjects() {
    setDirectoryMessage(projectMessage, "正在加载授权项目…");
    try {
      const result = await requestDirectoryJson("/api/projects");
      const cards = result.projects.map((project) => {
        const card = createDirectoryCard(project.name, project.project_key, project.description);
        const button = document.createElement("button");
        button.type = "button";
        button.className = "directory-action";
        button.textContent = "查看项目进度";
        const detail = document.createElement("div");
        detail.className = "directory-detail";
        button.addEventListener("click", () => loadProjectProgress(project, detail, button));
        card.append(button, detail);
        return card;
      });
      projectDirectory.replaceChildren(...cards);
      setDirectoryMessage(
        projectMessage,
        cards.length === 0 ? "当前账号没有可访问的项目。" : `已加载 ${cards.length} 个授权项目。`,
        "success",
      );
    } catch (error) {
      projectDirectory.replaceChildren();
      directoryError(projectMessage, error);
    }
  }

  loadProjects();
}
