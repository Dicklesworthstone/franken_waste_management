/**
 * The trees a laser survey found. The US Geological Survey publishes every point of its surveys (3DEP, public domain) as
 * an octree of small files, so a square mile can be read without the state it lies in.
 *
 * The first thing a pulse meets in a wood is the canopy, and some of what is left of it reaches the ground. The height
 * of one above the other is the height of the trees, and each treetop is a peak in it.
 */
import { createLazPerf } from "laz-perf";
import type { Found } from "./twin";

type Spot = readonly [x: number, y: number];
/** Three corners of a square, in web Mercator: north-west, north-east and south-west. */
export type Corners = readonly [nw: Spot, ne: Spot, sw: Spot];

const EARTH = 6378137;
const rad = Math.PI / 180;
export const mercator = (lon: number, lat: number): Spot => [EARTH * lon * rad, EARTH * Math.log(Math.tan(Math.PI / 4 + (lat * rad) / 2))];
/** UTM on GRS80 to longitude and latitude, by Krüger's series, which is good to a millimetre here. */
export function lonLat(east: number, north: number, zone: number): Spot {
  const f = 1 / 298.257222101;
  const n = f / (2 - f);
  const a = (0.9996 * EARTH * (1 + n ** 2 / 4 + n ** 4 / 64)) / (1 + n);
  const [xi, eta] = [north / a, (east - 500_000) / a];
  const back = [n / 2 - (2 / 3) * n ** 2 + (37 / 96) * n ** 3, n ** 2 / 48 + n ** 3 / 15, (17 / 480) * n ** 3];
  const sphere = [2 * n - (2 / 3) * n ** 2 - 2 * n ** 3, (7 / 3) * n ** 2 - (8 / 5) * n ** 3, (56 / 15) * n ** 3];
  let [p, q] = [xi, eta];
  back.forEach((b, i) => {
    const k = 2 * (i + 1);
    p -= b * Math.sin(k * xi) * Math.cosh(k * eta);
    q -= b * Math.cos(k * xi) * Math.sinh(k * eta);
  });
  const chi = Math.asin(Math.sin(p) / Math.cosh(q));
  const lat = sphere.reduce((sum, d, i) => sum + d * Math.sin(2 * (i + 1) * chi), chi);
  return [zone * 6 - 183 + Math.atan2(Math.sinh(q), Math.cos(p)) / rad, lat / rad];
}

/* ════════════════════════ From points to heights ════════════════════════ */

/** What a survey calls ground, and the two kinds of noise. */
const GROUND = 2;
const NOISE = new Set([7, 18]);

