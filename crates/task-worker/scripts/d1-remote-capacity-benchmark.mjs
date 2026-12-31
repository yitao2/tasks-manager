#!/usr/bin/env node
import { appendFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { compareMigrationLedger } from "./d1-migration-ledger.mjs";
import { join, resolve } from "node:path";
import { performance } from "node:perf_hooks";
import {
  assessAccountReadOnlyBackupBudget,
  assessAccountReadBudget, assessReadBudget, buildBalancedTierPlan, calculateTierReadReservation,
  D1_ACCOUNT_DAILY_READ_LIMIT_ROWS, D1_PREFLIGHT_MAX_OBSERVED_ROWS,
  D1_CAPACITY_TEST_READ_BUDGET_ROWS, D1_CAPACITY_TEST_WRITE_BUDGET_ROWS,
  D1_PROVISIONING_READ_RESERVE_ROWS,
  D1_ACCOUNT_DAILY_WRITE_LIMIT_ROWS, D1_PREFLIGHT_MAX_OBSERVED_WRITE_ROWS,
  D1_PROVISIONING_WRITE_RESERVE_ROWS, D1_UNOBSERVED_WRITE_RESERVE_ROWS,
  D1_QUERY_READ_RESERVATIONS, D1_UNOBSERVED_READ_RESERVE_ROWS,
  assessAccountWriteBudget,
  summarizeAccountUsage,
} from "./d1-capacity-budget.mjs";

const API = "https://api.cloudflare.com/client/v4";
const accountId = process.env.CLOUDFLARE_ACCOUNT_ID;
const token = process.env.CLOUDFLARE_D1_API_TOKEN;
const runId = process.env.GITHUB_RUN_ID || "local";
const attempt = process.env.GITHUB_RUN_ATTEMPT || "1";
const mode = process.argv[2] || "provision";
const tempDir = process.env.RUNNER_TEMP || "/tmp";
const DAY = 86400000;
let observedRowsRead = 0;
let observedRowsWritten = 0;

if (!accountId || !/^[a-f0-9]{32}$/i.test(accountId)) throw new Error("CLOUDFLARE_ACCOUNT_ID 缺失或格式错误");
if (!token) throw new Error("缺少 CLOUDFLARE_D1_API_TOKEN");

async function cf(path, init = {}) {
  const response = await fetch(API + path, {
    ...init,
    headers: { Authorization: "Bearer " + token, "Content-Type": "application/json", ...(init.headers || {}) },
    signal: AbortSignal.timeout(30000),
  });
  const body = await response.json().catch(() => null);
  if (!response.ok || !body || body.success !== true) {
    const detail = body && Array.isArray(body.errors)
      ? body.errors.map((x) => String(x.code || "?") + ": " + String(x.message || "unknown")).join("; ")
      : "HTTP " + response.status;
    throw new Error("Cloudflare D1 API " + path + " failed: " + detail);
  }
  return body.result;
}

async function quotaPreflight(readOnlyBackup = false) {
  const now = new Date();
  const reset = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate()));
  // Cloudflare D1 Insights usage is delayed by a few minutes; exclude the latest five minutes.
  const analyticsUntil = new Date(now.getTime() - 5 * 60 * 1000);
  if (analyticsUntil <= reset) {
    throw new Error("D1 配额重置后不足 5 分钟，无法取得完整的账户级用量窗口；禁止启动远程测试");
  }
  const query = new URLSearchParams({
    order_by: "rows_written", since: reset.toISOString(),
    until: analyticsUntil.toISOString(), limit: "1000",
  });
  const path = "/accounts/" + accountId + "/d1/insights/databases?" + query.toString();
  const response = await fetch(API + path, {
    headers: { Authorization: "Bearer " + token, "Content-Type": "application/json" },
    signal: AbortSignal.timeout(30000),
  });
  const body = await response.json().catch(() => null);
  if (!response.ok || !body || body.success !== true || !Array.isArray(body.result)) {
    const detail = body && Array.isArray(body.errors)
      ? body.errors.map((x) => String(x.code || "?") + ": " + String(x.message || "unknown")).join("; ")
      : "HTTP " + response.status;
    throw new Error("D1 账户级日用量预检失败；fail closed：" + detail);
  }
  const window = body.result_info?.query_window;
  if (!window || Date.parse(window.from) !== reset.getTime() ||
      !Number.isFinite(Date.parse(window.to)) ||
      Math.abs(Date.parse(window.to) - analyticsUntil.getTime()) > 60 * 1000) {
    throw new Error("D1 Insights 返回的 UTC 用量窗口不完整或不匹配；禁止启动远程测试");
  }
  // Cloudflare documents that databases with no usage in the requested window are omitted.
  // A successful, exact full-window response with an empty result therefore represents zero
  // observed account usage, not a missing sample. Recent five-minute activity remains reserved.
  const { databaseCount: accountDatabaseCount, rowsRead: observedRowsRead,
    rowsWritten: observedRowsWritten } = summarizeAccountUsage(body.result);
  const backupAssessment = readOnlyBackup
    ? assessAccountReadOnlyBackupBudget({ observedRowsRead, observedRowsWritten })
    : null;
  const assessment = readOnlyBackup
    ? {
        projectedRowsRead: backupAssessment.projectedRowsRead,
        remainingRowsRead: backupAssessment.remainingRowsRead,
        allowed: backupAssessment.allowed,
      }
    : assessAccountReadBudget({
        observedRowsRead,
        testBudgetRows: D1_CAPACITY_TEST_READ_BUDGET_ROWS,
      });
  const writeAssessment = readOnlyBackup
    ? {
        projectedRowsWritten: backupAssessment.projectedRowsWritten,
        remainingRowsWritten: backupAssessment.remainingRowsWritten,
        allowed: backupAssessment.allowed,
      }
    : assessAccountWriteBudget({
        observedRowsWritten,
        testBudgetRows: D1_CAPACITY_TEST_WRITE_BUDGET_ROWS,
      });
  const report = {
    preflight_mode: readOnlyBackup ? "read_only_production_backup" : "capacity_test",
    checked_at: now.toISOString(),
    quota_window_utc: { from: window.from, to: window.to },
    account_database_count_with_usage: accountDatabaseCount,
    account_rows_read_observed: observedRowsRead,
    account_rows_written_observed: observedRowsWritten,
    account_daily_read_limit_rows: D1_ACCOUNT_DAILY_READ_LIMIT_ROWS,
    account_daily_write_limit_rows: D1_ACCOUNT_DAILY_WRITE_LIMIT_ROWS,
    max_observed_rows_before_test: readOnlyBackup ? null : D1_PREFLIGHT_MAX_OBSERVED_ROWS,
    max_observed_rows_written_before_test: readOnlyBackup ? null : D1_PREFLIGHT_MAX_OBSERVED_WRITE_ROWS,
    test_rows_read_hard_budget: readOnlyBackup ? null : D1_CAPACITY_TEST_READ_BUDGET_ROWS,
    test_rows_written_hard_budget: readOnlyBackup ? 0 : D1_CAPACITY_TEST_WRITE_BUDGET_ROWS,
    export_rows_read_budget: backupAssessment?.exportRowsReadBudget ?? null,
    read_only_backup_budget: backupAssessment,
    unobserved_analytics_lag_and_concurrent_activity_reserve_rows: D1_UNOBSERVED_READ_RESERVE_ROWS,
    provisioning_and_migration_reserve_rows: readOnlyBackup ? 0 : D1_PROVISIONING_READ_RESERVE_ROWS,
    unobserved_write_activity_reserve_rows: D1_UNOBSERVED_WRITE_RESERVE_ROWS,
    provisioning_and_migration_write_reserve_rows: readOnlyBackup ? 0 : D1_PROVISIONING_WRITE_RESERVE_ROWS,
    projected_rows_read_upper_budget: assessment.projectedRowsRead,
    remaining_rows_read_margin: assessment.remainingRowsRead,
    projected_rows_written_upper_budget: writeAssessment.projectedRowsWritten,
    remaining_rows_written_margin: writeAssessment.remainingRowsWritten,
    allowed: assessment.allowed && writeAssessment.allowed,
    databases: body.result.map((item) => ({
      database_name: item.database_name ?? null,
      database_id_suffix: typeof item.database_id === "string" ? item.database_id.slice(-6) : null,
      rows_read: Number(item.rows_read),
      rows_written: Number(item.rows_written),
    })),
    policy: readOnlyBackup
      ? "只读生产备份预检失败闭锁；为导出预留最多 2.5M rows_read、500k 未观测读取余量和 10k 未观测写入余量；不预留容量测试写入预算。"
      : "账户级预检失败/读写指标缺失/窗口不匹配/数据库结果达到 API 上限/已观测读写超过阈值时 fail closed；完整窗口内空结果表示 Cloudflare 未记录账户用量，按 0 计算；低并发容量测试读取预算 500k、写入预算 12k，读写分别预留其他活动和遥测延迟。",
  };
  mkdirSync(tempDir, { recursive: true });
  writeFileSync(join(tempDir, "d1-quota-preflight-report.json"), JSON.stringify(report, null, 2) + "\n");
  process.stdout.write(JSON.stringify(report, null, 2) + "\n");
  if (!assessment.allowed || !writeAssessment.allowed) {
    throw new Error(readOnlyBackup
      ? "D1 只读备份额度预检未通过；没有启动生产导出"
      : "D1 账户级读写额度预检未通过；本轮不创建临时数据库、不执行容量测试");
  }
}

