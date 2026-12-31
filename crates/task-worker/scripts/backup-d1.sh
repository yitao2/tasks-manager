#!/usr/bin/env bash
set -Eeuo pipefail
umask 077

# This script only exports an operator-selected remote D1 database.
# It never deploys a Worker, applies a migration, imports SQL, or restores D1.

die() {
  printf 'ERROR: %s\n' "$*" >&2
  exit 1
}

usage() {
  cat >&2 <<'USAGE'
Usage:
  AGE_RECIPIENT="age1..." \
  AGE_IDENTITY_FILE="$HOME/.config/age/tasks-manager-backup.key" \
  BACKUP_DIR="/path/to/encrypted-backups" \
  bash scripts/backup-d1.sh <remote-d1-database-name>

Required:
  AGE_RECIPIENT       Age public recipient used to encrypt the SQL export.
  AGE_IDENTITY_FILE   Matching private identity used to verify decryption.

Optional:
  BACKUP_DIR          Destination directory (default: ~/.local/share/tasks-manager/backups).
  CONFIRM_D1_EXPORT_DOWNTIME=yes
                      Skip the interactive confirmation after acknowledging that
                      D1 export may temporarily make the database unavailable.
USAGE
}

[[ $# -eq 1 ]] || {
  usage
  exit 2
}

database_name="$1"
[[ "$database_name" =~ ^[A-Za-z0-9][A-Za-z0-9._-]{0,62}$ ]] \
  || die "数据库名称格式无效。"

AGE_RECIPIENT="${AGE_RECIPIENT:-}"
AGE_IDENTITY_FILE="${AGE_IDENTITY_FILE:-}"
[[ -n "$AGE_RECIPIENT" ]] || die "必须设置 AGE_RECIPIENT。"
[[ -n "$AGE_IDENTITY_FILE" && -f "$AGE_IDENTITY_FILE" ]] \
  || die "必须提供可读取的 AGE_IDENTITY_FILE。"

for command_name in npx age sha256sum stat mktemp date grep tail awk realpath; do
  command -v "$command_name" >/dev/null 2>&1 \
    || die "缺少命令：$command_name"
done

AGE_IDENTITY_FILE="$(realpath -e "$AGE_IDENTITY_FILE")"
identity_mode="$(stat -c '%a' "$AGE_IDENTITY_FILE")"
case "$identity_mode" in
  400|600) ;;
  *) die "Age 私钥文件权限必须为 400 或 600，当前为 $identity_mode。" ;;
esac

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
worker_dir="$(cd "$script_dir/.." && pwd -P)"
repo_root="$(cd "$worker_dir/../.." && pwd -P)"
backup_dir="${BACKUP_DIR:-$HOME/.local/share/tasks-manager/backups}"
backup_dir="$(realpath -m "$backup_dir")"
case "$backup_dir/" in
  "$repo_root/"*) die "备份目录不能位于 Git 仓库内。" ;;
esac
case "$AGE_IDENTITY_FILE" in
  "$repo_root/"*) die "Age 私钥不能存放在 Git 仓库内。" ;;
esac
case "$AGE_IDENTITY_FILE" in
  "$backup_dir/"*) die "Age 私钥不能存放在备份输出目录内。" ;;
esac

# 在创建任何输出目录之前完成全部路径安全检查。
mkdir -p "$backup_dir"
chmod 700 "$backup_dir"

wrangler() {
  (cd "$worker_dir" && npx --no-install wrangler "$@")
}

printf '检查 D1 数据库后端……\n'
database_info="$(wrangler d1 info "$database_name" 2>&1)" \
  || die "无法读取 D1 信息；请确认 Wrangler 已登录且数据库名称正确。"
if grep -Eiq 'version[[:space:]]*:' <<<"$database_info"; then
  if ! grep -Eiq 'version[[:space:]]*:[[:space:]]*production' <<<"$database_info"; then
    printf '%s\n' "$database_info" >&2
    die "D1 明确报告的 backend 不是 production；停止导出。"
  fi
elif ! grep -Fq "$database_name" <<<"$database_info"; then
  printf '%s\n' "$database_info" >&2
  die "D1 info 未报告版本，也未确认目标数据库名称；停止导出。"
fi

printf '读取当前 Time Travel bookmark……\n'
bookmark_info="$(wrangler d1 time-travel info "$database_name" 2>&1)" \
  || die "无法读取 D1 Time Travel bookmark。"
