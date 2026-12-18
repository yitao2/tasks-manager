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
