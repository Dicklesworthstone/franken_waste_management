/**
 * Real ground for the scenes that stand on it: a USDA aerial photograph draped over USGS elevation, cut out of the earth
 * as a block, with a tree standing wherever the photograph shows one.
 *
 * Nothing here decides where the woods are. `cover` reads the photograph, `crowns` puts a crown on each patch of canopy
 * it finds, at the width that patch has room for, and `KINDS` says which species grow in that part of the country and
 * how tall they get there (Silvics of North America, USDA Agriculture Handbook 654; Forest Inventory and Analysis
 * state reports for which are common). A photograph says little about species beyond dark needles or lighter leaves, so a
 * crown's species is a draw from the local ones, weighted by its colour.
 *
 * Metres: x east, y up, z south, with the middle of the square at the origin.
 */
import * as THREE from "three";
import { clamp01, rng, smoothstep } from "./kit";

export interface Land {
  /** Samples along a side, metres across, and heights in metres above the lowest one, from the north-west corner. */
  side: number;
  across: number;
  z: Float32Array;
}

/* ════════════════════════ Reading the photograph ════════════════════════ */

export interface Cover {
  side: number;
  /** How much of each square is tree canopy, and whether it is open water, from 0 to 255. */
  trees: Uint8Array;
  water: Uint8Array;
  /** Mean colour, with the haze taken out and the brightest surfaces made white, 0 to 1. */
  rgb: Float32Array;
  /** What did that to each channel: the values, from 0 to 255, that became black and white. */
  black: [number, number, number];
  white: [number, number, number];
}
/** Metres to a square of `Cover`: two or three to a tree crown. */
const PATCH = 3.125;

/**
 * Land cover from a photograph's pixels, `size` to a side over `land.across` metres. `autumn` is for a photograph taken
 * in October, when a wood is as red as it is green and only its broken light sets it apart.
 */
export const cover = (pixels: ArrayLike<number>, size: number, land: Land, autumn = false): Cover => finish(covering(pixels, size, land, autumn));
/** Runs a job that can be done in pieces all at once. */
function finish<T>(job: Generator<void, T>): T {
  for (;;) {
    const r = job.next();
    if (r.done) return r.value;
  }
}
function* covering(pixels: ArrayLike<number>, size: number, land: Land, autumn: boolean): Generator<void, Cover> {
  // Haze lifts the dark end of every channel by its own amount, and the camera's balance moves the bright end. Shadows
  // are black and roads are grey, so the ends of each channel's own range put both back.
  const [black, white] = [[0, 0, 0], [0, 0, 0]] as [[number, number, number], [number, number, number]];
  for (let c = 0; c < 3; c++) {
    const count = new Uint32Array(256);
    for (let i = c; i < size * size * 4; i += 12) count[pixels[i]!]!++;
    const all = count.reduce((a, b) => a + b, 0);
    const at = (share: number) => {
      let sum = 0;
      for (let v = 0; v < 256; v++) if ((sum += count[v]!) >= all * share) return v;
      return 255;
    };
    black[c] = at(0.004);
    white[c] = Math.max(at(0.993), black[c]! + 60);
  }
  const side = Math.round(land.across / PATCH);
  const step = size / side;
  const rgb = new Float32Array(side * side * 3);
  const rough = new Float32Array(side * side);
  /** How much greener than red, and than blue, the lit part of each square is, as a share of its brightness. */
  const lit = new Float32Array(side * side * 2);
  // Leaves and the gaps between them change from pixel to pixel; mown grass, crops, water and roofs don't.
  const light = new Float32Array(size * size);
  for (let i = 0; i < size * size; i++) {
    if (i % 65536 === 0) yield;
    let sum = 0;
    for (let c = 0; c < 3; c++) sum += (pixels[i * 4 + c]! - black[c]!) / (white[c]! - black[c]!);
    light[i] = sum / 3;
  }
  // Three metres round each square, taken every so many pixels where the photograph is finer than it needs to be.
  const reach = Math.max(2, Math.round((3.2 / land.across) * size));
  const skip = Math.max(1, Math.floor(reach / 2));
  for (let j = 0; j < side; j++) {
    if (j % 8 === 0) yield;
    for (let i = 0; i < side; i++) {
      const at = j * side + i;
      const [x0, x1, y0, y1] = [Math.floor(i * step), Math.floor((i + 1) * step), Math.floor(j * step), Math.floor((j + 1) * step)];
      let n = 0;
      for (let y = y0; y < y1; y++)
        for (let x = x0; x < x1; x++) {
          const p = (y * size + x) * 4;
          for (let c = 0; c < 3; c++) rgb[at * 3 + c]! += clamp01((pixels[p + c]! - black[c]!) / (white[c]! - black[c]!));
          n++;
        }
      for (let c = 0; c < 3; c++) rgb[at * 3 + c]! /= n;
      let [sum, square, k] = [0, 0, 0];
      const [cx, cy] = [(x0 + x1) >> 1, (y0 + y1) >> 1];
      const [top, left, foot, right] = [Math.max(0, cy - reach), Math.max(0, cx - reach), Math.min(size - 1, cy + reach), Math.min(size - 1, cx + reach)];
      for (let y = top; y <= foot; y += skip)
        for (let x = left; x <= right; x += skip) {
          const v = light[y * size + x]!;
          sum += v;
          square += v * v;
          k++;
        }
      const mean = sum / k;
      rough[at] = Math.sqrt(Math.max(0, square / k - mean * mean));
      // Shadows are blue whatever casts them, so colour is read from what the sun is on.
      const bar = mean + rough[at]! * 0.3;
      let [r, g, b] = [0, 0, 0];
      for (let y = top; y <= foot; y += skip)
        for (let x = left; x <= right; x += skip) {
          if (light[y * size + x]! < bar) continue;
          const p = (y * size + x) * 4;
          r += (pixels[p]! - black[0]) / (white[0] - black[0]);
          g += (pixels[p + 1]! - black[1]) / (white[1] - black[1]);
          b += (pixels[p + 2]! - black[2]) / (white[2] - black[2]);
        }
      const all = (r + g + b) / 3 + 1e-6;
      lit[at * 2] = (g - r) / all;
      lit[at * 2 + 1] = (g - b) / all;
    }
  }

  /** The mean of the nine squares round one. */
  const round = (of: Float32Array, at: number, stride = 1, c = 0) => {
    let [sum, n] = [0, 0];
    const [x, y] = [at % side, Math.floor(at / side)];
    for (let v = Math.max(0, y - 1); v <= Math.min(side - 1, y + 1); v++)
      for (let u = Math.max(0, x - 1); u <= Math.min(side - 1, x + 1); u++, n++) sum += of[(v * side + u) * stride + c]!;
    return sum / n;
  };
  /** The third lowest of the nine: a kerb or a shadow's edge is rough for a square or two, canopy for all of them. */
  const three = new Float32Array(9);
  const even = (at: number) => {
    const [x, y] = [at % side, Math.floor(at / side)];
    let n = 0;
    for (let v = Math.max(0, y - 1); v <= Math.min(side - 1, y + 1); v++) for (let u = Math.max(0, x - 1); u <= Math.min(side - 1, x + 1); u++) three[n++] = rough[v * side + u]!;
    const s = three.subarray(0, n).sort();
    return s[Math.min(2, n - 1)]!;
  };

  const trees = new Uint8Array(side * side);
  const water = new Uint8Array(side * side);
  const spacing = land.across / (land.side - 1);
  for (let j = 0; j < side; j++) {
    if (j % 8 === 0) yield;
    for (let i = 0; i < side; i++) {
      const at = j * side + i;
      const [r, g, b] = [round(rgb, at, 3), round(rgb, at, 3, 1), round(rgb, at, 3, 2)];
      const bright = (r + g + b) / 3;
      const broken = even(at) / (bright + 0.04);
      // From labelled spots at eight sites (ground.test.ts holds the check): in canopy the light varies by 0.28 to 0.6 of
      // its own brightness and what is lit is 0.10 to 0.36 greener than it is red. Pasture varies by 0.03 to 0.15.
      // Asphalt, parked cars, roofs, soil and waste stay under 0.08 on green.
      const [green, blue] = [round(lit, at, 2), round(lit, at, 2, 1)];
      const dark = 1 - smoothstep(0.38, 0.48, bright);
      let canopy = dark * smoothstep(0.17, 0.25, broken) * smoothstep(0.08, 0.125, green) * smoothstep(-0.75, -0.6, blue);
      if (autumn) canopy = Math.max(canopy, (1 - smoothstep(0.33, 0.4, bright)) * smoothstep(0.27, 0.36, broken) * smoothstep(-0.12, -0.07, green) * smoothstep(-0.13, -0.08, blue));
      // A tree standing alone on pale ground is a dark spot greener than what is round it, and darker than all of it: a
      // road is dark the same way but runs on. By autumn it is no greener than a gas well or a parked truck, so the woods
      // are all that is planted from an autumn photograph.
      if (!autumn && canopy < 0.5 && i > 4 && j > 4 && i < side - 5 && j < side - 5) {
        let [own, ring, tint, about, least] = [0, 0, 0, 0, 9];
        for (const [u, v] of [[-4, 0], [4, 0], [0, -4], [0, 4], [-3, -3], [3, -3], [-3, 3], [3, 3]] as const) {
          const o = (at + v * side + u) * 3;
          const l = (rgb[o]! + rgb[o + 1]! + rgb[o + 2]!) / 3;
          ring += l / 8;
          least = Math.min(least, l);
          about += (rgb[o + 1]! - rgb[o]!) / (l + 0.05) / 8;
        }
        const o = at * 3;
        own = (rgb[o]! + rgb[o + 1]! + rgb[o + 2]!) / 3;
        tint = (rgb[o + 1]! - rgb[o]!) / (own + 0.05);
        const stark = smoothstep(0.55, 0.4, own / (ring + 0.02)) * smoothstep(0.45, 0.55, ring) * 0.09;
        canopy = Math.max(
          canopy,
          (1 - smoothstep(0.42, 0.5, own)) * (1 - smoothstep(0.62, 0.76, own / (ring + 0.02))) * (1 - smoothstep(0.78, 0.92, own / (least + 0.02))) *
            smoothstep(0.06, 0.12, tint - about + stark) * smoothstep(0.03, 0.08, tint + stark),
        );
      }
      trees[at] = Math.round(canopy * 255);
      // The survey leaves open water dead level. A roof or a road is level too, so it also has to be smooth and dark.
      const [x, y] = [Math.round(((i + 0.5) * PATCH) / spacing), Math.round(((j + 0.5) * PATCH) / spacing)];
      let [lo, hi] = [1e9, -1e9];
      for (let v = Math.max(0, y - 2); v <= Math.min(land.side - 1, y + 2); v++)
        for (let u = Math.max(0, x - 2); u <= Math.min(land.side - 1, x + 2); u++) {
          const h = land.z[v * land.side + u]!;
          if (h < lo) lo = h;
          if (h > hi) hi = h;
        }
      // Water takes the red out of the light. At the labelled spots it is 0.19 or more bluer than red, and none of the dry
      // ground that is level is, so a pond that shows its colour may be paler than one that doesn't.
      const blueish = smoothstep(0.08, 0.17, (b - r) / (bright + 0.01));
      const level = 1 - smoothstep(0.08, 0.22, hi - lo);
      const pale = 0.26 * blueish;
      water[at] = Math.round(255 * level * (1 - smoothstep(0.03, 0.055, rough[at]!)) * (1 - smoothstep(0.22 + pale, 0.34 + pale, bright)) * (1 - canopy));
    }
  }
  // For the same reason a patch of autumn woods has to be more than one crown wide.
  if (autumn) {
    const was = trees.slice();
    for (let j = 0; j < side; j++)
      for (let i = 0; i < side; i++) {
        let sum = 0;
        for (let v = Math.max(0, j - 2); v <= Math.min(side - 1, j + 2); v++) for (let u = Math.max(0, i - 2); u <= Math.min(side - 1, i + 2); u++) if (was[v * side + u]! > 127) sum++;
        if (sum < 9) trees[j * side + i] = 0;
      }
  }
  // One dark square is a parked car or a shadow. Water comes in patches.
  const pools = new Uint8Array(water.length);
  for (let j = 2; j < side - 2; j++)
    for (let i = 2; i < side - 2; i++) {
      let sum = 0;
      for (let v = -2; v <= 2; v++) for (let u = -2; u <= 2; u++) sum += water[(j + v) * side + i + u]!;
      pools[j * side + i] = smoothstep(110, 190, sum / 25) * 255;
      // A crown that leans out over a pond is rooted on its bank.
      if (pools[j * side + i]! > 127) trees[j * side + i] = 0;
    }
  return { side, trees, water: pools, rgb, black, white };
}

