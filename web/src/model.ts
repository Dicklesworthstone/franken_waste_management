/**
 * An offer as a person types it, and what the engine's answer says in words. The arithmetic is all in Rust
 * (crates/fwaste-cli/src/special.rs); this file only fills in the profile and reads the result back.
 */
import type { Card, Envelope, Profile, Span } from "./engine";
import { escape } from "./html";

export interface Offer {
  tons: string;
  years: string;
  price: string;
  cost: string;
  aufLo: string;
  aufHi: string;
  lifeLo: string;
  lifeHi: string;
  margin: string;
  /** Percent a year. */
  rate: string;
  approved: boolean;
}
/** E124, the plan's worked example: 500,000 short tons over five years. */
export const E124: Offer = {
  tons: "100000",
  years: "5",
  price: "45",
  cost: "5",
  aufLo: "0.40",
  aufHi: "0.40",
  lifeLo: "8",
  lifeHi: "20",
  margin: "32",
  rate: "7",
  approved: true,
};
export const PRESETS: { name: string; offer: Offer }[] = [
  { name: "Light, bulky load", offer: E124 },
  { name: "Unsure of density", offer: { ...E124, aufLo: "0.35", aufHi: "0.55" } },
  { name: "Dense soil", offer: { ...E124, aufLo: "0.90", aufHi: "1.10" } },
  { name: "Site closing soon", offer: { ...E124, lifeLo: "5", lifeHi: "8" } },
];

/** Normalize grouping and leading zeros without turning a malformed price such as 8,5 into 85. */
export function plain(s: string) {
  const value = s.trim().replace(/^\$\s*/, "");
  const amount = /^\d{1,3}(,\d{3})+(\.\d+)?$/.test(value) ? value.replaceAll(",", "") : value;
  return amount.replace(/^\./, "0.").replace(/^0+(?=\d)/, "");
}
/** 7 becomes 0.07 without a detour through binary fractions. */
const percent = (s: string) => {
  const [whole = "0", part = ""] = plain(s).split(".");
  const digits = whole.padStart(3, "0");
  return `${digits.slice(0, -2).replace(/^0+(?=\d)/, "")}.${digits.slice(-2)}${part}`;
};
export function profile(o: Offer): Profile {
  return {
    format: "fwaste.special_waste_profile.v1",
    id: "my-offer",
    ...(o.approved && { determination: "on-file" }),
    tons_per_year: plain(o.tons),
    years: plain(o.years),
    price_per_st: plain(o.price),
    variable_cost_per_st: plain(o.cost),
    auf_st_per_cy: { lo: plain(o.aufLo), hi: plain(o.aufHi) },
    displaced_contribution_per_cy: plain(o.margin),
    displaced_basis: "contribution",
    rate: percent(o.rate),
    life_years: { lo: plain(o.lifeLo), hi: plain(o.lifeHi) },
  };
}

/* ---------- What the fields accept ---------- */
export type Key = Exclude<keyof Offer, "approved">;
interface Field {
  label: string;
  unit: string;
  min: number;
  max: number;
  whole?: boolean;
}
export const FIELDS: Record<Key, Field> = {
  tons: { label: "Tons a year", unit: "tons", min: 1, max: 20_000_000 },
  years: { label: "For how many years", unit: "yr", min: 1, max: 200, whole: true },
  price: { label: "Gate price", unit: "$/ton", min: 0.01, max: 2000 },
  cost: { label: "Your cost to handle it", unit: "$/ton", min: 0, max: 2000 },
  aufLo: { label: "Loosest it might pack", unit: "tons/yd³", min: 0.01, max: 5 },
  aufHi: { label: "Tightest it might pack", unit: "tons/yd³", min: 0.01, max: 5 },
  lifeLo: { label: "Shortest site life", unit: "yr", min: 0, max: 200, whole: true },
  lifeHi: { label: "Longest site life", unit: "yr", min: 0, max: 200, whole: true },
  margin: { label: "Margin on the waste it displaces", unit: "$/yd³", min: 0.01, max: 2000 },
  rate: { label: "Discount rate", unit: "% a year", min: 0, max: 60 },
};
/** What is wrong with each field, in words a person can act on. */
export function problems(o: Offer) {
  const out: Partial<Record<Key, string>> = {};
  for (const [key, f] of Object.entries(FIELDS) as [Key, Field][]) {
    const s = plain(o[key]);
    const n = Number(s);
    if (!s) out[key] = "This one is needed.";
    else if (f.whole && !/^\d+$/.test(s)) out[key] = "Whole years only.";
    else if (!/^\d+(\.\d{1,6})?$/.test(s)) out[key] = "Enter a plain number.";
    else if (n < f.min || n > f.max) out[key] = `Between ${f.min.toLocaleString("en-US")} and ${f.max.toLocaleString("en-US")}.`;
  }
  if (!out.aufLo && !out.aufHi && Number(plain(o.aufLo)) > Number(plain(o.aufHi))) out.aufHi = "Should be at least the first number.";
  if (!out.lifeLo && !out.lifeHi && Number(plain(o.lifeLo)) > Number(plain(o.lifeHi))) out.lifeHi = "Should be at least the first number.";
  return out;
}

