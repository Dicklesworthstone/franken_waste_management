/**
 * The site's drawings: the panel that opens each chapter, the pictures on the question cards, the blocks drawn to
 * scale and the small charts. They are plain SVG and HTML, drawn by the build from the engine, the registries and the
 * worked answers, and the share cards reuse them.
 */
import type { Card, Envelope } from "./engine";
import type { Attempt } from "./evidence";
import type { Balance } from "./month";
import { areas } from "./facts";
import { escape } from "./html";

const f = (n: number) => (Math.round(n * 10) / 10).toString();
const n0 = (v: number) => Math.round(v).toLocaleString("en-US");
const svg = (w: number, h: number, body: string, cls = "", label = "") =>
  `<svg class="art${cls ? ` ${cls}` : ""}" viewBox="0 0 ${w} ${h}" ${label ? `role="img" aria-label="${escape(label)}"` : 'aria-hidden="true"'}>${body}</svg>`;
const t = (x: number, y: number, s: string, cls = "", anchor = "start") => `<text x="${f(x)}" y="${f(y)}" class="${cls}" text-anchor="${anchor}">${escape(s)}</text>`;

/* ---------- Isometric blocks ---------- */
const COS = Math.cos(Math.PI / 6);
const SIN = 0.5;
interface Iso {
  /** Where a point in space lands on the page. */
  at: (x: number, y: number, z: number) => [number, number];
  /** A box from its corner nearest the origin. The faces are classed a (top), b (left) and c (right). */
  box: (x: number, y: number, z: number, w: number, d: number, h: number, cls: string) => string;
}
function iso(ox: number, oy: number, s: number): Iso {
  const at = (x: number, y: number, z: number): [number, number] => [ox + (x - y) * COS * s, oy + (x + y) * SIN * s - z * s];
  const face = (pts: [number, number][], cls: string) => `<path class="${cls}" d="M${pts.map(([a, b]) => `${f(a)} ${f(b)}`).join("L")}Z"/>`;
  return {
    at,
    box: (x, y, z, w, d, h, cls) =>
      `<g class="iso ${cls}">${face([at(x, y, z + h), at(x + w, y, z + h), at(x + w, y + d, z + h), at(x, y + d, z + h)], "a")}${face([at(x, y + d, z + h), at(x + w, y + d, z + h), at(x + w, y + d, z), at(x, y + d, z)], "b")}${face([at(x + w, y, z + h), at(x + w, y + d, z + h), at(x + w, y + d, z), at(x + w, y, z)], "c")}</g>`,
  };
}

/* ---------- Chapter panels ---------- */
export interface Panel {
  name: string;
  source: string;
  body: string;
  key?: string;
}
/** A framed instrument: its name, where its numbers come from, the drawing, and a key. */
export const panel = (p: Panel) =>
  `<div class="op-vis"><p class="op-head"><span>${escape(p.name)}</span><span class="op-src">${escape(p.source)}</span></p><div class="op-art">${p.body}</div>${p.key ? `<p class="op-cap">${p.key}</p>` : ""}</div>`;
export const k = (cls: string, text: string, value = "") => `<span class="op-k ${cls}">${value ? `<b>${escape(value)}</b> ` : ""}${escape(text)}</span>`;