/* ════════════════════════ What grows there ════════════════════════ */

/** The outlines a crown can have from a distance. */
export type Form = "spire" | "pine" | "cone" | "round" | "tall" | "spread";
export interface Kind {
  name: string;
  form: Form;
  /** Metres: a grown tree's height in that region, and its crown's radius. */
  height: number;
  crown: number;
  /** Share of the local woods. */
  share: number;
}
const kind = (name: string, form: Form, height: number, crown: number, share: number): Kind => ({ name, form, height, crown, share });
export const needles = (k: Kind) => k.form === "spire" || k.form === "pine" || k.form === "cone";
const NORTH = [
  kind("Sugar maple", "round", 25, 6, 0.26), kind("Red maple", "round", 22, 5.4, 0.22), kind("Black cherry", "tall", 24, 4.8, 0.14), kind("White ash", "tall", 25, 5, 0.12),
  kind("Eastern hemlock", "spire", 24, 4.6, 0.14), kind("Eastern white pine", "pine", 30, 5, 0.12),
];
const BOREAL = [
  kind("Red spruce", "spire", 21, 3.4, 0.26), kind("Balsam fir", "spire", 17, 2.9, 0.22), kind("Eastern white pine", "pine", 28, 4.8, 0.12), kind("Red maple", "round", 20, 5, 0.22),
  kind("Paper birch", "tall", 19, 4, 0.18),
];
const CENTRAL = [
  kind("White oak", "round", 25, 7, 0.28), kind("Northern red oak", "round", 25, 6.6, 0.18), kind("Shagbark hickory", "tall", 24, 4.8, 0.14), kind("Yellow-poplar", "tall", 31, 5.4, 0.14),
  kind("Sugar maple", "round", 24, 6, 0.14), kind("Eastern redcedar", "cone", 11, 2.2, 0.12),
];
const SOUTH = [
  kind("Loblolly pine", "pine", 25, 4.3, 0.42), kind("Sweetgum", "tall", 25, 5.2, 0.18), kind("Yellow-poplar", "tall", 31, 5.6, 0.1), kind("White oak", "round", 24, 7, 0.14),
  kind("Water oak", "round", 21, 6, 0.1), kind("Eastern redcedar", "cone", 11, 2.1, 0.06),
];
const GULF = [
  kind("Slash pine", "pine", 23, 3.9, 0.4), kind("Southern live oak", "spread", 15, 8.5, 0.18), kind("Laurel oak", "round", 20, 6, 0.16), kind("Pond cypress", "tall", 19, 3.2, 0.16),
  kind("Red maple", "round", 18, 4.6, 0.1),
];
const PLAINS = [
  kind("Eastern cottonwood", "tall", 27, 7, 0.26), kind("Green ash", "round", 17, 5.2, 0.24), kind("Bur oak", "round", 18, 6.2, 0.22), kind("Hackberry", "round", 16, 5.4, 0.14),
  kind("Eastern redcedar", "cone", 9, 2.1, 0.14),
];
const TEXAS = [
  kind("Ashe juniper", "cone", 7.5, 2.8, 0.3), kind("Plateau live oak", "spread", 9, 5.4, 0.26), kind("Honey mesquite", "spread", 7, 4.2, 0.22), kind("Cedar elm", "round", 14, 4.8, 0.14),
  kind("Pecan", "round", 23, 7.4, 0.08),
];
const ROCKIES = [
  kind("Ponderosa pine", "pine", 24, 4, 0.34), kind("Rocky Mountain Douglas-fir", "spire", 24, 3.8, 0.24), kind("Quaking aspen", "tall", 15, 3, 0.16), kind("Rocky Mountain juniper", "cone", 7, 2.1, 0.16),
  kind("Plains cottonwood", "tall", 21, 6.4, 0.1),
];
const BASIN = [
  kind("Utah juniper", "cone", 5.5, 2.4, 0.42), kind("Singleleaf pinyon", "round", 7, 2.7, 0.24), kind("Velvet mesquite", "spread", 7, 4, 0.2), kind("Fremont cottonwood", "round", 20, 7, 0.14),
];
const COAST = [
  kind("Coast live oak", "spread", 13, 6.6, 0.34), kind("Blue oak", "round", 12, 4.8, 0.2), kind("Gray pine", "pine", 17, 4.6, 0.14), kind("Blue gum", "tall", 35, 5.2, 0.16),
  kind("California bay", "round", 15, 4.8, 0.16),
];
const CASCADES = [
  kind("Coast Douglas-fir", "spire", 42, 5.4, 0.48), kind("Western hemlock", "spire", 37, 4.6, 0.16), kind("Western redcedar", "spire", 34, 4.8, 0.1), kind("Bigleaf maple", "round", 20, 7, 0.14),
  kind("Red alder", "tall", 23, 4.8, 0.12),
];
const ALASKA = [kind("White spruce", "spire", 20, 2.6, 0.46), kind("Paper birch", "tall", 17, 3.4, 0.36), kind("Balsam poplar", "tall", 20, 3.8, 0.18)];
const ISLANDS = [kind("Kiawe", "spread", 9, 5.2, 0.4), kind("African tuliptree", "tall", 18, 5, 0.3), kind("Monkeypod", "spread", 16, 9, 0.3)];
/** The kinds of tree that stand around a point, by state and, where a range splits one, by which side it is on. */
export function kinds(state: string, [lon, lat]: [number, number]): Kind[] {
  if (["ME", "NH", "VT"].includes(state) || (state === "MN" && lat > 46.3) || (state === "MI" && lat > 45.4)) return BOREAL;
  if (["NY", "MA", "CT", "RI", "PA", "WI", "MI", "MN", "NJ"].includes(state)) return NORTH;
  if (["FL", "LA"].includes(state) && lat < 30.7) return GULF;
  if (["NC", "SC", "GA", "AL", "MS", "LA", "AR", "FL"].includes(state) || (state === "TX" && lon > -95.6) || (state === "VA" && lon > -78.5) || (state === "TN" && lon < -88)) return SOUTH;
  if (["OH", "IN", "IL", "MO", "IA", "KY", "TN", "WV", "VA", "MD", "DE", "DC"].includes(state)) return CENTRAL;
  if (["ND", "SD", "NE", "KS", "OK"].includes(state)) return PLAINS;
  if (state === "TX") return TEXAS;
  if (state === "WA" || state === "OR") return lon < -121.3 ? CASCADES : ROCKIES;
  if (state === "CA") return lat > 40.4 || (lon > -121 && lat > 37.5) ? [...CASCADES.slice(0, 1), ...ROCKIES.slice(0, 1), ...COAST.slice(1, 3)] : COAST;
  if (state === "NV" || state === "AZ" || (state === "UT" && lat < 40)) return BASIN;
  if (state === "AK") return ALASKA;
  if (["HI", "PR", "GU", "VI"].includes(state)) return ISLANDS;
  return ROCKIES;
}

export interface Crown {
  x: number;
  z: number;
  /** Metres: the crown's radius and the tree's height. */
  radius: number;
  height: number;
  kind: Kind;
  /** The canopy's colour there in the photograph, 0 to 1. */
  tint: [number, number, number];
}
/**
 * A tree on every patch of canopy, no more than `most` in all. Each crown is as wide as the canopy around it allows, up
 * to its species' own width, and neighbours touch and overlap the way they do in a closed stand. Where that would be too
 * many to draw, every tree is a little wider and there are fewer of them.
 */
