#!/usr/bin/env bash
set -Eeuo pipefail
umask 077

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
backup_script="$script_dir/backup-d1.sh"
restore_script="$script_dir/restore-d1-local.sh"
worker_dir="$(cd "$script_dir/.." && pwd -P)"
test_root="$(mktemp -d)"
trap 'rm -rf -- "$test_root"' EXIT

real_npx="$(command -v npx)"
[[ -x "$real_npx" ]]
source_worker="$test_root/source-worker"
restore_worker="$test_root/restore-worker"
backup_dir="$test_root/backups"
restore_tmp="$test_root/restores"
mock_bin="$test_root/mock-bin"
mkdir -p "$source_worker" "$restore_worker" "$backup_dir" "$restore_tmp" "$mock_bin"

# 每个临时工作目录拥有独立 .wrangler 状态，避免复用正式项目的本地 D1。
# Wrangler D1 export 不支持 --persist-to；隔离方式因此采用独立 cwd。
for isolated_worker in "$source_worker" "$restore_worker"; do
  cp -- "$worker_dir/wrangler.jsonc" "$isolated_worker/wrangler.jsonc"
  cp -- "$worker_dir/package.json" "$isolated_worker/package.json"
  ln -s "$worker_dir/node_modules" "$isolated_worker/node_modules"
done
cp -a "$worker_dir/migrations" "$source_worker/migrations"

fixture_sql="$test_root/fixture.sql"
cat >"$fixture_sql" <<'SQL'
CREATE TABLE backup_restore_fixture (
    id INTEGER PRIMARY KEY,
    marker TEXT NOT NULL
);
INSERT INTO backup_restore_fixture (id, marker) VALUES
    (1, 'real-wrangler-age-roundtrip-A'),
    (2, '真实本地 D1 加密备份恢复验证');

-- Seed a compact but relationally representative synthetic TeamWork dataset.
-- Password values are inert test markers and are never included in snapshots.
INSERT INTO users (
    id, username, username_normalized, display_name, password_hash,
    status, force_password_reset, manager_id, auth_version, created_at, updated_at
) VALUES
    (101, 'backup-admin', 'backup-admin', '备份演练管理员',
     'synthetic-backup-test-only', 'active', 0, NULL, 0, 1700000000000, 1700000000000),
    (102, 'backup-member', 'backup-member', '备份演练成员',
     'synthetic-backup-test-only', 'active', 0, 101, 2, 1700000000000, 1700000000000);

INSERT INTO teams (id, team_key, name, created_by, created_at, updated_at)
VALUES (201, 'backup-team', '备份演练团队', 101, 1700000000000, 1700000000000);

INSERT INTO team_members (team_id, user_id, status, joined_at, joined_by)
VALUES
    (201, 101, 'active', 1700000000000, 101),
    (201, 102, 'active', 1700000001000, 101);

INSERT INTO projects (id, team_id, project_key, name, created_by, created_at, updated_at)
VALUES (301, 201, 'backup-project', '备份演练项目', 101, 1700000000000, 1700000000000);

INSERT INTO project_members (project_id, user_id, status, joined_at, joined_by)
VALUES
    (301, 101, 'active', 1700000000000, 101),
    (301, 102, 'active', 1700000001000, 101);

INSERT INTO user_roles (user_id, role_id, scope_type, scope_id, granted_by, created_at)
VALUES
    (101, 1, 'global', NULL, 101, 1700000000000),
    (101, 3, 'team', 201, 101, 1700000000000),
    (101, 5, 'project', 301, 101, 1700000000000),
    (102, 4, 'team', 201, 101, 1700000000000),
    (102, 6, 'project', 301, 101, 1700000000000);

