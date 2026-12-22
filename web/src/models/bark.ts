/**
 * Bark, by species, as height and colour over a patch that repeats round a stem and along it. trees.ts paints it.
 * Looks: Silvics of North America and state extension services' tree guides.
 */
import { clamp01, rng, smoothstep } from "./maths";

const TAU = Math.PI * 2;
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

export type Rgb = [number, number, number];

export interface Bark {
  /** Metres of bark in one repeat, round the stem and along it. */
  tile: [number, number];
  /** Height, where the colour falls between ridge and high tone, and how much of the accent shows; all 0 to 1 and tiling. */
  relief(u: number, v: number): [height: number, tone: number, accent: number];
  /** Fissure, ridge, weathered ridge, and fresh or lichened patches. */
  tone: [string, string, string, string];
  depth: number;
}
/** Tiling cell noise: distances to the nearest two seeds and the nearest one's own number. */
function cells(nx: number, ny: number, seed: number) {
  const r = rng(seed);
  const p = Float32Array.from({ length: nx * ny * 3 }, r);
  return (u: number, v: number): [d1: number, d2: number, id: number] => {
    const [fx, fy] = [u * nx, v * ny];
    const [cx, cy] = [Math.floor(fx), Math.floor(fy)];
    let d1 = 9;
    let d2 = 9;
    let id = 0;
    for (let j = -1; j <= 1; j++)
      for (let i = -1; i <= 1; i++) {
        const k = ((((cy + j) % ny) + ny) % ny) * nx + ((((cx + i) % nx) + nx) % nx);
        const dx = cx + i + p[k * 3]! - fx;
        const dy = cy + j + p[k * 3 + 1]! - fy;
        const d = Math.sqrt(dx * dx + dy * dy);
        if (d < d1) {
          d2 = d1;
          d1 = d;
          id = p[k * 3 + 2]!;
        } else if (d < d2) d2 = d;
      }
    return [d1, d2, id];
  };
}
/** Gradient noise that tiles over the unit square, about −1 to 1. `fu` and `fv` are whole waves across it. */
function rolling(seed: number) {
  const r = rng(seed);
  const g = Float32Array.from({ length: 8192 }, () => r() * TAU).map((a, i) => (i & 1 ? Math.sin(a) : Math.cos(a)));
  for (let i = 0; i < 8192; i += 2) {
    const l = Math.hypot(g[i]!, g[i + 1]!) || 1;
    g[i] = g[i]! / l;
    g[i + 1] = g[i + 1]! / l;
  }
  // Written without small arrays or inner functions: this runs tens of millions of times, and Safari makes each of those.
  const slot = (cx: number, cy: number, salt: number) => (((cx * 73856093) ^ (cy * 19349663) ^ (salt * 83492791)) & 4095) * 2;
  const one = (x: number, y: number, px: number, py: number, salt: number) => {
    const ix = Math.floor(x);
    const iy = Math.floor(y);
    const fx = x - ix;
    const fy = y - iy;
    const x0 = ((ix % px) + px) % px;
    const y0 = ((iy % py) + py) % py;
    const x1 = x0 + 1 === px ? 0 : x0 + 1;
    const y1 = y0 + 1 === py ? 0 : y0 + 1;
    const a = slot(x0, y0, salt);
    const b = slot(x1, y0, salt);
    const c = slot(x0, y1, salt);
    const d = slot(x1, y1, salt);
    const sx = fx * fx * fx * (fx * (fx * 6 - 15) + 10);
    const sy = fy * fy * fy * (fy * (fy * 6 - 15) + 10);
    const p = g[a]! * fx + g[a + 1]! * fy;
    const q = g[b]! * (fx - 1) + g[b + 1]! * fy;
    const e = g[c]! * fx + g[c + 1]! * (fy - 1);
    const f = g[d]! * (fx - 1) + g[d + 1]! * (fy - 1);
    const lo = p + (q - p) * sx;
    return (lo + (e + (f - e) * sx - lo) * sy) * 1.5;
  };
  return (u: number, v: number, fu: number, fv: number, octaves = 3, salt = 0) => {
    let s = 0;
    let a = 1;
    let total = 0;
    for (let o = 0; o < octaves; o++) {
      const k = 1 << o;
      s += one(u * fu * k, v * fv * k, fu * k, fv * k, salt * 16 + o) * a;
      total += a;
      a *= 0.55;
    }
    return s / total;
  };
}
/** Bark that comes off in leaves: a smooth height cut into thin steps, each with a sharp edge. */
const flakes = (x: number, layers: number) => {
  const k = x * layers;
  const f = Math.floor(k);
  return (f + smoothstep(0, 0.16, k - f) * 0.8 + 0.2 * (k - f)) / layers;
};
/**
 * Plates, scales or blocks parted by seams, each built of thin leaves of bark. `grid` is how many there are across and
 * along one repeat, `wander` how far their edges stray, `seam` how wide the gaps are at least and how much wider they get,
 * `run` how far neighbours run together, `layers` how many leaves a plate has and `lip` how high their loose edges stand.
 */
