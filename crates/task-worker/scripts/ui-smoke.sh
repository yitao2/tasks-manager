#!/usr/bin/env bash
set -Eeuo pipefail

# 失败时记录真实失败命令与行号；便于定位大型本地 Worker smoke 的非预期退出码。
trap 'status=$?; printf "UI smoke command failed: line=%s exit=%s command=%q\\n" "$LINENO" "$status" "$BASH_COMMAND" >&2' ERR

port="${PORT:-8787}"
base_url="http://127.0.0.1:${port}"
state_dir="$(mktemp -d)"
log_file="$(mktemp)"
analytics_meta_file="$(mktemp)"
home_file="$(mktemp)"
auth_smoke_secrets_file="$state_dir/auth-smoke-secrets.json"
auth_smoke_env_file="$state_dir/auth-smoke.env"
auth_rate_limit_missing_env_file="$state_dir/auth-rate-limit-missing.env"
auth_rate_limit_short_env_file="$state_dir/auth-rate-limit-short.env"

worker_config="$(dirname "$0")/../wrangler.jsonc"
worker_router="$(dirname "$0")/../src/app.rs"
worker_package="$(dirname "$0")/../package.json"
if ! grep -Fq '"!/_topcoat/assets/*"' "$worker_config"; then
  echo "Hashed Topcoat assets must bypass Worker-first routing to avoid duplicate response headers." >&2
  exit 1
fi
if ! grep -Fq 'cp public/_headers .topcoat-cloudflare/dist/public/_headers' "$worker_package"; then
  echo "The build must copy the security _headers file into the actual Assets directory." >&2
  exit 1
fi
if ! grep -Fq '.layer(crate::security_headers::SecurityHeaders)' "$worker_router"; then
  echo "The Worker router must apply the SecurityHeaders layer." >&2
  exit 1
fi

# Session V1 必须让浏览器 Cookie 与 D1 记录使用相同的固定 30 天绝对期限。
worker_identity_repository="$(dirname "$0")/../src/identity_repository.rs"
if ! grep -Fq '.lifetime(std::time::Duration::from_secs(30 * 24 * 60 * 60))' "$worker_router"; then
  echo "Topcoat Session Cookie lifetime must be explicitly fixed at 30 days." >&2
  exit 1
fi
if ! grep -Fq 'SESSION_MAX_LIFETIME_MS: i64 = 30 * 24 * 60 * 60 * 1_000;' "$worker_identity_repository"; then
  echo "D1 Session persistence must enforce the same 30-day maximum lifetime." >&2
  exit 1
fi
if grep -REq 'session::(refresh|rotate)[[:space:]]*[(]' "$(dirname "$0")/../src"; then
  echo "V1 Session must not implement sliding refresh or in-place rotation." >&2
  exit 1
fi
# 只检查 SET 子句是否真的写入 expires_at；WHERE 中的有效期过滤不属于续期。
if grep -REq 'UPDATE[[:space:]]+sessions[[:space:]]+SET[^;]*expires_at[[:space:]]*=' "$(dirname "$0")/../src"; then
  echo "Ordinary Worker requests must not extend a Session expiry in place." >&2
  exit 1
fi

headers_asset_file=".topcoat-cloudflare/dist/public/_headers"
if [[ ! -s "$headers_asset_file" ]]; then
  echo "Static asset security headers were not copied into the deployed Assets directory: $headers_asset_file" >&2
  exit 1
fi

bash -n "$0"
node --check "$(dirname "$0")/../src/assets/tasks.js"
node --check "$(dirname "$0")/auth-http-security-smoke.mjs"
node --check "$(dirname "$0")/auth-rate-limit-secret-fail-closed-smoke.mjs"
node --check "$(dirname "$0")/auth-rate-limit-batch-fail-closed-smoke.mjs"

# Dynamic API data must use safe DOM text nodes, not HTML or code execution sinks.
source_js="$(dirname "$0")/../src/assets/tasks.js"
unsafe_dom_sink_pattern='(\.innerHTML|\.outerHTML)[[:space:]]*=|insertAdjacentHTML[[:space:]]*\(|document\.write[[:space:]]*\(|(^|[^[:alnum:]_$])eval[[:space:]]*\(|new[[:space:]]+Function[[:space:]]*\('
if grep -En "$unsafe_dom_sink_pattern" "$source_js"; then
  echo "Unsafe DOM/HTML execution sink found in tasks.js." >&2
  exit 1
fi
grep -Fq ".textContent" "$source_js"
grep -Fq "document.createElement" "$source_js"
source_ui="$(dirname "$0")/../src/ui.rs"
grep -Fq 'account.disabled' "$source_ui"
grep -Fq 'account.enabled' "$source_ui"
grep -Fq '/api/admin/users/' "$source_js"
grep -Fq 'user:update:all' "$source_js"
grep -Fq 'user:archive:all' "$source_js"
grep -Fq 'account-archive-button' "$source_js"
grep -Fq 'account-profile-editor' "$source_js"
grep -Fq '清除现有邮箱' "$source_js"
grep -Fq 'scopeType === "admin" && hasDirectGlobalPermission("user:disable:all")' "$source_js"
grep -Fq 'option value="account.updated"' "$source_ui"
grep -Fq '禁用账号' "$source_js"
grep -Fq '启用账号' "$source_js"
grep -Fq '归档账号' "$source_js"
grep -Fq 'collaborator.revoked_by_account_archival' "$(dirname "$0")/../migrations/0023_account_archival.sql"
grep -Fq 'id="logout-button"' "$source_ui"
grep -Fq 'id="logout-message"' "$source_ui"
grep -Fq '/api/auth/session' "$source_js"
grep -Fq '/api/auth/logout' "$source_js"
grep -Fq '退出登录' "$source_ui"

stop_wrangler() {
  if [[ -n "${wrangler_pid:-}" ]]; then
    kill -- "-${wrangler_pid}" >/dev/null 2>&1 || true
    wait "${wrangler_pid}" >/dev/null 2>&1 || true
    wrangler_pid=""
  fi
}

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
  stop_wrangler
  rm -rf "$state_dir"
  rm -f "$log_file" "$analytics_meta_file" "$home_file"
}
trap cleanup EXIT

# 在本次 smoke 的隔离本地 D1 中应用完整迁移，并注入不可用于登录的合成身份与 Session。
# 此处只使用 --local 和独立 persist 目录；不调用生产 KDF，不连接远程 D1。
npx wrangler d1 migrations apply DB --local --persist-to "$state_dir"
node --input-type=commonjs - "$state_dir" <<'NODE'
const crypto = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");

