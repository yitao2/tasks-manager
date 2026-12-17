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
    iterations: 600_000,
    hash: "SHA-256",
  },
  key,
  256,
);
const actual = Buffer.from(bits).toString("hex");
const expected = "eb8c693f703a6fd7d52cfd56f4a7c30dab6f6ccb33c4bd18660e5024b01be474";
assert.equal(actual, expected);
process.stdout.write("PBKDF2-HMAC-SHA256 reference vector passed.\n");
