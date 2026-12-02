// GATE-VERIFY-01, the independent leg for GateRecords (BD-021; ADR-VER-02). Node's own Ed25519 and SHA-256, with no
// FrankenWaste code, write and check a runner record in the format `fwaste-verify record` accepts:
//   node gate_record_check.js write <dir>   write record.json, log and trust.json (the committed fixture)
//   node gate_record_check.js check <dir> <gate> <checkout> <run-id>
// `check` prints one ADR-VER-04 line per step: the fixture verifies, and two planted copies (a body edited after
// signing, an altered log) must not. The Rust test `the_node_signed_fixture_verifies_and_rust_signs_it_identically`
// checks the same fixture with `fwaste-verify` and re-signs it byte for byte: Ed25519 is deterministic (RFC 8032).
"use strict";
const crypto = require("crypto");
const fs = require("fs");
const path = require("path");

const FIELDS = ["at", "checkout", "class", "closure", "command", "format", "gate", "inputs", "log", "milestone",
  "result", "rung", "runner", "toolchain"];
const SEED = Buffer.alloc(32, 7); // the runner key of crates/fwaste-verify/tests/gate_records.rs
const PKCS8_ED25519 = Buffer.from("302e020100300506032b657004220420", "hex");
const SPKI_ED25519 = Buffer.from("302a300506032b6570032100", "hex");
const LOG = Buffer.from("running 12 tests\ntest result: ok. 12 passed; 0 failed\n");

// Canonical JSON for the ASCII strings, arrays and objects used here: sorted keys, no whitespace.
function canon(v) {
  if (Array.isArray(v)) return "[" + v.map(canon).join(",") + "]";
  if (v !== null && typeof v === "object") {
    return "{" + Object.keys(v).sort().map((k) => JSON.stringify(k) + ":" + canon(v[k])).join(",") + "}";
  }
  return JSON.stringify(v);
}
const digest = (kind, bytes) => "sha256:" + crypto.createHash("sha256")
  .update(Buffer.concat([Buffer.from(`fwaste\0${kind}\0v1\0`), Buffer.from(bytes)])).digest("hex");
const message = (body) => Buffer.concat([Buffer.from("fwaste\0gate_record\0v1\0"), Buffer.from(canon(body))]);
const privateKey = crypto.createPrivateKey({ key: Buffer.concat([PKCS8_ED25519, SEED]), format: "der", type: "pkcs8" });
const publicHex = crypto.createPublicKey(privateKey).export({ format: "der", type: "spki" }).subarray(12).toString("hex");

function write(dir) {
  fs.mkdirSync(dir, { recursive: true });
  const inputs = [digest("input", "a"), digest("input", "b")].sort();
  const body = {
    at: "2027-01-15T08:00:00Z", checkout: "0123456789abcdef0123456789abcdef01234567", class: "exit",
    closure: digest("cargo_lock", "the locked closure"), command: "gate:GATE-VERIFY-01",
    format: "fwaste.gate_record.v1", gate: "GATE-VERIFY-01", inputs, log: digest("gate_log", LOG),
    milestone: "M0", result: { kind: "pass" }, rung: "SC", runner: "gaterun-1",
    toolchain: "rustc 1.95.0 (stable) x86_64-unknown-linux-gnu",
  };
  const sig = crypto.sign(null, message(body), privateKey).toString("hex");
  fs.writeFileSync(path.join(dir, "record.json"), canon({ attestation: { alg: "ed25519", key: publicHex, sig }, body }));
  fs.writeFileSync(path.join(dir, "log"), LOG);
  fs.writeFileSync(path.join(dir, "trust.json"), canon({
    commands: ["gate:GATE-VERIFY-01"], format: "fwaste.gate_trust.v1",
    runners: [{ from: "2026-12-01T00:00:00Z", key: publicHex, runner: "gaterun-1", until: "2027-06-01T00:00:00Z" }],
  }));
}

