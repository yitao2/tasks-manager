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

    const titleCell = document.createElement("td");
    titleCell.classList.add("task-title-cell");
    const titleLink = document.createElement("a");
    titleLink.className = "task-title-link";
    titleLink.href = `/tasks/${encodeURIComponent(task.id)}`;
    titleLink.textContent = task.title;
    titleCell.append(titleLink);
    row.append(titleCell);

    const statusCell = appendCell(row, detailStatusLabels[task.status] ?? task.status);
    statusCell.dataset.status = task.status;

    appendCell(row, detailPriorityLabels[task.priority] ?? task.priority);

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
    throw new Error(result.error || "请求失败（HTTP " + response.status + "）");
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
        ["状态", statusLabels[task.status] ?? task.status],
        ["优先级", priorityLabels[task.priority] ?? task.priority],
        ["进度", `${task.progress}%`],
        ["负责人", task.assignee_name],
        ["创建人", task.creator_name],
        ["团队", task.team_name],
        ["项目", task.project_name ?? "未关联项目"],
        ["开始日期", task.start_date],
        ["截止日期", task.due_date],
        ["预计工时（分钟）", task.estimate_minutes],
        ["需要验收", task.requires_review ? "是" : "否"],
        ["最后更新", formatTime(task.updated_at)],
      ]) appendDetailField(fields, label, value);
      summary.replaceChildren(title, number, description, fields);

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
  let cursor = null;
  let loading = false;

  function notificationStatus(text, state = "info") {
    notificationMessage.textContent = text;
    notificationMessage.dataset.state = state;
  }

  async function loadUnreadCount() {
    try {
      const result = await requestDirectoryJson("/api/notifications/unread-count");
      notificationUnreadCount.textContent = `未读数量：${result.unread_count}`;
    } catch (error) {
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
    if (loading) return;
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
      notificationLoadMore.disabled = !cursor;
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
