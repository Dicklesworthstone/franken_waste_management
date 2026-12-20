#!/usr/bin/env bash
# BD-006 / GATE-DATA-05: Restore drill replays to identical committed prefix; authorized payload expiry leaves
# explicit Expired (REF-511, never cache hit); expired retention lease refused (REF-511); circular validation
# refused (REF-251); capture report lists captured, unavailable, and alternate sources.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-006-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
export RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID
CARGO=(cargo)
if [[ -n "${FWASTE_CARGO_TOOLCHAIN:-}" ]]; then
  [[ "$FWASTE_CARGO_TOOLCHAIN" =~ ^[+][A-Za-z0-9_.-]+$ ]] || exit 2
  CARGO+=("$FWASTE_CARGO_TOOLCHAIN")
fi
CARGO+=(test --manifest-path ingest/Cargo.toml -j 1 --locked --config profile.test.debug=false)

OUT="$(timeout -k 10 1800 "${CARGO[@]}" \
    -p fwaste-mirror --test mirror_cli cli_end_to_end_gate_data_03_04_05_and_capture_report \
    -- --show-output --test-threads 1 --color never 2>&1)"
rc=$?
if [ "$rc" -ne 0 ] || ! printf '%s\n' "$OUT" | python3 -I -B "$HERE/../bd-001/check.py" --restore; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-006: incomplete CLI run $FWASTE_E2E_RUN_ID (cargo exit $rc)" >&2
  exit 8
fi

timeout -k 10 1800 "${CARGO[@]}" -p fwaste-ingest --test gate_data_05_restore || exit 8
echo "bd-006: mirror backup and restore tests passed under $FWASTE_E2E_RUN_ID"
