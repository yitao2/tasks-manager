import assert from "node:assert/strict";
import test from "node:test";

import {
  assessAccountReadOnlyBackupBudget,
  assessAccountReadBudget,
  assessAccountWriteBudget,
  assessReadBudget,
  buildBalancedTierPlan,
  calculateTierReadReservation,
  D1_CAPACITY_TEST_READ_BUDGET_ROWS,
  D1_CAPACITY_TEST_WRITE_BUDGET_ROWS,
  D1_ACCOUNT_DAILY_READ_LIMIT_ROWS,
  D1_ACCOUNT_DAILY_WRITE_LIMIT_ROWS,
  D1_PREFLIGHT_MAX_OBSERVED_ROWS,
  D1_QUERY_READ_RESERVATIONS,
  D1_READ_BUDGET_ROWS,
  summarizeAccountUsage,
} from "./d1-capacity-budget.mjs";

const specs = [
  { key: "task_list" },
  { key: "personal_metrics" },
  { key: "team_metrics" },
];

test("20/50/100 virtual users each receive exactly one balanced query", () => {
  for (const users of [20, 50, 100]) {
    const plan = buildBalancedTierPlan(specs, users);
    assert.equal(plan.length, users);
    const counts = calculateTierReadReservation(plan).countsByQuery;
    assert.equal(Object.values(counts).reduce((sum, count) => sum + count, 0), users);
    assert.ok(Math.max(...Object.values(counts)) - Math.min(...Object.values(counts)) <= 1);
  }
});

test("conservative reservation includes headroom over the previous observed query reads", () => {
  assert.ok(D1_QUERY_READ_RESERVATIONS.task_list > 359);
  assert.ok(D1_QUERY_READ_RESERVATIONS.personal_metrics > 38586);
  assert.ok(D1_QUERY_READ_RESERVATIONS.team_metrics > 34593);
});

test("20 and 50 user tiers fit the budget, while 100 users is rejected before requests launch", () => {
  const tier20 = calculateTierReadReservation(buildBalancedTierPlan(specs, 20));
  const tier50 = calculateTierReadReservation(buildBalancedTierPlan(specs, 50));
  const tier100 = calculateTierReadReservation(buildBalancedTierPlan(specs, 100));

  assert.equal(tier20.totalRowsRead, 623500);
  assert.equal(tier50.totalRowsRead, 1578500);
  assert.equal(tier100.totalRowsRead, 3152000);

  const seedAndCountReads = 7000;
  const actualAfter20 = seedAndCountReads + (7 * 359) + (7 * 38586) + (6 * 34593);
  const allow50 = assessReadBudget({
    actualRowsRead: actualAfter20,
    reservedRowsRead: tier50.totalRowsRead,
  });
  assert.equal(allow50.allowed, true);

  const actualAfter20And50 = actualAfter20
    + (17 * 359) + (17 * 38586) + (16 * 34593);
  const allow100 = assessReadBudget({
    actualRowsRead: actualAfter20And50,
    reservedRowsRead: tier100.totalRowsRead,
  });
  assert.equal(allow100.allowed, false);
  assert.ok(allow100.projectedRowsRead > D1_READ_BUDGET_ROWS);
});

test("denies a tier if actual reads already consume the budget", () => {
  const result = assessReadBudget({
    actualRowsRead: D1_READ_BUDGET_ROWS,
    reservedRowsRead: 1,
  });
  assert.equal(result.allowed, false);
  assert.equal(result.remainingRowsRead, 0);
});

test("rejects malformed plans and unsafe budget values", () => {
  assert.throws(() => buildBalancedTierPlan([], 20), /非空数组/);
  assert.throws(() => buildBalancedTierPlan(specs, 0), /正整数/);
  assert.throws(() => calculateTierReadReservation([{ key: "unknown" }]), /缺少有效/);
  assert.throws(() => assessReadBudget({ actualRowsRead: -1, reservedRowsRead: 0 }), /非负安全整数/);
});

test("account-wide preflight preserves production and analytics-lag reserves", () => {
  const allowed = assessAccountReadBudget({ observedRowsRead: 250_000 });
  assert.equal(allowed.allowed, true);
  assert.equal(allowed.projectedRowsRead, 3_500_000);
  assert.equal(allowed.remainingRowsRead, 1_500_000);
  assert.equal(allowed.testBudgetRows, 2_500_000);
  assert.equal(D1_ACCOUNT_DAILY_READ_LIMIT_ROWS, 5_000_000);
  assert.equal(D1_PREFLIGHT_MAX_OBSERVED_ROWS, 250_000);

  const denied = assessAccountReadBudget({ observedRowsRead: 250_001 });
  assert.equal(denied.allowed, false);
  assert.throws(() => assessAccountReadBudget({ observedRowsRead: Number.NaN }), /非负安全整数/);
});

