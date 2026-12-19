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
SQL

(cd "$source_worker" && "$real_npx" --no-install wrangler d1 migrations apply DB --local --yes)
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
  (cd "$cwd" && "$real_npx" --no-install wrangler d1 execute DB --local \
    --command 'SELECT id, marker FROM backup_restore_fixture ORDER BY id' --json) |
    node -e '
      let input = "";
      process.stdin.on("data", (chunk) => input += chunk);
      process.stdin.on("end", () => {
        const parsed = JSON.parse(input);
        const batches = Array.isArray(parsed) ? parsed : [parsed];
        const rows = batches.flatMap((batch) => batch.results ?? []);
        process.stdout.write(JSON.stringify(rows));
      });
    '
}

source_snapshot="$(snapshot "$source_worker")"
restored_snapshot="$(snapshot "$restore_worker")"
[[ "$source_snapshot" == "$restored_snapshot" ]] || {
  printf 'Local D1 backup round-trip mismatch.\nSource: %s\nRestored: %s\n' "$source_snapshot" "$restored_snapshot" >&2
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