/** One year of the worked example KA-WST-05 as a column cut from the cell: lifts of waste with soil between them. */
export function yearColumn(): Panel {
  const g = iso(122, 208, 74);
  const waste = 769_231;
  const soil = 120_000;
  const back = 90_000;
  const tall = 2.35 / (waste + soil);
  const lifts = 4;
  let z = 0;
  let body = `<ellipse class="aura" cx="122" cy="274" rx="140" ry="40"/>`;
  for (let i = 0; i < lifts; i++) {
    const a = (waste / lifts) * tall;
    const b = (soil / lifts) * tall;
    body += g.box(0, 0, z, 1.5, 1.5, a, "waste") + g.box(0, 0, z + a, 1.5, 1.5, b, i === lifts - 1 ? "soil top" : "soil");
    z += a + b;
  }
  const low = z - back * tall;
  const [lx, ly] = g.at(0, 1.5, low);
  const [mx, my] = g.at(1.5, 1.5, low);
  const [rx, ry] = g.at(1.5, 0, low);
  body += `<path class="cutline" d="M${f(lx)} ${f(ly)}L${f(mx)} ${f(my)}L${f(rx)} ${f(ry)}"/>`;
  const right = (zAt: number) => g.at(1.5, 0.35, zAt);
  const lead = (zAt: number, y: number, big: string, small: string, cls: string) => {
    const [x0, y0] = right(zAt);
    return `<path class="lead" d="M${f(x0)} ${f(y0)}L228 ${f(y)}H240"/><circle class="dot ${cls}" cx="${f(x0)}" cy="${f(y0)}" r="3.6"/>${t(248, y, big, "big")}${t(248, y + 20, small)}`;
  };
  body += lead(z - 0.04, 66, `${n0(soil)} yd³`, "cover soil", "soil") + lead(low - 0.02, 136, `−${n0(back)} yd³`, "back, as it settles", "back") + lead(0.85, 206, `${n0(waste)} yd³`, "compacted waste", "waste");
  return {
    name: "One year in the cell",
    source: "KA-WST-05",
    body: svg(410, 330, body, "column", "A column of four lifts of waste with soil between them. 769,231 cubic yards are waste, 120,000 are cover soil, and 90,000 come back as the cell settles."),
    key: `${k("life", "tons in", "500,000")}${k("soil", "yd³ of room gone", n0(waste + soil - back))}`,
  };
}

/** Where the cubic yards go in a national register: how many records survive each question. */
export const FUNNEL: [name: string, n: number][] = [
  ["Records in the atlas", 34_267],
  ["Tagged as landfills", 7_595],
  ["With a location", 7_273],
  ["Inside a lidar survey", 7_051],
  ["Surveyed more than once", 4_184],
  ["Within six years", 1_004],
  ["Measured both times", 26],
];
export const funnel = (): Panel => ({
  name: "How many records survive",
  source: "December 2026",
  body: `<ol class="funnel">${FUNNEL.map(([name, n], i) => `<li${i === FUNNEL.length - 1 ? ' class="last"' : ""}><span>${escape(name)}</span><b>${n0(n)}</b><i style="--w:${((n / FUNNEL[0]![1]) * 100).toFixed(2)}%"></i></li>`).join("")}</ol>`,
});

/** March, as ten blocks a day, with the three flags and the typo picked out. */
export function monthPanel(loads: { id: string; day: number; net: number; placed: number }[], b: Balance): Panel {
  const flagged = new Set(b.flags.map((x) => x.id));
  const days = b.days.length;
  const cell = 19.4;
  const gap = 3.4;
  const left = 9;
  const twice = new Set(b.flags.filter((x) => x.kind === "duplicate_ticket_billing").map((x) => x.id));
  const seen = new Set<string>();
  let body = "";
  for (let d = 0; d < days; d++) {
    const day = b.days[d]!;
    const x = left + d * (cell + gap);
    const list = loads.slice(d * 10, d * 10 + 10);
    if (day.gap) body += `<rect class="offday" x="${f(x - 5)}" y="26" width="${f(cell + 10)}" height="${f(10 * (cell + gap) + 47)}" rx="7"/>`;
    list.forEach((l, i) => {
      const typo = l.placed !== l.net;
      const marked = flagged.has(l.id) && (seen.has(l.id) || !twice.has(l.id));
      seen.add(l.id);
      body += `<rect class="${typo ? "mt-typo" : marked ? "mt-flag" : "mt-load"}" x="${f(x)}" y="${f(34 + i * (cell + gap))}" width="${cell}" height="${cell}" rx="4"/>`;
    });
    if (d % 4 === 0 || d === days - 1) body += t(x + cell / 2, 20, String(day.day), "", "middle");
    const base = 34 + 10 * (cell + gap) + 27;
    body += `<rect class="${day.gap ? "mt-bar" : "mt-flat"}" x="${f(x)}" y="${f(day.gap ? base - 20 : base - 2)}" width="${cell}" height="${day.gap ? 20 : 2}" rx="1.5"/>`;
  }
  return {
    name: "March, load by load",
    source: "KA-WST-91, synthetic",
    body: svg(left * 2 + days * (cell + gap) - gap, 306, body, "monthart", "Two hundred loads over twenty working days. One day is out of balance by two tons, and four loads are marked."),
    key: `${k("mt-typo", "tons too many", "2.00")}${k("mt-flag", "tickets to check", String(new Set(b.flags.map((x) => x.id)).size))}${k("mt-load", "loads", "200")}`,
  };
}

