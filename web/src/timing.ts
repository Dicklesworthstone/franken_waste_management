/** Decode the annual comparison separately from the quote's decision card.
 * All schedules, bounds and signs come from the Rust engine. */
import type { Envelope, Profile } from "./engine";
import { plain } from "./model";

interface Exact {
  amount: string;
  quantum: string;
  unit: string;
  basis: string;
}
export type Quantity =
  | { kind: "point"; value: Exact }
  | { kind: "interval"; lo: Exact; hi: Exact; interval: { kind: "certified_enclosure" } };
interface PV {
  sign: "gain" | "loss" | "tie" | "unresolved";
  representation: Quantity;
}
interface Year {
  year: Quantity;
  baseline: Quantity;
  retained: Quantity;
  offer: Quantity;
  displaced: Quantity;
  remaining: Quantity;
  offer_contribution: Quantity;
  displaced_contribution: Quantity;
}
interface Scenario {
  life: Quantity;
  auf: Quantity;
  stock: Quantity;
  curve: string;
  years: Year[];
  offer_pv: PV;
  displaced_pv: PV;
  one_date_net_pv: PV;
  annual_net_pv: PV;
}
export interface Annual {
  kind: "set";
  measurand: "annual_displacement_comparison";
  profile_sha256: string;
  basis: { value: string; volume: string; regime: string; valued_at: string; year_basis: string; prices: string; timing: string };
  knowledge: { estimation: string };
  evidence: { class: string; derivation: string };
  incumbent: Quantity;
  rate: Quantity;
  terms: { offer: Quantity; duration: Quantity; price: Quantity; variable_cost: Quantity; displaced_contribution: Quantity };
  cases: Scenario[];
  action: null;
  lambda_certified: false;
  assumptions: string[];
}

export function volume(raw: string) {
  const v = plain(raw);
  return !raw.includes("$") && /^\d{1,12}(\.\d{1,6})?$/.test(v) && /[1-9]/.test(v) ? v : undefined;
}

function check(ok: boolean) {
  if (!ok) throw Error("The annual comparison does not match the offer or its units.");
}

// Preserve decimal identity at the wire's maximum precision. In particular,
// rounding a small amount to a cent must never decide whether it is a gain.
const one = 10n ** 18n;
function fixed(s: string) {
  check(typeof s === "string" && /^-?\d{1,39}(\.\d{1,18})?$/.test(s));
  const [whole, fraction = ""] = s.split(".");
  return BigInt(whole! + fraction.padEnd(18, "0"));
}
function bounds(q: Quantity, unit: string, basis: string) {
  const read = (e: Exact) => {
    check(e.unit === unit && e.basis === basis && fixed(e.quantum) > 0n);
    return fixed(e.amount);
  };
  if (q.kind === "point") {
    const value = read(q.value);
    return [value, value] as const;
  }
  check(q.kind === "interval" && q.interval.kind === "certified_enclosure");
  const lo = read(q.lo);
  const hi = read(q.hi);
  check(lo <= hi);
  return [lo, hi] as const;
}
function same(q: Quantity, unit: string, basis: string, expected: string) {
  const [lo, hi] = bounds(q, unit, basis);
  check(lo === hi && lo === fixed(expected));
}