/* ---------- The address, so that an offer can be sent ---------- */
const SHORT: Record<Key, string> = {
  tons: "t",
  years: "y",
  price: "p",
  cost: "c",
  aufLo: "d1",
  aufHi: "d2",
  lifeLo: "l1",
  lifeHi: "l2",
  margin: "m",
  rate: "r",
};
const KEYS = Object.keys(SHORT) as Key[];
/** Kept after the #, which a browser never sends to a server. */
export const pack = (o: Offer) =>
  `#${KEYS.map((k) => `${SHORT[k]}=${encodeURIComponent(plain(o[k]))}`).join("&")}${o.approved ? "" : "&a=0"}`;
export function unpack(hash: string): Offer | undefined {
  const q = new URLSearchParams(hash.replace(/^#/, ""));
  if (!q.has("t") && !q.has("p")) return;
  // Older approved links omit a. A conflicting or unknown approval never establishes one.
  const approval = q.getAll("a");
  const o: Offer = { ...E124, approved: !approval.length || (approval.length === 1 && approval[0] === "1") };
  for (const k of KEYS) {
    const values = q.getAll(SHORT[k]);
    if (!values.length && k !== "tons" && k !== "price") continue;
    // Show a required field rather than picking the first value or silently pricing a prefix.
    const value = values.length === 1 ? values[0]! : "";
    o[k] = value.length <= 16 ? value : "";
  }
  return o;
}

/* ---------- Numbers in words ---------- */
export const mid = (s: Span) => (Number(s.lo) + Number(s.hi)) / 2;
export const usd = (v: number, digits = 2) =>
  `${v < 0 ? "−" : ""}$${Math.abs(v).toLocaleString("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits })}`;
/** Keep a typed subcent quote distinct from the adjacent whole-cent prices. */
export const offerPrice = (price: number) => usd(price, Math.max(2, price.toString().split(".")[1]?.length ?? 0));
/** $6.9M, $640K, $85. */
export function big(v: number) {
  const a = Math.abs(v);
  if (a > 0 && a < 1) return a < 0.01 ? (v < 0 ? "−under $0.01" : "under $0.01") : usd(v);
  const s =
    a >= 999_500_000
      ? `$${(a / 1e9).toFixed(2)}B`
      : a >= 999_500
        ? `$${(a / 1e6).toFixed(a >= 99.95e6 ? 0 : 1)}M`
        : a >= 1000
          ? `$${Math.round(a / 1000)}K`
          : `$${Math.round(a)}`;
  return `${v < 0 ? "−" : ""}${s}`;
}
export const count = (v: number, digits = 0) => v.toLocaleString("en-US", { maximumFractionDigits: digits });

export type Tone = "yes" | "no" | "maybe";
export const tone = (c: Card): Tone => (c.verdict === "robust_accept" ? "yes" : c.verdict === "robust_reject" ? "no" : "maybe");
export const WORD: Record<Tone, string> = { yes: "Accept", no: "Decline", maybe: "It depends" };
/** The break-even lives that fall inside the range entered, shortest first. */
export const flips = (c: Card) =>
  c.flips
    .filter((f) => f.inside_life_set && f.t_star_years)
    .map((f) => Number(f.t_star_years))
    .sort((a, b) => a - b);
const yr = (t: number) => t.toFixed(1);
const spread = (at: number[]) => at.length > 1 && yr(at[0]!) !== yr(at.at(-1)!);

// Only an exact zero at both ends of an outward interval establishes a tie.
const tie = (s: Span) => s.lo === "0.00" && s.hi === "0.00";
const varies = (a: string, b: string) => Number(plain(a)) !== Number(plain(b));
const densityOnly = (o: Offer) => !Number(plain(o.rate)) || !varies(o.lifeLo, o.lifeHi);
export const breaksEven = (c: Card) => tie(c.net_pv.worst) && tie(c.net_pv.best);

/** The verdict as a sentence. */
export function sentence(o: Offer, c: Card) {
  const worst = mid(c.net_pv.worst);
  const best = mid(c.net_pv.best);
  const span = (a: number, b: number) => (big(a) === big(b) ? big(a) : `${big(a)} to ${big(b)}`);
  if (tone(c) === "yes") return `The job is worth ${span(worst, best)} more than the space it uses, in every case you entered.`;
  if (tone(c) === "no") return `The space is worth ${span(-best, -worst)} more than the job, in every case you entered.`;
  if (breaksEven(c)) return "The job and the space it uses have equal value in every case you entered.";
  if (tie(c.net_pv.worst)) return `At worst the job breaks even. At best it makes ${big(best)}.`;
  if (tie(c.net_pv.best)) return `At worst the job costs you ${big(-worst)}. At best it breaks even.`;
  const range = `At worst the job costs you ${big(-worst)}. At best it makes ${big(best)}.`;
  if (densityOnly(o)) return `${range} The answer depends on how tightly the load packs.`;
  if (varies(o.aufLo, o.aufHi)) return `${range} Both the packing density and the site's remaining life affect the value.`;
  const at = flips(c);
  return at.length ? `${range} It breaks even at about ${yr(at[0]!)} years.` : range;
}
/** The engine's own next steps are written for the envelope. These say the same thing across a table. */
export function advice(o: Offer, c: Card): string[] {
  const counter = usd(Number(c.first_profitable_price_per_st));
  if (tone(c) === "yes") return [`**${counter} a ton** is the lowest whole-cent price that pays in every case you entered.`];
  const list = [`Counter at **${counter} a ton** or more. The job then pays in every case you entered.`];
  if (tone(c) === "no") {
    if (c.never_accept_at_or_below_per_st !== null) {
      list.push(`At **${usd(Number(c.never_accept_at_or_below_per_st))} a ton** or less it loses in every case, so don’t settle there.`);
    }
  } else if (breaksEven(c)) {
    list.push("The current price breaks even across the full range.");
  } else if (tie(c.net_pv.worst) || tie(c.net_pv.best)) {
    list.push("One end of the range breaks even. A tie leaves the choice open.");
  } else if (densityOnly(o)) {
    list.push("Check the placed density and quote again. A more precise closing date can’t settle this offer.");
  } else if (varies(o.aufLo, o.aufHi)) {
    list.push("Check the placed density and remaining life together. Quote again with the ranges you can support.");
  } else {
    list.push("Check how long the site has left and quote again. The chart rounds the break-even year for display.");
  }
  return list;
}
/** The most a price dial needs to reach. */
export const ceiling = (c: Card, price = 0) => {
  const top = Math.max(Number(c.first_profitable_price_per_st) * 1.55, price, 20);
  const step = top > 400 ? 100 : top > 160 ? 40 : 20;
  return Math.min(FIELDS.price.max, Math.ceil(top / step) * step);
};
/* ---------- The curve: what the job nets for each year the site might close ---------- */
export interface Point {
  t: number;
  worst: number;
  best: number;
}
const horizon = (o: Offer) => Math.min(200, Math.max(30, Math.ceil((Number(plain(o.lifeHi)) * 1.35) / 5) * 5));
const stride = (o: Offer) => Math.max(1, Math.round(horizon(o) / 40));
/** One profile for each year on the chart. */
export function sweep(o: Offer): Profile[] {
  const p = profile({ ...o, approved: true });
  const list: Profile[] = [];
  for (let t = 0; t <= horizon(o); t += stride(o)) list.push({ ...p, life_years: { lo: String(t), hi: String(t) } });
  return list;
}
export const points = (list: Envelope<Card>[], o: Offer): Point[] =>
  list.map((e, i) => ({ t: i * stride(o), worst: mid(e.result!.net_pv.worst), best: mid(e.result!.net_pv.best) }));

/** Round steps for an axis that spans `lo` to `hi`. */
export function ticks(lo: number, hi: number, about: number) {
  const raw = (hi - lo) / about;
  const mag = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * mag).find((s) => s >= raw)!;
  const out: number[] = [];
  for (let v = Math.ceil(lo / step - 1e-9) * step; v <= hi + step * 1e-9; v += step) out.push(Math.abs(v) < step / 1e6 ? 0 : v);
  return out;
}

export interface Frame {
  x: (t: number) => number;
  y: (v: number) => number;
}
/** The chart as SVG, drawn the same way by the build and by the page. */
export function curve(list: Point[], o: Offer, c: Card, w: number, h: number): { svg: string; frame: Frame } {
  const end = list.at(-1)!.t;
  const phone = w < 520;
  const lo = Math.min(...list.map((p) => p.worst), 0);
  const hi = Math.max(...list.map((p) => p.best), 0);
  const room = (hi - lo || 1) * 0.07;
  const bottom = lo - (lo < 0 ? room : 0);
  const top = hi + room;
  const steps = ticks(bottom, top, h < 260 ? 4 : 5).map((v) => [v, v ? big(v).replace(".0M", "M") : "$0"] as const);
  const pad = { l: 16 + 7.4 * Math.max(...steps.map(([, s]) => s.length)), r: 14, t: 30, b: 40 };
  const x = (t: number) => pad.l + (t / end) * (w - pad.l - pad.r);
  const y = (v: number) => pad.t + ((top - v) / (top - bottom)) * (h - pad.t - pad.b);
  const f = (n: number) => n.toFixed(1);
  const path = (k: "worst" | "best") => list.map((p, i) => `${i ? "L" : "M"}${f(x(p.t))} ${f(y(p[k]))}`).join("");
  const wide = list.some((p) => Math.abs(y(p.best) - y(p.worst)) > 1.5);
  const back = [...list].reverse().map((p) => `L${f(x(p.t))} ${f(y(p.best))}`);
  const band = `${path("worst")}${back.join("")}Z`;
  const zero = y(0);
  const a = x(Math.min(end, Number(plain(o.lifeLo))));
  const b = x(Math.min(end, Number(plain(o.lifeHi))));
  const at = flips(c);
  const grid = steps
    .map(
      ([v, label]) =>
        `<line x1="${f(pad.l)}" x2="${w - pad.r}" y1="${f(y(v))}" y2="${f(y(v))}" class="${v ? "grid" : "zero"}"/><text x="${f(pad.l - 9)}" y="${f(y(v) + 4)}" text-anchor="end">${label}</text>`,
    )
    .join("");
  const xs = ticks(0, end, phone ? 4 : 8)
    .map((t) => `<text x="${f(x(t))}" y="${h - pad.b + 18}" text-anchor="middle">${t}</text>`)
    .join("");
  const id = `c${Math.round(w)}x${Math.round(h)}`;
  const lines = (cls: string) =>
    `<g class="${cls}" clip-path="url(#${id}${cls})">${wide ? `<path class="band" d="${band}"/>` : ""}<path d="${path("worst")}"/>${wide ? `<path d="${path("best")}"/>` : ""}</g>`;
  const flagX = at.length ? Math.min(Math.max(x((at[0]! + at.at(-1)!) / 2), pad.l + 76), w - 90) : 0;
  const crossing = at.length
    ? `${at.map((t) => `<circle class="flip" cx="${f(x(t))}" cy="${f(zero)}" r="5.5"/>`).join("")}<text class="flag" x="${f(flagX)}" y="${f(zero - 15)}" text-anchor="middle">Break-even ${spread(at) ? `${yr(at[0]!)}–${yr(at.at(-1)!)}` : yr(at[0]!)} yr</text>`
    : "";
  const caption = `Net present value of the job against the year the site fills: ${big(list[0]!.worst)} at year 0, ${big(list.at(-1)!.best)} at year ${end}.`;
  return {
    svg: `<svg class="curve" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" role="img" aria-label="${escape(caption)}"><defs><clipPath id="${id}up"><rect x="0" y="0" width="${w}" height="${f(zero)}"/></clipPath><clipPath id="${id}down"><rect x="0" y="${f(zero)}" width="${w}" height="${h}"/></clipPath></defs><rect class="life" x="${f(a)}" y="${pad.t}" width="${f(Math.max(2, b - a))}" height="${h - pad.t - pad.b}"/><text class="lifelabel" x="${f(Math.min(Math.max((a + b) / 2, pad.l + 34), w - 48))}" y="${pad.t - 11}" text-anchor="middle">Your range</text>${grid}${xs}<text class="axis" x="${f((pad.l + w - pad.r) / 2)}" y="${h - 4}" text-anchor="middle">Years until the site is full</text>${lines("up")}${lines("down")}${crossing}<g class="probe" visibility="hidden"><line y1="${pad.t}" y2="${h - pad.b}"/><circle r="4.5"/></g></svg>`,
    frame: { x, y },
  };
}