/** Every refusal the registry defines, one tick each, by what goes wrong. */
export const refusalPanel = (): Panel => ({
  name: "What can stop an answer",
  source: "refusals.toml",
  body: `<ul class="tickrows">${areas.map((a) => `<li><span>${escape(a.name)}</span><i style="--n:${a.count}"></i><b>${a.count}</b></li>`).join("")}</ul>`,
});

/** Four real ledger entries, one of them altered, and the refusal that follows. */
export const chainPanel = (a: Attempt): Panel => ({
  name: "Four tickets, one altered",
  source: "fwaste-verify",
  body: `<div class="chainart"><ol class="links">${a.links}</ol><p class="stamp"><b>${escape(a.code ?? "")}</b><span>The ticket no longer fits its hash.</span></p></div>`,
});

/** What a program gets back: the engine's own envelope, cut to the fields a caller reads first. */
export function replyPanel(e: Envelope<Card>, built: number): Panel {
  const c = e.result!;
  const val = (v: unknown) => `<b class="${typeof v === "string" ? "s" : "n"}">${escape(JSON.stringify(v))}</b>`;
  const row = (deep: number, key: string, v: string, end = ",") => `<span style="--in:${deep}"><i>"${key}"</i>: ${v}${end}</span>`;
  const next = e.next_actions.find((n) => n.why.startsWith("counter"))!.why.split(":")[0]!;
  return {
    name: "$ fwaste quote special",
    source: "exit 0",
    body: `<div class="json"><span>{</span>${row(1, "ok", val(e.ok))}${row(1, "exit", val(e.exit))}${row(1, "verb", val(e.verb))}${row(1, "result", "{", "")}${row(2, "verdict", val(c.verdict))}${row(2, "net_pv_worst", val(c.net_pv.worst.lo))}${row(2, "net_pv_best", val(c.net_pv.best.hi))}${row(2, "robust_accept_price_per_st", val(c.robust_accept_price_per_st), "")}<span style="--in:1">},</span>${row(1, "next_actions", `[${val(next)}]`)}${row(1, "refusals", "[]", "")}<span>}</span></div>`,
    key: k("on", "commands answer in this shape", String(built)),
  };
}

/* ---------- Where the money is (plan §2.1) ---------- */
export type Side = "sell" | "haul" | "fill" | "clean" | "own";
export const SIDES: Record<Side, string> = { sell: "Pricing and billing", haul: "Trucks and crews", fill: "Landfill space", clean: "Gas, water, closure", own: "Deals and recycling" };
/** $ million a year for one regional operator: the middle draw and the 10th and 90th percentiles. */
export const LEVERS: [name: string, lo: number, mid: number, hi: number, side: Side, section: string][] = [
  ["Price by who might leave", 0.65, 1.2, 2.3, "sell", "30"],
  ["Bill for everything collected", 0.5, 0.98, 1.9, "sell", "15"],
  ["Take a truck route off the road", 0.48, 0.96, 1.9, "haul", "17"],
  ["Maintain trucks on time", 0.42, 0.74, 1.3, "haul", "18"],
  ["Fewer injuries and claims", 0.34, 0.67, 1.3, "haul", "19"],
  ["One-person automated trucks", 0.32, 0.65, 1.3, "haul", "16"],
  ["Send your own waste to your own site", 0.15, 0.62, 1.7, "fill", "20"],
  ["Bid city contracts better", 0.25, 0.49, 0.95, "sell", "31"],
  ["Build cells at the right time", 0.19, 0.42, 0.85, "fill", "24"],
  ["Price special waste by its space", 0.13, 0.42, 1.2, "fill", "25"],
  ["Compact more, cover with less", 0.14, 0.4, 1.0, "fill", "24"],
  ["Catch more landfill gas", 0.15, 0.39, 1.0, "clean", "26"],
  ["Set gate rates by who stays", 0.15, 0.37, 0.89, "sell", "30"],
  ["Buy small haulers nearby", 0.12, 0.35, 1.0, "own", "34"],
  ["Route transfer and long haul", 0.13, 0.32, 0.76, "haul", "20"],
  ["Recover more at the sort line", 0.11, 0.23, 0.49, "own", "21"],
  ["Keep rain out of the waste", 0.04, 0.2, 0.89, "clean", "27"],
  ["Hold the right number of spares", 0.1, 0.19, 0.36, "haul", "18"],
  ["Fund closure more cheaply", 0.08, 0.18, 0.41, "clean", "28"],
  ["Sell scrap at the right time", 0.06, 0.11, 0.21, "own", "22"],
];
const money = (v: number) => (v >= 1 ? `$${v.toFixed(1)}M` : `$${Math.round(v * 1000)}K`);
export const LEVER_TOP = 2.4;
export const leverRow = ([name, lo, mid, hi, side, section]: (typeof LEVERS)[number], to?: (id: string) => string) => {
  const pc = (v: number) => `${((v / LEVER_TOP) * 100).toFixed(2)}%`;
  const inner = `<span class="lv-name">${escape(name)}</span><span class="lv-track" aria-hidden="true"><i style="left:${pc(lo)};width:${pc(hi - lo)}"></i><u style="left:${pc(mid)}"></u></span> <b>${money(mid)}</b> <span class="lv-range">${money(lo)} to ${money(hi)}</span>`;
  return `<li class="lv ${side}" data-side="${side}">${to ? `<a href="${to(section)}">${inner}</a>` : inner}</li>`;
};
export const leverPanel = (): Panel => ({
  name: "Yearly gain, by decision",
  source: "Plan §2, model",
  body: `<ol class="levers mini">${LEVERS.slice(0, 9).map((l) => leverRow(l)).join("")}</ol>`,
  key: `${k("sell", "pricing")}${k("haul", "trucks")}${k("fill", "space")}`,
});

