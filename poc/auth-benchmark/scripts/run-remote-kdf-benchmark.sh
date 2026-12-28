#!/usr/bin/env bash
set -euo pipefail

# 只对当前 GitHub Run / 算法进行合成数据远程测量；不得改成公开 URL 或生产数据。
[[ "${BENCHMARK_RUN_ID:-}" =~ ^[1-9][0-9]*$ ]]
[[ "${BENCHMARK_RUN_ATTEMPT:-}" =~ ^[1-9][0-9]*$ ]]
: "${RUNNER_TEMP:?GitHub Actions runner temporary directory is required}"

report="$RUNNER_TEMP/auth-benchmark-report.txt"
: > "$report"
echo "remote_algorithms=argon2id,pbkdf2-webcrypto" >> "$report"
echo "cold_samples_per_algorithm=1" >> "$report"
echo "warm_waves_per_concurrency=30" >> "$report"
echo "scrypt_remote_test=skipped_128MiB_theoretical_memory_baseline" >> "$report"

cleanup() {
  if [[ -n "${wrangler_pid:-}" ]]; then
    kill -- "-$wrangler_pid" >/dev/null 2>&1 || true
    wait "$wrangler_pid" >/dev/null 2>&1 || true
    wrangler_pid=""
  fi
}

for algorithm in argon2id pbkdf2-webcrypto; do
  benchmark_name="teamwork-auth-benchmark-$BENCHMARK_RUN_ID-$BENCHMARK_RUN_ATTEMPT-$algorithm"
  cp "$RUNNER_TEMP/auth-benchmark-wrangler.base.toml" wrangler.toml
  BENCHMARK_WORKER_NAME="$benchmark_name" node scripts/apply-benchmark-worker-name.mjs
  echo "$benchmark_name" >> "$RUNNER_TEMP/auth-benchmark-worker-names.txt"

  log="$RUNNER_TEMP/wrangler-$algorithm.log"
  setsid npx wrangler dev --remote --ip 127.0.0.1 --port 8787 >"$log" 2>&1 &
  wrangler_pid=$!
  trap cleanup EXIT

  cold_response="$RUNNER_TEMP/response-$algorithm-cold.txt"
  ready=false
  for attempt in $(seq 1 90); do
    status="$(curl --silent --show-error --connect-timeout 2 --max-time 30 --output "$cold_response" --write-out "%{http_code}" "http://127.0.0.1:8787/bench/$algorithm" 2>/dev/null || true)"
    if [[ "$status" == "200" ]] && grep -Eq '^ok, output_bytes=32, wall_time_ms=' "$cold_response"; then
      ready=true
      echo "algorithm=$algorithm cold_request=success" | tee -a "$report"
      break
    fi
    if [[ -n "$status" && "$status" != "000" ]]; then
      echo "Remote Dev 已响应，但冷请求状态码或响应体不正确。"
      exit 1
    fi
    if ! kill -0 "$wrangler_pid" >/dev/null 2>&1; then
      echo "Wrangler Remote Dev 在本地代理就绪前退出；原始诊断日志仅保留在 runner 临时目录。"
      exit 1
    fi
    sleep 2
  done
  test "$ready" = true || {
    echo "Remote Dev 未在 180 秒内就绪；原始诊断日志仅保留在 runner 临时目录。"
    exit 1
  }

  for concurrency in 1 2 5 10; do
    echo "algorithm=$algorithm concurrency=$concurrency waves=30" | tee -a "$report"
    for repetition in $(seq 1 30); do
      pids=()
      result_files=()
      for index in $(seq 1 "$concurrency"); do
        response="$RUNNER_TEMP/response-$algorithm-$concurrency-$repetition-$index.txt"
        result="$RUNNER_TEMP/result-$algorithm-$concurrency-$repetition-$index.txt"
        (
          status="$(curl --silent --show-error --connect-timeout 3 --max-time 30 --output "$response" --write-out "%{http_code}" "http://127.0.0.1:8787/bench/$algorithm" 2>/dev/null || true)"
          if [[ "$status" == "200" ]] && grep -Eq '^ok, output_bytes=32, wall_time_ms=' "$response"; then
            echo "ok status=$status" > "$result"
          else
            echo "fail status=${status:-000}" > "$result"
            exit 1
          fi
        ) &
        pids+=("$!")
        result_files+=("$result")
      done

      batch_failed=0
      for pid in "${pids[@]}"; do
        if ! wait "$pid"; then batch_failed=1; fi
      done
      for result in "${result_files[@]}"; do
        if [[ -f "$result" ]]; then
          echo "algorithm=$algorithm concurrency=$concurrency wave=$repetition $(cat "$result")" >> "$report"
        else
          echo "algorithm=$algorithm concurrency=$concurrency wave=$repetition fail missing_result" >> "$report"
          batch_failed=1
        fi
      done
      if [[ "$batch_failed" -ne 0 ]]; then
        echo "至少一个合成 KDF 请求失败；当前算法的 benchmark 失败。"
        exit 1
      fi
    done
  done

  cleanup
  trap - EXIT
  echo "algorithm=$algorithm remote_session_stopped=true" | tee -a "$report"
done

echo "expected_requests_per_algorithm=541" >> "$report"
echo "expected_total_requests=1082" >> "$report"
