#!/usr/bin/env bash
set -euo pipefail

port="${PORT:-8787}"
base_url="http://127.0.0.1:${port}"
state_dir="$(mktemp -d)"
log_file="$(mktemp)"
home_file="$(mktemp)"

bash -n "$0"
node --check "$(dirname "$0")/../src/assets/tasks.js"

# Dynamic API data must use safe DOM text nodes, not HTML or code execution sinks.
source_js="$(dirname "$0")/../src/assets/tasks.js"
unsafe_dom_sink_pattern='(\.innerHTML|\.outerHTML)[[:space:]]*=|insertAdjacentHTML[[:space:]]*\(|document\.write[[:space:]]*\(|(^|[^[:alnum:]_$])eval[[:space:]]*\(|new[[:space:]]+Function[[:space:]]*\('
if grep -En "$unsafe_dom_sink_pattern" "$source_js"; then
  echo "Unsafe DOM/HTML execution sink found in tasks.js." >&2
  exit 1
fi
grep -Fq ".textContent" "$source_js"
grep -Fq "document.createElement" "$source_js"

cleanup() {
  local exit_status=$?
  if [[ "$exit_status" -ne 0 ]]; then
    echo "UI smoke failed; preserving diagnostics before cleanup." >&2
    echo "Smoke state directory files:" >&2
    find "$state_dir" -maxdepth 2 -type f -printf '%P (%s bytes)\\n' 2>/dev/null | sort >&2 || true
    if [[ -f "$home_file" ]]; then
      echo "SSR home response (first 120 lines):" >&2
      sed -n '1,120p' "$home_file" >&2 || true
    fi
    echo "Wrangler log tail:" >&2
    tail -n 200 "$log_file" >&2 || true
  fi
  if [[ -n "${wrangler_pid:-}" ]]; then
    kill -- "-${wrangler_pid}" >/dev/null 2>&1 || true
    wait "${wrangler_pid}" >/dev/null 2>&1 || true
  fi
  rm -rf "$state_dir"
  rm -f "$log_file" "$home_file"
}
trap cleanup EXIT

setsid npx wrangler dev \
  --local \
  --ip 127.0.0.1 \
  --port "$port" \
  --persist-to "$state_dir" \
  >"$log_file" 2>&1 &
wrangler_pid=$!

ready=false
for _ in $(seq 1 60); do
  if curl --silent --show-error --fail "$base_url/" -o "$home_file"; then
    ready=true
    break
  fi
  if ! kill -0 "$wrangler_pid" >/dev/null 2>&1; then
    cat "$log_file"
    exit 1
  fi
  sleep 1
done

if [[ "$ready" != true ]]; then
  cat "$log_file"
  echo "Wrangler local Worker did not become ready within 60 seconds." >&2
  exit 1
fi

grep -Fq "TeamWork" "$home_file"
grep -Fq "工作台" "$home_file"
grep -Fq "认证验收进行中" "$home_file"

# API route discovery must register every module under app::module_router.
# An unauthenticated request should reach the handler and fail with 401, not 404.
for api_path in \
  /api/teams \
  /api/teams/1/members \
  /api/teams/1/membership-candidates \
  /api/projects \
  /api/projects/1/members \
  /api/projects/1/membership-candidates \
  /api/analytics/personal \
  /api/analytics/personal.csv \
  /api/teams/1/analytics/workload.csv \
  /api/projects/1/analytics/progress.csv \
  /api/admin/audit \
  /api/admin/audit.csv \
  /api/admin/users \
  /api/auth/session \
  /api/manager/users?team_id=1 \
  /api/admin/settings/status \
  /api/admin/backup/status \
  /api/admin/backup/runbook \
  /api/notifications \
  /api/notifications/unread-count \
  /api/me/permissions \
  /api/delegations \
  /api/tasks/1; do
  api_status="$(curl --silent --output "$state_dir/api-probe.json" --write-out "%{http_code}" "$base_url$api_path")"
  if [[ "$api_status" != "401" ]]; then
    echo "Expected unauthenticated API $api_path to return 401, received $api_status." >&2
    cat "$state_dir/api-probe.json"
    exit 1
  fi
done

# Exercise valid JSON contracts so authentication, rather than body extraction,
# is the first expected rejection for every protected write route.
while IFS='|' read -r api_method api_path api_body; do
  api_status="$(curl --silent --output "$state_dir/api-probe.json" --write-out "%{http_code}" \
    --request "$api_method" \
    --header "Origin: $base_url" \
    --header "Sec-Fetch-Site: same-origin" \
    --header "Content-Type: application/json" \
    --data "$api_body" \
    "$base_url$api_path")"
  if [[ "$api_status" != "401" ]]; then
    echo "Expected unauthenticated API $api_method $api_path to return 401, received $api_status." >&2
    cat "$state_dir/api-probe.json"
    exit 1
  fi
