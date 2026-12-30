#!/usr/bin/env bash
set -Eeuo pipefail
umask 077

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
worker_dir="$(cd "$script_dir/.." && pwd -P)"
restore_script="$script_dir/restore-d1-local.sh"

for command_name in npx node realpath mktemp sha256sum stat; do
  command -v "$command_name" >/dev/null 2>&1 || {
    printf '缺少命令：%s\n' "$command_name" >&2
    exit 1
  }
done
# 从当前 Worker 配置读取 DB binding 名称；D1 操作仍严格使用 --local。
database_name="$(
  node --input-type=module - "$worker_dir/wrangler.jsonc" <<'NODE'
import fs from "node:fs";

const config = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const binding = config.d1_databases?.find((item) => item.binding === "DB");
if (!binding || typeof binding.database_name !== "string" || binding.database_name.length === 0) {
  throw new Error("wrangler.jsonc 缺少有效的 DB database_name");
}
process.stdout.write(binding.database_name);
NODE
)"
[[ -n "$database_name" ]] || {
  printf '无法从 wrangler.jsonc 读取 DB binding 数据库名。\n' >&2
  exit 1
}

test_root="$(mktemp -d "${TMPDIR:-/tmp}/teamwork-wrangler-restore.XXXXXXXX")"
trap 'rm -rf -- "$test_root"' EXIT

mock_bin="$test_root/bin"
backup_dir="$test_root/backup"
restore_base="$test_root/restores"
mkdir -p "$mock_bin" "$backup_dir"

# 仅模拟 Age 解密输出；D1 导入和查询由真实 Wrangler 本地执行。
cat >"$mock_bin/age" <<'MOCK_AGE'
#!/usr/bin/env bash
set -Eeuo pipefail
[[ "$#" -eq 4 && "$1" == "--decrypt" && "$2" == "--identity" && -f "$3" && -f "$4" ]]
cat -- "${MOCK_AGE_PLAINTEXT:?}"
MOCK_AGE
chmod 700 "$mock_bin/age"

identity="$test_root/identity.key"
printf 'synthetic test identity; never used by real age\n' >"$identity"
chmod 600 "$identity"

plain_sql="$test_root/restore-fixture.sql"
cat >"$plain_sql" <<'SQL'
CREATE TABLE restore_probe (
    id INTEGER PRIMARY KEY,
    marker TEXT NOT NULL
);
INSERT INTO restore_probe (id, marker)
VALUES (7, 'restore-d1-local-roundtrip-ok');
SQL
chmod 600 "$plain_sql"

encrypted_file="$backup_dir/backup.sql.age"
printf 'synthetic encrypted fixture; decrypted by test-only mock\n' >"$encrypted_file"
cipher_hash="$(sha256sum "$encrypted_file" | awk '{print $1}')"
cipher_bytes="$(stat -c '%s' "$encrypted_file")"
plain_hash="$(sha256sum "$plain_sql" | awk '{print $1}')"
plain_bytes="$(stat -c '%s' "$plain_sql")"
cat >"$backup_dir/backup.manifest.txt" <<MANIFEST
format=teamwork-d1-encrypted-sql-v1
database_name=$database_name
created_at_utc=20261219T160000Z
d1_backend=production
time_travel_bookmark=00000085-0000024c-00004c6d-8e61117bf38d7adb71b934ebbf891683
migration_ledger_sha256=$(printf 'a%.0s' {1..64})
plaintext_sha256=$plain_hash
plaintext_bytes=$plain_bytes
ciphertext_sha256=$cipher_hash
ciphertext_bytes=$cipher_bytes
encryption=age
encryption_verified=true
MANIFEST
chmod 600 "$backup_dir/backup.manifest.txt"

printf '执行受控恢复脚本；Age 使用合成解密器，Wrangler 使用真实本地 D1。\n'
PATH="$mock_bin:$PATH" \
  MOCK_AGE_PLAINTEXT="$plain_sql" \
  AGE_IDENTITY_FILE="$identity" \
  RESTORE_TMPDIR="$restore_base" \
  KEEP_LOCAL_RESTORE=yes \
  bash "$restore_script" "$database_name" "$encrypted_file" "$backup_dir/backup.manifest.txt"

restore_dir="$(find "$restore_base" -mindepth 1 -maxdepth 1 -type d -name 'teamwork-local-restore.*' -print -quit)"
[[ -n "$restore_dir" && -d "$restore_dir/d1-persist" ]] || {
  printf '未找到成功恢复的隔离 D1 store。\n' >&2
  exit 1
}
[[ ! -e "$restore_dir/restore.sql" ]] || {
  printf '恢复成功后仍残留明文 SQL。\n' >&2
  exit 1
}

printf '通过真实 Wrangler 查询刚恢复的本地 D1 数据……\n'
query_output="$(
  cd "$worker_dir"
  npx --no-install wrangler d1 execute "$database_name" \
    --local \
    --persist-to "$restore_dir/d1-persist" \
    --command "SELECT marker FROM restore_probe WHERE id = 7;"
)"
printf '%s\n' "$query_output"
grep -Fq 'restore-d1-local-roundtrip-ok' <<<"$query_output"

printf 'D1 restore with real Wrangler local round-trip: PASS\n'
printf '只使用 --local；Age 使用测试 mock；临时 D1 store 与 SQL 明文由 EXIT trap 清理。\n'