/* ---------- The question cards ---------- */
/** The price of one job on a track coloured by the answer. */
export function dialArt(no: number, yes: number, price: number) {
  const top = 90;
  const x = (v: number) => 30 + (v / top) * 340;
  return svg(
    400,
    190,
    `<g class="dialart"><rect class="no" x="30" y="98" width="${f(x(no) - 32)}" height="16" rx="8"/><rect class="maybe" x="${f(x(no) + 2)}" y="98" width="${f(x(yes) - x(no) - 4)}" height="16" rx="3"/><rect class="yes" x="${f(x(yes) + 2)}" y="98" width="${f(368 - x(yes))}" height="16" rx="8"/><path class="stem" d="M${f(x(price))} 90V62M${f(x(yes))} 122v24"/><circle cx="${f(x(price))}" cy="106" r="14" class="thumb"/></g>${t(x(price), 50, `They offer $${price}`, "big", "middle")}${t(x(yes), 166, `It pays from $${yes.toFixed(2)}`, "big yes", "middle")}`,
  );
}
/** Two totals that should match, with the difference magnified. */
export const scaleArt = () =>
  svg(
    400,
    190,
    `<rect class="sc-in" x="30" y="52" width="270" height="26" rx="5"/><rect class="sc-in" x="30" y="112" width="270" height="26" rx="5"/><rect class="sc-over" x="302" y="112" width="13" height="26" rx="3"/>${t(30, 42, "Over the scale")}${t(300, 42, "2,013.75", "num", "end")}${t(30, 156, "Into the cell")}${t(300, 156, "2,015.75", "num", "end")}<path class="lead" d="M308 104V82H334"/><circle class="lens" cx="362" cy="82" r="32"/>${t(362, 88, "+2.00", "big hot", "middle")}`,
  );
/** Linked ledger entries, one of them broken. */
export const linkArt = () => {
  let s = "";
  for (let i = 0; i < 5; i++) {
    const x = 34 + i * 70;
    const bad = i === 2;
    if (i) s += `<path class="${bad ? "link bad" : i > 2 ? "link off" : "link"}" d="M${x - 24} 95H${x}"/>`;
    s += `<rect class="${bad ? "node bad" : i > 2 ? "node off" : "node"}" x="${x}" y="70" width="46" height="50" rx="10"/>`;
    s += bad ? `<path class="crossed" d="M${x + 15} 87l16 16M${x + 31} 87l-16 16"/>` : `<path class="ticked" d="M${x + 14} 96l6 6 12-13"/>`;
  }
  return svg(400, 190, `${s}${t(197, 52, "Altered here", "big hot", "middle")}${t(197, 146, "The checker names this entry and stops", "", "middle")}`);
};
/** The same room and the same waste, emptied at three different dates. */
export const lifeArt = (rows: [name: string, years: number][]) =>
  svg(
    400,
    190,
    rows
      .map(([name, years], i) => {
        const y = 42 + i * 48;
        const x = 30 + (years / 14) * 330;
        return `<rect class="lane" x="30" y="${y}" width="340" height="12" rx="6"/><rect class="fillbar f${i}" x="30" y="${y}" width="${f(x - 30)}" height="12" rx="6"/><circle class="endstop f${i}" cx="${f(x)}" cy="${y + 6}" r="8"/>${t(30, y - 9, name)}${t(x, y - 9, `${years.toFixed(1)} yr`, "num", "middle")}`;
      })
      .join(""),
  );
