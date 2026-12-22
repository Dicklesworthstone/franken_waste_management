#!/usr/bin/env bash
# Supplement the registered Rust suite with the installed mirror and the offline reader.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-227-native-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
mirror=${FWASTE_MIRROR:-data/bin/fwaste-mirror}
base=tests/e2e/bd-227
step=(python3 -I -B tests/e2e/harness.py step --gate GATE-TWIN-01 --bead BD-227)
check=(python3 -I -B tools/decision_checks/check.py f3 --markets "$base/markets.json" --report - --exact-tail)
timeout -k 10 620 "${step[@]}" --step native-permutations --timeout 600 -- python3 -I -B "$base/native.py" "$mirror"
replay_native() {
  timeout -k 10 15 "$mirror" twin-f3-eval --markets "$base/markets.json" |
    timeout -k 10 55 "${step[@]}" --step "$1" --timeout 35 -- "${check[@]}"
}
replay_native registered
sed 's/"wrong_robust_ub95":"0.0517"/"wrong_robust_ub95":"0.0500"/' "$base/mirror.json" |
  timeout -k 10 55 "${step[@]}" --step altered-bound --expect 8 --timeout 35 -- "${check[@]}"
replay_native recover
