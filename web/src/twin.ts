/** The federal data behind the digital twins: what each landfill's extract holds, and how the grids are packed. */

export interface Gas {
  /** Each kind of waste, as [methane potential per tonne, decay rate] pairs. */
  kinds: [potential: number, k: number][][];
  /** Which kind each year's waste is. */
  of: number[];
  /** Tonnes of methane in 2023, as filed. */
  model: number;
  recovered: number | null;
  emitted: number | null;
  wells: number | null;
}
export interface Site {
  /** EPA's facility number. */
  id: string;
  name: string;
  city: string;
  state: string;
  at: [lon: number, lat: number];
  /** The last filing's year. */
  year: number;
  open: boolean;
  /** First year of waste, then the tonnes placed in each year from there. */
  start: number;
  tons: number[];
  /** Square metres holding waste, and tonnes the site is designed for. */
  area: number;
  design: number;
  /**
   * The landfill as traced on its photograph, where a landfill shows on its square: the 50 m cells it covers, as
   * footing reads them. From src/footprints.json.
   */
  foot?: string;
  /** What the traced landfill holds above the ground around it, on its 6.25 m square (`measure`). */
  measured?: Measured;
  /** What it gained between the two USGS lidar surveys of its square flown furthest apart, within its filings where two are; with the tonnes filed in between (`gain`). */
  grew?: Grew;
  gas?: Gas;
  /** Terrain: which grid, and the elevation its lowest sample stands at, in decimetres. */
  grid?: number;
  low?: number;
  /**
   * The nearest gauge with a whole year of daily rain in the newest year one within 25 km has, 2025 or else 2024, and how
   * many kilometres off it is.
   */
  gauge?: [index: number, km: number];
}
export interface Fleet {
  /** The landfills whose filings add up to a ledger. */
  sites: Site[];
  /** The landfills drawn by their ground and rain alone. */
  plain: Plain[];
  /**
   * A NOAA gauge and the one year of its daily rain that rain.bin.br holds, or, with `grid`, the grid cell that stands in
   * where no gauge within 25 km has a whole year: NOAA's nClimGrid-Daily (`at` is the cell's middle), or outside it NASA's
   * Daymet (`at` is the point asked for).
   */
  gauges: { id: string; name: string; at: [number, number]; year: number; grid?: "nclimgrid" | "daymet" }[];
  /** State outlines: rings of hundredths of a degree. */
  states: Record<string, number[][]>;
  /** Every other mapped place in the national inventory, in twentieths of a degree. */
  dots: number[];
}
/**
 * A landfill drawn by its ground and rain alone: one whose HH filings do not add up to a ledger, an LMOP landfill that
 * files nothing under subpart HH, or a landfill that only EPA's Disaster Debris Recovery Tool, a subpart TT filing or
 * a RCRA report lists. It carries only what its record says.
 */
export interface Plain {
  /**
   * EPA's facility number; L and the number of the LMOP landfill; D and the Disaster Debris Recovery Tool's object
   * number; T and the subpart TT facility number; or R and the RCRA handler number.
   */
  id: string;
  name: string;
  city: string;
  state: string;
  at: [lon: number, lat: number];
  /**
   * The record it comes from: an HH filing; EPA's Landfill Methane Outreach Program; EPA's Disaster Debris Recovery Tool,
   * which gathers the states' lists of landfills; a subpart TT filing, for an industrial waste landfill; or a RCRA
   * report, for a hazardous waste landfill.
   */
  from: "hh" | "lmop" | "ddrt" | "tt" | "rcra";
  /** What the landfill takes, where the Disaster Debris Recovery Tool, subpart TT or RCRA says. */
  kind?: "msw" | "cd" | "industrial" | "hazardous";
  /** Whether it still takes waste, where the record says. */
  open?: boolean;
  /** The landfill as traced on its photograph, where a landfill shows on its square, as for a landfill with a ledger. */
  foot?: string;
  /** Set where a look at the photograph found no landfill on its square: the record's point is likely off it. */
  unseen?: true;
  /** What the traced landfill holds above the ground around it, as for a landfill with a ledger. */
  measured?: Measured;
  /** What it gained between the two USGS lidar surveys of its square flown furthest apart (`gain`). */
  grew?: Grew;
  grid: number;
  low: number;
  gauge: [index: number, km: number];
}
/** One landfill's own file: its filings where they add up, and the ground and weather around it where there is a whole window of each. */
export type Place = Filed | Bare;
/** A landfill with a ledger: its filings, and its ground where there is a whole window. */
export interface Filed extends Omit<Site, "grid" | "low" | "gauge">, Drawn {}
/** A landfill drawn by its ground and rain alone. */
export interface Bare extends Omit<Plain, "grid" | "low" | "gauge">, Drawn {
  ground: NonNullable<Drawn["ground"]>;
}
/** Whether a landfill has a ledger for the twins that run on one. */
export const filed = (p: Place): p is Filed => !("from" in p);
/** Where a twin's year of rain comes from, as its source line says it. */
export const rainSource = (g: { grid?: "nclimgrid" | "daymet"; gauge: string }) =>
  g.grid === "daymet" ? "NASA Daymet, the 1 km cell over the landfill" : g.grid ? "NOAA nClimGrid-Daily, the 4.6 km cell over the landfill" : `NOAA gauge ${g.gauge}`;