/** Methane stacked by the decade its waste was buried in: each one jumps, then fades. Drawn to show the shape. */
export const gasArt = () => {
  const n = 60;
  let under = Array.from({ length: n }, () => 0);
  let s = "";
  for (let d = 0; d < 6; d++) {
    const over = under.map((v, y) => {
      const age = y - d * 7;
      return v + (age <= 0 ? 0 : (5 + d * 1.7) * Math.min(1, age / 9) * Math.exp(-0.034 * Math.max(0, age - 9)));
    });
    const at = (v: number, y: number) => `${f(30 + (y / (n - 1)) * 340)} ${f(158 - v * 3.4)}`;
    s += `<path class="gas g${d}" d="M${over.map(at).join("L")}L${under.map(at).reverse().join("L")}Z"/>`;
    under = over;
  }
  return svg(400, 190, `${s}${t(30, 178, "First loads")}${t(370, 178, "Decades after closing", "", "end")}`);
};
/** Relief lines and two reported locations. Drawn, and not a survey of anywhere. */
export function pinsArt() {
  let s = "";
  for (let i = 0; i < 8; i++) {
    const pts: string[] = [];
    for (let x = 0; x <= 400; x += 20) pts.push(`${x} ${f(18 + i * 24 + Math.sin(x / 62 + i * 0.4) * 11 + Math.sin(x / 27 + i) * 3)}`);
    s += `<path class="contour" d="M${pts.join("L")}"/>`;
  }
  const pin = (x: number, y: number, cls: string) => `<g transform="translate(${x} ${y})" class="mappin ${cls}"><path d="M0 0C-13-17-17-24-17-33a17 17 0 0 1 34 0C17-24 13-17 0 0z"/><circle cy="-33" r="6"/></g>`;
  return svg(400, 190, `${s}<path class="span" d="M112 128H286"/>${pin(112, 128, "one")}${pin(286, 128, "two")}<rect class="chipbg" x="162" y="114" width="74" height="28" rx="14"/>${t(199, 133, "319 m", "big", "middle")}${t(112, 152, "Record one", "", "middle")}${t(286, 152, "Record two", "", "middle")}`);
}
/** KA-WST-74: half a million yards burned for a better quarter. */
export const burnArt = () =>
  svg(
    400,
    190,
    `<path class="zero" d="M30 74H370"/><rect class="up" x="62" y="38" width="62" height="36" rx="4"/><rect class="down" x="169" y="74" width="62" height="84" rx="4"/><rect class="down net" x="276" y="74" width="62" height="48" rx="4"/>${t(93, 30, "+$3.0M", "num", "middle")}${t(200, 176, "−$7.0M", "num", "middle")}${t(307, 142, "−$4.0M", "big hot", "middle")}${t(93, 92, "This quarter", "", "middle")}${t(200, 66, "Space used up", "", "middle")}${t(307, 66, "Its score", "", "middle")}`,
  );

