#!/usr/bin/env bash
set -Eeuo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
backup_script="$script_dir/backup-d1.sh"
verify_script="$script_dir/verify-d1-backup.sh"
restore_script="$script_dir/restore-d1-local.sh"
test_root="$(mktemp -d)"
trap 'rm -rf -- "$test_root"' EXIT

mock_bin="$test_root/bin"
backup_dir="$test_root/encrypted-backups"
mkdir -p "$mock_bin" "$backup_dir"

cat >"$mock_bin/npx" <<'MOCK_NPX'
#!/usr/bin/env bash
set -Eeuo pipefail
[[ "$1" == "--no-install" && "$2" == "wrangler" ]]
shift 2
printf '%s\n' "$*" >>"${MOCK_WRANGLER_TRACE:?}"
case "$*" in
  "d1 info teamwork-test")
    printf 'version: production\n'
    ;;
  "d1 time-travel info teamwork-test")
    printf "The current bookmark is '00000085-0000024c-00004c6d-8e61117bf38d7adb71b934ebbf891683'\n"
    ;;
  "d1 migrations list teamwork-test --remote")
    printf '0001_identity.sql applied\n0002_organization_rbac.sql applied\n'
    ;;
  *)
    if [[ "$1" == "d1" && "$2" == "export" && "$3" == "teamwork-test" ]]; then
      shift 3
      output=""
      remote=0
      while [[ $# -gt 0 ]]; do
        case "$1" in
          --remote) remote=1; shift ;;
          --output) output="$2"; shift 2 ;;
          *) printf 'Unexpected Wrangler export argument: %s\n' "$1" >&2; exit 8 ;;
        esac
      done
      [[ "$remote" -eq 1 && -n "$output" && -f "${MOCK_SQL_FIXTURE:?}" ]]
      cp -- "$MOCK_SQL_FIXTURE" "$output"
    elif [[ "$1" == "d1" && "$2" == "execute" && "$3" == "teamwork-test" ]]; then
      shift 3
      local_flag=0
      persist_dir=""
      sql_file=""
      sql_command=""
      while [[ $# -gt 0 ]]; do
        case "$1" in
          --local) local_flag=$((local_flag + 1)); shift ;;
          --remote|--preview) printf 'Remote D1 is forbidden in this test.\n' >&2; exit 9 ;;
          --persist-to) persist_dir="$2"; shift 2 ;;
          --file) sql_file="$2"; shift 2 ;;
          --command) sql_command="$2"; shift 2 ;;
          *) printf 'Unexpected Wrangler execute argument: %s\n' "$1" >&2; exit 10 ;;
        esac
      done
      [[ "$local_flag" -eq 1 && -d "$persist_dir" ]]
      if [[ -n "$sql_file" ]]; then
        [[ -s "$sql_file" ]]
        grep -Fq 'CREATE TABLE users' "$sql_file"
        grep -Fq "INSERT INTO users (id, username) VALUES (7, 'worker-07')" "$sql_file"
        printf 'Local SQL import accepted.\n'
      else
        [[ "$sql_command" == *"sqlite_schema"* ]]
        printf 'table_count: 1\n'
      fi
    else
      printf 'Unexpected mocked Wrangler invocation: %s\n' "$*" >&2
      exit 11
    fi
    ;;
esac
MOCK_NPX
chmod 700 "$mock_bin/npx"

identity="$test_root/identity.key"
age-keygen -o "$identity" >/dev/null 2>&1
chmod 600 "$identity"
recipient="$(age-keygen -y "$identity" | grep -Eo 'age1[0-9a-z]+' | tail -n 1)"
[[ "$recipient" =~ ^age1[0-9a-z]+$ ]]

fixture_sql="$test_root/fixture.sql"
cat >"$fixture_sql" <<'SQL'
CREATE TABLE users (id INTEGER PRIMARY KEY, username TEXT NOT NULL);
INSERT INTO users (id, username) VALUES (7, 'worker-07');
SQL
chmod 600 "$fixture_sql"

trace="$test_root/wrangler.trace"
: >"$trace"
PATH="$mock_bin:$PATH" \
  MOCK_WRANGLER_TRACE="$trace" \
  MOCK_SQL_FIXTURE="$fixture_sql" \
  AGE_RECIPIENT="$recipient" \
  AGE_IDENTITY_FILE="$identity" \
  BACKUP_DIR="$backup_dir" \
  CONFIRM_D1_EXPORT_DOWNTIME=yes \
  bash "$backup_script" teamwork-test >"$test_root/backup.log"

encrypted_file="$(find "$backup_dir" -maxdepth 1 -type f -name '*.sql.age' -print -quit)"
manifest_file="$(find "$backup_dir" -maxdepth 1 -type f -name '*.manifest.txt' -print -quit)"
[[ -n "$encrypted_file" && -s "$encrypted_file" && -n "$manifest_file" ]]
[[ "$(stat -c '%a' "$encrypted_file")" == "600" ]]
grep -q '^encryption=age$' "$manifest_file"
grep -q '^encryption_verified=true$' "$manifest_file"
grep -q '^plaintext_sha256=' "$manifest_file"
grep -q '^ciphertext_sha256=' "$manifest_file"
[[ -z "$(find "$backup_dir" -maxdepth 1 -type f -name '*.sql' -print -quit)" ]]

PATH="$mock_bin:$PATH" AGE_IDENTITY_FILE="$identity" \
  bash "$verify_script" "$encrypted_file" "$manifest_file" >"$test_root/verify.log"
grep -q 'D1 encrypted backup verification: PASS' "$test_root/verify.log"

PATH="$mock_bin:$PATH" \
  MOCK_WRANGLER_TRACE="$trace" \
  AGE_IDENTITY_FILE="$identity" \
  RESTORE_TMPDIR="$test_root/restores" \
  KEEP_LOCAL_RESTORE=no \
  bash "$restore_script" teamwork-test "$encrypted_file" "$manifest_file" >"$test_root/restore.log"
grep -q 'Local SQL import accepted' "$test_root/restore.log"
grep -q 'Wrangler D1 --local 操作' "$test_root/restore.log"
[[ -d "$test_root/restores" ]]
[[ -z "$(find "$test_root/restores" -mindepth 1 -print -quit)" ]]

tampered_file="$test_root/tampered.sql.age"
cp -- "$encrypted_file" "$tampered_file"
printf 'tamper' >>"$tampered_file"
if PATH="$mock_bin:$PATH" AGE_IDENTITY_FILE="$identity" \
  bash "$verify_script" "$tampered_file" "$manifest_file" >"$test_root/tampered.log" 2>&1; then
  printf 'Expected modified ciphertext to fail verification.\n' >&2
  exit 1
fi

wrong_identity="$test_root/wrong-identity.key"
age-keygen -o "$wrong_identity" >/dev/null 2>&1
chmod 600 "$wrong_identity"
if PATH="$mock_bin:$PATH" AGE_IDENTITY_FILE="$wrong_identity" \
  bash "$verify_script" "$encrypted_file" "$manifest_file" >"$test_root/wrong-identity.log" 2>&1; then
  printf 'Expected a different Age identity to fail decryption.\n' >&2
  exit 1
fi

if grep '^d1 execute ' "$trace" | grep -q -- '--remote'; then
  printf 'Restore attempted a remote D1 command.\n' >&2
  exit 1
fi

printf 'D1 real Age encryption, verification and local restore integration: PASS\n'
