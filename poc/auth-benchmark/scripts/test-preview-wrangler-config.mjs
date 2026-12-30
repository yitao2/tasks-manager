import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import { validatePreviewWranglerConfig } from "./validate-preview-wrangler-config.mjs";

const valid = readFileSync(new URL("../wrangler.preview.toml", import.meta.url), "utf8");

test("accepts the isolated Preview config with fail-closed auth and observability", () => {
  assert.equal(validatePreviewWranglerConfig(valid), true);
});

test("rejects workers.dev and disabled Preview URLs", () => {
  assert.throws(
    () => validatePreviewWranglerConfig(valid.replace("workers_dev = false", "workers_dev = true")),
    /关闭 workers_dev/,
  );
  assert.throws(
    () => validatePreviewWranglerConfig(valid.replace("preview_urls = true", "preview_urls = false")),
    /启用 Preview URL/,
  );
});

test("rejects a missing fail-closed auth setting", () => {
  assert.throws(
    () => validatePreviewWranglerConfig(valid.replace('BENCHMARK_REQUIRE_AUTH = "true"', 'BENCHMARK_REQUIRE_AUTH = "false"')),
    /强制 Bearer 认证/,
  );
  assert.throws(
    () => validatePreviewWranglerConfig(valid.replace('BENCHMARK_AUTH_EXPIRES_AT = "0"', 'BENCHMARK_AUTH_EXPIRES_AT = "not-a-time"')),
    /Unix 过期时间/,
  );
  assert.throws(
    () => validatePreviewWranglerConfig(valid.replace("[previews.vars]\nBENCHMARK_REQUIRE_AUTH = \"true\"\n", "")),
    /强制 BENCHMARK_REQUIRE_AUTH/,
  );
});

test("rejects bindings, unknown root keys, sections, and section keys", () => {
  const invalid = [
    valid.replace('preview_urls = true', 'preview_urls = true\nd1_databases = []'),
    valid.replace('preview_urls = true', 'preview_urls = true\naccount_id = "secret"'),
    valid.replace('[previews.vars]', '[vars]'),
    valid.replace('[previews.vars]', '[previews.vars]\nAPI_TOKEN = "unsafe"'),
    valid.replace('[previews.observability]', '[previews.observability]\nhead_sampling_rate = 1'),
    valid.replace('[previews.observability]', '[unsafe.section]\nfoo = true\n\n[previews.observability]'),
  ];
  for (const config of invalid) {
    assert.throws(() => validatePreviewWranglerConfig(config));
  }
});

test("rejects duplicate sections and duplicate keys", () => {
  assert.throws(
    () => validatePreviewWranglerConfig(valid + "\n[previews.vars]\nBENCHMARK_REQUIRE_AUTH = \"true\"\n"),
    /重复的 section/,
  );
  assert.throws(
    () => validatePreviewWranglerConfig(valid.replace('preview_urls = true', 'preview_urls = true\npreview_urls = false')),
    /重复或无效配置项/,
  );
});
