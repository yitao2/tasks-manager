#!/usr/bin/env bash
set -Eeuo pipefail
umask 077

die() {
  printf 'ERROR: %s\n' "$*" >&2
  exit 1
}

usage() {
  cat >&2 <<'USAGE'
Usage:
  AGE_IDENTITY_FILE="$HOME/.config/age/tasks-manager-backup.key" \
  bash scripts/restore-d1-local.sh <database-name> <encrypted.sql.age> <manifest.txt>

This command restores only into a fresh, isolated LOCAL Wrangler D1 store.
It never passes --remote, --preview, or a Cloudflare API operation.
Set KEEP_LOCAL_RESTORE=yes to preserve the local database directory for inspection.
USAGE
}

[[ $# -eq 3 ]] || { usage; exit 2; }

database_name="$1"
[[ "$database_name" =~ ^[A-Za-z0-9][A-Za-z0-9._-]{0,62}$ ]] || die "数据库名称格式无效。"

encrypted_file="$(realpath -e "$2")"
manifest_file="$(realpath -e "$3")"
[[ -f "$encrypted_file" && -f "$manifest_file" ]] || die "密文或 manifest 必须是普通文件。"
[[ "$encrypted_file" != "$manifest_file" ]] || die "密文和 manifest 必须是不同文件。"

AGE_IDENTITY_FILE="${AGE_IDENTITY_FILE:-}"
[[ -n "$AGE_IDENTITY_FILE" && -f "$AGE_IDENTITY_FILE" ]] || die "必须提供 AGE_IDENTITY_FILE。"
AGE_IDENTITY_FILE="$(realpath -e "$AGE_IDENTITY_FILE")"
identity_mode="$(stat -c '%a' "$AGE_IDENTITY_FILE")"
case "$identity_mode" in
  400|600) ;;
  *) die "Age 私钥文件权限必须为 400 或 600，当前为 $identity_mode。" ;;
esac

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
worker_dir="$(cd "$script_dir/.." && pwd -P)"
repo_root="$(cd "$worker_dir/../.." && pwd -P)"
for protected_path in "$encrypted_file" "$manifest_file" "$AGE_IDENTITY_FILE"; do
  case "$protected_path" in
    "$repo_root/"*) die "备份文件、manifest 和私钥必须位于 Git 仓库之外。" ;;
  esac
done
encrypted_dir="$(dirname "$encrypted_file")"
case "$AGE_IDENTITY_FILE" in
  "$encrypted_dir/"*) die "Age 私钥必须与备份密文分开存储。" ;;
esac

for command_name in npx age sha256sum stat awk realpath mktemp; do
  command -v "$command_name" >/dev/null 2>&1 || die "缺少命令：$command_name"
done

manifest_value() {
  local key="$1"
  awk -F= -v key="$key" '
    $1 == key {
      count++
      value = substr($0, length(key) + 2)
    }
    END {
      if (count != 1 || value == "") {
        exit 1
      }
      print value
    }
  ' "$manifest_file"
}

manifest_database="$(manifest_value database_name)" || die "无法读取 manifest database_name。"
expected_plain_hash="$(manifest_value plaintext_sha256)" || die "无法读取 manifest plaintext_sha256。"
[[ "$manifest_database" == "$database_name" ]] || die "指定数据库名与备份 manifest 不一致。"
[[ "$expected_plain_hash" =~ ^[a-f0-9]{64}$ ]] || die "manifest plaintext SHA-256 格式无效。"

# 独立执行完整密文、manifest 和明文摘要核验。
AGE_IDENTITY_FILE="$AGE_IDENTITY_FILE" bash "$script_dir/verify-d1-backup.sh" "$encrypted_file" "$manifest_file"

keep_restore="${KEEP_LOCAL_RESTORE:-no}"
case "$keep_restore" in
  yes|no) ;;
  *) die "KEEP_LOCAL_RESTORE 只允许 yes 或 no。" ;;
esac

restore_base="${RESTORE_TMPDIR:-${TMPDIR:-/tmp}}"
restore_base="$(realpath -m "$restore_base")"
case "$restore_base/" in
  "$repo_root/"*) die "本地恢复目录不能位于 Git 仓库内。" ;;
esac
[[ -d "$restore_base" ]] || mkdir -p "$restore_base"

restore_dir="$(mktemp -d "$restore_base/teamwork-local-restore.XXXXXXXX")"
restore_dir="$(realpath -e "$restore_dir")"
chmod 700 "$restore_dir"
plain_sql="$restore_dir/restore.sql"
persist_dir="$restore_dir/d1-persist"
restore_success=0

cleanup() {
  rm -f -- "$plain_sql"
  if [[ "$keep_restore" == "no" || "$restore_success" -ne 1 ]]; then
    rm -rf -- "$restore_dir"
  fi
}
trap cleanup EXIT

mkdir -p "$persist_dir"
chmod 700 "$persist_dir"

printf '解密备份到受限临时目录……\n'
age --decrypt --identity "$AGE_IDENTITY_FILE" "$encrypted_file" >"$plain_sql"
chmod 600 "$plain_sql"
actual_plain_hash="$(sha256sum "$plain_sql" | awk '{print $1}')"
[[ "$actual_plain_hash" == "$expected_plain_hash" ]] || die "解密后的 SQL SHA-256 不匹配。"

wrangler() {
  (cd "$worker_dir" && npx --no-install wrangler "$@")
}

printf '将备份导入隔离的本地 D1 store（强制 --local）……\n'
wrangler d1 execute "$database_name" --local --persist-to "$persist_dir" --file "$plain_sql"

printf '验证本地 D1 可查询……\n'
verification_output="$(wrangler d1 execute "$database_name" --local --persist-to "$persist_dir" --command "SELECT COUNT(*) AS table_count FROM sqlite_schema WHERE type = 'table';" 2>&1)" \
  || {
    printf '%s\n' "$verification_output" >&2
    die "本地 D1 恢复后的 schema 查询失败。"
  }
printf '%s\n' "$verification_output"

restore_success=1
if [[ "$keep_restore" == "yes" ]]; then
  printf '\n本地恢复演练完成，数据目录保留：%s\n' "$restore_dir"
  printf '目录可能包含员工数据；仅保留在受控机器并在检查后安全删除。\n'
else
  printf '\n本地恢复演练完成；本次 SQL 明文和本地 D1 数据目录均已清理。\n'
fi
printf '确认：本脚本只执行 Wrangler D1 --local 操作，没有远程导入或数据库绑定切换。\n'