/** The canopy over a square `across` metres wide, as points come in, on a grid of `step` metres from its north-west corner. */
export function sheet(across: number, step: number) {
  const side = Math.round(across / step);
  const top = new Float32Array(side * side).fill(NaN);
  const coarse = Math.round(across / 2);
  const sum = new Float64Array(coarse * coarse);
  const hits = new Uint32Array(coarse * coarse);
  /** The pulses that fell on each square, and those that met more than one thing on the way down. */
  const pulses = new Uint16Array(side * side);
  const split = new Uint16Array(side * side);
  return {
    side,
    pulses,
    split,
    /** A point, metres east and south of the corner: its height above the sea, which return of how many, and its kind. */
    add(x: number, y: number, z: number, turn: number, of: number, kind: number) {
      if (x < 0 || y < 0 || x >= across || y >= across || NOISE.has(kind)) return;
      const at = Math.min(coarse - 1, Math.floor(y / 2)) * coarse + Math.min(coarse - 1, Math.floor(x / 2));
      if (kind === GROUND) {
        sum[at]! += z;
        hits[at]!++;
      }
      if (turn !== 1) return;
      const own = Math.min(side - 1, Math.floor(y / step)) * side + Math.min(side - 1, Math.floor(x / step));
      pulses[own]!++;
      if (of > 1) split[own]!++;
      if (!(top[own]! >= z)) top[own] = z;
    },
    /** Pulses to a square metre. */
    density: () => pulses.reduce((a, b) => a + b, 0) / across ** 2,
    /** How high whatever stands there reaches above the ground. */
    heights(): Float32Array {
      // Under dense crowns some squares have no ground of their own: they take their neighbours', ring by ring.
      const ground = Float32Array.from(sum, (v, i) => (hits[i] ? v / hits[i]! : NaN));
      for (let left = 1; left; ) {
        left = 0;
        let filled = 0;
        const was = ground.slice();
        for (let j = 0; j < coarse; j++)
          for (let i = 0; i < coarse; i++) {
            if (!Number.isNaN(was[j * coarse + i]!)) continue;
            const near = around(was, coarse, i, j);
            if (near.length) {
              ground[j * coarse + i] = near.reduce((a, b) => a + b, 0) / near.length;
              filled++;
            } else left++;
          }
        if (left && !filled) throw Error("The survey has no ground here");
      }
      const floor = (i: number, j: number) => {
        const [x, y] = [i, j].map((v) => Math.min(coarse - 1, Math.max(0, ((v + 0.5) * step) / 2 - 0.5))) as [number, number];
        const [a, b] = [Math.min(coarse - 2, Math.floor(x)), Math.min(coarse - 2, Math.floor(y))];
        const [s, t] = [x - a, y - b];
        const at = (u: number, v: number) => ground[(b + v) * coarse + a + u]!;
        return (at(0, 0) * (1 - s) + at(1, 0) * s) * (1 - t) + (at(0, 1) * (1 - s) + at(1, 1) * s) * t;
      };
      const rough = new Float32Array(side * side);
      for (let j = 0; j < side; j++) for (let i = 0; i < side; i++) rough[j * side + i] = Math.max(0, top[j * side + i]! - floor(i, j));
      // Where no pulse fell, or one slipped down between the leaves, the canopy is as high as it is around it.
      const z = rough.slice();
      for (let j = 0; j < side; j++)
        for (let i = 0; i < side; i++) {
          const own = rough[j * side + i]!;
          const middle = middling(rough, side, i, j);
          if (Number.isNaN(own) || middle - own > 3) z[j * side + i] = middle;
        }
      return z;
    },
  };
}
export type Sheet = ReturnType<typeof sheet>;
const nine = new Float32Array(9);
/** The middle one of the same values, or 0 where there are none. */
function middling(of: Float32Array, side: number, i: number, j: number): number {
  let n = 0;
  for (let v = Math.max(0, j - 1); v <= Math.min(side - 1, j + 1); v++)
    for (let u = Math.max(0, i - 1); u <= Math.min(side - 1, i + 1); u++) {
      const own = of[v * side + u]!;
      if (Number.isNaN(own)) continue;
      let k = n++;
      for (; k && nine[k - 1]! > own; k--) nine[k] = nine[k - 1]!;
      nine[k] = own;
    }
  return n ? nine[n >> 1]! : 0;
}
/** What the eight squares round one hold, and the square itself, without those that hold nothing. */
function around(of: Float32Array, side: number, i: number, j: number): number[] {
  const near: number[] = [];
  for (let v = Math.max(0, j - 1); v <= Math.min(side - 1, j + 1); v++)
    for (let u = Math.max(0, i - 1); u <= Math.min(side - 1, i + 1); u++) if (!Number.isNaN(of[v * side + u]!)) near.push(of[v * side + u]!);
  return near;
}

/* ════════════════════════ From heights to trees ════════════════════════ */

/**
 * How wide a crown is on a tree of a given height, both in metres: Kini and Popescu's fit to mixed pines and hardwoods
 * (TreeVaW, 2004), which the US Forest Service's FUSION also finds treetops with (its manual, "CanopyMaxima"). A treetop
 * is the highest point within a crown's width.
 */
