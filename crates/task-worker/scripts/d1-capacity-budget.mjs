// Cloudflare Workers Free: 5,000,000 rows read per account per UTC day.
export const D1_ACCOUNT_DAILY_READ_LIMIT_ROWS = 5_000_000;
// Cloudflare Workers Free also shares this write allowance across the account.
export const D1_ACCOUNT_DAILY_WRITE_LIMIT_ROWS = 100_000;
// Test-only ceiling leaves a large reserve for production and unobserved account activity.
export const D1_READ_BUDGET_ROWS = 2_500_000;
// The scheduled Free-tier capacity sample is intentionally much smaller than the
// general export/test guard. It measures low concurrency without spending the full reserve.
export const D1_CAPACITY_TEST_READ_BUDGET_ROWS = 500_000;
export const D1_PREFLIGHT_MAX_OBSERVED_ROWS = 250_000;
export const D1_UNOBSERVED_READ_RESERVE_ROWS = 500_000;
export const D1_PROVISIONING_READ_RESERVE_ROWS = 250_000;
export const D1_WRITE_BUDGET_ROWS = 40_000;
export const D1_CAPACITY_TEST_WRITE_BUDGET_ROWS = 12_000;
export const D1_PREFLIGHT_MAX_OBSERVED_WRITE_ROWS = 5_000;
export const D1_UNOBSERVED_WRITE_RESERVE_ROWS = 10_000;
export const D1_PROVISIONING_WRITE_RESERVE_ROWS = 5_000;

/**
 * 汇总 Cloudflare D1 Insights 返回的有用量数据库。完整时间窗的空数组表示零用量。
 * @param {Array<{rows_read?: number|string|null,rows_written?: number|string|null}>} databases
 * @param {number} [maximumDatabases] API 单页上限；触及上限时无法证明账户汇总完整。
 */
export function summarizeAccountUsage(databases, maximumDatabases = 1_000) {
  if (!Array.isArray(databases)) throw new TypeError("databases 必须是数组");
  if (!Number.isSafeInteger(maximumDatabases) || maximumDatabases <= 0) {
    throw new RangeError("maximumDatabases 必须是正整数");
  }
  if (databases.length >= maximumDatabases) {
    throw new Error("D1 Insights 数据库结果达到 API 上限；账户用量可能被截断");
  }
  let rowsRead = 0;
  let rowsWritten = 0;
  for (const item of databases) {
    const read = Number(item?.rows_read ?? 0);
    const written = Number(item?.rows_written ?? Number.NaN);
    if (!Number.isSafeInteger(read) || read < 0) throw new Error("D1 Insights 返回无效 rows_read");
    if (!Number.isSafeInteger(written) || written < 0) throw new Error("D1 Insights 未提供有效 rows_written");
    rowsRead += read;
    rowsWritten += written;
    if (!Number.isSafeInteger(rowsRead)) throw new Error("账户级 rows_read 汇总溢出");
    if (!Number.isSafeInteger(rowsWritten)) throw new Error("账户级 rows_written 汇总溢出");
  }
  return { databaseCount: databases.length, rowsRead, rowsWritten };
}

/**
 * 按上一轮 Cloudflare D1 真实 rows_read 加约 30% 余量，为每类查询保守预留。
 * @type {Readonly<Record<string, number>>}
 */
export const D1_QUERY_READ_RESERVATIONS = Object.freeze({
  task_list: 500,
  personal_metrics: 50_000,
  team_metrics: 45_000,
});

/**
 * 构造每个虚拟用户仅发一条 SQL 的均衡查询计划。
 * @param {{key: string}[]} querySpecs 查询类型，按数组顺序轮换。
 * @param {number} virtualUsers 并发虚拟用户数。
 * @returns {{key: string}[]} 每位虚拟用户一条查询的计划。
 */
