#!/usr/bin/env bash
# Compare a reopened T1 CAS object and a separate file with the original archive. No native admission.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
work="$(mktemp -d "${BIG_SCRATCH:-data/week1}/check-payload.XXXXXXXX")"
run="${FWASTE_E2E_RUN_ID:-bd-001-${work##*.}}"
archive=epa.ghgrp_hh_tt-counts
reader=payload
sha=4bc80120391bd21dba45e684c33888a1ebf3f585b822b1d1bc6ec768f77cd6a5
page='{"url":"https://data.epa.gov/efservice/hh_landfill_info/COUNT/JSON","captured_at":"2026-12-01T05:29:39Z","sha256":"'"$sha"'"}'
record='<urn:uuid:9503C2E0-A76B-4DCF-BF86-5123CA33DD88>'
cited=$(jq -c --arg id "$record" '. + {record_id:$id}' <<< "$page")

step() {
    local name="$1" expected="$2" code="$3" line
    shift 3
    line="$(timeout -k 10 50 python3 -I -B tests/e2e/harness.py step --gate GATE-DATA-02 \
        --bead BD-001 --run-id "$run" --step "$name" --expect "$expected" --timeout 35 -- \
        python3 -I -B "tools/week1_capture/$reader.py" --archive "$archive" "$@")" || {
        printf '%s\n' "$line"
        return 8
    }
    printf '%s\n' "$line"
    jq -e --arg code "$code" 'if $code == "" then .refusal_codes == [] and .next_actions == []
        else .refusal_codes == ["FWASTE-REF-" + $code] and (.next_actions[0].why | length > 0) end' \
        <<< "$line" >/dev/null
}

step recover 0 "" --out "$work/entity" <<< "$page"
printf '%s  %s\n' "$sha" "$work/entity" | shasum -a 256 -c --quiet
step reread 0 "" --compare "$work/entity" <<< "$page" | tee "$work/first.jsonl"
reader=stage step stage 0 "" "$work/store" | tee "$work/stage.jsonl"
reader=stage step reopen 0 "" "$work/store" --check | tee "$work/reopen.jsonl"
jq -es 'length == 2 and .[0].envelope_digest == .[1].envelope_digest' \
    "$work/stage.jsonl" "$work/reopen.jsonl" >/dev/null
step compare-object 0 "" --compare-stage "$work/store" <<< "$page" | tee "$work/object.jsonl"
head -c 35 "$work/entity" > "$work/short"
step truncated 8 530 --compare "$work/short" <<< "$page"
object=cas/objects/8a/8c1da91114c5137a73ca55412352d96473537471b8bbb74c0430e4b1b6eb28
cmp "$work/entity" "$work/store/$object"
mkdir -p "$work/damaged/cas/objects/8a" "$work/damaged/cas/tmp"
step absent-object 8 530 --compare-stage "$work/damaged" <<< "$page"
cp "$work/short" "$work/damaged/$object"
step short-object 8 530 --compare-stage "$work/damaged" <<< "$page"
step missing 5 253 <<< "${page/hh_landfill_info/absent}"
step digest 8 530 <<< "${page/4bc80/0bc80}"
step time 8 531 <<< "${page/05:29:39/05:29:38}"
step wrong-record 8 531 <<< "${cited/9503C2E0/0503C2E0}"
step exact-record 0 "" --compare "$work/entity" <<< "$cited"
archive=ca.swis-fetch step restricted 7 252 <<< "$page"
step recovered 0 "" --compare "$work/entity" <<< "$page" | tee "$work/last.jsonl"
# Independent expected result for the 36-byte count, including its domain-separated CAS address.
jq -es 'length == 3 and all(.[]; .envelope_digest ==
    "sha256:5e541a46d5bd13ef101bc823a843b8f3ece94fb22d3c96fd43d0c7056b3865e1")' \
    "$work/first.jsonl" "$work/object.jsonl" "$work/last.jsonl" >/dev/null
