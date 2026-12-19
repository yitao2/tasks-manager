#!/usr/bin/env bash
set -Eeuo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
restore_script="$script_dir/restore-d1-local.sh"
verify_script="$script_dir/verify-d1-backup.sh"
test_root="$(mktemp -d)"
trap 'rm -rf -- "$test_root"' EXIT

mock_bin="$test_root/bin"
backup_dir="$test_root/backup"
mkdir -p "$mock_bin" "$backup_dir"

cat >"$mock_bin/age" <<'MOCK_AGE'
#!/usr/bin/env bash
set -Eeuo pipefail
[[ "$1" == "--decrypt" && "$2" == "--identity" && -f "$3" && -f "$4" ]]
cat -- "${MOCK_AGE_PLAINTEXT:?}"
MOCK_AGE

cat >"$mock_bin/npx" <<'MOCK_NPX'
#!/usr/bin/env bash
set -Eeuo pipefail
[[ "$1" == "--no-install" && "$2" == "wrangler" ]]
shift 2
[[ "$1" == "d1" && "$2" == "execute" ]] || {
  printf 'Unexpected Wrangler command: %s\n' "$*" >&2
  exit 9
}
shift 2
database="$1"
shift
[[ "$database" == "${MOCK_EXPECTED_DATABASE:-teamwork-test}" ]]
local_flag=0
persist_dir=""
sql_file=""
sql_command=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --local)
      local_flag=$((local_flag + 1))
      shift
      ;;
    --remote|--preview)
      printf 'Remote/preview D1 mode is forbidden in local restore tests.\n' >&2
      exit 8
      ;;
    --persist-to)
      persist_dir="$2"
      shift 2
      ;;
    --file)
      sql_file="$2"
      shift 2
      ;;
    --command)
      sql_command="$2"
      shift 2
      ;;
    *)
      printf 'Unexpected Wrangler argument: %s\n' "$1" >&2
      exit 7
      ;;
  esac
done
[[ "$local_flag" -eq 1 && -n "$persist_dir" && -d "$persist_dir" ]]
printf '%s|%s|%s|%s\n' "$database" "$local_flag" "$persist_dir" "${sql_file:-$sql_command}" >>"${MOCK_WRANGLER_TRACE:?}"
if [[ -n "$sql_file" ]]; then
  [[ -f "$sql_file" ]]
  grep -q 'CREATE TABLE users' "$sql_file"
  if [[ "${MOCK_FAIL_IMPORT:-0}" == "1" ]]; then
    exit 6
  fi
  printf 'Executed local SQL import\n'
else
  [[ "$sql_command" == *"sqlite_schema"* ]]
  printf 'table_count: 1\n'
fi
MOCK_NPX

chmod 700 "$mock_bin/age" "$mock_bin/npx"
identity="$test_root/identity.key"
printf 'MOCK AGE IDENTITY\n' >"$identity"
chmod 600 "$identity"

plain_sql="$test_root/fixture.sql"
cat >"$plain_sql" <<'SQL'
CREATE TABLE users (id INTEGER PRIMARY KEY, username TEXT NOT NULL);
INSERT INTO users (id, username) VALUES (7, 'worker-07');
SQL
chmod 600 "$plain_sql"
encrypted_file="$backup_dir/backup.sql.age"
printf 'mock encrypted backup payload\n' >"$encrypted_file"
cipher_hash="$(sha256sum "$encrypted_file" | awk '{print $1}')"
cipher_bytes="$(stat -c '%s' "$encrypted_file")"
plain_hash="$(sha256sum "$plain_sql" | awk '{print $1}')"
cat >"$backup_dir/backup.manifest.txt" <<MANIFEST
format=teamwork-d1-encrypted-sql-v1
database_name=teamwork-test
created_at_utc=20261219T100000Z
d1_backend=production
time_travel_bookmark=00000085-0000024c-00004c6d-8e61117bf38d7adb71b934ebbf891683
migration_ledger_sha256=$(printf 'a%.0s' {1..64})
plaintext_sha256=$plain_hash
plaintext_bytes=$(stat -c '%s' "$plain_sql")
ciphertext_sha256=$cipher_hash
ciphertext_bytes=$cipher_bytes
encryption=age
encryption_verified=true
MANIFEST
chmod 600 "$backup_dir/backup.manifest.txt"

trace="$test_root/wrangler.trace"
: >"$trace"
restore_base="$test_root/restores"

# Successful import must call Wrangler only with --local and clean the temp store by default.
PATH="$mock_bin:$PATH" \
  MOCK_AGE_PLAINTEXT="$plain_sql" \
  MOCK_WRANGLER_TRACE="$trace" \
  AGE_IDENTITY_FILE="$identity" \
  RESTORE_TMPDIR="$restore_base" \
  KEEP_LOCAL_RESTORE=no \
  bash "$restore_script" teamwork-test "$encrypted_file" "$backup_dir/backup.manifest.txt" >"$test_root/success.log"