// Every check `fwaste-verify record` makes, re-implemented: returns the findings (empty when the record verifies).
function findings(recordBytes, logBytes, trust, gate, checkout) {
  const f = [];
  let rec;
  try { rec = JSON.parse(recordBytes.toString("utf8")); } catch (e) { return ["record.json is not JSON"]; }
  if (canon(rec) !== recordBytes.toString("utf8")) f.push("record.json is not canonical");
  const { body, attestation: att } = rec;
  if (canon(Object.keys(rec).sort()) !== canon(["attestation", "body"])) f.push("record fields");
  if (canon(Object.keys(body).sort()) !== canon(FIELDS)) f.push("body fields");
  if (body.format !== "fwaste.gate_record.v1") f.push("format");
  if (body.gate !== gate) f.push(`the record is for ${body.gate}, not ${gate}`);
  if (body.checkout !== checkout) f.push(`the record is for checkout ${body.checkout}`);
  if (!trust.commands.includes(body.command)) f.push(`command ${body.command} is not registered`);
  const keys = trust.runners.filter((r) => r.runner === body.runner && r.key === att.key);
  if (keys.length === 0) f.push("the key is not authorized for the runner");
  else if (!keys.some((r) => r.from <= body.at && body.at < r.until)) f.push("stale or premature authorization");
  if (digest("gate_log", logBytes) !== body.log) f.push("the log is not the one signed");
  const pub = crypto.createPublicKey({ key: Buffer.concat([SPKI_ED25519, Buffer.from(att.key, "hex")]), format: "der",
    type: "spki" });
  if (att.alg !== "ed25519" || !crypto.verify(null, message(body), pub, Buffer.from(att.sig, "hex"))) {
    f.push("the signature does not verify");
  }
  return f;
}

function check(dir, gate, checkout, runId) {
  const record = fs.readFileSync(path.join(dir, "record.json"));
  const log = fs.readFileSync(path.join(dir, "log"));
  const trust = JSON.parse(fs.readFileSync(path.join(dir, "trust.json"), "utf8"));
  const edited = JSON.parse(record.toString("utf8"));
  edited.body.toolchain = "rustc 1.96.0";
  const altered = Buffer.from(log);
  altered[13] ^= 1;
  const cases = [
    ["the_node_signed_fixture_verifies", record, log, true, null],
    ["a_body_edited_after_signing_is_refused", Buffer.from(canon(edited)), log, false, "the signature does not verify"],
    ["an_altered_log_is_refused", record, altered, false, "the log is not the one signed"],
  ];
  let bad = 0;
  for (const [step, rec, lg, ok, expect] of cases) {
    const t0 = Date.now();
    const found = findings(rec, lg, trust, gate, checkout);
    const as_expected = ok ? found.length === 0 : found.length === 1 && found[0] === expect;
    if (!as_expected) bad += 1;
    console.log(JSON.stringify({
      bead: "BD-021", command: `node tests/e2e/gate-verify-01/gate_record_check.js check (node ${process.version})`,
      duration_ms: Date.now() - t0, envelope_digest: "sha256:" + crypto.createHash("sha256").update(rec).digest("hex"),
      exit_code: as_expected ? 0 : 8, expected: ok ? "verifies" : expect, findings: found, gate: "GATE-VERIFY-01",
      log: "ADR-VER-04", next_actions: as_expected ? [] : ["compare the record format with fwaste-verify's gates.rs"],
      refusal_codes: ok ? [] : ["FWASTE-REF-536"], run_id: runId, step,
    }));
  }
  return bad;
}

const [mode, dir, gate, checkout, runId] = process.argv.slice(2);
if (mode === "write") write(dir);
else if (mode === "check") process.exit(check(dir, gate, checkout, runId || "local") === 0 ? 0 : 1);
else { console.error("usage: gate_record_check.js write <dir> | check <dir> <gate> <checkout> [run-id]"); process.exit(2); }