export const crowns = (c: Cover, local: Kind[], across: number, most: number, seed = 5): Crown[] => finish(planting(c, local, across, most, seed));
function* planting(c: Cover, local: Kind[], across: number, most: number, seed = 5): Generator<void, Crown[]> {
  const { side, trees, rgb } = c;
  const roll = rng(seed);
  const patch = across / side;
  // Metres from each square of canopy to the nearest square that isn't, by two sweeps of a chamfer.
  const room = new Float32Array(side * side);
  const [near, far] = [patch, patch * Math.SQRT2];
  let wooded = 0;
  for (let i = 0; i < room.length; i++) {
    room[i] = trees[i]! > 118 ? 1e6 : 0;
    if (room[i]) wooded++;
  }
  const relax = (at: number, x: number, y: number, d: number) => {
    if (x < 0 || y < 0 || x >= side || y >= side) return;
    room[at] = Math.min(room[at]!, room[y * side + x]! + d);
  };
  for (let y = 0; y < side; y++)
    for (let x = 0; x < side; x++) {
      const at = y * side + x;
      if (room[at]) for (const [u, v, d] of [[-1, 0, near], [0, -1, near], [-1, -1, far], [1, -1, far]] as const) relax(at, x + u, y + v, d);
    }
  for (let y = side - 1; y >= 0; y--)
    for (let x = side - 1; x >= 0; x--) {
      const at = y * side + x;
      if (room[at]) for (const [u, v, d] of [[1, 0, near], [0, 1, near], [1, 1, far], [-1, 1, far]] as const) relax(at, x + u, y + v, d);
    }
  /** The canopy's colour over 15 m or so: one square may be all shadow. */
  const around = (at: number): [number, number, number] => {
    const sum = [0, 0, 0];
    let n = 0;
    const [x, y] = [at % side, Math.floor(at / side)];
    for (let v = Math.max(0, y - 2); v <= Math.min(side - 1, y + 2); v++)
      for (let u = Math.max(0, x - 2); u <= Math.min(side - 1, x + 2); u++) {
        const o = v * side + u;
        if (!room[o]) continue;
        for (let c = 0; c < 3; c++) sum[c]! += rgb[o * 3 + c]!;
        n++;
      }
    return sum.map((v) => v / Math.max(1, n)) as [number, number, number];
  };
  // Needles are darker than leaves in the same light: rank the canopy's brightness to tell them apart.
  const shades = new Uint32Array(256);
  const bright = (at: number) => (rgb[at * 3]! + rgb[at * 3 + 1]! * 1.4 + rgb[at * 3 + 2]!) / 3.4;
  for (let i = 0; i < room.length; i++) if (room[i]) shades[Math.min(255, Math.floor(bright(i) * 512))]!++;
  const rank = new Float32Array(256);
  let sum = 0;
  for (let v = 0; v < 256; v++) {
    rank[v] = (sum + shades[v]! / 2) / Math.max(1, wooded);
    sum += shades[v]!;
  }
  const usual = local.reduce((s, k) => s + k.crown * k.share, 0) / local.reduce((s, k) => s + k.share, 0);
  // A stand of crowns `usual` wide that overlap by a quarter holds about one tree to every 2.6 radii squared.
  const expect = (wooded * patch * patch) / (2.6 * usual * usual);
  const wider = Math.max(1, Math.sqrt(expect / most));

  const out: Crown[] = [];
  const bin = 12 * wider;
  const cols = Math.ceil(across / bin);
  const bins: Crown[][] = Array.from({ length: cols * cols }, () => []);
  const tries = Math.round((wooded * patch * patch) / (0.4 * usual * usual * wider * wider)) + 2000;
  const canopy: number[] = [];
  for (let i = 0; i < room.length; i++) if (room[i]) canopy.push(i);
  if (!canopy.length) return out;
  for (let t = 0; t < tries && out.length < most; t++) {
    if (t % 1024 === 0) yield;
    const at = canopy[Math.floor(roll() * canopy.length)]!;
    const x = ((at % side) + roll()) * patch;
    const z = (Math.floor(at / side) + roll()) * patch;
    // Which of the local kinds, given how dark this canopy is for the photograph.
    const pale = rank[Math.min(255, Math.floor(bright(at) * 512))]!;
    let best: Kind = local[0]!;
    let draw = roll() * local.reduce((s, k) => s + k.share * (needles(k) ? 1.35 - pale : 0.35 + pale), 0);
    for (const k of local) {
      best = k;
      draw -= k.share * (needles(k) ? 1.35 - pale : 0.35 + pale);
      if (draw <= 0) break;
    }
    const grown = (0.72 + 0.4 * roll()) * wider;
    const radius = Math.min(best.crown * grown, room[at]! * 0.85 + 1.1);
    if (radius < 1.3) continue;
    const [cx, cz] = [Math.min(cols - 1, Math.floor(x / bin)), Math.min(cols - 1, Math.floor(z / bin))];
    let clear = true;
    for (let v = Math.max(0, cz - 1); clear && v <= Math.min(cols - 1, cz + 1); v++)
      for (let u = Math.max(0, cx - 1); clear && u <= Math.min(cols - 1, cx + 1); u++)
        for (const o of bins[v * cols + u]!) if ((o.x + across / 2 - x) ** 2 + (o.z + across / 2 - z) ** 2 < (0.74 * (o.radius + radius)) ** 2) { clear = false; break; }
    if (!clear) continue;
    const size = Math.min(1, radius / (best.crown * grown));
    const tree: Crown = {
      x: x - across / 2,
      z: z - across / 2,
      radius,
      // A crown with less room belongs to a younger tree. Height keeps up with width better than in proportion.
      height: best.height * (0.82 + 0.3 * roll()) * size ** 0.6,
      kind: best,
      tint: around(at),
    };
    bins[cz * cols + cx]!.push(tree);
    out.push(tree);
  }
  return out;
}

/** Height at a point, between the samples. */
export function heightAt(land: Land, x: number, z: number): number {
  const n = land.side - 1;
  const [u, v] = [Math.min(n - 1e-4, Math.max(0, (x / land.across + 0.5) * n)), Math.min(n - 1e-4, Math.max(0, (z / land.across + 0.5) * n))];
  const [i, j] = [Math.floor(u), Math.floor(v)];
  const [a, b] = [u - i, v - j];
  const at = j * land.side + i;
  return (land.z[at]! * (1 - a) + land.z[at + 1]! * a) * (1 - b) + (land.z[at + land.side]! * (1 - a) + land.z[at + land.side + 1]! * a) * b;
}

/** Which way a ray meets the ground, in the land's own metres, or nothing where it passes over. */
export function meet(land: Land, from: THREE.Vector3, along: THREE.Vector3): THREE.Vector3 | undefined {
  const half = land.across / 2;
  // Walk only the part of the ray that is over the square.
  let [t0, t1] = [0, 1e6];
  for (const k of ["x", "z"] as const) {
    if (Math.abs(along[k]) < 1e-9) {
      if (Math.abs(from[k]) > half) return;
      continue;
    }
    const [a, b] = [(-half - from[k]) / along[k], (half - from[k]) / along[k]];
    t0 = Math.max(t0, Math.min(a, b));
    t1 = Math.min(t1, Math.max(a, b));
  }
  if (t0 > t1) return;
  const over = (t: number) => from.y + along.y * t - heightAt(land, from.x + along.x * t, from.z + along.z * t);
  if (over(t0) < 0) return;
  const step = land.across / (land.side - 1) / Math.max(0.2, Math.hypot(along.x, along.z));
  for (let t = t0 + step; t <= t1 + step; t += step) {
    if (over(Math.min(t, t1)) > 0) continue;
    let [a, b] = [t - step, Math.min(t, t1)];
    for (let i = 0; i < 18; i++) {
      const m = (a + b) / 2;
      if (over(m) > 0) a = m;
      else b = m;
    }
    return from.clone().addScaledVector(along, b);
  }
  return;
}

/* ════════════════════════ Water on the ground ════════════════════════ */

export interface Course {
  /** Points down the course, metres, and what drains through each, square metres. */
  pts: [x: number, z: number][];
  area: number[];
}
/**
 * The drainage paths the engine found on its 25 m grid, laid into the finer ground: each point moves to the bottom of
 * whatever gully it is beside, and a course is one unbroken run from where it starts to where it joins a bigger one.
 */
export function courses(land: Land, below: number[], uphill: number[], grid: number, least: number): Course[] {
  const cell = land.across / (grid - 1);
  const inside = new Set(uphill);
  const through = new Float32Array(grid * grid).fill(1);
  for (let n = uphill.length - 1; n >= 0; n--) {
    const i = uphill[n]!;
    if (below[i]! >= 0) through[below[i]!]! += through[i]!;
  }
  const lowest = (x: number, z: number, reach: number, nx = 0, nz = 0): [number, number] => {
    let best: [number, number] = [x, z];
    let h = heightAt(land, x, z);
    const half = land.across / 2;
    const look = (u: number, v: number) => {
      if (Math.abs(u) > half || Math.abs(v) > half) return;
      const at = heightAt(land, u, v) + 0.012 * Math.hypot(u - x, v - z);
      if (at < h) [h, best] = [at, [u, v]];
    };
    if (nx || nz) for (let k = -4; k <= 4; k++) look(x + (nx * reach * k) / 4, z + (nz * reach * k) / 4);
    else for (let a = 0; a < 12; a++) for (const r of [0.5, 1]) look(x + Math.cos((a * Math.PI) / 6) * reach * r, z + Math.sin((a * Math.PI) / 6) * reach * r);
    return best;
  };
  const nodes = new Map<number, [number, number]>();
  const node = (i: number) => {
    let p = nodes.get(i);
    if (!p) nodes.set(i, (p = lowest(((i % grid) / (grid - 1) - 0.5) * land.across, (Math.floor(i / grid) / (grid - 1) - 0.5) * land.across, cell * 0.36)));
    return p;
  };
  // Follow the largest tributary up from every end, so the trunk is one course and each branch another.
  const from = new Map<number, number[]>();
  for (const i of uphill) if (through[i]! >= least && below[i]! >= 0) from.set(below[i]!, [...(from.get(below[i]!) ?? []), i]);
  const out: Course[] = [];
  const ends = uphill.filter((i) => through[i]! >= least && (below[i]! < 0 || !inside.has(below[i]!)));
  const todo: { at: number; to?: number }[] = ends.map((at) => ({ at }));
  while (todo.length) {
    const { at, to } = todo.pop()!;
    const run = to === undefined ? [at] : [to, at];
    for (let i = at; ; ) {
      const ups = (from.get(i) ?? []).filter((u) => u !== i).sort((a, b) => through[b]! - through[a]!);
      if (!ups.length) break;
      for (const other of ups.slice(1)) todo.push({ at: other, to: i });
      i = ups[0]!;
      run.push(i);
    }
    if (run.length < 2) continue;
    run.reverse();
    const pts: [number, number][] = [];
    const area: number[] = [];
    run.forEach((i, k) => {
      const p = node(i);
      pts.push(p);
      area.push(through[i]! * cell * cell);
      const next = run[k + 1];
      if (next === undefined) return;
      const q = node(next);
      const d = Math.hypot(q[0] - p[0], q[1] - p[1]) || 1;
      for (const t of [0.25, 0.5, 0.75]) {
        pts.push(lowest(p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t, cell * 0.26, -(q[1] - p[1]) / d, (q[0] - p[0]) / d));
        area.push(through[i]! * cell * cell);
      }
    });
    // Two passes of averaging take the corners off without leaving the gully.
    for (let pass = 0; pass < 2; pass++)
      for (let i = 1; i < pts.length - 1; i++) pts[i] = [(pts[i - 1]![0] + pts[i]![0] * 2 + pts[i + 1]![0]) / 4, (pts[i - 1]![1] + pts[i]![1] * 2 + pts[i + 1]![1]) / 4];
    out.push({ pts, area });
  }
  return out;
}