async function listDbs() {
  return cf("/accounts/" + accountId + "/d1/database?per_page=100&page=1");
}

async function getOrCreate(name) {
  const all = await listDbs();
  const found = all.find((db) => db.name === name);
  if (found) {
    throw new Error("隔离容量库名称已存在；拒绝复用既有数据库，避免遗留合成数据或无法安全清理：" + name);
  }
  const created = await cf("/accounts/" + accountId + "/d1/database", {
    method: "POST",
    body: JSON.stringify({ name, primary_location_hint: "apac" }),
  });
  return created;
}

async function q(dbId, sql, params = []) {
  if (params.length > 100) {
    throw new Error("D1 单条 SQL 绑定参数超过 100：实际 " + params.length);
  }
  const started = performance.now();
  const result = await cf("/accounts/" + accountId + "/d1/database/" + dbId + "/query", {
    method: "POST",
    body: JSON.stringify({ sql, params }),
  });
  const elapsed = performance.now() - started;
  if (!Array.isArray(result) || result.length !== 1 || result[0].success !== true || !result[0].meta) {
    throw new Error("D1 query 未返回唯一成功结果及 meta");
  }
  observedRowsRead += Number(result[0].meta.rows_read || 0);
  observedRowsWritten += Number(result[0].meta.rows_written || 0);
  return { rows: result[0].results || [], meta: result[0].meta, elapsed };
}

