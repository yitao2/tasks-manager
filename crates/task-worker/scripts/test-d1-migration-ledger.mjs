import assert from "node:assert/strict";
import test from "node:test";

import { compareMigrationLedger } from "./d1-migration-ledger.mjs";

test("verifies an exact production migration ledger without writes", () => {
  const result = compareMigrationLedger(
    ["0001_identity.sql", "0002_tasks.sql"],
    ["0001_identity.sql", "0002_tasks.sql"],
  );
  assert.deepEqual(result, { verified: true, pending: [], unknown: [] });
});

test("reports local migrations that have not been applied", () => {
  const result = compareMigrationLedger(
    ["0001_identity.sql", "0002_tasks.sql"],
    ["0001_identity.sql"],
  );
  assert.deepEqual(result, {
    verified: false,
    pending: ["0002_tasks.sql"],
    unknown: [],
  });
});

test("reports ledger entries absent from the current repository", () => {
  const result = compareMigrationLedger(
    ["0001_identity.sql"],
    ["0001_identity.sql", "legacy.sql"],
  );
  assert.deepEqual(result, {
    verified: false,
    pending: [],
    unknown: ["legacy.sql"],
  });
});

test("rejects duplicate and malformed migration names", () => {
  assert.throws(() => compareMigrationLedger(["0001.sql", "0001.sql"], []), /duplicate/);
  assert.throws(() => compareMigrationLedger([""], []), /non-empty strings/);
  assert.throws(() => compareMigrationLedger([], ["0001.sql", "0001.sql"]), /duplicate/);
});

test("does not treat an empty local migration directory as verified", () => {
  assert.deepEqual(compareMigrationLedger([], []), {
    verified: false,
    pending: [],
    unknown: [],
  });
});