const stateDir = process.argv[2];
const now = Date.now();
const actors = [
  { id: 910000001, username: "smoke-admin", roleId: 1, tokenByte: 0x41 },
  { id: 910000002, username: "smoke-member", roleId: 2, tokenByte: 0x42 },
];
const quote = (value) => "'" + String(value).replaceAll("'", "''") + "'";
const tokenFor = (byte) => {
  const raw = Buffer.alloc(32, byte);
  const token = raw.toString("base64").replace(/\+/g, "-").replace(/\//g, "_");
  const tokenHash = crypto.createHash("sha256").update(raw).digest("hex");
  return { token, tokenHash };
};

const statements = [];
for (const actor of actors) {
  statements.push(
    "INSERT INTO users (id, username, username_normalized, display_name, password_hash, status, force_password_reset, auth_version, created_at, updated_at) VALUES (" +
      actor.id + ", " + quote(actor.username) + ", " + quote(actor.username) + ", " + quote(actor.username) + ", " +
      "'local-smoke-only-not-a-password-hash', 'active', 0, 0, " + now + ", " + now + ")"
  );
}
for (const actor of actors) {
  statements.push(
    "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) VALUES (" +
      actor.id + ", " + actor.roleId + ", 'global', NULL, " + actors[0].id + ", " + now + ")"
  );
}
const pendingActor = {
  id: 910000003,
  username: "smoke-pending",
};
const archiveTarget = {
  id: 910000005,
  username: "smoke-archive-target",
};
const emptyScopeActor = {
  id: 950000001,
  username: "smoke-empty-scope",
};
statements.push(
  "INSERT INTO users (id, username, username_normalized, display_name, password_hash, status, force_password_reset, auth_version, created_at, updated_at) VALUES (" +
    emptyScopeActor.id + ", " + quote(emptyScopeActor.username) + ", " + quote(emptyScopeActor.username) + ", " +
    quote("无团队项目范围验收用户") + ", 'local-smoke-only-not-a-password-hash', 'active', 0, 0, " + now + ", " + now + ")",
  "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) VALUES (" +
    emptyScopeActor.id + ", 2, 'global', NULL, " + actors[0].id + ", " + now + ")",
);
const emptyScopeSession = tokenFor(0x4b);
statements.push(
  "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (" +
    emptyScopeActor.id + ", X'" + emptyScopeSession.tokenHash + "', 0, " + (now + 3600000) + ", " + now + ")"
);
fs.writeFileSync(path.join(stateDir, "smoke-empty-scope.token"), emptyScopeSession.token);

statements.push(
  "INSERT INTO users (id, username, username_normalized, display_name, password_hash, status, force_password_reset, auth_version, created_at, updated_at) VALUES (" +
    pendingActor.id + ", " + quote(pendingActor.username) + ", " + quote(pendingActor.username) + ", " +
    quote("首次登录用户") +
    ", 'local-smoke-only-not-a-password-hash', 'pending', 1, 0, " + now + ", " + now + ")"
);
statements.push(
  "INSERT INTO users (id, username, username_normalized, display_name, password_hash, status, force_password_reset, auth_version, created_at, updated_at) VALUES (" +
    archiveTarget.id + ", " + quote(archiveTarget.username) + ", " + quote(archiveTarget.username) + ", " +
    quote("终态归档验收账号") +
    ", 'local-smoke-only-not-a-password-hash', 'active', 0, 0, " + now + ", " + now + ")",
  "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) VALUES (" +
    archiveTarget.id + ", 2, 'global', NULL, " + actors[0].id + ", " + now + ")",
);
const archiveTargetSession = tokenFor(0x4a);
statements.push(
  "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (" +
    archiveTarget.id + ", X'" + archiveTargetSession.tokenHash + "', 0, " + (now + 3600000) + ", " + now + ")"
);
fs.writeFileSync(path.join(stateDir, "smoke-archive-target.token"), archiveTargetSession.token);

const pendingSession = tokenFor(0x45);
statements.push(
  "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (" +
    pendingActor.id + ", X'" + pendingSession.tokenHash + "', 0, " + (now + 3600000) + ", " + now + ")"
);
fs.writeFileSync(path.join(stateDir, "smoke-pending.token"), pendingSession.token);

for (const actor of actors) {
  const session = tokenFor(actor.tokenByte);
  statements.push(
    "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (" +
      actor.id + ", X'" + session.tokenHash + "', 0, " + (now + 3600000) + ", " + now + ")"
  );
  fs.writeFileSync(path.join(stateDir, actor.username + ".token"), session.token);
}

// 浏览器登出 E2E 使用独立管理员 Session，不会提前消耗 curl 测试的管理员 Cookie。
const browserAdminSession = tokenFor(0x44);
statements.push(
  "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (" +
    actors[0].id + ", X'" + browserAdminSession.tokenHash + "', 0, " + (now + 3600000) + ", " + now + ")"
);
fs.writeFileSync(path.join(stateDir, "smoke-browser-admin.token"), browserAdminSession.token);

// 独立成员浏览器 Session 不参与后续 admin-disable/enable 测试，专门验证通知收件人隔离。
const browserMemberActor = {
  id: 940000004,
  username: "smoke-browser-member",
};
statements.push(
  "INSERT INTO users (id, username, username_normalized, display_name, password_hash, status, force_password_reset, auth_version, created_at, updated_at) VALUES (" +
    browserMemberActor.id + ", '" + browserMemberActor.username + "', '" + browserMemberActor.username +
    "', '通知隔离测试成员', 'local-smoke-only-not-a-password-hash', 'active', 0, 0, " + now + ", " + now + ")",
  "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) VALUES (" +
    browserMemberActor.id + ", 2, 'global', NULL, " + actors[0].id + ", " + now + ")",
);
const browserMemberSession = tokenFor(0x47);
statements.push(
  "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (" +
    browserMemberActor.id + ", X'" + browserMemberSession.tokenHash + "', 0, " + (now + 3600000) + ", " + now + ")"
);

fs.writeFileSync(path.join(stateDir, "smoke-browser-member.token"), browserMemberSession.token);

// 账号生命周期回归使用两组独立 Team/Project Scope；目标账号与代理人均为有效成员。
function seedAccountLifecycleScope(targetId, teamId, projectId, teamKey, projectKey) {
  const peerId = browserMemberActor.id;
  statements.push(
    "INSERT INTO teams (id, team_key, name, status, created_by, created_at, updated_at) VALUES (" +
      teamId + ", " + quote(teamKey) + ", " + quote(teamKey) + ", 'active', " + actors[0].id + ", " + now + ", " + now + ")",
    "INSERT INTO projects (id, team_id, project_key, name, status, created_by, created_at, updated_at) VALUES (" +
      projectId + ", " + teamId + ", " + quote(projectKey) + ", " + quote(projectKey) + ", 'active', " + actors[0].id + ", " + now + ", " + now + ")",
    "INSERT INTO team_members (team_id, user_id, status, joined_at, joined_by) VALUES " +
      "(" + teamId + ", " + targetId + ", 'active', " + now + ", " + actors[0].id + "), " +
      "(" + teamId + ", " + peerId + ", 'active', " + now + ", " + actors[0].id + ")",
    "INSERT INTO project_members (project_id, user_id, status, joined_at, joined_by) VALUES " +
      "(" + projectId + ", " + targetId + ", 'active', " + now + ", " + actors[0].id + "), " +
      "(" + projectId + ", " + peerId + ", 'active', " + now + ", " + actors[0].id + ")",
    "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) VALUES " +
      "(" + targetId + ", 7, 'team', " + teamId + ", " + actors[0].id + ", " + now + "), " +
      "(" + peerId + ", 7, 'team', " + teamId + ", " + actors[0].id + ", " + now + "), " +
      "(" + targetId + ", 5, 'project', " + projectId + ", " + actors[0].id + ", " + now + "), " +
      "(" + peerId + ", 5, 'project', " + projectId + ", " + actors[0].id + ", " + now + ")",
    "INSERT INTO permission_delegations (delegator_id, delegatee_id, scope_type, scope_id, permission_id, starts_at, expires_at, created_by, created_at) " +
      "SELECT " + targetId + ", " + peerId + ", 'team', " + teamId + ", id, " + now + ", " + (now + 3600000) + ", " + targetId + ", " + now +
      " FROM permissions WHERE permission_key = 'task:manage'",
    "INSERT INTO permission_delegations (delegator_id, delegatee_id, scope_type, scope_id, permission_id, starts_at, expires_at, created_by, created_at) " +
      "SELECT " + peerId + ", " + targetId + ", 'team', " + teamId + ", id, " + now + ", " + (now + 3600000) + ", " + peerId + ", " + now +
      " FROM permissions WHERE permission_key = 'task:manage'",
    "INSERT INTO permission_delegations (delegator_id, delegatee_id, scope_type, scope_id, permission_id, starts_at, expires_at, created_by, created_at) " +
      "SELECT " + targetId + ", " + peerId + ", 'project', " + projectId + ", id, " + now + ", " + (now + 3600000) + ", " + targetId + ", " + now +
      " FROM permissions WHERE permission_key = 'task:assign:project'",
    "INSERT INTO permission_delegations (delegator_id, delegatee_id, scope_type, scope_id, permission_id, starts_at, expires_at, created_by, created_at) " +
      "SELECT " + peerId + ", " + targetId + ", 'project', " + projectId + ", id, " + now + ", " + (now + 3600000) + ", " + peerId + ", " + now +
      " FROM permissions WHERE permission_key = 'task:assign:project'",
    "INSERT INTO permission_delegation_events (delegation_id, actor_id, delegator_id, delegatee_id, event_type, created_at, metadata_json) " +
      "SELECT id, delegator_id, delegator_id, delegatee_id, 'delegation.created', " + now + ", '{}' FROM permission_delegations " +
      "WHERE scope_id IN (" + teamId + ", " + projectId + ") AND created_at = " + now,
  );
}
seedAccountLifecycleScope(910000002, 950000101, 950000102, "account-disable-team", "account-disable-project");
seedAccountLifecycleScope(910000005, 950000103, 950000104, "account-archive-team", "account-archive-project");
statements.push(
  "INSERT INTO tasks (id, task_no, title, description, team_id, project_id, creator_id, assignee_id, source, status, priority, progress, version, created_at, updated_at) VALUES " +
    "(950000105, 'ACCOUNT-ARCHIVE-HISTORY', '归档历史保留任务', '账号归档后仍须保留任务和事件。', 950000103, 950000104, " +
    "910000005, 910000005, 'manager_assigned', 'in_progress', 'normal', 50, 1, " + now + ", " + now + ")",
  "INSERT INTO task_events (task_id, actor_id, event_type, field_name, old_value, new_value, reason, created_at) VALUES " +
    "(950000105, 910000005, 'task.progress_updated', 'progress', '0', '50', '归档历史保留验证', " + now + ")",
  "UPDATE users SET status = 'disabled' WHERE id = 910000005",
);

// 本人进度记录页面使用独立员工 Session、团队 Scope 和两种不同作者的合成记录。
const workLogsTeamId = 910000206;
const workLogsTaskId = 940000101;
statements.push(
  "INSERT INTO teams (id, team_key, name, status, created_by, created_at, updated_at) VALUES (" +
    workLogsTeamId + ", 'work-logs-browser-smoke', '本人进展记录验收团队', 'active', " +
    actors[0].id + ", " + now + ", " + now + ")",
  "INSERT INTO team_members (team_id, user_id, status, joined_at, joined_by) VALUES (" +
    workLogsTeamId + ", " + browserMemberActor.id + ", 'active', " + now + ", " + actors[0].id + ")",
  "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) VALUES (" +
    browserMemberActor.id + ", 4, 'team', " + workLogsTeamId + ", " + actors[0].id + ", " + now + ")",
  "INSERT INTO tasks (id, task_no, title, description, team_id, project_id, creator_id, assignee_id, source, status, priority, progress, estimate_minutes, requires_review, version, created_at, updated_at) VALUES (" +
    workLogsTaskId + ", 'WORKLOG-1', '本人进展记录验收任务', '浏览器 smoke 合成任务', " +
    workLogsTeamId + ", NULL, " + browserMemberActor.id + ", " + browserMemberActor.id +
    ", 'manager_assigned', 'in_progress', 'normal', 55, 60, 0, 2, " + now + ", " + now + ")",
  "INSERT INTO task_updates (id, task_id, author_id, progress_before, progress_after, content, blocker, next_step, created_at) VALUES " +
    "(940000101, " + workLogsTaskId + ", " + actors[0].id + ", 0, 10, '其他作者的进度记录', NULL, '其他作者下一步', " + (now - 1000) + "), " +
    "(940000102, " + workLogsTaskId + ", " + browserMemberActor.id + ", 10, 55, '本人进展记录测试内容', '等待外部依赖', '完成最终验收', " + now + ")",
);

// Team/project membership E2E uses synthetic BusinessApi identities, never a password KDF.
const membershipTeamId = 910000201;
const foreignTeamId = 910000202;
const membershipProjectId = 910000203;
const membershipManager = { id: 930000005, username: "smoke-membership-manager", displayName: "成员管理验收经理" };
const membershipDirectReport = { id: 930000006, username: "smoke-membership-direct", displayName: "成员管理验收直属下级" };
const membershipNonDirectReport = { id: 930000007, username: "smoke-membership-outsider", displayName: "成员管理验收非直属用户" };
const membershipLeader = { id: 930000008, username: "smoke-membership-leader", displayName: "成员管理验收组长" };
const membershipLeaf = { id: 930000009, username: "smoke-membership-leaf", displayName: "成员管理验收末级成员" };
const membershipSupervisorGrantTarget = { id: 930000010, username: "smoke-supervisor-grant-target", displayName: "主管角色授予直属目标" };
const membershipLeaderGrantTarget = { id: 930000011, username: "smoke-leader-grant-target", displayName: "组长角色授予直属目标" };
const membershipProjectLeader = { id: 930000012, username: "smoke-project-leader", displayName: "项目恢复权限负向验收负责人" };
for (const user of [
  membershipManager,
  membershipDirectReport,
  membershipNonDirectReport,
  membershipLeader,
  membershipLeaf,
  membershipSupervisorGrantTarget,
  membershipLeaderGrantTarget,
  membershipProjectLeader,
]) {
  const managerId = user.id === membershipManager.id || user.id === membershipNonDirectReport.id
    ? actors[0].id
    : user.id === membershipDirectReport.id
      ? membershipManager.id
      : user.id === membershipLeader.id || user.id === membershipSupervisorGrantTarget.id
        ? membershipDirectReport.id
        : user.id === membershipLeaderGrantTarget.id
          ? membershipLeader.id
          : user.id === membershipProjectLeader.id
            ? membershipManager.id
            : membershipLeader.id;
  statements.push(
    "INSERT INTO users (id, username, username_normalized, display_name, password_hash, status, force_password_reset, manager_id, auth_version, created_at, updated_at) VALUES (" +
      user.id + ", " + quote(user.username) + ", " + quote(user.username) + ", " +
      quote(user.displayName) + ", 'local-smoke-only-not-a-password-hash', 'active', 0, " +
      managerId + ", 0, " + now + ", " + now + ")",
  );
}
statements.push(
  "INSERT INTO teams (id, team_key, name, status, created_by, created_at, updated_at) VALUES " +
    "(" + membershipTeamId + ", 'membership-smoke-team', '成员管理验收团队', 'active', " + actors[0].id + ", " + now + ", " + now + "), " +
    "(" + foreignTeamId + ", 'membership-smoke-foreign-team', '成员管理验收无权团队', 'active', " + actors[0].id + ", " + now + ", " + now + ")",
  "INSERT INTO projects (id, team_id, project_key, name, status, created_by, created_at, updated_at) VALUES (" +
    membershipProjectId + ", " + membershipTeamId + ", 'membership-smoke-project', '成员管理验收项目', 'active', " +
    actors[0].id + ", " + now + ", " + now + ")",
  "INSERT INTO projects (id, team_id, project_key, name, description, status, created_by, created_at, updated_at, version, archived_by) VALUES " +
    "(910000204, " + membershipTeamId + ", 'membership-smoke-archived-project', '团队经理可恢复归档项目', NULL, 'archived', " + actors[0].id + ", " + now + ", " + now + ", 1, " + actors[0].id + "), " +
    "(910000205, " + foreignTeamId + ", 'membership-smoke-foreign-archived-project', '其他团队归档项目', NULL, 'archived', " + actors[0].id + ", " + now + ", " + now + ", 1, " + actors[0].id + ")",
  "INSERT INTO team_members (team_id, user_id, status, joined_at, joined_by) VALUES (" +
    membershipTeamId + ", " + membershipManager.id + ", 'active', " + now + ", " + actors[0].id + ")",
  "INSERT INTO project_members (project_id, user_id, status, joined_at, joined_by) VALUES (" +
    membershipProjectId + ", " + membershipManager.id + ", 'active', " + now + ", " + actors[0].id + ")",
  "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) VALUES " +
    "(" + membershipManager.id + ", 7, 'team', " + membershipTeamId + ", " + actors[0].id + ", " + now + "), " +
    "(" + membershipManager.id + ", 5, 'project', " + membershipProjectId + ", " + actors[0].id + ", " + now + ")",
);
const membershipManagerSession = tokenFor(0x48);
statements.push(
  "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (" +
    membershipManager.id + ", X'" + membershipManagerSession.tokenHash + "', 0, " + (now + 3600000) + ", " + now + ")",
);
fs.writeFileSync(path.join(stateDir, "smoke-membership-manager.token"), membershipManagerSession.token);
const membershipProjectLeaderSession = tokenFor(0x53);
statements.push(
  "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (" +
    membershipProjectLeader.id + ", X'" + membershipProjectLeaderSession.tokenHash + "', 0, " + (now + 3600000) + ", " + now + ")",
);
fs.writeFileSync(path.join(stateDir, "smoke-membership-project-leader.token"), membershipProjectLeaderSession.token);
const membershipSupervisorSession = tokenFor(0x4d);
statements.push(
  "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (" +
    membershipDirectReport.id + ", X'" + membershipSupervisorSession.tokenHash + "', 0, " + (now + 3600000) + ", " + now + ")",
);
fs.writeFileSync(path.join(stateDir, "smoke-membership-supervisor.token"), membershipSupervisorSession.token);
const membershipLeaderSession = tokenFor(0x4e);
statements.push(
  "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (" +
    membershipLeader.id + ", X'" + membershipLeaderSession.tokenHash + "', 0, " + (now + 3600000) + ", " + now + ")",
);
fs.writeFileSync(path.join(stateDir, "smoke-membership-leader.token"), membershipLeaderSession.token);
const membershipLeafSession = tokenFor(0x4f);
statements.push(
  "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (" +
    membershipLeaf.id + ", X'" + membershipLeafSession.tokenHash + "', 0, " + (now + 3600000) + ", " + now + ")",
);
fs.writeFileSync(path.join(stateDir, "smoke-membership-leaf.token"), membershipLeafSession.token);
const membershipTargetSession = tokenFor(0x49);
statements.push(
  "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (" +
    membershipDirectReport.id + ", X'" + membershipTargetSession.tokenHash + "', 0, " + (now + 3600000) + ", " + now + ")"
);
fs.writeFileSync(path.join(stateDir, "smoke-membership-target.token"), membershipTargetSession.token);

const expired = tokenFor(0x43);
statements.push(
  "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (" +
    actors[1].id + ", X'" + expired.tokenHash + "', 0, 0, " + now + ")"
);
fs.writeFileSync(path.join(stateDir, "smoke-expired.token"), expired.token);
// Seed two real TaskEvent-triggered notifications for the authenticated browser UI.
const notificationFixtureId = 910000101;
const notificationFixtureAt = now + 100;
statements.push(
  "INSERT INTO teams (id, team_key, name, status, created_by, created_at, updated_at) VALUES (" +
    notificationFixtureId + ", 'notification-smoke-team', '通知浏览器测试团队', 'active', " +
    actors[0].id + ", " + notificationFixtureAt + ", " + notificationFixtureAt + ")",
  "INSERT INTO team_members (team_id, user_id, status, joined_at, joined_by) VALUES " +
    "(" + notificationFixtureId + ", " + actors[0].id + ", 'active', " + notificationFixtureAt + ", " + actors[0].id + "), " +
    "(" + notificationFixtureId + ", " + actors[1].id + ", 'active', " + notificationFixtureAt + ", " + actors[0].id + "), " +
    "(" + notificationFixtureId + ", " + browserMemberActor.id + ", 'active', " + notificationFixtureAt + ", " + actors[0].id + "), " +
    "(" + notificationFixtureId + ", " + membershipManager.id + ", 'active', " + notificationFixtureAt + ", " + actors[0].id + "), " +
    "(" + notificationFixtureId + ", " + membershipDirectReport.id + ", 'active', " + notificationFixtureAt + ", " + actors[0].id + "), " +
    "(" + notificationFixtureId + ", " + membershipLeader.id + ", 'active', " + notificationFixtureAt + ", " + actors[0].id + "), " +
    "(" + notificationFixtureId + ", " + membershipLeaf.id + ", 'active', " + notificationFixtureAt + ", " + actors[0].id + "), " +
    "(" + notificationFixtureId + ", " + membershipSupervisorGrantTarget.id + ", 'active', " + notificationFixtureAt + ", " + actors[0].id + "), " +
    "(" + notificationFixtureId + ", " + membershipLeaderGrantTarget.id + ", 'active', " + notificationFixtureAt + ", " + actors[0].id + ")",
  "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) VALUES " +
    "(" + browserMemberActor.id + ", 4, 'team', " + notificationFixtureId + ", " + actors[0].id + ", " + notificationFixtureAt + "), " +
    "(" + membershipManager.id + ", 7, 'team', " + notificationFixtureId + ", " + actors[0].id + ", " + notificationFixtureAt + "), " +
    "(" + membershipDirectReport.id + ", 8, 'team', " + notificationFixtureId + ", " + actors[0].id + ", " + notificationFixtureAt + "), " +
    "(" + membershipLeader.id + ", 3, 'team', " + notificationFixtureId + ", " + actors[0].id + ", " + notificationFixtureAt + "), " +
    "(" + membershipLeaf.id + ", 4, 'team', " + notificationFixtureId + ", " + actors[0].id + ", " + notificationFixtureAt + ")",
  "INSERT INTO tasks (id, task_no, title, description, team_id, creator_id, assignee_id, source, status, priority, progress, version, created_at, updated_at) VALUES (" +
    notificationFixtureId + ", 'NOTIFICATION-SMOKE-001', '通知浏览器验收任务', '仅用于本地站内通知 E2E。', " +
    notificationFixtureId + ", " + actors[0].id + ", " + actors[1].id + ", 'manager_assigned', 'blocked', 'normal', 25, 1, " +
    notificationFixtureAt + ", " + notificationFixtureAt + ")",
  "INSERT INTO task_events (id, task_id, actor_id, event_type, field_name, old_value, new_value, reason, created_at) VALUES " +
    "(" + notificationFixtureId + ", " + notificationFixtureId + ", " + actors[1].id + ", 'task.progress_updated', 'progress', '0', '25', '通知浏览器测试进度', " + (notificationFixtureAt + 1) + "), " +
    "(" + (notificationFixtureId + 1) + ", " + notificationFixtureId + ", " + actors[1].id + ", 'task.blocked', 'status', 'in_progress', 'blocked', '通知浏览器测试阻塞', " + (notificationFixtureAt + 2) + ")",
);
// 任务生命周期浏览器 E2E 使用独立成员，避免污染本人进展记录页面的专用 fixture。
const taskLifecycleActor = {
  id: 940000008,
  username: "smoke-task-lifecycle-member",
};
statements.push(
  "INSERT INTO users (id, username, username_normalized, display_name, password_hash, status, force_password_reset, manager_id, auth_version, created_at, updated_at) VALUES (" +
    taskLifecycleActor.id + ", '" + taskLifecycleActor.username + "', '" + taskLifecycleActor.username +
    "', '任务生命周期浏览器验收成员', 'local-smoke-only-not-a-password-hash', 'active', 0, " +
    membershipManager.id + ", 0, " + notificationFixtureAt + ", " + notificationFixtureAt + ")",
  "INSERT INTO team_members (team_id, user_id, status, joined_at, joined_by) VALUES (" +
    notificationFixtureId + ", " + taskLifecycleActor.id + ", 'active', " + notificationFixtureAt + ", " + actors[0].id + ")",
  "INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at) VALUES " +
    "(" + taskLifecycleActor.id + ", 2, 'global', NULL, " + actors[0].id + ", " + (notificationFixtureAt + 3) + "), " +
    "(" + taskLifecycleActor.id + ", 4, 'team', " + notificationFixtureId + ", " + actors[0].id + ", " + (notificationFixtureAt + 3) + ")",
);
const taskLifecycleSession = tokenFor(0x4c);
statements.push(
  "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (" +
    taskLifecycleActor.id + ", X'" + taskLifecycleSession.tokenHash + "', 0, " +
    (now + 3600000) + ", " + now + ")",
);
fs.writeFileSync(path.join(stateDir, "smoke-task-lifecycle-member.token"), taskLifecycleSession.token);
fs.writeFileSync(path.join(stateDir, "session-fixtures.sql"), statements.join(";\n") + ";\n");
NODE
npx wrangler d1 execute DB --local --persist-to "$state_dir" --file "$state_dir/session-fixtures.sql" --yes

# 为本轮本地 HTTP 安全测试生成独立、短期、不可用于生产的 Secret；只写入临时目录。
node --input-type=commonjs - "$auth_smoke_secrets_file" "$auth_smoke_env_file" "$auth_rate_limit_missing_env_file" "$auth_rate_limit_short_env_file" <<'NODE'
const crypto = require("node:crypto");
const fs = require("node:fs");
const [secretsPath, envPath, missingEnvPath, shortEnvPath] = process.argv.slice(2);
for (const [name, value] of Object.entries({ secretsPath, envPath, missingEnvPath, shortEnvPath })) {
  if (!value) throw new Error(`Missing temporary file path: ${name}`);
}
const secrets = {
  bootstrap: crypto.randomBytes(32).toString("hex"),
  rate_limit: crypto.randomBytes(32).toString("hex"),
};
if (secrets.bootstrap === secrets.rate_limit) {
  throw new Error("Independent local smoke secrets unexpectedly matched.");
}
fs.writeFileSync(secretsPath, JSON.stringify(secrets), { mode: 0o600 });
fs.writeFileSync(
  envPath,
  `AUTH_BOOTSTRAP_TOKEN="${secrets.bootstrap}"\nAUTH_RATE_LIMIT_HMAC_KEY="${secrets.rate_limit}"\n`,
  { mode: 0o600 },
);
const bootstrapOnly = `AUTH_BOOTSTRAP_TOKEN="${secrets.bootstrap}"\n`;
fs.writeFileSync(missingEnvPath, bootstrapOnly, { mode: 0o600 });
fs.writeFileSync(
  shortEnvPath,
  bootstrapOnly + 'AUTH_RATE_LIMIT_HMAC_KEY="short"\n',
  { mode: 0o600 },
);
NODE
chmod 600 "$auth_smoke_secrets_file" "$auth_smoke_env_file" \
  "$auth_rate_limit_missing_env_file" "$auth_rate_limit_short_env_file"

setsid npx wrangler dev \
  --local \
  --ip 127.0.0.1 \
  --port "$port" \
  --persist-to "$state_dir" \
  --env-file "$auth_smoke_env_file" \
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
grep -Fq 'id="logout-button"' "$home_file"

# 默认 Worker 必须完全不包含仅供隔离故障注入使用的 Session 测试路由。
default_session_test_status="$(curl --silent --output "$state_dir/default-session-test-route.json" --write-out "%{http_code}" \
  --request POST --header "Origin: $base_url" --header "Content-Type: application/json" \
  --data '{"user_id":910000001,"expected_auth_version":0}' "$base_url/__test/session-issue")"
if [[ "$default_session_test_status" != "404" ]]; then
  echo "The default Worker build must not expose the poc-session-tests route; received $default_session_test_status." >&2
  cat "$state_dir/default-session-test-route.json" >&2
  exit 1
fi

default_kdf_test_status="$(curl --silent --output "$state_dir/default-kdf-test-route.json" --write-out "%{http_code}" \
  "$base_url/__test/kdf-candidate")"
if [[ "$default_kdf_test_status" != "404" ]]; then
  echo "The default Worker build must not expose the poc-kdf-tests route; received $default_kdf_test_status." >&2
  cat "$state_dir/default-kdf-test-route.json" >&2
  exit 1
fi

default_password_change_test_status="$(curl --silent --output "$state_dir/default-password-change-test-route.json" --write-out "%{http_code}" \
  --request POST --header "Origin: $base_url" --header "Content-Type: application/json" \
  --data '{"user_id":910002003,"session_id":910002031,"current_password":"poc-current-password","new_password":"poc-new-password"}' \
  "$base_url/__test/password-change")"
if [[ "$default_password_change_test_status" != "404" ]]; then
  echo "The default Worker build must not expose the poc-password-change-tests route; received $default_password_change_test_status." >&2
  cat "$state_dir/default-password-change-test-route.json" >&2
  exit 1
fi

# Bootstrap HMAC、Origin/CSRF 与登录限流 HTTP 端到端回归。所有身份和 Secret 都是本次运行生成的合成值。
node "$(dirname "$0")/auth-http-security-smoke.mjs" "$base_url" "$auth_smoke_secrets_file" \
  "$state_dir/smoke-admin.token" "$state_dir/smoke-member.token"
npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT COUNT(*) AS account_count FROM users WHERE username_normalized = 'originless-account-create-smoke'" \
  --json > "$state_dir/originless-account-create-snapshot.json"
node --input-type=commonjs - "$state_dir/originless-account-create-snapshot.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const batches = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const rows = batches.flatMap((batch) => batch.results ?? []);
assert.equal(rows[0]?.account_count, 0,
  "无 Origin 请求必须经过 Session/RBAC/KDF Gate，但不能留下半成品账号");
NODE

npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT dimension, COUNT(*) AS bucket_count, MIN(attempt_count) AS min_attempts, MAX(attempt_count) AS max_attempts FROM auth_login_rate_limits GROUP BY dimension ORDER BY dimension" \
  --json > "$state_dir/auth-rate-limit-http-buckets.json"
node --input-type=commonjs - "$state_dir/auth-rate-limit-http-buckets.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const batches = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const rows = batches.flatMap((batch) => batch.results ?? []);
const source = rows.find((row) => row.dimension === "source");
const accounts = rows.find((row) => row.dimension === "account");
assert.equal(source?.bucket_count, 1,
  "不同 X-Forwarded-For 值必须仍归入同一个可信 CF-Connecting-IP 来源桶");
assert.equal(source?.min_attempts, 2);
assert.equal(source?.max_attempts, 2);
assert.equal(accounts?.bucket_count, 2,
  "不同规范化账号必须使用独立账号限流桶");
assert.equal(accounts?.min_attempts, 1);
assert.equal(accounts?.max_attempts, 1);
NODE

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
  '/api/analytics/personal/time.csv?days=30&granularity=day' \
  '/api/teams/1/analytics/time.csv?days=30&granularity=day' \
  '/api/projects/1/analytics/time.csv?days=30&granularity=day' \
  /api/teams/1/analytics/time?days=30 \
  /api/projects/1/analytics/time?days=30 \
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
POST|/api/tasks/edit|{"task_id":1,"expected_version":1,"title":"smoke","description":null,"assignee_id":2,"priority":"normal","start_date":null,"due_date":null,"estimate_minutes":30}
POST|/api/tasks/collaborators/query|{"task_id":1}
POST|/api/tasks/collaborators/add|{"task_id":1,"user_id":2,"role":"observer"}
POST|/api/tasks/collaborators/remove|{"task_id":1,"user_id":2}
POST|/api/tasks/events/query|{"task_id":1}
POST|/api/tasks/updates/query|{"task_id":1}
POST|/api/work-logs/query|{"before_id":null,"limit":50}
POST|/api/admin/users/910000002/disable|{}
POST|/api/admin/users/910000002/enable|{}
PATCH|/api/admin/users/940000004|{"display_name":"unauthenticated"}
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
curl --silent --show-error --fail "$base_url/work-logs" -o "$state_dir/work-logs.html"
curl --silent --show-error --fail "$base_url/teams" -o "$state_dir/teams.html"
curl --silent --show-error --fail "$base_url/projects" -o "$state_dir/projects.html"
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
grep -Fq 'id="work-logs"' "$state_dir/work-logs.html"
grep -Fq 'id="work-logs-list"' "$state_dir/work-logs.html"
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

# 登出是幂等操作：没有有效 Session 时仍清理浏览器 Cookie 并返回成功。
anonymous_logout_status="$(curl --silent --output "$state_dir/anonymous-logout.json" --write-out "%{http_code}" \
  --request POST \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/auth/logout")"
if [[ "$anonymous_logout_status" != "200" ]]; then
  echo "Expected anonymous logout to be idempotent and return 200, received $anonymous_logout_status." >&2
  cat "$state_dir/anonymous-logout.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/anonymous-logout.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.equal(body.error, null);
NODE

# 使用正式 Topcoat 0.9 Cookie（__Host-session）验证本地 D1 Session、身份解析和 RBAC。
admin_session_token="$(cat "$state_dir/smoke-admin.token")"
member_session_token="$(cat "$state_dir/smoke-member.token")"
expired_session_token="$(cat "$state_dir/smoke-expired.token")"

admin_session_status="$(curl --silent --output "$state_dir/admin-session.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$admin_session_token" \
  "$base_url/api/auth/session")"
if [[ "$admin_session_status" != "200" ]]; then
  echo "Expected a valid local admin Session to return 200, received $admin_session_status." >&2
  cat "$state_dir/admin-session.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/admin-session.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.equal(body.user.id, 910000001);
assert.equal(body.user.username, "smoke-admin");
assert.equal(body.user.status, "active");
assert.equal(body.next_action, "continue");
assert.equal(body.user.force_password_reset, false);
assert.equal(Object.hasOwn(body.user, "password_hash"), false);
assert.equal(Object.hasOwn(body, "token"), false);
assert.equal(Object.hasOwn(body, "token_hash"), false);
NODE

# 生产 KDF Gate 未获批准时，管理员和团队经理的账号创建必须 fail closed，
# 且不能创建 users / membership / role / audit 任何部分记录。
membership_manager_session_token="$(cat "$state_dir/smoke-membership-manager.token")"
assert_account_creation_kdf_fail_closed() {
  local label="$1"
  local endpoint="$2"
  local session_token="$3"
  local username="$4"
  local payload="$5"
  local status
  status="$(curl --silent --output "$state_dir/$label.json" --dump-header "$state_dir/$label.headers" --write-out "%{http_code}" \
    --request POST \
    --header "Cookie: __Host-session=$session_token" \
    --header "Origin: $base_url" \
    --header "Sec-Fetch-Site: same-origin" \
    --header "Content-Type: application/json" \
    --data "$payload" \
    "$base_url$endpoint")"
  if [[ "$status" != "503" ]]; then
    echo "Expected $label to fail closed with HTTP 503 before credential issuance, received $status." >&2
    cat "$state_dir/$label.json" >&2
    exit 1
  fi
  if grep -qi '^set-cookie:' "$state_dir/$label.headers"; then
    echo "$label must not issue a Session Cookie when the KDF is unavailable." >&2
    cat "$state_dir/$label.headers" >&2
    exit 1
  fi
  node --input-type=commonjs - "$state_dir/$label.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.deepEqual(body, {
  ok: false,
  error: "password_kdf_unavailable",
  user_id: null,
  username: null,
  display_name: null,
  manager_id: null,
  team_id: null,
  role: null,
  initial_password: null,
}, "KDF fail-closed response must not disclose or partially issue account credentials");
NODE
  local created_count
  created_count="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
    --command "SELECT COUNT(*) AS created_count FROM users WHERE username = '$username'" --json | \
    node -e '
      let input = "";
      process.stdin.on("data", (chunk) => input += chunk);
      process.stdin.on("end", () => {
        const parsed = JSON.parse(input);
        const batches = Array.isArray(parsed) ? parsed : [parsed];
        const rows = batches.flatMap((batch) => batch.results ?? []);
        process.stdout.write(String(rows[0]?.created_count ?? "missing"));
      });
    ')"
  if [[ "$created_count" != "0" ]]; then
    echo "$label must not persist an account before KDF credential issuance; count=$created_count." >&2
    exit 1
  fi
}
assert_account_creation_kdf_fail_closed \
  "admin-account-create-kdf-gate" \
  "/api/admin/users" \
  "$admin_session_token" \
  "smoke-kdf-gate-admin-create" \
  '{"username":"smoke-kdf-gate-admin-create","display_name":"KDF 门禁管理员创建测试","email":null,"team_id":null,"requested_manager_id":null,"role":"member"}'
assert_account_creation_kdf_fail_closed \
  "manager-account-create-kdf-gate" \
  "/api/manager/users" \
  "$membership_manager_session_token" \
  "smoke-kdf-gate-manager-create" \
  '{"username":"smoke-kdf-gate-manager-create","display_name":"KDF 门禁团队经理创建测试","email":null,"team_id":910000201,"requested_manager_id":null,"role":"team_supervisor"}'

