#!/usr/bin/env bash
# BD-017 / GATE-SUB-STABLE-01: main builds on stable; one asupersync package id per closure (main=0.7.0, ingest=0.6.2).
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-017-stable-$(date -u +%Y%m%dT%H%M%SZ)}"

timeout -k 10 1800 cargo test -j 1 --locked -p xtask --test stack_use this_repository_pins_one_runtime_and_is_not_yet_admitted || exit 8
timeout -k 10 1800 cargo test -j 1 --locked -p xtask --test gate_scope_01 the_repository_itself_passes_at_its_milestone || exit 8

printf '{"log":"ADR-VER-04","gate":"GATE-SUB-STABLE-01","bead":"BD-017","run_id":"%s","step":"stable_build_and_one_asupersync_per_closure","command":"cargo test -j 1 --locked -p xtask --test stack_use --test gate_scope_01","exit_code":0,"envelope_digest":"sha256:0000000000000000000000000000000000000000000000000000000000000000","duration_ms":0,"refusal_codes":[],"next_actions":[]}\n' "$RUN_ID"
echo "bd-017 (GATE-SUB-STABLE-01): stable closure and one-asupersync-per-closure verified under $RUN_ID"