function writeConfig(name, id, path) {
  writeFileSync(path, JSON.stringify({
    name,
    compatibility_date: "2026-10-03",
    d1_databases: [{ binding: "DB", database_name: name, database_id: id, migrations_dir: "migrations" }],
  }, null, 2) + "\n", { mode: 0o600 });
}

async function provision() {
  const productionName = "teamwork-production";
  // Capacity-only retests must never create or mutate the production database.
  const databases = await listDbs();
  const production = databases.find((database) => database.name === productionName) ?? null;
  let tableNames = [];
  let appliedMigrationNames = [];
  let migrationLedgerError = null;
  if (production) {
    try {
      const existing = await q(production.uuid,
        "SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name");
      tableNames = existing.rows.map((row) => String(row.name));
      if (tableNames.includes("d1_migrations")) {
        const ledger = await q(production.uuid, "SELECT name FROM d1_migrations ORDER BY name");
        appliedMigrationNames = ledger.rows.map((row) => String(row.name));
      }
    } catch (error) {
      migrationLedgerError = String(error?.message || error);
    }
  }
  const localMigrationNames = readdirSync(resolve("migrations"))
    .filter((name) => /^\d+_.+\.sql$/.test(name))
    .sort();
  const ledgerComparison = compareMigrationLedger(localMigrationNames, appliedMigrationNames);
  const productionLedgerVerified =
    Boolean(production) &&
    tableNames.includes("d1_migrations") &&
    migrationLedgerError === null &&
    ledgerComparison.verified;
  const productionMigrationBlockReason = !production
    ? "teamwork-production 不存在；本轮容量复测不会创建生产库"
    : migrationLedgerError
      ? "生产 migration ledger 只读查询失败：" + migrationLedgerError
      : !tableNames.includes("d1_migrations")
        ? "teamwork-production 缺少 d1_migrations 台账；只读保留，不执行生产迁移"
        : !ledgerComparison.verified
          ? "生产 migration ledger 与当前仓库不一致；pending=" +
            ledgerComparison.pending.join(",") + "; unknown=" + ledgerComparison.unknown.join(",")
          : null;

  // 只创建本轮唯一的临时容量库；生产库仅查询 schema 与 migration ledger。
  const capacityName = "teamwork-capacity-" + runId + "-" + attempt;
  const capacity = await getOrCreate(capacityName);
  writeConfig(capacityName, capacity.uuid, "wrangler.capacity-benchmark.jsonc");

  const report = {
    created_at: new Date().toISOString(),
    account_id_suffix: accountId.slice(-6),
    production: {
      name: productionName,
      exists: Boolean(production),
      database_id_suffix: production ? production.uuid.slice(-6) : null,
      primary_location: production?.primary_location || null,
      existing_table_count: tableNames.length,
      existing_tables: tableNames,
      migration_ledger_present: tableNames.includes("d1_migrations"),
      migration_ledger_verified: productionLedgerVerified,
      local_migration_count: localMigrationNames.length,
      applied_migration_count: appliedMigrationNames.length,
      pending_migrations: ledgerComparison.pending,
      unknown_migrations: ledgerComparison.unknown,
      migration_block_reason: productionMigrationBlockReason,
    },
    capacity: {
      name: capacityName, database_id: capacity.uuid,
      created_by_this_run: true,
      primary_location: capacity.primary_location || "APAC requested",
      ephemeral: true,
    },
    boundary: "生产 D1 只读核对 schema/migration ledger；仅临时容量库应用 migrations 和写入合成数据；不部署 Worker、不开放 URL、不导入真实业务数据。",
  };
  mkdirSync(tempDir, { recursive: true });
  writeFileSync(join(tempDir, "d1-provisioning-report.json"), JSON.stringify(report, null, 2) + "\n");
  if (process.env.GITHUB_OUTPUT) {
    appendFileSync(process.env.GITHUB_OUTPUT, [
      "capacity_db_id=" + capacity.uuid,
      "capacity_db_name=" + capacityName,
      "capacity_created=true",
      "production_ledger_verified=" + (productionLedgerVerified ? "true" : "false"),
    ].join("\n") + "\n");
  }
  process.stdout.write(JSON.stringify(report, null, 2) + "\n");
}