/* ---------- Blocks to scale ---------- */
export interface Hole {
  cy: number;
  name: string;
  text: string;
}
export const HOLES: Hole[] = [
  { cy: 26_465, name: "Five centimeters of survey error", text: "Across 100 acres. For a site taking 100,000 tons a year, that’s 16% of a year’s waste." },
  { cy: 126_880, name: "Too much daily cover, for a year", text: "Soil at 20% of the fill where 5% would do, at 450,000 tons a year." },
  { cy: 370_370, name: "A slope one notch steeper", text: "A 100-foot slope taken from 3:1 to 2.5:1 along 4,000 feet. It needs a stability check first." },
  { cy: 1_250_000, name: "That one 500,000-ton offer", text: "At 0.40 tons to the cubic yard, cover soil included." },
];
/** A cube with the true side for its volume, a grid every ten yards, and a truck beside it at the same scale. */
export function cube(cy: number, truck: boolean) {
  const side = Math.cbrt(cy);
  const wide = 2 * side * COS;
  const pad = 2;
  const w = wide + pad * 2 + (truck ? 20 : 0);
  const h = side * 2 + pad * 2;
  const g = iso(pad + side * COS, pad + side, 1);
  const lines: string[] = [];
  const seg = (a: [number, number], b: [number, number]) => lines.push(`M${f(a[0])} ${f(a[1])}L${f(b[0])} ${f(b[1])}`);
  for (let i = 10; i < side; i += 10) {
    seg(g.at(0, side, i), g.at(side, side, i));
    seg(g.at(side, side, i), g.at(side, 0, i));
    seg(g.at(i, side, 0), g.at(i, side, side));
    seg(g.at(side, i, 0), g.at(side, i, side));
    seg(g.at(i, 0, side), g.at(i, side, side));
    seg(g.at(0, i, side), g.at(side, i, side));
  }
  // A ten-wheel dump truck is about nine yards long, three wide and three and a half high.
  const [tx, ty] = g.at(side, side * 0.36, 0);
  const lorry = truck ? (() => { const q = iso(tx + 6, ty + 3, 1); return `<g class="lorry">${q.box(0, 0, 0.7, 6.4, 3, 2.8, "bed")}${q.box(6.6, 0, 0.7, 2.4, 3, 2.4, "cab")}</g>`; })() : "";
  return `<svg class="cube" viewBox="0 0 ${f(w)} ${f(h)}" style="--u:${f(w)}" role="img" aria-label="${n0(cy)} cubic yards as a cube ${Math.round(side)} yards on each side${truck ? ", beside a dump truck at the same scale" : ""}">${g.box(0, 0, 0, side, side, side, "hole")}<path class="mesh" d="${lines.join("")}"/>${lorry}</svg>`;
}

