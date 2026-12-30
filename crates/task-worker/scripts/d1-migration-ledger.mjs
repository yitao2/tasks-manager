/**
 * 比较 Cloudflare D1 已应用迁移与仓库迁移文件，不执行任何数据库写入。
 * @param {string[]} localNames 仓库中迁移文件的完整文件名。
 * @param {string[]} appliedNames D1 d1_migrations 台账中的迁移文件名。
 * @returns {{verified:boolean,pending:string[],unknown:string[]}} 只读核对结果。
 */
export function compareMigrationLedger(localNames, appliedNames) {
  if (!Array.isArray(localNames) || !Array.isArray(appliedNames)) {
    throw new TypeError("migration names must be arrays");
  }
  const unique = (values, label) => {
    if (values.some((value) => typeof value !== "string" || value.length === 0)) {
      throw new TypeError(label + " must contain non-empty strings");
    }
    if (new Set(values).size !== values.length) {
      throw new Error(label + " contains duplicate migration names");
    }
  };
  unique(localNames, "local migrations");
  unique(appliedNames, "applied migrations");
  const local = new Set(localNames);
  const applied = new Set(appliedNames);
  const pending = localNames.filter((name) => !applied.has(name)).sort();
  const unknown = appliedNames.filter((name) => !local.has(name)).sort();
  return {
    verified: localNames.length > 0 && pending.length === 0 && unknown.length === 0,
    pending,
    unknown,
  };
}
