#!/usr/bin/env bash
# e2e:bd-037. Separate workspaces must agree on the exact two files.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-037-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
export RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID
cargo_command=(cargo)
if [[ -n "${FWASTE_CARGO_TOOLCHAIN:-}" ]]; then
    [[ "$FWASTE_CARGO_TOOLCHAIN" =~ ^[+][A-Za-z0-9_.-]+$ ]] || exit 2
    cargo_command+=("$FWASTE_CARGO_TOOLCHAIN")
fi

run_handoff() {
    local lane="$1" output
    shift
    if ! output=$(timeout -k 10 1800 "${cargo_command[@]}" test -j 1 --locked \
        --config profile.test.debug=false "$@" source_catalog_handoff \
        -- --exact --show-output --test-threads 1 --color never 2>&1) ||
        ! printf '%s\n' "$output" | python3 -I -B tests/e2e/bd-037/check.py "$lane"; then
        printf '%s\n' "$output" | tail -40 >&2
        exit 8
    fi
}

run_handoff mirror --manifest-path ingest/Cargo.toml -p fwaste-mirror --test mirror_cli
run_handoff agent -p fwaste-cli --test source
