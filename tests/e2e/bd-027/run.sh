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
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-027-$(date -u +%Y%m%dT%H%M%SZ)}"
GOLDEN=crates/fwaste-verify/tests/golden/thin_trace_card.json
STEPS=8

command -v node >/dev/null || { echo "bd-027: node is not installed; the independent leg cannot run" >&2; exit 5; }
node "$HERE/card_check.js" check "$GOLDEN" "$RUN_ID" || { echo "bd-027: the golden card is not what node computes" >&2; exit 8; }

OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo test -j 1 --locked -p fwaste-verify --test thin_trace -- --nocapture --test-threads 1 2>&1)"
rc=$?
LINES="$(printf '%s\n' "$OUT" | grep -o '{"bead":"BD-027"[^}]*}\|{[^{}]*"log":"ADR-VER-04"[^{}]*"bead":"BD-027"[^{}]*}' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-027: cargo exit $rc, $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi
echo "bd-027: the trace ran and verified; $n steps logged under $RUN_ID, plus the independent card check"