const plated =
  (o: { seed: number; grid: [number, number]; tile: Bark["tile"]; tone: Bark["tone"]; depth: number; wander: [number, number]; seam: [number, number]; run: number; layers: number; lip: number; grain: [number, number, number]; patch: number }) => (): Bark => {
    const [plate, n] = [cells(o.grid[0], o.grid[1], o.seed), rolling(o.seed + 1)];
    const [gu, gv] = o.grid;
    return {
      tile: o.tile, tone: o.tone, depth: o.depth,
      relief(u, v) {
        const [x, y] = [u + n(u, v, gu, gv, 4, 1) * o.wander[0], v + n(u, v, gu, gv + 1, 4, 2) * o.wander[1]];
        const [a, b, id] = plate(x, y);
        const open = clamp01(0.55 + 1.1 * n(u, v, 5, 4, 2, 3));
        const top = lerp(1, smoothstep(0, o.seam[0] + o.seam[1] * open, b - a), 1 - o.run + o.run * open);
        const leaf = flakes(clamp01(0.5 + 0.6 * n(x, y, gu, gv, 4, 4) + (id - 0.5) * 0.4), o.layers);
        const grain = n(x, y, o.grain[0], o.grain[1], 2, 5);
        return [
          clamp01(top * (1 - o.lip + o.lip * leaf) * 0.94 + grain * o.grain[2]),
          clamp01(leaf * 0.7 + (id - 0.5) * 0.35 + grain * 0.35 + n(u, v, 4, 4, 2, 6) * 0.4 + 0.15),
          smoothstep(0.12, 0.6, n(x, y, 7, 8, 3, 7)) * top * o.patch,
        ];
      },
    };
  };
/** Narrow ridges that part and rejoin round long diamond hollows. `ridge` is how many cross a repeat, and how many times one parts along it. */
const woven =
  (o: { seed: number; ridge: [number, number]; tile: Bark["tile"]; tone: Bark["tone"]; depth: number; sharp: [number, number]; grain: [number, number, number]; patch: number }) => (): Bark => {
    const n = rolling(o.seed);
    const [ru, rv] = o.ridge;
    return {
      tile: o.tile, tone: o.tone, depth: o.depth,
      relief(u, v) {
        const [x, y] = [u + n(u, v, 5, 5, 4, 1) * 0.04, v + n(u, v, 6, 5, 3, 2) * 0.03];
        const weave = Math.abs(n(x, y, ru, rv, 2, 3)) + 0.25 * Math.abs(n(x, y, ru * 2 + 1, rv * 2, 2, 4));
        const top = smoothstep(o.sharp[0], o.sharp[1], weave);
        const grain = n(x, v, o.grain[0], o.grain[1], 3, 5);
        return [clamp01(0.06 + top * 0.8 + grain * o.grain[2]), clamp01(0.2 + 0.45 * top + grain * 0.6 + n(u, v, 4, 4, 2, 6) * 0.5), smoothstep(0.1, 0.6, n(u, v, 7, 6, 3, 7)) * o.patch];
      },
    };
  };