async function insertRows(dbId, table, columns, rows, chunkSize) {
  let written = 0;
  const maxRowsPerStatement = Math.floor(100 / columns.length);
  if (maxRowsPerStatement < 1) throw new Error("表 " + table + " 列数超过 D1 单条 100 个绑定参数上限");
  const effectiveChunkSize = Math.min(chunkSize, maxRowsPerStatement);
  const tuple = "(" + Array(columns.length).fill("?").join(",") + ")";
  for (let offset = 0; offset < rows.length; offset += effectiveChunkSize) {
    const chunk = rows.slice(offset, offset + effectiveChunkSize);
    const sql = "INSERT INTO " + table + " (" + columns.join(",") + ") VALUES " + chunk.map(() => tuple).join(",");
    const response = await q(dbId, sql, chunk.flat());
    written += Number(response.meta.rows_written || 0);
  }
  return written;
}

function businessDate(timestamp) {
  const parts = new Intl.DateTimeFormat("en-CA", {
    timeZone: "Asia/Shanghai", year: "numeric", month: "2-digit", day: "2-digit",
  }).formatToParts(new Date(timestamp));
  const part = (type) => parts.find((x) => x.type === type)?.value;
  return part("year") + "-" + part("month") + "-" + part("day");
}

function pct(values, ratio) {
  const sorted = values.slice().sort((a, b) => a - b);
  if (!sorted.length) return null;
  const index = Math.min(sorted.length - 1, Math.max(0, Math.ceil(sorted.length * ratio) - 1));
  return Number(sorted[index].toFixed(3));
}

function summarize(samples) {
  const result = { samples: samples.length };
  for (const key of ["network_ms", "duration_ms", "rows_read", "rows_written"]) {
    const values = samples.map((x) => Number(x[key] || 0));
    result[key] = {
      p50: pct(values, 0.50), p95: pct(values, 0.95), p99: pct(values, 0.99),
      max: values.length ? Number(Math.max(...values).toFixed(3)) : null,
    };
  }
  return result;
}

