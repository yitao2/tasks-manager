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
  bash scripts/verify-d1-backup.sh <encrypted-sql.age> <manifest.txt>

The verifier checks the ciphertext SHA-256/size, then decrypts the stream
directly into SHA-256 without writing plaintext to disk.
USAGE
}

[[ $# -eq 2 ]] || { usage; exit 2; }

for command_name in age sha256sum stat awk realpath; do
  command -v "$command_name" >/dev/null 2>&1 || die "缺少命令：$command_name"
done

encrypted_file="$(realpath -e "$1")"
manifest_file="$(realpath -e "$2")"
[[ -f "$encrypted_file" && -f "$manifest_file" ]] || die "备份密文或 manifest 不是普通文件。"

AGE_IDENTITY_FILE="${AGE_IDENTITY_FILE:-}"
[[ -n "$AGE_IDENTITY_FILE" && -f "$AGE_IDENTITY_FILE" ]] || die "必须提供 AGE_IDENTITY_FILE。"
AGE_IDENTITY_FILE="$(realpath -e "$AGE_IDENTITY_FILE")"
identity_mode="$(stat -c '%a' "$AGE_IDENTITY_FILE")"
case "$identity_mode" in
  400|600) ;;
  *) die "Age 私钥文件权限必须为 400 或 600，当前为 $identity_mode。" ;;
esac

script_dir="$(cd "$(dirname "$0")" && pwd -P)"
worker_dir="$(cd "$script_dir/.." && pwd -P)"
repo_root="$(cd "$worker_dir/../.." && pwd -P)"
case "$encrypted_file" in
  "$repo_root/"*) die "加密备份不能存放在 Git 仓库内。" ;;
esac
case "$manifest_file" in
  "$repo_root/"*) die "备份 manifest 不能存放在 Git 仓库内。" ;;
esac
case "$AGE_IDENTITY_FILE" in
  "$repo_root/"*) die "Age 私钥不能存放在 Git 仓库内。" ;;
esac
encrypted_dir="$(dirname "$encrypted_file")"
case "$AGE_IDENTITY_FILE" in
  "$encrypted_dir/"*) die "Age 私钥必须与备份密文分开存储。" ;;
esac
[[ "$encrypted_file" != "$manifest_file" ]] || die "密文和 manifest 必须是不同文件。"

# Manifest 必须严格符合固定字段白名单；拒绝未知字段、重复字段和缺失字段。
awk -F= '
  BEGIN {
    allowed["format"] = 1
    allowed["database_name"] = 1
    allowed["created_at_utc"] = 1
    allowed["d1_backend"] = 1
    allowed["time_travel_bookmark"] = 1
    allowed["migration_ledger_sha256"] = 1
    allowed["plaintext_sha256"] = 1
    allowed["plaintext_bytes"] = 1
    allowed["ciphertext_sha256"] = 1
    allowed["ciphertext_bytes"] = 1
    allowed["encryption"] = 1
    allowed["encryption_verified"] = 1
  }
  {
    if (NF != 2 || !($1 in allowed) || seen[$1]++) {
      invalid = 1
    }
    fields++
  }
  END {
    for (key in allowed) {
      if (!seen[key]) {
        invalid = 1
      }
    }
    if (invalid || fields != 12) {
      exit 1
    }
  }
' "$manifest_file" || die "manifest 字段集合无效、重复或不完整。"

manifest_value() {
  local key="$1"
  awk -F= -v key="$key" '
    $1 == key {
      value = substr($0, length(key) + 2)
    }
    END {
      if (value == "") {
        exit 1
      }
      print value
    }
  ' "$manifest_file"
}

format="$(manifest_value format)" || die "manifest 缺少唯一 format 字段。"
backend="$(manifest_value d1_backend)" || die "manifest 缺少唯一 d1_backend 字段。"
encryption="$(manifest_value encryption)" || die "manifest 缺少唯一 encryption 字段。"
verified="$(manifest_value encryption_verified)" || die "manifest 缺少唯一 encryption_verified 字段。"
expected_cipher_hash="$(manifest_value ciphertext_sha256)" || die "manifest 缺少唯一 ciphertext_sha256 字段。"
expected_cipher_bytes="$(manifest_value ciphertext_bytes)" || die "manifest 缺少唯一 ciphertext_bytes 字段。"
expected_plain_hash="$(manifest_value plaintext_sha256)" || die "manifest 缺少唯一 plaintext_sha256 字段。"

[[ "$format" == "teamwork-d1-encrypted-sql-v1" ]] || die "不支持的备份 manifest 格式。"
[[ "$backend" == "production" && "$encryption" == "age" && "$verified" == "true" ]] \
  || die "manifest 未标记为已验证的 production Age 备份。"
[[ "$expected_cipher_hash" =~ ^[a-f0-9]{64}$ && "$expected_plain_hash" =~ ^[a-f0-9]{64}$ ]] \
  || die "manifest SHA-256 字段格式无效。"
[[ "$expected_cipher_bytes" =~ ^[0-9]+$ ]] || die "manifest ciphertext_bytes 格式无效。"

actual_cipher_hash="$(sha256sum "$encrypted_file" | awk '{print $1}')"
actual_cipher_bytes="$(stat -c '%s' "$encrypted_file")"
[[ "$actual_cipher_hash" == "$expected_cipher_hash" ]] || die "密文 SHA-256 不匹配。"
[[ "$actual_cipher_bytes" == "$expected_cipher_bytes" ]] || die "密文字节数不匹配。"

actual_plain_hash="$(age --decrypt --identity "$AGE_IDENTITY_FILE" "$encrypted_file" | sha256sum | awk '{print $1}')"
[[ "$actual_plain_hash" == "$expected_plain_hash" ]] || die "解密后的 SQL SHA-256 不匹配。"

printf 'D1 encrypted backup verification: PASS\n'
printf '  manifest: %s\n' "$manifest_file"
printf '  ciphertext SHA-256: %s\n' "$actual_cipher_hash"
printf '  plaintext SHA-256: %s\n' "$actual_plain_hash"
printf '  plaintext was streamed; no plaintext file was created.\n'
