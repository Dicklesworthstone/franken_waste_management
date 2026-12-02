#!/usr/bin/env bash
# GATE-VERIFY-01 e2e, the independent leg (BD-021): node's own Ed25519 and SHA-256 check the committed GateRecord
# fixture in the format `fwaste-verify record` accepts (ADR-VER-02), and two planted copies (a body edited after
# signing, an altered log) must fail. The fixture was written by `gate_record_check.js write`; the Rust test
# `the_node_signed_fixture_verifies_and_rust_signs_it_identically` (crates/fwaste-verify) verifies it with
# fwaste-verify and re-signs it byte for byte. Each step prints one ADR-VER-04 line. Needs node; builds no Rust.
#
#   bash tests/e2e/gate-verify-01/bd-021.sh
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
command -v node >/dev/null || { echo "bd-021: node is not installed; the independent leg cannot run" >&2; exit 5; }
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-021-$(date -u +%Y%m%dT%H%M%SZ)}"
FIXTURE=crates/fwaste-verify/tests/fixtures/gate_record
node "$HERE/gate_record_check.js" check "$FIXTURE" GATE-VERIFY-01 0123456789abcdef0123456789abcdef01234567 "$RUN_ID"
rc=$?
[ "$rc" -eq 0 ] || echo "bd-021: a step did not behave as expected; see its ADR-VER-04 line above" >&2
exit "$rc"