export function buildBalancedTierPlan(querySpecs, virtualUsers) {
  if (!Array.isArray(querySpecs) || querySpecs.length === 0) {
    throw new TypeError("querySpecs 必须是非空数组");
  }
  if (!Number.isInteger(virtualUsers) || virtualUsers <= 0) {
    throw new RangeError("virtualUsers 必须是正整数");
  }
  if (querySpecs.some((spec) => !spec || typeof spec.key !== "string" || spec.key.length === 0)) {
    throw new TypeError("每个 querySpec 必须具有非空 key");
  }
  return Array.from({ length: virtualUsers }, (_, index) => querySpecs[index % querySpecs.length]);
}

/**
 * 计算一个并发档位的保守 rows_read 预算预留量及各查询类型计数。
 * @param {{key: string}[]} tierPlan 当前档位查询计划。
 * @param {Record<string, number>} reservations 每类 SQL 的单次预留 rows_read。
 */
export function calculateTierReadReservation(tierPlan, reservations = D1_QUERY_READ_RESERVATIONS) {
  if (!Array.isArray(tierPlan)) throw new TypeError("tierPlan 必须是数组");
  const countsByQuery = {};
  let totalRowsRead = 0;
  for (const spec of tierPlan) {
    const reservation = reservations[spec.key];
    if (!Number.isSafeInteger(reservation) || reservation < 0) {
      throw new RangeError("缺少有效 rows_read 预留值：" + spec.key);
    }
    countsByQuery[spec.key] = (countsByQuery[spec.key] || 0) + 1;
    totalRowsRead += reservation;
  }
  if (!Number.isSafeInteger(totalRowsRead)) throw new RangeError("rows_read 预留总量溢出");
  return { totalRowsRead, countsByQuery };
}

/**
 * 对账户级日读取额度进行 fail-closed 预检。
 * @param {{observedRowsRead:number, testBudgetRows?:number, accountLimitRows?:number,
 * maxObservedRows?:number, unobservedReserveRows?:number, provisioningReserveRows?:number}} input
 */
export function assessAccountReadBudget({
  observedRowsRead,
  testBudgetRows = D1_READ_BUDGET_ROWS,
  accountLimitRows = D1_ACCOUNT_DAILY_READ_LIMIT_ROWS,
  maxObservedRows = D1_PREFLIGHT_MAX_OBSERVED_ROWS,
  unobservedReserveRows = D1_UNOBSERVED_READ_RESERVE_ROWS,
  provisioningReserveRows = D1_PROVISIONING_READ_RESERVE_ROWS,
}) {
  const values = { observedRowsRead, testBudgetRows, accountLimitRows, maxObservedRows, unobservedReserveRows, provisioningReserveRows };
  for (const [key, value] of Object.entries(values)) {
    if (!Number.isSafeInteger(value) || value < 0) throw new RangeError(key + " 必须是非负安全整数");
  }
  const projectedRowsRead = observedRowsRead + unobservedReserveRows + provisioningReserveRows + testBudgetRows;
  return {
    observedRowsRead, testBudgetRows, accountLimitRows, maxObservedRows,
    unobservedReserveRows, provisioningReserveRows, projectedRowsRead,
    remainingRowsRead: Math.max(0, accountLimitRows - projectedRowsRead),
    allowed: observedRowsRead <= maxObservedRows && projectedRowsRead <= accountLimitRows,
  };
}

/**
 * 对账户级日写入额度进行 fail-closed 预检。
 * @param {{observedRowsWritten:number, testBudgetRows?:number, accountLimitRows?:number,
 * maxObservedRows?:number, unobservedReserveRows?:number, provisioningReserveRows?:number}} input
 */