[[ "$(wc -l <"$trace")" -eq 2 ]]
grep -q '|1|' "$trace"
! grep -q -- '--remote' "$trace"
grep -q 'LOCAL D1 store' "$test_root/success.log" || grep -q 'only Wrangler D1 --local' "$test_root/success.log"
[[ -d "$restore_base" ]]
[[ -z "$(find "$restore_base" -mindepth 1 -print -quit)" ]]

# KEEP_LOCAL_RESTORE=yes preserves the local D1 store, but never the decrypted SQL.
keep_base="$test_root/keep-restores"
: >"$trace"
PATH="$mock_bin:$PATH" \
  MOCK_AGE_PLAINTEXT="$plain_sql" \
  MOCK_WRANGLER_TRACE="$trace" \
  AGE_IDENTITY_FILE="$identity" \
  RESTORE_TMPDIR="$keep_base" \
  KEEP_LOCAL_RESTORE=yes \
  bash "$restore_script" teamwork-test "$encrypted_file" "$backup_dir/backup.manifest.txt" >"$test_root/keep.log"
kept_dir="$(find "$keep_base" -mindepth 1 -maxdepth 1 -type d -name 'teamwork-local-restore.*' -print -quit)"
[[ -n "$kept_dir" && -d "$kept_dir/d1-persist" ]]
[[ ! -e "$kept_dir/restore.sql" ]]
grep -q '本地恢复演练完成，数据目录保留' "$test_root/keep.log"

# A mismatched database name must be rejected before any Wrangler command.
: >"$trace"
if PATH="$mock_bin:$PATH" \
  MOCK_AGE_PLAINTEXT="$plain_sql" \
  MOCK_WRANGLER_TRACE="$trace" \
  AGE_IDENTITY_FILE="$identity" \
  RESTORE_TMPDIR="$test_root/mismatch-restores" \
  bash "$restore_script" another-database "$encrypted_file" "$backup_dir/backup.manifest.txt" >"$test_root/mismatch.log" 2>&1; then
  printf 'Expected a mismatched database name to be rejected.\n' >&2
  exit 1
fi
[[ ! -s "$trace" ]]
[[ ! -e "$test_root/mismatch-restores" ]]

# A plaintext hash mismatch must be rejected before any Wrangler command.
bad_manifest="$test_root/bad-hash.manifest.txt"
sed 's/^plaintext_sha256=.*/plaintext_sha256=0000000000000000000000000000000000000000000000000000000000000000/' \
  "$backup_dir/backup.manifest.txt" >"$bad_manifest"
: >"$trace"
if PATH="$mock_bin:$PATH" \
  MOCK_AGE_PLAINTEXT="$plain_sql" \
  MOCK_WRANGLER_TRACE="$trace" \
  AGE_IDENTITY_FILE="$identity" \
  RESTORE_TMPDIR="$test_root/bad-hash-restores" \
  bash "$restore_script" teamwork-test "$encrypted_file" "$bad_manifest" >"$test_root/bad-hash.log" 2>&1; then
  printf 'Expected a bad plaintext hash to be rejected.\n' >&2
  exit 1
fi
[[ ! -s "$trace" ]]
[[ ! -e "$test_root/bad-hash-restores" ]]

# A local import failure must clean decrypted SQL and the isolated D1 store.
failed_base="$test_root/failed-restores"
: >"$trace"
if PATH="$mock_bin:$PATH" \
  MOCK_AGE_PLAINTEXT="$plain_sql" \
  MOCK_WRANGLER_TRACE="$trace" \
  MOCK_FAIL_IMPORT=1 \
  AGE_IDENTITY_FILE="$identity" \
  RESTORE_TMPDIR="$failed_base" \
  KEEP_LOCAL_RESTORE=no \
  bash "$restore_script" teamwork-test "$encrypted_file" "$backup_dir/backup.manifest.txt" >"$test_root/import-failure.log" 2>&1; then
  printf 'Expected the mocked local D1 import to fail.\n' >&2
  exit 1
fi
[[ -d "$failed_base" ]]
[[ -z "$(find "$failed_base" -mindepth 1 -print -quit)" ]]

# KEEP_LOCAL_RESTORE=yes must still clean an incomplete restore after import failure.
failed_keep_base="$test_root/failed-keep-restores"
: >"$trace"
if PATH="$mock_bin:$PATH" \
  MOCK_AGE_PLAINTEXT="$plain_sql" \
  MOCK_WRANGLER_TRACE="$trace" \
  MOCK_FAIL_IMPORT=1 \
  AGE_IDENTITY_FILE="$identity" \
  RESTORE_TMPDIR="$failed_keep_base" \
  KEEP_LOCAL_RESTORE=yes \
  bash "$restore_script" teamwork-test "$encrypted_file" "$backup_dir/backup.manifest.txt" >"$test_root/import-failure-keep.log" 2>&1; then
  printf 'Expected local import with KEEP_LOCAL_RESTORE=yes to fail.\n' >&2
  exit 1
fi
[[ -d "$failed_keep_base" ]]
[[ -z "$(find "$failed_keep_base" -mindepth 1 -print -quit)" ]]

printf 'D1 local restore rehearsal tests: PASS\n'