INSERT INTO tasks (
    id, task_no, title, description, team_id, project_id, creator_id, assignee_id,
    source, status, priority, progress, start_date, due_date, original_due_date,
    estimate_minutes, requires_review, version, created_at, updated_at
) VALUES (
    401, 'BACKUP-001', '备份恢复关系任务',
    '覆盖用户、团队、项目、任务、事件、通知和审计关系。',
    201, 301, 101, 102, 'manager_assigned', 'in_progress', 'high', 35,
    '2026-12-01', '2026-12-31', '2026-12-31', 240, 0, 2,
    1700000000000, 1700000001000
);

INSERT INTO task_collaborators (id, task_id, user_id, role, created_at)
VALUES (601, 401, 101, 'observer', 1700000002000);

INSERT INTO task_updates (
    id, task_id, author_id, progress_before, progress_after, content, blocker, next_step, created_at
) VALUES (
    701, 401, 102, 10, 35, '完成第一阶段实现', NULL, '补充集成测试', 1700000003000
);

-- These inserts invoke the real task-event notification trigger.
INSERT INTO task_events (
    id, task_id, actor_id, event_type, field_name, old_value, new_value, reason, created_at
) VALUES
    (501, 401, 101, 'task.created', 'status', NULL, 'todo', '备份恢复演练', 1700000000000),
    (502, 401, 101, 'task.assigned', 'assignee_id', NULL, '102', '分配任务', 1700000001000),
    (503, 401, 102, 'task.progress_updated', 'progress', '10', '35', '提交进度', 1700000003000);

INSERT INTO sessions (
    id, user_id, token_hash, auth_version, expires_at, revoked_at, created_at, last_seen_at
) VALUES (
    801, 102, randomblob(32), 2, 1700003600000, NULL, 1700000000000, 1700000001000
);

INSERT INTO audit_logs (
    id, actor_id, action, target_type, target_id, summary, metadata_json, created_at
) VALUES (
    901, 101, 'task.created', 'task', 401, '创建任务',
    '{"fixture":"backup-restore"}', 1700000000000
);

INSERT INTO manager_change_events (
    id, actor_id, user_id, old_manager_id, new_manager_id, reason, created_at
) VALUES (
    1001, 101, 102, NULL, 101, '备份恢复演练', 1700000000000
);
SQL

(cd "$source_worker" && "$real_npx" --no-install wrangler d1 migrations apply DB --local)
(cd "$source_worker" && "$real_npx" --no-install wrangler d1 execute DB --local --file "$fixture_sql" --yes)

identity="$test_root/identity.key"
age-keygen -o "$identity" >/dev/null 2>&1
chmod 600 "$identity"
recipient="$(age-keygen -y "$identity" | grep -Eo 'age1[0-9a-z]+' | tail -n 1)"
[[ "$recipient" =~ ^age1[0-9a-z]+$ ]]

cat >"$mock_bin/npx" <<'MOCK_NPX'
#!/usr/bin/env bash
set -Eeuo pipefail
[[ "$1" == "--no-install" && "$2" == "wrangler" ]]
shift 2
if [[ "$1" != "d1" ]]; then
  printf 'Unexpected Wrangler command in local Age integration: %s\n' "$*" >&2
  exit 20