interface Drawn {
  /** Set where src/aerial.ts has fetched a photograph and a finer surface of the same square. */
  aerial?: true;
  /** How many trees a laser survey found there, where one has. */
  trees?: number;
  /** Set where src/flights.ts has drawn the two lidar surveys of its `grew`, each alone, for the Lidar twin. */
  flights?: true;
  ground?: {
    /** Decimetres above sea level of the lowest sample, then 65 by 65 heights above it, packed. */
    low: number;
    z: string;
    gauge: string;
    km: number;
    /** Set where the rain is a grid's cell over the landfill, not a gauge: NOAA's nClimGrid-Daily, or NASA's Daymet. */
    grid?: "nclimgrid" | "daymet";
    /** The year of the rain, 2025 or 2024. */
    year: number;
    /** Daily rain through that year in tenths of a millimetre, packed: 365 days, or 366 in 2024. */
    rain: string;
  };
}
/**
 * One landfill on the map. `has` adds 1 for gas, 2 for a whole window of ground and rain, 4 for a ledger, and 8 for the
 * two lidar surveys of what it gained (`flights`); without the
 * ledger, `start` and `design` are 0 and `tons` is empty, and `open` is 1 only where the record says it takes waste.
 */
export type Row = [id: string, name: string, city: string, state: string, lon: number, lat: number, start: number, open: 0 | 1, design: number, has: number, tons: number[]];
export interface Atlas {
  sites: Row[];
  states: Record<string, number[][]>;
  dots: string;
}
/** One landfill measured by two USGS lidar surveys, on 10 m cells. */
export interface Flown {
  id: string;
  name: string;
  state: string;
  spans: [from: string, to: string][];
  surveys: string[];
  size: number;
  step: number;
  net_m3: number;
  rise_m3: number;
  fall_m3: number;
  low_mm: number;
  /** Millimetres above the lowest cell, before and after. -1 where a survey has no value. */
  mm: [number[], number[]];
}

/** The landfill the twins open on: a county's own, on hilly ground, with room left and gas still to collect. */
export const START = "1005488";
export const GRID = 65;
export const CELL = 25;
/** The same square as it is drawn: samples along a side of the finer ground, and metres across. */
export const FINE = 257;
export const ACROSS = (GRID - 1) * CELL;
/** Samples along a side of each lidar survey as it is drawn, 3 m apart. */
export const SURVEY = 331;
/** Longitude and latitude of the landfill in them. */
export const SURVEYED: [number, number] = [-68.7247, 44.9813];
/** That landfill, Juniper Ridge, as its filings number it. */
export const STUDIED = "1005253";
/** The two surveys in a landfill's .flights file (src/flights.ts), in decimetres above sea level, earlier first. */
export function surveysIn(raw: Uint8Array): [number[], number[]] {
  const all = unpack(raw);
  if (all.length !== 2 * FINE * FINE) throw Error(`expected ${2 * FINE * FINE} heights, got ${all.length}`);
  return [restore(all.slice(0, FINE * FINE), FINE), restore(all.slice(FINE * FINE), FINE)];
}

/** Whole numbers as zigzag varints. */
export function pack(values: number[]): Uint8Array {
  const out: number[] = [];
  for (const v of values) {
    let n = v < 0 ? -v * 2 - 1 : v * 2;
    while (n > 127) {
      out.push((n & 127) | 128);
      n = Math.floor(n / 128);
    }
    out.push(n);
  }
  return Uint8Array.from(out);
}
export function unpack(raw: Uint8Array): number[] {
  const out: number[] = [];
  let n = 0;
  let unit = 1;
  for (const byte of raw) {
    n += (byte & 127) * unit;
    if (byte & 128) unit *= 128;
    else {
      out.push(n % 2 ? -(n + 1) / 2 : n / 2);
      n = 0;
      unit = 1;
    }
  }
  return out;
}

/** A tree a laser found, in metres from the north-west corner of its square: how high it is, and how wide a circle its crown would fill. */
export interface Found {
  x: number;
  y: number;
  height: number;
  radius: number;
  /** Set where few pulses got past its top: an orchard's crowns do that, and so does a roof. The photograph tells which. */
  shut?: true;
}
/** Half metres, quarter metres and decimetres are as fine as a survey can tell. Trees go row by row, each as the step from the last, and a shut one's width is negative. */
export function packTrees(trees: Found[], across: number): Uint8Array {
  const side = across * 2;
  const rows = trees.map((t) => [Math.floor(t.y * 2) * side + Math.floor(t.x * 2), Math.round(t.height * 4), Math.round(t.radius * 10) * (t.shut ? -1 : 1)] as const).sort((a, b) => a[0] - b[0]);
  return pack(rows.flatMap(([at, high, wide], i) => [at - (rows[i - 1]?.[0] ?? 0), high - (rows[i - 1]?.[1] ?? 0), wide]));
}
/** How many trees a packed survey holds, as unpackTrees gives them. Each number ends at a byte below 128, so this
 * counts those bytes instead of unpacking them. */