capture_password_state() {
  local user_id="$1"
  local now_ms
  now_ms="$(date +%s%3N)"
  npx wrangler d1 execute DB --local --persist-to "$state_dir" \
    --command "SELECT json_object('status', status, 'force_password_reset', force_password_reset, 'auth_version', auth_version, 'password_hash', password_hash, 'active_sessions', (SELECT COUNT(*) FROM sessions WHERE user_id = users.id AND revoked_at IS NULL AND expires_at > $now_ms), 'credential_audits', (SELECT COUNT(*) FROM audit_logs WHERE target_type = 'user' AND target_id = users.id AND action IN ('password.reset', 'password.changed'))) AS snapshot FROM users WHERE id = $user_id" --json | \
    node -e '
      let input = "";
      process.stdin.on("data", (chunk) => input += chunk);
      process.stdin.on("end", () => {
        const parsed = JSON.parse(input);
        const batches = Array.isArray(parsed) ? parsed : [parsed];
        const rows = batches.flatMap((batch) => batch.results ?? []);
        process.stdout.write(String(rows[0]?.snapshot ?? "missing"));
      });
    '
}

assert_single_no_store_header() {
  local headers_file="$1"
  local label="$2"
  if ! awk 'tolower($1) == "cache-control:" {
    count++
    value = $2
    sub(/\r$/, "", value)
    if (tolower(value) == "no-store") matches++
  } END { exit !(count == 1 && matches == 1) }' "$headers_file"; then
    echo "$label must return exactly one Cache-Control: no-store header." >&2
    cat "$headers_file" >&2
    exit 1
  fi
}

# 管理员密码重置：KDF 不可用时不能改写 hash/auth_version、撤销 Session 或写审计。
reset_state_before="$(capture_password_state 910000002)"
reset_status="$(curl --silent --output "$state_dir/password-reset-kdf-gate.json" --dump-header "$state_dir/password-reset-kdf-gate.headers" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/admin/users/910000002/reset-password")"
if [[ "$reset_status" != "503" ]] || grep -qi '^set-cookie:' "$state_dir/password-reset-kdf-gate.headers"; then
  echo "Expected administrator password reset to fail closed without issuing a Cookie, received HTTP $reset_status." >&2
  cat "$state_dir/password-reset-kdf-gate.json" >&2
  exit 1
fi
assert_single_no_store_header "$state_dir/password-reset-kdf-gate.headers" "管理员密码重置 KDF Gate 响应"
node --input-type=commonjs - "$state_dir/password-reset-kdf-gate.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.deepEqual(body, {
  ok: false,
  error: "password_kdf_unavailable",
  user_id: 910000002,
  initial_password: null,
});
NODE
reset_state_after="$(capture_password_state 910000002)"
if [[ "$reset_state_before" != "$reset_state_after" ]]; then
  echo "KDF-gated administrator password reset must not mutate credentials, auth_version, sessions or audit." >&2
  exit 1
fi

admin_directory_status="$(curl --silent --output "$state_dir/admin-directory.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$admin_session_token" \
  "$base_url/api/admin/users?limit=100")"
if [[ "$admin_directory_status" != "200" ]]; then
  echo "Expected an authorized admin directory request to return 200, received $admin_directory_status." >&2
  cat "$state_dir/admin-directory.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/admin-directory.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.ok(body.users.some((user) => user.username === "smoke-admin"));
assert.ok(body.users.some((user) => user.username === "smoke-member"));
for (const user of body.users) {
  assert.deepEqual(
    Object.keys(user).sort(),
    ["created_at", "display_name", "id", "manager_id", "status", "username"].sort(),
  );
}
NODE

active_directory_status="$(curl --silent --output "$state_dir/active-admin-directory.json" --write-out "%{http_code}" --header "Cookie: __Host-session=$admin_session_token" "$base_url/api/admin/users?status=active&limit=100")"
if [[ "$active_directory_status" != "200" ]]; then
  echo "Expected an active-user directory request to return 200, received $active_directory_status." >&2
  cat "$state_dir/active-admin-directory.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/active-admin-directory.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
const manager = body.users.find((user) => user.id === 930000005);
assert.ok(manager, "active manager candidate 930000005 must be present in the filtered admin directory");
assert.equal(manager.status, "active");
NODE

member_session_status="$(curl --silent --output "$state_dir/member-session.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$member_session_token" \
  "$base_url/api/auth/session")"
if [[ "$member_session_status" != "200" ]]; then
  echo "Expected a valid local member Session to return 200, received $member_session_status." >&2
  cat "$state_dir/member-session.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/member-session.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.equal(body.user.id, 910000002);
assert.equal(body.user.username, "smoke-member");
NODE

# 在请求前验证合成成员的身份、团队成员关系和 task:create Scope 授权，避免夹具错误伪装成 API 回归。
npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT json_object('actor_active', EXISTS(SELECT 1 FROM users WHERE id = 940000004 AND status = 'active'), 'team_active', EXISTS(SELECT 1 FROM teams WHERE id = 910000101 AND status = 'active'), 'team_member', EXISTS(SELECT 1 FROM team_members WHERE team_id = 910000101 AND user_id = 940000004 AND status = 'active'), 'task_create_grant', EXISTS(SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id = ur.role_id JOIN permissions p ON p.id = rp.permission_id WHERE ur.user_id = 940000004 AND ur.scope_type = 'team' AND ur.scope_id = 910000101 AND ur.revoked_at IS NULL AND p.permission_key = 'task:create')) AS fixture" --json > "$state_dir/task-create-fixture.json"
node --input-type=commonjs - "$state_dir/task-create-fixture.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const batches = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const rows = (Array.isArray(batches) ? batches : [batches]).flatMap((batch) => batch.results ?? []);
const fixture = JSON.parse(rows[0]?.fixture ?? "null");
assert.deepEqual(fixture, {
  actor_active: 1,
  team_active: 1,
  team_member: 1,
  task_create_grant: 1,
}, "self-create E2E fixture must provide an active team member with task:create");
NODE
# 真实验证任务创建 API 的员工自主创建、管理员分配和 RBAC 拒绝路径。
browser_member_session_token="$(cat "$state_dir/smoke-browser-member.token")"
self_task_title="smoke-self-created-task"
self_task_status="$(curl --silent --output "$state_dir/self-task-created.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$browser_member_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data '{"team_id":910000101,"project_id":null,"assignee_id":null,"title":"smoke-self-created-task","description":"employee self-create E2E","priority":"normal","start_date":null,"due_date":null,"estimate_minutes":30}' \
  "$base_url/api/tasks")"
if [[ "$self_task_status" != "201" ]]; then
  echo "Expected an authorized team member to self-create a task, received $self_task_status." >&2
  cat "$state_dir/self-task-created.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/self-task-created.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.equal(body.error, null);
assert.equal(body.task.source, "self_created");
assert.equal(body.task.creator_id, 940000004);
assert.equal(body.task.assignee_id, 940000004);
assert.equal(body.task.status, "todo");
assert.match(body.task.task_no, /^TW-[1-9][0-9]*$/);
NODE

# 普通成员即使把 assignee_id 设为自己，也不能伪装成主管分配。
member_assignment_status="$(curl --silent --output "$state_dir/member-assignment-denied.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$browser_member_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data '{"team_id":910000101,"project_id":null,"assignee_id":940000004,"title":"smoke-forbidden-assignment","description":null,"priority":"normal","start_date":null,"due_date":null,"estimate_minutes":30}' \
  "$base_url/api/tasks")"
if [[ "$member_assignment_status" != "403" ]]; then
  echo "Expected a regular member to be denied manager assignment, received $member_assignment_status." >&2
  cat "$state_dir/member-assignment-denied.json"
  exit 1
fi

# 系统管理员为团队有效成员分配任务，必须原子写入 task.created、task_assigned 通知和审计。
assigned_task_status="$(curl --silent --output "$state_dir/assigned-task-created.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data '{"team_id":910000101,"project_id":null,"assignee_id":940000004,"title":"smoke-manager-assigned-task","description":"manager assignment E2E","priority":"high","start_date":null,"due_date":null,"estimate_minutes":60}' \
  "$base_url/api/tasks")"
if [[ "$assigned_task_status" != "201" ]]; then
  echo "Expected system admin assignment to an active team member to succeed, received $assigned_task_status." >&2
  cat "$state_dir/assigned-task-created.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/assigned-task-created.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.equal(body.task.source, "manager_assigned");
assert.equal(body.task.creator_id, 910000001);
assert.equal(body.task.assignee_id, 940000004);
NODE


assigned_task_id="$(node -e 'const fs=require("node:fs");process.stdout.write(String(JSON.parse(fs.readFileSync(process.argv[1],"utf8")).task.id))' "$state_dir/assigned-task-created.json")"

# 普通成员不得编辑团队任务字段，即使不改变负责人也不能越权修改。
cat > "$state_dir/member-task-edit.json" <<JSON
{"task_id":${assigned_task_id},"expected_version":1,"title":"forbidden edit","description":null,"assignee_id":940000004,"priority":"high","start_date":null,"due_date":null,"estimate_minutes":60}
JSON
member_edit_status="$(curl --silent --output "$state_dir/member-task-edit-denied.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$browser_member_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data-binary @"$state_dir/member-task-edit.json" \
  "$base_url/api/tasks/edit")"
if [[ "$member_edit_status" != "403" ]]; then
  echo "Expected a regular member to be denied task field editing, received $member_edit_status." >&2
  cat "$state_dir/member-task-edit-denied.json"
  exit 1
fi

# 系统管理员编辑字段；更新和审计在同一 D1 Batch 中提交，版本递增。
cat > "$state_dir/admin-task-edit.json" <<JSON
{"task_id":${assigned_task_id},"expected_version":1,"title":"smoke-manager-assigned-task-edited","description":"updated by admin","assignee_id":940000004,"priority":"urgent","start_date":null,"due_date":null,"estimate_minutes":45}
JSON
admin_edit_status="$(curl --silent --output "$state_dir/admin-task-edited.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data-binary @"$state_dir/admin-task-edit.json" \
  "$base_url/api/tasks/edit")"
if [[ "$admin_edit_status" != "200" ]]; then
  echo "Expected admin task field editing to succeed, received $admin_edit_status." >&2
  cat "$state_dir/admin-task-edited.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/admin-task-edited.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.equal(body.task.version, 2);
NODE

# 旧版本写入必须返回 409，不能覆盖管理员刚才的修改。
cat > "$state_dir/stale-task-edit.json" <<JSON
{"task_id":${assigned_task_id},"expected_version":1,"title":"stale overwrite","description":null,"assignee_id":940000004,"priority":"low","start_date":null,"due_date":null,"estimate_minutes":30}
JSON
stale_edit_status="$(curl --silent --output "$state_dir/stale-task-edit-response.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data-binary @"$state_dir/stale-task-edit.json" \
  "$base_url/api/tasks/edit")"
if [[ "$stale_edit_status" != "409" ]]; then
  echo "Expected stale task edit to be rejected with 409, received $stale_edit_status." >&2
  cat "$state_dir/stale-task-edit-response.json"
  exit 1
fi


# 普通成员不能查看或修改任务协作者。
member_collaborator_query_status="$(curl --silent --output "$state_dir/member-collaborators-denied.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$browser_member_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data "{\"task_id\":${assigned_task_id}}" \
  "$base_url/api/tasks/collaborators/query")"
if [[ "$member_collaborator_query_status" != "403" ]]; then
  echo "Expected a regular member to be denied collaborator management, received $member_collaborator_query_status." >&2
  cat "$state_dir/member-collaborators-denied.json"
  exit 1
fi

member_collaborator_add_status="$(curl --silent --output "$state_dir/member-collaborator-add-denied.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$browser_member_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data "{\"task_id\":${assigned_task_id},\"user_id\":910000002,\"role\":\"observer\"}" \
  "$base_url/api/tasks/collaborators/add")"
if [[ "$member_collaborator_add_status" != "403" ]]; then
  echo "Expected a regular member to be denied collaborator creation, received $member_collaborator_add_status." >&2
  cat "$state_dir/member-collaborator-add-denied.json"
  exit 1
fi

# 管理员添加观察者、调整为协作者、查询并移除；每次真实变更均有审计。
collaborator_add_status="$(curl --silent --output "$state_dir/collaborator-added.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data "{\"task_id\":${assigned_task_id},\"user_id\":910000002,\"role\":\"observer\"}" \
  "$base_url/api/tasks/collaborators/add")"
if [[ "$collaborator_add_status" != "200" ]]; then
  echo "Expected administrator to add an eligible observer, received $collaborator_add_status." >&2
  cat "$state_dir/collaborator-added.json"
  exit 1
fi

collaborator_observer_query_status="$(curl --silent --output "$state_dir/collaborators-observer.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Content-Type: application/json" \
  --data "{\"task_id\":${assigned_task_id}}" \
  "$base_url/api/tasks/collaborators/query")"
if [[ "$collaborator_observer_query_status" != "200" ]]; then
  echo "Expected administrator collaborator query to succeed, received $collaborator_observer_query_status." >&2
  cat "$state_dir/collaborators-observer.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/collaborators-observer.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.equal(body.collaborators.length, 1);
assert.equal(body.collaborators[0].user_id, 910000002);
assert.equal(body.collaborators[0].role, "observer");
NODE

# 观察者可读取授权任务，但不能提交进度或改变状态。
observer_task_detail_status="$(curl --silent --output "$state_dir/observer-task-detail.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$member_session_token" \
  "$base_url/api/tasks/${assigned_task_id}")"
if [[ "$observer_task_detail_status" != "200" ]]; then
  echo "Expected an eligible observer to read the task detail, received $observer_task_detail_status." >&2
  cat "$state_dir/observer-task-detail.json"
  exit 1
fi

node --input-type=commonjs - "$state_dir/observer-task-detail.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.task.collaboration_role, "observer", "详情 API 必须返回观察者角色");
NODE
node "$(dirname "$0")/task-collaboration-ui-smoke.mjs" "http://localhost:${port}" "$member_session_token" "$assigned_task_id" observer

observer_progress_status="$(curl --silent --output "$state_dir/observer-progress-denied.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$member_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data "{\"task_id\":${assigned_task_id},\"expected_version\":2,\"progress\":56,\"content\":\"观察者越权更新测试\"}" \
  "$base_url/api/tasks/progress")"
if [[ "$observer_progress_status" != "403" ]]; then
  echo "Expected an observer to be denied progress updates, received $observer_progress_status." >&2
  cat "$state_dir/observer-progress-denied.json"
  exit 1
fi

observer_status_change_status="$(curl --silent --output "$state_dir/observer-status-denied.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$member_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data "{\"task_id\":${assigned_task_id},\"expected_version\":2,\"target_status\":\"blocked\"}" \
  "$base_url/api/tasks/status")"
if [[ "$observer_status_change_status" != "403" ]]; then
  echo "Expected an observer to be denied status changes, received $observer_status_change_status." >&2
  cat "$state_dir/observer-status-denied.json"
  exit 1
fi

observer_edit_status="$(curl --silent --output "$state_dir/observer-edit-denied.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$member_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data "{\"task_id\":${assigned_task_id},\"expected_version\":2,\"title\":\"观察者越权编辑\",\"description\":null,\"assignee_id\":940000004,\"priority\":\"urgent\",\"start_date\":null,\"due_date\":null,\"estimate_minutes\":null}" \
  "$base_url/api/tasks/edit")"
if [[ "$observer_edit_status" != "403" ]]; then
  echo "Expected an observer to be denied task edits, received $observer_edit_status." >&2
  cat "$state_dir/observer-edit-denied.json"
  exit 1
fi

collaborator_role_status="$(curl --silent --output "$state_dir/collaborator-role-updated.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data "{\"task_id\":${assigned_task_id},\"user_id\":910000002,\"role\":\"collaborator\"}" \
  "$base_url/api/tasks/collaborators/add")"
if [[ "$collaborator_role_status" != "200" ]]; then
  echo "Expected administrator to update collaborator role, received $collaborator_role_status." >&2
  cat "$state_dir/collaborator-role-updated.json"
  exit 1
fi

collaborator_task_detail_status="$(curl --silent --output "$state_dir/collaborator-task-detail.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$member_session_token" \
  "$base_url/api/tasks/$assigned_task_id")"
if [[ "$collaborator_task_detail_status" != "200" ]]; then
  echo "Expected an eligible collaborator to read the task detail, received $collaborator_task_detail_status." >&2
  cat "$state_dir/collaborator-task-detail.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/collaborator-task-detail.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.task.collaboration_role, "collaborator", "详情 API 必须返回协作者角色");
NODE
node "$(dirname "$0")/task-collaboration-ui-smoke.mjs" "http://localhost:${port}" "$member_session_token" "$assigned_task_id" collaborator

collaborator_edit_status="$(curl --silent --output "$state_dir/collaborator-edit-denied.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$member_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data "{\"task_id\":${assigned_task_id},\"expected_version\":2,\"title\":\"协作者越权编辑\",\"description\":null,\"assignee_id\":940000004,\"priority\":\"urgent\",\"start_date\":null,\"due_date\":null,\"estimate_minutes\":null}" \
  "$base_url/api/tasks/edit")"
if [[ "$collaborator_edit_status" != "403" ]]; then
  echo "Expected a collaborator to be denied task edits, received $collaborator_edit_status." >&2
  cat "$state_dir/collaborator-edit-denied.json"
  exit 1
fi

# 将观察者升级为协作者后，允许开始任务、提交进展并执行普通状态流转。
collaborator_start_status="$(curl --silent --output "$state_dir/collaborator-start.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$member_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data "{\"task_id\":${assigned_task_id},\"expected_version\":2,\"target_status\":\"in_progress\"}" \
  "$base_url/api/tasks/status")"
if [[ "$collaborator_start_status" != "200" ]]; then
  echo "Expected an active collaborator to start the task, received $collaborator_start_status." >&2
  cat "$state_dir/collaborator-start.json"
  exit 1
fi

collaborator_progress_status="$(curl --silent --output "$state_dir/collaborator-progress.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$member_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data "{\"task_id\":${assigned_task_id},\"expected_version\":3,\"progress\":56,\"content\":\"协作者进展更新验收\"}" \
  "$base_url/api/tasks/progress")"
if [[ "$collaborator_progress_status" != "200" ]]; then
  echo "Expected an active collaborator to submit progress, received $collaborator_progress_status." >&2
  cat "$state_dir/collaborator-progress.json"
  exit 1
fi

collaborator_status_change_status="$(curl --silent --output "$state_dir/collaborator-status.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$member_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data "{\"task_id\":${assigned_task_id},\"expected_version\":4,\"target_status\":\"blocked\"}" \
  "$base_url/api/tasks/status")"
if [[ "$collaborator_status_change_status" != "200" ]]; then
  echo "Expected an active collaborator to perform an ordinary status transition, received $collaborator_status_change_status." >&2
  cat "$state_dir/collaborator-status.json"
  exit 1
fi

# 协作者即使绕过 UI 直接构造请求，也不能取消任务或提交验收。
for forbidden_status in cancelled review; do
  forbidden_status_code="$(curl --silent --output "$state_dir/collaborator-forbidden-$forbidden_status.json" --write-out "%{http_code}" \
    --request POST \
    --header "Cookie: __Host-session=$member_session_token" \
    --header "Origin: $base_url" \
    --header "Sec-Fetch-Site: same-origin" \
    --header "Content-Type: application/json" \
    --data "{\"task_id\":${assigned_task_id},\"expected_version\":5,\"target_status\":\"$forbidden_status\"}" \
    "$base_url/api/tasks/status")"
  if [[ "$forbidden_status_code" != "403" ]]; then
    echo "Expected collaborator transition to $forbidden_status to be denied, received $forbidden_status_code." >&2
    cat "$state_dir/collaborator-forbidden-$forbidden_status.json"
    exit 1
  fi
done

collaborator_remove_status="$(curl --silent --output "$state_dir/collaborator-removed.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data "{\"task_id\":${assigned_task_id},\"user_id\":910000002}" \
  "$base_url/api/tasks/collaborators/remove")"
if [[ "$collaborator_remove_status" != "200" ]]; then
  echo "Expected administrator to remove collaborator, received $collaborator_remove_status." >&2
  cat "$state_dir/collaborator-removed.json"
  exit 1
fi

# 使用真实 Worker API 覆盖首次完成、终态重新打开、重复完成与解除阻塞事件。
self_task_id="$(node -e 'const fs=require("node:fs");process.stdout.write(String(JSON.parse(fs.readFileSync(process.argv[1],"utf8")).task.id))' "$state_dir/self-task-created.json")"
post_task_status() {
  local label="$1"
  local task_id="$2"
  local version="$3"
  local target="$4"
  local reason="${5:-}"
  local payload
  if [[ -n "$reason" ]]; then
    payload="$(node -e 'process.stdout.write(JSON.stringify({task_id:Number(process.argv[1]),expected_version:Number(process.argv[2]),target_status:process.argv[3],reason:process.argv[4]}))' "$task_id" "$version" "$target" "$reason")"
  else
    payload="$(node -e 'process.stdout.write(JSON.stringify({task_id:Number(process.argv[1]),expected_version:Number(process.argv[2]),target_status:process.argv[3]}))' "$task_id" "$version" "$target")"
  fi
  local status
  status="$(curl --silent --output "$state_dir/$label.json" --write-out "%{http_code}" \
    --request POST \
    --header "Cookie: __Host-session=$admin_session_token" \
    --header "Origin: $base_url" \
    --header "Sec-Fetch-Site: same-origin" \
    --header "Content-Type: application/json" \
    --data "$payload" \
    "$base_url/api/tasks/status")"
  if [[ "$status" != "200" ]]; then
    echo "Expected $label status transition to succeed, received $status." >&2
    cat "$state_dir/$label.json"
    exit 1
  fi
}

# 自主创建任务：todo -> in_progress -> done -> in_progress -> done。
post_task_status "event-smoke-start" "$self_task_id" 1 "in_progress"
self_progress_status="$(curl --silent --output "$state_dir/event-smoke-progress.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data "{\"task_id\":${self_task_id},\"expected_version\":2,\"progress\":100,\"content\":\"生命周期事件集成验收完成\"}" \
  "$base_url/api/tasks/progress")"
if [[ "$self_progress_status" != "200" ]]; then
  echo "Expected event smoke progress update to succeed, received $self_progress_status." >&2
  cat "$state_dir/event-smoke-progress.json"
  exit 1