fi
case "$2" in
  info)
    [[ "$3" == "$TEST_DATABASE" ]]
    printf 'version: production\n'
    ;;
  time-travel)
    [[ "$3" == "info" && "$4" == "$TEST_DATABASE" ]]
    printf "The current bookmark is '00000085-0000024c-00004c6d-8e61117bf38d7adb71b934ebbf891683'\n"
    ;;
  migrations)
    [[ "$3" == "list" && "$4" == "$TEST_DATABASE" && "$5" == "--remote" ]]
    printf '0001_identity.sql applied\n0002_organization_rbac.sql applied\n'
    ;;
  export)
    [[ "$3" == "$TEST_DATABASE" ]]
    shift 3
    remote=0
    output=''
    while [[ $# -gt 0 ]]; do
      case "$1" in
        --remote) remote=1; shift ;;
        --output) output="$2"; shift 2 ;;
        *) printf 'Unexpected export argument: %s\n' "$1" >&2; exit 21 ;;
      esac
    done
    [[ "$remote" -eq 1 && -n "$output" ]]
    (cd "$SOURCE_WORKER" && "$REAL_NPX" --no-install wrangler d1 export DB --local --output "$output" --skip-confirmation)
    ;;
  execute)
    [[ "$3" == "$TEST_DATABASE" ]]
    shift 3
    local_count=0
    persist_dir=''
    sql_file=''
    sql_command=''
    while [[ $# -gt 0 ]]; do
      case "$1" in
        --local) local_count=$((local_count + 1)); shift ;;
        --remote|--preview) printf 'Remote/Preview D1 is forbidden in this test.\n' >&2; exit 22 ;;
        --persist-to) persist_dir="$2"; shift 2 ;;
        --file) sql_file="$2"; shift 2 ;;
        --command) sql_command="$2"; shift 2 ;;
        --yes|--json) shift ;;
        *) printf 'Unexpected execute argument: %s\n' "$1" >&2; exit 23 ;;
      esac
    done
    [[ "$local_count" -eq 1 && -n "$persist_dir" && -d "$persist_dir" ]]
    if [[ -n "$sql_file" ]]; then
      (cd "$RESTORE_WORKER" && "$REAL_NPX" --no-install wrangler d1 execute DB --local --file "$sql_file" --yes)
    elif [[ -n "$sql_command" ]]; then
      (cd "$RESTORE_WORKER" && "$REAL_NPX" --no-install wrangler d1 execute DB --local --command "$sql_command" --json)
    else
      printf 'Expected local file import or query.\n' >&2
      exit 24
    fi
    ;;
  *)
    printf 'Unexpected D1 command in local Age integration: %s\n' "$*" >&2
    exit 25
    ;;
esac
MOCK_NPX
chmod 700 "$mock_bin/npx"

export REAL_NPX="$real_npx"
export SOURCE_WORKER="$source_worker"
export RESTORE_WORKER="$restore_worker"
export TEST_DATABASE="teamwork-local-test"
backup_log="$test_root/backup.log"
restore_log="$test_root/restore.log"

PATH="$mock_bin:$PATH" \
  REAL_NPX="$real_npx" \
  SOURCE_WORKER="$source_worker" \
  RESTORE_WORKER="$restore_worker" \
  TEST_DATABASE="teamwork-local-test" \
  AGE_RECIPIENT="$recipient" \
  AGE_IDENTITY_FILE="$identity" \
  BACKUP_DIR="$backup_dir" \
  CONFIRM_D1_EXPORT_DOWNTIME=yes \
  bash "$backup_script" teamwork-local-test >"$backup_log"

encrypted_file="$(find "$backup_dir" -maxdepth 1 -type f -name '*.sql.age' -print -quit)"
manifest_file="$(find "$backup_dir" -maxdepth 1 -type f -name '*.manifest.txt' -print -quit)"
[[ -n "$encrypted_file" && -s "$encrypted_file" && -n "$manifest_file" ]]
[[ "$(stat -c '%a' "$encrypted_file")" == "600" ]]
grep -q '^encryption=age$' "$manifest_file"
grep -q '^encryption_verified=true$' "$manifest_file"
grep -q '^d1_backend=production$' "$manifest_file"
[[ -z "$(find "$backup_dir" -maxdepth 1 -type f -name '*.sql' -print -quit)" ]]

PATH="$mock_bin:$PATH" \
  REAL_NPX="$real_npx" \
  SOURCE_WORKER="$source_worker" \
  RESTORE_WORKER="$restore_worker" \
  TEST_DATABASE="teamwork-local-test" \
  AGE_IDENTITY_FILE="$identity" \
  RESTORE_TMPDIR="$restore_tmp" \
  KEEP_LOCAL_RESTORE=yes \
  bash "$restore_script" teamwork-local-test "$encrypted_file" "$manifest_file" >"$restore_log"