done <<'API_PROBES'
POST|/api/tasks/query|{}
POST|/api/notifications/read|{"notification_id":1}
POST|/api/notifications/read-all|{}
POST|/api/tasks|{"team_id":1,"title":"smoke","priority":"normal"}
POST|/api/tasks/progress|{"task_id":1,"expected_version":1,"progress":10,"content":"smoke"}
POST|/api/tasks/status|{"task_id":1,"expected_version":1,"target_status":"in_progress"}
POST|/api/tasks/events/query|{"task_id":1}
POST|/api/tasks/updates/query|{"task_id":1}
POST|/api/roles/grant|{"target_user_id":1,"role_key":"team_lead","scope_type":"team","scope_id":1}
POST|/api/roles/revoke|{"target_user_id":1,"role_key":"team_lead","scope_type":"team","scope_id":1}
POST|/api/delegations|{"delegatee_id":2,"permission_key":"task:manage","scope_type":"team","scope_id":1,"starts_at":1,"expires_at":2}
POST|/api/delegations/revoke|{"delegation_id":1}
PUT|/api/teams/10/members/20|{}
DELETE|/api/teams/10/members/20|{}
PUT|/api/projects/100/members/20|{}
DELETE|/api/projects/100/members/20|{}
API_PROBES

manager_api_status="$(curl --silent --output "$state_dir/api-probe.json" --write-out "%{http_code}" \
  --request PATCH \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data '{"manager_id":null,"clear_manager":true,"reason":"smoke"}' \
  "$base_url/api/users/1/manager")"
if [[ "$manager_api_status" != "401" ]]; then
  echo "Expected unauthenticated manager API to return 401, received $manager_api_status." >&2
  cat "$state_dir/api-probe.json"
  exit 1
fi
curl --silent --show-error --fail "$base_url/my-tasks" -o "$state_dir/my-tasks.html"
curl --silent --show-error --fail "$base_url/reports" -o "$state_dir/reports.html"
curl --silent --show-error --fail "$base_url/admin/users" -o "$state_dir/admin-users.html"
curl --silent --show-error --fail "$base_url/admin/settings" -o "$state_dir/admin-settings.html"
grep -Fq 'id="admin-management"' "$state_dir/admin-users.html"
grep -Fq 'id="global-user-directory"' "$state_dir/admin-users.html"
grep -Fq 'id="manager-user-directory"' "$state_dir/admin-users.html"
grep -Fq 'id="role-management-form"' "$state_dir/admin-users.html"
grep -Fq 'id="delegation-management-form"' "$state_dir/admin-users.html"
grep -Fq 'id="admin-directory-members"' "$state_dir/admin-users.html"
grep -Fq 'id="membership-management"' "$state_dir/admin-users.html"
grep -Fq 'id="team-membership-form"' "$state_dir/admin-users.html"
grep -Fq 'id="project-membership-form"' "$state_dir/admin-users.html"
grep -Fq 'id="audit-management"' "$state_dir/admin-users.html"
grep -Fq 'id="admin-settings"' "$state_dir/admin-settings.html"
grep -Fq 'id="settings-refresh"' "$state_dir/admin-settings.html"
grep -Fq 'id="audit-filter-form"' "$state_dir/admin-users.html"
grep -Fq 'id="audit-export-button"' "$state_dir/admin-users.html"
grep -Fq 'id="reports"' "$state_dir/reports.html"
grep -Fq 'id="reports-personal-summary"' "$state_dir/reports.html"
grep -Fq 'id="reports-team-summary"' "$state_dir/reports.html"
grep -Fq 'id="reports-project-summary"' "$state_dir/reports.html"
grep -Fq 'id="reports-personal-csv"' "$state_dir/reports.html"
grep -Fq 'id="reports-team-csv-scope"' "$state_dir/reports.html"
grep -Fq 'id="reports-project-csv-scope"' "$state_dir/reports.html"
# Topcoat 0.9 全局 OriginPolicy 必须拒绝跨站状态变更请求。
cross_site_status="$(curl --silent --output "$state_dir/cross-site.json" --write-out "%{http_code}" \
  --request POST \
  --header "Origin: https://attacker.invalid" \
  --header "Sec-Fetch-Site: cross-site" \
  --header "Content-Type: application/json" \
  --data '{"notification_id":1}' \
  "$base_url/api/notifications/read")"
if [[ "$cross_site_status" != "403" ]]; then
  echo "Expected cross-site notification write to return 403, received $cross_site_status." >&2
  cat "$state_dir/cross-site.json"
  exit 1
fi

