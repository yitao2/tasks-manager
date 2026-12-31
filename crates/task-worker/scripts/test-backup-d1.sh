#!/usr/bin/env bash
set -Eeuo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
backup_script="$script_dir/backup-d1.sh"
verify_script="$script_dir/verify-d1-backup.sh"
repo_root="$(cd "$script_dir/../../.." && pwd -P)"
test_root="$(mktemp -d)"
repo_identity=""
repo_artifact_dir=""
cleanup_test() {
  rm -rf -- "$test_root"
  if [[ -n "$repo_identity" ]]; then
    rm -f -- "$repo_identity"
  fi
  if [[ -n "$repo_artifact_dir" ]]; then
    rm -rf -- "$repo_artifact_dir"
  fi
}
trap cleanup_test EXIT

mock_bin="$test_root/bin"
backup_dir="$test_root/backups"
mkdir -p "$mock_bin" "$backup_dir"

cat >"$mock_bin/npx" <<'MOCK_NPX'
#!/usr/bin/env bash
set -Eeuo pipefail
[[ "$1" == "--no-install" && "$2" == "wrangler" ]]
shift 2
printf '%s\n' "$*" >>"${MOCK_WRANGLER_TRACE:?}"
case "$*" in
  "d1 info teamwork-test")
    case "${MOCK_D1_VERSION:-production}" in
      missing) printf 'name: teamwork-test\ndatabase_size: 475 kB\n' ;;
      *) printf 'version: %s\n' "${MOCK_D1_VERSION:-production}" ;;
    esac
    ;;
  "d1 time-travel info teamwork-test")
    if [[ "${MOCK_D1_NO_BOOKMARK:-0}" == "1" ]]; then
      printf 'No bookmark available\n'
    else
      printf "The current bookmark is '00000085-0000024c-00004c6d-8e61117bf38d7adb71b934ebbf891683'\n"
    fi
    ;;
  "d1 migrations list teamwork-test --remote")
    printf '0001_identity.sql applied\n0002_organization_rbac.sql applied\n'
    ;;
  *)
    if [[ "$1" == "d1" && "$2" == "export" ]]; then
      shift 2
      database="$1"
      shift
      [[ "$database" == "teamwork-test" ]]
      output=""
      while [[ $# -gt 0 ]]; do
        if [[ "$1" == "--output" ]]; then
          output="$2"
          shift 2
        else
          shift
        fi
      done
      [[ -n "$output" ]]
      printf 'CREATE TABLE users(id INTEGER PRIMARY KEY);\nINSERT INTO users VALUES (7);\n' >"$output"
    else
      printf 'Unexpected mocked Wrangler invocation: %s\n' "$*" >&2
      exit 9
    fi
    ;;
esac
MOCK_NPX

cat >"$mock_bin/age" <<'MOCK_AGE'
#!/usr/bin/env bash
set -Eeuo pipefail
if [[ "$1" == "--recipient" ]]; then
  [[ "$2" == "age1testrecipient" && "$3" == "--output" ]]
  cp -- "$5" "$4"
elif [[ "$1" == "--decrypt" ]]; then
  [[ "$2" == "--identity" && -f "$3" ]]
  if [[ "${MOCK_AGE_TAMPER:-0}" == "1" ]]; then
    printf 'tampered backup payload\n'
  else
    cat -- "$4"
  fi
else
  printf 'Unexpected mocked age invocation\n' >&2
  exit 8
fi
MOCK_AGE

cat >"$mock_bin/mv" <<'MOCK_MV'
#!/usr/bin/env bash
set -Eeuo pipefail
if [[ "${MOCK_FAIL_MANIFEST_MOVE:-0}" == "1" && "${2:-}" == */manifest.txt ]]; then
  exit 1
fi
exec /usr/bin/mv "$@"
MOCK_MV

chmod 700 "$mock_bin/npx" "$mock_bin/age" "$mock_bin/mv"
identity="$test_root/identity.key"
printf 'MOCK AGE IDENTITY\n' >"$identity"
chmod 600 "$identity"
trace="$test_root/wrangler.trace"
: >"$trace"

run_backup() {
  PATH="$mock_bin:$PATH" \
    MOCK_WRANGLER_TRACE="$trace" \
    AGE_RECIPIENT=age1testrecipient \
    AGE_IDENTITY_FILE="$identity" \
    BACKUP_DIR="$backup_dir" \
    CONFIRM_D1_EXPORT_DOWNTIME=yes \
    bash "$backup_script" teamwork-test
}

# 正常路径：导出、加密、解密校验、manifest 和明文清理。
run_backup >"$test_root/success.log"
encrypted_file="$(find "$backup_dir" -maxdepth 1 -name '*.sql.age' -print -quit)"
manifest_file="$(find "$backup_dir" -maxdepth 1 -name '*.manifest.txt' -print -quit)"
[[ -n "$encrypted_file" && -s "$encrypted_file" && -n "$manifest_file" ]]
grep -q '^d1_backend=production$' "$manifest_file"
grep -q '^time_travel_bookmark=00000085-0000024c-00004c6d-8e61117bf38d7adb71b934ebbf891683$' "$manifest_file"
grep -q '^encryption_verified=true$' "$manifest_file"
[[ "$(stat -c '%a' "$encrypted_file")" == "600" ]]
backup_basename="$(basename "$encrypted_file")"
[[ "$backup_basename" =~ ^teamwork-teamwork-test-[0-9]{8}T[0-9]{6}Z-[0-9]+\.sql\.age$ ]]
PATH="$mock_bin:$PATH" AGE_IDENTITY_FILE="$identity" bash "$verify_script" "$encrypted_file" "$manifest_file" >"$test_root/verify.log"
grep -q 'D1 encrypted backup verification: PASS' "$test_root/verify.log"

# 私钥必须与备份文件分开存放。
same_dir_identity="$backup_dir/.age-identity-test"
printf 'MOCK AGE IDENTITY\n' >"$same_dir_identity"
chmod 600 "$same_dir_identity"
if PATH="$mock_bin:$PATH" AGE_IDENTITY_FILE="$same_dir_identity" bash "$verify_script" "$encrypted_file" "$manifest_file" >"$test_root/same-dir-key.log" 2>&1; then
  printf 'Expected verifier to reject an identity stored beside the backup.\n' >&2
  exit 1
fi
rm -f -- "$same_dir_identity"

# manifest 重复关键字段时必须拒绝，不能采用任意一条覆盖另一条。
duplicate_manifest="$test_root/duplicate.manifest.txt"
cp -- "$manifest_file" "$duplicate_manifest"
printf 'format=unexpected\n' >>"$duplicate_manifest"
if PATH="$mock_bin:$PATH" AGE_IDENTITY_FILE="$identity" bash "$verify_script" "$encrypted_file" "$duplicate_manifest" >"$test_root/duplicate.log" 2>&1; then
  printf 'Expected duplicate manifest fields to be rejected.\n' >&2
  exit 1
fi

# 未知 manifest 字段也必须被拒绝。
unknown_manifest="$test_root/unknown.manifest.txt"
cp -- "$manifest_file" "$unknown_manifest"
printf 'unexpected_field=value\n' >>"$unknown_manifest"
if PATH="$mock_bin:$PATH" AGE_IDENTITY_FILE="$identity" bash "$verify_script" "$encrypted_file" "$unknown_manifest" >"$test_root/unknown.log" 2>&1; then
  printf 'Expected unknown manifest fields to be rejected.\n' >&2
  exit 1
fi

# 密文被改动时，独立 verifier 必须在解密前拒绝.
corrupt_file="$test_root/corrupt.sql.age"
cp -- "$encrypted_file" "$corrupt_file"
printf 'tamper' >>"$corrupt_file"
if PATH="$mock_bin:$PATH" AGE_IDENTITY_FILE="$identity" bash "$verify_script" "$corrupt_file" "$manifest_file" >"$test_root/corrupt.log" 2>&1; then
  printf 'Expected a modified ciphertext to fail verification.\n' >&2
  exit 1
fi

[[ -z "$(find "$backup_dir" -maxdepth 2 -name '*.sql' -print -quit)" ]]
[[ -z "$(find "$backup_dir" -mindepth 1 -maxdepth 1 -name '.backup-tmp.*' -print -quit)" ]]

# 新版 Wrangler 会在 info 输出中隐藏 version；匹配的 D1 名称加上成功解析的
# Time Travel bookmark 仍可作为生产后端的 fail-closed 证据。
versionless_dir="$test_root/versionless-info"
mkdir -p "$versionless_dir"
PATH="$mock_bin:$PATH" MOCK_WRANGLER_TRACE="$test_root/versionless.trace" MOCK_D1_VERSION=missing \
  AGE_RECIPIENT=age1testrecipient AGE_IDENTITY_FILE="$identity" BACKUP_DIR="$versionless_dir" \
  CONFIRM_D1_EXPORT_DOWNTIME=yes bash "$backup_script" teamwork-test >"$test_root/versionless.log"
[[ -n "$(find "$versionless_dir" -name '*.sql.age' -print -quit)" ]]

# alpha backend 必须 fail closed，且不能调用 export。
alpha_dir="$test_root/alpha"
alpha_trace="$test_root/alpha.trace"
mkdir -p "$alpha_dir"
: >"$alpha_trace"
if PATH="$mock_bin:$PATH" MOCK_WRANGLER_TRACE="$alpha_trace" MOCK_D1_VERSION=alpha \
  AGE_RECIPIENT=age1testrecipient AGE_IDENTITY_FILE="$identity" BACKUP_DIR="$alpha_dir" \
  CONFIRM_D1_EXPORT_DOWNTIME=yes bash "$backup_script" teamwork-test >"$test_root/alpha.log" 2>&1; then
  printf 'Expected alpha backend to be rejected.\n' >&2
  exit 1
fi
! grep -q '^d1 export ' "$alpha_trace"
[[ -z "$(find "$alpha_dir" -name '*.sql.age' -print -quit)" ]]

# 无 Time Travel bookmark 时必须在导出前拒绝。
bookmark_dir="$test_root/no-bookmark"
bookmark_trace="$test_root/bookmark.trace"
mkdir -p "$bookmark_dir"
: >"$bookmark_trace"
if PATH="$mock_bin:$PATH" MOCK_WRANGLER_TRACE="$bookmark_trace" MOCK_D1_NO_BOOKMARK=1 \
  AGE_RECIPIENT=age1testrecipient AGE_IDENTITY_FILE="$identity" BACKUP_DIR="$bookmark_dir" \
  CONFIRM_D1_EXPORT_DOWNTIME=yes bash "$backup_script" teamwork-test >"$test_root/bookmark.log" 2>&1; then
  printf 'Expected a missing Time Travel bookmark to be rejected.\n' >&2
  exit 1
fi
! grep -q '^d1 export ' "$bookmark_trace"
[[ -z "$(find "$bookmark_dir" -name '*.sql.age' -print -quit)" ]]

# 无法解密/哈希不一致时，不得保留产物。
tampered_dir="$test_root/tampered"
mkdir -p "$tampered_dir"
tampered_trace="$test_root/tampered.trace"
: >"$tampered_trace"
if PATH="$mock_bin:$PATH" MOCK_WRANGLER_TRACE="$tampered_trace" MOCK_AGE_TAMPER=1 \
  AGE_RECIPIENT=age1testrecipient AGE_IDENTITY_FILE="$identity" BACKUP_DIR="$tampered_dir" \
  CONFIRM_D1_EXPORT_DOWNTIME=yes bash "$backup_script" teamwork-test >"$test_root/tampered.log" 2>&1; then
  printf 'Expected tampered encryption output to be rejected.\n' >&2
  exit 1
fi
[[ -z "$(find "$tampered_dir" -name '*.sql.age' -print -quit)" ]]
[[ -z "$(find "$tampered_dir" -name '.backup-tmp.*' -print -quit)" ]]

# manifest 最终写入失败时，不得留下没有 manifest 的孤立密文。
manifest_fail_dir="$test_root/manifest-failure"
mkdir -p "$manifest_fail_dir"
manifest_fail_trace="$test_root/manifest-failure.trace"
: >"$manifest_fail_trace"
if PATH="$mock_bin:$PATH" MOCK_WRANGLER_TRACE="$manifest_fail_trace" MOCK_FAIL_MANIFEST_MOVE=1 \
  AGE_RECIPIENT=age1testrecipient AGE_IDENTITY_FILE="$identity" BACKUP_DIR="$manifest_fail_dir" \
  CONFIRM_D1_EXPORT_DOWNTIME=yes bash "$backup_script" teamwork-test >"$test_root/manifest-failure.log" 2>&1; then
  printf 'Expected manifest finalization to fail.\\n' >&2
  exit 1
fi
[[ -z "$(find "$manifest_fail_dir" -name '*.sql.age' -print -quit)" ]]
[[ -z "$(find "$manifest_fail_dir" -name '*.manifest.txt' -print -quit)" ]]
[[ -z "$(find "$manifest_fail_dir" -name '.backup-tmp.*' -print -quit)" ]]

# 备份目录位于仓库内时，必须在创建目录前拒绝。
repo_backup_dir="$repo_root/.tmp-backup-test-$$"
repo_path_trace="$test_root/repo-path.trace"
: >"$repo_path_trace"
if PATH="$mock_bin:$PATH" MOCK_WRANGLER_TRACE="$repo_path_trace" \
  AGE_RECIPIENT=age1testrecipient AGE_IDENTITY_FILE="$identity" BACKUP_DIR="$repo_backup_dir" \
  CONFIRM_D1_EXPORT_DOWNTIME=yes bash "$backup_script" teamwork-test >"$test_root/repo-path.log" 2>&1; then
  printf 'Expected repository backup path to be rejected.\n' >&2
  exit 1
fi
[[ ! -e "$repo_backup_dir" ]]

# Age 私钥不能放在备份输出目录中；必须在 Wrangler export 前拒绝。
same_dir_backup="$test_root/same-dir-backup"
mkdir -p "$same_dir_backup"
same_dir_backup_identity="$same_dir_backup/identity.key"
printf 'MOCK AGE IDENTITY\\n' >"$same_dir_backup_identity"
chmod 600 "$same_dir_backup_identity"
same_dir_trace="$test_root/same-dir-backup.trace"
: >"$same_dir_trace"
if PATH="$mock_bin:$PATH" MOCK_WRANGLER_TRACE="$same_dir_trace" \
  AGE_RECIPIENT=age1testrecipient AGE_IDENTITY_FILE="$same_dir_backup_identity" BACKUP_DIR="$same_dir_backup" \
  CONFIRM_D1_EXPORT_DOWNTIME=yes bash "$backup_script" teamwork-test >"$test_root/same-dir-backup.log" 2>&1; then
  printf 'Expected backup script to reject identity inside backup output directory.\\n' >&2
  exit 1
fi
! grep -q '^d1 export ' "$same_dir_trace"
[[ -f "$same_dir_backup_identity" ]]

# Age 私钥位于 Git 仓库内时，备份与核验都必须拒绝。
repo_identity="$repo_root/.tmp-age-key-test-$(basename "$test_root")"
printf 'MOCK AGE IDENTITY\n' >"$repo_identity"
chmod 600 "$repo_identity"
repo_key_backup_dir="$test_root/repo-key-backup"
if PATH="$mock_bin:$PATH" MOCK_WRANGLER_TRACE="$repo_path_trace" \
  AGE_RECIPIENT=age1testrecipient AGE_IDENTITY_FILE="$repo_identity" BACKUP_DIR="$repo_key_backup_dir" \
  CONFIRM_D1_EXPORT_DOWNTIME=yes bash "$backup_script" teamwork-test >"$test_root/repo-key.log" 2>&1; then
  printf 'Expected an Age identity inside the repository to be rejected.\n' >&2
  exit 1
fi
[[ ! -e "$repo_key_backup_dir" ]]

if PATH="$mock_bin:$PATH" AGE_IDENTITY_FILE="$repo_identity" bash "$verify_script" "$encrypted_file" "$manifest_file" >"$test_root/repo-key-verify.log" 2>&1; then
  printf 'Expected verifier to reject an Age identity inside the repository.\n' >&2
  exit 1
fi

# 密文和 manifest 如果被放进 Git 仓库，也必须拒绝核验。
repo_artifact_dir="$repo_root/.tmp-backup-verify-$(basename "$test_root")"
mkdir -p "$repo_artifact_dir"
cp -- "$encrypted_file" "$repo_artifact_dir/backup.sql.age"
cp -- "$manifest_file" "$repo_artifact_dir/backup.manifest.txt"
if PATH="$mock_bin:$PATH" AGE_IDENTITY_FILE="$identity" bash "$verify_script" \
  "$repo_artifact_dir/backup.sql.age" "$repo_artifact_dir/backup.manifest.txt" >"$test_root/repo-artifact.log" 2>&1; then
  printf 'Expected verifier to reject backup artifacts inside the repository.\n' >&2
  exit 1
fi

printf 'D1 encrypted backup script tests: PASS\n'
