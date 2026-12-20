#!/usr/bin/env bash
# BD-001: Mirror binary CAS + fsqlite snapshot writer (WARC/gzip import, byte-identical re-read,
# bitemporal cuts, INV-P13/INV-TWIN-6, REF-253/231/530) end to end.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-001-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
export RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID
CARGO=(cargo)
if [[ -n "${FWASTE_CARGO_TOOLCHAIN:-}" ]]; then
  [[ "$FWASTE_CARGO_TOOLCHAIN" =~ ^[+][A-Za-z0-9_.-]+$ ]] || exit 2
  CARGO+=("$FWASTE_CARGO_TOOLCHAIN")
fi
CARGO+=(test --manifest-path ingest/Cargo.toml -j 1 --locked --config profile.test.debug=false)

OUT="$(timeout -k 10 1800 "${CARGO[@]}" -p fwaste-mirror --test mirror_cli cli_end_to_end_bd_001_ \
    -- --show-output --test-threads 1 --color never 2>&1)"
rc=$?
if [ "$rc" -ne 0 ] || ! printf '%s\n' "$OUT" | python3 -I -B "$HERE/check.py"; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-001: incomplete CLI run $FWASTE_E2E_RUN_ID (cargo exit $rc)" >&2
  exit 8
fi

timeout -k 10 1800 "${CARGO[@]}" -p fwaste-ingest --test bd_001_mirror || exit 8
echo "bd-001: mirror WARC/CAS/fsqlite tests passed under $FWASTE_E2E_RUN_ID"
if [[ -n "${FWASTE_BD001_WORK:-}" ]]; then
  exec timeout -k 10 1800 python3 -I -B "$HERE/admission.py" "$FWASTE_BD001_WORK" \
    --binary "${FWASTE_MIRROR:-fwaste-mirror}"
fi
echo "bd-001: local capture replay not requested. Set FWASTE_BD001_WORK to a new private directory." >&2
