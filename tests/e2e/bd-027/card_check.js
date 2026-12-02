#!/usr/bin/env node
// BD-027's independent leg: the E124 card of the thin trace, computed apart from the Rust code with BigInt rationals.
// `write <file>` writes the card as canonical JSON (compact, keys sorted, no trailing newline). `check <file> <run>`
// recomputes it, compares it byte for byte with <file> and prints one ADR-VER-04 line; exit 0 when equal, 8 when not.
// crates/fwaste-verify/tests/thin_trace.rs asserts that the Rust card equals the same file.
'use strict';
const fs = require('fs');
const crypto = require('crypto');

// Exact rationals: [num, den] with den > 0, reduced.
const gcd = (a, b) => { a = a < 0n ? -a : a; b = b < 0n ? -b : b; while (b) { [a, b] = [b, a % b]; } return a; };
const rat = (n, d = 1n) => { if (d < 0n) { n = -n; d = -d; } const g = gcd(n, d) || 1n; return [n / g, d / g]; };
const dec = (s) => {
  if (!/^-?\d+(\.\d+)?$/.test(s)) throw new Error(`not a decimal literal: ${s}`);
  const [i, f = ''] = s.split('.');
  return rat(BigInt(i + f), 10n ** BigInt(f.length));
};
const mul = (a, b) => rat(a[0] * b[0], a[1] * b[1]);
const div = (a, b) => rat(a[0] * b[1], a[1] * b[0]);
const sub = (a, b) => rat(a[0] * b[1] - b[0] * a[1], a[1] * b[1]);
const cmp0 = (a) => (a[0] > 0n ? 1 : a[0] < 0n ? -1 : 0);

// Round to 2 decimals: floor, ceiling or half-even, and print with exactly two decimals.
function d2(a, mode) {
  const n = a[0] * 100n, d = a[1];
  let q = n / d; const r = n % d; // BigInt division truncates toward zero
  if (r !== 0n) {
    const neg = n < 0n;
    if (mode === 'floor' && neg) q -= 1n;
    else if (mode === 'ceil' && !neg) q += 1n;
    else if (mode === 'even') {
      const twice = (r < 0n ? -r : r) * 2n;
      const away = twice > d || (twice === d && (q % 2n !== 0n));
      if (away) q += neg ? -1n : 1n;
    }
  }
  const s = (q < 0n ? -q : q).toString().padStart(3, '0');
  return `${q < 0n ? '-' : ''}${s.slice(0, -2)}.${s.slice(-2)}`;
}
const interval = (lo, hi) => ({ lo: d2(lo, 'floor'), hi: d2(hi, 'ceil') });

// Canonical JSON as fwaste-wire writes it: compact, object keys sorted by code point.
function canonical(v) {
  if (Array.isArray(v)) return `[${v.map(canonical).join(',')}]`;
  if (v !== null && typeof v === 'object') {
    return `{${Object.keys(v).sort().map((k) => `${JSON.stringify(k)}:${canonical(v[k])}`).join(',')}}`;
  }
  if (typeof v === 'number') throw new Error('exact values travel as decimal strings');
  return JSON.stringify(v);
}

// E124 (FACT-R): 500 kt at $45/st over 5 yr, measured AUF 0.40 st/cy in [0.38, 0.42], λ in [0, 32] $/cy.
const offer = { st: '500000', price_usd_per_st: '45', years: '5' };
const auf = { claim: 'auf.e124.cell-1', kind: 'net_apparent', state: 'in_place_waste_only',
  point_st_per_cy: '0.40', lo_st_per_cy: '0.38', hi_st_per_cy: '0.42' };
const lambda = { lo_usd_per_cy: '0', hi_usd_per_cy: '32', regimes: ['slack', 'lifetime'], owner_view: 'merchant',
  certified: false };

function card() {
  const st = dec(offer.st), price = dec(offer.price_usd_per_st);
  const [alo, ahi, apt] = [dec(auf.lo_st_per_cy), dec(auf.hi_st_per_cy), dec(auf.point_st_per_cy)];
  const [llo, lhi] = [dec(lambda.lo_usd_per_cy), dec(lambda.hi_usd_per_cy)];
  const revLo = mul(price, alo), revHi = mul(price, ahi);
  const mLo = sub(revLo, lhi), mHi = sub(revHi, llo);
  let result;
  if (cmp0(mLo) > 0) result = { kind: 'robust', action: 'accept' };
  else if (cmp0(mHi) < 0) result = { kind: 'robust', action: 'decline' };
  else result = { kind: 'indeterminate', break_even_lambda_usd_per_cy: interval(revLo, revHi) };
  return {
    trace: 'bd-027',
    card: 'e124.special_waste',
    offer, auf, lambda,
    revenue_usd: d2(mul(st, price), 'even'),
    airspace_cy: interval(div(st, ahi), div(st, alo)),
    revenue_usd_per_cy: interval(revLo, revHi),
    margin_usd_per_cy: interval(mLo, mHi),
    lambda_usd_per_st: interval(div(llo, ahi), div(lhi, alo)),
    robust_accept_price_usd_per_st: d2(div(lhi, alo), 'ceil'),
    e124_point: { airspace_cy: d2(div(st, apt), 'even'), revenue_usd_per_cy: d2(mul(price, apt), 'even') },
    result,
  };
}

const [mode, file, runId = ''] = process.argv.slice(2);
const bytes = Buffer.from(canonical(card()), 'utf8');
if (mode === 'write' && file) {
  fs.writeFileSync(file, bytes);
  process.exit(0);
}
if (mode !== 'check' || !file) {
  console.error('usage: card_check.js write <file> | check <file> <run id>');
  process.exit(2);
}
const t0 = Date.now();
const have = fs.readFileSync(file);
const same = Buffer.compare(have, bytes) === 0;
console.log(JSON.stringify({
  log: 'ADR-VER-04', gate: 'GATE-SCOPE-02', bead: 'BD-027', run_id: runId, step: 'card_recomputed_independently',
  command: `node tests/e2e/bd-027/card_check.js check ${file}`, exit_code: same ? 0 : 8,
  envelope_digest: `sha256:${crypto.createHash('sha256').update(have).digest('hex')}`,
  duration_ms: Date.now() - t0, refusal_codes: [], next_actions: [],
}));
if (!same) {
  console.error(`card differs:\n  file:       ${have.toString('utf8')}\n  recomputed: ${bytes.toString('utf8')}`);
}
process.exit(same ? 0 : 8);