async function seedAndMeasure() {
  const dbId = process.env.CAPACITY_DB_ID;
  if (!dbId) throw new Error("缺少 CAPACITY_DB_ID");
  const now = Date.now();
  const start = now - 30 * DAY;
  const day = businessDate(now);
  let seedWrites = 0;

  const users = [
    [1,"capacity-admin","capacity-admin",null,"容量测试管理员","synthetic-only","active",0,null,null,0,now,now],
    [2,"capacity-manager","capacity-manager",null,"容量测试经理","synthetic-only","active",0,1,1,0,now,now],
    [3,"capacity-member","capacity-member",null,"容量测试成员","synthetic-only","active",0,2,2,0,now,now],
  ];
  seedWrites += await insertRows(dbId,"users",
    ["id","username","username_normalized","email","display_name","password_hash","status","force_password_reset","manager_id","created_by","auth_version","created_at","updated_at"],users,3);
  seedWrites += await insertRows(dbId,"teams",
    ["id","team_key","name","description","status","created_by","created_at","updated_at"],
    [[10,"capacity-team","容量测试团队","synthetic","active",1,now,now]],1);
  seedWrites += await insertRows(dbId,"team_members",
    ["team_id","user_id","status","joined_at","left_at"],
    [[10,1,"active",now,null],[10,2,"active",now,null],[10,3,"active",now,null]],3);
  seedWrites += await insertRows(dbId,"projects",
    ["id","team_id","project_key","name","description","status","created_by","created_at","updated_at"],
    [[100,10,"capacity-project","容量测试项目","synthetic","active",1,now,now]],1);
  seedWrites += await insertRows(dbId,"project_members",
    ["project_id","user_id","status","joined_at","left_at"],
    [[100,1,"active",now,null],[100,2,"active",now,null],[100,3,"active",now,null]],3);
  seedWrites += await insertRows(dbId,"user_roles",
    ["user_id","role_id","scope_type","scope_id","granted_by","created_at"],
    [[1,1,"global",null,1,now],[2,3,"team",10,1,now],[3,4,"team",10,2,now],[2,5,"project",100,1,now],[3,6,"project",100,2,now]],5);

  const tasks = [];
  const events = [];
  const updates = [];
  for (let i = 0; i < 100; i++) {
    const id = 10000 + i;
    const blocked = i % 10 === 0;
    const done = i % 10 === 1;
    const status = blocked ? "blocked" : done ? "done" : "in_progress";
    const progress = done ? 100 : 40;
    const created = now - (i % 30) * DAY - i * 1000;
    const updated = created + 20000;
    tasks.push([id,"CAP-" + id,"合成容量任务 " + id,10,i % 2 === 0 ? 100 : null,2,3,
      "manager_assigned",status,"normal",progress,30,0,1,created,updated,day,day,done ? updated : null]);
    for (let e = 0; e < 3; e++) {
      let type = "task.progress_updated";
      if (e === 0) type = "task.created";
      else if (blocked && e === 1) type = "task.blocked";
      else if (done && e === 4) type = "task.completed_first";
      events.push([id,e % 2 === 0 ? 2 : 3,type,type === "task.progress_updated" ? "progress" : null,
        null,type === "task.progress_updated" ? String(20 + e * 5) : null,null,created + e * 1000]);
    }
    for (let u = 0; u < 1; u++) {
      const before = 20 + u * 10;
      updates.push([id,3,before,before+10,"合成进展 " + (u+1),
        blocked ? "等待合成依赖" : null,blocked ? "继续跟进" : null,created + u * 2000]);
    }
  }

  seedWrites += await insertRows(dbId,"tasks",
    ["id","task_no","title","team_id","project_id","creator_id","assignee_id","source","status","priority","progress","estimate_minutes","requires_review","version","created_at","updated_at","due_date","original_due_date","completed_at"],tasks,40);
  seedWrites += await insertRows(dbId,"task_events",
    ["task_id","actor_id","event_type","field_name","old_value","new_value","reason","created_at"],events,80);
  seedWrites += await insertRows(dbId,"task_updates",
    ["task_id","author_id","progress_before","progress_after","content","blocker","next_step","created_at"],updates,80);
  if (observedRowsWritten > D1_CAPACITY_TEST_WRITE_BUDGET_ROWS) {
    throw new Error("合成数据写入已超过本轮 D1 Free rows_written 预算；停止查询并清理临时库");
  }

  const rowCounts = {};
  for (const table of ["users","teams","team_members","projects","project_members","user_roles","tasks","task_events","task_updates","task_blocked_intervals"]) {
    const result = await q(dbId,"SELECT COUNT(*) AS count FROM " + table);
    rowCounts[table] = Number(result.rows[0]?.count || 0);
  }

  const queryRoot = resolve(process.cwd(),"../task-domain/queries");
  const loadSql = (name) => readFileSync(join(queryRoot,name),"utf8");
  const querySpecs = [
    { key:"task_list", sql:loadSql("task_list.sql"), params:[2,null,null,null,0,null,null,null,null,51,null,null] },
    { key:"personal_metrics", sql:loadSql("personal_task_time_metrics.sql"), params:[3,day,String(start),String(now),String(now)] },
    { key:"team_metrics", sql:loadSql("scope_task_time_metrics.sql"), params:[2,"team",10,day,String(start),String(now),String(now)] },
  ];
  const report = {
    benchmark:"Cloudflare D1 REST query-plane synthetic capacity test",
    started_at:new Date().toISOString(),
    database_id:dbId,
    users:[5,10],
    workload_per_user: "one query per virtual user; balanced task_list/personal_metrics/team_metrics mix",
    queries_per_user: 1,
    conservative_rows_read_reservation_per_query: D1_QUERY_READ_RESERVATIONS,
    reservation_basis: "Previous remote report max rows_read by query was task_list=359, personal_metrics=38586, team_metrics=34593; reservations add approximately 30% headroom and are checked against actual accumulated rows_read before each tier.",
    synthetic_rows_requested:{users:users.length,tasks:tasks.length,task_events:events.length,task_updates:updates.length},
    seed_rows_written:seedWrites,row_counts:rowCounts,tiers:[],total_rows_read:observedRowsRead,total_rows_written:observedRowsWritten,errors:[],
    reserved_rows_read: 0,budget_checks:[],skipped_tiers:[],stop_reason:null,
    daily_free_read_budget_guard:D1_CAPACITY_TEST_READ_BUDGET_ROWS,
    account_daily_read_limit_rows:D1_ACCOUNT_DAILY_READ_LIMIT_ROWS,
    daily_free_write_budget_guard:D1_CAPACITY_TEST_WRITE_BUDGET_ROWS,
    evidence_scope:"直接调用 Cloudflare D1 REST SQL API；不是完整 Worker HTTP 端到端延迟测试，不替代生产 Worker/API 验收。",
  };

  for (const concurrency of [5,10]) {
    const samples = Object.fromEntries(querySpecs.map((item) => [item.key,[]]));
    // 每位虚拟用户只发一条代表性 SQL；三类查询按用户索引轮换。
    // 每个档位启动前，用历史实测值加约 30% 余量预留，并与本进程累计实际 rows_read 比较。
    const tierPlan = buildBalancedTierPlan(querySpecs, concurrency);
    const tierReservation = calculateTierReadReservation(tierPlan, D1_QUERY_READ_RESERVATIONS);
    const admission = assessReadBudget({
      actualRowsRead: observedRowsRead,
      reservedRowsRead: tierReservation.totalRowsRead,
      budgetRows: report.daily_free_read_budget_guard,
    });
    report.budget_checks.push({
      concurrency,
      actual_rows_read_before_tier: admission.actualRowsRead,
      tier_reserved_rows_read: tierReservation.totalRowsRead,
      projected_rows_read: admission.projectedRowsRead,
      budget_rows: admission.budgetRows,
      allowed: admission.allowed,
      counts_by_query: tierReservation.countsByQuery,
    });
    if (!admission.allowed) {
      report.skipped_tiers.push({
        concurrency,
        reason: "conservative_read_budget_reservation",
        actual_rows_read: admission.actualRowsRead,
        tier_reserved_rows_read: admission.reservedRowsRead,
        projected_rows_read: admission.projectedRowsRead,
        remaining_rows_read: admission.remainingRowsRead,
        budget_rows: admission.budgetRows,
      });
      report.stop_reason = "conservative_read_budget_reservation";
      process.stdout.write(JSON.stringify({
        concurrency,
        skipped: true,
        reason: report.stop_reason,
        actual_rows_read: admission.actualRowsRead,
        tier_reserved_rows_read: admission.reservedRowsRead,
        projected_rows_read: admission.projectedRowsRead,
        remaining_rows_read: admission.remainingRowsRead,
        budget_rows: admission.budgetRows,
      }) + "\n");
      break;
    }
    const tierReserved = tierReservation.totalRowsRead;
    report.reserved_rows_read += tierReserved;
    const tierStart = performance.now();
    await Promise.all(tierPlan.map(async (spec,userIndex) => {
      try {
        const result = await q(dbId,spec.sql,spec.params);
        samples[spec.key].push({
          user_index:userIndex,network_ms:Number(result.elapsed.toFixed(3)),
          duration_ms:Number(result.meta.duration || 0),rows_read:Number(result.meta.rows_read || 0),
          rows_written:Number(result.meta.rows_written || 0),size_after:Number(result.meta.size_after || 0),
          rows_returned:result.rows.length,
        });
      } catch (error) {
        report.errors.push({concurrency,user_index:userIndex,query:spec.key,message:String(error?.message || error)});
      }
    }));
    report.total_rows_read = observedRowsRead;
    report.total_rows_written = observedRowsWritten;
    const summaries = {};
    for (const spec of querySpecs) summaries[spec.key] = summarize(samples[spec.key]);
    report.tiers.push({
      concurrency,planned_requests:concurrency,queries_per_user:1,
      reserved_rows_read:tierReserved,
      elapsed_ms:Number((performance.now()-tierStart).toFixed(3)),summaries,samples,
    });
    writeFileSync(join(tempDir,"d1-capacity-report.json"),JSON.stringify(report,null,2) + "\n");
    process.stdout.write(JSON.stringify({
      concurrency,planned_requests:concurrency,reserved_rows_read:tierReserved,
      summaries,rows_read_total:report.total_rows_read,
      rows_written_total:report.total_rows_written,errors:report.errors.length,
    }) + "\n");
    if (report.total_rows_read > report.daily_free_read_budget_guard) {
      report.errors.push({message:"实测 rows_read 超过低并发容量测试 500,000 行预算；本档请求完成后才返回 meta，已停止后续并发档位"});
      report.stop_reason = "actual_rows_read_exceeded_guard";
      break;
    }
    if (report.total_rows_read >= report.daily_free_read_budget_guard) {
      report.stop_reason = "actual_rows_read_reached_guard";
      break;
    }
  }

  report.total_rows_read = observedRowsRead;
  report.total_rows_written = observedRowsWritten;
  report.completed_at = new Date().toISOString();
  if (report.total_rows_read > report.daily_free_read_budget_guard) report.errors.push({message:"远程 D1 rows_read 已超过本轮低并发测试 500,000 行预算"});
  if (report.total_rows_written > report.daily_free_write_budget_guard) report.errors.push({message:"远程 D1 写入量超过低并发测试保护阈值 12,000 rows"});
  report.status = report.errors.length > 0
    ? "failed"
    : report.skipped_tiers.length > 0
      ? "partial_budget_guard"
      : report.tiers.length === 2
        ? "complete"
        : "partial";
  report.remaining_rows_read_budget = Math.max(0, report.daily_free_read_budget_guard - report.total_rows_read);
  writeFileSync(join(tempDir,"d1-capacity-report.json"),JSON.stringify(report,null,2) + "\n");
  process.stdout.write(JSON.stringify({
    completed_at:report.completed_at,status:report.status,
    completed_concurrency_tiers:report.tiers.map((tier) => tier.concurrency),
    skipped_tiers:report.skipped_tiers,
    total_rows_read:report.total_rows_read,
    remaining_rows_read_budget:report.remaining_rows_read_budget,
    total_rows_written:report.total_rows_written,errors:report.errors,
    report_path:join(tempDir,"d1-capacity-report.json"),
  },null,2) + "\n");
  // 因预算预留而安全跳过 100 用户档属于受保护的部分完成，不算运行错误。
  if (report.errors.length > 0) process.exitCode = 1;
}

async function cleanup() {
  const dbId = process.env.CAPACITY_DB_ID;
  if (!dbId) return;
  await cf("/accounts/" + accountId + "/d1/database/" + dbId,{method:"DELETE"});
  process.stdout.write("已删除临时容量数据库 " + dbId + "。\n");
}

if (mode === "quota-preflight") await quotaPreflight();
else if (mode === "quota-preflight-readonly") await quotaPreflight(true);
else if (mode === "provision") await provision();
else if (mode === "seed-and-measure") await seedAndMeasure();
else if (mode === "cleanup") await cleanup();
else throw new Error("未知运行模式：" + mode);