export const crownWidth = (height: number) => 2.51503 + 0.00901 * height ** 2;
/** Metres. Lower than this it may be brush, a fence or a truck. */
const LEAST = 3;
/** Metres. A peak with less canopy round it than a circle of this radius is a branch of the tree beside it. */
const BRANCH = 1;
/** Smoothing takes little off a crown. It takes more than this share off a wire or a mast, which has nothing beside it. */
const THIN = 0.3;
/**
 * Of the pulses that fall on a tree, at least this share meet something under what they met first. At two landfills in
 * Texas, 98 in 100 or more of the peaks that are dark in the photograph do. A roof splits only those that meet its edge.
 * So does a citrus or avocado tree, whose leaves are as close as shingles: what splits fewer is kept, and marked.
 */
const OPEN = 0.35;

/** Each tree under a sheet: its top, and a circle as large as the ground its crown covers. */
export const treetops = (s: Sheet, across: number): Found[] => peaks(s, across).map(({ open, ...t }) => (open < OPEN ? { ...t, shut: true } : t));
/** Everything with the shape of a tree, and the share of the pulses that fell on it which met something further down. */
export function peaks(s: Sheet, across: number): (Found & { open: number })[] {
  const { side } = s;
  const step = across / side;
  const raw = s.heights();
  // Smoothed over a metre, so that a branch doesn't pass for a tree.
  const weights = step < 0.75 ? [0.06, 0.24, 0.4, 0.24, 0.06] : [0, 0.2, 0.6, 0.2, 0];
  let z = raw;
  for (const [dx, dy] of [[1, 0], [0, 1]] as const) {
    const was = z;
    z = new Float32Array(side * side);
    for (let j = 0; j < side; j++)
      for (let i = 0; i < side; i++) {
        let sum = 0;
        for (let k = -2; k <= 2; k++) sum += weights[k + 2]! * was[Math.min(side - 1, Math.max(0, j + k * dy)) * side + Math.min(side - 1, Math.max(0, i + k * dx))]!;
        z[j * side + i] = sum;
      }
  }
  const isTop = (i: number, j: number) => {
    const high = z[j * side + i]!;
    const reach = crownWidth(high) / 2 / step;
    const r = Math.ceil(reach);
    for (let v = -r; v <= r; v++)
      for (let u = -r; u <= r; u++) {
        const [a, b] = [i + u, j + v];
        if ((!u && !v) || u * u + v * v > reach * reach || a < 0 || b < 0 || a >= side || b >= side) continue;
        const other = z[b * side + a]!;
        // Of two that are level, the first one counts.
        if (other > high || (other === high && (v < 0 || (v === 0 && u < 0)))) return false;
      }
    return true;
  };
  const tops: { i: number; j: number; high: number; wide: number; cells: number; met: number; split: number }[] = [];
  for (let j = 0; j < side; j++) for (let i = 0; i < side; i++) if (z[j * side + i]! >= LEAST && isTop(i, j)) tops.push({ i, j, high: z[j * side + i]!, wide: crownWidth(z[j * side + i]!) ** 2, cells: 0, met: 0, split: 0 });

  // A piece of canopy belongs to the nearest treetop, counting in crowns of that height, so a tall tree reaches further
  // than a short one beside it. What is under half as high as a treetop is not part of its crown.
  const bin = Math.ceil(8 / step);
  const bins = Math.ceil(side / bin);
  const sorted: (typeof tops)[] = Array.from({ length: bins * bins }, () => []);
  for (const t of tops) sorted[Math.floor(t.j / bin) * bins + Math.floor(t.i / bin)]!.push(t);
  const bare = (i: number, j: number) => i >= 0 && j >= 0 && i < side && j < side && raw[j * side + i]! < LEAST / 2;
  // The smoothing spread the edges of the crowns, so their width is taken from the canopy as it was. One pulse is enough
  // to call a square canopy, so on the rim, where a crown covers half of a square on average, a square counts for half.
  for (let j = 0; j < side; j++)
    for (let i = 0; i < side; i++) {
      const high = raw[j * side + i]!;
      if (high < LEAST / 2) continue;
      let best: (typeof tops)[number] | undefined;
      let least = Infinity;
      const [a, b] = [Math.floor(i / bin), Math.floor(j / bin)];
      for (let v = Math.max(0, b - 1); v <= Math.min(bins - 1, b + 1); v++)
        for (let u = Math.max(0, a - 1); u <= Math.min(bins - 1, a + 1); u++)
          for (const t of sorted[v * bins + u]!) {
            const far = (t.i - i) ** 2 + (t.j - j) ** 2;
            if (far < bin * bin && far / t.wide < least && high > t.high / 2) [best, least] = [t, far / t.wide];
          }
      if (!best) continue;
      best.cells += bare(i - 1, j) || bare(i + 1, j) || bare(i, j - 1) || bare(i, j + 1) ? 0.5 : 1;
      best.met += s.pulses[j * side + i]!;
      best.split += s.split[j * side + i]!;
    }
  return tops
    .map((t) => ({
      x: (t.i + 0.5) * step,
      y: (t.j + 0.5) * step,
      // The tree is as high as the highest pulse beside its top.
      height: Math.max(...around(raw, side, t.i, t.j)),
      kept: t.high,
      radius: Math.sqrt((t.cells * step * step) / Math.PI),
      open: t.split / Math.max(1, t.met),
    }))
    .filter((t) => t.radius >= BRANCH && t.kept > (1 - THIN) * t.height)
    .map(({ kept: _, ...t }) => t);
}

