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
 * One landfill on the map. `has` adds 1 for gas, 2 for a whole window of ground and rain, and 4 for a ledger; without the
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
 * How much of a landfill's traced footprint each sample of its window touches. `foot` lists the 50 m cells marked on
 * its photograph as "row:cols;row:cols", rows 1 to 32 from the north edge and columns 1 to 32 from the west, with
 * ranges such as 3-9. A sample sits in the middle of one cell, on the edge between two or on the corner of four; this
 * is the share of those cells that are marked, so that the footprint's edge runs where it is one half.
 */
export function touching(foot: string): Float32Array {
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
  const per = (GRID - 1) / TRACED;
  // The cells a sample touches along one axis: its own where it sits inside one, both where it sits on an edge.
  const touched = (k: number) => (k % per ? [Math.floor(k / per)] : [k / per - 1, k / per].filter((c) => c >= 0 && c < TRACED));
  const share = new Float32Array(GRID * GRID);
  for (let j = 0; j < GRID; j++)
    for (let i = 0; i < GRID; i++) {
      let [all, hit] = [0, 0];
      for (const r of touched(j)) for (const c of touched(i)) [all, hit] = [all + 1, hit + marked[r * TRACED + c]!];
      share[j * GRID + i] = hit / all;
    }
  return share;
}
/** The samples of a landfill's window that lie on its traced footprint: those at least half of whose cells are marked. */
export const footing = (foot: string) => Uint8Array.from(touching(foot), (v) => (v >= 0.5 ? 1 : 0));
export const bytes = (text: string) => Uint8Array.from(atob(text), (c) => c.charCodeAt(0));