export function treesIn(raw: Uint8Array) {
  let numbers = 0;
  for (let i = 0; i < raw.length; i++) if (raw[i]! < 128) numbers++;
  return Math.floor(numbers / 3);
}
export function unpackTrees(raw: Uint8Array, across: number): Found[] {
  const side = across * 2;
  const v = unpack(raw);
  const out: Found[] = [];
  let [at, high] = [0, 0];
  for (let i = 0; i + 2 < v.length; i += 3) {
    at += v[i]!;
    high += v[i + 1]!;
    out.push({ x: ((at % side) + 0.5) / 2, y: (Math.floor(at / side) + 0.5) / 2, height: high / 4, radius: Math.abs(v[i + 2]!) / 10, ...(v[i + 2]! < 0 && { shut: true as const }) });
  }
  return out;
}
/** Each height less what its left, upper and upper-left neighbours suggest. Smooth ground becomes small numbers. */
export const predict = (z: number[], width: number) =>
  z.map((v, i) => {
    const x = i % width;
    if (i < width) return x ? v - z[i - 1]! : v;
    if (!x) return v - z[i - width]!;
    return v - (z[i - 1]! + z[i - width]! - z[i - width - 1]!);
  });
export function restore(d: number[], width: number) {
  const z: number[] = [];
  for (let i = 0; i < d.length; i++) {
    const x = i % width;
    const guess = i < width ? (x ? z[i - 1]! : 0) : x ? z[i - 1]! + z[i - width]! - z[i - width - 1]! : z[i - width]!;
    z.push(guess + d[i]!);
  }
  return z;
}
/**
 * Where the storm twin's cell opens, in samples east and north of the middle: on the busiest drainage path within
 * reach, so that there is something to fix. Paths carrying more than 40 hectares are streams, and no cell goes there.
 *
 * Given the samples on the landfill's traced footprint (`on`, from footing), the cell opens on the landfill: on the
 * busiest such path among the spots within reach whose cell, `half` samples each way from its middle, lies at least
 * half on the footprint. Where no spot does, it opens where its cell covers most of the footprint.
 */
export function wettest(z: number[], below: number[], reach = 16, on?: Uint8Array, half = 4): { east: number; north: number } {
  const through = z.map(() => 1);
  for (const i of z.map((_, n) => n).sort((a, b) => z[b]! - z[a]!)) if (below[i]! >= 0) through[below[i]!]! += through[i]!;
  const middle = (GRID - 1) / 2;
  const stream = (n: number) => (n * CELL * CELL) / 10_000 > 40;
  if (on?.some((v) => v)) {
    if (on.length !== GRID * GRID) throw Error("A footprint covers the window's 65 by 65 samples.");
    if (reach + half > middle) throw Error("The cell would reach past the window.");
    const whole = (2 * half + 1) ** 2;
    let best: { n: number; cover: number; at: { east: number; north: number } } | undefined;
    let most: typeof best;
    for (let north = -reach; north <= reach; north++)
      for (let east = -reach; east <= reach; east++) {
        let cover = 0;
        for (let dy = -half; dy <= half; dy++)
          for (let dx = -half; dx <= half; dx++) cover += on[(middle - north + dy) * GRID + middle + east + dx]!;
        const n = through[(middle - north) * GRID + middle + east]!;
        const spot = { n, cover, at: { east, north } };
        if (!stream(n) && cover * 2 >= whole && (!best || n > best.n)) best = spot;
        if (!most || cover > most.cover || (cover === most.cover && !stream(n) && (stream(most.n) || n > most.n))) most = spot;
      }
    return (best ?? most)!.at;
  }
  let [best, at] = [0, { east: 0, north: 0 }];
  for (let north = -reach; north <= reach; north++)
    for (let east = -reach; east <= reach; east++) {
      const n = through[(middle - north) * GRID + middle + east]!;
      if (n > best && !stream(n)) [best, at] = [n, { east, north }];
    }
  return at;
}
/** Cells along a side of the grid a footprint is traced on, 50 m each. */
export const TRACED = 32;
/**
 * How much of a landfill's traced footprint each sample of its window touches, on a grid of `size` samples a side over
 * the 1.6 km square (the 25 m window, or the 6.25 m square with FINE). `foot` lists the 50 m cells marked on
 * its photograph as "row:cols;row:cols", rows 1 to 32 from the north edge and columns 1 to 32 from the west, with
 * ranges such as 3-9. A sample sits in the middle of one cell, on the edge between two or on the corner of four; this
 * is the share of those cells that are marked, so that the footprint's edge runs where it is one half.
 */