/** Bark that never breaks up: smooth, with pores across it and scars where limbs were shed. Each mark's figures are how many there are across and along a repeat, how far each reaches and the share of places that have one. */
const smooth =
  (o: { seed: number; tile: Bark["tile"]; tone: Bark["tone"]; depth: number; dash: [number, number, number, number]; scar: [number, number, number, number]; mottle: number }) => (): Bark => {
    const [dash, scar, n] = [cells(o.dash[0], o.dash[1], o.seed), cells(o.scar[0], o.scar[1], o.seed + 2), rolling(o.seed + 1)];
    return {
      tile: o.tile, tone: o.tone, depth: o.depth,
      relief(u, v) {
        const [x, y] = [u + n(u, v, 6, 9, 3, 1) * 0.02, v + n(u, v, 6, 9, 3, 2) * 0.012];
        const mark = ([d, , id]: [number, number, number], reach: number, share: number) => (id < share ? smoothstep(reach, reach * 0.45, d) : 0);
        const cut = Math.max(mark(dash(x, y), o.dash[2], o.dash[3]) * 0.85, mark(scar(x + n(u, v, 9, 9, 3, 6) * 0.03, y + n(u, v, 9, 9, 3, 7) * 0.02), o.scar[2], o.scar[3]));
        const skin = 0.78 + 0.16 * n(u, v, 5, 8, 4, 3);
        return [clamp01(skin * (1 - cut)), clamp01(0.55 + 0.7 * n(u, v, 4, 7, 4, 4)), smoothstep(0.14, 0.5, n(u, v, 3, 6, 4, 5)) * o.mottle];
      },
    };
  };
/** Fibrous bark that peels lengthwise in strips, so many across a repeat. `gap` is how deep the lines between them go. */
const strips =
  (o: { seed: number; across: number; tile: Bark["tile"]; tone: Bark["tone"]; depth: number; gap?: number }) => (): Bark => {
    const n = rolling(o.seed);
    return {
      tile: o.tile, tone: o.tone, depth: o.depth,
      relief(u, v) {
        const x = u + n(u, v, 3, 3, 3, 1) * 0.05;
        const strip = Math.abs(n(x, v, o.across, 2, 2, 2));
        const fibre = n(x, v, o.across * 5, 5, 2, 3);
        const lift = flakes(clamp01(0.5 + 0.7 * n(x, v, o.across + 3, 3, 3, 4)), 5);
        return [clamp01(lerp(1, smoothstep(0, 0.2, strip), o.gap ?? 1) * (0.3 + 0.6 * lift) + fibre * 0.12), clamp01(lift * 0.85 + n(u, v, 5, 4, 3, 5) * 0.6 + fibre * 0.3), smoothstep(0.05, 0.5, n(x, v, o.across, 3, 3, 6)) * 0.85];
      },
    };
  };