/* ════════════════════════ Reading a survey ════════════════════════ */

/** More points to a square metre than this show no more trees. */
const ENOUGH = 10;

/**
 * One decoder for every file. Each instance holds its own WebAssembly memory, which only grows, so one made for every
 * square held some 35 MB a square: 36 GB after a thousand squares.
 */
let decoder: ReturnType<typeof createLazPerf> | undefined;
/** The canopy a published survey met inside a square, or nothing if it has fewer than two points there to a square metre. */
export async function read(survey: string, corners: Corners, across: number, at = 8): Promise<Sheet | undefined> {
  const root = `https://s3-us-west-2.amazonaws.com/usgs-lidar-public/${survey}/`;
  const get = async (file: string): Promise<Uint8Array> => {
    for (let n = 1; ; n++) {
      try {
        const r = await fetch(root + file, { signal: AbortSignal.timeout(90_000) });
        if (!r.ok) throw Error(`${r.status} ${file}`);
        return new Uint8Array(await r.arrayBuffer());
      } catch (e) {
        if (n === 4) throw e;
        await Bun.sleep(2000 * n);
      }
    }
  };
  const json = async (file: string) => JSON.parse(new TextDecoder().decode(await get(file)));
  const whole: number[] = (await json("ept.json")).bounds;
  const size = whole[3]! - whole[0]!;
  // Over a mile the ways of flattening the earth differ by a shift, a turn and a stretch, which three corners give.
  const [nw, ne, sw] = corners;
  const [ux, uy, vx, vy] = [ne[0] - nw[0], ne[1] - nw[1], sw[0] - nw[0], sw[1] - nw[1]];
  const det = ux * vy - uy * vx;
  const all = [nw, ne, sw, [ne[0] + vx, ne[1] + vy] as const];
  const [x0, x1, y0, y1] = [Math.min(...all.map((c) => c[0])), Math.max(...all.map((c) => c[0])), Math.min(...all.map((c) => c[1])), Math.max(...all.map((c) => c[1]))];

  /** Each file that touches the square, how deep in the octree it is, and about how many of its points fall inside. */
  const nodes: { key: string; depth: number; points: number }[] = [];
  const walk = async (page: string): Promise<void> => {
    const deeper: string[] = [];
    for (const [key, count] of Object.entries(await json(`ept-hierarchy/${page}.json`)) as [string, number][]) {
      const [depth, i, j] = key.split("-").map(Number) as [number, number, number];
      const edge = size / 2 ** depth;
      const [x, y] = [whole[0]! + i * edge, whole[1]! + j * edge];
      const [w, h] = [Math.min(x1, x + edge) - Math.max(x0, x), Math.min(y1, y + edge) - Math.max(y0, y)];
      if (w <= 0 || h <= 0) continue;
      if (count === -1) deeper.push(key);
      else if (count > 0) nodes.push({ key, depth, points: (count * w * h) / edge ** 2 });
    }
    await Promise.all(deeper.map(walk));
  };
  await walk("0-0-0-0");
  // Every level adds points between those of the last, so the first few levels are the whole survey, only thinner.
  nodes.sort((a, b) => a.depth - b.depth);
  let [expect, deepest] = [0, 0];
  for (const n of nodes) {
    if (n.depth > deepest && expect >= ENOUGH * across ** 2) break;
    deepest = n.depth;
    expect += n.points;
  }
  const density = expect / across ** 2;
  if (density < 2) return;
  const s = sheet(across, density >= 5 ? 0.5 : 1);

  const lib = await (decoder ??= createLazPerf());
  const next = nodes.filter((n) => n.depth <= deepest).values();
  await Promise.all(
    Array.from({ length: at }, async () => {
      for (const { key } of next) {
        const file = await get(`ept-data/${key}.laz`);
        const head = new DataView(file.buffer, file.byteOffset, file.byteLength);
        const [kx, ky, kz, ox, oy, oz] = [131, 139, 147, 155, 163, 171].map((o) => head.getFloat64(o, true)) as [number, number, number, number, number, number];
        const held = lib._malloc(file.length);
        lib.HEAPU8.set(file, held);
        const zip = new lib.LASZip();
        zip.open(held, file.length);
        const [count, length, format] = [zip.getCount(), zip.getPointLength(), zip.getPointFormat()];
        const one = lib._malloc(length);
        for (let i = 0; i < count; i++) {
          zip.getPoint(one);
          const p = new DataView(lib.HEAPU8.buffer, one, length);
          const x = p.getInt32(0, true) * kx + ox - nw[0];
          const y = p.getInt32(4, true) * ky + oy - nw[1];
          const turns = p.getUint8(14);
          const [turn, of, kind] = format >= 6 ? [turns & 15, turns >> 4, p.getUint8(16)] : [turns & 7, (turns >> 3) & 7, p.getUint8(15) & 31];
          s.add(((x * vy - y * vx) / det) * across, ((ux * y - uy * x) / det) * across, p.getInt32(8, true) * kz + oz, turn, of, kind);
        }
        lib._free(one);
        zip.delete();
        lib._free(held);
      }
    }),
  );
  return s;
}