export function touching(foot: string, size = GRID): Float32Array {
  const marked = new Uint8Array(TRACED * TRACED);
  const cell = (s: string) => {
    const v = Number(s);
    if (!Number.isInteger(v) || v < 1 || v > TRACED) throw Error(`A footprint names cells 1 to ${TRACED}, not "${s}".`);
    return v - 1;
  };
  for (const part of foot.split(";")) {
    const [row, cols, ...extra] = part.split(":");
    if (cols === undefined || extra.length) throw Error(`A footprint's rows read "row:cols", not "${part}".`);
    const r = cell(row!);
    for (const span of cols.split(",")) {
      const [a, b = a, ...more] = span.split("-");
      if (more.length) throw Error(`A footprint's columns read "a-b", not "${span}".`);
      const [from, to] = [cell(a!), cell(b!)];
      if (to < from) throw Error(`A footprint's columns run west to east, not "${span}".`);
      for (let c = from; c <= to; c++) marked[r * TRACED + c] = 1;
    }
  }
  const per = (size - 1) / TRACED;
  // The cells a sample touches along one axis: its own where it sits inside one, both where it sits on an edge.
  const touched = (k: number) => (k % per ? [Math.floor(k / per)] : [k / per - 1, k / per].filter((c) => c >= 0 && c < TRACED));
  const share = new Float32Array(size * size);
  for (let j = 0; j < size; j++)
    for (let i = 0; i < size; i++) {
      let [all, hit] = [0, 0];
      for (const r of touched(j)) for (const c of touched(i)) [all, hit] = [all + 1, hit + marked[r * TRACED + c]!];
      share[j * size + i] = hit / all;
    }
  return share;
}
/** The samples of a landfill's window that lie on its traced footprint: those at least half of whose cells are marked. */
export const footing = (foot: string, size = GRID) => Uint8Array.from(touching(foot, size), (v) => (v >= 0.5 ? 1 : 0));

/**
 * The harmonic surface over the samples marked `on` in an n by n grid, held at `z` on every other sample, with the
 * grid's own edge free: Laplace's equation, solved by conjugate gradients from `guess` (else the mean of the samples
 * held around it). Answers the whole grid, `z` where it was held.
 */
export function harmonic(z: ArrayLike<number>, on: Uint8Array, n: number, guess?: ArrayLike<number>): Float64Array {
  const id = new Int32Array(n * n).fill(-1);
  const at: number[] = [];
  for (let k = 0; k < n * n; k++) if (on[k]) id[k] = at.push(k) - 1;
  const count = at.length;
  const out = Float64Array.from({ length: n * n }, (_, k) => z[k]!);
  if (!count) return out;
  // Each unknown's row: its neighbours on the grid, the ones held moved to the right side.
  const degree = new Float64Array(count);
  const next = new Int32Array(count * 4).fill(-1);
  const b = new Float64Array(count);
  let [ring, rings] = [0, 0];
  for (let u = 0; u < count; u++) {
    const k = at[u]!;
    const [i, j] = [k % n, Math.floor(k / n)];
    let m = 0;
    for (const [di, dj] of [[1, 0], [-1, 0], [0, 1], [0, -1]] as const) {
      const [x, y] = [i + di, j + dj];
      if (x < 0 || y < 0 || x >= n || y >= n) continue;
      degree[u]!++;
      const o = y * n + x;
      if (on[o]) next[u * 4 + m++] = id[o]!;
      else ((b[u]! += z[o]!), (ring += z[o]!), rings++);
    }
  }
  if (!rings) throw Error("Nothing holds the surface: every sample is marked.");
  const x = guess ? Float64Array.from(at, (k) => guess[k]!) : new Float64Array(count).fill(ring / rings);
  const times = (v: Float64Array, to: Float64Array) => {
    for (let u = 0; u < count; u++) {
      let sum = degree[u]! * v[u]!;
      for (let m = u * 4; m < u * 4 + 4; m++) {
        const w = next[m]!;
        if (w < 0) break;
        sum -= v[w]!;
      }
      to[u] = sum;
    }
  };
  const r = new Float64Array(count);
  const q = new Float64Array(count);
  times(x, q);
  let rr = 0;
  for (let u = 0; u < count; u++) ((r[u] = b[u]! - q[u]!), (rr += r[u]! * r[u]!));
  const d = Float64Array.from(r);
  // Done when the residual is a hundred-thousandth of a metre on average: the base is then right to about a centimetre.
  for (let step = 0; rr / count > 1e-10; step++) {
    if (step > 8 * n) throw Error("The surface did not settle.");
    times(d, q);
    let dq = 0;
    for (let u = 0; u < count; u++) dq += d[u]! * q[u]!;
    const alpha = rr / dq;
    let fresh = 0;
    for (let u = 0; u < count; u++) {
      x[u]! += alpha * d[u]!;
      r[u]! -= alpha * q[u]!;
      fresh += r[u]! * r[u]!;
    }
    const beta = fresh / rr;
    rr = fresh;
    for (let u = 0; u < count; u++) d[u] = r[u]! + beta * d[u]!;
  }
  for (let u = 0; u < count; u++) out[at[u]!] = x[u]!;
  return out;
}
/** What a traced landfill holds above the ground around it, on its square of the ground every 6.25 m. */
export interface Measured {
  /** The footprint's area on the square, in m². */
  area: number;
  /** m³ above the base, and below it where the ground is dug out. */
  above: number;
  below: number;
  /** The highest point above the base, in metres. */
  top: number;
  /**
   * Set where the footprint runs to the square's edge, or where the look at its photograph saw the landfill run past it
   * (src/footprints.json): part of the landfill lies beyond the square, and is not counted.
   */
  edge?: true;
  /**
   * The USGS lidar surveys the footprint's ground comes from (src/surveyed.ts), the one that gave most of it first: its
   * name in the 3DEP catalog, the first and last days it flew, and the share of the footprint it gave. Absent where 2 %
   * of the footprint or more is 3DEP's seamless ground.
   */
  lidar?: { survey: string; flown: [string, string]; share: number }[];
}
/** What a traced landfill gained between two USGS lidar surveys of its square (src/surveyed.json). */
export interface Grew extends Gain {
  /** The two surveys, earlier first, and the first and last days each flew. */
  from: string;
  to: string;
  flown: [[string, string], [string, string]];
  /**
   * Tonnes filed between the two flights, at the least and the most their days allow: from the last day of the first
   * to the first of the second, and from its first to the second's last. Only where the filings cover both.
   */
  tonnes?: [number, number];
}
/**
 * The base under a traced landfill is the smoothest surface through the ground just outside it: Laplace's equation over
 * the footprint, each sample outside held at its height and the square's own edge left free. What stands above the base
 * is the landfill above the ground around it. Waste below that ground, as in a dug and lined cell, does not show. `z`
 * is the square's ground in metres, FINE samples a side from the north-west corner.
 */
