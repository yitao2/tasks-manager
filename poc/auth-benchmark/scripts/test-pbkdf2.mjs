import assert from "node:assert/strict";
import { webcrypto } from "node:crypto";

const password = new TextEncoder().encode("synthetic-password-for-benchmark-only");
const salt = new TextEncoder().encode("teamwork-benchmark-salt");
const key = await webcrypto.subtle.importKey(
  "raw",
  password,
  "PBKDF2",
  false,
  ["deriveBits"],
);
const bits = await webcrypto.subtle.deriveBits(
  {
    name: "PBKDF2",
    salt,
    iterations: 60_000,
    hash: "SHA-256",
  },
  key,
  256,
);
const actual = Buffer.from(bits).toString("hex");
const expected = "81c342fee79f9fb0d356c57bad684f1817f1111f0e8ffe51df4a5515e6f9403e";
assert.equal(actual, expected);
process.stdout.write("PBKDF2-HMAC-SHA256 60,000-iteration reference vector passed.\n");
