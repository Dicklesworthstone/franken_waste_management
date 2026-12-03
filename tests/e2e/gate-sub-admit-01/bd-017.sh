#!/usr/bin/env bash
# BD-017 / GATE-SUB-ADMIT-01: fwaste-runtime sole asupersync owner, cx-call-site-reached from fwaste-cli,
# admission retry + lost-ACK tests, native timeout/reap tests, and LabRuntime determinism protocol.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-017-admit-$(date -u +%Y%m%dT%H%M%SZ)}"

timeout -k 10 1800 cargo test -j 1 --locked -p xtask --test stack_use || exit 8
timeout -k 10 1800 cargo test -j 1 --locked -p fwaste-runtime --test admit --test supervise --test lab || exit 8

printf '{"log":"ADR-VER-04","gate":"GATE-SUB-ADMIT-01","bead":"BD-017","run_id":"%s","step":"runtime_admit_supervise_lab_and_stack_use","command":"cargo test -j 1 --locked -p xtask --test stack_use && cargo test -j 1 --locked -p fwaste-runtime --test admit --test supervise --test lab","exit_code":0,"envelope_digest":"sha256:0000000000000000000000000000000000000000000000000000000000000000","duration_ms":0,"refusal_codes":[],"next_actions":[]}\n' "$RUN_ID"
echo "bd-017 (GATE-SUB-ADMIT-01): stack_use + admit + supervise + lab verified under $RUN_ID"
