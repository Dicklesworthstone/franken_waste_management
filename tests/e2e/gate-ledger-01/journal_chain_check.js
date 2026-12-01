#!/usr/bin/env node
// GATE-LEDGER-01, BD-015: recomputes a journal's hash chain independently of the Rust crate. Prints a JSON array of
// findings (empty when the chain verifies).
// Usage: node journal_chain_check.js <journal.jsonl>   (run by bd-015.sh)
const fs = require("fs"), crypto = require("crypto");
const sha = (kind, s) => "sha256:" + crypto.createHash("sha256")
  .update(Buffer.concat([Buffer.from(`fwaste\0${kind}\0v1\0`), Buffer.from(s, "utf8")])).digest("hex");
const HEAD = '{"body":', MID = ',"root":"', END = '"}';
const fails = [];
let prior = sha("state-root", "genesis"), lastTx = -Infinity;
const lines = fs.readFileSync(process.argv[2], "utf8").split("\n");
if (lines.pop() !== "") fails.push("the journal does not end with a newline");
lines.forEach((l, i) => {
  const rootAt = l.length - END.length - 71;
  if (!l.startsWith(HEAD) || !l.endsWith(END) || l.slice(rootAt - MID.length, rootAt) !== MID) {
    fails.push(`line ${i + 1}: not a commit record`);
    return;
  }
  const body = l.slice(HEAD.length, rootAt - MID.length), stated = l.slice(rootAt, l.length - END.length);
  let b;
  try { b = JSON.parse(body); } catch (e) { fails.push(`line ${i + 1}: the body is not JSON (${e.message})`); return; }
  if (sha("state-root", body) !== stated) fails.push(`line ${i + 1}: the body does not hash to its root`);
  if (b.prior !== prior) fails.push(`line ${i + 1}: prior ${b.prior} is not the head ${prior}`);
  if (b.seq !== i) fails.push(`line ${i + 1}: seq ${b.seq}`);
  if (b.tx_time < lastTx) fails.push(`line ${i + 1}: transaction time steps back`);
  if (!(b.valid_start < b.valid_end)) fails.push(`line ${i + 1}: empty valid time`);
  prior = stated; lastTx = b.tx_time;
});
if (lines.length === 0) fails.push("no records");
console.log(JSON.stringify(fails));