/* ---------- Things that sound wrong ---------- */
interface Bar {
  label: string;
  value: number;
  shown: string;
  tone?: "yes" | "no" | "life" | "plain";
}
/** Bars from a shared zero, so that a loss points the other way. */
export function signed(rows: Bar[]) {
  const hi = Math.max(0, ...rows.map((r) => r.value));
  const lo = Math.min(0, ...rows.map((r) => r.value));
  const all = hi - lo;
  const zero = (-lo / all) * 100;
  return `<ul class="signed">${rows
    .map((r) => {
      const w = (Math.abs(r.value) / all) * 100;
      const left = r.value < 0 ? zero - w : zero;
      return `<li class="${r.tone ?? (r.value < 0 ? "no" : "yes")}"><span>${escape(r.label)}</span><b>${escape(r.shown)}</b><i style="--l:${left.toFixed(2)}%;--w:${Math.max(0.8, w).toFixed(2)}%;--z:${zero.toFixed(2)}%"></i></li>`;
    })
    .join("")}</ul>`;
}
/** The small charts are drawn at the size of the card they sit in, so their words stay readable. */
const SMALL = { w: 290, h: 142 } as const;
/** 60 trucks arrive in an hour at a gate that clears 40 (KA-WST-28): the number waiting, minute by minute. */
export function queueArt() {
  const x = (m: number) => 14 + (m / 90) * 256;
  const y = (v: number) => 116 - (v / 22) * 88;
  return svg(
    SMALL.w,
    SMALL.h,
    `<path class="zero" d="M8 116H282"/><path class="hill" d="M${f(x(0))} 116L${f(x(60))} ${f(y(20))}L${f(x(90))} 116Z"/><path class="ridge" d="M${f(x(0))} 116L${f(x(60))} ${f(y(20))}L${f(x(90))} 116"/><circle class="peak" cx="${f(x(60))}" cy="${f(y(20))}" r="5"/>${t(x(60), y(20) - 13, "20 trucks waiting", "num", "middle")}${[0, 30, 60, 90].map((m) => t(x(m), 136, m ? `${m} min` : "0", "", m === 90 ? "end" : m ? "middle" : "start")).join("")}`,
    "",
    "The queue grows to 20 trucks after an hour and clears after ninety minutes.",
  );
}
/** KA-WST-31: the yearly cost of owning a $457,000 truck for n years, with and without the cost of its breakdowns. */
export function truckCost() {
  const cost = (n: number, down: boolean) => {
    let pv = 457_000 - (457_000 * 0.85 * 0.82 ** n) / 1.07 ** n;
    let ann = 0;
    for (let y = 1; y <= n; y++) {
      const v = 1.07 ** -y;
      ann += v;
      pv += (30_000 + 7_000 * (y - 1) + (down ? 2_000 * (y - 1) ** 1.5 : 0)) * v;
    }
    return pv / ann;
  };
  const best = (down: boolean) => {
    let at = 1;
    for (let n = 2; n <= 20; n++) if (cost(n, down) < cost(at, down)) at = n;
    return { at, usd: Math.round(cost(at, down)) };
  };
  return { cost, best };
}
export function truckArt() {
  const { cost, best } = truckCost();
  const x = (n: number) => 12 + ((n - 2) / 14) * 266;
  const y = (v: number) => 112 - ((v - 105_000) / 85_000) * 96;
  const path = (down: boolean) => {
    const pts: string[] = [];
    for (let n = 2; n <= 16; n++) pts.push(`${f(x(n))} ${f(y(cost(n, down)))}`);
    return `M${pts.join("L")}`;
  };
  const a = best(true);
  const b = best(false);
  return svg(
    SMALL.w,
    SMALL.h,
    `<path class="zero" d="M8 116H282"/><path class="ridge dim" d="${path(false)}"/><path class="ridge" d="${path(true)}"/><path class="drop" d="M${f(x(a.at))} ${f(y(a.usd))}V116M${f(x(b.at))} ${f(y(b.usd))}V116"/><circle class="peak dim" cx="${f(x(b.at))}" cy="${f(y(b.usd))}" r="5"/><circle class="peak" cx="${f(x(a.at))}" cy="${f(y(a.usd))}" r="5"/>${t(x(a.at), 136, `Year ${a.at}`, "num", "middle")}${t(x(b.at), 136, `Year ${b.at}`, "", "middle")}${t(282, y(cost(16, true)) - 10, "counting breakdowns", "", "end")}${t(282, y(cost(16, false)) - 9, "without them", "", "end")}`,
    "",
    `Counting breakdowns, the cheapest year to replace the truck is year ${a.at}. Leaving them out points to year ${b.at}.`,
  );
}
/** KA-WST-12: open and capped ground to the same scale, and the water each sends to the pumps. */
export const leachArt = () => {
  const s = 7.2;
  const open = Math.sqrt(20) * s;
  const capped = Math.sqrt(100) * s;
  const drop = (x: number, y: number, gallons: number, cls: string) => {
    const r = Math.sqrt(gallons) * 9.5;
    return `<path class="water ${cls}" transform="translate(${x} ${y}) scale(${(r / 10).toFixed(2)})" d="M0-14C5-6 9-1 9 4a9 9 0 0 1-18 0c0-5 4-10 9-18z"/>`;
  };
  return svg(
    SMALL.w,
    SMALL.h,
    `<rect class="acre open" x="8" y="${f(108 - open)}" width="${f(open)}" height="${f(open)}" rx="3"/>${drop(76, 84, 6.517, "much")}<rect class="acre capped" x="146" y="${f(108 - capped)}" width="${f(capped)}" height="${f(capped)}" rx="3"/>${drop(254, 95, 2.172, "")}${t(8, 130, "20 acres open")}${t(146, 130, "100 acres capped")}${t(76, 42, "6.5M gal", "num", "middle")}${t(254, 68, "2.2M gal", "num", "middle")}`,
    "",
    "Twenty open acres send 6.5 million gallons a year to treatment. A hundred capped acres send 2.2 million.",
  );
};
/** KA-WST-23: what 28 cubic yards weighs, against the legal 12.5 tons. */
export const payloadArt = () => {
  const x = (v: number) => 8 + (v / 12.5) * 216;
  return svg(
    SMALL.w,
    SMALL.h,
    `${([["Light", 7, 3], ["Average", 11.2, 2], ["Heavy", 12.5, 2]] as const)
      .map(([name, tons, trips], i) => {
        const y = 6 + i * 34;
        return `<rect class="lane" x="8" y="${y}" width="216" height="25" rx="4"/><rect class="cargo f${i}" x="8" y="${y}" width="${f(x(tons) - 8)}" height="25" rx="4"/>${t(17, y + 17, name, "dark")}${t(x(tons) - 8, y + 17, `${tons} t`, "dark num", "end")}${t(284, y + 17, `${trips} trips`, "num", "end")}`;
      })
      .join("")}<path class="limit" d="M224 1V112"/>${t(224, 132, "legal limit, 12.5 tons", "", "end")}`,
    "",
    "The same truck carries 7 tons of light waste, 11.2 of average and 12.5 of heavy. Twenty tons take three, two and two trips.",
  );
};
