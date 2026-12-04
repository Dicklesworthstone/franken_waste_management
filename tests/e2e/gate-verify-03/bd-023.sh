#!/usr/bin/env bash
# BD-023 / GATE-VERIFY-03: the e2e step runner (tests/e2e/harness.py) logs every step in the ADR-VER-04 schema the
# verifier checks, and a planted failing step prints its last envelope and a next action that runs.
#
# One leg: `cargo test -p fwaste-cli --test e2e_harness` (through rch) drives the harness against the real `fwaste`
# binary: a passing step, a planted failing step, an expected refusal and a step killed at its deadline, each
# printing one ADR-VER-04 line under this run's id; and the harness's own usage errors.
#
#   bash tests/e2e/gate-verify-03/bd-023.sh
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-023-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=4

OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo test -j 1 --locked -p fwaste-cli --test e2e_harness -- --nocapture --test-threads 1 2>&1)"
rc=$?
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"bead":"BD-023"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-023: cargo exit $rc, $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi
echo "bd-023: the step runner logged $n steps under $RUN_ID and a planted failure explained itself"
