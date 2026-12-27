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
 */
export function wettest(z: number[], below: number[], reach = 16): { east: number; north: number } {
  const through = z.map(() => 1);
  for (const i of z.map((_, n) => n).sort((a, b) => z[b]! - z[a]!)) if (below[i]! >= 0) through[below[i]!]! += through[i]!;
  const middle = (GRID - 1) / 2;
  let [best, at] = [0, { east: 0, north: 0 }];
  for (let north = -reach; north <= reach; north++)
    for (let east = -reach; east <= reach; east++) {
      const n = through[(middle - north) * GRID + middle + east]!;
      if (n > best && (n * CELL * CELL) / 10_000 <= 40) [best, at] = [n, { east, north }];
    }
  return at;
}
export const bytes = (text: string) => Uint8Array.from(atob(text), (c) => c.charCodeAt(0));
