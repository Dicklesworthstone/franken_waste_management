#!/usr/bin/env node
// GATE-LEDGER-01, BD-015: the wire condition. Prints one ADR-VER-04 line; exits 0 when the result is the expected one (pass or fail), else 8.
// Usage: node wire_extrema_check.js <step> <file> <pass|fail> <run id>   (run by bd-015.sh)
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
// Not process.exit(): on a pipe it can cut off the line above before it is written.
process.exitCode = ok ? 0 : 8;