# 同源写请求应通过 OriginPolicy，再由 Session 层拒绝未认证请求。
same_origin_status="$(curl --silent --output "$state_dir/same-origin.json" --write-out "%{http_code}" \
  --request POST \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data '{"notification_id":1}' \
  "$base_url/api/notifications/read")"
if [[ "$same_origin_status" != "401" ]]; then
  echo "Expected same-origin unauthenticated notification write to return 401, received $same_origin_status." >&2
  cat "$state_dir/same-origin.json"
  exit 1
fi


node --input-type=commonjs - "$home_file" "$state_dir" <<'NODE'
const fs = require("node:fs");
const html = fs.readFileSync(process.argv[2], "utf8");
const outputDir = process.argv[3];
const css = html.match(/href=["']([^"']+\.css(?:\?[^"']*)?)["']/);
const js = html.match(/src=["']([^"']+\.js(?:\?[^"']*)?)["']/);

if (!css || !js) {
  throw new Error("SSR output did not contain both CSS and JavaScript asset URLs.");
}

fs.writeFileSync(`${outputDir}/css-url`, css[1]);
fs.writeFileSync(`${outputDir}/js-url`, js[1]);
NODE

for asset_kind in css js; do
  asset_path="$(cat "$state_dir/$asset_kind-url")"
  asset_url="$(node -p 'new URL(process.argv[1], process.argv[2]).href' "$asset_path" "$base_url")"
  echo "Fetching SSR $asset_kind asset: $asset_url" >&2
  curl --silent --show-error --fail "$asset_url" -o "$state_dir/$asset_kind"
  if [[ ! -f "$state_dir/$asset_kind" || ! -s "$state_dir/$asset_kind" ]]; then
    echo "Expected a non-empty $asset_kind asset from SSR." >&2
    echo "Asset path: $asset_path" >&2
    echo "SSR home response:" >&2
    cat "$home_file" >&2
    echo "Wrangler log:" >&2
    tail -n 120 "$log_file" >&2
    exit 1
  fi
done
# 只有 SSR 引用的 JS 资源下载完成后，才能对实际服务资产执行静态断言。
grep -Fq 'endpoint: "/api/admin/users"' "$state_dir/js"
grep -Fq 'endpoint: "/api/manager/users"' "$state_dir/js"
grep -Fq 'next_cursor_id' "$state_dir/js"
grep -Fq 'params.set("cursor_id"' "$state_dir/js"
grep -Fq 'params.set("team_id"' "$state_dir/js"
grep -Fq '/api/admin/settings/status' "$state_dir/js"
grep -Fq '/api/admin/backup/status' "$state_dir/js"
grep -Fq '/api/admin/backup/runbook' "$state_dir/js"
grep -Fq 'membership-candidates' "$state_dir/js"
grep -Fq '/api/teams/' "$state_dir/js"
grep -Fq 'unreadCountRequestVersion' "$state_dir/js"
grep -Fq 'if (pendingReload)' "$state_dir/js"
grep -Fq 'pendingReload = true' "$state_dir/js"
grep -Fq 'reportsRequestVersion' "$state_dir/js"
grep -Fq 'Promise.allSettled' "$state_dir/js"
grep -Fq '刷新统计' "$state_dir/js"
grep -Fq 'reportSectionError' "$state_dir/js"
grep -Fq '部分统计数据加载失败' "$state_dir/js"
grep -Fq 'function reportPercent' "$state_dir/js"
grep -Fq '/api/analytics/personal.csv' "$state_dir/js"
grep -Fq '/analytics/workload.csv' "$state_dir/js"
grep -Fq '/analytics/progress.csv' "$state_dir/js"
grep -Fq '/api/admin/audit?' "$state_dir/js"
grep -Fq '/api/admin/audit.csv?' "$state_dir/js"
grep -Fq 'audit:read' "$state_dir/js"
grep -Fq 'audit:export' "$state_dir/js"

if grep -En "$unsafe_dom_sink_pattern" "$state_dir/js"; then
  echo "Unsafe DOM/HTML execution sink found in served JavaScript asset." >&2
  exit 1
fi

grep -Fq ".app-shell" "$state_dir/css"
grep -Fq "/api/analytics/personal" "$state_dir/js"
grep -Fq '/analytics/workload' "$state_dir/js"
grep -Fq '/analytics/progress' "$state_dir/js"
grep -Fq 'function loadReports()' "$state_dir/js"
grep -Fq '/api/roles/grant' "$state_dir/js"
grep -Fq '/api/roles/revoke' "$state_dir/js"
grep -Fq '/api/delegations' "$state_dir/js"
grep -Fq 'delegation.can_revoke || isSystemAdmin()' "$state_dir/js"
grep -Fq '__clear__' "$state_dir/js"
grep -Fq '明确选择清空直属上级' "$state_dir/js"
grep -Fq '/api/users/' "$state_dir/js"
grep -Fq '/api/notifications/read"' "$state_dir/js"
grep -Fq '/api/notifications/read-all"' "$state_dir/js"
grep -Fq '"/api/tasks"' "$state_dir/js"
grep -Fq '"/api/tasks/progress"' "$state_dir/js"
grep -Fq '"/api/tasks/status"' "$state_dir/js"
grep -Fq '"/api/me/permissions"' "$state_dir/js"
grep -Fq '"/members"' "$state_dir/js"
grep -Fq 'detailStatusLabels[task.status]' "$state_dir/js"
grep -Fq 'detailPriorityLabels[task.priority]' "$state_dir/js"
grep -Fq 'statusLabels[task.status]' "$state_dir/js"
grep -Fq 'priorityLabels[task.priority]' "$state_dir/js"
grep -Fq 'id="task-team"' "$state_dir/my-tasks.html"
grep -Fq 'id="task-project"' "$state_dir/my-tasks.html"
grep -Fq 'id="task-priority"' "$state_dir/my-tasks.html"
grep -Fq 'id="task-due-date-from"' "$state_dir/my-tasks.html"
grep -Fq 'id="task-due-date-to"' "$state_dir/my-tasks.html"
grep -Fq 'id="task-due-date-clear"' "$state_dir/my-tasks.html"
grep -Fq 'due_date_from: dueDateFromFilter.value || null' "$state_dir/js"
grep -Fq 'due_date_to: dueDateToFilter.value || null' "$state_dir/js"
grep -Fq 'scheduleDueDateReload' "$state_dir/js"
grep -Fq 'dueDateFilterHint.hidden' "$state_dir/js"
grep -Fq 'mine_only: true' "$state_dir/js"
grep -Fq 'priority: priorityFilter.value || null' "$state_dir/js"
grep -Fq 'team_id: teamFilter.value ? Number(teamFilter.value) : null' "$state_dir/js"
grep -Fq 'project_id: projectFilter.value ? Number(projectFilter.value) : null' "$state_dir/js"
grep -Fq 'requestVersion !== queryVersion' "$state_dir/js"
grep -Fq 'adminDirectoryRequestVersion' "$state_dir/js"
grep -Fq 'requestVersion === adminDirectoryRequestVersion' "$state_dir/js"
grep -Fq 'roleMembersRequestVersion' "$state_dir/js"
grep -Fq 'delegationMembersRequestVersion' "$state_dir/js"
grep -Fq 'managerMembersRequestVersion' "$state_dir/js"
grep -Fq 'Promise.allSettled([' "$state_dir/js"
grep -Fq 'permissionsState.status === "fulfilled"' "$state_dir/js"
grep -Fq 'teamsState.status === "fulfilled"' "$state_dir/js"
grep -Fq 'projectsState.status === "fulfilled"' "$state_dir/js"
grep -Fq 'delegationState.status === "fulfilled"' "$state_dir/js"
grep -Fq '管理页面已部分加载' "$state_dir/js"
grep -Fq 'managerReferenceOutsideTeamCount' "$state_dir/js"
grep -Fq 'selfManagerReferenceCount' "$state_dir/js"
grep -Fq '直属上级不在当前团队成员目录' "$state_dir/js"
grep -Fq '异常：直属上级指向本人' "$state_dir/js"
grep -Fq 'cyclicOrOrphanedNodes' "$state_dir/js"
grep -Fq '组织关系提示' "$state_dir/js"
grep -Fq 'if (!isCurrent()) return []' "$state_dir/js"
grep -Fq 'taskTargetsRequestVersion' "$state_dir/js"
grep -Fq 'projectAssigneeRequestVersion' "$state_dir/js"
grep -Fq 'Number(teamSelect.value) !== teamId' "$state_dir/js"
grep -Fq 'Number(projectSelect.value) !== projectId' "$state_dir/js"
grep -Fq 'requestVersion === taskTargetsRequestVersion' "$state_dir/js"
grep -Fq '"/api/teams/"' "$state_dir/js"
grep -Fq '"/api/projects"' "$state_dir/js"

for route in /my-tasks /teams /projects /notifications /admin/users /reports /admin/settings /tasks/1; do
  status="$(curl --silent --output "$state_dir/route.html" --write-out "%{http_code}" "$base_url$route")"
  if [[ "$status" != "200" ]]; then
    echo "Expected HTTP 200 for $route, received $status." >&2
    cat "$state_dir/route.html"
    exit 1
  fi
done

echo "Topcoat SSR routes and hashed CSS/JS assets passed local Wrangler smoke tests."
