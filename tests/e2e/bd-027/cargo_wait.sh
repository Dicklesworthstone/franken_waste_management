#!/usr/bin/env bash
# The three ticket-trace entry points each spend up to 1800 s in Cargo.
# On a direct RCH run, leave room for the configured wait for a worker, as
# web/src/engines.ts does. The independent runner's outer limit is unchanged.
fwaste_trace_cargo_seconds() {
  local value wait_seconds
  for value in "${RCH_DAEMON_RESPONSE_TIMEOUT_SECS:-}" "${RCH_DAEMON_WAIT_RESPONSE_TIMEOUT_SECS:-}"; do
    # Never evaluate configuration text as shell arithmetic. Only the
    # captured decimal digits can enter the calculation, bounded to one day.
    if [[ "$value" =~ ^[[:space:]]*[+]?([0-9]{1,5})[[:space:]]*$ ]]; then
      wait_seconds=$((10#${BASH_REMATCH[1]}))
      if (( wait_seconds > 0 && wait_seconds <= 86400 )); then
        printf '%s\n' "$((1800 + wait_seconds))"
        return 0
      fi
    fi
  done
  printf '1800\n'
}
