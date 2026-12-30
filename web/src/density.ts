/** KA-WST-05 and 06. One year's placements, the site and the smaller constructed cell. */

const TONS = 500_000;
const ROOM = 10_000_000;
const CELL = 600_000;

export interface Reading {
  name: string;
  what: string;
  /** Short tons per cubic yard under this definition. */
  auf: number;
  /** Cubic yards it counts. */
  used: number;
  /** Annual volume is units / scale yd³. Only divide for display. */
  units: number;
  scale: number;
  life: number;
  waste: number;
  cover: number;
  settled: number;
}
/** `rho` in st/cy; cover and settlement in thousands of cubic yards. */
export function density(rho: number, coverK: number, settleK: number): Reading[] {
  // The slider measures hundredths of a short ton per cubic yard.
  // Keep the unrounded volume even when a displayed AUF has fewer digits.
  const scale = Math.round(rho * 100);
  if (scale < 50 || scale > 90 || scale / 100 !== rho ||
      !Number.isInteger(coverK) || coverK < 0 || coverK > 300 ||
      !Number.isInteger(settleK) || settleK < 0 || settleK > 200) {
    throw new RangeError("Use the worked example’s compaction, cover and settlement ranges.");
  }
  const waste = TONS * 100 / scale;
  const cover = coverK * 1000;
  const settled = settleK * 1000;
  const reading = (name: string, what: string, c: number, s: number): Reading => {
    const units = TONS * 100 + (c - s) * scale;
    return {
      name, what, units, scale, waste, cover: c, settled: s,
      used: units / scale, auf: TONS * scale / units, life: ROOM * scale / units,
    };
  };
  return [
    reading("Gross", "Waste and cover soil", cover, 0),
    reading("Net apparent", "Waste and cover, after settling", cover, settled),
    reading("Waste only", "The waste by itself", 0, 0),
  ];
}
/** Months between the soonest and the latest closing day. */
export const months = (list: Reading[]) => Math.round((Math.max(...list.map((r) => r.life)) - Math.min(...list.map((r) => r.life))) * 12);

const n = (v: number) => Math.round(v).toLocaleString("en-US");

export function takeaway(list: Reading[]) {
  const m = months(list);
  return m
    ? `The closing estimates for the same site span <b>${m} ${m === 1 ? "month" : "months"}</b>.`
    : "With no cover soil and no settlement, all three readings agree.";
}

/** Compare elapsed time with the lead before rounding either. In this
 * example even the largest cross product stays below 2^38. */
export function cellTiming(list: Reading[], lead: number) {
  const hundredths = Math.round(lead * 100);
  if (lead < 4 || lead > 16 || hundredths / 100 !== lead || list.length !== 3) {
    throw new RangeError("Compare all three definitions with a build time of 4 to 16 months.");
  }
  const rows = list.map(({ name, scale, units }) => {
    const term = CELL * 12 * scale;
    const difference = term * 100 - hundredths * units;
    return { name, months: term / units, slack: difference / (100 * units) };
  });
  const short = rows.filter((r) => r.slack < 0).length;
  const state = short === rows.length ? "shortfall" : short ? "indeterminate"
    : rows.some((r) => r.slack === 0) ? "boundary" : "covered";
  return { rows, state };
}

function margin(slack: number) {
  if (!slack) return "No margin";
  const absolute = Math.abs(slack);
  const hours = absolute * 365 * 2;
  const time = absolute >= 0.1 ? `${absolute.toFixed(2)} mo` : hours < 0.1 ? "&lt;0.1 h" : `${hours.toFixed(1)} h`;
  return `${time} ${slack < 0 ? "short" : "spare"}`;
}

export function cellBars(list: Reading[], lead: number) {
  const { rows, state } = cellTiming(list, lead);
  const note = {
    indeterminate: "<b>The readings disagree.</b> Survey the cell again against the same benchmarks and check cover and settlement.",
    shortfall: "<b>All three estimates fall short.</b> The cell fills before construction finishes.",
    covered: "<b>All three estimates leave time.</b> Access, permits and the order of construction still matter.",
    boundary: "<b>One or more estimates leave no margin.</b> A delay would put the opening behind schedule.",
  }[state];
  // Fixed 21-month axis covers the whole control range, including
  // settlement greater than cover. The marker shows construction completion.
  const pc = (v: number) => `${(v * 100 / 21).toFixed(4)}%`;
  return `<ul class="cell-bars" style="--lead:${pc(lead)}">${rows.map((row) =>
    `<li data-margin="${row.slack < 0 ? "short" : row.slack > 0 ? "spare" : "none"}"><b>${row.name}</b><span aria-hidden="true"><i style="width:${pc(row.months)}"></i></span><em>${row.months.toFixed(2)} mo</em><strong>${margin(row.slack)}</strong></li>`
  ).join("")}</ul><p class="cell-note" data-timing="${state}" role="status">${note}</p>`;
}

export function densityBars(list: Reading[]) {
  // One scale for every setting of the sliders, so the bars grow and shrink honestly.
  const full = TONS / 0.5 + 300_000;
  const pc = (v: number) => `${((v / full) * 100).toFixed(2)}%`;
  return `<ul class="bars">${list
    .map(
      (r) =>
        `<li><div class="bar-head"><b>${r.name}</b><span>${r.what}</span></div><div class="yards" role="img" aria-label="${r.name}: ${n(r.used)} cubic yards a year"><i class="w" style="width:${pc(r.waste - Math.max(0, r.settled - r.cover))}"></i>${r.cover - r.settled > 0 ? `<i class="c" style="width:${pc(r.cover - r.settled)}"></i>` : ""}${r.settled ? `<i class="s" style="width:${pc(r.settled)}"></i>` : ""}<em>${n(r.used)} yd³ a year</em></div><p class="bar-out"><span><b>${r.auf.toFixed(4)}</b> tons/yd³</span><span><b>${r.life.toFixed(2)}</b> years left</span></p></li>`,
    )
    .join("")}</ul><ul class="legend"><li class="w">Waste</li><li class="c">Cover soil</li><li class="s">Space recovered by settling</li></ul>`;
}