restored_dir="$(sed -n 's/^本地恢复演练完成，数据目录保留：//p' "$restore_log" | tail -n 1)"
[[ -n "$restored_dir" && -d "$restored_dir/d1-persist" ]]
[[ ! -e "$restored_dir/restore.sql" ]]

snapshot() {
  local cwd="$1"
  local snapshot_sql
  snapshot_sql="$(cat <<'SQL'
SELECT json_object(
    'fixture', json((SELECT json_group_array(json_object('id', id, 'marker', marker))
        FROM (SELECT id, marker FROM backup_restore_fixture ORDER BY id))),
    'users', json((SELECT json_group_array(json_object(
        'id', id, 'username', username, 'display_name', display_name,
        'status', status, 'manager_id', manager_id, 'auth_version', auth_version
    )) FROM (SELECT * FROM users WHERE id IN (101, 102) ORDER BY id))),
    'teams', json((SELECT json_group_array(json_object(
        'id', id, 'team_key', team_key, 'name', name, 'created_by', created_by
    )) FROM (SELECT * FROM teams WHERE id = 201 ORDER BY id))),
    'team_members', json((SELECT json_group_array(json_object(
        'id', id, 'team_id', team_id, 'user_id', user_id, 'status', status, 'joined_by', joined_by
    )) FROM (SELECT * FROM team_members WHERE team_id = 201 ORDER BY id))),
    'projects', json((SELECT json_group_array(json_object(
        'id', id, 'team_id', team_id, 'project_key', project_key, 'name', name, 'created_by', created_by
    )) FROM (SELECT * FROM projects WHERE id = 301 ORDER BY id))),
    'project_members', json((SELECT json_group_array(json_object(
        'id', id, 'project_id', project_id, 'user_id', user_id, 'status', status, 'joined_by', joined_by
    )) FROM (SELECT * FROM project_members WHERE project_id = 301 ORDER BY id))),
    'user_roles', json((SELECT json_group_array(json_object(
        'id', id, 'role_id', role_id, 'scope_type', scope_type, 'scope_id', scope_id, 'granted_by', granted_by
    )) FROM (SELECT * FROM user_roles WHERE user_id IN (101, 102) ORDER BY id))),
    'tasks', json((SELECT json_group_array(json_object(
        'id', id, 'task_no', task_no, 'team_id', team_id, 'project_id', project_id,
        'creator_id', creator_id, 'assignee_id', assignee_id, 'status', status,
        'priority', priority, 'progress', progress, 'version', version
    )) FROM (SELECT * FROM tasks WHERE id = 401 ORDER BY id))),
    'task_collaborators', json((SELECT json_group_array(json_object(
        'id', id, 'task_id', task_id, 'user_id', user_id, 'role', role
    )) FROM (SELECT * FROM task_collaborators WHERE task_id = 401 ORDER BY id))),
    'task_updates', json((SELECT json_group_array(json_object(
        'id', id, 'task_id', task_id, 'author_id', author_id,
        'progress_before', progress_before, 'progress_after', progress_after,
        'content', content, 'created_at', created_at
    )) FROM (SELECT * FROM task_updates WHERE task_id = 401 ORDER BY id))),
    'task_events', json((SELECT json_group_array(json_object(
        'id', id, 'task_id', task_id, 'actor_id', actor_id, 'event_type', event_type,
        'field_name', field_name, 'old_value', old_value, 'new_value', new_value,
        'reason', reason, 'created_at', created_at
    )) FROM (SELECT * FROM task_events WHERE task_id = 401 ORDER BY id))),
    'notifications', json((SELECT json_group_array(json_object(
        'id', id, 'recipient_id', recipient_id, 'actor_id', actor_id, 'task_id', task_id,
        'event_id', event_id, 'notification_type', notification_type,
        'read_at', read_at, 'created_at', created_at
    )) FROM (SELECT * FROM notifications WHERE task_id = 401 ORDER BY id))),
    'sessions', json((SELECT json_group_array(json_object(
        'id', id, 'user_id', user_id, 'token_hash', hex(token_hash),
        'auth_version', auth_version, 'expires_at', expires_at,
        'revoked_at', revoked_at, 'created_at', created_at, 'last_seen_at', last_seen_at
    )) FROM (SELECT * FROM sessions WHERE user_id = 102 ORDER BY id))),
    'audit_logs', json((SELECT json_group_array(json_object(
        'id', id, 'actor_id', actor_id, 'action', action, 'target_type', target_type,
        'target_id', target_id, 'summary', summary, 'metadata_json', metadata_json, 'created_at', created_at
    )) FROM (SELECT * FROM audit_logs WHERE target_id IN (201, 301, 401) ORDER BY id))),
    'manager_change_events', json((SELECT json_group_array(json_object(
        'id', id, 'actor_id', actor_id, 'user_id', user_id,
        'old_manager_id', old_manager_id, 'new_manager_id', new_manager_id,
        'reason', reason, 'created_at', created_at
    )) FROM (SELECT * FROM manager_change_events WHERE user_id = 102 ORDER BY id)))
) AS snapshot;
SQL
)"
  (cd "$cwd" && "$real_npx" --no-install wrangler d1 execute DB --local \
    --command "$snapshot_sql" --json) |
    node -e '
      let input = "";
      process.stdin.on("data", (chunk) => input += chunk);
      process.stdin.on("end", () => {
        const parsed = JSON.parse(input);
        const batches = Array.isArray(parsed) ? parsed : [parsed];
        const rows = batches.flatMap((batch) => batch.results ?? []);
        const value = rows[0]?.snapshot;
        if (typeof value !== "string") {
          throw new Error("D1 snapshot query did not return a JSON snapshot.");
        }
        process.stdout.write(value);
      });
    '
}

