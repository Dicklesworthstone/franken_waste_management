/** Airspace utilization under its three definitions (KA-WST-05): the same waste, cover and settlement, counted three ways. */

const TONS = 500_000;
const ROOM = 10_000_000;

export interface Reading {
  name: string;
  what: string;
  /** Short tons per cubic yard under this definition. */
  auf: number;
  /** Cubic yards it counts. */
  used: number;
  life: number;
  waste: number;
  cover: number;
  settled: number;
}
/** `rho` in st/cy; cover and settlement in thousands of cubic yards. */
export function density(rho: number, coverK: number, settleK: number): Reading[] {
  const waste = TONS / rho;
  const cover = coverK * 1000;
  const settled = settleK * 1000;
  const reading = (name: string, what: string, used: number, c: number, s: number): Reading => ({
    name,
    what,
    used,
    auf: TONS / used,
    life: ROOM / used,
    waste,
    cover: c,
    settled: s,
  });
  return [
    reading("Gross", "Waste and cover soil", waste + cover, cover, 0),
    reading("Net apparent", "Waste and cover, after settling", waste + cover - settled, cover, settled),
    reading("Waste only", "The waste by itself", waste, 0, 0),
  ];
}
/** Months between the soonest and the latest closing day. */
export const months = (list: Reading[]) => Math.round((Math.max(...list.map((r) => r.life)) - Math.min(...list.map((r) => r.life))) * 12);

const n = (v: number) => Math.round(v).toLocaleString("en-US");
export function densityBars(list: Reading[]) {
  // One scale for every setting of the sliders, so the bars grow and shrink honestly.
  const full = TONS / 0.5 + 300_000;
  const pc = (v: number) => `${((v / full) * 100).toFixed(2)}%`;
  return `<ul class="bars">${list
    .map(
      (r) =>
        `<li><div class="bar-head"><b>${r.name}</b><span>${r.what}</span></div><div class="yards" role="img" aria-label="${r.name}: ${n(r.used)} cubic yards a year"><i class="w" style="width:${pc(r.waste - Math.max(0, r.settled - r.cover))}"></i>${r.cover - r.settled > 0 ? `<i class="c" style="width:${pc(r.cover - r.settled)}"></i>` : ""}${r.settled ? `<i class="s" style="width:${pc(r.settled)}"></i>` : ""}<em>${n(r.used)} yd³ a year</em></div><p class="bar-out"><b>${r.auf.toFixed(3)}</b> tons/yd³<br><b>${r.life.toFixed(2)}</b> years left</p></li>`,
    )
    .join("")}</ul><ul class="legend"><li class="w">Waste</li><li class="c">Cover soil</li><li class="s">Space recovered by settling</li></ul>`;
}