export const BARK = {
  // Broad, irregular plates, flat on top and built of papery flakes; cinnamon where a flake has just come away.
  loblolly: () => {
    const [plate, n] = [cells(4, 5, 3), rolling(5)];
    return {
      tile: [0.6, 1.25], tone: ["#3b2c24", "#7d6353", "#9c8574", "#a4664a"], depth: 3.6,
      relief(u, v) {
        const [x, y] = [u + n(u, v, 4, 4, 4, 1) * 0.085, v + n(u, v, 4, 5, 4, 2) * 0.05];
        const [a, b, id] = plate(x, y);
        // Seams open and close along their length, so plates run together here and there.
        const open = clamp01(0.55 + 1.1 * n(u, v, 5, 4, 2, 3));
        const top = lerp(1, smoothstep(0, 0.1 + 0.26 * open, b - a), 0.35 + 0.65 * open);
        const skin = flakes(clamp01(0.5 + 0.55 * n(x, y, 6, 7, 4, 4) + (id - 0.5) * 0.35), 7);
        const grain = n(u, v, 40, 64, 2, 5);
        return [clamp01(top * (0.42 + 0.52 * skin) + grain * 0.05), clamp01(skin * 1.1 - 0.1 + grain * 0.3), smoothstep(0.1, 0.55, n(x, y, 7, 9, 3, 6)) * top * 0.75];
      },
    };
  },
  // Thin, fibrous strips that peel lengthwise, red-brown beneath and weathering to grey.
  redcedar: () => {
    const n = rolling(9);
    return {
      tile: [0.42, 1.15], tone: ["#3d2a21", "#7a5a48", "#a3968a", "#8c5238"], depth: 3,
      relief(u, v) {
        const x = u + n(u, v, 3, 3, 3, 1) * 0.045;
        const strip = Math.abs(n(x, v, 10, 2, 2, 2));
        const fibre = n(x, v, 52, 5, 2, 3);
        const lift = flakes(clamp01(0.5 + 0.7 * n(x, v, 14, 3, 3, 4)), 5);
        return [clamp01(smoothstep(0, 0.2, strip) * (0.3 + 0.6 * lift) + fibre * 0.13), clamp01(lift * 0.9 + n(u, v, 5, 4, 3, 5) * 0.6 + fibre * 0.35), smoothstep(0.05, 0.5, n(x, v, 9, 3, 3, 6)) * 0.85];
      },
    };
  },
  // Deep, irregular furrows between narrow, rounded, corky ridges.
  sweetgum: () => {
    const [ridge, n] = [cells(12, 4, 22), rolling(21)];
    return {
      tile: [0.55, 1.1], tone: ["#443b32", "#776c5e", "#9d9384", "#8d7a62"], depth: 4.2,
      relief(u, v) {
        const [x, y] = [u + n(u, v, 7, 6, 4, 1) * 0.045, v + n(u, v, 7, 5, 3, 2) * 0.06];
        const [a, b, id] = ridge(x, y);
        const furrow = Math.abs(n(x, y, 8, 2, 3, 3));
        const top = smoothstep(0, 0.5, b - a) * lerp(0.4, 1, smoothstep(0, 0.3, furrow));
        const lump = n(x, y, 26, 24, 3, 5);
        return [clamp01(top * (0.72 + 0.25 * id) + lump * 0.2), clamp01(id * 0.45 + lump * 0.8 + n(u, v, 4, 5, 2, 6) * 0.5 + 0.15), smoothstep(0.1, 0.6, n(x, y, 8, 6, 3, 7)) * 0.5];
      },
    };
  },
  // Flat-topped ridges that part and rejoin round long diamonds, pale grey in the furrows as well as on them.
  poplar: () => {
    const n = rolling(31);
    return {
      tile: [0.55, 1.35], tone: ["#575045", "#7c7466", "#9f988a", "#b0ac9e"], depth: 4.6,
      relief(u, v) {
        const [x, y] = [u + n(u, v, 5, 5, 4, 1) * 0.045, v + n(u, v, 6, 5, 3, 2) * 0.03];
        const weave = Math.abs(n(x, y, 10, 3, 2, 3)) + 0.3 * Math.abs(n(x, y, 21, 6, 2, 4));
        const top = smoothstep(0.02, 0.48, weave);
        const grain = n(x, v, 38, 26, 3, 5);
        return [clamp01(0.1 + top * 0.75 + grain * 0.2), clamp01(0.25 + 0.4 * top + grain * 0.7 + n(u, v, 4, 4, 2, 6) * 0.5), smoothstep(0.1, 0.6, n(u, v, 7, 6, 3, 7)) * 0.6];
      },
    };
  },
  // Long, loose, overlapping scales, pale ash grey, lifting along one edge.
  whiteoak: () => {
    const [scale, n] = [cells(11, 4, 47), rolling(43)];
    return {
      tile: [0.75, 1.5], tone: ["#544c40", "#827968", "#a69f8d", "#949a84"], depth: 3.8,
      relief(u, v) {
        const [x, y] = [u + n(u, v, 7, 5, 4, 1) * 0.05, v + n(u, v, 8, 5, 4, 2) * 0.07];
        const [a, b, id] = scale(x, y);
        const open = clamp01(0.5 + 1.2 * n(u, v, 6, 4, 2, 3));
        const top = lerp(1, smoothstep(0, 0.1 + 0.3 * open, b - a), 0.3 + 0.7 * open);
        // Shingled: each scale is built of thin leaves that step down to its loose edge.
        const leaf = flakes(clamp01(0.5 + 0.6 * n(x, y, 10, 4, 3, 5) + (id - 0.5) * 0.4), 6);
        const grain = n(x, y, 48, 14, 2, 6);
        return [clamp01(top * (0.3 + 0.62 * leaf) + grain * 0.09), clamp01(leaf * 0.8 + grain * 0.4 + n(u, v, 4, 4, 2, 7) * 0.4 + 0.1), smoothstep(0.15, 0.6, n(u, v, 7, 6, 4, 8)) * 0.8];
      },
    };
  },
  // Dark and deeply furrowed, checked across into small blocks, with grey crusts of lichen.
  liveoak: () => {
    const [block, n] = [cells(12, 7, 51), rolling(53)];
    return {
      tile: [0.85, 1.3], tone: ["#302821", "#64584b", "#857a6a", "#9b9c8a"], depth: 3.6,
      relief(u, v) {
        const [x, y] = [u + n(u, v, 8, 6, 4, 1) * 0.06, v + n(u, v, 9, 6, 4, 2) * 0.06];
        const [a, b, id] = block(x, y);
        const open = clamp01(0.6 + 1.1 * n(u, v, 6, 5, 2, 3));
        const furrow = smoothstep(0, 0.26, Math.abs(n(x, y, 8, 2, 3, 4)));
        const top = lerp(1, smoothstep(0, 0.14 + 0.32 * open, b - a), 0.45 + 0.55 * open) * lerp(0.25, 1, furrow);
        const lump = n(x, y, 24, 30, 3, 5);
        return [clamp01(top * (0.7 + 0.2 * id) + lump * 0.16), clamp01(id * 0.5 + lump * 0.8 + n(u, v, 4, 5, 2, 6) * 0.5 + 0.1), smoothstep(0.18, 0.5, n(u, v, 6, 7, 4, 7)) * top * 0.75];
      },
    };
  },
  // Long, thick, irregular plates that come loose down one side, grey, with paler wood where one has gone.
  sugarmaple: plated({
    seed: 61, grid: [9, 3], tile: [0.75, 1.9], tone: ["#39322b", "#665f54", "#8b8478", "#7f8574"], depth: 4.4, wander: [0.075, 0.16], seam: [0.03, 0.3], run: 0.9, layers: 5, lip: 0.66, grain: [46, 12, 0.1], patch: 0.6,
  }),
  // Long, narrow, flat strips, scaly and loose at both ends, over smooth pale grey.
  redmaple: plated({
    seed: 71, grid: [13, 3], tile: [0.6, 1.4], tone: ["#3f3933", "#6f685f", "#928c82", "#7f8676"], depth: 3.4, wander: [0.055, 0.14], seam: [0.03, 0.32], run: 0.92, layers: 3, lip: 0.5, grain: [44, 14, 0.07], patch: 0.7,
  }),
  // Small, dark, rounded scales with their edges turned up, like burnt flakes.
  blackcherry: plated({
    seed: 81, grid: [11, 13], tile: [0.55, 1.1], tone: ["#1d1715", "#4b403b", "#786a62", "#7c4a34"], depth: 5, wander: [0.05, 0.05], seam: [0.1, 0.22], run: 0.35, layers: 4, lip: 0.72, grain: [40, 22, 0.08], patch: 0.55,
  }),
  // Tight, interlacing ridges round diamonds, ash grey.
  whiteash: woven({
    seed: 91, ridge: [11, 4], tile: [0.6, 1.3], tone: ["#38342c", "#69655a", "#8f8b7d", "#82876f"], depth: 5.2, sharp: [0.05, 0.34], grain: [42, 18, 0.16], patch: 0.6,
  }),
  // Broad, flat, scaly ridges, cinnamon where they have flaked.
  hemlock: plated({
    seed: 101, grid: [7, 5], tile: [0.65, 1.3], tone: ["#35251e", "#6e5547", "#8f7c6d", "#99604a"], depth: 4.2, wander: [0.06, 0.08], seam: [0.1, 0.26], run: 0.6, layers: 7, lip: 0.6, grain: [38, 30, 0.07], patch: 0.75,
  }),
  // Thick and dark grey, cut deep into broad, blocky ridges.
  whitepine: plated({
    seed: 111, grid: [6, 5], tile: [0.75, 1.35], tone: ["#2f2925", "#675f57", "#8d867c", "#7c6857"], depth: 4.8, wander: [0.075, 0.07], seam: [0.12, 0.3], run: 0.6, layers: 6, lip: 0.45, grain: [40, 40, 0.07], patch: 0.5,
  }),
  // Thin, close, round scales, grey over red-brown.
  redspruce: plated({
    seed: 121, grid: [12, 14], tile: [0.5, 1], tone: ["#3a2c25", "#6f5a4d", "#8f7f72", "#8a5c47"], depth: 3.2, wander: [0.05, 0.05], seam: [0.06, 0.2], run: 0.5, layers: 5, lip: 0.6, grain: [40, 30, 0.07], patch: 0.7,
  }),
  // Smooth and grey, raised here and there in blisters of resin.
  balsamfir: smooth({
    seed: 131, tile: [0.5, 1], tone: ["#4c4a43", "#7d7a70", "#99968a", "#a3a897"], depth: 1.8, dash: [9, 26, 0.34, 0.3], scar: [3, 4, 0.12, 0.25], mottle: 0.7,
  }),
  // Thin ash-brown scales over silvery inner bark.
  whitespruce: plated({
    seed: 141, grid: [11, 13], tile: [0.5, 1], tone: ["#453b34", "#7d7166", "#9c9186", "#a39c92"], depth: 3, wander: [0.05, 0.05], seam: [0.06, 0.2], run: 0.55, layers: 5, lip: 0.58, grain: [40, 30, 0.07], patch: 0.6,
  }),
  // Chalk white, crossed by long pores, with orange inner bark where a sheet has curled away and black marks under old limbs.
  paperbirch: smooth({
    seed: 151, tile: [0.6, 1.2], tone: ["#3a332e", "#d9d3c8", "#efebe2", "#c89a74"], depth: 1.6, dash: [5, 34, 0.42, 0.5], scar: [2, 5, 0.3, 0.32], mottle: 0.6,
  }),
  // Grey ridges, flat and shallow, over green-grey.
  balsampoplar: woven({
    seed: 161, ridge: [8, 3], tile: [0.6, 1.3], tone: ["#423d35", "#716c60", "#959082", "#878c76"], depth: 4.4, sharp: [0.03, 0.32], grain: [36, 20, 0.14], patch: 0.6,
  }),
  // Long, flat, shiny ridges like ski tracks, with dark furrows between.
  redoak: woven({
    seed: 171, ridge: [7, 2], tile: [0.65, 1.6], tone: ["#322d27", "#665f55", "#8d867a", "#7c7f70"], depth: 4.6, sharp: [0.06, 0.24], grain: [40, 14, 0.12], patch: 0.55,
  }),
  // Long, loose straps that curl away from the bole at both ends.
  shagbark: plated({
    seed: 181, grid: [6, 2], tile: [0.6, 1.5], tone: ["#2f2a25", "#6d665c", "#968f83", "#857f73"], depth: 7, wander: [0.05, 0.12], seam: [0.16, 0.24], run: 0.3, layers: 3, lip: 0.85, grain: [46, 8, 0.12], patch: 0.5,
  }),
  // Smooth and dark grey, breaking into low, rough ridges.
  wateroak: woven({
    seed: 191, ridge: [9, 3], tile: [0.7, 1.4], tone: ["#37332d", "#625d53", "#837d71", "#8b907f"], depth: 3.2, sharp: [0, 0.3], grain: [34, 24, 0.2], patch: 0.8,
  }),
  // Broad, flat, orange-brown plates of papery layers.
  slashpine: plated({
    seed: 201, grid: [4, 4], tile: [0.6, 1.2], tone: ["#3f2d24", "#8a6a55", "#a88d7a", "#b3714c"], depth: 3.4, wander: [0.08, 0.06], seam: [0.1, 0.26], run: 0.55, layers: 8, lip: 0.5, grain: [40, 60, 0.05], patch: 0.85,
  }),
  // Fibrous ridges, grey over cinnamon, spiralling a little round a swollen foot.
  pondcypress: strips({ seed: 211, across: 8, tile: [0.6, 1.4], tone: ["#3f3029", "#7a6a5c", "#a0968a", "#8f6a50"], depth: 4 }),
  // Thick, corky, ash-grey ridges with furrows a thumb deep.
  cottonwood: woven({
    seed: 221, ridge: [6, 2], tile: [0.9, 1.9], tone: ["#35302a", "#746d61", "#a09888", "#8d8876"], depth: 6.4, sharp: [0.05, 0.36], grain: [34, 22, 0.16], patch: 0.55,
  }),
  // Rough, dark ridges broken into long blocks.
  buroak: plated({
    seed: 231, grid: [9, 5], tile: [0.75, 1.5], tone: ["#2f2a24", "#625a4e", "#8b8374", "#7e8170"], depth: 5.2, wander: [0.065, 0.1], seam: [0.1, 0.3], run: 0.55, layers: 5, lip: 0.55, grain: [42, 22, 0.1], patch: 0.6,
  }),
  // Smooth and grey, set with corky warts and short ridges.
  hackberry: plated({
    seed: 241, grid: [13, 15], tile: [0.6, 1.2], tone: ["#57524a", "#7f7a70", "#a09b90", "#8f9484"], depth: 5, wander: [0.06, 0.08], seam: [0.3, 0.5], run: 0.25, layers: 2, lip: 0.7, grain: [30, 20, 0.12], patch: 0.6,
  }),
  // Long, shaggy, grey strips, often blotched white with lichen.
  ashejuniper: strips({ seed: 251, across: 12, tile: [0.45, 1.2], tone: ["#443a32", "#857a6e", "#b0a89c", "#94836f"], depth: 3.8 }),
  // Dark red-brown, rough, split into long, shreddy ridges.
  mesquite: woven({
    seed: 261, ridge: [9, 3], tile: [0.5, 1.1], tone: ["#2a211b", "#5f5044", "#83766a", "#7a5844"], depth: 5.2, sharp: [0.04, 0.34], grain: [44, 18, 0.2], patch: 0.6,
  }),
  // Flat, scaly ridges, light brown to grey.
  cedarelm: plated({
    seed: 271, grid: [10, 4], tile: [0.6, 1.3], tone: ["#3b342d", "#756b5f", "#998f82", "#8d7a66"], depth: 4, wander: [0.055, 0.1], seam: [0.05, 0.28], run: 0.75, layers: 5, lip: 0.6, grain: [42, 16, 0.09], patch: 0.6,
  }),
  // Narrow, forking ridges that flake into loose, light grey scales.
  pecan: plated({
    seed: 281, grid: [12, 5], tile: [0.75, 1.5], tone: ["#3f3830", "#7a7165", "#a39a8c", "#8f7f6c"], depth: 4.2, wander: [0.055, 0.1], seam: [0.06, 0.26], run: 0.7, layers: 5, lip: 0.7, grain: [42, 18, 0.09], patch: 0.6,
  }),
  // Great orange plates with black furrows, flaking in pieces like a jigsaw's.
  ponderosa: plated({
    seed: 291, grid: [4, 3], tile: [0.8, 1.6], tone: ["#2b201a", "#9a6a48", "#b98a62", "#c0784a"], depth: 5, wander: [0.09, 0.08], seam: [0.14, 0.24], run: 0.4, layers: 9, lip: 0.42, grain: [44, 64, 0.05], patch: 0.8,
  }),
  // Thick and corky, cut into long ridges by dark, deep furrows.
  douglasfir: woven({
    seed: 301, ridge: [6, 2], tile: [0.95, 2], tone: ["#2f241d", "#6b584a", "#91806f", "#96694c"], depth: 6.8, sharp: [0.05, 0.3], grain: [34, 34, 0.14], patch: 0.6,
  }),
  // Smooth, greenish cream, with black eyes where limbs were shed and dark furrows only at the foot.
  aspen: smooth({
    seed: 311, tile: [0.55, 1.3], tone: ["#2f2b26", "#b9b99c", "#d6d5bf", "#a3ab82"], depth: 1.6, dash: [7, 22, 0.24, 0.22], scar: [2, 5, 0.26, 0.4], mottle: 0.8,
  }),
  // Red-brown to ash, in irregular, scaly ridges.
  pinyon: plated({
    seed: 321, grid: [9, 7], tile: [0.5, 1], tone: ["#372b24", "#74604f", "#94826f", "#96654a"], depth: 4, wander: [0.06, 0.07], seam: [0.08, 0.24], run: 0.55, layers: 5, lip: 0.55, grain: [40, 30, 0.09], patch: 0.7,
  }),
  // Smooth, pale grey, opening into broad, low, dark ridges.
  coastoak: woven({
    seed: 331, ridge: [6, 2], tile: [0.95, 1.8], tone: ["#2e2a25", "#5c574f", "#7f7a6f", "#7f8472"], depth: 4, sharp: [0, 0.24], grain: [30, 18, 0.16], patch: 0.9,
  }),
  // Pale grey, checked into small, thin scales.
  blueoak: plated({
    seed: 341, grid: [13, 9], tile: [0.6, 1.2], tone: ["#57524a", "#8f8a7e", "#b0ab9f", "#a3a894"], depth: 3, wander: [0.045, 0.06], seam: [0.06, 0.24], run: 0.6, layers: 4, lip: 0.55, grain: [42, 24, 0.08], patch: 0.7,
  }),
  // Dark grey ridges with rust between.
  graypine: plated({
    seed: 351, grid: [7, 4], tile: [0.7, 1.4], tone: ["#3a2a21", "#6d6056", "#8d8278", "#a3684a"], depth: 4.8, wander: [0.07, 0.09], seam: [0.12, 0.3], run: 0.6, layers: 6, lip: 0.5, grain: [40, 34, 0.08], patch: 0.7,
  }),
  // Shed in long ribbons, leaving a smooth bole streaked cream, blue-grey and tan.
  bluegum: strips({ seed: 361, across: 7, tile: [1.4, 5], tone: ["#8a7862", "#b0a592", "#cfc8ba", "#8b9794"], depth: 1.2, gap: 0.12 }),
  // Thin and grey-brown, close and slightly scaly.
  bay: plated({
    seed: 371, grid: [11, 12], tile: [0.6, 1.2], tone: ["#3d352e", "#6b6257", "#88806f", "#7e846c"], depth: 2.6, wander: [0.06, 0.07], seam: [0.04, 0.2], run: 0.75, layers: 4, lip: 0.5, grain: [36, 26, 0.12], patch: 0.7,
  }),
  // Flat, scaly plates, russet-grey.
  westernhemlock: plated({
    seed: 381, grid: [9, 5], tile: [0.75, 1.5], tone: ["#33271f", "#6d5c4e", "#8f8070", "#8d5f48"], depth: 3.8, wander: [0.06, 0.09], seam: [0.07, 0.26], run: 0.65, layers: 6, lip: 0.55, grain: [40, 26, 0.08], patch: 0.65,
  }),
  // Thin, stringy ridges, cinnamon weathered to grey, that pull off in long strips.
  westernredcedar: strips({ seed: 391, across: 10, tile: [0.8, 2.2], tone: ["#3b2820", "#7c6250", "#a3907f", "#99603f"], depth: 3.8 }),
  // Grey-brown and shallowly ridged, green with moss on the wet side.
  bigleafmaple: woven({
    seed: 401, ridge: [10, 4], tile: [0.75, 1.5], tone: ["#383229", "#6b6253", "#8a8170", "#6f7f45"], depth: 3.6, sharp: [0.02, 0.32], grain: [36, 26, 0.16], patch: 1,
  }),
  // Smooth and pale, patched white and grey with lichens.
  redalder: smooth({
    seed: 411, tile: [0.6, 1.2], tone: ["#4a453e", "#7f7a70", "#a29e93", "#c2c0b6"], depth: 1.4, dash: [8, 24, 0.28, 0.35], scar: [3, 4, 0.16, 0.25], mottle: 1,
  }),
  africantulip: smooth({
    seed: 421, tile: [0.7, 1.4], tone: ["#5a4f43", "#94897a", "#b0a697", "#9ca08a"], depth: 2.2, dash: [7, 18, 0.3, 0.4], scar: [3, 4, 0.18, 0.25], mottle: 0.8,
  }),
  // Dark grey, furrowed into long, narrow, corky ridges.
  monkeypod: woven({
    seed: 431, ridge: [9, 3], tile: [0.85, 1.7], tone: ["#332d27", "#625a50", "#857d72", "#7d8071"], depth: 4.6, sharp: [0.03, 0.32], grain: [38, 24, 0.16], patch: 0.6,
  }),
} satisfies Record<string, () => Bark>;