export function assessAccountWriteBudget({
  observedRowsWritten,
  testBudgetRows = D1_WRITE_BUDGET_ROWS,
  accountLimitRows = D1_ACCOUNT_DAILY_WRITE_LIMIT_ROWS,
  maxObservedRows = D1_PREFLIGHT_MAX_OBSERVED_WRITE_ROWS,
  unobservedReserveRows = D1_UNOBSERVED_WRITE_RESERVE_ROWS,
  provisioningReserveRows = D1_PROVISIONING_WRITE_RESERVE_ROWS,
}) {
  const values = { observedRowsWritten, testBudgetRows, accountLimitRows, maxObservedRows, unobservedReserveRows, provisioningReserveRows };
  for (const [key, value] of Object.entries(values)) {
    if (!Number.isSafeInteger(value) || value < 0) throw new RangeError(key + " 必须是非负安全整数");
  }
  const projectedRowsWritten = observedRowsWritten + testBudgetRows + unobservedReserveRows + provisioningReserveRows;
  return {
    observedRowsWritten, testBudgetRows, accountLimitRows, maxObservedRows,
    unobservedReserveRows, provisioningReserveRows, projectedRowsWritten,
    remainingRowsWritten: Math.max(0, accountLimitRows - projectedRowsWritten),
    allowed: observedRowsWritten <= maxObservedRows && projectedRowsWritten <= accountLimitRows,
  };
}

/**
 * 为只读备份导出预留最多 2.5M reads，同时给未知近期活动保留空间。
 * 生产 SQL export 不写 D1 行，因此只保留未观测写入余量，不预留容量测试写入预算。
 * @param {{observedRowsRead:number,observedRowsWritten:number}} input
 */
export function assessAccountReadOnlyBackupBudget({ observedRowsRead, observedRowsWritten }) {
  for (const [key, value] of Object.entries({ observedRowsRead, observedRowsWritten })) {
    if (!Number.isSafeInteger(value) || value < 0) throw new RangeError(key + " 必须是非负安全整数");
  }
  const projectedRowsRead = observedRowsRead + D1_READ_BUDGET_ROWS + D1_UNOBSERVED_READ_RESERVE_ROWS;
  const projectedRowsWritten = observedRowsWritten + D1_UNOBSERVED_WRITE_RESERVE_ROWS;
  return {
    observedRowsRead,
    observedRowsWritten,
    exportRowsReadBudget: D1_READ_BUDGET_ROWS,
    unobservedReadReserveRows: D1_UNOBSERVED_READ_RESERVE_ROWS,
    unobservedWriteReserveRows: D1_UNOBSERVED_WRITE_RESERVE_ROWS,
    projectedRowsRead,
    projectedRowsWritten,
    remainingRowsRead: Math.max(0, D1_ACCOUNT_DAILY_READ_LIMIT_ROWS - projectedRowsRead),
    remainingRowsWritten: Math.max(0, D1_ACCOUNT_DAILY_WRITE_LIMIT_ROWS - projectedRowsWritten),
    allowed: projectedRowsRead <= D1_ACCOUNT_DAILY_READ_LIMIT_ROWS &&
      projectedRowsWritten <= D1_ACCOUNT_DAILY_WRITE_LIMIT_ROWS,
  };
}

/**
 * 在启动下一并发档位之前，以已观测实际读取量加该档预留量进行准入判定。
 * @param {object} input 预算检查参数。
 * @param {number} input.actualRowsRead 已完成 SQL 返回的累计 rows_read。
 * @param {number} input.reservedRowsRead 下一档保守预留 rows_read。
 * @param {number} [input.budgetRows] 日读取保护预算。
 */
export function assessReadBudget({ actualRowsRead, reservedRowsRead, budgetRows = D1_READ_BUDGET_ROWS }) {
  for (const [key, value] of Object.entries({ actualRowsRead, reservedRowsRead, budgetRows })) {
    if (!Number.isSafeInteger(value) || value < 0) throw new RangeError(key + " 必须是非负安全整数");
  }
  if (budgetRows === 0) throw new RangeError("budgetRows 必须大于 0");
  const projectedRowsRead = actualRowsRead + reservedRowsRead;
  return {
    actualRowsRead,
    reservedRowsRead,
    projectedRowsRead,
    budgetRows,
    remainingRowsRead: Math.max(0, budgetRows - actualRowsRead),
    allowed: projectedRowsRead <= budgetRows,
  };
}
