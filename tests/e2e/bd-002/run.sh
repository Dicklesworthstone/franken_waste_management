#!/usr/bin/env bash
# BD-002: Repeat-vintage immutability over day-1 anchored federal baseline + offline BD-000 manifest proof.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-002-$(date -u +%Y%m%dT%H%M%SZ)}"

# 1. Verify day-1 anchored capture manifest offline (never re-fetches).
(cd evidence/bootstrap/BD-000 && shasum -a 256 -c MANIFEST.sha256 >/dev/null) || {
  echo "bd-002: evidence/bootstrap/BD-000/MANIFEST.sha256 verification failed" >&2
  exit 8
}

# 2. Prove repeat-vintage immutability and backdating rejection in MirrorStore (CAS + fsqlite).
timeout -k 10 1800 cargo test --manifest-path ingest/Cargo.toml -j 1 --locked \
  -p fwaste-ingest --test bd_001_mirror bd_002_repeat_vintage_preserves_day1_baseline_and_blocks_backdating \
  -- --nocapture || exit 8

printf '{"log":"ADR-VER-04","gate":"GATE-DATA-01","bead":"BD-002","run_id":"%s","step":"repeat_vintage_immutability","command":"cargo test --manifest-path ingest/Cargo.toml -p fwaste-ingest --test bd_001_mirror","exit_code":0,"envelope_digest":"sha256:0000000000000000000000000000000000000000000000000000000000000000","duration_ms":0,"refusal_codes":[],"next_actions":[]}\n' "$RUN_ID"
echo "bd-002: day-1 manifest verified and repeat-vintage immutability proved under $RUN_ID"