export function measure(z: ArrayLike<number>, foot: string): Measured | undefined {
  const n = FINE;
  const on = footing(foot, n);
  let count = 0;
  for (let k = 0; k < n * n; k++) count += on[k]!;
  if (!count || count === n * n) return undefined;
  // First on every fourth sample, the 25 m window's own, then on all of them from there: the coarse answer has the
  // base's broad shape already, so the fine one only has the detail near the edge left to find.
  const c = (n - 1) / 4 + 1;
  const thin = Uint8Array.from({ length: c * c }, (_, k) => on[(Math.floor(k / c) * n + (k % c)) * 4]!);
  // Where every fourth sample is marked, nothing holds the coarse surface, and the fine one starts from the ring's mean.
  if (thin.every(Boolean)) return finish(z, on, count, harmonic(z, on, n));
  const coarse = harmonic(Float64Array.from({ length: c * c }, (_, k) => z[(Math.floor(k / c) * n + (k % c)) * 4]!), thin, c);
  const guess = new Float64Array(n * n);
  for (let j = 0; j < n; j++)
    for (let i = 0; i < n; i++) {
      const [x, y] = [Math.min(Math.floor(i / 4), c - 2), Math.min(Math.floor(j / 4), c - 2)];
      const [fx, fy] = [i / 4 - x, j / 4 - y];
      const g = (a: number, b: number) => coarse[(y + b) * c + x + a]!;
      guess[j * n + i] = (g(0, 0) * (1 - fx) + g(1, 0) * fx) * (1 - fy) + (g(0, 1) * (1 - fx) + g(1, 1) * fx) * fy;
    }
  return finish(z, on, count, harmonic(z, on, n, guess));
}
function finish(z: ArrayLike<number>, on: Uint8Array, count: number, base: Float64Array): Measured {
  const n = FINE;
  const cell = (ACROSS / (n - 1)) ** 2;
  let [above, below, top] = [0, 0, -Infinity];
  for (let k = 0; k < n * n; k++) {
    if (!on[k]) continue;
    const h = z[k]! - base[k]!;
    if (h > 0) above += h;
    else below -= h;
    top = Math.max(top, h);
  }
  let edge = false;
  for (let k = 0; k < n && !edge; k++) edge = !!(on[k] || on[(n - 1) * n + k] || on[k * n] || on[k * n + n - 1]);
  return { area: Math.round(count * cell), above: Math.round(above * cell), below: Math.round(below * cell), top: Math.round(top * 10) / 10, ...(edge && { edge: true as const }) };
}
/** What a traced landfill gained on its square between two USGS lidar surveys (`gain`). */
export interface Gain {
  /** m³ more on the footprint in the later survey than in the earlier, and the parts of that which rose and fell. */
  gained: number;
  rise: number;
  fall: number;
  /**
   * Millimetres the later survey stands above the earlier on the ground around the footprint, as the plane fitted there
   * gives it under the footprint, and how far that ground departs from the plane (root mean square).
   */
  bias: number;
  rms: number;
  /** How many samples of that ground the plane was fitted to. */
  ring: number;
}
/** The ground the two surveys are levelled on: 8 to 32 samples (50 to 200 m) outside the footprint. */
export const RING = [8, 32] as const;
/**
 * How far each sample of an n by n grid lies from the nearest one marked `on`, in samples: 0 on it, a step of 1 along a
 * row or column and √2 across a diagonal (two passes, from the north-west and back from the south-east).
 */