test("account-wide write preflight preserves a daily free quota reserve", () => {
  const emptyWindow = assessAccountWriteBudget({ observedRowsWritten: 0 });
  assert.equal(emptyWindow.allowed, true);
  assert.equal(emptyWindow.projectedRowsWritten, 55_000);
  assert.equal(emptyWindow.remainingRowsWritten, 45_000);

  const allowed = assessAccountWriteBudget({ observedRowsWritten: 5_000 });
  assert.equal(allowed.allowed, true);
  assert.equal(allowed.projectedRowsWritten, 60_000);
  assert.equal(allowed.remainingRowsWritten, 40_000);
  assert.equal(allowed.testBudgetRows, 40_000);
  assert.equal(D1_ACCOUNT_DAILY_WRITE_LIMIT_ROWS, 100_000);

  const denied = assessAccountWriteBudget({ observedRowsWritten: 5_001 });
  assert.equal(denied.allowed, false);
  assert.throws(() => assessAccountWriteBudget({ observedRowsWritten: Number.NaN }), /非负安全整数/);
});

test("low-pressure capacity preflight keeps most Free quota unused", () => {
  const read = assessAccountReadBudget({
    observedRowsRead: 250_000,
    testBudgetRows: D1_CAPACITY_TEST_READ_BUDGET_ROWS,
  });
  assert.equal(D1_CAPACITY_TEST_READ_BUDGET_ROWS, 500_000);
  assert.equal(read.allowed, true);
  assert.equal(read.projectedRowsRead, 1_500_000);
  assert.equal(read.remainingRowsRead, 3_500_000);

  const write = assessAccountWriteBudget({
    observedRowsWritten: 5_000,
    testBudgetRows: D1_CAPACITY_TEST_WRITE_BUDGET_ROWS,
  });
  assert.equal(D1_CAPACITY_TEST_WRITE_BUDGET_ROWS, 12_000);
  assert.equal(write.allowed, true);
  assert.equal(write.projectedRowsWritten, 32_000);
  assert.equal(write.remainingRowsWritten, 68_000);
});

test("read-only backup preflight reserves export reads without reserving test writes", () => {
  const allowed = assessAccountReadOnlyBackupBudget({
    observedRowsRead: 899_437,
    observedRowsWritten: 40_904,
  });
  assert.equal(allowed.allowed, true);
  assert.equal(allowed.projectedRowsRead, 3_899_437);
  assert.equal(allowed.remainingRowsRead, 1_100_563);
  assert.equal(allowed.projectedRowsWritten, 50_904);
  assert.equal(allowed.remainingRowsWritten, 49_096);

  const exhaustedReadReserve = assessAccountReadOnlyBackupBudget({
    observedRowsRead: 2_500_001,
    observedRowsWritten: 40_904,
  });
  assert.equal(exhaustedReadReserve.allowed, false);
  const exhaustedWriteReserve = assessAccountReadOnlyBackupBudget({
    observedRowsRead: 899_437,
    observedRowsWritten: 90_001,
  });
  assert.equal(exhaustedWriteReserve.allowed, false);
  assert.throws(() => assessAccountReadOnlyBackupBudget({
    observedRowsRead: Number.NaN,
    observedRowsWritten: 0,
  }), /非负安全整数/);
});

test("complete empty D1 Insights window represents zero account usage", () => {
  assert.deepEqual(summarizeAccountUsage([]), {
    databaseCount: 0,
    rowsRead: 0,
    rowsWritten: 0,
  });
});

test("account usage aggregation validates metrics and refuses a truncated database list", () => {
  assert.deepEqual(summarizeAccountUsage([
    { rows_read: "12", rows_written: "7" },
    { rows_read: 3, rows_written: 4 },
  ]), { databaseCount: 2, rowsRead: 15, rowsWritten: 11 });
  assert.throws(() => summarizeAccountUsage([{ rows_read: 1 }]), /有效 rows_written/);
  assert.throws(() => summarizeAccountUsage([{ rows_read: -1, rows_written: 0 }]), /无效 rows_read/);
  assert.throws(() => summarizeAccountUsage([{ rows_read: 0, rows_written: 0 }], 1), /API 上限/);
});
