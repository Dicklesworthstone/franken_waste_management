#!/usr/bin/env bash
# GATE-LEDGER-01 e2e, the JavaScript legs (BD-015):
# - the wire condition (ADR-CORE-11): 2^53 − 1, 2^53, 2^53 + 1 and the i128 extrema round-trip exactly through an
#   ordinary JavaScript JSON consumer;
# - the journal format: node recomputes the hash chain of the golden journal on its own (prior links, sequence,
#   transaction-time order, valid intervals, and each root as SHA-256 over `fwaste\0state-root\0v1\0` and the body).
#
#   bash tests/e2e/gate-ledger-01/bd-015.sh
#
# The fixture is the canonical encoding Rust writes and reads back through the journal: the test
# `exact_extrema_round_trip_through_the_journal_and_match_the_js_fixture` (crates/fwaste-ledger) fails if it differs.
# Here node's JSON.parse then JSON.stringify must reproduce the fixture byte for byte, and each amount, read with
# BigInt, must equal its label's exact value. A planted copy with 2^53 + 1 as a bare JSON number must fail: that is
# what a float-backed consumer would silently round. The golden journal (crates/fwaste-ledger/tests/fixtures/
# golden_journal.jsonl) was computed in Python and must equal what the Rust writer produces (the test
# `the_journal_format_matches_its_independently_computed_golden`); here a third implementation checks it, and a copy
# with one transaction time altered must fail. Each check prints one ADR-VER-04 line. The Rust legs run under
# `cargo test -p fwaste-ledger --features lab` (the gate command); the MCP and verifier legs wait for BD-030 and BD-021.
# The JavaScript checks are `journal_chain_check.js` and `wire_extrema_check.js` beside this script. Needs node on
# this host; nothing here builds Rust.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
command -v node >/dev/null || { echo "bd-015: node is not installed; the JavaScript leg cannot run" >&2; exit 5; }
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-015-$(date -u +%Y%m%dT%H%M%SZ)}"
FIXTURE=crates/fwaste-ledger/tests/fixtures/wire_extrema.json
FIXTURES=crates/fwaste-ledger/tests/fixtures
GOLDEN=$FIXTURES/golden_journal.jsonl

log() { # <step> <file> <expect> <findings JSON array> <ok 0|1> <t0 ms>  (one ADR-VER-04 line)
  node -e '
const [step, file, expect, findings, ok, t0, runId] = process.argv.slice(1);
const text = require("fs").readFileSync(file);
console.log(JSON.stringify({
  bead: "BD-015", command: `bash tests/e2e/gate-ledger-01/bd-015.sh (node ${process.version})`,
  duration_ms: Date.now() - Number(t0),
  envelope_digest: "sha256:" + require("crypto").createHash("sha256").update(text).digest("hex"),
  exit_code: ok === "1" ? 0 : 8, expected: expect, findings: JSON.parse(findings), gate: "GATE-LEDGER-01",
  log: "ADR-VER-04", next_actions: ok === "1" ? [] : ["fix the journal format or the golden, then rerun"],
  refusal_codes: [], run_id: runId, step,
}));' "$@" "$RUN_ID"
}

chain() { # <step> <file> <expect: pass|fail> [<the first finding a fail must report>] [only: and no other]
  local t0; t0="$(node -e 'console.log(Date.now())')"
  local findings
  # A checker that crashes has not detected anything: that is a harness failure, never a caught defect.
  findings="$(node "$HERE/journal_chain_check.js" "$2" < /dev/null)" || { echo "bd-015: the chain checker crashed on $2" >&2; exit 8; }
  local ok=0
  if [ "$3" = pass ]; then
    [ "$findings" = "[]" ] && ok=1
  else
    # The planted defect is reported first (with `only`, alone), so the check that catches it is the one under test.
    node -e '
const [f, want, only] = [JSON.parse(process.argv[1]), process.argv[2], process.argv[3]];
process.exitCode = (f.length > 0 && f[0].includes(want) && (only !== "only" || f.length === 1)) ? 0 : 1;' \
      "$findings" "$4" "${5:-}" < /dev/null && ok=1
  fi
  log "$1" "$2" "$3" "$findings" "$ok" "$t0"
  [ $ok = 1 ]
}

check() { # <step> <file> <expect: pass|fail>
  node "$HERE/wire_extrema_check.js" "$1" "$2" "$3" "$RUN_ID" < /dev/null
}

check js_consumer_round_trips_the_extrema_exactly "$FIXTURE" pass || exit 8

PLANTED="$(mktemp "${TMPDIR:-/tmp}/bd-015-planted.XXXXXX")"
sed 's/"amount":"9007199254740993"/"amount":9007199254740993/' "$FIXTURE" > "$PLANTED"
grep -q '"amount":9007199254740993' "$PLANTED" || { echo "bd-015: the planted copy was not made" >&2; exit 8; }
check a_bare_json_number_for_2pow53_plus_1_is_caught "$PLANTED" fail || exit 8

# The fixtures are what the format specifies (golden_journal.py, a Python implementation independent of both).
t0="$(node -e 'console.log(Date.now())')"
if command -v python3 >/dev/null && python3 -I "$FIXTURES/golden_journal.py" --check; then gen='[]'; gen_ok=1
else gen='["the fixtures differ from golden_journal.py, or python3 is missing"]'; gen_ok=0; fi
log python_generator_reproduces_the_fixtures "$GOLDEN" pass "$gen" "$gen_ok" "$t0"
[ $gen_ok = 1 ] || exit 8

chain js_consumer_verifies_the_golden_journal_chain "$GOLDEN" pass || exit 8
TAMPERED="$(mktemp "${TMPDIR:-/tmp}/bd-015-tampered.XXXXXX")"
sed '2s/"tx_time":1800000002/"tx_time":1800000009/' "$GOLDEN" > "$TAMPERED"
grep -q '"tx_time":1800000009' "$TAMPERED" || { echo "bd-015: the tampered copy was not made" >&2; exit 8; }
# Not re-chained: the altered body no longer hashes to its root (line 3 then also steps back, so two findings).
chain an_altered_record_no_longer_hashes_to_its_root "$TAMPERED" fail \
  "line 2: the body does not hash to its root" || exit 8
# Re-chained by the generator, so every root verifies and only the named check can catch each one.
chain a_rechained_transaction_time_step_back_is_caught "$FIXTURES/planted_tx_backwards.jsonl" fail \
  "line 3: transaction time steps back" only || exit 8
chain a_rechained_empty_valid_time_is_caught "$FIXTURES/planted_empty_valid.jsonl" fail \
  "line 2: empty valid time" only || exit 8
rm -f "$PLANTED" "$TAMPERED"
echo "bd-015: the JavaScript legs pass; the planted bare number and each planted journal defect are caught"
