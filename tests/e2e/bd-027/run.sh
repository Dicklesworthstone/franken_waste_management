#!/usr/bin/env bash
# BD-027 / GATE-SCOPE-02: the M0 thin trace, ticket → airspace debit → λ diagnostic → E124 card → receipt →
# fwaste-verify, end to end.
#
# Two legs, each printing ADR-VER-04 lines:
# 1. independent: node recomputes the E124 card with BigInt rationals and compares it byte for byte with the golden
#    the Rust test pins (tests/e2e/bd-027/card_check.js);
# 2. the trace itself: `cargo test -p fwaste-verify --test thin_trace` (through rch) runs the ticket, debit and card
#    through the real ledger, verifies the exported receipts with fwaste-verify, replays the bundle and plants the
#    refusals (REF-124, REF-170, REF-400, REF-532, REF-111, REF-141).
# No `fwaste` verb carries the trace before the M1 modules replace this fixture.
#
#   bash tests/e2e/bd-027/run.sh
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
source tests/e2e/bd-027/cargo_wait.sh || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-027-$(date -u +%Y%m%dT%H%M%SZ)}"
GOLDEN=crates/fwaste-verify/tests/golden/thin_trace_card.json
for tool in node python3; do
  command -v "$tool" >/dev/null || { echo "bd-027: $tool is not installed" >&2; exit 5; }
done
CARD="$(timeout -k 10 30 node "$HERE/card_check.js" check "$GOLDEN" "$RUN_ID")" || {
  printf '%s\n' "$CARD" >&2
  echo "bd-027: the golden card did not pass independent recomputation" >&2
  exit 8
}

OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" FWASTE_E2E_CARD_STEP="$CARD" \
  RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID,FWASTE_E2E_CARD_STEP \
  timeout -k 10 "$(fwaste_trace_cargo_seconds)" cargo test -j 1 --locked -p fwaste-verify --test thin_trace -- --nocapture --test-threads 1 2>&1)"
rc=$?
if [ "$rc" -ne 0 ] || ! printf '%s\n' "$OUT" | python3 -I "$HERE/check_trace.py" "$RUN_ID" "$CARD" --worker; then
  printf '%s\n' "$OUT" | grep -v '^BD027-OUTPUT ' | tail -40 >&2
  echo "bd-027: cargo exit $rc, trace verification failed under $RUN_ID" >&2
  exit 8
fi
if [ -z "${FWASTE_E2E_CAPTURE:-}" ]; then
  echo "bd-027: all nine steps verified under $RUN_ID"
fi