assert_database_integrity() {
  local cwd="$1"
  local label="$2"

  # Wrangler D1 的 SQL API 不返回 PRAGMA 结果行；直接以只读 SQLite 连接检查
  # Wrangler 创建的本地 D1 文件，避免把空的 D1 API results 误判为数据库损坏。
  python3 - "$cwd" "$label" <<'PY'
import pathlib
import sqlite3
import sys

root = pathlib.Path(sys.argv[1]) / ".wrangler" / "state" / "v3" / "d1"
label = sys.argv[2]
candidates = [
    path for path in root.rglob("*")
    if path.is_file() and path.suffix.lower() in {".sqlite", ".sqlite3", ".db"}
]
valid = []
for path in candidates:
    try:
        connection = sqlite3.connect(f"file:{path}?mode=ro", uri=True)
        try:
            tables = {
                row[0]
                for row in connection.execute(
                    "SELECT name FROM sqlite_master WHERE type = 'table'"
                )
            }
            if {"users", "teams", "projects", "tasks"}.issubset(tables):
                valid.append((path, connection))
                connection = None
        finally:
            if connection is not None:
                connection.close()
    except sqlite3.Error:
        continue

if len(valid) != 1:
    raise SystemExit(
        f"{label}: expected exactly one local D1 SQLite file, found {len(valid)}"
    )

path, connection = valid[0]
try:
    integrity = connection.execute("PRAGMA integrity_check").fetchall()
    if integrity != [("ok",)]:
        raise SystemExit(f"{label}: integrity_check failed: {integrity!r}")

    foreign_keys = connection.execute("PRAGMA foreign_key_check").fetchall()
    if foreign_keys:
        raise SystemExit(
            f"{label}: foreign_key_check found violations: {foreign_keys!r}"
        )

    # Integrity/foreign-key checks do not prove that restored rows still express
    # valid TeamWork business relationships. Recompute these invariants directly
    # from the SQLite file, independently of the export snapshot serializer.
    business_invariants = {
        "task_project_team_scope_mismatches": """
            SELECT COUNT(*) FROM tasks AS task
            INNER JOIN projects AS project ON project.id = task.project_id
            WHERE task.team_id != project.team_id
        """,
        "task_assignee_missing_active_team_membership": """
            SELECT COUNT(*) FROM tasks AS task
            WHERE task.id = 401 AND NOT EXISTS (
                SELECT 1 FROM team_members AS membership
                WHERE membership.team_id = task.team_id
                  AND membership.user_id = task.assignee_id
                  AND membership.status = 'active'
            )
        """,
        "task_update_author_missing_active_team_membership": """
            SELECT COUNT(*) FROM task_updates AS update_row
            INNER JOIN tasks AS task ON task.id = update_row.task_id
            WHERE task.id = 401 AND NOT EXISTS (
                SELECT 1 FROM team_members AS membership
                WHERE membership.team_id = task.team_id
                  AND membership.user_id = update_row.author_id
                  AND membership.status = 'active'
            )
        """,
        "task_event_actor_missing_active_team_membership": """
            SELECT COUNT(*) FROM task_events AS event
            INNER JOIN tasks AS task ON task.id = event.task_id
            WHERE task.id = 401 AND NOT EXISTS (
                SELECT 1 FROM team_members AS membership
                WHERE membership.team_id = task.team_id
                  AND membership.user_id = event.actor_id
                  AND membership.status = 'active'
            )
        """,
        "orphaned_task_notifications": """
            SELECT COUNT(*) FROM notifications AS notification
            WHERE notification.task_id = 401
              AND NOT EXISTS (
                  SELECT 1 FROM task_events AS event
                  WHERE event.id = notification.event_id
                    AND event.task_id = notification.task_id
              )
        """,
        "session_auth_version_mismatches": """
            SELECT COUNT(*) FROM sessions AS session
            INNER JOIN users AS user ON user.id = session.user_id
            WHERE session.user_id = 102
              AND session.auth_version != user.auth_version
        """,
        "latest_manager_event_mismatches": """
            SELECT COUNT(*) FROM users AS user
            WHERE user.id = 102
              AND (
                  SELECT event.new_manager_id
                  FROM manager_change_events AS event
                  WHERE event.user_id = user.id
                  ORDER BY event.created_at DESC, event.id DESC
                  LIMIT 1
              ) IS NOT user.manager_id
        """,
        "task_progress_update_mismatches": """
            SELECT COUNT(*) FROM tasks AS task
            WHERE task.id = 401
              AND task.progress != COALESCE((
                  SELECT update_row.progress_after
                  FROM task_updates AS update_row
                  WHERE update_row.task_id = task.id
                  ORDER BY update_row.created_at DESC, update_row.id DESC
                  LIMIT 1
              ), -1)
        """,
        "task_progress_event_mismatches": """
            SELECT COUNT(*) FROM tasks AS task
            WHERE task.id = 401
              AND task.progress != COALESCE(CAST((
                  SELECT event.new_value
                  FROM task_events AS event
                  WHERE event.task_id = task.id
                    AND event.event_type = 'task.progress_updated'
                  ORDER BY event.created_at DESC, event.id DESC
                  LIMIT 1
              ) AS INTEGER), -1)
        """,
        "role_scope_missing_active_membership": """
            SELECT COUNT(*) FROM user_roles AS role
            WHERE (role.scope_type = 'team' AND NOT EXISTS (
                SELECT 1 FROM team_members AS membership
                WHERE membership.team_id = role.scope_id
                  AND membership.user_id = role.user_id
                  AND membership.status = 'active'
            ))
            OR (role.scope_type = 'project' AND NOT EXISTS (
                SELECT 1 FROM project_members AS membership
                WHERE membership.project_id = role.scope_id
                  AND membership.user_id = role.user_id
                  AND membership.status = 'active'
            ))
        """,
    }
    failures = {
        name: connection.execute(query).fetchone()[0]
        for name, query in business_invariants.items()
    }
    failures = {name: count for name, count in failures.items() if count != 0}
    if failures:
        raise SystemExit(f"{label}: TeamWork business invariants failed: {failures!r}")
finally:
    connection.close()

print(
    f"{label}: SQLite integrity_check, foreign_key_check and "
    f"10 TeamWork business invariants passed ({path.name})"
)
PY
}