fi
post_task_status "event-smoke-complete-first" "$self_task_id" 3 "done"
post_task_status "event-smoke-reopen" "$self_task_id" 4 "in_progress" "统计事件集成测试重新打开"
post_task_status "event-smoke-complete-again" "$self_task_id" 5 "done"

# 主管解除此前由协作者创建的阻塞，随后再次阻塞/解除，验证多段区间的事件顺序。
post_task_status "event-smoke-unblock" "$assigned_task_id" 5 "in_progress"
post_task_status "event-smoke-reblock" "$assigned_task_id" 6 "blocked"
post_task_status "event-smoke-reunblock" "$assigned_task_id" 7 "in_progress"

npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT
    (SELECT COUNT(*) FROM tasks WHERE title='smoke-self-created-task' AND source='self_created' AND creator_id=940000004 AND assignee_id=940000004 AND requires_review=0) AS self_task_count,
    (SELECT COUNT(*) FROM task_events e JOIN tasks t ON t.id=e.task_id WHERE t.title='smoke-self-created-task' AND e.event_type='task.created') AS self_event_count,
    (SELECT COUNT(*) FROM audit_logs a JOIN tasks t ON t.id=a.target_id WHERE t.title='smoke-self-created-task' AND a.action='task.created') AS self_audit_count,
    (SELECT COUNT(*) FROM notifications n JOIN tasks t ON t.id=n.task_id WHERE t.title='smoke-self-created-task') AS self_notification_count,
    (SELECT COUNT(*) FROM notifications n JOIN task_events e ON e.id=n.event_id JOIN tasks t ON t.id=e.task_id WHERE t.title='smoke-self-created-task' AND e.event_type='task.created') AS self_creation_notification_count,
    (SELECT COUNT(*) FROM tasks WHERE title='smoke-manager-assigned-task-edited' AND source='manager_assigned' AND creator_id=910000001 AND assignee_id=940000004 AND requires_review=1 AND priority='urgent' AND estimate_minutes=45) AS assigned_task_count,
    (SELECT COUNT(*) FROM task_events e JOIN tasks t ON t.id=e.task_id WHERE t.title='smoke-manager-assigned-task-edited' AND e.event_type='task.created') AS assigned_event_count,
    (SELECT COUNT(*) FROM audit_logs a JOIN tasks t ON t.id=a.target_id WHERE t.title='smoke-manager-assigned-task-edited' AND a.action='task.created') AS assigned_audit_count,
    (SELECT COUNT(*) FROM notifications n JOIN tasks t ON t.id=n.task_id WHERE t.title='smoke-manager-assigned-task-edited' AND n.recipient_id=940000004 AND n.notification_type='task_assigned') AS assigned_notification_count,
    (SELECT COUNT(*) FROM tasks WHERE title='smoke-manager-assigned-task-edited' AND version=8 AND progress=56 AND status='in_progress') AS edited_task_count,
    (SELECT COUNT(*) FROM audit_logs a JOIN tasks t ON t.id=a.target_id WHERE t.title='smoke-manager-assigned-task-edited' AND a.action='task.updated' AND json_extract(a.metadata_json, '$.fields') IS NOT NULL) AS edit_audit_count,
    (SELECT COUNT(*) FROM task_events WHERE task_id=${assigned_task_id} AND actor_id=910000002 AND event_type='task.progress_updated') AS collaborator_progress_event_count,
    (SELECT COUNT(*) FROM task_events WHERE task_id=${assigned_task_id} AND actor_id=910000002 AND event_type='task.blocked') AS collaborator_status_event_count,
    (SELECT COUNT(*) FROM task_events WHERE task_id=${self_task_id} AND event_type='task.completed_first') AS lifecycle_completed_first_count,
    (SELECT COUNT(*) FROM task_events WHERE task_id=${self_task_id} AND event_type='task.completed_again') AS lifecycle_completed_again_count,
    (SELECT COUNT(*) FROM task_events WHERE task_id=${self_task_id} AND event_type='task.reopened') AS lifecycle_reopened_count,
    (SELECT COUNT(*) FROM task_events WHERE task_id=${assigned_task_id} AND event_type='task.blocked') AS lifecycle_blocked_count,
    (SELECT COUNT(*) FROM task_events WHERE task_id=${assigned_task_id} AND event_type='task.unblocked') AS lifecycle_unblocked_count,
    (SELECT COUNT(*) FROM (
      SELECT event_type,
        LAG(event_type) OVER (ORDER BY created_at, id) AS previous_event_type
      FROM task_events
      WHERE task_id=${assigned_task_id}
        AND event_type IN ('task.blocked', 'task.unblocked')
    ) ordered_block_events
    WHERE event_type='task.unblocked' AND previous_event_type='task.blocked'
    ) AS lifecycle_blocked_unblocked_pair_count,
    (SELECT GROUP_CONCAT(event_type, ',') FROM (
      SELECT event_type FROM task_events
      WHERE task_id=${assigned_task_id}
        AND event_type IN ('task.blocked', 'task.unblocked')
      ORDER BY created_at, id
    )) AS lifecycle_blocked_event_sequence,
    (SELECT COUNT(*) FROM tasks WHERE id=${self_task_id} AND status='done' AND progress=100 AND version=6) AS lifecycle_final_task_count,
    (SELECT COUNT(*) FROM task_collaborators WHERE task_id = ${assigned_task_id}) AS collaborator_count,
    (SELECT COUNT(*) FROM audit_logs a WHERE a.target_type='task' AND a.target_id=${assigned_task_id} AND a.action='task.updated' AND json_extract(a.metadata_json, '$.operation') IN ('collaborator.add_or_role_updated','collaborator.removed')) AS collaborator_audit_count" \
  --json > "$state_dir/task-creation-d1.json"
node --input-type=commonjs - "$state_dir/task-creation-d1.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const parsed = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const batches = Array.isArray(parsed) ? parsed : [parsed];
const rows = batches.flatMap((batch) => batch.results ?? []);
assert.equal(rows.length, 1, "task creation D1 snapshot must return one aggregate row");
const row = rows[0];
const expected = {
  self_task_count: 1,
  self_event_count: 1,
  self_audit_count: 1,
  self_notification_count: 4,
  self_creation_notification_count: 0,
  assigned_task_count: 1,
  assigned_event_count: 1,
  assigned_audit_count: 1,
  assigned_notification_count: 1,
  edited_task_count: 1,
  edit_audit_count: 1,
  collaborator_progress_event_count: 1,
  collaborator_status_event_count: 1,
  lifecycle_completed_first_count: 1,
  lifecycle_completed_again_count: 1,
  lifecycle_reopened_count: 1,
  lifecycle_blocked_count: 2,
  lifecycle_unblocked_count: 2,
  lifecycle_blocked_unblocked_pair_count: 2,
  lifecycle_final_task_count: 1,
  collaborator_count: 0,
  collaborator_audit_count: 3,
};
for (const [key, value] of Object.entries(expected)) {
  assert.equal(Number(row[key]), value, key + " must preserve task/collaborator transaction semantics");
}
assert.equal(
  row.lifecycle_blocked_event_sequence,
  "task.blocked,task.unblocked,task.blocked,task.unblocked",
  "multiple real blocking intervals must be persisted in chronological order",
);
NODE
member_admin_directory_status="$(curl --silent --output "$state_dir/member-admin-directory.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$member_session_token" \
  "$base_url/api/admin/users?limit=10")"
if [[ "$member_admin_directory_status" != "403" ]]; then
  echo "Expected a regular member to be denied the global user directory, received $member_admin_directory_status." >&2
  cat "$state_dir/member-admin-directory.json"
  exit 1
fi

# pending / forced-password-reset Session can query its next action and log out,
# but it must not reach BusinessApi endpoints before the password-change flow.
pending_session_token="$(cat "$state_dir/smoke-pending.token")"
pending_session_status="$(curl --silent --output "$state_dir/pending-session.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$pending_session_token" \
  "$base_url/api/auth/session")"
if [[ "$pending_session_status" != "200" ]]; then
  echo "Expected pending Session query to return 200/change_password, received $pending_session_status." >&2
  cat "$state_dir/pending-session.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/pending-session.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.equal(body.user.id, 910000003);
assert.equal(body.user.username, "smoke-pending");
assert.equal(body.user.status, "pending");
assert.equal(body.user.force_password_reset, true);
assert.equal(body.next_action, "change_password");
assert.equal(Object.hasOwn(body, "token"), false);
assert.equal(Object.hasOwn(body, "token_hash"), false);
NODE

# pending 用户的 ChangePassword Session 允许进入改密路由，但 KDF 不可用时必须保持凭据和 Session 不变。
change_state_before="$(capture_password_state 910000003)"
change_status="$(curl --silent --output "$state_dir/password-change-kdf-gate.json" --dump-header "$state_dir/password-change-kdf-gate.headers" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$pending_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data '{"current_password":"synthetic-current-password","new_password":"synthetic-new-password"}' \
  "$base_url/api/auth/change-password")"
if [[ "$change_status" != "503" ]] || grep -qi '^set-cookie:' "$state_dir/password-change-kdf-gate.headers"; then
  echo "Expected pending password change to fail closed without issuing a Cookie, received HTTP $change_status." >&2
  cat "$state_dir/password-change-kdf-gate.json" >&2
  exit 1
fi
assert_single_no_store_header "$state_dir/password-change-kdf-gate.headers" "首次改密 KDF Gate 响应"
node --input-type=commonjs - "$state_dir/password-change-kdf-gate.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.deepEqual(body, {
  ok: false,
  error: "password_change_unavailable",
  next_action: null,
});
NODE
change_state_after="$(capture_password_state 910000003)"
if [[ "$change_state_before" != "$change_state_after" ]]; then
  echo "KDF-gated password change must not mutate credentials, auth_version, sessions or audit." >&2
  exit 1
fi

# Exercise the same password byte limits through the real HTTP handler.
# Valid-length requests reach the fail-closed KDF gate (503); invalid lengths stop at 400.
node --input-type=commonjs - "$state_dir" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const stateDir = process.argv[2];
const currentLimit = "界".repeat(341) + "a";
const currentOver = "界".repeat(341) + "ab";
const newLimit = "界".repeat(341) + "a";
const newOver = "界".repeat(341) + "ab";
const cases = [
  { name: "new-empty", current: "synthetic-current-password", next: "", status: 400, error: "new_password_policy_violation", bytes: 0 },
  { name: "new-11-bytes", current: "synthetic-current-password", next: "界".repeat(3) + "ab", status: 400, error: "new_password_policy_violation", bytes: 11 },
  { name: "new-12-bytes", current: "synthetic-current-password", next: "界".repeat(4), status: 503, error: "password_change_unavailable", bytes: 12 },
  { name: "new-1024-bytes", current: "synthetic-current-password", next: newLimit, status: 503, error: "password_change_unavailable", bytes: 1024 },
  { name: "new-1025-bytes", current: "synthetic-current-password", next: newOver, status: 400, error: "new_password_policy_violation", bytes: 1025 },
  { name: "current-empty", current: "", next: "界".repeat(4), status: 400, error: "invalid_password_request", bytes: 0 },
  { name: "current-1024-bytes", current: currentLimit, next: "界".repeat(4), status: 503, error: "password_change_unavailable", bytes: 1024 },
  { name: "current-1025-bytes", current: currentOver, next: "界".repeat(4), status: 400, error: "invalid_password_request", bytes: 1025 },
];
for (const item of cases) {
  if (item.name.startsWith("new-")) {
    assert.equal(Buffer.byteLength(item.next, "utf8"), item.bytes, item.name + " new-password byte count");
  }
  if (item.name.startsWith("current-")) {
    assert.equal(Buffer.byteLength(item.current, "utf8"), item.bytes, item.name + " current-password byte count");
  } else if (item.name === "current-empty") {
    assert.equal(Buffer.byteLength(item.current, "utf8"), 0);
  }
  fs.writeFileSync(
    path.join(stateDir, `password-boundary-${item.name}.json`),
    JSON.stringify({ current_password: item.current, new_password: item.next }),
    { mode: 0o600 },
  );
}
NODE

for case_name in new-empty new-11-bytes new-12-bytes new-1024-bytes new-1025-bytes current-empty current-1024-bytes current-1025-bytes; do
  case "$case_name" in
    new-empty) expected_status=400; expected_error=new_password_policy_violation ;;
    new-11-bytes) expected_status=400; expected_error=new_password_policy_violation ;;
    new-12-bytes) expected_status=503; expected_error=password_change_unavailable ;;
    new-1024-bytes) expected_status=503; expected_error=password_change_unavailable ;;
    new-1025-bytes) expected_status=400; expected_error=new_password_policy_violation ;;
    current-empty) expected_status=400; expected_error=invalid_password_request ;;
    current-1024-bytes) expected_status=503; expected_error=password_change_unavailable ;;
    current-1025-bytes) expected_status=400; expected_error=invalid_password_request ;;
    *) echo "Unknown password boundary case: $case_name" >&2; exit 1 ;;
  esac
  payload_file="$state_dir/password-boundary-$case_name.json"
  response_file="$state_dir/password-boundary-$case_name.response.json"
  headers_file="$state_dir/password-boundary-$case_name.headers"
  case_status="$(curl --silent --output "$response_file" --dump-header "$headers_file" --write-out "%{http_code}" \
    --request POST \
    --header "Cookie: __Host-session=$pending_session_token" \
    --header "Origin: $base_url" \
    --header "Sec-Fetch-Site: same-origin" \
    --header "Content-Type: application/json" \
    --data-binary "@$payload_file" \
    "$base_url/api/auth/change-password")"
  if [[ "$case_status" != "$expected_status" ]] || grep -qi '^set-cookie:' "$headers_file"; then
    echo "Password byte boundary $case_name expected HTTP $expected_status without Cookie, received $case_status." >&2
    cat "$response_file" >&2
    exit 1
  fi
  assert_single_no_store_header "$headers_file" "改密密码字节边界 $case_name"
  node --input-type=commonjs - "$response_file" "$expected_error" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, false);
assert.equal(body.error, process.argv[3]);
assert.equal(body.next_action, null);
assert.equal(JSON.stringify(body).includes("synthetic-current-password"), false);
assert.equal(JSON.stringify(body).includes("界"), false);
NODE
  boundary_state_after="$(capture_password_state 910000003)"
  if [[ "$change_state_before" != "$boundary_state_after" ]]; then
    echo "Password byte boundary $case_name must not mutate credentials, auth_version, sessions or audit." >&2
    exit 1
  fi
done

pending_business_status="$(curl --silent --output "$state_dir/pending-business.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$pending_session_token" \
  "$base_url/api/admin/users?limit=10")"
if [[ "$pending_business_status" != "401" ]]; then
  echo "Expected pending Session to be rejected by BusinessApi, received $pending_business_status." >&2
  cat "$state_dir/pending-business.json"
  exit 1
fi

pending_logout_status="$(curl --silent --output "$state_dir/pending-logout.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$pending_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/auth/logout")"
if [[ "$pending_logout_status" != "200" ]]; then
  echo "Expected pending Session logout to succeed, received $pending_logout_status." >&2
  cat "$state_dir/pending-logout.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/pending-logout.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.equal(body.error, null);
NODE

pending_after_logout_status="$(curl --silent --output "$state_dir/pending-after-logout.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$pending_session_token" \
  "$base_url/api/auth/session")"
if [[ "$pending_after_logout_status" != "401" ]]; then
  echo "Expected pending Session to be invalid after logout, received $pending_after_logout_status." >&2
  cat "$state_dir/pending-after-logout.json"
  exit 1
fi

# 最后一名 active system_admin 不得被禁用，保护系统恢复入口。
last_admin_disable_status="$(curl --silent --output "$state_dir/last-admin-disable.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/admin/users/910000001/disable")"
if [[ "$last_admin_disable_status" != "409" ]]; then
  echo "Expected disabling the last active system admin to return 409, received $last_admin_disable_status." >&2
  cat "$state_dir/last-admin-disable.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/last-admin-disable.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, false);
assert.equal(body.error, "last_system_admin");
NODE

# 普通成员不得执行系统级账号禁用/启用；管理员操作必须原子递增 auth_version、
# 写入不可变审计并撤销既有 Session。重新启用账号不会恢复历史 Session。
member_disable_status="$(curl --silent --output "$state_dir/member-disable.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$member_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/admin/users/910000001/disable")"
if [[ "$member_disable_status" != "403" ]]; then
  echo "Expected regular member account lifecycle operation to return 403, received $member_disable_status." >&2
  cat "$state_dir/member-disable.json"
  exit 1
fi

# 强制审计写入失败，验证状态更新 / auth_version / Session 撤销在 D1 Batch 中整体回滚。
cat > "$state_dir/smoke-abort-account-disabled-audit.sql" <<'SQL'
CREATE TRIGGER smoke_abort_account_disabled_audit
BEFORE INSERT ON audit_logs
WHEN NEW.action = 'account.disabled'
BEGIN
  SELECT RAISE(ABORT, 'smoke forced audit failure');
END;
SQL
npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --file "$state_dir/smoke-abort-account-disabled-audit.sql" --yes

rollback_disable_status="$(curl --silent --output "$state_dir/rollback-disable.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/admin/users/910000002/disable")"
if [[ "$rollback_disable_status" != "503" ]]; then
  echo "Expected an audit persistence failure to return 503, received $rollback_disable_status." >&2
  cat "$state_dir/rollback-disable.json"
  exit 1
fi

rollback_snapshot="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT status, auth_version, (SELECT COUNT(*) FROM sessions WHERE user_id = 910000002 AND revoked_at IS NULL AND expires_at > $(date +%s%3N)) AS active_sessions, (SELECT COUNT(*) FROM audit_logs WHERE target_type = 'user' AND target_id = 910000002 AND action = 'account.disabled') AS disabled_audits FROM users WHERE id = 910000002" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(JSON.stringify(rows[0] ?? null));
    });
  ')"
node --input-type=commonjs - "$rollback_snapshot" <<'NODE'
const assert = require("node:assert/strict");
const snapshot = JSON.parse(process.argv[2]);
assert.deepEqual(snapshot, {
  status: "active",
  auth_version: 0,
  active_sessions: 1,
  disabled_audits: 0,
});
NODE

npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "DROP TRIGGER smoke_abort_account_disabled_audit"

admin_disable_status="$(curl --silent --output "$state_dir/admin-disable.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/admin/users/910000002/disable")"
if [[ "$admin_disable_status" != "200" ]]; then
  echo "Expected system admin to disable a member, received $admin_disable_status." >&2
  cat "$state_dir/admin-disable.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/admin-disable.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.equal(body.user_id, 910000002);
assert.equal(body.status, "disabled");
assert.equal(Object.hasOwn(body, "auth_version"), false);
assert.equal(Object.hasOwn(body, "token"), false);
assert.equal(Object.hasOwn(body, "token_hash"), false);
NODE

revoked_member_session_status="$(curl --silent --output "$state_dir/revoked-member-session.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$member_session_token" \
  "$base_url/api/auth/session")"
if [[ "$revoked_member_session_status" != "401" ]]; then
  echo "Expected account disable to revoke its existing Session, received $revoked_member_session_status." >&2
  cat "$state_dir/revoked-member-session.json"
  exit 1
fi
! grep -Fq "smoke-member" "$state_dir/revoked-member-session.json"

disabled_snapshot="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT status, auth_version, (SELECT COUNT(*) FROM sessions WHERE user_id = 910000002 AND revoked_at IS NULL AND expires_at > $(date +%s%3N)) AS active_sessions, (SELECT COUNT(*) FROM user_roles ur JOIN users u ON u.id=ur.user_id AND u.status='active' WHERE ur.user_id=910000002 AND ur.scope_id IN (950000101,950000102) AND ur.scope_type IN ('team','project') AND ur.revoked_at IS NULL AND (ur.scope_type='team' AND EXISTS (SELECT 1 FROM team_members tm JOIN teams t ON t.id=tm.team_id WHERE tm.team_id=ur.scope_id AND tm.user_id=ur.user_id AND tm.status='active' AND t.status='active') OR ur.scope_type='project' AND EXISTS (SELECT 1 FROM project_members pm JOIN projects p ON p.id=pm.project_id WHERE pm.project_id=ur.scope_id AND pm.user_id=ur.user_id AND pm.status='active' AND p.status='active'))) AS active_scope_roles, (SELECT COUNT(*) FROM permission_delegations d JOIN users dg ON dg.id=d.delegator_id AND dg.status='active' JOIN users de ON de.id=d.delegatee_id AND de.status='active' WHERE (d.delegator_id=910000002 OR d.delegatee_id=910000002) AND d.revoked_at IS NULL AND d.starts_at <= $(date +%s%3N) AND d.expires_at > $(date +%s%3N)) AS effective_delegations, (SELECT COUNT(*) FROM team_members WHERE user_id=910000002 AND team_id=950000101 AND status='active') + (SELECT COUNT(*) FROM project_members WHERE user_id=910000002 AND project_id=950000102 AND status='active') AS active_memberships, (SELECT COUNT(*) FROM permission_delegations WHERE (delegator_id=910000002 OR delegatee_id=910000002) AND revoked_at IS NULL) AS unrevoked_delegations FROM users WHERE id = 910000002" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(JSON.stringify(rows[0] ?? null));
    });
  ')"
node --input-type=commonjs - "$disabled_snapshot" <<'NODE'
const assert = require("node:assert/strict");
const snapshot = JSON.parse(process.argv[2]);
assert.deepEqual(snapshot, { status: "disabled", auth_version: 1, active_sessions: 0, active_scope_roles: 0, effective_delegations: 0, active_memberships: 2, unrevoked_delegations: 4 });
NODE

admin_enable_status="$(curl --silent --output "$state_dir/admin-enable.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/admin/users/910000002/enable")"
if [[ "$admin_enable_status" != "200" ]]; then
  echo "Expected system admin to re-enable a disabled member, received $admin_enable_status." >&2
  cat "$state_dir/admin-enable.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/admin-enable.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.equal(body.user_id, 910000002);
assert.equal(body.status, "active");
assert.equal(Object.hasOwn(body, "auth_version"), false);
NODE

