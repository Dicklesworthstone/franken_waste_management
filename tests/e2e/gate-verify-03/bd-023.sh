#!/usr/bin/env bash
# BD-023 / GATE-VERIFY-03: the e2e step runner (tests/e2e/harness.py) logs every step in the ADR-VER-04 schema the
# verifier checks, and a planted failing step prints its last envelope and a next action that runs.
#
# One leg: `cargo test -p fwaste-cli --test e2e_harness` (through rch) drives the harness against the real `fwaste`
# binary. Check a pass, a typo, a direct refusal, the same refusal masked by a pipe, and a timeout.
#
#   bash tests/e2e/gate-verify-03/bd-023.sh
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-023-$(python3 -I -B -c 'import uuid; print(uuid.uuid4().hex)')}"

OUT="$(RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo test -j 1 --locked -p fwaste-cli --test e2e_harness -- --nocapture --test-threads 1 2>&1)"
rc=$?
if [ "$rc" -ne 0 ] || ! printf '%s\n' "$OUT" | timeout -k 10 60 python3 -I -B "$HERE/check.py"; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-023: cargo exit $rc, incomplete or invalid control run $FWASTE_E2E_RUN_ID" >&2
  exit 8
fi