export interface Strip {
  pts: [x: number, z: number][];
  /** Metres, for each point. */
  half: number[];
}
/**
 * Strips laid on the ground, for streams and roads. Attributes: `aSide` runs −1 to 1 across, `aAlong` is metres from the
 * start, `aOut` the direction across, `aHalf` half the width and `aFall` the slope down the strip.
 */
export function strips(land: Land, runs: Strip[], lift: number, level = false): THREE.BufferGeometry {
  const pos: number[] = [];
  const side: number[] = [];
  const along: number[] = [];
  const out: number[] = [];
  const half: number[] = [];
  const fall: number[] = [];
  const index: number[] = [];
  for (const { pts, half: w } of runs) {
    let far = 0;
    pts.forEach(([x, z], i) => {
      const [a, b] = [pts[Math.max(0, i - 1)]!, pts[Math.min(pts.length - 1, i + 1)]!];
      const d = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
      const [nx, nz] = [-(b[1] - a[1]) / d, (b[0] - a[0]) / d];
      if (i) far += Math.hypot(x - pts[i - 1]![0], z - pts[i - 1]![1]);
      const drop = (heightAt(land, a[0], a[1]) - heightAt(land, b[0], b[1])) / d;
      const mid = heightAt(land, x, z);
      const n = pos.length / 3;
      for (const s of [-1, 0, 1]) {
        const [px, pz] = [x + nx * s * w[i]!, z + nz * s * w[i]!];
        const h = heightAt(land, px, pz);
        // A road is graded level across; a stream lies on whatever is there.
        pos.push(px, (level ? Math.max(mid, h) : h) + lift, pz);
        side.push(s);
        along.push(far);
        out.push(nx, nz);
        half.push(w[i]!);
        fall.push(Math.max(0, drop));
      }
      if (i < pts.length - 1) for (const k of [0, 1]) index.push(n + k, n + k + 1, n + k + 3, n + k + 1, n + k + 4, n + k + 3);
    });
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("aSide", new THREE.Float32BufferAttribute(side, 1));
  g.setAttribute("aAlong", new THREE.Float32BufferAttribute(along, 1));
  g.setAttribute("aOut", new THREE.Float32BufferAttribute(out, 2));
  g.setAttribute("aHalf", new THREE.Float32BufferAttribute(half, 1));
  g.setAttribute("aFall", new THREE.Float32BufferAttribute(fall, 1));
  g.setIndex(index);
  g.computeVertexNormals();
  return g;
}

/* ════════════════════════ Rain ════════════════════════ */

/** Marshall and Palmer (1948): how fast drop counts fall off with size, per millimetre, at a rain rate in mm/h. */
export const slope = (rate: number) => 4.1 * Math.max(rate, 0.05) ** -0.21;
/** Drops wider than `least` mm in a cubic metre of air. */
export const dropsPerCubicMetre = (rate: number, least: number) => (8000 / slope(rate)) * Math.exp(-slope(rate) * least);
/** Terminal speed, m/s, of a drop so many millimetres wide (Atlas, Srivastava and Sekhon 1973). */
export const fallSpeed = (mm: number) => Math.max(0, 9.65 - 10.3 * Math.exp(-0.6 * mm));
/** Share of the light lost over so many metres of that rain. Every drop takes out twice its own cross-section. */
export const veil = (rate: number, metres: number) => 1 - Math.exp((-8000e-6 * Math.PI * metres) / slope(rate) ** 3);

/* ════════════════════════ Drawing it ════════════════════════ */

export const NOISE = `
float gHash(vec2 p){ p = fract(p * vec2(.1031, .1030)); p += dot(p, p.yx + 33.33); return fract((p.x + p.y) * p.x); }
float gNoise(vec2 p){ vec2 i = floor(p), f = fract(p); f = f*f*(3.-2.*f); return mix(mix(gHash(i), gHash(i+vec2(1,0)), f.x), mix(gHash(i+vec2(0,1)), gHash(i+vec2(1,1)), f.x), f.y); }
/* A surface's normal, bent by a height that changes from pixel to pixel. */
vec3 gBend(vec3 p, vec3 n, float h){ vec3 sx = dFdx(p), sy = dFdy(p); vec3 a = cross(sy, n), b = cross(n, sx); float d = dot(sx, a); return normalize(abs(d) * n - sign(d) * (dFdx(h) * a + dFdy(h) * b)); }`;
const LAND = `
uniform highp sampler2D uLandA; uniform highp sampler2D uLandB; uniform float uMorph; uniform float uSide; uniform float uAcross;
float gLand(ivec2 p){ p = clamp(p, ivec2(0), ivec2(int(uSide) - 1)); return mix(texelFetch(uLandA, p, 0).r, texelFetch(uLandB, p, 0).r, uMorph); }`;

/** What lies under the soil, by state: three colours of bed, and how far it is rock rather than sand and clay. */
function beds(state: string): { rock: [string, string, string]; hard: number } {
  if (state === "FL") return { rock: ["#c9bfa6", "#b3a78c", "#d8d1bd"], hard: 0.8 };
  if (["AZ", "NM", "UT", "NV", "CO", "WY"].includes(state)) return { rock: ["#a5704c", "#8c5a41", "#c49d74"], hard: 1 };
  if (["LA", "MS", "DE", "NJ"].includes(state)) return { rock: ["#8d7d62", "#6f6a5e", "#a8946f"], hard: 0.25 };
  if (["TX", "OK", "KS", "MO", "KY", "TN", "IN", "IL", "IA"].includes(state)) return { rock: ["#9b9079", "#7d766a", "#b8ab90"], hard: 0.95 };
  if (["CA", "OR", "WA", "ID", "HI", "AK", "MT"].includes(state)) return { rock: ["#6d675e", "#565451", "#83796a"], hard: 1 };
  return { rock: ["#77736a", "#5b5a57", "#958b78"], hard: 1 };
}

/** Colour laid over the ground and everything growing on it: `vec3 gOver(vec3 colour, vec2 map, vec3 at)`, `at` in metres. */
export interface Overlay {
  uniforms: Record<string, THREE.IUniform>;
  glsl: string;
}
export interface GroundOptions {
  /** Scene units across the square. */
  span: number;
  /** Most trees to draw. */
  most: number;
  /** Draws every second sample, for small screens. */
  coarse?: boolean;
  /** Metres of earth shown under the lowest point. */
  depth?: number;
  overlay?: Overlay;
}
/** Level ground for something to stand on, in metres. */
export interface Pad {
  x: number;
  z: number;
  radius: number;
}
/** How steep a cut or a filled bank is left: one up for two and a half along. */
const BANK = 2.5;
/** Ground with level pads in it, and the height each pad came out at: that of the ground it replaces, on average. */
export function graded(land: Land, pads: Pad[]): { z: Float32Array; heights: number[] } {
  const z = land.z.slice();
  const cell = land.across / (land.side - 1);
  const near = (p: Pad, reach: number, fn: (at: number, away: number) => void) => {
    const [ci, cj] = [(p.x / land.across + 0.5) * (land.side - 1), (p.z / land.across + 0.5) * (land.side - 1)];
    const n = reach / cell;
    for (let j = Math.max(0, Math.ceil(cj - n)); j <= Math.min(land.side - 1, Math.floor(cj + n)); j++)
      for (let i = Math.max(0, Math.ceil(ci - n)); i <= Math.min(land.side - 1, Math.floor(ci + n)); i++) fn(j * land.side + i, Math.hypot(i - ci, j - cj) * cell);
  };
  const heights = pads.map((p) => {
    let [sum, n] = [0, 0];
    near(p, p.radius, (at, away) => {
      if (away > p.radius) return;
      sum += land.z[at]!;
      n++;
    });
    const h = n ? sum / n : heightAt(land, p.x, p.z);
    near(p, p.radius + 90, (at, away) => {
      const give = Math.max(0, away - p.radius) / BANK;
      z[at] = Math.min(h + give, Math.max(h - give, z[at]!));
    });
    return h;
  });
  return { z, heights };
}
export interface Ground {
  /** In scene units. */
  group: THREE.Group;
  /** Whatever goes in here is measured in metres, from the middle of the square and up from its lowest point. */
  metres: THREE.Group;
  /** The ground as it is drawn now: graded, and as far towards the second surface as `morph` has it. */
  land: Land;
  /** Scene units to a metre. */
  readonly unit: number;
  cover: Cover | undefined;
  trees: Crown[];
  /** 0 dry to 1 soaked. */
  wet: THREE.IUniform<number>;
  /** New ground. `later` is a second surface for `morph` to move towards. Any photograph and trees go. */
  set(land: Land, state: string, later?: Float32Array): void;
  morph(t: number): void;
  /** Levels a round pad for each of these, cutting into the slope above it and filling below. The earlier pads go. */
  grade(pads: Pad[]): void;
  /** Puts a photograph on the ground and plants what it shows. False if it can't be had, or newer ground came first. */
  dress(url: string, state: string, at: [lon: number, lat: number], autumn?: boolean): Promise<boolean>;
  /** Fells the trees where `stands` says no, given each trunk's place and crown radius in metres. */
  thin(stands: (x: number, z: number, radius: number) => boolean): void;
  /** Draws the trees within `reach` metres of a place in full, instead of as they look from far off. */
  near(x: number, z: number, reach: number): void;
  /** Scene height at a scene position, and where a ray meets the ground. */
  high(x: number, z: number): number;
  hit(ray: THREE.Ray): THREE.Vector3 | undefined;
  /** Fades a new photograph in, once a frame. */
  step(dt: number): void;
}

/**
 * A tree of about 40 triangles: a dark core, and sprays of leaves standing out of it that carry the outline. `aspect` is
 * how many crown radii tall that form grows, so that its leaves aren't stretched. `ring` gives the core's outline and
 * `sprays` the height, distance out and droop of each.
 */
const FORMS: Record<Form, { aspect: number; rings: [height: number, radius: number][]; sprays: [height: number, out: number, size: number, droop: number][]; trunk: number }> = {
  spire: {
    aspect: 5.6,
    rings: [[0.08, 0.62], [0.5, 0.36]],
    sprays: [[0.12, 0.6, 1.15, 0.5], [0.14, 0.62, 1.1, 0.5], [0.13, 0.58, 1.15, 0.5], [0.33, 0.46, 0.98, 0.45], [0.36, 0.46, 0.94, 0.45], [0.34, 0.46, 0.96, 0.45], [0.57, 0.3, 0.74, 0.4], [0.6, 0.3, 0.72, 0.4], [0.8, 0.14, 0.52, 0.3]],
    trunk: 0.05,
  },
  pine: {
    aspect: 5.6,
    rings: [[0.52, 0.42], [0.76, 0.66]],
    sprays: [[0.53, 0.62, 1.05, 0.15], [0.57, 0.66, 1.05, 0.1], [0.62, 0.6, 1.1, 0], [0.68, 0.62, 1.05, 0], [0.74, 0.55, 1.05, -0.2], [0.8, 0.5, 1, -0.3], [0.86, 0.36, 0.95, -0.5], [0.9, 0.3, 0.9, -0.6], [0.95, 0.06, 0.95, -1.4]],
    trunk: 0.055,
  },
  cone: {
    aspect: 3.4,
    rings: [[0.05, 0.66], [0.46, 0.6]],
    sprays: [[0.16, 0.6, 1, 0.1], [0.18, 0.62, 1, 0.1], [0.17, 0.6, 1, 0.1], [0.4, 0.5, 0.95, 0], [0.42, 0.5, 0.95, 0], [0.44, 0.5, 0.95, 0], [0.66, 0.3, 0.8, -0.1], [0.7, 0.26, 0.78, -0.1], [0.88, 0.05, 0.62, -0.3]],
    trunk: 0,
  },
  round: {
    aspect: 4,
    rings: [[0.4, 0.5], [0.72, 0.8]],
    sprays: [[0.46, 0.66, 1.05, 0.2], [0.5, 0.7, 1.05, 0.1], [0.48, 0.66, 1.05, 0.2], [0.68, 0.72, 1.1, -0.2], [0.72, 0.7, 1.1, -0.2], [0.7, 0.72, 1.1, -0.2], [0.88, 0.42, 1.05, -0.8], [0.9, 0.4, 1.05, -0.8], [0.93, 0.08, 1.1, -1.45]],
    trunk: 0.06,
  },
  tall: {
    aspect: 5,
    rings: [[0.36, 0.5], [0.7, 0.78]],
    sprays: [[0.42, 0.62, 1.05, 0.2], [0.46, 0.64, 1.05, 0.1], [0.6, 0.7, 1.1, 0], [0.64, 0.68, 1.1, 0], [0.62, 0.7, 1.1, 0], [0.8, 0.52, 1.05, -0.4], [0.82, 0.5, 1.05, -0.4], [0.92, 0.26, 0.95, -0.8], [0.95, 0.08, 0.95, -1.4]],
    trunk: 0.055,
  },
  spread: {
    aspect: 1.9,
    rings: [[0.36, 0.6], [0.72, 0.8]],
    sprays: [[0.44, 0.72, 0.95, 0.2], [0.46, 0.74, 0.95, 0.1], [0.45, 0.72, 0.95, 0.2], [0.68, 0.7, 1, -0.5], [0.7, 0.68, 1, -0.5], [0.7, 0.7, 1, -0.5], [0.84, 0.4, 1, -1], [0.86, 0.38, 1, -1], [0.9, 0.06, 1.05, -1.5]],
    trunk: 0.09,
  },
};
/** `rich` is the same tree with some fifty small sprays and its main limbs, for the few that stand near the camera. */
function crownGeometry(form: Form, seed: number, rich = false): THREE.BufferGeometry {
  const { aspect, rings, trunk } = FORMS[form];
  const roll = rng(seed);
  let sprays = FORMS[form].sprays;
  if (rich) {
    // More of the same outline: what lies between two of its sprays, at half their size.
    const plan = [...sprays].sort((a, b) => a[0] - b[0]);
    const COUNT = 54;
    sprays = Array.from({ length: COUNT }, (_, i) => {
      const t = ((i + roll() * 0.8) / COUNT) ** 0.92 * (plan.length - 1);
      const k = Math.min(plan.length - 2, Math.floor(t));
      const [a, b] = [plan[k]!, plan[k + 1]!];
      const at = (j: 0 | 1 | 2 | 3) => a[j] + (b[j] - a[j]) * (t - k);
      return [at(0) + (roll() - 0.5) * 0.05, at(1) * (0.72 + roll() * 0.62), at(2) * (0.44 + roll() * 0.16), at(3) + (roll() - 0.5) * 0.7];
    });
  }
  const SEG = 6;
  const pos: number[] = [];
  const nor: number[] = [];
  const shade: number[] = [];
  const leaf: number[] = [];
  const index: number[] = [];
  const low = rings[0]![0];
  /** `y` in radii. A leaf's own place on the sprays' picture, or −1 for the core. */
  const put = (x: number, y: number, z: number, n: [number, number, number], s: number, u = -1, v = -1) => {
    const l = Math.hypot(...n) || 1;
    pos.push(x, y / aspect, z);
    // Heights are stored as shares, and instances stretch them back: normals take the opposite way.
    nor.push(n[0] / l, (n[1] / l) * aspect, n[2] / l);
    leaf.push(u, v);
    return shade.push(s) - 1;
  };
  const lit = (h: number) => 0.36 + 0.64 * clamp01((h - low + 0.04) / (1.04 - low)) ** 0.8;
  const heart = ((low + 1) / 2) * aspect;
  rings.forEach(([h, q], k) => {
    for (let i = 0; i < SEG; i++) {
      const a = ((i + (k % 2) * 0.5) / SEG) * Math.PI * 2;
      const w = q * (0.88 + roll() * 0.24) * (rich ? 0.62 : 0.88);
      put(Math.cos(a) * w, h * aspect, Math.sin(a) * w, [Math.cos(a), form === "spire" ? 0.5 : (h * aspect - heart) * 0.6, Math.sin(a)], lit(h) * (rich ? 0.34 : 0.6));
    }
  });
  const tip = put(0, aspect * (form === "spire" ? 0.97 : 0.91), 0, [0, 1, 0], 0.62);
  for (let i = 0; i < SEG; i++) {
    const n = (i + 1) % SEG;
    index.push(i, i + SEG, n, n, i + SEG, n + SEG, SEG + i, tip, SEG + n);
  }
  // Each spray turns a golden angle on from the last, so none hides behind another.
  const needle = form === "spire" || form === "pine" || form === "cone";
  sprays.forEach(([h, out, size, droop], k) => {
    const a = k * 2.399 + roll() * 0.5;
    const [ox, oz] = [Math.cos(a), Math.sin(a)];
    const mid = new THREE.Vector3(ox * out, h * aspect, oz * out);
    // The spray's plane holds the outward direction, tipped by its droop, and a line across it.
    const along = new THREE.Vector3(ox * Math.cos(droop), -Math.sin(droop), oz * Math.cos(droop));
    if (droop < -0.7) along.set(Math.cos(a + 1.2), 0.25, Math.sin(a + 1.2)).normalize();
    const across = new THREE.Vector3(-oz, (roll() - 0.5) * 0.9, ox).normalize();
    if (!needle) {
      // Broad leaves lie every way, a little more often facing the sky than not.
      const face = new THREE.Vector3(roll() - 0.5, roll() * 0.9 - 0.1, roll() - 0.5).normalize().lerp(new THREE.Vector3(ox, 0.5, oz), rich ? 0.25 : 0.42).normalize();
      along.set(roll() - 0.5, roll() - 0.5, roll() - 0.5).cross(face).normalize();
      across.crossVectors(face, along).normalize();
    }
    const w = size * (0.62 + roll() * 0.12);
    const ids = ([[-1, -1], [1, -1], [1, 1], [-1, 1]] as const).map(([i, j]) => {
      const q = mid.clone().addScaledVector(across, i * w).addScaledVector(along, j * w);
      const y = q.y - heart;
      return put(q.x, q.y, q.z, [q.x + ox * 0.35, needle && form === "spire" ? 0.55 : y * 0.62 + 0.3, q.z + oz * 0.35], lit(q.y / aspect), (needle ? 0.5 : 0) + (0.25 + i * 0.245), 0.5 + j * 0.49);
    });
    index.push(ids[0]!, ids[1]!, ids[2]!, ids[0]!, ids[2]!, ids[3]!);
  });
  if (trunk) {
    const at = pos.length / 3;
    for (const h of [-0.03, low + 0.1])
      for (let i = 0; i < 3; i++) put(Math.cos(i * 2.094) * trunk, h * aspect, Math.sin(i * 2.094) * trunk, [Math.cos(i * 2.094), 0, Math.sin(i * 2.094)], -1);
    for (let i = 0; i < 3; i++) {
      const [a, b] = [at + i, at + ((i + 1) % 3)];
      index.push(a, a + 3, b, b, a + 3, b + 3);
    }
    if (rich)
      sprays.forEach(([h, out], k) => {
        if (k % 3) return;
        // A limb leaves the trunk well below the leaves it holds up.
        const a = k * 2.399;
        const [ox, oz] = [Math.cos(a), Math.sin(a)];
        const from = Math.max(low * 0.8, h - (form === "spire" ? 0.02 : 0.16)) * aspect;
        const n = pos.length / 3;
        const thick = trunk * 0.42;
        for (const [x, y, z, w] of [[0, from, 0, thick], [ox * out, h * aspect, oz * out, thick * 0.3]] as const) {
          put(x - oz * w, y, z + ox * w, [ox, 0.6, oz], -1);
          put(x, y + w * 1.6, z, [ox, 0.9, oz], -1);
          put(x + oz * w, y, z - ox * w, [ox, 0.6, oz], -1);
        }
        for (const i of [0, 1]) index.push(n + i, n + i + 3, n + i + 1, n + i + 1, n + i + 3, n + i + 4);
      });
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(nor, 3));
  g.setAttribute("aShade", new THREE.Float32BufferAttribute(shade, 1));
  g.setAttribute("aLeaf", new THREE.Float32BufferAttribute(leaf, 2));
  g.setIndex(index);
  return g;
}
/** Two sprays side by side: broad leaves on twigs, and needles on a branch. Brightness in green, cover in alpha. */
let sprayed: THREE.CanvasTexture | undefined;
function sprayPicture(): THREE.CanvasTexture {
  if (sprayed) return sprayed;
  const S = 256;
  const c = document.createElement("canvas");
  [c.width, c.height] = [S * 2, S];
  const g = c.getContext("2d")!;
  const roll = rng(91);
  const tone = (v: number) => `rgb(${v} ${v} ${v})`;
  // Clusters of leaves: dark ones behind, light ones on top, fewer towards the edge.
  for (let layer = 0; layer < 3; layer++)
    for (let k = 0; k < 30; k++) {
      const a = roll() * 6.283;
      const d = Math.sqrt(roll()) * (106 - layer * 10);
      const [x, y] = [S / 2 + Math.cos(a) * d, S / 2 + Math.sin(a) * d];
      const cluster = 62 + layer * 46 + roll() * 60;
      for (let i = 0; i < 26; i++) {
        const [b, e] = [roll() * 6.283, Math.sqrt(roll()) * 17];
        g.fillStyle = tone(Math.round(cluster + (roll() - 0.35) * 56 - e * 1.3));
        g.beginPath();
        g.ellipse(x + Math.cos(b) * e, y + Math.sin(b) * e, 4 + roll() * 3, 2.3 + roll() * 1.6, roll() * 3.14, 0, 6.283);
        g.fill();
      }
    }
  // A branch seen from above, with its twigs swept forward and needles on every one.
  g.save();
  g.translate(S, 0);
  const twig = (x: number, y: number, dir: number, long: number, depth: number) => {
    const [ex, ey] = [x + Math.cos(dir) * long, y + Math.sin(dir) * long];
    for (let t = 0; t < 1; t += 2.1 / long) {
      const [px, py] = [x + (ex - x) * t, y + (ey - y) * t];
      for (const s of [-1, 1]) {
        g.strokeStyle = tone(Math.round(95 + roll() * 150));
        g.lineWidth = 1.7;
        g.beginPath();
        g.moveTo(px, py);
        const n = dir + s * (0.75 + roll() * 0.5);
        const l = (8 + roll() * 6) * (1 - t * 0.35);
        g.lineTo(px + Math.cos(n) * l, py + Math.sin(n) * l);
        g.stroke();
      }
    }
    if (depth) for (let t = 0.12; t < 0.95; t += 0.105) for (const s of [-1, 1]) twig(x + (ex - x) * t, y + (ey - y) * t, dir + s * (0.8 + roll() * 0.25), long * 0.5 * (1 - t * 0.72), depth - 1);
  };
  twig(S / 2, S - 4, -Math.PI / 2, S * 0.93, 1);
  for (const s of [-1, 1]) twig(S / 2, S - 6, -Math.PI / 2 + s * 0.62, S * 0.6, 1);
  g.restore();
  sprayed = new THREE.CanvasTexture(c);
  sprayed.flipY = true;
  sprayed.anisotropy = 4;
  return sprayed;
}

const linear = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const NOTHING: Overlay = { uniforms: {}, glsl: "vec3 gOver(vec3 c, vec2 map, vec3 at){ return c; }" };
/** Sunlit needles and sunlit leaves, by reflectance. */
const DARK = new THREE.Color(0.044, 0.08, 0.034);
const LIGHT = new THREE.Color(0.098, 0.172, 0.043);

export function makeGround(o: GroundOptions): Ground {
  const group = new THREE.Group();
  const metres = new THREE.Group();
  group.add(metres);
  const over = o.overlay ?? NOTHING;
  const depth = o.depth ?? 70;
  const lands = (z: Float32Array, side: number) => {
    const t = new THREE.DataTexture(z.slice() as Float32Array<ArrayBuffer>, side, side, THREE.RedFormat, THREE.FloatType);
    t.needsUpdate = true;
    return t;
  };
  const blank = new THREE.DataTexture(new Uint8Array([0, 0, 0, 255]), 1, 1);
  blank.needsUpdate = true;
  const u = {
    uLandA: { value: lands(new Float32Array(4), 2) as THREE.Texture },
    uLandB: { value: lands(new Float32Array(4), 2) as THREE.Texture },
    uMorph: { value: 0 },
    uSide: { value: 2 },
    uAcross: { value: 1 },
    uRelief: { value: 1 },
    uUnit: { value: 1 },
    uPhoto: { value: blank as THREE.Texture },
    uCover: { value: blank as THREE.Texture },
    uShown: { value: 0 },
    uWet: { value: 0 },
    uBlack: { value: new THREE.Vector3() },
    uWhite: { value: new THREE.Vector3(1, 1, 1) },
    uGain: { value: 1 },
    uFloor: { value: -depth },
    uRockA: { value: new THREE.Color() },
    uRockB: { value: new THREE.Color() },
    uRockC: { value: new THREE.Color() },
    uHard: { value: 1 },
  };

  /* ---------- The surface ---------- */
  const soil = new THREE.MeshStandardMaterial({ roughness: 0.95 });
  soil.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, u, over.uniforms);
    s.vertexShader = s.vertexShader
      .replace("#include <common>", `#include <common>\n${LAND}\nvarying vec3 vAt; varying vec3 vUpward; varying vec2 vMap;`)
      .replace(
        "#include <beginnormal_vertex>",
        `ivec2 gAt = ivec2(uv * (uSide - 1.) + .5);
float gStep = uAcross / (uSide - 1.);
vec3 objectNormal = normalize(vec3(gLand(gAt - ivec2(1,0)) - gLand(gAt + ivec2(1,0)), 2. * gStep, gLand(gAt - ivec2(0,1)) - gLand(gAt + ivec2(0,1))));`,
      )
      .replace("#include <begin_vertex>", "vec3 transformed = vec3(position.x, gLand(gAt), position.z);\nvAt = transformed; vUpward = objectNormal; vMap = uv;");
    s.fragmentShader = s.fragmentShader
      .replace(
        "#include <common>",
        `#include <common>
varying vec3 vAt; varying vec3 vUpward; varying vec2 vMap;
uniform sampler2D uPhoto; uniform sampler2D uCover; uniform float uShown; uniform float uWet; uniform vec3 uBlack; uniform vec3 uWhite; uniform float uGain; uniform float uRelief; uniform float uUnit;
float gBump; float gPool;
${NOISE}
${over.glsl}`,
      )
      .replace(
        "#include <color_fragment>",
        `#include <color_fragment>
{
  float steep = 1. - clamp(normalize(vUpward).y, 0., 1.);
  float px = max(length(dFdx(vAt.xz)), length(dFdy(vAt.xz)));
  /* Without a photograph: grass low down, thinner higher up, soil where it is steep. */
  float n = gNoise(vAt.xz * .034) * .6 + gNoise(vAt.xz * .13) * .4;
  vec3 c = mix(vec3(.115,.16,.07), vec3(.30,.27,.16), smoothstep(.1, .95, vAt.y / uRelief + (n - .5) * .35));
  c = mix(c, vec3(.27,.23,.165), smoothstep(.03, .2, steep)) * (.78 + n * .42);
  /* What the camera saw, with its haze taken out and its brightest surfaces set to those of pale concrete. */
  vec3 seen = clamp((texture2D(uPhoto, vMap).rgb - uBlack) / (uWhite - uBlack), 0., 1.15);
  seen *= uGain * (.62 - .16 * dot(seen, vec3(.333))) * vec3(1.05, 1., .93);
  /* Shadows in the photograph are lit by the sky alone and come out blue. The light here is the scene's own. */
  float shadow = 1. - smoothstep(.06, .24, dot(seen, vec3(.333)));
  float warmest = max(seen.r, seen.g);
  seen = mix(seen, vec3(mix(seen.r, warmest, .6), seen.g, min(seen.b, warmest * .8)), shadow);
  vec4 what = texture2D(uCover, vMap);
  /* Between the trees is shade, leaf litter and fern. */
  float woods = what.r * uShown;
  seen = mix(seen, seen * .42 + vec3(.012,.013,.006), woods);
  c = mix(c, seen, uShown);
  gPool = what.g * uShown;
  c = mix(c, vec3(.018,.026,.026), gPool * .85);
  /* Finer than the photograph: tufts, clods and stones, gone where they would be smaller than a pixel. */
  mat2 turn = mat2(.8, .6, -.6, .8);
  vec2 bent = vAt.xz + (vec2(gNoise(vAt.xz * .21), gNoise(vAt.xz * .21 + 31.)) - .5) * 2.2;
  float a = gNoise(turn * bent * .42), b = gNoise(turn * turn * vAt.xz * 1.5 + 7.), d = gNoise(turn * turn * turn * vAt.xz * 5.2 + 3.);
  /* Grass stands in tufts. Bare ground is smoother. */
  float tufts = mix(.42, 1., smoothstep(.0, .22, (c.g - c.r) / (c.g + .02)));
  float fa = 1. - smoothstep(.5, 1.6, px), fb = 1. - smoothstep(.16, .5, px), fd = 1. - smoothstep(.05, .16, px);
  float grain = (a - .5) * .46 * fa + (b - .5) * .62 * fb + (d - .5) * .5 * fd;
  c *= 1. + grain * tufts * (1. - gPool);
  gBump = ((a - .5) * .5 * fa + (b - .5) * .28 * fb + (d - .5) * .1 * fd) * (1. - gPool) * uUnit;
  /* Rain fills the gaps between grains, so the ground takes in light it would have scattered. */
  c = mix(c, c * c * 1.15 + c * .36, uWet * (1. - gPool));
  diffuseColor.rgb = gOver(c, vMap, vAt);
}`,
      )
      .replace(
        "#include <roughnessmap_fragment>",
        `#include <roughnessmap_fragment>
{
  float damp = uWet * (.55 + .45 * smoothstep(.35, .7, gNoise(vAt.xz * .06)));
  roughnessFactor = mix(roughnessFactor, .46, damp);
  roughnessFactor = mix(roughnessFactor, .07, gPool);
}`,
      )
      .replace("#include <normal_fragment_maps>", "#include <normal_fragment_maps>\nnormal = gBend(-vViewPosition, normal, gBump);");
  };
  const shade = new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking });
  shade.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, u);
    s.vertexShader = s.vertexShader
      .replace("#include <common>", `#include <common>\n${LAND}`)
      .replace("#include <begin_vertex>", "vec3 transformed = vec3(position.x, gLand(ivec2(uv * (uSide - 1.) + .5)), position.z);");
  };
  const top = new THREE.Mesh(new THREE.BufferGeometry(), soil);
  top.customDepthMaterial = shade;
  top.receiveShadow = top.castShadow = true;

  /* ---------- The cut sides ---------- */
  const cut = new THREE.MeshStandardMaterial({ roughness: 0.96 });
  cut.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, u);
    s.vertexShader = s.vertexShader
      .replace("#include <common>", `#include <common>\n${LAND}\nuniform float uFloor; varying vec3 vAt; varying float vDeep;`)
      .replace(
        "#include <begin_vertex>",
        `float gTop = gLand(ivec2(uv * (uSide - 1.) + .5));
vec3 transformed = vec3(position.x, mix(uFloor, gTop, position.y), position.z);
vAt = transformed; vDeep = gTop - transformed.y;`,
      );
    s.fragmentShader = s.fragmentShader
      .replace(
        "#include <common>",
        `#include <common>
varying vec3 vAt; varying float vDeep; uniform vec3 uRockA; uniform vec3 uRockB; uniform vec3 uRockC; uniform float uHard; uniform float uUnit; uniform float uWet;
float gBump;
${NOISE}`,
      )
      .replace(
        "#include <color_fragment>",
        `#include <color_fragment>
{
  float along = vAt.x + vAt.z;
  vec2 p = vec2(along, vAt.y);
  float px = max(length(dFdx(vAt)), length(dFdy(vAt)));
  /* Several sizes of roughness, turned against one another and bent so that no grid shows, each gone before it is as fine as a pixel. */
  vec2 q = p + (vec2(gNoise(p * .043), gNoise(p * .043 + 17.)) - .5) * 15.;
  mat2 turn = mat2(.8, .6, -.6, .8);
  float r1 = gNoise(turn * q * .071), r2 = gNoise(turn * turn * q * .19 + 3.), r3 = gNoise(turn * turn * turn * q * .47 + 7.), r4 = gNoise(turn * q * 1.27 + 11.);
  float f2 = 1. - smoothstep(1.1, 3., px), f3 = 1. - smoothstep(.45, 1.2, px), f4 = 1. - smoothstep(.16, .45, px);
  float rough = .5 + (r1 - .5) * .5 + (r2 - .5) * .36 * f2 + (r3 - .5) * .3 * f3 + (r4 - .5) * .24 * f4;
  /* Soil a few metres deep, over rock weathered at its top. */
  float soilDepth = 3.2 + 4.2 * gNoise(vec2(along * .011, 3.)) + 1.2 * gNoise(vec2(along * .09, 8.));
  float dark = 1. - smoothstep(.35, .9, vDeep + (rough - .5) * .5);
  vec3 earth = mix(vec3(.21,.145,.085), vec3(.30,.215,.13), rough);
  earth = mix(earth, vec3(.055,.04,.026), dark);
  /* Beds between half a metre and several metres thick, dipping gently, each its own shade. */
  float h = vAt.y - vAt.x * .012 + vAt.z * .007 + (gNoise(vec2(along * .006, 1.)) - .5) * 5.;
  float bed = h / 6.2 + gNoise(vec2(h * .07, 5.)) * 2.8;
  float id = floor(bed), in01 = fract(bed);
  float pick = gHash(vec2(id, 11.));
  vec3 rock = pick < .4 ? uRockA : pick < .72 ? uRockB : uRockC;
  rock *= .78 + .44 * gHash(vec2(id, 4.));
  /* Thin partings inside a bed, a shadowed joint at its foot, and upright cracks that stop at the next one. */
  float near = 1. - smoothstep(.45, 1.5, px);
  float thin = mix(.5, gNoise(vec2(along * .02 + id * 9. + r1 * 2., h * 1.9 + r2 * 1.6)), 1. - smoothstep(.14, .5, px));
  float joint = smoothstep(.0, .09, in01);
  float crackAt = fract(along / (9. + 17. * gHash(vec2(id, 2.))) + gHash(vec2(id, 7.)) + (rough - .5) * .08);
  float crack = mix(1., smoothstep(.0, .02, abs(crackAt - .5)), near);
  rock *= (.76 + .4 * thin) * mix(1., mix(.58, 1., joint) * mix(.6, 1., crack), uHard) * (.62 + .76 * rough);
  /* Water seeping out along the joints has stained the face below them. */
  rock *= 1. - .3 * smoothstep(.55, .85, gNoise(vec2(along * .13 + r2, vAt.y * .018 + id))) * smoothstep(1., .2, in01);
  float into = smoothstep(-.8, 1.4, vDeep - soilDepth + (rough - .5) * 2.4);
  vec3 c = mix(earth, rock, into);
  gBump = ((r2 - .5) * 1.2 * f2 + (r3 - .5) * .6 * f3 + (r4 - .5) * .22 * f4 + (thin - .5) * .3) * uUnit;
  c *= 1. - .28 * uWet;
  diffuseColor.rgb = c;
}`,
      )
      .replace("#include <normal_fragment_maps>", "#include <normal_fragment_maps>\nnormal = gBend(-vViewPosition, normal, gBump);");
  };
  const wall = new THREE.Mesh(new THREE.BufferGeometry(), cut);
  wall.receiveShadow = true;
  top.frustumCulled = wall.frustumCulled = false;
  metres.add(top, wall);

  /* ---------- What grows on it ---------- */
  const leaves = new THREE.MeshStandardMaterial({ roughness: 0.78, side: THREE.DoubleSide });
  const standing = "attribute float aStand; attribute float aShade; attribute vec2 aLeaf; uniform float uShown;";
  const spray = { uSpray: { value: typeof document === "undefined" ? null : sprayPicture() } };
  leaves.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, u, spray, over.uniforms);
    s.vertexShader = s.vertexShader
      .replace("#include <common>", `#include <common>\n${standing}\nuniform float uAcross; varying vec2 vSpray; varying float vShade; varying vec3 vLeaf; varying vec3 vTree; varying vec2 vMap;`)
      .replace(
        "#include <begin_vertex>",
        `vec3 transformed = position * aStand * uShown * (2. - uShown);
vShade = aShade; vSpray = aLeaf;
vTree = instanceMatrix[3].xyz;
vMap = vTree.xz / uAcross + .5;
vLeaf = (instanceMatrix * vec4(position, 0.)).xyz + fract(vTree) * 60.;`,
      );
    s.fragmentShader = s.fragmentShader
      .replace(
        "#include <common>",
        `#include <common>
varying float vShade; varying vec2 vSpray; varying vec3 vLeaf; varying vec3 vTree; varying vec2 vMap; uniform sampler2D uSpray; uniform float uWet; uniform float uUnit;
float gBump;
${NOISE}
/* Two slices, neither lying along the ground or a wall, so nothing smears. */
float gLeaves(vec3 p, float k){ p *= k; return gNoise(vec2(p.x + .62 * p.y, p.z - .55 * p.y)) * .55 + gNoise(vec2(p.x * .7 - p.y * .8 + 3.1, p.z * .6 + p.y * .7 + p.x * .3 + 7.7)) * .45; }
#define LEAF
${over.glsl}`,
      )
      .replace(
        "#include <color_fragment>",
        `#include <color_fragment>
{
  float px = max(length(dFdx(vLeaf)), length(dFdy(vLeaf)));
  float big = gLeaves(vLeaf, .5), mid = gLeaves(vLeaf, 1.6), small = gLeaves(vLeaf, 4.2);
  float fm = 1. - smoothstep(.25, .9, px), fs = 1. - smoothstep(.08, .28, px);
  float clump = big * .45 + mix(.5, mid, fm) * .33 + mix(.5, small, fs) * .22;
  /* Texels to a pixel, taken before any branch. */
  vec2 texel = vSpray * vec2(512., 256.);
  float level = max(0., .5 * log2(max(dot(dFdx(texel), dFdx(texel)), dot(dFdy(texel), dFdy(texel)))));
  vec4 pic = texture2D(uSpray, vSpray);
  gBump = 0.;
  if (vShade < 0.) diffuseColor.rgb = vec3(.052,.045,.036) * (.6 + .8 * clump);
  else {
    float leafy = .5;
    if (vSpray.x >= 0.) {
      /* Averaging the picture down thins the leaves out, so what is far off is counted as thicker. */
      if (pic.a * (1. + level * .3) < .5) discard;
      leafy = pic.g / max(pic.a, .3);
    }
    /* Where two clumps meet there is a gap, and the gap is dark. */
    float gap = smoothstep(.36, .6, clump);
    if (vSpray.x < 0.) {
      float facing = abs(dot(normalize(vNormal), normalize(vViewPosition)));
      if (facing < .5 * (1. - gap)) discard;
    }
    diffuseColor.rgb *= vShade * (.4 + 1.1 * leafy) * (.42 + 1.12 * gap);
    gBump = (big * 1.3 + mix(.5, mid, fm) * .7 + mix(.5, small, fs) * .22) * uUnit;
    diffuseColor.rgb *= 1. - .2 * uWet;
    diffuseColor.rgb = gOver(diffuseColor.rgb, vMap, vTree);
  }
}`,
      )
      .replace("#include <roughnessmap_fragment>", "#include <roughnessmap_fragment>\nroughnessFactor = mix(roughnessFactor, .5, uWet);")
      /* Both faces of a spray are lit as the outside of the crown it belongs to. */
      .replace("#include <normal_fragment_begin>", "#include <normal_fragment_begin>\nnormal = normalize(vNormal);")
      .replace("#include <normal_fragment_maps>", "#include <normal_fragment_maps>\nnormal = gBend(-vViewPosition, normal, gBump);");
  };
  const leafShade = new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking });
  leafShade.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, spray, { uShown: u.uShown });
    s.vertexShader = s.vertexShader
      .replace("#include <common>", `#include <common>\n${standing}\nvarying vec2 vSpray;`)
      .replace("#include <begin_vertex>", "vec3 transformed = position * aStand * uShown * (2. - uShown);\nvSpray = aLeaf;");
    s.fragmentShader = s.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying vec2 vSpray; uniform sampler2D uSpray;")
      .replace("#include <map_fragment>", "if (vSpray.x >= 0. && texture2D(uSpray, vSpray).a < .5) discard;");
  };
  const woods = new THREE.Group();
  const close = new THREE.Group();
  metres.add(woods, close);
  let stands: (x: number, z: number, radius: number) => boolean = () => true;
  let spot: [x: number, z: number, reach: number] = [0, 0, 0];
  const empty = (g: THREE.Group) => {
    for (const m of g.children as THREE.InstancedMesh[]) {
      m.geometry.dispose();
      m.dispose();
    }
    g.clear();
  };
  /** Which trees stand, and which of them are drawn in full. */
  const sort = () => {
    empty(close);
    const within = (t: Crown) => (t.x - spot[0]) ** 2 + (t.z - spot[1]) ** 2 < spot[2] ** 2;
    const m4 = new THREE.Matrix4();
    const c = new THREE.Color();
    for (const m of woods.children as THREE.InstancedMesh[]) {
      const a = m.geometry.getAttribute("aStand") as THREE.InstancedBufferAttribute;
      const full: number[] = [];
      (m.userData.trees as Crown[]).forEach((t, i) => {
        const up = stands(t.x, t.z, t.radius) && Math.abs(heightAt(ground.land, t.x, t.z) - heightAt(natural, t.x, t.z)) < 0.4;
        const by = up && spot[2] > 0 && within(t);
        a.array[i] = up && !by ? 1 : 0;
        if (by) full.push(i);
      });
      a.needsUpdate = true;
      if (!full.length) continue;
      const g = shapeOf(m.userData.form as Form, true).clone();
      g.setAttribute("aStand", new THREE.InstancedBufferAttribute(new Float32Array(full.length).fill(1), 1));
      const im = new THREE.InstancedMesh(g, leaves, full.length);
      full.forEach((i, k) => {
        m.getMatrixAt(i, m4);
        im.setMatrixAt(k, m4);
        m.getColorAt(i, c);
        im.setColorAt(k, c);
      });
      im.customDepthMaterial = leafShade;
      im.castShadow = im.receiveShadow = true;
      im.frustumCulled = false;
      close.add(im);
    }
  };
  const shapes = new Map<string, THREE.BufferGeometry>();
  const shapeOf = (form: Form, rich: boolean) => {
    const id = form + rich;
    if (!shapes.has(id)) shapes.set(id, crownGeometry(form, 40 + form.length * 7, rich));
    return shapes.get(id)!;
  };
  const plant = (trees: Crown[]) => {
    empty(woods);
    const m4 = new THREE.Matrix4();
    const q = new THREE.Quaternion();
    const up = new THREE.Vector3(0, 1, 0);
    const c = new THREE.Color();
    const roll = rng(17);
    for (const form of Object.keys(FORMS) as Form[]) {
      const some = trees.filter((t) => t.kind.form === form);
      if (!some.length) continue;
      const g = shapeOf(form, false).clone();
      g.setAttribute("aStand", new THREE.InstancedBufferAttribute(new Float32Array(some.length).fill(1), 1));
      const im = new THREE.InstancedMesh(g, leaves, some.length);
      im.customDepthMaterial = leafShade;
      some.forEach((t, i) => {
        q.setFromAxisAngle(up, roll() * 6.283);
        im.setMatrixAt(i, m4.compose(new THREE.Vector3(t.x, heightAt(ground.land, t.x, t.z), t.z), q, new THREE.Vector3(t.radius * (0.92 + roll() * 0.2), t.height, t.radius * (0.92 + roll() * 0.2))));
        // The photograph's own green, brought up to what a sunlit leaf returns: half of any canopy it sees is shadow.
        const conifer = needles(t.kind);
        const [r, gr, b] = t.tint.map((v) => linear(v) * 0.74) as [number, number, number];
        const l = Math.max(0.012, (r + gr * 1.6 + b) / 3.6);
        const lift = Math.min(6, (conifer ? 0.062 : 0.125) / l);
        c.setRGB(r * lift, gr * lift, b * lift);
        c.lerp(conifer ? DARK : LIGHT, 0.55);
        // Some a little yellower, some a little deeper, as trees of one kind are.
        const warm = (roll() - 0.5) * 0.24;
        c.setRGB(c.r * (1.32 + warm), c.g * 0.97, c.b * (0.62 - warm * 0.5)).multiplyScalar(0.82 + roll() * 0.36);
        im.setColorAt(i, c);
      });
      im.castShadow = im.receiveShadow = true;
      im.frustumCulled = false;
      im.userData = { trees: some, form };
      woods.add(im);
    }
    sort();
  };

  let turn = 0;
  let unit = 1;
  /** The ground before anything was graded into it. */
  let natural: Land = { side: 2, across: 1, z: new Float32Array(4) };
  /** The second surface, if there is one. */
  let after: Float32Array | undefined;
  const ground: Ground = {
    group,
    metres,
    land: natural,
    get unit() {
      return unit;
    },
    cover: undefined,
    trees: [],
    wet: u.uWet,
    set(land, state, later) {
      turn++;
      const fresh = land.side !== ground.land.side || land.across !== ground.land.across;
      ground.land = natural = land;
      after = later;
      if (later) ground.land = { ...land, z: land.z.slice() };
      u.uMorph.value = 0;
      ground.cover = undefined;
      ground.trees = [];
      plant([]);
      u.uShown.value = 0;
      unit = o.span / land.across;
      let relief = 0;
      for (const z of [land.z, later ?? []]) for (const v of z) relief = Math.max(relief, v);
      metres.scale.setScalar(unit);
      metres.position.y = (-relief / 2) * unit;
      u.uUnit.value = unit;
      u.uRelief.value = Math.max(1, relief);
      u.uSide.value = land.side;
      u.uAcross.value = land.across;
      u.uLandA.value.dispose();
      u.uLandB.value.dispose();
      u.uLandA.value = lands(land.z, land.side);
      u.uLandB.value = lands(later ?? land.z, land.side);
      const under = beds(state);
      for (const [i, k] of (["uRockA", "uRockB", "uRockC"] as const).entries()) u[k].value.set(under.rock[i]!).multiplyScalar(0.8);
      u.uHard.value = under.hard;
      if (!fresh) return;
      /* The grid: flat, and raised in the shader. */
      const skip = o.coarse ? 2 : 1;
      const n = Math.floor((land.side - 1) / skip) + 1;
      const pos = new Float32Array(n * n * 3);
      const uv = new Float32Array(n * n * 2);
      const index = new Uint32Array((n - 1) * (n - 1) * 6);
      let k = 0;
      for (let j = 0; j < n; j++)
        for (let i = 0; i < n; i++) {
          const at = j * n + i;
          const [s, t] = [i / (n - 1), j / (n - 1)];
          pos.set([(s - 0.5) * land.across, 0, (t - 0.5) * land.across], at * 3);
          uv.set([s, t], at * 2);
          if (i < n - 1 && j < n - 1) {
            index.set([at, at + n, at + 1, at + 1, at + n, at + n + 1], k);
            k += 6;
          }
        }
      top.geometry.dispose();
      top.geometry = new THREE.BufferGeometry();
      top.geometry.setAttribute("position", new THREE.BufferAttribute(pos, 3));
      top.geometry.setAttribute("normal", new THREE.BufferAttribute(new Float32Array(n * n * 3), 3));
      top.geometry.setAttribute("uv", new THREE.BufferAttribute(uv, 2));
      top.geometry.setIndex(new THREE.BufferAttribute(index, 1));
      const wp: number[] = [];
      const wn: number[] = [];
      const wu: number[] = [];
      const wi: number[] = [];
      for (const [x0, z0, x1, z1] of [[0, 0, 1, 0], [1, 0, 1, 1], [1, 1, 0, 1], [0, 1, 0, 0]] as const) {
        const [nx, nz] = [z1 - z0, x0 - x1];
        for (let i = 0; i < n; i++) {
          const [s, t] = [x0 + ((x1 - x0) * i) / (n - 1), z0 + ((z1 - z0) * i) / (n - 1)];
          for (const y of [1, 0]) {
            wp.push((s - 0.5) * land.across, y, (t - 0.5) * land.across);
            wn.push(nx, 0, nz);
            wu.push(s, t);
          }
          const at = wp.length / 3 - 2;
          if (i < n - 1) wi.push(at, at + 2, at + 1, at + 1, at + 2, at + 3);
        }
      }
      wall.geometry.dispose();
      wall.geometry = new THREE.BufferGeometry();
      wall.geometry.setAttribute("position", new THREE.Float32BufferAttribute(wp, 3));
      wall.geometry.setAttribute("normal", new THREE.Float32BufferAttribute(wn, 3));
      wall.geometry.setAttribute("uv", new THREE.Float32BufferAttribute(wu, 2));
      wall.geometry.setIndex(wi);
    },
    morph(t) {
      u.uMorph.value = t;
      if (!after) return;
      const { z } = ground.land;
      for (let i = 0; i < z.length; i++) z[i] = natural.z[i]! + (after[i]! - natural.z[i]!) * t;
    },
    grade(pads) {
      ground.land = { ...natural, z: graded(natural, pads).z };
      for (const k of ["uLandA", "uLandB"] as const) {
        (u[k].value.image as { data: Float32Array }).data.set(ground.land.z);
        u[k].value.needsUpdate = true;
      }
    },
    async dress(url, state, at, autumn = false) {
      const mine = turn;
      const got = await fetch(url).catch(() => undefined);
      if (!got?.ok) return false;
      const image = await createImageBitmap(await got.blob()).catch(() => undefined);
      if (!image || mine !== turn) return false;
      const canvas = document.createElement("canvas");
      [canvas.width, canvas.height] = [image.width, image.height];
      const flat = canvas.getContext("2d", { willReadFrequently: true })!;
      flat.drawImage(image, 0, 0);
      const { data } = flat.getImageData(0, 0, image.width, image.height);
      const seen = await slowly(covering(data, image.width, natural, autumn));
      const trees = mine === turn && (await slowly(planting(seen, kinds(state, at), ground.land.across, o.most)));
      if (!trees || mine !== turn) return false;
      const photo = new THREE.CanvasTexture(canvas);
      photo.colorSpace = THREE.SRGBColorSpace;
      photo.anisotropy = 8;
      photo.flipY = false;
      const pic = new Uint8Array(seen.side * seen.side * 4);
      for (let i = 0; i < seen.trees.length; i++) pic.set([seen.trees[i]!, seen.water[i]!, 0, 255], i * 4);
      const map = new THREE.DataTexture(pic, seen.side, seen.side);
      map.magFilter = THREE.LinearFilter;
      map.minFilter = THREE.LinearMipmapLinearFilter;
      map.generateMipmaps = true;
      map.needsUpdate = true;
      for (const k of ["uPhoto", "uCover"] as const) if (u[k].value !== blank) u[k].value.dispose();
      u.uPhoto.value = photo;
      u.uCover.value = map;
      u.uBlack.value.set(...(seen.black.map((v) => linear(v / 255)) as [number, number, number]));
      u.uWhite.value.set(...(seen.white.map((v) => linear(v / 255)) as [number, number, number]));
      // Where the brightest thing in sight is dry grass, taking it for concrete would bleach the whole square. Land as a
      // whole returns about a quarter of the light at most, bare desert included.
      const [dark, pale] = [u.uBlack.value, u.uWhite.value].map((v) => (v.x + v.y + v.z) / 3) as [number, number];
      let [mean, n] = [0, 0];
      for (let i = 0; i < data.length; i += 4 * 97) {
        const l = Math.min(1.15, Math.max(0, ((linear(data[i]! / 255) + linear(data[i + 1]! / 255) + linear(data[i + 2]! / 255)) / 3 - dark) / (pale - dark)));
        mean += l * (0.62 - 0.16 * l);
        n++;
      }
      u.uGain.value = Math.min(1, 0.25 / (mean / n));
      ground.cover = seen;
      ground.trees = trees;
      plant(trees);
      image.close();
      return true;
    },
    thin(fn) {
      stands = fn;
      sort();
    },
    near(x, z, reach) {
      spot = [x, z, reach];
      sort();
    },
    high: (x, z) => heightAt(ground.land, x / unit, z / unit) * unit + metres.position.y,
    hit(ray) {
      const from = ray.origin.clone();
      from.y -= metres.position.y;
      const p = meet(ground.land, from.divideScalar(unit), ray.direction);
      if (!p) return;
      p.multiplyScalar(unit);
      p.y += metres.position.y;
      return p;
    },
    step(dt) {
      if (ground.cover) u.uShown.value = Math.min(1, u.uShown.value + dt / 0.7);
    },
  };
  return ground;
}
/** Runs a long job a few milliseconds at a time, so the page never catches on it. */
async function slowly<T>(job: Generator<void, T>): Promise<T> {
  for (;;) {
    const from = performance.now();
    while (performance.now() - from < 9) {
      const r = job.next();
      if (r.done) return r.value;
    }
    await new Promise((go) => setTimeout(go, 0));
  }
}
