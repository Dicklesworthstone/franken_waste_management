#!/usr/bin/env bash
# BD-084a / GATE-DECIDE-01 (M0 arm): the E124 special-waste card in closed form, through the real verb
# `fwaste quote special --profile <file>`, end to end.
#
# `cargo test -p fwaste-cli --test quote_special` (through rch) runs the `fwaste` binary on profile files: E124 over
# a life set of [8, 20] yr (indeterminate, T* = 13.18 yr, robust-accept price $61.78/st), the robust cases on either
# side of the flip, an AUF interval, the undiscounted case, the four refusals (REF-808, REF-174, REF-185, REF-122) and
# malformed calls. Each step prints one ADR-VER-04 line under this run id. The known-answer rows KA-WST-60, 61, 61b,
# 61c and 62 run from the KA register in `cargo test -p xtask --test ka_register`.
#
#   bash tests/e2e/gate-decide-01-m0-arm/bd-084a.sh
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-084a-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=21

OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo test -j 1 --locked -p fwaste-cli --test quote_special -- --nocapture --test-threads 1 2>&1)"
rc=$?
LINES="$(printf '%s\n' "$OUT" | grep -E '^\{"bead":"BD-084a"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-084a: cargo exit $rc, $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi
echo "bd-084a: the card ran end to end; $n steps logged under $RUN_ID"
