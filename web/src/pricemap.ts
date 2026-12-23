/**
 * Every price against every density: where the answer is accept, where it is decline, and the band between them. The
 * two edges are the engine's own `first_profitable_price_per_st` and `never_accept_at_or_below_per_st`, one quote for each
 * density. Drawn the same way by the build, the page and the share cards.
 */
import type { Card, Envelope, Profile } from "./engine";
import { E124, profile, type Offer } from "./model";

export const PRICE = [20, 100] as const;
export const PACK = [0.25, 1.1] as const;
const STEP = 0.025;

export interface Edge {
  pack: number;
  /** At or below this price the job loses in every case. */
  no: number;
  /** From this price up it wins in every case. */
  yes: number;
}
const fixed = (v: number) => (Math.round(v * 1000) / 1000).toString();
/** One quote for each density on the chart, for a site that fills somewhere in `life`. */
export function sweepPack(life: readonly [string, string], margin: string, o: Offer = E124): Profile[] {
  const p = profile({ ...o, lifeLo: life[0], lifeHi: life[1], margin });
  const list: Profile[] = [];
  for (let d = PACK[0]; d <= PACK[1] + 1e-9; d += STEP) list.push({ ...p, auf_st_per_cy: { lo: fixed(d), hi: fixed(d) } });
  return list;
}
export const edges = (list: Envelope<Card>[]): Edge[] =>
  list.map((e, i) => ({
    pack: PACK[0] + i * STEP,
    // Zero is outside the map and outside the allowed positive price grid.
    no: Number(e.result!.never_accept_at_or_below_per_st ?? 0),
    yes: Number(e.result!.first_profitable_price_per_st),
  }));

export interface MapFrame {
  x: (price: number) => number;
  y: (pack: number) => number;
  price: (x: number) => number;
  pack: (y: number) => number;
}
const f = (n: number) => n.toFixed(1);

export function priceMap(list: Edge[], w: number, h: number, mark: { price: number; pack: number } | null, axes = true): { svg: string; frame: MapFrame } {
  const small = w < 560;
  const pad = axes ? { l: 46, r: 10, t: 10, b: 44 } : { l: 0, r: 0, t: 0, b: 0 };
  const iw = w - pad.l - pad.r;
  const ih = h - pad.t - pad.b;
  const x = (p: number) => pad.l + ((p - PRICE[0]) / (PRICE[1] - PRICE[0])) * iw;
  const y = (d: number) => pad.t + (1 - (d - PACK[0]) / (PACK[1] - PACK[0])) * ih;
  const frame: MapFrame = {
    x,
    y,
    price: (px) => PRICE[0] + ((px - pad.l) / iw) * (PRICE[1] - PRICE[0]),
    pack: (py) => PACK[0] + (1 - (py - pad.t) / ih) * (PACK[1] - PACK[0]),
  };
  const inside = (p: number) => Math.min(PRICE[1], Math.max(PRICE[0], p));
  const line = (k: "no" | "yes") => list.map((e) => `${f(x(inside(e[k])))} ${f(y(e.pack))}`);
  const no = line("no");
  const yes = line("yes");
  const left = f(x(PRICE[0]));
  const right = f(x(PRICE[1]));
  const id = `m${Math.round(w)}x${Math.round(h)}`;
  // The words sit where their region is widest: decline low and left, accept high and right.
  const label = (cls: string, word: string, px: number, py: number, anchor: string) =>
    `<text class="region ${cls}" x="${f(px)}" y="${f(py)}" text-anchor="${anchor}">${word}</text>`;
  const low = list[Math.floor(list.length * 0.1)]!;
  const mid = list[Math.floor(list.length * 0.09)]!;
  const roomNo = x(inside(low.no)) - x(PRICE[0]);
  const roomMid = x(inside(mid.yes)) - x(inside(mid.no));
  const grid = axes
    ? [
        ...[20, 40, 60, 80, 100].map(
          (p) => `<line class="mgrid" x1="${f(x(p))}" x2="${f(x(p))}" y1="${pad.t}" y2="${f(h - pad.b)}"/><text x="${f(x(p))}" y="${f(h - pad.b + 18)}" text-anchor="${p === 100 ? "end" : "middle"}">$${p}</text>`,
        ),
        ...[0.4, 0.6, 0.8, 1].map(
          (d) => `<line class="mgrid" x1="${left}" x2="${right}" y1="${f(y(d))}" y2="${f(y(d))}"/><text x="${pad.l - 9}" y="${f(y(d) + 4)}" text-anchor="end">${d.toFixed(1)}</text>`,
        ),
        `<text class="axis" x="${f(pad.l + iw / 2)}" y="${h - 5}" text-anchor="middle">Gate price, per ton</text>`,
        `<text class="axis" transform="translate(12 ${f(pad.t + ih / 2)}) rotate(-90)" text-anchor="middle">${small ? "Tons per yd³" : "How it packs, tons per yd³"}</text>`,
      ].join("")
    : "";
  const pin = mark
    ? `<g class="pinpoint" transform="translate(${f(x(mark.price))} ${f(y(mark.pack))})"><circle class="halo" r="13"/><circle r="6"/></g>`
    : "";
  return {
    svg: `<svg class="pmap" viewBox="0 0 ${w} ${h}" role="img" aria-label="Price against packed density. Low prices and loose loads are declined, high prices and dense loads are accepted, and a band between them depends on how long the site lasts."><defs><clipPath id="${id}"><rect x="${left}" y="${pad.t}" width="${f(iw)}" height="${f(ih)}" rx="${axes ? 8 : 0}"/></clipPath></defs><g clip-path="url(#${id})"><rect class="z-maybe" x="${left}" y="${pad.t}" width="${f(iw)}" height="${f(ih)}"/><path class="z-no" d="M${left} ${f(y(PACK[0]))}L${no.join("L")}L${left} ${pad.t}Z"/><path class="z-yes" d="M${right} ${f(y(PACK[0]))}L${yes.join("L")}L${right} ${pad.t}Z"/></g>${grid}<g clip-path="url(#${id})"><path class="e-no" d="M${no.join("L")}"/><path class="e-yes" d="M${yes.join("L")}"/>${
      roomNo > 90 ? label("no", "Decline", x(PRICE[0]) + 14, y(PACK[0]) - 18, "start") : ""
    }${roomMid > 120 ? label("maybe", "Depends", (x(inside(mid.no)) + x(inside(mid.yes))) / 2, y(mid.pack) + 7, "middle") : ""}${label("yes", "Accept", x(PRICE[1]) - 16, pad.t + (small ? 28 : 36), "end")}</g>${pin}</svg>`,
    frame,
  };
}