# 备份前与恢复后分别执行 SQLite 完整性和外键核验，避免仅凭业务快照一致就判定恢复成功。
assert_database_integrity "$source_worker" "source D1"
assert_database_integrity "$restore_worker" "restored D1"

source_snapshot="$(snapshot "$source_worker")"
node --input-type=commonjs - "$source_snapshot" <<'NODE'
const assert = require("node:assert/strict");
const snapshot = JSON.parse(process.argv[2]);
const expectedCounts = {
  fixture: 2,
  users: 2,
  teams: 1,
  team_members: 2,
  projects: 1,
  project_members: 2,
  user_roles: 5,
  tasks: 1,
  task_collaborators: 1,
  task_updates: 1,
  task_events: 3,
  notifications: 2,
  sessions: 1,
  audit_logs: 5,
  manager_change_events: 1,
};

for (const [table, expected] of Object.entries(expectedCounts)) {
  assert.equal(
    snapshot[table]?.length,
    expected,
    `Expected ${expected} backup fixture rows in ${table}.`,
  );
}

assert.deepEqual(
  snapshot.notifications.map(({ recipient_id, notification_type }) => ({
    recipient_id,
    notification_type,
  })),
  [
    { recipient_id: 102, notification_type: "task_assigned" },
    { recipient_id: 101, notification_type: "task_progress_updated" },
  ],
  "Task events must preserve the correct in-app notification recipients.",
);
assert.match(
  snapshot.sessions[0].token_hash,
  /^[A-F0-9]{64}$/,
  "The synthetic Session token hash must survive the snapshot as a 32-byte digest.",
);
assert.ok(
  snapshot.audit_logs.some((event) =>
    event.action === "task.created" && event.target_id === 401
  ),
  "The synthetic task audit event must exist before backup.",
);
NODE
restored_snapshot="$(snapshot "$restore_worker")"
[[ "$source_snapshot" == "$restored_snapshot" ]] || {
  printf 'Local D1 business-data backup round-trip mismatch.\nSource: %s\nRestored: %s\n' "$source_snapshot" "$restored_snapshot" >&2
  exit 30
}


tampered_file="$test_root/tampered.sql.age"
cp -- "$encrypted_file" "$tampered_file"
printf 'tamper' >>"$tampered_file"
if AGE_IDENTITY_FILE="$identity" bash "$script_dir/verify-d1-backup.sh" "$tampered_file" "$manifest_file" >"$test_root/tampered.log" 2>&1; then
  printf 'Expected modified ciphertext to fail verification.\n' >&2
  exit 31
fi

wrong_identity="$test_root/wrong-identity.key"
age-keygen -o "$wrong_identity" >/dev/null 2>&1
chmod 600 "$wrong_identity"
if AGE_IDENTITY_FILE="$wrong_identity" bash "$script_dir/verify-d1-backup.sh" "$encrypted_file" "$manifest_file" >"$test_root/wrong-identity.log" 2>&1; then
  printf 'Expected a different Age identity to fail decryption.\n' >&2
  exit 32
fi

printf 'Real Age + real Wrangler local D1 encrypted backup/restore round-trip: PASS\n'
printf 'Source and restore use separate temporary Worker cwd stores; no remote Cloudflare command is executed.\n'