bookmark="$(grep -Eo '[[:xdigit:]]{8}(-[[:xdigit:]]{8}){2}-[[:xdigit:]]{32}' \
  <<<"$bookmark_info" | tail -n 1 || true)"
[[ -n "$bookmark" ]] || {
  printf '%s\n' "$bookmark_info" >&2
  die "未能解析当前 Time Travel bookmark；停止备份并人工核查 Wrangler 输出。"
}

printf '读取已应用 migration ledger……\n'
migration_output="$(wrangler d1 migrations list "$database_name" --remote 2>&1)" \
  || die "读取 D1 migration ledger 失败。"
migration_sha256="$(printf '%s' "$migration_output" | sha256sum | awk '{print $1}')"

if [[ "${CONFIRM_D1_EXPORT_DOWNTIME:-}" != "yes" ]]; then
  printf '\n警告：D1 SQL export 可能在导出期间暂时无法处理查询。\n'
  printf '目标数据库：%s\n' "$database_name"
  printf '当前 Time Travel bookmark：%s\n' "$bookmark"
  read -r -p '确认这是维护窗口并继续？输入 yes：' confirmation
  [[ "$confirmation" == "yes" ]] || die "操作者取消导出。"
fi

timestamp="$(date -u +%Y%m%dT%H%M%SZ)"
base_name="teamwork-${database_name}-${timestamp}-${BASHPID}"
temporary_dir="$(mktemp -d "$backup_dir/.backup-tmp.XXXXXXXX")"
chmod 700 "$temporary_dir"
cleanup() {
  rm -rf -- "$temporary_dir"
}
trap cleanup EXIT

plain_sql="$temporary_dir/$base_name.sql"
encrypted_sql="$temporary_dir/$base_name.sql.age"
final_sql="$backup_dir/$base_name.sql.age"
final_manifest="$backup_dir/$base_name.manifest.txt"
[[ ! -e "$final_sql" && ! -e "$final_manifest" ]] || die "同名备份文件已存在，拒绝覆盖。"
manifest_tmp="$temporary_dir/manifest.txt"

printf '导出 D1 SQL……\n'
wrangler d1 export "$database_name" --remote --output "$plain_sql"
[[ -s "$plain_sql" ]] || die "导出文件不存在或为空。"
chmod 600 "$plain_sql"
plain_bytes="$(stat -c '%s' "$plain_sql")"
plain_sha256="$(sha256sum "$plain_sql" | awk '{print $1}')"

printf '加密 SQL 备份并验证可解密性……\n'
age --recipient "$AGE_RECIPIENT" --output "$encrypted_sql" "$plain_sql"
[[ -s "$encrypted_sql" ]] || die "Age 加密未生成有效文件。"
cipher_sha256="$(sha256sum "$encrypted_sql" | awk '{print $1}')"
cipher_bytes="$(stat -c '%s' "$encrypted_sql")"

decrypted_sha256="$(
  age --decrypt --identity "$AGE_IDENTITY_FILE" "$encrypted_sql" \
    | sha256sum | awk '{print $1}'
)"
[[ "$decrypted_sha256" == "$plain_sha256" ]] \
  || die "解密校验失败；不会保留本次备份。"

cat >"$manifest_tmp" <<MANIFEST
format=teamwork-d1-encrypted-sql-v1
database_name=$database_name
created_at_utc=$timestamp
d1_backend=production
time_travel_bookmark=$bookmark
migration_ledger_sha256=$migration_sha256
plaintext_sha256=$plain_sha256
plaintext_bytes=$plain_bytes
ciphertext_sha256=$cipher_sha256
ciphertext_bytes=$cipher_bytes
encryption=age
encryption_verified=true
MANIFEST
chmod 600 "$manifest_tmp"

mv -- "$encrypted_sql" "$final_sql"
if ! mv -- "$manifest_tmp" "$final_manifest"; then
  rm -f -- "$final_sql"
  die "无法写入备份 manifest；已删除本次密文产物。"
fi
rm -f -- "$plain_sql"

printf '\n备份完成：\n'
printf '  密文文件：%s\n' "$final_sql"
printf '  Manifest：%s\n' "$final_manifest"
printf '  SHA-256：%s\n' "$cipher_sha256"
printf '  大小：%s bytes\n' "$cipher_bytes"
printf '\n注意：密文仍需复制到与生产 Cloudflare 账号/数据库分离的受控存储。\n'
printf '本脚本不会自动清理旧备份，也不会执行导入、恢复、迁移或部署。\n'