function display(n: bigint, currency: boolean) {
  const abs = n < 0 ? -n : n;
  const sign = n < 0 ? "−" : "";
  const scaled = (abs * 100n + one / 2n) / one;
  if (scaled === 0n && abs > 0n) return `${sign}<${currency ? "$" : ""}0.01`;
  const whole = (scaled / 100n).toLocaleString("en-US");
  const frac = scaled % 100n;
  return `${sign}${currency ? "$" : ""}${whole}${currency || frac ? "." + String(frac).padStart(2, "0") : ""}`;
}
function range(lo: bigint, hi: bigint, currency: boolean) {
  const a = display(lo, currency);
  const b = display(hi, currency);
  return a === b ? a : `${a} to ${b}`;
}
function yards(q: Quantity) {
  const [lo, hi] = bounds(q, "cy", "placed");
  check(lo >= 0n);
  return range(lo, hi, false);
}
const dollars = (q: Quantity) => bounds(q, "USD", "net_of_intercompany");
function money(pv: PV) {
  const [lo, hi] = dollars(pv.representation);
  // The exact sign can be known even if a rounded endpoint touches zero.
  check((pv.sign === "gain" && hi > 0n && lo >= 0n)
    || (pv.sign === "loss" && lo < 0n && hi <= 0n)
    || (pv.sign === "tie" && lo === 0n && hi === 0n)
    || (pv.sign === "unresolved" && lo <= 0n && hi >= 0n && lo !== hi));
  return { sign: pv.sign, text: range(lo, hi, true) };
}

/** Keep a refused or incomplete schedule out of the comparison table. */
export function scenarios(e: Envelope<Annual>, p: Profile, cy: string, cut: string) {
  const r = e.result;
  if (!r || !e.ok || e.exit !== 0 || e.as_of !== cut || e.verb !== "quote.special" || e.refusals.length)
    throw Error("The engine did not return an annual comparison for this offer.");
  check(r.kind === "set" && r.measurand === "annual_displacement_comparison" && r.action === null
    && r.lambda_certified === false && r.knowledge.estimation === "estimated" && r.evidence.class === "derived"
    && r.evidence.derivation === "special.annual.displacement" && !("verdict" in r)
    && /^sha256:[a-f0-9]{64}$/.test(r.profile_sha256)
    && Object.values(e.no_claim).length > 0 && Object.values(e.no_claim).every((flag) => flag === false));
  const b = r.basis;
  check(b.valued_at === cut.slice(0, 10) && b.year_basis === "reporting" && b.value === "ContributionPerCy"
    && b.volume === "placed" && b.regime === "lifetime" && b.prices === "real USD at the valuation date"
    && b.timing === "end of each reporting year");
  same(r.incumbent, "cy/yr", "placed", cy);
  same(r.rate, "ratio", "real_annual", p.rate);
  same(r.terms.duration, "yr", "reporting", p.years);
  same(r.terms.offer, "st/yr", "as_stated", p.tons_per_year);
  same(r.terms.price, "USD/st", "external", p.price_per_st);
  same(r.terms.variable_cost, "USD/st", "all_in", p.variable_cost_per_st);
  same(r.terms.displaced_contribution, "USD/cy", "net_of_intercompany", p.displaced_contribution_per_cy);
  const ends = ({ lo, hi }: Profile["life_years"]) => fixed(lo) === fixed(hi) ? [lo] : [lo, hi];
  const corners = ends(p.life_years).flatMap((life) => ends(p.auf_st_per_cy).map((auf) => ({ life, auf })));
  check(r.cases.length === corners.length);
  return corners.map(({ life, auf }, i) => {
    const c = r.cases[i]!;
    same(c.life, "yr", "reporting", life);
    same(c.auf, "st/cy", "placed", auf);
    const [low, high] = bounds(c.stock, "cy", "placed");
    check(low === high && low === fixed(cy) * BigInt(life));
    check(c.years.length === Math.max(Number(life), Number(p.years)));
    const annual = money(c.annual_net_pv);
    const last = money(c.one_date_net_pv);
    const years = c.years.map((row, index) => {
      same(row.year, "yr", "reporting", String(index + 1));
      return [String(index + 1), yards(row.baseline), yards(row.offer), yards(row.retained),
        yards(row.displaced), yards(row.remaining), range(...dollars(row.offer_contribution), true),
        range(...dollars(row.displaced_contribution), true)];
    });
    return {
      life, auf, stock: yards(c.stock), annual, last, years,
      changed: (annual.sign === "loss" && last.sign === "gain") || (annual.sign === "gain" && last.sign === "loss"),
      offer: money(c.offer_pv), displaced: money(c.displaced_pv),
    };
  });
}
