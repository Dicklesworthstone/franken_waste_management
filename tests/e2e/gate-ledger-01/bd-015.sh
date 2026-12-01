#!/usr/bin/env bash
# GATE-LEDGER-01 e2e, the JavaScript leg of the wire condition (BD-015; ADR-CORE-11): 2^53 − 1, 2^53, 2^53 + 1 and
# the i128 extrema round-trip exactly through an ordinary JavaScript JSON consumer.
#
#   bash tests/e2e/gate-ledger-01/bd-015.sh
#
# The fixture is the canonical encoding Rust writes and reads back through the journal: the test
# `exact_extrema_round_trip_through_the_journal_and_match_the_js_fixture` (crates/fwaste-ledger) fails if it differs.
# Here node's JSON.parse then JSON.stringify must reproduce the fixture byte for byte, and each amount, read with
# BigInt, must equal its label's exact value. A planted copy with 2^53 + 1 as a bare JSON number must fail: that is
# what a float-backed consumer would silently round. Each check prints one ADR-VER-04 line. The Rust legs run under
# `cargo test -p fwaste-ledger --features lab` (the gate command); the MCP and verifier legs wait for BD-030 and BD-021.
# Needs node on this host; nothing here builds Rust.
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
cd "$ROOT" || exit 5
command -v node >/dev/null || { echo "bd-015: node is not installed; the JavaScript leg cannot run" >&2; exit 5; }
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-015-$(date -u +%Y%m%dT%H%M%SZ)}"
FIXTURE=crates/fwaste-ledger/tests/fixtures/wire_extrema.json

check() { # <step> <file> <expect: pass|fail>
  node - "$1" "$2" "$3" "$RUN_ID" <<'JS'
const fs = require("fs"), crypto = require("crypto");
const [step, file, expect, runId] = process.argv.slice(2);
const t0 = Date.now();
const text = fs.readFileSync(file, "utf8");
const want = {
  "2^53-1": 2n ** 53n - 1n, "2^53": 2n ** 53n, "2^53+1": 2n ** 53n + 1n,
  "i128::MIN": -(2n ** 127n), "i128::MAX": 2n ** 127n - 1n,
};
const fails = [];
let v;
try { v = JSON.parse(text); } catch (e) { fails.push("JSON.parse: " + e.message); }
if (v) {
  if (JSON.stringify(v) !== text) fails.push("JSON.stringify(JSON.parse(fixture)) differs from the fixture");
  const seen = new Set();
  for (const e of v.extrema || []) {
    seen.add(e.label);
    const a = e.value && e.value.amount;
    if (typeof a !== "string") fails.push(`${e.label}: amount is a JSON ${typeof a}, not a decimal string`);
    else if (BigInt(a) !== want[e.label]) fails.push(`${e.label}: ${a} is not ${want[e.label]}`);
  }
  for (const l of Object.keys(want)) if (!seen.has(l)) fails.push(`${l}: missing`);
}
const passed = fails.length === 0;
const ok = (expect === "pass") === passed;
console.log(JSON.stringify({
  bead: "BD-015", command: `bash tests/e2e/gate-ledger-01/bd-015.sh (node ${process.version})`,
  duration_ms: Date.now() - t0,
  envelope_digest: "sha256:" + crypto.createHash("sha256").update(text).digest("hex"),
  exit_code: ok ? 0 : 8, gate: "GATE-LEDGER-01", log: "ADR-VER-04",
  next_actions: ok ? [] : ["fix the fixture or the canonical encoder, then rerun"],
  refusal_codes: [], run_id: runId, step, expected: expect, findings: fails,
}));
process.exit(ok ? 0 : 8);
JS
}

check js_consumer_round_trips_the_extrema_exactly "$FIXTURE" pass || exit 8

PLANTED="$(mktemp "${TMPDIR:-/tmp}/bd-015-planted.XXXXXX")"
sed 's/"amount":"9007199254740993"/"amount":9007199254740993/' "$FIXTURE" > "$PLANTED"
grep -q '"amount":9007199254740993' "$PLANTED" || { echo "bd-015: the planted copy was not made" >&2; exit 8; }
check a_bare_json_number_for_2pow53_plus_1_is_caught "$PLANTED" fail || exit 8
echo "bd-015: the JavaScript leg passes; the planted bare number is caught"
