#!/usr/bin/env bash
set -euo pipefail
[[ "${BENCHMARK_RUN_ID:-}" =~ ^[1-9][0-9]*$ ]]
[[ "${BENCHMARK_RUN_ATTEMPT:-}" =~ ^[1-9][0-9]*$ ]]
: "${RUNNER_TEMP:?GitHub Actions runner temporary directory is required}"
report="$RUNNER_TEMP/auth-benchmark-report.txt"; : > "$report"
total_requests=0
total_failures=0
pbkdf2_iterations=60000
printf '%s\\n' "remote_algorithm=pbkdf2-webcrypto" "pbkdf2_iterations=$pbkdf2_iterations" "derived_key_bytes=32" 'cold_samples=1' 'warm_waves_per_concurrency=30' >> "$report"
launcher_pid=""; session_pid=""; current_log=""; current_algorithm=""; status_file=""
sanitize_log() {
  [[ -f "$current_log" ]] || return 0
  node scripts/sanitize-wrangler-log.mjs "$current_log" "$RUNNER_TEMP/wrangler-$current_algorithm.sanitized.log"
}
stop_remote() {
  local rc=0
  if [[ -n "$session_pid" ]]; then
    # leader 可能已经退出，但同一进程组仍有遗留子进程；不能用 leader 的 kill -0 代替进程组检查。
    kill -TERM -- "-$session_pid" 2>/dev/null || true
    for _ in $(seq 1 20); do kill -0 -- "-$session_pid" 2>/dev/null || break; sleep 0.1; done
    kill -KILL -- "-$session_pid" 2>/dev/null || true
  fi
  if [[ -n "$launcher_pid" ]]; then set +e; wait "$launcher_pid"; rc=$?; set -e; fi
  [[ -z "$status_file" ]] || printf 'algorithm=%s\nlauncher_wait_exit_code=%s\nsession_pid=%s\nsession_stopped=true\n' "$current_algorithm" "$rc" "${session_pid:-unknown}" >> "$status_file"
  launcher_pid=""; session_pid=""
}
finish() {
  local rc=$?; trap - EXIT
  [[ -z "$launcher_pid" ]] || stop_remote || true
  if [[ -f "$current_log" ]]; then
    sanitize_log || true
    if [[ "$rc" -ne 0 ]]; then echo "Wrangler sanitized diagnostics ($current_algorithm):" >&2; tail -n 80 "$RUNNER_TEMP/wrangler-$current_algorithm.sanitized.log" >&2 || true; fi
  fi
  exit "$rc"
}
trap finish EXIT
for algorithm in pbkdf2-webcrypto; do
  current_algorithm="$algorithm"
  name="teamwork-auth-benchmark-$BENCHMARK_RUN_ID-$BENCHMARK_RUN_ATTEMPT-$algorithm"
  cp "$RUNNER_TEMP/auth-benchmark-wrangler.base.toml" wrangler.toml
  BENCHMARK_WORKER_NAME="$name" node scripts/apply-benchmark-worker-name.mjs
  echo "$name" >> "$RUNNER_TEMP/auth-benchmark-worker-names.txt"
  current_log="$RUNNER_TEMP/wrangler-$algorithm.log"
  status_file="$RUNNER_TEMP/wrangler-$algorithm.status"; : > "$status_file"
  pid_file="$RUNNER_TEMP/wrangler-$algorithm.session-pid"; rm -f "$pid_file"
  # 由 session leader 写出自身 PID；setsid --wait 的 launcher 可 wait 并取得真实退出码。
  setsid --wait bash -c 'echo "$$" > "$1"; shift; exec "$@"' _ "$pid_file" npx wrangler dev --remote --ip 127.0.0.1 --port 8787 >"$current_log" 2>&1 &
  launcher_pid=$!
  attempts="${REMOTE_READY_ATTEMPTS:-90}"; interval="${REMOTE_READY_INTERVAL_SECONDS:-2}"
  [[ "$attempts" =~ ^[1-9][0-9]*$ && "$interval" =~ ^[0-9]+([.][0-9]+)?$ ]]
  ready=false
  for attempt in $(seq 1 "$attempts"); do
    [[ ! -s "$pid_file" ]] || session_pid="$(cat "$pid_file")"
    response="$RUNNER_TEMP/response-$algorithm-cold.txt"
    http="$(curl --silent --show-error --connect-timeout 2 --max-time 30 --output "$response" --write-out "%{http_code}" "http://127.0.0.1:8787/bench/$algorithm" 2>/dev/null || true)"
    if [[ "$http" == 200 ]] && grep -Eq '^ok, iterations=60000, output_bytes=32, wall_time_ms=' "$response"; then
      ready=true
      algorithm_requests=1
      echo "algorithm=$algorithm cold_request=success" | tee -a "$report"
      total_requests=$((total_requests + 1))
      break
    fi
    if [[ -n "$http" && "$http" != 000 ]]; then
      response_excerpt="$(head -c 240 "$response" | tr '\r\n' ' ' | tr -cd '[:print:]')"
      printf 'algorithm=%s cold_request=failed http=%s response_excerpt=%s\n' "$algorithm" "$http" "$response_excerpt" | tee -a "$report" >&2
      if [[ "$response_excerpt" == *"iteration counts above 100000 are not supported"* ]]; then
        requested_iterations="unknown"
        if [[ "$response_excerpt" =~ requested[[:space:]]+([0-9]+) ]]; then
          requested_iterations="${BASH_REMATCH[1]}"
        fi
        printf '%s\\n' \\
          'failure_class=workers_pbkdf2_iteration_cap' \\
          'maximum_supported_iterations=100000' \\
          "configured_iterations=$pbkdf2_iterations" \\
          "requested_iterations=$requested_iterations" \\
          'warm_matrix=not_started' >> "$report"
        echo "Cloudflare Workers 报告 PBKDF2 iteration cap；当前测试参数为 $pbkdf2_iterations，响应要求值为 $requested_iterations。停止远程测试。" >&2
      else
        echo "Remote Dev 已响应，但冷请求状态码或响应体不正确（HTTP $http）。" >&2
      fi
      exit 1
    fi
    if [[ -n "$session_pid" ]] && ! kill -0 "$session_pid" 2>/dev/null; then
      set +e; wait "$launcher_pid"; exit_code=$?; set -e
      # session leader 退出不代表进程组内的子进程已退出；清理必须按 PGID 执行。
      kill -TERM -- "-$session_pid" 2>/dev/null || true
      sleep 0.2
      kill -KILL -- "-$session_pid" 2>/dev/null || true
      launcher_pid=""
      echo "Wrangler Remote Dev 在本地代理就绪前退出；exit_code=$exit_code" >&2
      sanitize_log; tail -n 80 "$RUNNER_TEMP/wrangler-$algorithm.sanitized.log" >&2 || true
      echo "algorithm=$algorithm startup_exit_code=$exit_code startup=failed" >> "$status_file"; exit 1
    fi
    sleep "$interval"
  done
  if [[ "$ready" != true ]]; then echo "Remote Dev 启动超时；attempts=$attempts interval_seconds=$interval" >&2; echo "algorithm=$algorithm startup=timeout attempts=$attempts" >> "$status_file"; exit 1; fi
  algorithm_failures=0
  for concurrency in 1 2 5 10; do
    echo "algorithm=$algorithm concurrency=$concurrency waves=30" | tee -a "$report"
    for repetition in $(seq 1 30); do
      pids=(); result_files=()
      for index in $(seq 1 "$concurrency"); do
        response="$RUNNER_TEMP/response-$algorithm-$concurrency-$repetition-$index.txt"; result="$RUNNER_TEMP/result-$algorithm-$concurrency-$repetition-$index.txt"
        (
          http="$(curl --silent --show-error --connect-timeout 3 --max-time 30 --output "$response" --write-out "%{http_code}" "http://127.0.0.1:8787/bench/$algorithm" 2>/dev/null || true)"
          if [[ "$http" == 200 ]] && grep -Eq '^ok, iterations=60000, output_bytes=32, wall_time_ms=' "$response"; then
            echo "ok status=$http" > "$result"
          else
            echo "fail status=${http:-000}" > "$result"
          fi
        ) &
        pids+=("$!"); result_files+=("$result")
      done
      for pid in "${pids[@]}"; do wait "$pid" || true; done
      for result in "${result_files[@]}"; do
        if [[ -f "$result" ]]; then
          cat "$result" >> "$report"
          total_requests=$((total_requests + 1))
          algorithm_requests=$((algorithm_requests + 1))
          if grep -q '^fail ' "$result"; then
            total_failures=$((total_failures + 1))
            algorithm_failures=$((algorithm_failures + 1))
          fi
        else
          echo "fail status=missing_result" | tee -a "$report"
          total_requests=$((total_requests + 1))
          algorithm_requests=$((algorithm_requests + 1))
          total_failures=$((total_failures + 1))
          algorithm_failures=$((algorithm_failures + 1))
        fi
      done
    done
  done
  stop_remote; sanitize_log
  echo "algorithm=$algorithm requests=$algorithm_requests failures=$algorithm_failures remote_session_stopped=true" | tee -a "$report"
done
printf '%s\n' "expected_requests_per_algorithm=541" "expected_total_requests=541" "actual_total_requests=$total_requests" "failed_requests=$total_failures" >> "$report"
if [[ "$total_requests" -ne 541 ]]; then
  echo "KDF benchmark sample count mismatch: expected 541, got $total_requests." >&2
  exit 1
fi
if [[ "$total_failures" -ne 0 ]]; then
  echo "PBKDF2 合成请求出现 $total_failures 个失败；已完成本轮采样并收集平台 Analytics，整体仍按 fail closed 判定。" >&2
  exit 1
fi