enabled_snapshot="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT status, auth_version, (SELECT COUNT(*) FROM sessions WHERE user_id = 910000002 AND revoked_at IS NULL AND expires_at > $(date +%s%3N)) AS active_sessions, (SELECT COUNT(*) FROM user_roles ur JOIN users u ON u.id=ur.user_id AND u.status='active' WHERE ur.user_id=910000002 AND ur.scope_id IN (950000101,950000102) AND ur.scope_type IN ('team','project') AND ur.revoked_at IS NULL AND (ur.scope_type='team' AND EXISTS (SELECT 1 FROM team_members tm JOIN teams t ON t.id=tm.team_id WHERE tm.team_id=ur.scope_id AND tm.user_id=ur.user_id AND tm.status='active' AND t.status='active') OR ur.scope_type='project' AND EXISTS (SELECT 1 FROM project_members pm JOIN projects p ON p.id=pm.project_id WHERE pm.project_id=ur.scope_id AND pm.user_id=ur.user_id AND pm.status='active' AND p.status='active'))) AS active_scope_roles, (SELECT COUNT(*) FROM permission_delegations d JOIN users dg ON dg.id=d.delegator_id AND dg.status='active' JOIN users de ON de.id=d.delegatee_id AND de.status='active' WHERE (d.delegator_id=910000002 OR d.delegatee_id=910000002) AND d.revoked_at IS NULL AND d.starts_at <= $(date +%s%3N) AND d.expires_at > $(date +%s%3N)) AS effective_delegations, (SELECT COUNT(*) FROM team_members WHERE user_id=910000002 AND team_id=950000101 AND status='active') + (SELECT COUNT(*) FROM project_members WHERE user_id=910000002 AND project_id=950000102 AND status='active') AS active_memberships, (SELECT COUNT(*) FROM permission_delegations WHERE (delegator_id=910000002 OR delegatee_id=910000002) AND revoked_at IS NULL) AS unrevoked_delegations FROM users WHERE id = 910000002" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(JSON.stringify(rows[0] ?? null));
    });
  ')"
node --input-type=commonjs - "$enabled_snapshot" <<'NODE'
const assert = require("node:assert/strict");
const snapshot = JSON.parse(process.argv[2]);
assert.deepEqual(snapshot, { status: "active", auth_version: 2, active_sessions: 0, active_scope_roles: 2, effective_delegations: 4, active_memberships: 2, unrevoked_delegations: 4 });
NODE

still_revoked_session_status="$(curl --silent --output "$state_dir/still-revoked-member-session.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$member_session_token" \
  "$base_url/api/auth/session")"
if [[ "$still_revoked_session_status" != "401" ]]; then
  echo "Expected re-enabling an account not to restore its old Session, received $still_revoked_session_status." >&2
  cat "$state_dir/still-revoked-member-session.json"
  exit 1
fi

# 为启用后的目标账号签发仅供本次 local D1 smoke 使用的新合成 Session。
node --input-type=commonjs - "$state_dir/account-delegation-manager.token" "$state_dir/account-delegation-manager-session.sql" <<'NODE'
const crypto = require("node:crypto");
const fs = require("node:fs");
const [tokenPath, sqlPath] = process.argv.slice(2);
const raw = Buffer.alloc(32, 0x52);
const token = raw.toString("base64").replace(/\+/g, "-").replace(/\//g, "_");
const tokenHash = crypto.createHash("sha256").update(raw).digest("hex");
const now = Date.now();
fs.writeFileSync(tokenPath, token, { mode: 0o600 });
fs.writeFileSync(sqlPath,
  "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (910000002, X'" +
  tokenHash + "', 2, " + (now + 3600000) + ", " + now + ");\n",
  { mode: 0o600 });
NODE
npx wrangler d1 execute DB --local --persist-to "$state_dir" --file "$state_dir/account-delegation-manager-session.sql" --yes
delegation_manager_token="$(cat "$state_dir/account-delegation-manager.token")"
delegation_start="$(($(date +%s%3N) + 60000))"
delegation_expiry="$((delegation_start + 60000))"

# 同一代理人/权限/Scope 的重叠窗口必须由 migration marker 映射为 409，而不是 503。
cat > "$state_dir/delegation-overlap-request.json" <<JSON
{"delegatee_id":940000004,"permission_key":"task:manage","scope_type":"team","scope_id":950000101,"starts_at":$delegation_start,"expires_at":$delegation_expiry}
JSON
overlap_delegation_status="$(curl --silent --output "$state_dir/delegation-overlap.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$delegation_manager_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data-binary "@$state_dir/delegation-overlap-request.json" \
  "$base_url/api/delegations")"
if [[ "$overlap_delegation_status" != "409" ]]; then
  echo "Expected overlapping delegation to return 409, received $overlap_delegation_status." >&2
  cat "$state_dir/delegation-overlap.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/delegation-overlap.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, false);
assert.equal(body.error, "delegation_conflict");
NODE

# 普通 D1 Batch 审计写入失败必须仍然是 503，并且不得留下半条代理记录。
cat > "$state_dir/smoke-abort-delegation-event.sql" <<'SQL'
CREATE TRIGGER smoke_abort_delegation_event
BEFORE INSERT ON permission_delegation_events
WHEN NEW.event_type = 'delegation.created'
BEGIN
  SELECT RAISE(ABORT, 'forced delegation event failure');
END;
SQL
npx wrangler d1 execute DB --local --persist-to "$state_dir" --file "$state_dir/smoke-abort-delegation-event.sql" --yes
delegation_failure_start="$(($(date +%s%3N) + 60000))"
delegation_failure_expiry="$((delegation_failure_start + 60000))"
cat > "$state_dir/delegation-storage-failure-request.json" <<JSON
{"delegatee_id":940000004,"permission_key":"task:reopen","scope_type":"team","scope_id":950000101,"starts_at":$delegation_failure_start,"expires_at":$delegation_failure_expiry}
JSON
ordinary_delegation_failure_status="$(curl --silent --output "$state_dir/delegation-storage-failure.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$delegation_manager_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data-binary "@$state_dir/delegation-storage-failure-request.json" \
  "$base_url/api/delegations")"
if [[ "$ordinary_delegation_failure_status" != "503" ]]; then
  echo "Expected ordinary delegation D1 failure to remain 503, received $ordinary_delegation_failure_status." >&2
  cat "$state_dir/delegation-storage-failure.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/delegation-storage-failure.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, false);
assert.equal(body.error, "delegation_unavailable");
NODE
npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "DROP TRIGGER smoke_abort_delegation_event" --yes
delegation_failure_rows="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT COUNT(*) AS count FROM permission_delegations WHERE delegator_id=910000002 AND delegatee_id=940000004 AND scope_type='team' AND scope_id=950000101 AND permission_id=(SELECT id FROM permissions WHERE permission_key='task:reopen') AND revoked_at IS NULL" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(String(rows[0]?.count ?? -1));
    });
  ')"
if [[ "$delegation_failure_rows" != "0" ]]; then
  echo "Failed delegation Batch must not persist a delegation row." >&2
  exit 1
fi

status_audit_actions="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT action FROM audit_logs WHERE target_type = 'user' AND target_id = 910000002 ORDER BY id" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(rows.map((row) => row.action).join(","));
    });
  ')"
if [[ "$status_audit_actions" != "account.disabled,account.enabled" ]]; then
  echo "Expected append-only account lifecycle audit entries, received: $status_audit_actions" >&2
  exit 1
fi

# 账号终态归档：仅允许 system_admin 归档已禁用账号；归档撤销 Session 和全部当前组织授权。
active_archive_status="$(curl --silent --output "$state_dir/archive-active-target.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/admin/users/910000002/archive")"
if [[ "$active_archive_status" != "409" ]]; then
  echo "Expected active account archival to require prior disable (409), received $active_archive_status." >&2
  cat "$state_dir/archive-active-target.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/archive-active-target.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, false);
assert.equal(body.error, "account_must_be_disabled");
NODE

member_archive_status="$(curl --silent --output "$state_dir/member-archive-denied.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$browser_member_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/admin/users/910000005/archive")"
if [[ "$member_archive_status" != "403" ]]; then
  echo "Expected a regular member to be denied account archival, received $member_archive_status." >&2
  cat "$state_dir/member-archive-denied.json"
  exit 1
fi

# 有效 Session 登出必须先完成 D1 撤销与审计，再清理 Cookie；重复登出保持幂等。
admin_logout_status="$(curl --silent --output "$state_dir/admin-logout.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/auth/logout")"
if [[ "$admin_logout_status" != "200" ]]; then
  echo "Expected a valid admin Session logout to return 200, received $admin_logout_status." >&2
  cat "$state_dir/admin-logout.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/admin-logout.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.equal(body.error, null);
assert.equal(Object.hasOwn(body, "user_id"), false);
assert.equal(Object.hasOwn(body, "session_id"), false);
NODE

admin_logout_replay_status="$(curl --silent --output "$state_dir/admin-logout-replay.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/auth/logout")"
if [[ "$admin_logout_replay_status" != "200" ]]; then
  echo "Expected replayed logout to remain idempotent, received $admin_logout_replay_status." >&2
  cat "$state_dir/admin-logout-replay.json"
  exit 1
fi

post_logout_session_status="$(curl --silent --output "$state_dir/admin-after-logout.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$admin_session_token" \
  "$base_url/api/auth/session")"
if [[ "$post_logout_session_status" != "401" ]]; then
  echo "Expected logged-out Session to be rejected immediately, received $post_logout_session_status." >&2
  cat "$state_dir/admin-after-logout.json"
  exit 1
fi

admin_session_token_hash="$(ADMIN_SESSION_TOKEN="$admin_session_token" node -e '
  const crypto = require("node:crypto");
  const token = process.env.ADMIN_SESSION_TOKEN.replace(/-/g, "+").replace(/_/g, "/");
  const raw = Buffer.from(token, "base64");
  process.stdout.write(crypto.createHash("sha256").update(raw).digest("hex"));
')"

logout_snapshot="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT (SELECT COUNT(*) FROM sessions WHERE user_id = 910000001 AND token_hash = X'$admin_session_token_hash' AND revoked_at IS NULL AND expires_at > $(date +%s%3N)) AS active_sessions, (SELECT COUNT(*) FROM audit_logs WHERE actor_id = 910000001 AND action = 'session.revoked' AND target_type = 'session' AND target_id = (SELECT id FROM sessions WHERE token_hash = X'$admin_session_token_hash')) AS logout_audits" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(JSON.stringify(rows[0] ?? null));
    });
  ')"
node --input-type=commonjs - "$logout_snapshot" <<'NODE'
const assert = require("node:assert/strict");
const snapshot = JSON.parse(process.argv[2]);
// 查询按刚登出的 TokenHash 限定；独立 Playwright Session 不属于本次快照。
assert.equal(Number(snapshot.active_sessions), 0);
assert.equal(Number(snapshot.logout_audits), 1);
NODE

expired_session_status="$(curl --silent --output "$state_dir/expired-session.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$expired_session_token" \
  "$base_url/api/auth/session")"
if [[ "$expired_session_status" != "401" ]]; then
  echo "Expected an expired local Session to return 401, received $expired_session_status." >&2
  cat "$state_dir/expired-session.json"
  exit 1
fi
! grep -Fq "smoke-member" "$state_dir/expired-session.json"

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
  curl --silent --show-error --fail --dump-header "$state_dir/$asset_kind-headers" "$asset_url" -o "$state_dir/$asset_kind"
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

assert_static_security_headers() {
  local headers_file="$1"
  local context="$2"
  local expected
  for expected in \
    'X-Content-Type-Options: nosniff' \
    'Referrer-Policy: strict-origin-when-cross-origin' \
    'X-Frame-Options: DENY' \
    'Permissions-Policy: camera=(), microphone=(), geolocation=()' \
    'Cross-Origin-Opener-Policy: same-origin' \
    'Cross-Origin-Resource-Policy: same-origin'; do
    local header_count
    header_count="$(tr -d '\r' < "$headers_file" | grep -Ficx "$expected" || true)"
    if [[ "$header_count" != "1" ]]; then
      echo "$context expected exactly one $expected header, received $header_count exact matches." >&2
      cat "$headers_file" >&2
      exit 1
    fi
  done
}
assert_static_security_headers "$state_dir/css-headers" "CSS asset"
assert_static_security_headers "$state_dir/js-headers" "JavaScript asset"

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
grep -Fq 'task-edit-panel' "$state_dir/js"
grep -Fq 'task-collaborators-panel' "$state_dir/js"
grep -Fq 'task.collaboration_role === "observer"' "$state_dir/js"
grep -Fq 'task.collaboration_role === "collaborator"' "$state_dir/js"
grep -Fq '/api/tasks/edit' "$state_dir/js"
grep -Fq '/api/tasks/collaborators/query' "$state_dir/js"
grep -Fq '/api/tasks/collaborators/add' "$state_dir/js"
grep -Fq '/api/tasks/collaborators/remove' "$state_dir/js"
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
grep -Fq 'patchDirectoryJson' "$state_dir/js"
grep -Fq 'status=archived' "$state_dir/js"
grep -Fq 'team:manage' "$state_dir/js"
grep -Fq 'project:manage' "$state_dir/js"
grep -Fq 'expected_version: team.version' "$state_dir/js"
grep -Fq 'expected_version: project.version' "$state_dir/js"
grep -Fq 'initial_manager_id:' "$state_dir/js"
grep -Fq 'initial_project_leader_id:' "$state_dir/js"
grep -Fq '"/archive"' "$state_dir/js"
grep -Fq '"/restore"' "$state_dir/js"
grep -Fq 'id="team-resource-create-form"' "$state_dir/teams.html"
grep -Fq 'id="team-resource-status"' "$state_dir/teams.html"
grep -Fq 'id="project-resource-create-form"' "$state_dir/projects.html"
grep -Fq 'id="project-resource-status"' "$state_dir/projects.html"

for route in /my-tasks /teams /projects /notifications /admin/users /reports /admin/settings /tasks/1; do
  status="$(curl --silent --output "$state_dir/route.html" --write-out "%{http_code}" "$base_url$route")"
  if [[ "$status" != "200" ]]; then
    echo "Expected HTTP 200 for $route, received $status." >&2
    cat "$state_dir/route.html"
    exit 1
  fi
done

browser_admin_token="$(cat "$state_dir/smoke-browser-admin.token")"
browser_member_token="$(cat "$state_dir/smoke-browser-member.token")"
browser_membership_manager_token="$(cat "$state_dir/smoke-membership-manager.token")"
browser_membership_target_token="$(cat "$state_dir/smoke-membership-target.token")"
archived_project_status="$(curl --silent --output "$state_dir/manager-archived-projects.json" --write-out "%{http_code}" --header "Cookie: __Host-session=$browser_membership_manager_token" "$base_url/api/projects?status=archived")"
if [[ "$archived_project_status" != "200" ]]; then
  echo "Expected a team manager to read archived projects in the active team, received $archived_project_status." >&2
  cat "$state_dir/manager-archived-projects.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/manager-archived-projects.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.deepEqual(body.projects.map((project) => project.id), [910000204], "team manager may only see archived projects in the owned active team");
NODE
node --check "$(dirname "$0")/browser-logout-smoke.mjs"
node --check "$(dirname "$0")/task-collaboration-ui-smoke.mjs"
node --check "$(dirname "$0")/task-lifecycle-browser-smoke.mjs"
node --check "$(dirname "$0")/session-load-smoke.mjs"
node --check "$(dirname "$0")/reports-time-analytics-browser-smoke.mjs"
node --check "$(dirname "$0")/admin-account-kdf-gate-browser-smoke.mjs"
# Secure __Host-session Cookie needs a trustworthy localhost origin in Chromium.
archive_pre_snapshot="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT status, auth_version, (SELECT COUNT(*) FROM sessions WHERE user_id=910000005 AND revoked_at IS NULL) AS active_sessions, (SELECT COUNT(*) FROM audit_logs WHERE action='account.archived' AND target_id=910000005) AS archive_audits, (SELECT COUNT(*) FROM team_members WHERE user_id=910000005 AND status='active') + (SELECT COUNT(*) FROM project_members WHERE user_id=910000005 AND status='active') AS active_memberships, (SELECT COUNT(*) FROM user_roles WHERE user_id=910000005 AND scope_type IN ('team','project') AND revoked_at IS NULL) AS active_scope_roles, (SELECT COUNT(*) FROM permission_delegations WHERE (delegator_id=910000005 OR delegatee_id=910000005) AND revoked_at IS NULL) AS active_delegations, (SELECT COUNT(*) FROM permission_delegations WHERE (delegator_id=910000005 OR delegatee_id=910000005) AND revoked_at IS NOT NULL) AS revoked_delegations, (SELECT COUNT(*) FROM permission_delegation_events WHERE (delegator_id=910000005 OR delegatee_id=910000005) AND event_type='delegation.revoked') AS revocation_events, (SELECT COUNT(*) FROM tasks WHERE id=950000105) AS preserved_tasks, (SELECT COUNT(*) FROM task_events WHERE task_id=950000105) AS preserved_task_events FROM users WHERE id=910000005" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(JSON.stringify(rows[0] ?? null));
    });
  ')"
node --input-type=commonjs - "$archive_pre_snapshot" <<'NODE'
const assert = require("node:assert/strict");
const snapshot = JSON.parse(process.argv[2]);
assert.deepEqual(snapshot, {
  status: "disabled",
  auth_version: 0,
  active_sessions: 1,
  archive_audits: 0,
  active_memberships: 2,
  active_scope_roles: 2,
  active_delegations: 4,
  revoked_delegations: 0,
  revocation_events: 0,
  preserved_tasks: 1,
  preserved_task_events: 1,
}, "Chromium 归档前必须保留 Session、双向 Scope 授权和任务历史，且尚无归档审计");
NODE

browser_base_url="http://localhost:${port}"
node "$(dirname "$0")/reports-time-analytics-browser-smoke.mjs" "$browser_base_url" "$browser_admin_token" "$(cat "$state_dir/smoke-empty-scope.token")"
kdf_gate_browser_username="smoke-kdf-gate-browser"
node "$(dirname "$0")/admin-account-kdf-gate-browser-smoke.mjs" "$browser_base_url" "$browser_admin_token" "$kdf_gate_browser_username"
kdf_gate_browser_account_count="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT COUNT(*) AS count FROM users WHERE username = '$kdf_gate_browser_username'" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(String(rows[0]?.count ?? -1));
    });
  ')"
if [[ "$kdf_gate_browser_account_count" != "0" ]]; then
  echo "KDF-gated browser account creation must not persist a partial user row." >&2
  exit 1
fi
denied_scope_export_audits="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT COUNT(*) AS count FROM audit_logs WHERE actor_id = 950000001 AND action = 'audit.exported' AND target_type IN ('team', 'project') AND target_id IN ('910000201', '910000203')" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(String(rows[0]?.count ?? -1));
    });
  ')"
if [[ "$denied_scope_export_audits" != "0" ]]; then
  echo "Denied team/project CSV requests must not create audit.exported records." >&2
  exit 1
fi
task_lifecycle_member_token="$(cat "$state_dir/smoke-task-lifecycle-member.token")"
node "$(dirname "$0")/task-lifecycle-browser-smoke.mjs" "$browser_base_url" "$browser_admin_token" "$task_lifecycle_member_token" "$browser_membership_manager_token" "910000101" "940000008" "930000005" "$(cat "$state_dir/smoke-membership-supervisor.token")" "$(cat "$state_dir/smoke-membership-leader.token")" "$(cat "$state_dir/smoke-membership-leaf.token")" "930000006" "930000008" "930000009" "930000010" "930000011"
node "$(dirname "$0")/organization-resource-lifecycle-browser-smoke.mjs" "$browser_base_url" "$browser_admin_token" "$browser_membership_manager_token" "930000005" "$(cat "$state_dir/smoke-membership-project-leader.token")" "930000012"
node "$(dirname "$0")/browser-logout-smoke.mjs" "$browser_base_url" "$browser_admin_token" "$browser_member_token" "$browser_membership_manager_token" "$browser_membership_target_token" "$(cat "$state_dir/smoke-archive-target.token")"
# 账号已由真实 Chromium 管理目录 UI 执行归档；此处继续核对服务端 Session 撤销、审计与不可重放。
archive_target_session_token="$(cat "$state_dir/smoke-archive-target.token")"
archived_session_status="$(curl --silent --output "$state_dir/archived-session.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$archive_target_session_token" \
  "$base_url/api/auth/session")"
if [[ "$archived_session_status" != "401" ]]; then
  echo "Expected account archival to revoke the target Session, received $archived_session_status." >&2
  cat "$state_dir/archived-session.json"
  exit 1
fi

archive_snapshot="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT status, auth_version, (SELECT COUNT(*) FROM sessions WHERE user_id=910000005 AND revoked_at IS NULL) AS active_sessions, (SELECT COUNT(*) FROM audit_logs WHERE action='account.archived' AND target_id=910000005) AS archive_audits, (SELECT COUNT(*) FROM team_members WHERE user_id=910000005 AND status='active') + (SELECT COUNT(*) FROM project_members WHERE user_id=910000005 AND status='active') AS active_memberships, (SELECT COUNT(*) FROM user_roles WHERE user_id=910000005 AND scope_type IN ('team','project') AND revoked_at IS NULL) AS active_scope_roles, (SELECT COUNT(*) FROM permission_delegations WHERE (delegator_id=910000005 OR delegatee_id=910000005) AND revoked_at IS NULL) AS active_delegations, (SELECT COUNT(*) FROM permission_delegations WHERE (delegator_id=910000005 OR delegatee_id=910000005) AND revoked_at IS NOT NULL) AS revoked_delegations, (SELECT COUNT(*) FROM permission_delegation_events WHERE (delegator_id=910000005 OR delegatee_id=910000005) AND event_type='delegation.revoked') AS revocation_events, (SELECT COUNT(*) FROM tasks WHERE id=950000105) AS preserved_tasks, (SELECT COUNT(*) FROM task_events WHERE task_id=950000105) AS preserved_task_events FROM users WHERE id=910000005" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(JSON.stringify(rows[0] ?? null));
    });
  ')"