export function apart(on: Uint8Array, n: number): Float32Array {
  const d = Float32Array.from(on, (v) => (v ? 0 : Infinity));
  const S = Math.SQRT2;
  const step = (k: number, i: number, j: number, di: number, dj: number, w: number) => {
    const [x, y] = [i + di, j + dj];
    if (x >= 0 && x < n && y >= 0 && y < n) d[k] = Math.min(d[k]!, d[y * n + x]! + w);
  };
  for (let j = 0; j < n; j++)
    for (let i = 0; i < n; i++) {
      const k = j * n + i;
      step(k, i, j, -1, 0, 1), step(k, i, j, 0, -1, 1), step(k, i, j, -1, -1, S), step(k, i, j, 1, -1, S);
    }
  for (let j = n - 1; j >= 0; j--)
    for (let i = n - 1; i >= 0; i--) {
      const k = j * n + i;
      step(k, i, j, 1, 0, 1), step(k, i, j, 0, 1, 1), step(k, i, j, 1, 1, S), step(k, i, j, -1, 1, S);
    }
  return d;
}
/**
 * The change on a traced landfill between two surveys of its 6.25 m square, `a` the earlier and `b` the later, each FINE
 * samples a side from the north-west corner in metres, NaN where a survey has no height. Two surveys disagree by a few
 * centimetres even where nothing moved, and the disagreement can tilt across a square, so the plane that best fits the
 * change on the ground 50 to 200 m outside the footprint is taken off it first. Changes there more than half a metre from
 * their median are left out of that fit: a pond filled, a pile moved, a road built. Undefined where either survey misses
 * more than 2 % of the footprint, or fewer than 500 samples of the ground around it have both.
 */
export function gain(a: ArrayLike<number>, b: ArrayLike<number>, foot: string): Gain | undefined {
  const l = levelling(a, b, foot);
  if (!l) return undefined;
  const { on, both, change, kept, valid, plane } = l;
  const n = FINE;
  let squares = 0;
  for (const k of kept) squares += (change(k) - plane(k)) ** 2;
  const cell = (ACROSS / (n - 1)) ** 2;
  let [rise, fall, level] = [0, 0, 0];
  for (let k = 0; k < n * n; k++) {
    if (!on[k] || !both(k)) continue;
    const h = change(k) - plane(k);
    if (h > 0) rise += h;
    else fall -= h;
    level += plane(k);
  }
  return {
    gained: Math.round((rise - fall) * cell) || 0,
    rise: Math.round(rise * cell),
    fall: Math.round(fall * cell),
    bias: Math.round((level / valid) * 1000),
    rms: Math.round(Math.sqrt(squares / kept.length) * 1000),
    ring: kept.length,
  };
}
/**
 * The plane `gain` takes off the change from `a` to `b`, in metres at each sample, with what it was found from: the
 * footprint, which samples both surveys have, the change, the samples of the ground around it fitted, and how many of
 * the footprint's samples both have. Undefined where `gain` is.
 */
export function levelling(a: ArrayLike<number>, b: ArrayLike<number>, foot: string) {
  const n = FINE;
  const on = footing(foot, n);
  const far = apart(on, n);
  const both = (k: number) => Number.isFinite(a[k]!) && Number.isFinite(b[k]!);
  const around: number[] = [];
  let [count, valid] = [0, 0];
  for (let k = 0; k < n * n; k++) {
    if (on[k]) [count, valid] = [count + 1, valid + (both(k) ? 1 : 0)];
    else if (far[k]! >= RING[0] && far[k]! <= RING[1] && both(k)) around.push(k);
  }
  if (!count || valid < 0.98 * count) return undefined;
  const change = (k: number) => b[k]! - a[k]!;
  const sorted = around.map(change).sort((p, q) => p - q);
  const middle = sorted[sorted.length >> 1]!;
  const kept = around.filter((k) => Math.abs(change(k) - middle) <= 0.5);
  if (kept.length < 500) return undefined;
  // Least squares for change ≈ p + q·x + r·y, x and y the sample's place from the middle of the square in squares across.
  const at = (k: number) => [(k % n) / (n - 1) - 0.5, Math.floor(k / n) / (n - 1) - 0.5] as const;
  const m = [0, 0, 0, 0, 0, 0, 0, 0, 0];
  const v = [0, 0, 0];
  for (const k of kept) {
    const [x, y] = at(k);
    const row = [1, x, y];
    for (let i = 0; i < 3; i++) {
      v[i]! += row[i]! * change(k);
      for (let j = 0; j < 3; j++) m[i * 3 + j]! += row[i]! * row[j]!;
    }
  }
  const [p, q, r] = solve3(m, v);
  const plane = (k: number) => {
    const [x, y] = at(k);
    return p + q * x + r * y;
  };
  return { on, both, change, kept, valid, plane };
}
/**
 * Heights in metres as whole decimetres, NaN kept, each the nearest but for the fewest needed to keep the total over the
 * samples `keep` marks within half a decimetre of the heights' own: those that stood nearest a half go the other way,
 * ties in a scattered order. Rounding each alone drifts where a survey gives many samples one height, as over water it
 * flattened: 1,125 samples at 1.0437 m all lose 4.4 cm.
 */