/* ════════════════════════ Which survey ════════════════════════ */

const BOUNDS = "https://raw.githubusercontent.com/hobu/usgs-lidar/master/boundaries/resources.geojson";
type Ring = [number, number][];
/** For each published survey, a test of whether it covers a place. The newest comes first. */
export async function surveys(): Promise<{ name: string; covers: (at: Spot) => boolean }[]> {
  const r = await fetch(BOUNDS, { signal: AbortSignal.timeout(120_000) });
  if (!r.ok) throw Error(`${r.status} ${BOUNDS}`);
  const { features } = (await r.json()) as { features: { properties: { name: string }; geometry: { type: string; coordinates: Ring[] | Ring[][] } }[] };
  const inside = (ring: Ring, [x, y]: Spot) => {
    let odd = false;
    for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
      const [[x1, y1], [x2, y2]] = [ring[i]!, ring[j]!];
      if (y1 > y !== y2 > y && x < ((x2 - x1) * (y - y1)) / (y2 - y1) + x1) odd = !odd;
    }
    return odd;
  };
  const year = (name: string) => Math.max(0, ...[...name.matchAll(/(?:19|20)\d\d/g)].map((m) => Number(m[0])), ...[...name.matchAll(/_[A-D](\d\d)(?=_|$)/g)].map((m) => 2000 + Number(m[1])));
  return features
    .map((f) => {
      const pieces = (f.geometry.type === "Polygon" ? [f.geometry.coordinates] : f.geometry.coordinates) as Ring[][];
      return { name: f.properties.name, covers: (at: Spot) => pieces.some(([outer, ...holes]) => inside(outer!, at) && !holes.some((h) => inside(h, at))) };
    })
    .sort((a, b) => year(b.name) - year(a.name));
}
