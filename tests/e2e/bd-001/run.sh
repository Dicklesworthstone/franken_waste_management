#!/usr/bin/env bash
# BD-001: Mirror binary CAS + fsqlite snapshot writer (WARC/gzip import, byte-identical re-read,
# bitemporal cuts, INV-P13/INV-TWIN-6, REF-253/231/530) end to end.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-001-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=2

OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo test --manifest-path ingest/Cargo.toml -j 1 --locked \
    -p fwaste-mirror --test mirror_cli cli_end_to_end_bd_001_warc_import_read_and_fetch_failed \
    -- --nocapture --test-threads 1 2>&1)"
rc=$?
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"bead":"BD-001"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-001: cargo exit $rc, $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi

timeout -k 10 1800 cargo test --manifest-path ingest/Cargo.toml -j 1 --locked \
  -p fwaste-ingest --test bd_001_mirror || exit 8
echo "bd-001: mirror WARC/CAS/fsqlite suite verified; $n steps logged under $RUN_ID"