export function decimetres(z: ArrayLike<number>, keep: (k: number) => boolean): number[] {
  const out = Array.from(z, (v) => Math.round(v * 10));
  const marked: number[] = [];
  let drift = 0;
  for (let k = 0; k < out.length; k++)
    if (keep(k)) {
      marked.push(k);
      drift += z[k]! * 10 - out[k]!;
    }
  const turns = Math.round(drift);
  if (!turns) return out;
  const left = (k: number) => z[k]! * 10 - out[k]!;
  const scatter = (k: number) => Math.imul(k + 1, 0x9e3779b1) >>> 0;
  const order = marked.filter((k) => Math.sign(left(k)) === Math.sign(turns)).sort((p, q) => Math.abs(left(q)) - Math.abs(left(p)) || scatter(p) - scatter(q));
  for (const k of order.slice(0, Math.abs(turns))) out[k]! += Math.sign(turns);
  return out;
}
/**
 * m³ more on the footprint in `after` than in `before`, two surveys of the 6.25 m square in decimetres as a .flights
 * holds them, and how far that may stand from `gain` on the surveys they were kept from: `decimetres` keeps each
 * survey's total over the samples both have within half a decimetre, a sample only one has takes the other's height and
 * so adds nothing, and the two totals are rounded to the cubic metre, so 0.1 m over one 6.25 m sample and two halves:
 * 4.9 m³ at most, allowed as 5.
 */
export function onFootprint(before: ArrayLike<number>, after: ArrayLike<number>, foot: string) {
  const on = footing(foot, FINE);
  const cell = (ACROSS / (FINE - 1)) ** 2;
  let dm = 0;
  for (let k = 0; k < FINE * FINE; k++) if (on[k]) dm += after[k]! - before[k]!;
  return { gained: Math.round((dm / 10) * cell), within: Math.ceil(0.1 * cell + 1) };
}
/**
 * One surface from several surveys of the same samples, newest first, NaN where a survey has no height: the first where it
 * has one, then each next where none before it has, raised or lowered by the median of how far it stands from what is
 * there already where both have a height (if 500 samples or more do), so that no step shows where one ends. `under`
 * fills what none of them has. Answers the surface, how much of it each layer gave (`under`'s last), and which layer
 * gave each sample.
 */
export function layered(surveys: ArrayLike<number>[], under: ArrayLike<number>): { z: Float64Array; share: number[]; which: Uint8Array } {
  const n = under.length;
  const z = new Float64Array(n).fill(NaN);
  const which = new Uint8Array(n);
  const given: number[] = [];
  for (const [layer, s] of [...surveys, under].entries()) {
    const off: number[] = [];
    for (let k = 0; k < n; k++) if (Number.isFinite(z[k]!) && Number.isFinite(s[k]!)) off.push(s[k]! - z[k]!);
    off.sort((a, b) => a - b);
    const shift = off.length >= 500 ? off[off.length >> 1]! : 0;
    let count = 0;
    for (let k = 0; k < n; k++)
      if (!Number.isFinite(z[k]!) && Number.isFinite(s[k]!)) {
        z[k] = s[k]! - shift;
        which[k] = layer;
        count++;
      }
    given.push(count / n);
  }
  if (!z.every(Number.isFinite)) throw Error("No layer has a height for every sample.");
  return { z, share: given, which };
}
/**
 * One survey `s` laid over `z` on the samples marked `inside`, where it has a height, raised or lowered by the median of
 * how far `z` stands from it on the samples marked `level` (if 500 or more have both; otherwise not moved), so that it
 * meets `z` without a step on ground that did not change. Marks the samples it gave as `layer` in `which`. Answers the
 * shift, in metres.
 */
export function overlay(z: Float64Array, which: Uint8Array, s: ArrayLike<number>, layer: number, inside: ArrayLike<number>, level: ArrayLike<number>) {
  const off: number[] = [];
  for (let k = 0; k < z.length; k++) if (level[k] && Number.isFinite(s[k]!) && Number.isFinite(z[k]!)) off.push(z[k]! - s[k]!);
  off.sort((a, b) => a - b);
  const shift = off.length >= 500 ? off[off.length >> 1]! : 0;
  for (let k = 0; k < z.length; k++)
    if (inside[k] && Number.isFinite(s[k]!)) {
      z[k] = s[k]! + shift;
      which[k] = layer;
    }
  return shift;
}
/**
 * A short fingerprint of a footprint's rows (cyrb53, 53 bits), which src/surveyed.json keeps with each traced square so
 * that the extract can tell a survey computed on another footprint than src/footprints.json now holds.
 */