node --input-type=commonjs - "$archive_snapshot" <<'NODE'
const assert = require("node:assert/strict");
const snapshot = JSON.parse(process.argv[2]);
assert.deepEqual(snapshot, {
  status: "archived",
  auth_version: 1,
  active_sessions: 0,
  archive_audits: 1,
  active_memberships: 0,
  active_scope_roles: 0,
  active_delegations: 0,
  revoked_delegations: 4,
  revocation_events: 4,
  preserved_tasks: 1,
  preserved_task_events: 1,
});
NODE


profile_snapshot_sql="$(cat <<'SQL'
SELECT json_object(
    'user', json((SELECT json_object(
        'display_name', display_name,
        'email', email
    ) FROM users WHERE id = 940000004)),
    'audit_count', (SELECT count(*) FROM audit_logs
        WHERE action = 'account.updated'
          AND target_type = 'user'
          AND target_id = '940000004'),
    'audit_metadata', json((SELECT json_group_array(json(metadata_json))
        FROM audit_logs
        WHERE action = 'account.updated'
          AND target_type = 'user'
          AND target_id = '940000004'
        ORDER BY id))
) AS snapshot;
SQL
)"
npx wrangler d1 execute DB --local --persist-to "$state_dir" --command "$profile_snapshot_sql" --json > "$state_dir/account-profile-snapshot.json"
node - "$state_dir/account-profile-snapshot.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const parsed = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const batches = Array.isArray(parsed) ? parsed : [parsed];
const rows = batches.flatMap((batch) => batch.results ?? []);
const raw = rows[0]?.snapshot;
assert.equal(typeof raw, "string", "Account profile snapshot must return JSON text.");
const snapshot = JSON.parse(raw);
assert.deepEqual(snapshot.user, {
  display_name: "通知隔离测试成员-资料更新",
  email: null,
}, "PATCH must update display_name, preserve omitted fields, then clear an explicitly selected email.");
assert.equal(snapshot.audit_count, 3, "Each successful profile mutation must append exactly one audit event.");
assert.equal(snapshot.audit_metadata.length, 3);
for (const metadata of snapshot.audit_metadata) {
  assert.deepEqual(Object.keys(metadata), ["requested_fields"],
    "Profile audit metadata must contain only the requested field names.");
}
const serializedMetadata = JSON.stringify(snapshot.audit_metadata);
assert.ok(!serializedMetadata.includes("profile-smoke@example.invalid"),
  "Profile audit metadata must not contain email values.");
assert.ok(!serializedMetadata.includes("通知隔离测试成员-资料更新"),
  "Profile audit metadata must not contain display-name values.");
NODE

membership_snapshot_sql="$(cat <<'SQL'
SELECT json_object(
    'team_membership', json((SELECT json_object(
        'status', status, 'joined_by', joined_by, 'left_at', left_at, 'left_by', left_by
    ) FROM team_members WHERE team_id = 910000201 AND user_id = 930000006)),
    'project_membership', json((SELECT json_object(
        'status', status, 'joined_by', joined_by, 'left_at', left_at, 'left_by', left_by
    ) FROM project_members WHERE project_id = 910000203 AND user_id = 930000006)),
    'scope_roles', json((SELECT json_group_array(json_object(
        'role_id', role_id, 'scope_type', scope_type, 'scope_id', scope_id,
        'revoked_at', revoked_at, 'revoked_by', revoked_by
    )) FROM (SELECT * FROM user_roles WHERE user_id = 930000006 AND ((scope_type = 'team' AND scope_id = 910000201) OR (scope_type = 'project' AND scope_id = 910000203)) ORDER BY CASE scope_type WHEN 'team' THEN 0 WHEN 'project' THEN 1 ELSE 2 END, role_id))),
    'unrelated_scope_roles', json((SELECT json_group_array(json_object(
        'role_id', role_id, 'scope_type', scope_type, 'scope_id', scope_id,
        'revoked_at', revoked_at, 'revoked_by', revoked_by
    )) FROM (SELECT * FROM user_roles WHERE user_id = 930000006
        AND scope_type = 'team' AND scope_id = 910000101 ORDER BY role_id))),
    'membership_audit', json((SELECT json_group_array(json_object(
        'action', action, 'target_id', target_id
    )) FROM (SELECT * FROM audit_logs
        WHERE json_extract(metadata_json, '$.user_id') = 930000006
          AND ((action IN ('team.member_added', 'team.member_removed') AND target_id = 910000201)
            OR (action IN ('project.member_added', 'project.member_removed') AND target_id = 910000203))
        ORDER BY id))),
    'delegations', json((SELECT json_group_array(json_object(
        'revoked_at', revoked_at, 'revoked_by', revoked_by
    )) FROM (SELECT * FROM permission_delegations
        WHERE delegator_id = 930000005 AND delegatee_id = 930000006
        ORDER BY id))),
    'delegation_events', json((SELECT json_group_array(json_object(
        'event_type', event_type, 'actor_id', actor_id,
        'delegator_id', delegator_id, 'delegatee_id', delegatee_id
    )) FROM (SELECT * FROM permission_delegation_events
        WHERE delegator_id = 930000005 AND delegatee_id = 930000006
        ORDER BY id)))
) AS snapshot;
SQL
)"
npx wrangler d1 execute DB --local --persist-to "$state_dir" --command "$membership_snapshot_sql" --json > "$state_dir/membership-lifecycle.json"
node - "$state_dir/membership-lifecycle.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const parsed = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const batches = Array.isArray(parsed) ? parsed : [parsed];
const rows = batches.flatMap((batch) => batch.results ?? []);
const raw = rows[0]?.snapshot;
assert.equal(typeof raw, "string", "Membership lifecycle snapshot must return JSON text.");
const snapshot = JSON.parse(raw);

assert.equal(snapshot.team_membership.status, "active", "Direct report must be rejoined to the team.");
assert.equal(snapshot.team_membership.joined_by, 930000005);
assert.equal(snapshot.team_membership.left_at, null);
assert.equal(snapshot.team_membership.left_by, null);
assert.equal(snapshot.project_membership.status, "inactive",
  "Rejoining a team must not restore the removed project membership.");
assert.ok(snapshot.project_membership.left_at != null);
assert.equal(snapshot.project_membership.left_by, 930000005);
assert.deepEqual(
  snapshot.scope_roles.map(({ role_id, scope_type, scope_id, revoked_by }) =>
    ({ role_id, scope_type, scope_id, revoked_by })),
  [
    { role_id: 4, scope_type: "team", scope_id: 910000201, revoked_by: 930000005 },
    { role_id: 8, scope_type: "team", scope_id: 910000201, revoked_by: 930000005 },
    { role_id: 6, scope_type: "project", scope_id: 910000203, revoked_by: 930000005 },
  ],
  "Old team/project role grants must remain revoked after membership is restored.",
);
assert.ok(snapshot.scope_roles.every((role) => role.revoked_at != null));
assert.deepEqual(
  snapshot.unrelated_scope_roles.map(({ role_id, scope_type, scope_id, revoked_at, revoked_by }) =>
    ({ role_id, scope_type, scope_id, revoked_at, revoked_by })),
  [{ role_id: 8, scope_type: "team", scope_id: 910000101, revoked_at: null, revoked_by: null }],
  "Leaving and rejoining another Team must not revoke the member's independent Team Scope role.",
);
const auditCounts = snapshot.membership_audit.reduce((counts, item) => {
  counts[item.action] = (counts[item.action] ?? 0) + 1;
  return counts;
}, {});
assert.deepEqual(auditCounts, {
  "team.member_added": 2,
  "project.member_added": 2,
  "project.member_removed": 2,
  "team.member_removed": 1,
}, "Join, leave, project cascade, and rejoin must each be audited exactly once.");

assert.equal(snapshot.delegations.length, 1, "Exactly one scoped delegation must be created.");
assert.ok(snapshot.delegations[0].revoked_at != null, "The delegation record must be permanently revoked.");
assert.equal(snapshot.delegations[0].revoked_by, 930000005);
assert.deepEqual(snapshot.delegation_events.map((event) => ({
  event_type: event.event_type,
  actor_id: event.actor_id,
  delegator_id: event.delegator_id,
  delegatee_id: event.delegatee_id,
})), [
  { event_type: "delegation.created", actor_id: 930000005, delegator_id: 930000005, delegatee_id: 930000006 },
  { event_type: "delegation.revoked", actor_id: 930000005, delegator_id: 930000005, delegatee_id: 930000006 },
], "Delegation creation and revocation must each produce one immutable actor-attributed event.");
NODE

# 真实 Scope/任务/通知合成数据上的 20/50/100 用户 × 5 只读 API + 1 任务进度写 API 用户请求序列，每档重复三轮；每档峰值并发用户数等于用户数。
# 仅对当前隔离 Wrangler local D1 执行；不代表 Cloudflare 线上 CPU/延迟/容量。
for load_profile in "20:0" "50:10000" "100:50000"; do
  IFS=: read -r load_users load_offset <<< "$load_profile"
  TASK_LOAD_USER_COUNT="$load_users" \
    TASK_LOAD_FIXTURE_OFFSET="$load_offset" \
    TASK_LOAD_ROUNDS=3 \
    node "$(dirname "$0")/session-load-smoke.mjs" "$state_dir" "http://localhost:${port}"
done

# 输出任务列表与进度写入的 D1 元数据分位数；日志只包含固定查询步骤标签，不含业务标识。
node - "$log_file" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");

const lines = fs.readFileSync(process.argv[2], "utf8").split(/\r?\n/);
const groups = new Map();
const pattern = /d1_task(?:_write)? (?:query|step)=([a-z_]+) duration_ms=(\d+) rows_read=(\d+) rows_written=(\d+)/g;

for (const line of lines) {
  for (const match of line.matchAll(pattern)) {
    const [, key, duration, rowsRead, rowsWritten] = match;
    const samples = groups.get(key) ?? [];
    samples.push({
      duration: Number(duration),
      rowsRead: Number(rowsRead),
      rowsWritten: Number(rowsWritten),
    });
    groups.set(key, samples);
  }
}

const required = ["list", "progress_update_task", "progress_insert_update", "progress_insert_event"];
for (const key of required) {
  assert.ok(groups.has(key), `缺少 D1 元数据日志：${key}`);
}

function percentile(values, ratio) {
  const ordered = [...values].sort((a, b) => a - b);
  return ordered[Math.min(ordered.length - 1, Math.ceil(ordered.length * ratio) - 1)];
}

for (const key of required) {
  const samples = groups.get(key);
  const durations = samples.map((sample) => sample.duration);
  const rowsRead = samples.map((sample) => sample.rowsRead);
  const rowsWritten = samples.map((sample) => sample.rowsWritten);
  console.log(
    `D1 容量元数据 query=${key} n=${samples.length} duration_ms_p50=${percentile(durations, 0.50)} duration_ms_p95=${percentile(durations, 0.95)} duration_ms_max=${Math.max(...durations)} rows_read_p95=${percentile(rowsRead, 0.95)} rows_written_p95=${percentile(rowsWritten, 0.95)}`,
  );
}
NODE

# 登录限流 Secret 缺失/过短：分别重启本地 Worker，验证 HTTP fail closed，
# 并在请求前后比对整个 D1 限流摘要表，确保没有半写入或明文身份记录。
rate_limit_snapshot() {
  local output_file=$1
  npx wrangler d1 execute DB --local --persist-to "$state_dir" \
    --command "SELECT dimension, lower(hex(key_digest)) AS key_digest, window_started_at, attempt_count, updated_at FROM auth_login_rate_limits ORDER BY dimension, key_digest" \
    --json > "$output_file"
}
assert_rate_limit_snapshot_unchanged() {
  local before_file=$1
  local after_file=$2
  node - "$before_file" "$after_file" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
function rows(file) {
  const payload = JSON.parse(fs.readFileSync(file, "utf8"));
  return payload.flatMap((batch) => batch.results ?? []).map((row) => ({
    dimension: row.dimension,
    key_digest: row.key_digest,
    window_started_at: row.window_started_at,
    attempt_count: row.attempt_count,
    updated_at: row.updated_at,
  }));
}
assert.deepEqual(
  rows(process.argv[3]),
  rows(process.argv[2]),
  "缺失/过短限流 Secret 时不得写入或更新 D1 限流摘要桶",
);
NODE
}
capture_d1_analytics_meta() {
  grep -E "d1_analytics query=" "$log_file" >> "$analytics_meta_file" || true
}

start_local_worker_with_env() {
  local env_file=$1
  local label=$2
  capture_d1_analytics_meta
  stop_wrangler
  : > "$log_file"
  setsid npx wrangler dev \
    --local \
    --ip 127.0.0.1 \
    --port "$port" \
    --persist-to "$state_dir" \
    --env-file "$env_file" \
    >"$log_file" 2>&1 &
  wrangler_pid=$!

  local ready=false
  for _ in $(seq 1 45); do
    if curl --silent --show-error --fail "$base_url/health" >/dev/null 2>&1; then
      ready=true
      break
    fi
    if ! kill -0 "$wrangler_pid" >/dev/null 2>&1; then
      cat "$log_file"
      echo "Wrangler local Worker exited during $label configuration test." >&2
      return 1
    fi
    sleep 1
  done
  if [[ "$ready" != true ]]; then
    cat "$log_file"
    echo "Wrangler local Worker did not become ready for $label configuration test." >&2
    return 1
  fi
}

rate_limit_baseline="$state_dir/auth-rate-limit-before-secret-config-tests.json"
rate_limit_after_missing="$state_dir/auth-rate-limit-after-missing-secret.json"
rate_limit_after_short="$state_dir/auth-rate-limit-after-short-secret.json"
rate_limit_snapshot "$rate_limit_baseline"

start_local_worker_with_env "$auth_rate_limit_missing_env_file" "missing Secret"
node "$(dirname "$0")/auth-rate-limit-secret-fail-closed-smoke.mjs" "$base_url" missing
rate_limit_snapshot "$rate_limit_after_missing"
assert_rate_limit_snapshot_unchanged "$rate_limit_baseline" "$rate_limit_after_missing"

start_local_worker_with_env "$auth_rate_limit_short_env_file" "short Secret"
node "$(dirname "$0")/auth-rate-limit-secret-fail-closed-smoke.mjs" "$base_url" short
rate_limit_snapshot "$rate_limit_after_short"
assert_rate_limit_snapshot_unchanged "$rate_limit_baseline" "$rate_limit_after_short"

# 验证正式 D1 Batch：cleanup 或 source quota reservation 任一步失败，都必须 fail closed 且不留下部分状态。
stop_wrangler
cat > "$state_dir/rate-limit-seed.sql" <<'SQL'
INSERT INTO auth_login_rate_limits
  (dimension, key_digest, window_started_at, attempt_count, updated_at)
VALUES ('account', zeroblob(32), 1, 1, 1);
SQL
npx wrangler d1 execute DB --local --persist-to "$state_dir" --file "$state_dir/rate-limit-seed.sql" --yes
cat > "$state_dir/rate-limit-reject-cleanup.sql" <<'SQL'
CREATE TRIGGER reject_expired_rate_limit_cleanup
BEFORE DELETE ON auth_login_rate_limits
WHEN OLD.updated_at < 1000000000000
BEGIN
  SELECT RAISE(ABORT, 'injected rate-limit cleanup failure');
END;
SQL
npx wrangler d1 execute DB --local --persist-to "$state_dir" --file "$state_dir/rate-limit-reject-cleanup.sql" --yes
rate_limit_snapshot "$state_dir/rate-limit-before-cleanup-failure.json"
start_local_worker_with_env "$auth_smoke_env_file" "D1 Batch cleanup failure"
node "$(dirname "$0")/auth-rate-limit-batch-fail-closed-smoke.mjs" "$base_url" cleanup
rate_limit_snapshot "$state_dir/rate-limit-after-cleanup-failure.json"
assert_rate_limit_snapshot_unchanged "$state_dir/rate-limit-before-cleanup-failure.json" "$state_dir/rate-limit-after-cleanup-failure.json"

stop_wrangler
cat > "$state_dir/rate-limit-reject-reservation.sql" <<'SQL'
DROP TRIGGER reject_expired_rate_limit_cleanup;
CREATE TRIGGER reject_source_rate_limit_reservation
BEFORE INSERT ON auth_login_rate_limits
WHEN NEW.dimension = 'source'
BEGIN
  SELECT RAISE(ABORT, 'injected source reservation failure');
END;
SQL
npx wrangler d1 execute DB --local --persist-to "$state_dir" --file "$state_dir/rate-limit-reject-reservation.sql" --yes
rate_limit_snapshot "$state_dir/rate-limit-before-reservation-failure.json"
start_local_worker_with_env "$auth_smoke_env_file" "D1 Batch reservation failure"
node "$(dirname "$0")/auth-rate-limit-batch-fail-closed-smoke.mjs" "$base_url" reservation
rate_limit_snapshot "$state_dir/rate-limit-after-reservation-failure.json"
assert_rate_limit_snapshot_unchanged "$state_dir/rate-limit-before-reservation-failure.json" "$state_dir/rate-limit-after-reservation-failure.json"

capture_d1_analytics_meta
stop_wrangler
python3 "$(dirname "$0")/summarize-d1-analytics-meta.py" "$analytics_meta_file"

# Restore the normal Secret configuration before the pending-Session assertions below.
start_local_worker_with_env "$auth_smoke_env_file" "restore normal authentication configuration after rate-limit tests"

echo "Topcoat SSR, HMAC, trusted-source, login rate-limit D1 Batch failure injection, account creation/reset/change KDF fail-closed, D1 analytics metadata, browser Session E2E, membership lifecycle, scoped delegation lifecycle and 20/50/100-user local 5-read/1-write mixed concurrency smoke passed."
pending_business_status="$(curl --silent --output "$state_dir/pending-business.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$pending_session_token" \
  "$base_url/api/admin/users?limit=10")"
if [[ "$pending_business_status" != "401" ]]; then
  echo "Expected pending Session to be rejected by BusinessApi, received $pending_business_status." >&2
  cat "$state_dir/pending-business.json"
  exit 1
fi

pending_logout_status="$(curl --silent --output "$state_dir/pending-logout.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$pending_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/auth/logout")"
if [[ "$pending_logout_status" != "200" ]]; then
  echo "Expected pending Session logout to succeed, received $pending_logout_status." >&2
  cat "$state_dir/pending-logout.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/pending-logout.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.equal(body.error, null);
NODE

pending_after_logout_status="$(curl --silent --output "$state_dir/pending-after-logout.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$pending_session_token" \
  "$base_url/api/auth/session")"
if [[ "$pending_after_logout_status" != "401" ]]; then
  echo "Expected pending Session to be invalid after logout, received $pending_after_logout_status." >&2
  cat "$state_dir/pending-after-logout.json"
  exit 1
fi

# 最后一名 active system_admin 不得被禁用，保护系统恢复入口。
last_admin_disable_status="$(curl --silent --output "$state_dir/last-admin-disable.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/admin/users/910000001/disable")"
if [[ "$last_admin_disable_status" != "409" ]]; then
  echo "Expected disabling the last active system admin to return 409, received $last_admin_disable_status." >&2
  cat "$state_dir/last-admin-disable.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/last-admin-disable.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, false);
assert.equal(body.error, "last_system_admin");
NODE

# 普通成员不得执行系统级账号禁用/启用；管理员操作必须原子递增 auth_version、
# 写入不可变审计并撤销既有 Session。重新启用账号不会恢复历史 Session。
member_disable_status="$(curl --silent --output "$state_dir/member-disable.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$member_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/admin/users/910000001/disable")"
if [[ "$member_disable_status" != "403" ]]; then
  echo "Expected regular member account lifecycle operation to return 403, received $member_disable_status." >&2
  cat "$state_dir/member-disable.json"
  exit 1
fi

# 强制审计写入失败，验证状态更新 / auth_version / Session 撤销在 D1 Batch 中整体回滚。
cat > "$state_dir/smoke-abort-account-disabled-audit.sql" <<'SQL'
CREATE TRIGGER smoke_abort_account_disabled_audit
BEFORE INSERT ON audit_logs
WHEN NEW.action = 'account.disabled'
BEGIN
  SELECT RAISE(ABORT, 'smoke forced audit failure');
END;
SQL
npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --file "$state_dir/smoke-abort-account-disabled-audit.sql" --yes

rollback_disable_status="$(curl --silent --output "$state_dir/rollback-disable.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/admin/users/910000002/disable")"
if [[ "$rollback_disable_status" != "503" ]]; then
  echo "Expected an audit persistence failure to return 503, received $rollback_disable_status." >&2
  cat "$state_dir/rollback-disable.json"
  exit 1
fi

rollback_snapshot="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT status, auth_version, (SELECT COUNT(*) FROM sessions WHERE user_id = 910000002 AND revoked_at IS NULL AND expires_at > $(date +%s%3N)) AS active_sessions, (SELECT COUNT(*) FROM audit_logs WHERE target_type = 'user' AND target_id = 910000002 AND action = 'account.disabled') AS disabled_audits FROM users WHERE id = 910000002" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(JSON.stringify(rows[0] ?? null));
    });
  ')"
node --input-type=commonjs - "$rollback_snapshot" <<'NODE'
const assert = require("node:assert/strict");
const snapshot = JSON.parse(process.argv[2]);
assert.deepEqual(snapshot, {
  status: "active",
  auth_version: 0,
  active_sessions: 1,
  disabled_audits: 0,
});
NODE

npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "DROP TRIGGER smoke_abort_account_disabled_audit"

admin_disable_status="$(curl --silent --output "$state_dir/admin-disable.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/admin/users/910000002/disable")"
if [[ "$admin_disable_status" != "200" ]]; then
  echo "Expected system admin to disable a member, received $admin_disable_status." >&2
  cat "$state_dir/admin-disable.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/admin-disable.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.equal(body.user_id, 910000002);
assert.equal(body.status, "disabled");
assert.equal(Object.hasOwn(body, "auth_version"), false);
assert.equal(Object.hasOwn(body, "token"), false);
assert.equal(Object.hasOwn(body, "token_hash"), false);
NODE

