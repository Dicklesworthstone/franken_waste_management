#!/usr/bin/env bash
# Replay the pinned public releases. Optional FWASTE_T1_STAGE also checks the staged FRS download.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
run="${FWASTE_E2E_RUN_ID:-bd-001-national-$(date -u +%Y%m%dT%H%M%SZ)-$$}"

step() {
    local name="$1" expected="$2" code="$3" line
    shift 3
    line="$(timeout -k 10 195 python3 -I -B tests/e2e/harness.py step --gate GATE-DATA-02 \
        --bead BD-001 --run-id "$run" --step "$name" --expect "$expected" --timeout 180 -- "$@")" || {
        printf '%s\n' "$line"
        return 8
    }
    printf '%s\n' "$line"
    jq -e --arg code "$code" 'if $code == "" then .refusal_codes == [] and .next_actions == []
        else .refusal_codes == ["FWASTE-REF-" + $code] and (.next_actions[0].why | length > 0) end' \
        <<< "$line" >/dev/null
}

lookup=(python3 -I -B tools/decision_checks/check.py national)
# Every filing and workbook row, including 67 signed contradictions and 200 withheld balances.
all=026f77395c7c0f442b05cf85e7e0a68775b90a95bd3822b1ecc1a34a0edf4480
both=d753f3fdcf3b720d4a10719599b46934f37a0206808451794529d4cf2077510a
step catalogue 0 "" "${lookup[@]}" --all-sites --expected-sha256 "$all"
# A negative remainder with 36 repeats, a gap, an empty annual table and a filing that stops early.
step history 0 "" "${lookup[@]}" --history --facility-id 1002655 --facility-id 1010693 \
    --facility-id 1000370 --facility-id 1000425 \
    --expected-sha256 4569b73c5f709bd42fd7fadaabb324593f11208aa37b22e1a6aa3fa3f85ddd02
step alias 0 "" "${lookup[@]}" --name "GROWS North" --state PA --expected-sha256 "$both"
step other-candidate 0 "" "${lookup[@]}" --lmop-id 21203 --expected-sha256 "$both"
# Fairless is the sole point inside the radius. Both LMOP candidates stay on the linked filing.
step near 0 "" "${lookup[@]}" --near 40.151865 -74.758443 1000 \
    --expected-sha256 22536d6db2735dc7d9d6d7dc7a224dc5586505edfebf66013055f48264284883
step program-only 0 "" "${lookup[@]}" --lmop-id 2295 --state VI \
    --expected-sha256 eafd0c07da174e630d9d02ae349affb0619198aed07c768f442e5dfe223d5811
step partial-batch 5 253 "${lookup[@]}" --facility-id 1007615 --facility-id 9999999
step early 5 253 "${lookup[@]}" --as-of 2026-12-01T05:46:20Z
step early-registry 5 253 "${lookup[@]}" --check-frs --as-of 2026-12-01T05:48:38Z
step point 3 230 "${lookup[@]}" --facility-id 1000191 --point
step wrong-digest 8 530 "${lookup[@]}" --lmop-id 2295 --expected-sha256 "$both"
if [[ -n "${FWASTE_T1_STAGE:-}" ]]; then
    # Keep local stage paths out of the command recorded by the harness.
    step staged-history 0 "" bash -c "exec \"\$@\" --stage \"\$FWASTE_T1_STAGE\"" _ "${lookup[@]}" \
        --all-sites --history --expected-sha256 861ee93f5c849db7e6c3bea8503f9a1f2ecfacf2fc1f464f928127fd56eb3c39
    step staged-registry 0 "" bash -c "exec \"\$@\" --stage \"\$FWASTE_T1_STAGE\"" _ "${lookup[@]}" \
        --all-sites --check-frs --expected-sha256 3f79fa5f33d60a13cad1183b87c202850f8d79a4df29fd1da885472b9055fa5b
fi
step recover 0 "" "${lookup[@]}" --facility-id 1007615 --as-of 2026-12-01T05:46:21Z --expected-sha256 "$both"