export function traceHash(rows: string) {
  let [h1, h2] = [0xdeadbeef, 0x41c6ce57];
  for (let i = 0; i < rows.length; i++) {
    const c = rows.charCodeAt(i);
    h1 = Math.imul(h1 ^ c, 2654435761);
    h2 = Math.imul(h2 ^ c, 1597334677);
  }
  h1 = Math.imul(h1 ^ (h1 >>> 16), 2246822507) ^ Math.imul(h2 ^ (h2 >>> 13), 3266489909);
  h2 = Math.imul(h2 ^ (h2 >>> 16), 2246822507) ^ Math.imul(h1 ^ (h1 >>> 13), 3266489909);
  return (4294967296 * (2097151 & h2) + (h1 >>> 0)).toString(16).padStart(14, "0");
}
/** A whole day as a year and the share of it gone (2019-07-02 is 2019 + 182/365); a day given by its year or month alone gives none. */
export function when(day: string): number | undefined {
  const m = /^(\d{4})-(\d\d)-(\d\d)$/.exec(day);
  if (!m) return undefined;
  const y = Number(m[1]);
  const [from, to] = [Date.UTC(y, 0, 1), Date.UTC(y + 1, 0, 1)];
  return y + (Date.UTC(y, Number(m[2]) - 1, Number(m[3])) - from) / (to - from);
}
/** Tonnes a ledger that starts in `start` files from moment `a` to moment `b`, each year's tonnes spread evenly through it. */
export function filedBetween(start: number, tons: readonly number[], a: number, b: number) {
  let t = 0;
  for (let i = 0; i < tons.length; i++) t += tons[i]! * Math.max(0, Math.min(b, start + i + 1) - Math.max(a, start + i));
  return Math.round(t);
}
/**
 * What a traced landfill gained, from the pairs of surveys over it (src/surveyed.json, earlier survey first), with
 * `flown` giving each survey's first and last days: the two flown furthest apart by year, and of two as far apart the
 * later. Only a pair whose two surveys both give their days counts: the catalog lists a few rasters with none, and
 * such a pair can be neither ordered nor dated. For a landfill with a ledger, the pairs whose four days are known and lie within its filings come first, and
 * with one of them the tonnes filed between its flights: at the least, from the last day of the first to the first day
 * of the second; at the most, from the first day of the first to the last day of the second.
 */
export function grewFrom(
  pairs: readonly ({ from: string; to: string } & Gain)[],
  flown: (survey: string) => [string, string],
  ledger?: { start: number; tons: readonly number[] },
): Grew | undefined {
  const year = (day: string) => Number(day.slice(0, 4));
  const known = (p: (typeof pairs)[number]) => [...flown(p.from), ...flown(p.to)].every((d) => /^\d{4}/.test(d));
  pairs = pairs.filter(known);
  if (!pairs.length) return undefined;
  const apart = (p: (typeof pairs)[number]) => year(flown(p.to)[1]) - year(flown(p.from)[1]);
  const furthest = (ps: readonly (typeof pairs)[number][]) =>
    ps.reduce((a, b) => (apart(b) > apart(a) || (apart(b) === apart(a) && flown(b.to)[1] > flown(a.to)[1]) ? b : a));
  const days = (p: (typeof pairs)[number]) => [...flown(p.from), ...flown(p.to)].map(when);
  const inside = ledger
    ? pairs.filter((p) => {
        const d = days(p);
        return d.every((v) => v !== undefined) && d[0]! >= ledger.start && d[3]! <= ledger.start + ledger.tons.length;
      })
    : [];
  const p = furthest(inside.length ? inside : pairs);
  const [f, g] = [flown(p.from), flown(p.to)];
  const d = days(p);
  const tonnes = ledger && inside.includes(p) ? ([filedBetween(ledger.start, ledger.tons, d[1]!, d[2]!), filedBetween(ledger.start, ledger.tons, d[0]!, d[3]!)] as [number, number]) : undefined;
  return { ...p, flown: [f, g], ...(tonnes && { tonnes }) };
}
/** Three equations in three unknowns, by Cramer's rule: `m` row by row. */
function solve3(m: number[], v: number[]): [number, number, number] {
  const det = (c: number[]) => c[0]! * (c[4]! * c[8]! - c[5]! * c[7]!) - c[1]! * (c[3]! * c[8]! - c[5]! * c[6]!) + c[2]! * (c[3]! * c[7]! - c[4]! * c[6]!);
  const d = det(m);
  const swap = (i: number) => m.map((x, k) => (k % 3 === i ? v[Math.floor(k / 3)]! : x));
  return [det(swap(0)) / d, det(swap(1)) / d, det(swap(2)) / d];
}
export const bytes = (text: string) => Uint8Array.from(atob(text), (c) => c.charCodeAt(0));