revoked_member_session_status="$(curl --silent --output "$state_dir/revoked-member-session.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$member_session_token" \
  "$base_url/api/auth/session")"
if [[ "$revoked_member_session_status" != "401" ]]; then
  echo "Expected account disable to revoke its existing Session, received $revoked_member_session_status." >&2
  cat "$state_dir/revoked-member-session.json"
  exit 1
fi
! grep -Fq "smoke-member" "$state_dir/revoked-member-session.json"

disabled_snapshot="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT status, auth_version, (SELECT COUNT(*) FROM sessions WHERE user_id = 910000002 AND revoked_at IS NULL AND expires_at > $(date +%s%3N)) AS active_sessions, (SELECT COUNT(*) FROM user_roles ur JOIN users u ON u.id=ur.user_id AND u.status='active' WHERE ur.user_id=910000002 AND ur.scope_id IN (950000101,950000102) AND ur.scope_type IN ('team','project') AND ur.revoked_at IS NULL AND (ur.scope_type='team' AND EXISTS (SELECT 1 FROM team_members tm JOIN teams t ON t.id=tm.team_id WHERE tm.team_id=ur.scope_id AND tm.user_id=ur.user_id AND tm.status='active' AND t.status='active') OR ur.scope_type='project' AND EXISTS (SELECT 1 FROM project_members pm JOIN projects p ON p.id=pm.project_id WHERE pm.project_id=ur.scope_id AND pm.user_id=ur.user_id AND pm.status='active' AND p.status='active'))) AS active_scope_roles, (SELECT COUNT(*) FROM permission_delegations d JOIN users dg ON dg.id=d.delegator_id AND dg.status='active' JOIN users de ON de.id=d.delegatee_id AND de.status='active' WHERE (d.delegator_id=910000002 OR d.delegatee_id=910000002) AND d.revoked_at IS NULL AND d.starts_at <= $(date +%s%3N) AND d.expires_at > $(date +%s%3N)) AS effective_delegations, (SELECT COUNT(*) FROM team_members WHERE user_id=910000002 AND team_id=950000101 AND status='active') + (SELECT COUNT(*) FROM project_members WHERE user_id=910000002 AND project_id=950000102 AND status='active') AS active_memberships, (SELECT COUNT(*) FROM permission_delegations WHERE (delegator_id=910000002 OR delegatee_id=910000002) AND revoked_at IS NULL) AS unrevoked_delegations FROM users WHERE id = 910000002" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(JSON.stringify(rows[0] ?? null));
    });
  ')"
node --input-type=commonjs - "$disabled_snapshot" <<'NODE'
const assert = require("node:assert/strict");
const snapshot = JSON.parse(process.argv[2]);
assert.deepEqual(snapshot, { status: "disabled", auth_version: 1, active_sessions: 0, active_scope_roles: 0, effective_delegations: 0, active_memberships: 2, unrevoked_delegations: 4 });
NODE

admin_enable_status="$(curl --silent --output "$state_dir/admin-enable.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/admin/users/910000002/enable")"
if [[ "$admin_enable_status" != "200" ]]; then
  echo "Expected system admin to re-enable a disabled member, received $admin_enable_status." >&2
  cat "$state_dir/admin-enable.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/admin-enable.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.equal(body.user_id, 910000002);
assert.equal(body.status, "active");
assert.equal(Object.hasOwn(body, "auth_version"), false);
NODE

enabled_snapshot="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT status, auth_version, (SELECT COUNT(*) FROM sessions WHERE user_id = 910000002 AND revoked_at IS NULL AND expires_at > $(date +%s%3N)) AS active_sessions, (SELECT COUNT(*) FROM user_roles ur JOIN users u ON u.id=ur.user_id AND u.status='active' WHERE ur.user_id=910000002 AND ur.scope_id IN (950000101,950000102) AND ur.scope_type IN ('team','project') AND ur.revoked_at IS NULL AND (ur.scope_type='team' AND EXISTS (SELECT 1 FROM team_members tm JOIN teams t ON t.id=tm.team_id WHERE tm.team_id=ur.scope_id AND tm.user_id=ur.user_id AND tm.status='active' AND t.status='active') OR ur.scope_type='project' AND EXISTS (SELECT 1 FROM project_members pm JOIN projects p ON p.id=pm.project_id WHERE pm.project_id=ur.scope_id AND pm.user_id=ur.user_id AND pm.status='active' AND p.status='active'))) AS active_scope_roles, (SELECT COUNT(*) FROM permission_delegations d JOIN users dg ON dg.id=d.delegator_id AND dg.status='active' JOIN users de ON de.id=d.delegatee_id AND de.status='active' WHERE (d.delegator_id=910000002 OR d.delegatee_id=910000002) AND d.revoked_at IS NULL AND d.starts_at <= $(date +%s%3N) AND d.expires_at > $(date +%s%3N)) AS effective_delegations, (SELECT COUNT(*) FROM team_members WHERE user_id=910000002 AND team_id=950000101 AND status='active') + (SELECT COUNT(*) FROM project_members WHERE user_id=910000002 AND project_id=950000102 AND status='active') AS active_memberships, (SELECT COUNT(*) FROM permission_delegations WHERE (delegator_id=910000002 OR delegatee_id=910000002) AND revoked_at IS NULL) AS unrevoked_delegations FROM users WHERE id = 910000002" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(JSON.stringify(rows[0] ?? null));
    });
  ')"
node --input-type=commonjs - "$enabled_snapshot" <<'NODE'
const assert = require("node:assert/strict");
const snapshot = JSON.parse(process.argv[2]);
assert.deepEqual(snapshot, { status: "active", auth_version: 2, active_sessions: 0, active_scope_roles: 2, effective_delegations: 4, active_memberships: 2, unrevoked_delegations: 4 });
NODE

still_revoked_session_status="$(curl --silent --output "$state_dir/still-revoked-member-session.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$member_session_token" \
  "$base_url/api/auth/session")"
if [[ "$still_revoked_session_status" != "401" ]]; then
  echo "Expected re-enabling an account not to restore its old Session, received $still_revoked_session_status." >&2
  cat "$state_dir/still-revoked-member-session.json"
  exit 1
fi

# 为启用后的目标账号签发仅供本次 local D1 smoke 使用的新合成 Session。
node --input-type=commonjs - "$state_dir/account-delegation-manager.token" "$state_dir/account-delegation-manager-session.sql" <<'NODE'
const crypto = require("node:crypto");
const fs = require("node:fs");
const [tokenPath, sqlPath] = process.argv.slice(2);
const raw = Buffer.alloc(32, 0x52);
const token = raw.toString("base64").replace(/\+/g, "-").replace(/\//g, "_");
const tokenHash = crypto.createHash("sha256").update(raw).digest("hex");
const now = Date.now();
fs.writeFileSync(tokenPath, token, { mode: 0o600 });
fs.writeFileSync(sqlPath,
  "INSERT INTO sessions (user_id, token_hash, auth_version, expires_at, created_at) VALUES (910000002, X'" +
  tokenHash + "', 2, " + (now + 3600000) + ", " + now + ");\n",
  { mode: 0o600 });
NODE
npx wrangler d1 execute DB --local --persist-to "$state_dir" --file "$state_dir/account-delegation-manager-session.sql" --yes
delegation_manager_token="$(cat "$state_dir/account-delegation-manager.token")"
delegation_start="$(($(date +%s%3N) + 60000))"
delegation_expiry="$((delegation_start + 60000))"

# 同一代理人/权限/Scope 的重叠窗口必须由 migration marker 映射为 409，而不是 503。
cat > "$state_dir/delegation-overlap-request.json" <<JSON
{"delegatee_id":940000004,"permission_key":"task:manage","scope_type":"team","scope_id":950000101,"starts_at":$delegation_start,"expires_at":$delegation_expiry}
JSON
overlap_delegation_status="$(curl --silent --output "$state_dir/delegation-overlap.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$delegation_manager_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data-binary "@$state_dir/delegation-overlap-request.json" \
  "$base_url/api/delegations")"
if [[ "$overlap_delegation_status" != "409" ]]; then
  echo "Expected overlapping delegation to return 409, received $overlap_delegation_status." >&2
  cat "$state_dir/delegation-overlap.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/delegation-overlap.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, false);
assert.equal(body.error, "delegation_conflict");
NODE

# 普通 D1 Batch 审计写入失败必须仍然是 503，并且不得留下半条代理记录。
cat > "$state_dir/smoke-abort-delegation-event.sql" <<'SQL'
CREATE TRIGGER smoke_abort_delegation_event
BEFORE INSERT ON permission_delegation_events
WHEN NEW.event_type = 'delegation.created'
BEGIN
  SELECT RAISE(ABORT, 'forced delegation event failure');
END;
SQL
npx wrangler d1 execute DB --local --persist-to "$state_dir" --file "$state_dir/smoke-abort-delegation-event.sql" --yes
delegation_failure_start="$(($(date +%s%3N) + 60000))"
delegation_failure_expiry="$((delegation_failure_start + 60000))"
cat > "$state_dir/delegation-storage-failure-request.json" <<JSON
{"delegatee_id":940000004,"permission_key":"task:reopen","scope_type":"team","scope_id":950000101,"starts_at":$delegation_failure_start,"expires_at":$delegation_failure_expiry}
JSON
ordinary_delegation_failure_status="$(curl --silent --output "$state_dir/delegation-storage-failure.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$delegation_manager_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  --header "Content-Type: application/json" \
  --data-binary "@$state_dir/delegation-storage-failure-request.json" \
  "$base_url/api/delegations")"
if [[ "$ordinary_delegation_failure_status" != "503" ]]; then
  echo "Expected ordinary delegation D1 failure to remain 503, received $ordinary_delegation_failure_status." >&2
  cat "$state_dir/delegation-storage-failure.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/delegation-storage-failure.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, false);
assert.equal(body.error, "delegation_unavailable");
NODE
npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "DROP TRIGGER smoke_abort_delegation_event" --yes
delegation_failure_rows="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT COUNT(*) AS count FROM permission_delegations WHERE delegator_id=910000002 AND delegatee_id=940000004 AND scope_type='team' AND scope_id=950000101 AND permission_id=(SELECT id FROM permissions WHERE permission_key='task:reopen') AND revoked_at IS NULL" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(String(rows[0]?.count ?? -1));
    });
  ')"
if [[ "$delegation_failure_rows" != "0" ]]; then
  echo "Failed delegation Batch must not persist a delegation row." >&2
  exit 1
fi

status_audit_actions="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT action FROM audit_logs WHERE target_type = 'user' AND target_id = 910000002 ORDER BY id" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(rows.map((row) => row.action).join(","));
    });
  ')"
if [[ "$status_audit_actions" != "account.disabled,account.enabled" ]]; then
  echo "Expected append-only account lifecycle audit entries, received: $status_audit_actions" >&2
  exit 1
fi

# 账号终态归档：仅允许 system_admin 归档已禁用账号；归档撤销 Session 和全部当前组织授权。
active_archive_status="$(curl --silent --output "$state_dir/archive-active-target.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/admin/users/910000002/archive")"
if [[ "$active_archive_status" != "409" ]]; then
  echo "Expected active account archival to require prior disable (409), received $active_archive_status." >&2
  cat "$state_dir/archive-active-target.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/archive-active-target.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, false);
assert.equal(body.error, "account_must_be_disabled");
NODE

member_archive_status="$(curl --silent --output "$state_dir/member-archive-denied.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$browser_member_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/admin/users/910000005/archive")"
if [[ "$member_archive_status" != "403" ]]; then
  echo "Expected a regular member to be denied account archival, received $member_archive_status." >&2
  cat "$state_dir/member-archive-denied.json"
  exit 1
fi

# 有效 Session 登出必须先完成 D1 撤销与审计，再清理 Cookie；重复登出保持幂等。
admin_logout_status="$(curl --silent --output "$state_dir/admin-logout.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/auth/logout")"
if [[ "$admin_logout_status" != "200" ]]; then
  echo "Expected a valid admin Session logout to return 200, received $admin_logout_status." >&2
  cat "$state_dir/admin-logout.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/admin-logout.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.equal(body.error, null);
assert.equal(Object.hasOwn(body, "user_id"), false);
assert.equal(Object.hasOwn(body, "session_id"), false);
NODE

admin_logout_replay_status="$(curl --silent --output "$state_dir/admin-logout-replay.json" --write-out "%{http_code}" \
  --request POST \
  --header "Cookie: __Host-session=$admin_session_token" \
  --header "Origin: $base_url" \
  --header "Sec-Fetch-Site: same-origin" \
  "$base_url/api/auth/logout")"
if [[ "$admin_logout_replay_status" != "200" ]]; then
  echo "Expected replayed logout to remain idempotent, received $admin_logout_replay_status." >&2
  cat "$state_dir/admin-logout-replay.json"
  exit 1
fi

post_logout_session_status="$(curl --silent --output "$state_dir/admin-after-logout.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$admin_session_token" \
  "$base_url/api/auth/session")"
if [[ "$post_logout_session_status" != "401" ]]; then
  echo "Expected logged-out Session to be rejected immediately, received $post_logout_session_status." >&2
  cat "$state_dir/admin-after-logout.json"
  exit 1
fi

admin_session_token_hash="$(ADMIN_SESSION_TOKEN="$admin_session_token" node -e '
  const crypto = require("node:crypto");
  const token = process.env.ADMIN_SESSION_TOKEN.replace(/-/g, "+").replace(/_/g, "/");
  const raw = Buffer.from(token, "base64");
  process.stdout.write(crypto.createHash("sha256").update(raw).digest("hex"));
')"

logout_snapshot="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT (SELECT COUNT(*) FROM sessions WHERE user_id = 910000001 AND token_hash = X'$admin_session_token_hash' AND revoked_at IS NULL AND expires_at > $(date +%s%3N)) AS active_sessions, (SELECT COUNT(*) FROM audit_logs WHERE actor_id = 910000001 AND action = 'session.revoked' AND target_type = 'session' AND target_id = (SELECT id FROM sessions WHERE token_hash = X'$admin_session_token_hash')) AS logout_audits" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(JSON.stringify(rows[0] ?? null));
    });
  ')"
node --input-type=commonjs - "$logout_snapshot" <<'NODE'
const assert = require("node:assert/strict");
const snapshot = JSON.parse(process.argv[2]);
// 查询按刚登出的 TokenHash 限定；独立 Playwright Session 不属于本次快照。
assert.equal(Number(snapshot.active_sessions), 0);
assert.equal(Number(snapshot.logout_audits), 1);
NODE

expired_session_status="$(curl --silent --output "$state_dir/expired-session.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$expired_session_token" \
  "$base_url/api/auth/session")"
if [[ "$expired_session_status" != "401" ]]; then
  echo "Expected an expired local Session to return 401, received $expired_session_status." >&2
  cat "$state_dir/expired-session.json"
  exit 1
fi
! grep -Fq "smoke-member" "$state_dir/expired-session.json"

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
  curl --silent --show-error --fail --dump-header "$state_dir/$asset_kind-headers" "$asset_url" -o "$state_dir/$asset_kind"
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

assert_static_security_headers() {
  local headers_file="$1"
  local context="$2"
  local expected
  for expected in \
    'X-Content-Type-Options: nosniff' \
    'Referrer-Policy: strict-origin-when-cross-origin' \
    'X-Frame-Options: DENY' \
    'Permissions-Policy: camera=(), microphone=(), geolocation=()' \
    'Cross-Origin-Opener-Policy: same-origin' \
    'Cross-Origin-Resource-Policy: same-origin'; do
    local header_count
    header_count="$(tr -d '\r' < "$headers_file" | grep -Ficx "$expected" || true)"
    if [[ "$header_count" != "1" ]]; then
      echo "$context expected exactly one $expected header, received $header_count exact matches." >&2
      cat "$headers_file" >&2
      exit 1
    fi
  done
}
assert_static_security_headers "$state_dir/css-headers" "CSS asset"
assert_static_security_headers "$state_dir/js-headers" "JavaScript asset"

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
grep -Fq 'task-edit-panel' "$state_dir/js"
grep -Fq 'task-collaborators-panel' "$state_dir/js"
grep -Fq 'task.collaboration_role === "observer"' "$state_dir/js"
grep -Fq 'task.collaboration_role === "collaborator"' "$state_dir/js"
grep -Fq '/api/tasks/edit' "$state_dir/js"
grep -Fq '/api/tasks/collaborators/query' "$state_dir/js"
grep -Fq '/api/tasks/collaborators/add' "$state_dir/js"
grep -Fq '/api/tasks/collaborators/remove' "$state_dir/js"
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
grep -Fq 'patchDirectoryJson' "$state_dir/js"
grep -Fq 'status=archived' "$state_dir/js"
grep -Fq 'team:manage' "$state_dir/js"
grep -Fq 'project:manage' "$state_dir/js"
grep -Fq 'expected_version: team.version' "$state_dir/js"
grep -Fq 'expected_version: project.version' "$state_dir/js"
grep -Fq 'initial_manager_id:' "$state_dir/js"
grep -Fq 'initial_project_leader_id:' "$state_dir/js"
grep -Fq '"/archive"' "$state_dir/js"
grep -Fq '"/restore"' "$state_dir/js"
grep -Fq 'id="team-resource-create-form"' "$state_dir/teams.html"
grep -Fq 'id="team-resource-status"' "$state_dir/teams.html"
grep -Fq 'id="project-resource-create-form"' "$state_dir/projects.html"
grep -Fq 'id="project-resource-status"' "$state_dir/projects.html"

for route in /my-tasks /teams /projects /notifications /admin/users /reports /admin/settings /tasks/1; do
  status="$(curl --silent --output "$state_dir/route.html" --write-out "%{http_code}" "$base_url$route")"
  if [[ "$status" != "200" ]]; then
    echo "Expected HTTP 200 for $route, received $status." >&2
    cat "$state_dir/route.html"
    exit 1
  fi
done

browser_admin_token="$(cat "$state_dir/smoke-browser-admin.token")"
browser_member_token="$(cat "$state_dir/smoke-browser-member.token")"
browser_membership_manager_token="$(cat "$state_dir/smoke-membership-manager.token")"
browser_membership_target_token="$(cat "$state_dir/smoke-membership-target.token")"
archived_project_status="$(curl --silent --output "$state_dir/manager-archived-projects.json" --write-out "%{http_code}" --header "Cookie: __Host-session=$browser_membership_manager_token" "$base_url/api/projects?status=archived")"
if [[ "$archived_project_status" != "200" ]]; then
  echo "Expected a team manager to read archived projects in the active team, received $archived_project_status." >&2
  cat "$state_dir/manager-archived-projects.json"
  exit 1
fi
node --input-type=commonjs - "$state_dir/manager-archived-projects.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const body = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
assert.equal(body.ok, true);
assert.deepEqual(body.projects.map((project) => project.id), [910000204], "team manager may only see archived projects in the owned active team");
NODE
node --check "$(dirname "$0")/browser-logout-smoke.mjs"
node --check "$(dirname "$0")/task-collaboration-ui-smoke.mjs"
node --check "$(dirname "$0")/task-lifecycle-browser-smoke.mjs"
node --check "$(dirname "$0")/session-load-smoke.mjs"
node --check "$(dirname "$0")/reports-time-analytics-browser-smoke.mjs"
node --check "$(dirname "$0")/admin-account-kdf-gate-browser-smoke.mjs"
# Secure __Host-session Cookie needs a trustworthy localhost origin in Chromium.
archive_pre_snapshot="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT status, auth_version, (SELECT COUNT(*) FROM sessions WHERE user_id=910000005 AND revoked_at IS NULL) AS active_sessions, (SELECT COUNT(*) FROM audit_logs WHERE action='account.archived' AND target_id=910000005) AS archive_audits, (SELECT COUNT(*) FROM team_members WHERE user_id=910000005 AND status='active') + (SELECT COUNT(*) FROM project_members WHERE user_id=910000005 AND status='active') AS active_memberships, (SELECT COUNT(*) FROM user_roles WHERE user_id=910000005 AND scope_type IN ('team','project') AND revoked_at IS NULL) AS active_scope_roles, (SELECT COUNT(*) FROM permission_delegations WHERE (delegator_id=910000005 OR delegatee_id=910000005) AND revoked_at IS NULL) AS active_delegations, (SELECT COUNT(*) FROM permission_delegations WHERE (delegator_id=910000005 OR delegatee_id=910000005) AND revoked_at IS NOT NULL) AS revoked_delegations, (SELECT COUNT(*) FROM permission_delegation_events WHERE (delegator_id=910000005 OR delegatee_id=910000005) AND event_type='delegation.revoked') AS revocation_events, (SELECT COUNT(*) FROM tasks WHERE id=950000105) AS preserved_tasks, (SELECT COUNT(*) FROM task_events WHERE task_id=950000105) AS preserved_task_events FROM users WHERE id=910000005" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(JSON.stringify(rows[0] ?? null));
    });
  ')"
node --input-type=commonjs - "$archive_pre_snapshot" <<'NODE'
const assert = require("node:assert/strict");
const snapshot = JSON.parse(process.argv[2]);
assert.deepEqual(snapshot, {
  status: "disabled",
  auth_version: 0,
  active_sessions: 1,
  archive_audits: 0,
  active_memberships: 2,
  active_scope_roles: 2,
  active_delegations: 4,
  revoked_delegations: 0,
  revocation_events: 0,
  preserved_tasks: 1,
  preserved_task_events: 1,
}, "Chromium 归档前必须保留 Session、双向 Scope 授权和任务历史，且尚无归档审计");
NODE

browser_base_url="http://localhost:${port}"
node "$(dirname "$0")/reports-time-analytics-browser-smoke.mjs" "$browser_base_url" "$browser_admin_token" "$(cat "$state_dir/smoke-empty-scope.token")"
kdf_gate_browser_username="smoke-kdf-gate-browser"
node "$(dirname "$0")/admin-account-kdf-gate-browser-smoke.mjs" "$browser_base_url" "$browser_admin_token" "$kdf_gate_browser_username"
kdf_gate_browser_account_count="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT COUNT(*) AS count FROM users WHERE username = '$kdf_gate_browser_username'" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(String(rows[0]?.count ?? -1));
    });
  ')"
