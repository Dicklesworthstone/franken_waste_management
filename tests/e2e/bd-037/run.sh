#!/usr/bin/env bash
# The only bytes passed to the second worker are the reviewed synthetic pair.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../.." || exit 5
source tests/e2e/bd-027/cargo_wait.sh
check() {
    timeout -k 10 60 python3 -I -B tests/e2e/bd-037/check.py "$@"
}
if [[ $# == 1 && "$1" == --registration ]]; then
    check --registration
    exit 0
fi
[[ $# == 0 ]] || { echo 'usage: bash tests/e2e/bd-037/run.sh [--registration]' >&2; exit 2; }
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-037-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
unset FWASTE_E2E_SOURCE_FILES
export RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID
cargo_command=(cargo)
if [[ -n "${FWASTE_CARGO_TOOLCHAIN:-}" ]]; then
    [[ "$FWASTE_CARGO_TOOLCHAIN" =~ ^[+][A-Za-z0-9_.-]+$ ]] || exit 2
    cargo_command+=("$FWASTE_CARGO_TOOLCHAIN")
fi

run_handoff() {
    local output
    if ! output=$(timeout -k 10 "$(fwaste_trace_cargo_seconds)" "${cargo_command[@]}" test -j 1 --locked \
        --config profile.test.debug=false "$@" source_catalog_handoff \
        -- --exact --show-output --test-threads 1 --color never 2>&1); then
        printf '%s\n' "$output" | awk '!/^BD037-(OUTPUT|FILES) /' | tail -40 >&2
        exit 8
    fi
    printf '%s\n' "$output"
}

mirror=$(run_handoff --manifest-path ingest/Cargo.toml -p fwaste-mirror --test mirror_cli)
FWASTE_E2E_SOURCE_FILES=$(printf '%s\n' "$mirror" | check --extract)
export FWASTE_E2E_SOURCE_FILES
export RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID,FWASTE_E2E_SOURCE_FILES
agent=$(run_handoff -p fwaste-cli --test source)
printf '%s\nBD037-READER\n%s\n' "$mirror" "$agent" | check --relay