if [[ "$kdf_gate_browser_account_count" != "0" ]]; then
  echo "KDF-gated browser account creation must not persist a partial user row." >&2
  exit 1
fi
denied_scope_export_audits="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT COUNT(*) AS count FROM audit_logs WHERE actor_id = 950000001 AND action = 'audit.exported' AND target_type IN ('team', 'project') AND target_id IN ('910000201', '910000203')" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(String(rows[0]?.count ?? -1));
    });
  ')"
if [[ "$denied_scope_export_audits" != "0" ]]; then
  echo "Denied team/project CSV requests must not create audit.exported records." >&2
  exit 1
fi
task_lifecycle_member_token="$(cat "$state_dir/smoke-task-lifecycle-member.token")"
node "$(dirname "$0")/task-lifecycle-browser-smoke.mjs" "$browser_base_url" "$browser_admin_token" "$task_lifecycle_member_token" "$browser_membership_manager_token" "910000101" "940000008" "930000005" "$(cat "$state_dir/smoke-membership-supervisor.token")" "$(cat "$state_dir/smoke-membership-leader.token")" "$(cat "$state_dir/smoke-membership-leaf.token")" "930000006" "930000008" "930000009" "930000010" "930000011"
node "$(dirname "$0")/organization-resource-lifecycle-browser-smoke.mjs" "$browser_base_url" "$browser_admin_token" "$browser_membership_manager_token" "930000005" "$(cat "$state_dir/smoke-membership-project-leader.token")" "930000012"
node "$(dirname "$0")/browser-logout-smoke.mjs" "$browser_base_url" "$browser_admin_token" "$browser_member_token" "$browser_membership_manager_token" "$browser_membership_target_token" "$(cat "$state_dir/smoke-archive-target.token")"
# 账号已由真实 Chromium 管理目录 UI 执行归档；此处继续核对服务端 Session 撤销、审计与不可重放。
archive_target_session_token="$(cat "$state_dir/smoke-archive-target.token")"
archived_session_status="$(curl --silent --output "$state_dir/archived-session.json" --write-out "%{http_code}" \
  --header "Cookie: __Host-session=$archive_target_session_token" \
  "$base_url/api/auth/session")"
if [[ "$archived_session_status" != "401" ]]; then
  echo "Expected account archival to revoke the target Session, received $archived_session_status." >&2
  cat "$state_dir/archived-session.json"
  exit 1
fi

archive_snapshot="$(npx wrangler d1 execute DB --local --persist-to "$state_dir" \
  --command "SELECT status, auth_version, (SELECT COUNT(*) FROM sessions WHERE user_id=910000005 AND revoked_at IS NULL) AS active_sessions, (SELECT COUNT(*) FROM audit_logs WHERE action='account.archived' AND target_id=910000005) AS archive_audits, (SELECT COUNT(*) FROM team_members WHERE user_id=910000005 AND status='active') + (SELECT COUNT(*) FROM project_members WHERE user_id=910000005 AND status='active') AS active_memberships, (SELECT COUNT(*) FROM user_roles WHERE user_id=910000005 AND scope_type IN ('team','project') AND revoked_at IS NULL) AS active_scope_roles, (SELECT COUNT(*) FROM permission_delegations WHERE (delegator_id=910000005 OR delegatee_id=910000005) AND revoked_at IS NULL) AS active_delegations, (SELECT COUNT(*) FROM permission_delegations WHERE (delegator_id=910000005 OR delegatee_id=910000005) AND revoked_at IS NOT NULL) AS revoked_delegations, (SELECT COUNT(*) FROM permission_delegation_events WHERE (delegator_id=910000005 OR delegatee_id=910000005) AND event_type='delegation.revoked') AS revocation_events, (SELECT COUNT(*) FROM tasks WHERE id=950000105) AS preserved_tasks, (SELECT COUNT(*) FROM task_events WHERE task_id=950000105) AS preserved_task_events FROM users WHERE id=910000005" --json | \
  node -e '
    let input = "";
    process.stdin.on("data", (chunk) => input += chunk);
    process.stdin.on("end", () => {
      const parsed = JSON.parse(input);
      const batches = Array.isArray(parsed) ? parsed : [parsed];
      const rows = batches.flatMap((batch) => batch.results ?? []);
      process.stdout.write(JSON.stringify(rows[0] ?? null));
    });
  ')"
node --input-type=commonjs - "$archive_snapshot" <<'NODE'
const assert = require("node:assert/strict");
const snapshot = JSON.parse(process.argv[2]);
assert.deepEqual(snapshot, {
  status: "archived",
  auth_version: 1,
  active_sessions: 0,
  archive_audits: 1,
  active_memberships: 0,
  active_scope_roles: 0,
  active_delegations: 0,
  revoked_delegations: 4,
  revocation_events: 4,
  preserved_tasks: 1,
  preserved_task_events: 1,
});
NODE


profile_snapshot_sql="$(cat <<'SQL'
SELECT json_object(
    'user', json((SELECT json_object(
        'display_name', display_name,
        'email', email
    ) FROM users WHERE id = 940000004)),
    'audit_count', (SELECT count(*) FROM audit_logs
        WHERE action = 'account.updated'
          AND target_type = 'user'
          AND target_id = '940000004'),
    'audit_metadata', json((SELECT json_group_array(json(metadata_json))
        FROM audit_logs
        WHERE action = 'account.updated'
          AND target_type = 'user'
          AND target_id = '940000004'
        ORDER BY id))
) AS snapshot;
SQL
)"
npx wrangler d1 execute DB --local --persist-to "$state_dir" --command "$profile_snapshot_sql" --json > "$state_dir/account-profile-snapshot.json"
node - "$state_dir/account-profile-snapshot.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const parsed = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const batches = Array.isArray(parsed) ? parsed : [parsed];
const rows = batches.flatMap((batch) => batch.results ?? []);
const raw = rows[0]?.snapshot;
assert.equal(typeof raw, "string", "Account profile snapshot must return JSON text.");
const snapshot = JSON.parse(raw);
assert.deepEqual(snapshot.user, {
  display_name: "通知隔离测试成员-资料更新",
  email: null,
}, "PATCH must update display_name, preserve omitted fields, then clear an explicitly selected email.");
assert.equal(snapshot.audit_count, 3, "Each successful profile mutation must append exactly one audit event.");
assert.equal(snapshot.audit_metadata.length, 3);
for (const metadata of snapshot.audit_metadata) {
  assert.deepEqual(Object.keys(metadata), ["requested_fields"],
    "Profile audit metadata must contain only the requested field names.");
}
const serializedMetadata = JSON.stringify(snapshot.audit_metadata);
assert.ok(!serializedMetadata.includes("profile-smoke@example.invalid"),
  "Profile audit metadata must not contain email values.");
assert.ok(!serializedMetadata.includes("通知隔离测试成员-资料更新"),
  "Profile audit metadata must not contain display-name values.");
NODE

membership_snapshot_sql="$(cat <<'SQL'
SELECT json_object(
    'team_membership', json((SELECT json_object(
        'status', status, 'joined_by', joined_by, 'left_at', left_at, 'left_by', left_by
    ) FROM team_members WHERE team_id = 910000201 AND user_id = 930000006)),
    'project_membership', json((SELECT json_object(
        'status', status, 'joined_by', joined_by, 'left_at', left_at, 'left_by', left_by
    ) FROM project_members WHERE project_id = 910000203 AND user_id = 930000006)),
    'scope_roles', json((SELECT json_group_array(json_object(
        'role_id', role_id, 'scope_type', scope_type, 'scope_id', scope_id,
        'revoked_at', revoked_at, 'revoked_by', revoked_by
    )) FROM (SELECT * FROM user_roles WHERE user_id = 930000006 AND ((scope_type = 'team' AND scope_id = 910000201) OR (scope_type = 'project' AND scope_id = 910000203)) ORDER BY CASE scope_type WHEN 'team' THEN 0 WHEN 'project' THEN 1 ELSE 2 END, role_id))),
    'unrelated_scope_roles', json((SELECT json_group_array(json_object(
        'role_id', role_id, 'scope_type', scope_type, 'scope_id', scope_id,
        'revoked_at', revoked_at, 'revoked_by', revoked_by
    )) FROM (SELECT * FROM user_roles WHERE user_id = 930000006
        AND scope_type = 'team' AND scope_id = 910000101 ORDER BY role_id))),
    'membership_audit', json((SELECT json_group_array(json_object(
        'action', action, 'target_id', target_id
    )) FROM (SELECT * FROM audit_logs
        WHERE json_extract(metadata_json, '$.user_id') = 930000006
          AND ((action IN ('team.member_added', 'team.member_removed') AND target_id = 910000201)
            OR (action IN ('project.member_added', 'project.member_removed') AND target_id = 910000203))
        ORDER BY id))),
    'delegations', json((SELECT json_group_array(json_object(
        'revoked_at', revoked_at, 'revoked_by', revoked_by
    )) FROM (SELECT * FROM permission_delegations
        WHERE delegator_id = 930000005 AND delegatee_id = 930000006
        ORDER BY id))),
    'delegation_events', json((SELECT json_group_array(json_object(
        'event_type', event_type, 'actor_id', actor_id,
        'delegator_id', delegator_id, 'delegatee_id', delegatee_id
    )) FROM (SELECT * FROM permission_delegation_events
        WHERE delegator_id = 930000005 AND delegatee_id = 930000006
        ORDER BY id)))
) AS snapshot;
SQL
)"
npx wrangler d1 execute DB --local --persist-to "$state_dir" --command "$membership_snapshot_sql" --json > "$state_dir/membership-lifecycle.json"
node - "$state_dir/membership-lifecycle.json" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
const parsed = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const batches = Array.isArray(parsed) ? parsed : [parsed];
const rows = batches.flatMap((batch) => batch.results ?? []);
const raw = rows[0]?.snapshot;
assert.equal(typeof raw, "string", "Membership lifecycle snapshot must return JSON text.");
const snapshot = JSON.parse(raw);

assert.equal(snapshot.team_membership.status, "active", "Direct report must be rejoined to the team.");
assert.equal(snapshot.team_membership.joined_by, 930000005);
assert.equal(snapshot.team_membership.left_at, null);
assert.equal(snapshot.team_membership.left_by, null);
assert.equal(snapshot.project_membership.status, "inactive",
  "Rejoining a team must not restore the removed project membership.");
assert.ok(snapshot.project_membership.left_at != null);
assert.equal(snapshot.project_membership.left_by, 930000005);
assert.deepEqual(
  snapshot.scope_roles.map(({ role_id, scope_type, scope_id, revoked_by }) =>
    ({ role_id, scope_type, scope_id, revoked_by })),
  [
    { role_id: 4, scope_type: "team", scope_id: 910000201, revoked_by: 930000005 },
    { role_id: 8, scope_type: "team", scope_id: 910000201, revoked_by: 930000005 },
    { role_id: 6, scope_type: "project", scope_id: 910000203, revoked_by: 930000005 },
  ],
  "Old team/project role grants must remain revoked after membership is restored.",
);
assert.ok(snapshot.scope_roles.every((role) => role.revoked_at != null));
assert.deepEqual(
  snapshot.unrelated_scope_roles.map(({ role_id, scope_type, scope_id, revoked_at, revoked_by }) =>
    ({ role_id, scope_type, scope_id, revoked_at, revoked_by })),
  [{ role_id: 8, scope_type: "team", scope_id: 910000101, revoked_at: null, revoked_by: null }],
  "Leaving and rejoining another Team must not revoke the member's independent Team Scope role.",
);
const auditCounts = snapshot.membership_audit.reduce((counts, item) => {
  counts[item.action] = (counts[item.action] ?? 0) + 1;
  return counts;
}, {});
assert.deepEqual(auditCounts, {
  "team.member_added": 2,
  "project.member_added": 2,
  "project.member_removed": 2,
  "team.member_removed": 1,
}, "Join, leave, project cascade, and rejoin must each be audited exactly once.");

assert.equal(snapshot.delegations.length, 1, "Exactly one scoped delegation must be created.");
assert.ok(snapshot.delegations[0].revoked_at != null, "The delegation record must be permanently revoked.");
assert.equal(snapshot.delegations[0].revoked_by, 930000005);
assert.deepEqual(snapshot.delegation_events.map((event) => ({
  event_type: event.event_type,
  actor_id: event.actor_id,
  delegator_id: event.delegator_id,
  delegatee_id: event.delegatee_id,
})), [
  { event_type: "delegation.created", actor_id: 930000005, delegator_id: 930000005, delegatee_id: 930000006 },
  { event_type: "delegation.revoked", actor_id: 930000005, delegator_id: 930000005, delegatee_id: 930000006 },
], "Delegation creation and revocation must each produce one immutable actor-attributed event.");
NODE

# 真实 Scope/任务/通知合成数据上的 20/50/100 用户 × 5 只读 API + 1 任务进度写 API 用户请求序列，每档重复三轮；每档峰值并发用户数等于用户数。
# 仅对当前隔离 Wrangler local D1 执行；不代表 Cloudflare 线上 CPU/延迟/容量。
for load_profile in "20:0" "50:10000" "100:50000"; do
  IFS=: read -r load_users load_offset <<< "$load_profile"
  TASK_LOAD_USER_COUNT="$load_users" \
    TASK_LOAD_FIXTURE_OFFSET="$load_offset" \
    TASK_LOAD_ROUNDS=3 \
    node "$(dirname "$0")/session-load-smoke.mjs" "$state_dir" "http://localhost:${port}"
done

# 输出任务列表与进度写入的 D1 元数据分位数；日志只包含固定查询步骤标签，不含业务标识。
node - "$log_file" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");

const lines = fs.readFileSync(process.argv[2], "utf8").split(/\r?\n/);
const groups = new Map();
const pattern = /d1_task(?:_write)? (?:query|step)=([a-z_]+) duration_ms=(\d+) rows_read=(\d+) rows_written=(\d+)/g;

for (const line of lines) {
  for (const match of line.matchAll(pattern)) {
    const [, key, duration, rowsRead, rowsWritten] = match;
    const samples = groups.get(key) ?? [];
    samples.push({
      duration: Number(duration),
      rowsRead: Number(rowsRead),
      rowsWritten: Number(rowsWritten),
    });
    groups.set(key, samples);
  }
}

const required = ["list", "progress_update_task", "progress_insert_update", "progress_insert_event"];
for (const key of required) {
  assert.ok(groups.has(key), `缺少 D1 元数据日志：${key}`);
}

function percentile(values, ratio) {
  const ordered = [...values].sort((a, b) => a - b);
  return ordered[Math.min(ordered.length - 1, Math.ceil(ordered.length * ratio) - 1)];
}

for (const key of required) {
  const samples = groups.get(key);
  const durations = samples.map((sample) => sample.duration);
  const rowsRead = samples.map((sample) => sample.rowsRead);
  const rowsWritten = samples.map((sample) => sample.rowsWritten);
  console.log(
    `D1 容量元数据 query=${key} n=${samples.length} duration_ms_p50=${percentile(durations, 0.50)} duration_ms_p95=${percentile(durations, 0.95)} duration_ms_max=${Math.max(...durations)} rows_read_p95=${percentile(rowsRead, 0.95)} rows_written_p95=${percentile(rowsWritten, 0.95)}`,
  );
}
NODE

# 登录限流 Secret 缺失/过短：分别重启本地 Worker，验证 HTTP fail closed，
# 并在请求前后比对整个 D1 限流摘要表，确保没有半写入或明文身份记录。
rate_limit_snapshot() {
  local output_file=$1
  npx wrangler d1 execute DB --local --persist-to "$state_dir" \
    --command "SELECT dimension, lower(hex(key_digest)) AS key_digest, window_started_at, attempt_count, updated_at FROM auth_login_rate_limits ORDER BY dimension, key_digest" \
    --json > "$output_file"
}
assert_rate_limit_snapshot_unchanged() {
  local before_file=$1
  local after_file=$2
  node - "$before_file" "$after_file" <<'NODE'
const assert = require("node:assert/strict");
const fs = require("node:fs");
function rows(file) {
  const payload = JSON.parse(fs.readFileSync(file, "utf8"));
  return payload.flatMap((batch) => batch.results ?? []).map((row) => ({
    dimension: row.dimension,
    key_digest: row.key_digest,
    window_started_at: row.window_started_at,
    attempt_count: row.attempt_count,
    updated_at: row.updated_at,
  }));
}
assert.deepEqual(
  rows(process.argv[3]),
  rows(process.argv[2]),
  "缺失/过短限流 Secret 时不得写入或更新 D1 限流摘要桶",
);
NODE
}
capture_d1_analytics_meta() {
  grep -E "d1_analytics query=" "$log_file" >> "$analytics_meta_file" || true
}

start_local_worker_with_env() {
  local env_file=$1
  local label=$2
  capture_d1_analytics_meta
  stop_wrangler
  : > "$log_file"
  setsid npx wrangler dev \
    --local \
    --ip 127.0.0.1 \
    --port "$port" \
    --persist-to "$state_dir" \
    --env-file "$env_file" \
    >"$log_file" 2>&1 &
  wrangler_pid=$!

  local ready=false
  for _ in $(seq 1 45); do
    if curl --silent --show-error --fail "$base_url/health" >/dev/null 2>&1; then
      ready=true
      break
    fi
    if ! kill -0 "$wrangler_pid" >/dev/null 2>&1; then
      cat "$log_file"
      echo "Wrangler local Worker exited during $label configuration test." >&2
      return 1
    fi
    sleep 1
  done
  if [[ "$ready" != true ]]; then
    cat "$log_file"
    echo "Wrangler local Worker did not become ready for $label configuration test." >&2
    return 1
  fi
}

rate_limit_baseline="$state_dir/auth-rate-limit-before-secret-config-tests.json"
rate_limit_after_missing="$state_dir/auth-rate-limit-after-missing-secret.json"
rate_limit_after_short="$state_dir/auth-rate-limit-after-short-secret.json"
rate_limit_snapshot "$rate_limit_baseline"

start_local_worker_with_env "$auth_rate_limit_missing_env_file" "missing Secret"
node "$(dirname "$0")/auth-rate-limit-secret-fail-closed-smoke.mjs" "$base_url" missing
rate_limit_snapshot "$rate_limit_after_missing"
assert_rate_limit_snapshot_unchanged "$rate_limit_baseline" "$rate_limit_after_missing"

start_local_worker_with_env "$auth_rate_limit_short_env_file" "short Secret"
node "$(dirname "$0")/auth-rate-limit-secret-fail-closed-smoke.mjs" "$base_url" short
rate_limit_snapshot "$rate_limit_after_short"
assert_rate_limit_snapshot_unchanged "$rate_limit_baseline" "$rate_limit_after_short"

# 验证正式 D1 Batch：cleanup 或 source quota reservation 任一步失败，都必须 fail closed 且不留下部分状态。
stop_wrangler
cat > "$state_dir/rate-limit-seed.sql" <<'SQL'
INSERT INTO auth_login_rate_limits
  (dimension, key_digest, window_started_at, attempt_count, updated_at)
VALUES ('account', zeroblob(32), 1, 1, 1);
SQL
npx wrangler d1 execute DB --local --persist-to "$state_dir" --file "$state_dir/rate-limit-seed.sql" --yes
cat > "$state_dir/rate-limit-reject-cleanup.sql" <<'SQL'
CREATE TRIGGER reject_expired_rate_limit_cleanup
BEFORE DELETE ON auth_login_rate_limits
WHEN OLD.updated_at < 1000000000000
BEGIN
  SELECT RAISE(ABORT, 'injected rate-limit cleanup failure');
END;
SQL
npx wrangler d1 execute DB --local --persist-to "$state_dir" --file "$state_dir/rate-limit-reject-cleanup.sql" --yes
rate_limit_snapshot "$state_dir/rate-limit-before-cleanup-failure.json"
start_local_worker_with_env "$auth_smoke_env_file" "D1 Batch cleanup failure"
node "$(dirname "$0")/auth-rate-limit-batch-fail-closed-smoke.mjs" "$base_url" cleanup
rate_limit_snapshot "$state_dir/rate-limit-after-cleanup-failure.json"
assert_rate_limit_snapshot_unchanged "$state_dir/rate-limit-before-cleanup-failure.json" "$state_dir/rate-limit-after-cleanup-failure.json"

stop_wrangler
cat > "$state_dir/rate-limit-reject-reservation.sql" <<'SQL'
DROP TRIGGER reject_expired_rate_limit_cleanup;
CREATE TRIGGER reject_source_rate_limit_reservation
BEFORE INSERT ON auth_login_rate_limits
WHEN NEW.dimension = 'source'
BEGIN
  SELECT RAISE(ABORT, 'injected source reservation failure');
END;
SQL
npx wrangler d1 execute DB --local --persist-to "$state_dir" --file "$state_dir/rate-limit-reject-reservation.sql" --yes
rate_limit_snapshot "$state_dir/rate-limit-before-reservation-failure.json"
start_local_worker_with_env "$auth_smoke_env_file" "D1 Batch reservation failure"
node "$(dirname "$0")/auth-rate-limit-batch-fail-closed-smoke.mjs" "$base_url" reservation
rate_limit_snapshot "$state_dir/rate-limit-after-reservation-failure.json"
assert_rate_limit_snapshot_unchanged "$state_dir/rate-limit-before-reservation-failure.json" "$state_dir/rate-limit-after-reservation-failure.json"

capture_d1_analytics_meta
stop_wrangler
python3 "$(dirname "$0")/summarize-d1-analytics-meta.py" "$analytics_meta_file"

# Restore the normal Secret configuration before the pending-Session assertions below.
start_local_worker_with_env "$auth_smoke_env_file" "restore normal authentication configuration after rate-limit tests"

echo "Topcoat SSR, HMAC, trusted-source, login rate-limit D1 Batch failure injection, account creation/reset/change KDF fail-closed, D1 analytics metadata, browser Session E2E, membership lifecycle, scoped delegation lifecycle and 20/50/100-user local 5-read/1-write mixed concurrency smoke passed."
