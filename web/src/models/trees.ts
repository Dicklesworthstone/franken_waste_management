/**
 * Trees of the southeastern United States, grown to species: loblolly pine, eastern redcedar, sweetgum, yellow-poplar,
 * white oak and southern live oak, with the cap turf they stand in.
 *
 * Each tree is a skeleton first. Conifers put out whorled or crowded limbs from a leading stem; broadleaves colonise the
 * space inside a crown of their species' outline, twig by twig, and every limb is as thick as the number of twigs
 * it feeds calls for (the pipe model). Bark, leaves and needles are drawn here as data textures, so nothing needs a page to run.
 *
 * Wind is not made here. Each tree takes one number pair from outside, the deflection of its tip in metres, and bends
 * along the first cantilever mode of its own tapered stem and crown, limbs and shadows with it. `treePhysics` gives an
 * engine what it needs to work that pair out.
 *
 * Habit and size: Silvics of North America, USDA Agriculture Handbook 654 (research.fs.usda.gov/silvics): sweetgum
 * "excurrent … long, conical crowns" when young, then rounded; white oak 24 to 30 m and 91 to 122 cm d.b.h.; live oak
 * 15 m with trunks to 200 cm and crowns that may span 46 m; redcedar 12 to 15 m and 30 to 61 cm. Loblolly 50 to 80 ft
 * with an open oval crown, needles 6 to 9 in long in threes. Bark: UF/IFAS tree fact sheets.
 *
 * Metres, y up. A tree stands on its group's origin.
 */
import * as THREE from "three";
import { Noise3, clamp01, rng, smoothstep, v3 } from "./kit";
import { atOnce, slowly } from "./slowly";

const TAU = Math.PI * 2;
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const UP = v3(0, 1, 0);

export type Species = "loblolly" | "redcedar" | "sweetgum" | "poplar" | "whiteoak" | "liveoak";
export type Lod = "near" | "mid" | "far";

interface Spec {
  name: string;
  /** Height and diameter at breast height of the tree the geometry is grown for, metres. */
  height: number;
  dbh: number;
  /** Greatest crown radius, metres, and the height the crown starts at as a share of the tree's. */
  crown: number;
  base: number;
  /** Crown radius as a share of the greatest, from the crown's base (0) to its top (1). */
  outline(u: number): number;
  /** How far up the leading stem persists, as a share of height. */
  leader: number;
  /** Stem diameter falls off as (1 − height share) to this power. */
  taper: number;
  conifer: boolean;
  /** Young's modulus of green wood, Pa, and basic specific gravity (Wood Handbook, ch. 5, green values). */
  modulus: number;
  gravity: number;
  /** Water in green wood as a share of its dry mass (Wood Handbook, ch. 4, sapwood and heartwood averaged). */
  moisture: number;
  /** Total aboveground dry mass, kg, is exp(a + b ln dbh[cm]) (Jenkins and others 2003, table 4). */
  biomass: [a: number, b: number];
  /** Share of the crown's outline that is leaf or wood rather than sky. */
  solidity: number;
  /** How far a limb's end moves beyond the stem it grows from, as a share of the tip's own movement. */
  whip: number;
  /** Real size of the spray drawn on one leaf card, metres. */
  spray: number;
  sprays: Record<Lod, number>;
}

const oval = (peak: number, foot: number, head: number) => (u: number) =>
  u < peak ? lerp(foot, 1, Math.sin(((u / peak) * Math.PI) / 2)) : Math.max(0.04, Math.cos((((u - peak) / (1 - peak)) * Math.PI) / 2) ** head);

export const SPECIES: Record<Species, Spec> = {
  loblolly: {
    name: "Loblolly pine", height: 23, dbh: 0.42, crown: 4.3, base: 0.46, outline: oval(0.36, 0.55, 0.72), leader: 1, taper: 0.72, conifer: true,
    modulus: 9.7e9, gravity: 0.47, moisture: 0.95, biomass: [-2.5356, 2.4349], solidity: 0.45, whip: 0.35, spray: 0.4, sprays: { near: 5200, mid: 1150, far: 260 },
  },
  redcedar: {
    name: "Eastern redcedar", height: 11, dbh: 0.32, crown: 2.0, base: 0.04, outline: (u) => (u < 0.18 ? lerp(0.72, 1, u / 0.18) : Math.max(0.03, (1 - (u - 0.18) / 0.82) ** 0.72)), leader: 1, taper: 0.85, conifer: true,
    modulus: 4.5e9, gravity: 0.44, moisture: 0.6, biomass: [-2.0336, 2.2592], solidity: 0.85, whip: 0.2, spray: 0.33, sprays: { near: 21000, mid: 3400, far: 420 },
  },
  sweetgum: {
    name: "Sweetgum", height: 24, dbh: 0.5, crown: 5.4, base: 0.27, outline: oval(0.32, 0.2, 0.66), leader: 0.93, taper: 0.8, conifer: false,
    modulus: 8.3e9, gravity: 0.46, moisture: 1.08, biomass: [-2.48, 2.4835], solidity: 0.7, whip: 0.35, spray: 0.52, sprays: { near: 15000, mid: 2700, far: 380 },
  },
  poplar: {
    name: "Yellow-poplar", height: 31, dbh: 0.62, crown: 5.6, base: 0.42, outline: oval(0.46, 0.12, 0.52), leader: 0.96, taper: 0.7, conifer: false,
    modulus: 8.4e9, gravity: 0.4, moisture: 0.95, biomass: [-2.48, 2.4835], solidity: 0.62, whip: 0.35, spray: 0.55, sprays: { near: 13500, mid: 2600, far: 380 },
  },
  whiteoak: {
    name: "White oak", height: 24, dbh: 0.95, crown: 10.8, base: 0.17, outline: oval(0.42, 0.4, 0.5), leader: 0.52, taper: 0.9, conifer: false,
    modulus: 8.6e9, gravity: 0.6, moisture: 0.71, biomass: [-2.0127, 2.4342], solidity: 0.75, whip: 0.5, spray: 0.64, sprays: { near: 15600, mid: 3200, far: 420 },
  },
  liveoak: {
    name: "Southern live oak", height: 14.5, dbh: 1.5, crown: 14, base: 0.24, outline: oval(0.24, 0.9, 0.46), leader: 0.19, taper: 0.95, conifer: false,
    modulus: 10.9e9, gravity: 0.8, moisture: 0.5, biomass: [-2.0127, 2.4342], solidity: 0.85, whip: 0.7, spray: 0.73, sprays: { near: 13000, mid: 2900, far: 420 },
  },
};

/* ---------- What the wind engine needs ---------- */

export interface TreePhysics {
  height: number;
  dbh: number;
  /** Stem radius at a height: `radius(y) = base · (1 − y/height)^taper`. */
  baseRadius: number;
  taper: number;
  /** Young's modulus of the standing stem, Pa (green clear wood times `STANDING`), and density of green wood, kg/m³. */
  modulus: number;
  density: number;
  /** Branches and foliage, green, kg, and where their weight sits, metres up. */
  crownMass: number;
  crownBase: number;
  crownCentre: number;
  /** Outline of the crown seen from the side, m², and the share of it that stops wind when still. */
  crownArea: number;
  solidity: number;
  /** Sources for the numbers above. */
  source: string;
}

/**
 * Stiffness of a standing stem as a share of clear green wood clamped at the ground. Bark adds girth but little stiffness,
 * knots and young wood soften the stem, and the roots give. Moore and Maguire's regression on 602 measured conifers,
 * f = 0.0948 + (3.4317 − 0.7765 if a pine) · dbh[cm]/H²[m], as quoted in Forests 11(9) 915, asks for 0.32 to 0.40 over
 * loblollies of 12 to 32 m and redcedars of 7 to 14 m. trees.test.ts holds the two together.
 */
export const STANDING = 0.365;

/** The physical inputs for one tree of a species. Height and diameter default to the species' own. */
export function treePhysics(species: Species, size: { height?: number; dbh?: number } = {}): TreePhysics {
  const s = SPECIES[species];
  const height = size.height ?? s.height;
  const dbh = size.dbh ?? s.dbh * (height / s.height);
  const cm = dbh * 100;
  // Jenkins and others (2003), Forest Science 49(1), tables 4 and 6: dry mass, then the shares in each part.
  const total = Math.exp(s.biomass[0] + s.biomass[1] * Math.log(cm));
  const share = (a: number, b: number) => Math.exp(a + b / cm);
  const stem = s.conifer ? share(-0.3737, -1.8055) + share(-2.098, -1.1432) : share(-0.3065, -5.424) + share(-2.0129, -1.6805);
  const crownBase = s.base * height;
  const long = height - crownBase;
  const wide = s.crown * (height / s.height);
  let area = 0;
  let moment = 0;
  let mass = 0;
  for (let i = 0; i < 60; i++) {
    const u = (i + 0.5) / 60;
    const r = s.outline(u) * wide;
    area += (2 * r * long) / 60;
    mass += r * r;
    moment += r * r * (crownBase + u * long);
  }
  return {
    height,
    dbh,
    baseRadius: dbh / 2 / (1 - 1.37 / height) ** s.taper,
    taper: s.taper,
    modulus: s.modulus * STANDING,
    density: 1000 * s.gravity * (1 + s.moisture),
    crownMass: total * (1 - stem) * (1 + s.moisture),
    crownBase,
    crownCentre: moment / mass,
    crownArea: area,
    solidity: s.solidity,
    source: "Wood Handbook (FPL-GTR-282) ch. 4 and 5, green values; Jenkins et al. 2003 biomass tables 4 and 6; stiffness brought to measured sway frequencies (Moore and Maguire 2004); crown outline from this file",
  };
}

/** First sway mode of a tree by Stodola's iteration: natural frequency, Hz, and the shape as a quartic with no root slope. */
export function swayMode(p: TreePhysics): { hertz: number; shape: [number, number, number] } {
  const n = 200;
  const dy = p.height / n;
  const y = Float64Array.from({ length: n + 1 }, (_, i) => i * dy);
  const r = y.map((v) => Math.max(0.004, p.baseRadius * Math.max(0, 1 - v / p.height) ** p.taper));
  const EI = r.map((v) => (p.modulus * Math.PI * v ** 4) / 4);
  const m = r.map((v) => p.density * Math.PI * v * v);
  // The crown's mass rides on the stem over the crown's length.
  const long = p.height - p.crownBase;
  let sum = 0;
  const lay = y.map((v) => {
    const u = (v - p.crownBase) / long;
    const w = u > 0 && u < 1 ? Math.sin(Math.PI * Math.sqrt(u)) : 0;
    sum += w * dy;
    return w;
  });
  for (let i = 0; i <= n; i++) m[i] = m[i]! + (p.crownMass * lay[i]!) / sum;
  let phi = y.map((v) => (v / p.height) ** 2);
  let w2 = 0;
  for (let pass = 0; pass < 40; pass++) {
    const shear = new Float64Array(n + 1);
    const bend = new Float64Array(n + 1);
    for (let i = n - 1; i >= 0; i--) {
      shear[i] = shear[i + 1]! + 0.5 * dy * (m[i]! * phi[i]! + m[i + 1]! * phi[i + 1]!);
      bend[i] = bend[i + 1]! + 0.5 * dy * (shear[i]! + shear[i + 1]!);
    }
    const next = new Float64Array(n + 1);
    let slope = 0;
    for (let i = 1; i <= n; i++) {
      const s = slope + 0.5 * dy * (bend[i - 1]! / EI[i - 1]! + bend[i]! / EI[i]!);
      next[i] = next[i - 1]! + 0.5 * dy * (slope + s);
      slope = s;
    }
    w2 = 1 / next[n]!;
    phi = next.map((v) => v * w2);
  }
  // Least squares for a2 ξ² + a3 ξ³ + a4 ξ⁴ with the tip held at one.
  let [a, b, c, d, e] = [0, 0, 0, 0, 0];
  for (let i = 1; i <= n; i++) {
    const x = i / n;
    const [f, g, t] = [x ** 2 - x ** 4, x ** 3 - x ** 4, phi[i]! - x ** 4];
    a += f * f;
    b += f * g;
    c += g * g;
    d += f * t;
    e += g * t;
  }
  const det = a * c - b * b;
  const a2 = (d * c - e * b) / det;
  const a3 = (a * e - b * d) / det;
  return { hertz: Math.sqrt(w2) / TAU, shape: [a2, a3, 1 - a2 - a3] };
}

/* ---------- Drawing on data textures ---------- */

type Rgb = [number, number, number];
const hex = (h: string): Rgb => [parseInt(h.slice(1, 3), 16), parseInt(h.slice(3, 5), 16), parseInt(h.slice(5, 7), 16)];
const blend = (a: Rgb, b: Rgb, t: number): Rgb => [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)];

/** A square picture with alpha, drawn back to front. */
class Canvas {
  readonly c: Float32Array;
  constructor(readonly size: number) {
    this.c = new Float32Array(size * size * 4);
  }
  put(x: number, y: number, rgb: Rgb, a: number) {
    if (x < 0 || y < 0 || x >= this.size || y >= this.size || a <= 0) return;
    const i = (y * this.size + x) * 4;
    const keep = 1 - a;
    const c = this.c;
    c[i] = c[i]! * keep + rgb[0] * a;
    c[i + 1] = c[i + 1]! * keep + rgb[1] * a;
    c[i + 2] = c[i + 2]! * keep + rgb[2] * a;
    c[i + 3] = c[i + 3]! * keep + a;
  }
  /** A tapered stroke. */
  stroke(x0: number, y0: number, x1: number, y1: number, w0: number, w1: number, rgb: Rgb, clip: [number, number, number, number], shade = 0) {
    const pad = Math.max(w0, w1) + 1;
    const [dx, dy] = [x1 - x0, y1 - y0];
    const l2 = dx * dx + dy * dy || 1;
    const l = Math.sqrt(l2);
    for (let y = Math.max(clip[1], Math.floor(Math.min(y0, y1) - pad)); y <= Math.min(clip[3], Math.max(y0, y1) + pad); y++) {
      // Only the pixels near the line on this row.
      let from = Math.min(x0, x1) - pad;
      let to = Math.max(x0, x1) + pad;
      if (Math.abs(dy) > 1e-6) {
        const at = x0 + ((y - y0) / dy) * dx;
        const reach = (pad * l) / Math.abs(dy) + 1;
        from = Math.max(from, at - reach);
        to = Math.min(to, at + reach);
      }
      for (let x = Math.max(clip[0], Math.floor(from)); x <= Math.min(clip[2], to); x++) {
        const t = clamp01(((x - x0) * dx + (y - y0) * dy) / l2);
        const side = ((x - x0) * dy - (y - y0) * dx) / l;
        const dist = Math.hypot(x - x0 - t * dx, y - y0 - t * dy);
        const w = lerp(w0, w1, t) / 2;
        const a = clamp01(w + 0.5 - dist);
        if (a > 0) this.put(x, y, shade ? blend(rgb, [20, 24, 10], clamp01(0.5 + side / (2 * w + 0.01)) * shade) : rgb, a);
      }
    }
  }
  /** A filled outline. `paint` gets the point in the outline's own frame. */
  fill(points: [number, number][], place: (p: [number, number]) => [number, number], paint: (x: number, y: number) => Rgb, clip: [number, number, number, number]) {
    const q = points.map(place);
    const [o, ex, ey] = [place([0, 0]), place([1, 0]), place([0, 1])];
    const [ax, ay, bx, by] = [ex[0] - o[0], ex[1] - o[1], ey[0] - o[0], ey[1] - o[1]];
    const det = ax * by - ay * bx || 1e-6;
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const [x, y] of q) {
      x0 = Math.min(x0, x);
      x1 = Math.max(x1, x);
      y0 = Math.min(y0, y);
      y1 = Math.max(y1, y);
    }
    x0 = Math.max(clip[0], Math.floor(x0));
    x1 = Math.min(clip[2], Math.ceil(x1));
    y0 = Math.max(clip[1], Math.floor(y0));
    y1 = Math.min(clip[3], Math.ceil(y1));
    if (x1 < x0) return;
    const row = new Float32Array(x1 - x0 + 1);
    const SUB = 4;
    for (let y = y0; y <= y1; y++) {
      row.fill(0);
      for (let s = 0; s < SUB; s++) {
        const line = y + (s + 0.5) / SUB;
        const cuts: number[] = [];
        for (let i = 0; i < q.length; i++) {
          const a = q[i]!;
          const b = q[(i + 1) % q.length]!;
          if (a[1] <= line !== b[1] <= line) cuts.push(a[0] + ((line - a[1]) / (b[1] - a[1])) * (b[0] - a[0]));
        }
        cuts.sort((a, b) => a - b);
        for (let i = 0; i + 1 < cuts.length; i += 2) {
          const [a, b] = [Math.max(cuts[i]!, x0), Math.min(cuts[i + 1]!, x1 + 1)];
          for (let x = Math.floor(a); x < b; x++) row[x - x0] = row[x - x0]! + Math.max(0, Math.min(b, x + 1) - Math.max(a, x)) / SUB;
        }
      }
      for (let x = x0; x <= x1; x++) {
        const cover = row[x - x0]!;
        if (cover <= 0.004) continue;
        const [px, py] = [x + 0.5 - o[0], y + 0.5 - o[1]];
        this.put(x, y, paint((px * by - py * bx) / det, (py * ax - px * ay) / det), Math.min(1, cover));
      }
    }
  }
}

/** Copies one quarter of `from`, turned and shrunk, onto `to`, its foot at (x, y). */
function stamp(from: Canvas, quarter: number, to: Canvas, x: number, y: number, turn: number, scale: number, lit: number, clip: [number, number, number, number]) {
  const T = from.size / 2;
  const [ox, oy] = [(quarter % 2) * T, Math.floor(quarter / 2) * T];
  const [c, n] = [Math.cos(turn), Math.sin(turn)];
  const [mx, my] = [x + (n * T * scale) / 2, y + (c * T * scale) / 2];
  const reach = T * scale * 0.72;
  const src = from.c;
  for (let j = Math.max(clip[1], Math.floor(my - reach)); j <= Math.min(clip[3], my + reach); j++)
    for (let i = Math.max(clip[0], Math.floor(mx - reach)); i <= Math.min(clip[2], mx + reach); i++) {
      // Four taps a pixel, so the shrunken leaves keep clean edges.
      let r = 0;
      let g = 0;
      let b = 0;
      let a = 0;
      for (let k = 0; k < 4; k++) {
        const dx = (i + 0.25 + (k & 1) * 0.5 - x) / scale;
        const dy = (j + 0.25 + (k >> 1) * 0.5 - y) / scale;
        const u = Math.floor(dx * c - dy * n + T / 2);
        const v = Math.floor(dx * n + dy * c);
        if (u < 0 || v < 0 || u >= T || v >= T) continue;
        const q = ((oy + v) * from.size + ox + u) * 4;
        r += src[q]!;
        g += src[q + 1]!;
        b += src[q + 2]!;
        a += src[q + 3]!;
      }
      if (a <= 0.02) continue;
      const w = lit / 4;
      const keep = 1 - a / 4;
      const q = (j * to.size + i) * 4;
      to.c[q] = to.c[q]! * keep + r * w;
      to.c[q + 1] = to.c[q + 1]! * keep + g * w;
      to.c[q + 2] = to.c[q + 2]! * keep + b * w;
      to.c[q + 3] = to.c[q + 3]! * keep + a / 4;
    }
}

/** The canvas as a texture. Each mip keeps the share of the picture that passes the alpha test, so distant trees keep their leaves. */
function* cutout(canvas: Canvas, soft: boolean): Generator<void, THREE.DataTexture> {
  const { size, c } = canvas;
  const mean = [0, 0, 0];
  let weight = 0;
  for (let i = 0; i < c.length; i += 4) {
    weight += c[i + 3]!;
    for (let k = 0; k < 3; k++) mean[k] = mean[k]! + c[i + k]!;
  }
  // Colours are held multiplied by alpha; where nothing was drawn the average leaf stands in, so edges never fringe.
  let level = Float32Array.from(c);
  let s = size;
  const kept = (a: Float32Array, scale: number) => {
    let n = 0;
    for (let i = 3; i < a.length; i += 4) if (a[i]! * scale > 0.5) n++;
    return n / (a.length / 4);
  };
  const target = kept(level, 1);
  const mipmaps: { data: Uint8Array; width: number; height: number }[] = [];
  for (;;) {
    let scale = 1;
    if (s < size && !soft) {
      let [lo, hi] = [0.2, 6];
      for (let i = 0; i < 12; i++) {
        scale = (lo + hi) / 2;
        if (kept(level, scale) > target) hi = scale;
        else lo = scale;
        yield;
      }
    }
    const data = new Uint8Array(s * s * 4);
    for (let i = 0; i < data.length; i += 4) {
      const a = level[i + 3]!;
      for (let k = 0; k < 3; k++) data[i + k] = Math.min(255, (level[i + k]! + (mean[k]! / weight) * 0.02) / (a + 0.02));
      data[i + 3] = Math.min(255, a * scale * 255);
    }
    mipmaps.push({ data, width: s, height: s });
    if (s === 1) break;
    yield;
    const h = s >> 1;
    const next = new Float32Array(h * h * 4);
    for (let y = 0; y < h; y++)
      for (let x = 0; x < h; x++)
        for (let k = 0; k < 4; k++) {
          const i = (y * 2 * s + x * 2) * 4 + k;
          next[(y * h + x) * 4 + k] = (level[i]! + level[i + 4]! + level[i + s * 4]! + level[i + s * 4 + 4]!) / 4;
        }
    level = next;
    s = h;
    yield;
  }
  const t = new THREE.DataTexture(mipmaps[0]!.data, size, size, THREE.RGBAFormat);
  t.mipmaps = mipmaps as unknown as THREE.DataTexture["mipmaps"];
  t.generateMipmaps = false;
  t.magFilter = THREE.LinearFilter;
  t.minFilter = THREE.LinearMipmapLinearFilter;
  t.colorSpace = THREE.SRGBColorSpace;
  t.anisotropy = 4;
  t.needsUpdate = true;
  return t;
}

/* ---------- Leaves ---------- */

type Outline = [x: number, y: number][];
const mirrored = (half: Outline): Outline => [...half, ...[...half].reverse().map(([x, y]): [number, number] => [-x, y])];
/** Rounds a polygon's corners by cutting them, twice. */
const soften = (p: Outline, passes = 2): Outline => {
  let q = p;
  for (let n = 0; n < passes; n++)
    q = q.flatMap((a, i): Outline => {
      const b = q[(i + 1) % q.length]!;
      return [[a[0] * 0.78 + b[0] * 0.22, a[1] * 0.78 + b[1] * 0.22], [a[0] * 0.22 + b[0] * 0.78, a[1] * 0.22 + b[1] * 0.78]];
    });
  return q;
};
/** Leaf outlines, stalk end at the origin, one unit long. */
const LEAF: Record<Exclude<Species, "loblolly" | "redcedar">, Outline> = {
  // Quercus alba: seven to nine round-ended lobes with deep, narrow bays, widest past the middle.
  whiteoak: soften(
    mirrored([
      [0.012, 0], [0.03, 0.09], [0.1, 0.16], [0.17, 0.19], [0.185, 0.235], [0.12, 0.25], [0.055, 0.27], [0.06, 0.32], [0.17, 0.4], [0.275, 0.455], [0.3, 0.52], [0.22, 0.52],
      [0.08, 0.485], [0.075, 0.54], [0.18, 0.62], [0.3, 0.7], [0.315, 0.77], [0.235, 0.765], [0.09, 0.7], [0.085, 0.755], [0.14, 0.83], [0.2, 0.9], [0.185, 0.95], [0.12, 0.94], [0.075, 0.95], [0.04, 0.995],
    ]),
  ),
  // Quercus virginiana: small, leathery, unlobed, broadest past the middle.
  liveoak: soften(mirrored([[0.01, 0], [0.08, 0.1], [0.15, 0.28], [0.185, 0.5], [0.18, 0.7], [0.12, 0.88], [0.03, 0.995]]), 1),
  // Liquidambar styraciflua: a five-pointed star.
  sweetgum: (() => {
    const p: Outline = [];
    const lobes: [angle: number, long: number, wide: number][] = [[-118, 0.4, 0.09], [-56, 0.56, 0.115], [0, 0.66, 0.125], [56, 0.56, 0.115], [118, 0.4, 0.09]];
    const at = (deg: number, r: number, side: number): [number, number] => {
      const a = (deg * Math.PI) / 180;
      return [Math.sin(a) * r + Math.cos(a) * side, 0.34 + Math.cos(a) * r - Math.sin(a) * side];
    };
    p.push([-0.012, 0], [-0.012, 0.27]);
    lobes.forEach(([deg, r, w], i) => {
      p.push(at(deg, r * 0.36, -w * 1.02), at(deg, r * 0.56, -w), at(deg, r * 0.8, -w * 0.55), at(deg, r, 0), at(deg, r * 0.8, w * 0.55), at(deg, r * 0.56, w), at(deg, r * 0.36, w * 1.02));
      if (i < 4) p.push(at((deg + lobes[i + 1]![0]) / 2, 0.16, 0));
    });
    p.push([0.012, 0.27], [0.012, 0]);
    return p;
  })(),
  // Liriodendron tulipifera: four lobes and a tip that looks cut off, so the leaf reads as a tulip.
  poplar: mirrored([
    [0.012, 0], [0.012, 0.24], [0.2, 0.235], [0.36, 0.25], [0.475, 0.33], [0.5, 0.42], [0.41, 0.5], [0.32, 0.56], [0.3, 0.63], [0.33, 0.75], [0.4, 0.9], [0.385, 0.96], [0.27, 0.965], [0.14, 0.925], [0, 0.885],
  ]),
};
/** Leaf length on a card, as a share of the card, leaf colours (upper side, new growth, underside) and how many leaves. */
const LEAVES: Record<Exclude<Species, "loblolly" | "redcedar">, { long: number; tone: [string, string, string]; count: number; gloss: number }> = {
  whiteoak: { long: 0.31, tone: ["#4c6f2c", "#7f9a48", "#8fa27c"], count: 13, gloss: 0.62 },
  liveoak: { long: 0.17, tone: ["#3a5426", "#748c40", "#8a9478"], count: 44, gloss: 0.45 },
  sweetgum: { long: 0.28, tone: ["#4f7328", "#86a03c", "#7f985a"], count: 19, gloss: 0.5 },
  poplar: { long: 0.28, tone: ["#5f8030", "#96ae48", "#93a76c"], count: 18, gloss: 0.55 },
};

const ATLAS = 1024;
/** Four different sprays, one in each quarter of the sheet, growing up from the middle of its lower edge. */
function* leafSheet(species: Species): Generator<void, { spray: THREE.DataTexture; clump: THREE.DataTexture }> {
  const canvas = new Canvas(ATLAS);
  const tile = ATLAS / 2;
  const r = rng(species.length * 7919 + species.charCodeAt(0));
  for (let n = 0; n < 4; n++) {
    const ox = (n % 2) * tile;
    const oy = Math.floor(n / 2) * tile;
    const clip: [number, number, number, number] = [ox + 3, oy + 3, ox + tile - 4, oy + tile - 4];
    if (species === "loblolly") pineTuft(canvas, ox, oy, tile, clip, r, n);
    else if (species === "redcedar") cedarSpray(canvas, ox, oy, tile, clip, r);
    else if (species === "liveoak" && n === 3) mossBeard(canvas, ox, oy, tile, clip, r);
    else broadSpray(canvas, species, ox, oy, tile, clip, r);
    yield;
  }
  // From a distance one card stands for many sprays, and shows them at their own size.
  const far = new Canvas(ATLAS);
  for (let n = 0; n < 4; n++) {
    const ox = (n % 2) * tile;
    const oy = Math.floor(n / 2) * tile;
    const clip: [number, number, number, number] = [ox + 3, oy + 3, ox + tile - 4, oy + tile - 4];
    if (species === "liveoak" && n === 3) {
      for (let i = 0; i < 6; i++) stamp(canvas, 3, far, ox + tile * lerp(0.2, 0.8, i / 5), oy + 3 + tile * 0.12 * r(), 0, lerp(0.4, 0.8, r()), lerp(0.8, 1.05, r()), clip);
      continue;
    }
    const count = 13;
    for (let i = 0; i < count; i++) {
      const a = i * 2.4 + r() * 0.8;
      const q = 0.31 * Math.sqrt(1 - i / count);
      const scale = lerp(0.36, 0.5, r());
      const turn = a + (r() - 0.5) * 1.6;
      const [x, y] = [ox + tile * (0.5 + Math.sin(a) * q), oy + tile * (0.5 + Math.cos(a) * q)];
      stamp(canvas, Math.floor(r() * (species === "liveoak" ? 3 : 4)), far, x - (Math.sin(turn) * tile * scale) / 2, y - (Math.cos(turn) * tile * scale) / 2, turn, scale, lerp(0.86, 1.2, i / count) * lerp(0.94, 1.08, r()), clip);
      yield;
    }
  }
  const soft = SPECIES[species].conifer;
  return { spray: yield* cutout(canvas, soft), clump: yield* cutout(far, soft) };
}

function broadSpray(canvas: Canvas, species: Exclude<Species, "loblolly" | "redcedar">, ox: number, oy: number, tile: number, clip: [number, number, number, number], r: () => number) {
  const { long, tone, count } = LEAVES[species];
  const [deep, fresh, under] = tone.map(hex) as [Rgb, Rgb, Rgb];
  const twig: Rgb = hex(species === "whiteoak" ? "#7a7468" : species === "liveoak" ? "#5e574c" : "#75664e");
  const small = species === "liveoak";
  // The twig, with side shoots for small-leaved kinds.
  const stems: { x: number; y: number; a: number; len: number; w: number }[] = [];
  stems.push({ x: ox + tile * 0.5, y: oy + tile * 0.02, a: (r() - 0.5) * 0.25, len: tile * 0.74, w: tile * 0.012 });
  const shoots = small ? 7 : 3;
  for (let i = 0; i < shoots; i++) {
    const t = lerp(0.14, 0.78, (i + r() * 0.6) / shoots);
    const s = stems[0]!;
    const side = i % 2 ? 1 : -1;
    stems.push({ x: s.x + Math.sin(s.a) * s.len * t, y: s.y + Math.cos(s.a) * s.len * t, a: s.a + side * lerp(0.6, 1.05, r()), len: tile * lerp(0.2, 0.34, r()) * (1.1 - t * 0.5), w: tile * 0.007 });
  }
  const leaves: { x: number; y: number; a: number; s: number }[] = [];
  const whole = stems.reduce((a, s) => a + s.len, 0);
  for (const s of stems) {
    const m = Math.max(2, Math.round((count * s.len) / whole));
    for (let i = 0; i < m; i++) {
      const t = i === m - 1 ? 1 : lerp(s === stems[0] ? 0.2 : 0.25, 0.97, (i + 0.5 * r()) / (m - 1));
      const side = (i + (s === stems[0] ? 0 : 1)) % 2 ? 1 : -1;
      const a = s.a + (i === m - 1 ? (r() - 0.5) * 0.5 : side * lerp(0.55, 1.35, r()));
      leaves.push({ x: s.x + Math.sin(s.a) * s.len * t, y: s.y + Math.cos(s.a) * s.len * t, a, s: tile * long * lerp(0.72, 1.12, r()) });
    }
  }
  leaves.sort(() => r() - 0.5);
  // Gumballs: spiny fruit, 3 cm across, hung on long stalks.
  if (species === "sweetgum")
    for (let i = 0; i < 2; i++) {
      const s = stems[1 + i]!;
      const [x, y] = [s.x + Math.sin(s.a) * s.len, s.y + Math.cos(s.a) * s.len];
      const [X, Y] = [x + (r() - 0.5) * tile * 0.12, y + tile * 0.1];
      canvas.stroke(x, y, X, Y, 2.4, 2.4, hex("#8b8a4e"), clip);
      for (let k = 0; k < 22; k++) canvas.stroke(X, Y, X + Math.sin(k * 0.286) * tile * 0.036, Y + Math.cos(k * 0.286) * tile * 0.036, 4, 1, hex("#6d6636"), clip);
      canvas.stroke(X, Y, X + 0.5, Y, tile * 0.05, tile * 0.05, hex("#8f8a48"), clip, 0.5);
    }
  leaves.forEach((leaf, i) => {
    if (i === Math.floor(leaves.length * 0.45)) for (const s of stems) canvas.stroke(s.x, s.y, s.x + Math.sin(s.a) * s.len, s.y + Math.cos(s.a) * s.len, s.w, s.w * 0.45, twig, clip, 0.35);
    // A leaf seen a little from the side is narrower, and one turned over shows its pale face.
    const wide = lerp(0.62, 1, Math.sqrt(r()));
    const back = r() < 0.12;
    const [c, n] = [Math.cos(leaf.a), Math.sin(leaf.a)];
    const lit = lerp(0.72, 1.12, r()) * lerp(0.82, 1.06, i / leaves.length);
    const base = back ? under : blend(deep, fresh, r() ** 2 * 0.75);
    const vein = blend(base, [214, 220, 150], species === "liveoak" ? 0.14 : 0.32);
    const lobes = species === "sweetgum" || species === "poplar";
    canvas.fill(
      LEAF[species],
      ([x, y]) => [leaf.x + (x * wide * c + y * n) * leaf.s, leaf.y + (-x * wide * n + y * c) * leaf.s],
      (x, y) => {
        const ax = Math.abs(x);
        // Midrib and side veins: from the leaf's base for palmate leaves, along the midrib for oaks.
        let v = smoothstep(0.013, 0.004, ax);
        if (lobes && y > 0.3) {
          const a = Math.atan2(ax, y - 0.33);
          for (const k of species === "sweetgum" ? [0.977, 2.06] : [0.9, 1.45]) v = Math.max(v, smoothstep(0.045, 0.012, Math.abs(a - k)) * 0.8);
        } else if (!lobes) {
          const f = (y - ax * 0.75) * (small ? 9 : 7.2);
          v = Math.max(v, smoothstep(0.13, 0.03, Math.abs(f - Math.round(f))) * smoothstep(0.34, 0.05, ax) * 0.55);
        }
        // Each half of the blade tips its own way, and the blade cups toward its edge.
        const tone = lit * (x > 0 ? 1.07 : 0.93) * (1 - ax * 0.22);
        const p = blend(base, vein, v);
        return [p[0] * tone, p[1] * tone, p[2] * tone];
      },
      clip,
    );
  });
}

/** Spanish moss: a hank of thin, curling grey strands that thins toward its end. */
function mossBeard(canvas: Canvas, ox: number, oy: number, tile: number, clip: [number, number, number, number], r: () => number) {
  const tones = ["#8f907a", "#a5a48c", "#777861", "#98957a"].map(hex);
  for (let i = 0; i < 74; i++) {
    const off = (r() - 0.5) * (r() < 0.5 ? 0.2 : 0.5);
    let x = ox + tile * (0.5 + off);
    let y = oy + 4;
    let a = (r() - 0.5) * 0.35;
    const len = tile * lerp(0.25, 0.96, r()) * (1 - 1.5 * Math.abs(off));
    const c = tones[Math.floor(r() * 4)]!;
    const t = lerp(0.6, 1.1, i / 74);
    for (let k = 0; k < 16; k++) {
      a = a * 0.72 + (r() - 0.5) * 0.8 - ((x - ox) / tile - 0.5) * 0.9;
      const [X, Y] = [x + (Math.sin(a) * len) / 16, y + (Math.cos(a) * len) / 16];
      canvas.stroke(x, y, X, Y, 2.1, 1.9, [c[0] * t, c[1] * t, c[2] * t], clip, 0.25);
      if (r() < 0.35) canvas.stroke(X, Y, X + (r() - 0.5) * 22, Y + r() * 16, 1.7, 1, [c[0] * t, c[1] * t, c[2] * t], clip);
      [x, y] = [X, Y];
    }
  }
}

/** Loblolly: three quarters hold a shoot from the side, brushed with needles in threes; the last looks down its tip. */
function pineTuft(canvas: Canvas, ox: number, oy: number, tile: number, clip: [number, number, number, number], r: () => number, n: number) {
  const tones = ["#74843a", "#627332", "#879448", "#55662d"].map(hex);
  const old = hex("#8a7c3e");
  const twig = hex("#8a6242");
  // The card is 0.40 m across and a needle 15 to 23 cm.
  const px = tile / SPECIES.loblolly.spray;
  const fascicle = (x: number, y: number, a: number, len: number, lit: number) => {
    const c = r() < 0.05 ? old : tones[Math.floor(r() * 4)]!;
    for (let k = -1; k <= 1; k++) {
      const spread = a + k * lerp(0.02, 0.07, r());
      const l = len * lerp(0.92, 1.05, r());
      const mid = spread + (r() - 0.5) * 0.08;
      const [mx, my] = [x + Math.sin(mid) * l * 0.5, y + Math.cos(mid) * l * 0.5];
      const end = spread + (r() - 0.5) * 0.22;
      const t = lit * lerp(0.86, 1.14, r());
      const col: Rgb = [c[0] * t, c[1] * t, c[2] * t];
      canvas.stroke(x, y, mx, my, 1.9, 1.9, col, clip, 0.2);
      canvas.stroke(mx, my, mx + Math.sin(end) * l * 0.5, my + Math.cos(end) * l * 0.5, 1.9, 1.1, col, clip, 0.2);
    }
  };
  if (n === 3) {
    const [cx, cy] = [ox + tile / 2, oy + tile / 2];
    for (let i = 0; i < 74; i++) fascicle(cx + (r() - 0.5) * 8, cy + (r() - 0.5) * 8, r() * TAU, px * lerp(0.13, 0.195, r()), lerp(0.6, 1.1, i / 74));
    canvas.stroke(cx - 2, cy, cx + 2, cy, 9, 9, hex("#a9824f"), clip);
    return;
  }
  // A shoot: needles stand out low on it and lie forward at its end.
  const x0 = ox + tile / 2;
  const y0 = oy + 6;
  const lean = (r() - 0.5) * 0.16;
  const long = px * 0.2;
  const count = 62;
  for (let i = 0; i < count; i++) {
    if (i === Math.floor(count * 0.42)) canvas.stroke(x0, y0, x0 + lean * long, y0 + long, 7, 5, twig, clip, 0.45);
    const t = Math.sqrt(r());
    const side = r() < 0.5 ? -1 : 1;
    const a = lean + side * lerp(1.45, 0.75, t ** 1.6) * r() ** 0.8;
    fascicle(x0 + lean * long * t, y0 + long * t, a, px * lerp(0.145, 0.2, r()), lerp(0.62, 1.12, i / count));
  }
}

/** Eastern redcedar: cords of scale leaves, forking again and again into a dense, blunt plume. */
function cedarSpray(canvas: Canvas, ox: number, oy: number, tile: number, clip: [number, number, number, number], r: () => number) {
  const tones = ["#5f7a45", "#50693c", "#728c4e", "#869c5a"].map(hex);
  const twig = hex("#7a5236");
  const segs: { x: number; y: number; X: number; Y: number; w: number; d: number }[] = [];
  const grow = (x: number, y: number, a: number, len: number, depth: number) => {
    const steps = Math.max(2, Math.round(len / (tile * 0.03)));
    let b = a;
    for (let i = 0; i < steps; i++) {
      b += (r() - 0.5) * 0.22;
      const [X, Y] = [x + (Math.sin(b) * len) / steps, y + (Math.cos(b) * len) / steps];
      segs.push({ x, y, X, Y, w: depth === 0 ? 5.5 : depth === 1 ? 4.6 : 4, d: depth });
      x = X;
      y = Y;
      if (depth < 3 && i > (depth ? 0 : 1)) for (const side of [-1, 1]) if (r() < 0.7) grow(x, y, b + side * lerp(0.35, 0.72, r()), len * lerp(0.22, 0.42, r()) * (1.15 - (i / steps) * 0.6), depth + 1);
    }
  };
  grow(ox + tile / 2, oy + 5, (r() - 0.5) * 0.2, tile * 0.86, 0);
  segs.sort((a, b) => a.d - b.d + (r() - 0.5) * 2.4);
  for (const s of segs) {
    const c = s.d === 0 ? twig : tones[Math.floor(r() * 4)]!;
    const t = lerp(0.66, 1.16, r());
    canvas.stroke(s.x, s.y, s.X, s.Y, s.w, s.w * 0.9, [c[0] * t, c[1] * t, c[2] * t], clip, 0.45);
  }
  // Berry-like cones, pale blue with bloom.
  for (let i = 0; i < 9; i++) {
    const s = segs[Math.floor(r() * segs.length)]!;
    canvas.stroke(s.X, s.Y, s.X + 1, s.Y + 1, 8, 8, blend(hex("#6f82a0"), hex("#3f5170"), r()), clip, 0.5);
  }
}

/* ---------- Bark ---------- */

interface Bark {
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
const BARK: Record<Species, () => Bark> = {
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
};

function* barkMaps(species: Species): Generator<void, { map: THREE.DataTexture; normalMap: THREE.DataTexture; mean: THREE.Color }> {
  const S = 512;
  const b = BARK[species]();
  const h = new Float32Array(S * S);
  const colour = new Uint8Array(S * S * 4);
  const normal = new Uint8Array(S * S * 4);
  const [low, mid, high, accent] = b.tone.map(hex) as [Rgb, Rgb, Rgb, Rgb];
  const mean: Rgb = [0, 0, 0];
  for (let y = 0; y < S; y++) {
    if (y % 16 === 0) yield;
    for (let x = 0; x < S; x++) {
      const [z, tone, fresh] = b.relief(x / S, y / S);
      const i = y * S + x;
      h[i] = z;
      const c = blend(low, blend(blend(mid, high, tone), accent, fresh), smoothstep(0.02, 0.5, z));
      const t = 0.88 + 0.22 * z;
      for (let k = 0; k < 3; k++) {
        const q = Math.min(255, c[k]! * t);
        colour[i * 4 + k] = q;
        mean[k] = mean[k]! + q / (S * S);
      }
      colour[i * 4 + 3] = 255;
    }
  }
  for (let y = 0; y < S; y++) {
    if (y % 64 === 0) yield;
    for (let x = 0; x < S; x++) {
      const dx = (h[y * S + ((x + 1) % S)]! - h[y * S + ((x + S - 1) % S)]!) * b.depth;
      const dy = (h[((y + 1) % S) * S + x]! - h[((y + S - 1) % S) * S + x]!) * b.depth;
      const l = Math.hypot(dx, dy, 1);
      normal.set([(-dx / l) * 127 + 128, (-dy / l) * 127 + 128, (1 / l) * 127 + 128, 255], (y * S + x) * 4);
    }
  }
  const make = (d: Uint8Array, srgb: boolean) => {
    const t = new THREE.DataTexture(d, S, S, THREE.RGBAFormat);
    t.wrapS = t.wrapT = THREE.RepeatWrapping;
    t.magFilter = THREE.LinearFilter;
    t.minFilter = THREE.LinearMipmapLinearFilter;
    t.generateMipmaps = true;
    t.anisotropy = 8;
    t.colorSpace = srgb ? THREE.SRGBColorSpace : THREE.NoColorSpace;
    t.needsUpdate = true;
    return t;
  };
  return { map: make(colour, true), normalMap: make(normal, false), mean: new THREE.Color().setRGB(mean[0] / 255, mean[1] / 255, mean[2] / 255, THREE.SRGBColorSpace) };
}

/* ---------- Bending in the wind ---------- */

interface Sway {
  uTall: { value: number };
  uMode: { value: THREE.Vector3 };
}
const SWAY = `attribute vec2 aSway;
attribute vec2 wind;
uniform float uTall;
uniform vec3 uMode;
// The tip moves by aSway; the stem follows its first mode; a limb turns with the stem where it joins and trails a little beyond.
vec3 swayTurn(vec3 r, vec2 u, float th) {
  vec3 k = vec3(u.y, 0.0, -u.x);
  return r * cos(th) + cross(k, r) * sin(th) + k * dot(k, r) * (1.0 - cos(th));
}
void swayAt(out vec2 d, out vec2 u, out float phi, out float slope) {
  vec3 a = instanceMatrix[0].xyz;
  vec3 c = instanceMatrix[2].xyz;
  vec3 w = vec3(aSway.x, 0.0, aSway.y);
  d = vec2(dot(a, w), dot(c, w)) / dot(a, a);
  float m = length(d);
  u = m > 1e-5 ? d / m : vec2(1.0, 0.0);
  float q = wind.x;
  phi = q * q * (uMode.x + q * (uMode.y + q * uMode.z));
  slope = m * q * (2.0 * uMode.x + q * (3.0 * uMode.y + q * 4.0 * uMode.z)) / uTall;
}
vec3 swayPoint(vec3 p) {
  vec2 d; vec2 u; float phi; float slope;
  swayAt(d, u, phi, slope);
  vec3 foot = vec3(0.0, wind.x * uTall, 0.0);
  vec3 q = foot + swayTurn(p - foot, u, atan(slope));
  float m = length(d);
  return q + vec3(d.x, 0.0, d.y) * (phi + wind.y) - vec3(0.0, m * phi * slope / 3.0 + m * wind.y * 0.25, 0.0);
}
vec3 swayNormal(vec3 n) {
  vec2 d; vec2 u; float phi; float slope;
  swayAt(d, u, phi, slope);
  return swayTurn(n, u, atan(slope));
}`;

/** Sunlight through a leaf: what lands on the far side comes out greener and softer. */
const THROUGH = `
uniform vec3 uThrough;
vec3 leafThrough(vec3 light, vec3 dir, vec3 n, vec3 view, vec3 tint) {
  float back = 0.5 - 0.5 * dot(n, dir);
  float glow = pow(max(dot(-view, dir), 0.0), 5.0);
  return light * tint * uThrough * RECIPROCAL_PI * (0.55 * back + 1.15 * glow);
}`;

/** Cut edges one pixel wide at any distance, whether or not the edge is multisampled. */
const EDGE = `
#ifdef USE_ALPHATEST
  // A card seen on edge would draw a streak that no real spray shows, so it fades out as it turns away.
  vec3 across = normalize(cross(dFdx(vViewPosition), dFdy(vViewPosition)));
  diffuseColor.a *= smoothstep(0.05, 0.3, abs(dot(across, normalize(vViewPosition))));
  // Needles are finer than a pixel from a few metres off: they cover part of it, so part of its samples (or, without
  // multisampling, a fine stipple of pixels) are drawn.
  float cut = clamp((diffuseColor.a - alphaTest) / max(fwidth(diffuseColor.a), 1e-4) + 0.5, 0.0, 1.0);
  diffuseColor.a = mix(cut, clamp(diffuseColor.a * 1.5, 0.0, 1.0), uSoft);
  #ifdef ALPHA_TO_COVERAGE
  if (diffuseColor.a < 0.02) discard;
  #else
  if (diffuseColor.a < mix(0.5, 0.06 + 0.88 * fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))), uSoft)) discard;
  diffuseColor.a = 1.0;
  #endif
#endif`;

function bends<M extends THREE.Material>(m: M, sway: Sway, leaf?: THREE.Color, bark?: THREE.Color, soft = 0): M {
  m.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, sway);
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\n" + SWAY)
      .replace("#include <beginnormal_vertex>", "#include <beginnormal_vertex>\nobjectNormal = swayNormal(objectNormal);")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\ntransformed = swayPoint(transformed);");
    if (bark) {
      // Vertex alpha is how rough the bark is: full on a bole, none on a twig.
      shader.uniforms.uBark = { value: bark };
      shader.fragmentShader = shader.fragmentShader
        .replace("#include <common>", "#include <common>\nuniform vec3 uBark;")
        .replace("#include <map_fragment>", "diffuseColor.rgb *= mix(uBark, texture2D(map, vMapUv).rgb, vColor.a);")
        .replace("#include <color_fragment>", "diffuseColor.rgb *= vColor.rgb;")
        .replace("#include <normal_fragment_maps>", THREE.ShaderChunk.normal_fragment_maps.replace("mapN.xy *= normalScale;", "mapN.xy *= normalScale * vColor.a;"));
    }
    shader.uniforms.uSoft = { value: soft };
    if (m instanceof THREE.MeshDepthMaterial && soft)
      shader.fragmentShader = shader.fragmentShader.replace("#include <alphatest_fragment>", "#ifdef USE_ALPHATEST\nif (diffuseColor.a < 0.26) discard;\n#endif");
    if (!leaf) return;
    shader.uniforms.uThrough = { value: leaf };
    const lights = THREE.ShaderChunk.lights_fragment_begin.replaceAll(
      "RE_Direct( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );",
      "RE_Direct( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );\nreflectedLight.directDiffuse += leafThrough( directLight.color, directLight.direction, geometryNormal, geometryViewDir, diffuseColor.rgb );",
    );
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", "#include <common>\nuniform float uSoft;\n" + THROUGH)
      // Leaf normals describe the crown, not the card, so the back of a card is lit like its front.
      .replace("#include <normal_fragment_begin>", THREE.ShaderChunk.normal_fragment_begin.replace("normal *= faceDirection;", ""))
      .replace("#include <alphatest_fragment>", EDGE)
      // A leaf in shade shows its own green, not a sheen of blue sky.
      .replace("#include <lights_physical_fragment>", "#include <lights_physical_fragment>\nmaterial.specularColor *= 0.45;\nmaterial.specularF90 = 0.35;")
      .replace("#include <lights_fragment_begin>", lights)
      .replace("#include <lights_fragment_maps>", THREE.ShaderChunk.lights_fragment_maps.replace("iblIrradiance += getIBLIrradiance( geometryNormal );", "iblIrradiance += 0.8 * getIBLIrradiance( geometryNormal ) + 0.5 * uThrough * getIBLIrradiance( - geometryNormal );"));
  };
  m.customProgramCacheKey = () => (leaf ? "tree-leaf-5" : bark ? "tree-wood-3" : `tree-depth-3-${soft}`) + m.type;
  return m;
}

/* ---------- Skeletons ---------- */

interface Node {
  p: THREE.Vector3;
  parent: number;
  r: number;
  /** On the leading stem. */
  stem: boolean;
  /** Height at which this limb leaves the stem, and the distance out along it. */
  join: number;
  out: number;
}
interface Spray {
  p: THREE.Vector3;
  /** The way the twig points. */
  d: THREE.Vector3;
  size: number;
  join: number;
  out: number;
  /** Light that gets this far into the crown, 0 to 1. */
  lit: number;
  /** Spanish moss, hanging from the limb. */
  moss?: boolean;
}
interface Skeleton {
  nodes: Node[];
  sprays: Spray[];
  cones: { p: THREE.Vector3; d: THREE.Vector3; join: number; out: number }[];
  height: number;
  /** Greatest distance of a twig from the stem. */
  reach: number;
}

/** Stem nodes from below ground to `top`, wandering a little. */
function stem(nodes: Node[], s: Spec, top: number, step: number, sweep: number, r: () => number) {
  const n = Math.max(3, Math.round((top + 0.4) / step));
  const [a, b, c, e] = [r() * TAU, r() * TAU, r() * 0.5 + 0.7, r() * 0.8 + 1.6];
  const base = s.dbh / 2 / (1 - 1.37 / s.height) ** s.taper;
  for (let i = 0; i <= n; i++) {
    const y = lerp(-0.4, top, i / n);
    const t = Math.max(0, y) / s.height;
    const w = sweep * smoothstep(0, 0.25, t);
    nodes.push({
      p: v3(w * (Math.sin(t * TAU * c + a) - Math.sin(a) + 0.35 * Math.sin(t * TAU * e + b)), y, w * (Math.cos(t * TAU * c + b) - Math.cos(b) + 0.35 * Math.cos(t * TAU * e + a))),
      parent: i - 1, r: Math.max(0.012, base * (1 - Math.min(0.995, t)) ** s.taper), stem: true, join: Math.max(0, y), out: 0,
    });
  }
}
/** A limb of its own path, as nodes, from the stem node nearest a height. Returns the index of each node. */
function limb(nodes: Node[], from: number, path: THREE.Vector3[], r0: number, r1: number): number[] {
  const root = nodes[from]!;
  let parent = from;
  let out = root.out;
  return path.map((p, i) => {
    out += p.distanceTo(nodes[parent]!.p);
    nodes.push({ p, parent, r: lerp(r0, r1, ((i + 1) / path.length) ** 0.8), stem: false, join: root.stem ? root.p.y : root.join, out });
    parent = nodes.length - 1;
    return parent;
  });
}
const heading = (azimuth: number, pitch: number) => v3(Math.cos(azimuth) * Math.cos(pitch), Math.sin(pitch), Math.sin(azimuth) * Math.cos(pitch));

function growPine(s: Spec, r: () => number): Skeleton {
  const nodes: Node[] = [];
  const sprays: Spray[] = [];
  const cones: Skeleton["cones"] = [];
  stem(nodes, s, s.height, 0.32, 0.1, r);
  const trunk = nodes.length;
  const at = (y: number) => {
    let k = 0;
    for (let i = 0; i < trunk; i++) if (Math.abs(nodes[i]!.p.y - y) < Math.abs(nodes[k]!.p.y - y)) k = i;
    return k;
  };
  const crownBase = s.base * s.height;
  const long = s.height - crownBase;
  const tuft = (i: number, d: THREE.Vector3, size = 1, p = nodes[i]!.p) => {
    const n = nodes[i]!;
    sprays.push({ p: p.clone(), d: d.clone().normalize(), size: s.spray * size * lerp(0.86, 1.12, r()), join: n.join, out: n.out, lit: 1 });
  };
  let turn = r() * TAU;
  // Dead stubs left where shade killed the lowest limbs.
  for (let y = crownBase * 0.62; y < crownBase; y += lerp(0.35, 0.9, r())) {
    turn += 2.4;
    const d = heading(turn, lerp(-0.25, 0.15, r()));
    const root = nodes[at(y)]!;
    const l = lerp(0.35, 1.5, r() ** 2);
    limb(nodes, at(y), [root.p.clone().addScaledVector(d, l * 0.5), root.p.clone().addScaledVector(d, l).add(v3(0, -0.06 * l, 0))], 0.02, 0.007);
  }
  for (let y = crownBase; y < s.height - 0.5; y += lerp(0.26, 0.52, r()) * lerp(1, 0.7, (y - crownBase) / long)) {
    const u = (y - crownBase) / long;
    const whorl = r() < 0.16 ? 1 : 2 + Math.floor(r() * 2.6);
    turn += r() * 2;
    for (let k = 0; k < whorl; k++) {
      const az = turn + (k * TAU) / whorl + (r() - 0.5) * 0.7;
      const L = Math.max(0.5, s.outline(u) * s.crown * lerp(0.62, 1.16, r()));
      const pitch0 = lerp(0.02, 0.95, u ** 1.15) + (r() - 0.5) * 0.25;
      const root = at(y);
      const steps = Math.max(3, Math.round(L / 0.45));
      const path: THREE.Vector3[] = [];
      const dirs: THREE.Vector3[] = [];
      let p = nodes[root]!.p.clone();
      let a = az;
      for (let i = 1; i <= steps; i++) {
        const t = i / steps;
        // The limb sags under its own weight, then its growing end turns to the light.
        const pitch = pitch0 - 0.34 * Math.sin(Math.PI * Math.min(1, t * 1.25)) * (1 - u) + 0.75 * t ** 3;
        a += (r() - 0.5) * 0.28;
        const d = heading(a, pitch);
        p = p.clone().addScaledVector(d, L / steps);
        path.push(p);
        dirs.push(d);
      }
      const r0 = Math.min(nodes[root]!.r * 0.55, 0.0085 * L + 0.004);
      const idx = limb(nodes, root, path, r0, 0.007);
      const from = L > 1.6 ? 0.34 : 0.1;
      let side = r() < 0.5 ? 1 : -1;
      for (let t = from; t < 0.98; t += 0.3 / L + 0.03 * r()) {
        const i = Math.min(steps - 1, Math.floor(t * steps));
        side = -side;
        const l = Math.max(0.22, (0.44 * (1 - t) + 0.13) * L * lerp(0.6, 1.15, r()));
        const d = dirs[i]!.clone().applyAxisAngle(UP, side * lerp(0.6, 1.05, r()));
        d.y += lerp(-0.05, 0.35, r());
        d.normalize();
        const m = Math.max(2, Math.round(l / 0.3));
        const sub: THREE.Vector3[] = [];
        let q = path[i]!.clone();
        const e = d.clone();
        for (let j = 1; j <= m; j++) {
          e.y += 0.16;
          e.x += (r() - 0.5) * 0.24;
          e.z += (r() - 0.5) * 0.24;
          e.normalize();
          q = q.clone().addScaledVector(e, l / m);
          sub.push(q);
        }
        const twig = limb(nodes, idx[i]!, sub, 0.0065 + 0.003 * l, 0.004);
        twig.forEach((n, j) => {
          const share = (j + 1) / m;
          if (share < 0.3) return;
          if (j === m - 1) tuft(n, e, 1.08);
          const back = j ? sub[j - 1]! : path[i]!;
          for (let q = r() * 0.5; q < 0.95; q += 0.5) tuft(n, e.clone().add(heading(r() * TAU, 0.45).multiplyScalar(lerp(0.35, 1, r()))), 0.95, back.clone().lerp(sub[j]!, q));
        });
        if (r() < 0.055) cones.push({ p: nodes[twig[0]!]!.p.clone().add(v3(0, -0.05, 0)), d: heading(r() * TAU, -0.5), join: y, out: nodes[twig[0]!]!.out });
      }
      tuft(idx.at(-1)!, dirs.at(-1)!, 1.1);
      tuft(idx.at(-2)!, dirs.at(-2)!.clone().add(heading(r() * TAU, 0.7)), 1);
    }
  }
  const top = nodes[trunk - 1]!;
  for (let k = 0; k < 7; k++) sprays.push({ p: top.p.clone().add(v3(0, -0.12 * k, 0)), d: heading(k * 2.4, 1.2 - k * 0.1), size: s.spray, join: top.p.y - 0.12 * k, out: 0, lit: 1 });
  return { nodes, sprays, cones, height: s.height, reach: s.crown };
}

function growCedar(s: Spec, r: () => number): Skeleton {
  const nodes: Node[] = [];
  const sprays: Spray[] = [];
  stem(nodes, s, s.height * 0.985, 0.25, 0.05, r);
  const trunk = nodes.length;
  const n = new Noise3(Math.floor(r() * 1e6));
  let turn = 0;
  const lo = s.base * s.height;
  for (let y = lo + 0.12; y < s.height * 0.975; y += lerp(0.05, 0.085, r())) {
    const u = (y - lo) / (s.height - lo);
    turn += 2.39996 + (r() - 0.5) * 0.6;
    // Bays and tongues in the outline: no redcedar is a clean cone.
    const rough = 1 + 0.3 * n.noise(Math.cos(turn) * 1.3, y * 0.75, Math.sin(turn) * 1.3) + (r() - 0.5) * 0.2;
    const R = s.outline(u) * s.crown * rough;
    // Limbs climb steeply, so one that ends at this height left the stem lower down.
    const climb = lerp(0.62, 1.5, u) * lerp(0.8, 1.2, r());
    const foot = Math.max(0.35, y - R * climb * 0.55);
    let k = 0;
    for (let i = 0; i < trunk; i++) if (Math.abs(nodes[i]!.p.y - foot) < Math.abs(nodes[k]!.p.y - foot)) k = i;
    const end = v3(Math.cos(turn) * R, y + R * 0.12, Math.sin(turn) * R).add(v3(nodes[k]!.p.x, 0, nodes[k]!.p.z));
    const steps = Math.max(2, Math.round(R / 0.35));
    const root = nodes[k]!.p;
    const path = Array.from({ length: steps }, (_, i) => {
      const t = (i + 1) / steps;
      return v3(lerp(root.x, end.x, t), lerp(root.y, end.y, t ** 1.25), lerp(root.z, end.z, t)).add(v3((r() - 0.5) * 0.06, 0, (r() - 0.5) * 0.06));
    });
    const idx = limb(nodes, k, path, Math.min(nodes[k]!.r * 0.45, 0.008 + 0.012 * R), 0.004);
    const count = Math.round(s.sprays.near / ((s.height - lo) / 0.0675));
    for (let i = 0; i < count; i++) {
      const t = 1 - 0.8 * r() ** 1.4;
      const j = Math.min(steps - 1, Math.floor(t * steps));
      const a = nodes[idx[j]!]!;
      const b = j ? path[j - 1]! : root;
      const p = a.p.clone().lerp(b, 1 - (t * steps - j));
      const d = a.p.clone().sub(b).normalize();
      // Shoots fan out round the limb and all turn up.
      p.add(heading(r() * TAU, (r() - 0.5) * 2).multiplyScalar(0.27 * r()));
      d.add(heading(r() * TAU, lerp(-0.9, 1.2, r())).multiplyScalar(1.25));
      d.y += 0.3;
      sprays.push({ p, d: d.normalize(), size: s.spray * lerp(0.6, 1.1, r()), join: a.join, out: a.out, lit: 1 });
    }
  }
  const tip = nodes[trunk - 1]!;
  for (let k = 0; k < 150; k++) {
    const down = 1.1 * r() ** 0.8;
    const y = tip.p.y - down;
    sprays.push({ p: v3(tip.p.x, y, tip.p.z).add(heading(r() * TAU, 0).multiplyScalar(0.2 * down * r())), d: heading(r() * TAU, lerp(0.7, 1.45, r())), size: s.spray * lerp(0.6, 0.95, r()), join: y, out: 0, lit: 1 });
  }
  return { nodes, sprays, cones: [], height: s.height, reach: s.crown };
}

/** Broadleaves: twigs grow toward open space inside the crown's outline (space colonisation, Runions and others 2007). */
function growBroad(species: Species, s: Spec, r: () => number): Skeleton {
  const nodes: Node[] = [];
  const live = species === "liveoak";
  const step = live ? 0.42 : 0.4;
  stem(nodes, s, s.leader * s.height, step, live ? 0.25 : species === "whiteoak" ? 0.35 : 0.14, r);
  const trunk = nodes.length;
  const lo = s.base * s.height;
  const long = s.height - lo;
  const lump = new Noise3(Math.floor(r() * 1e6));
  // A crown is a heap of smaller domes, one to a limb, and its foot is higher on some sides than others.
  const radius = (az: number, u: number) => {
    const [c, e] = [Math.cos(az), Math.sin(az)];
    const foot = live ? 0 : 0.13 * (1 + lump.noise(c * 1.2 + 9, 4.4, e * 1.2)) * smoothstep(0.5, 0, u);
    return s.outline(clamp01(u - foot)) * s.crown * (1 + 0.42 * lump.noise(c * 1.5 + 5, u * 3.4, e * 1.5) + 0.28 * lump.noise(c * 3.2, u * 6.5 + 3, e * 3.2)) * smoothstep(foot - 0.02, foot + 0.06, u + 0.02);
  };
  if (live) {
    // Five or six great limbs leave a short bole together, run out almost level, dip, and lift again at their ends.
    const limbs = 6;
    const a0 = r() * TAU;
    for (let k = 0; k < limbs; k++) {
      const low = k < 4;
      const az0 = a0 + (k * TAU) / (low ? 4 : 2) + (low ? 0 : 0.8) + (r() - 0.5) * 0.5;
      const L = s.crown * (low ? lerp(0.68, 0.86, r()) : 0.52);
      const m = Math.round(L / step);
      const path: THREE.Vector3[] = [];
      let p = nodes[trunk - 1 - Math.floor(r() * 2)]!.p.clone();
      let az = az0;
      const bend = (r() - 0.5) * 0.06;
      for (let i = 1; i <= m; i++) {
        const t = i / m;
        const pitch = low ? lerp(0.78, 0.1, smoothstep(0, 0.5, t)) - 0.2 * Math.sin(Math.PI * t) + 0.5 * smoothstep(0.66, 1, t) : lerp(1.15, 0.45, t);
        az += bend + 0.09 * Math.sin(t * 11 + k * 2) + (r() - 0.5) * 0.16;
        p = p.clone().addScaledVector(heading(az, pitch + (r() - 0.5) * 0.22), step);
        path.push(p);
      }
      limb(nodes, trunk - 1, path, 1, 1);
    }
  }
  // Points of open space: mostly near the crown's surface, where the light is.
  const want = live ? 2700 : species === "whiteoak" ? 2300 : 1700;
  const marks: THREE.Vector3[] = [];
  for (let guard = 0; marks.length < want && guard < want * 30; guard++) {
    const u = r();
    const az = r() * TAU;
    const R = radius(az, u);
    if (r() > (R / (s.crown * 1.24)) ** 1.6) continue;
    const q = (live ? 0.35 + 0.65 * r() ** 0.5 : r() ** 0.42) * R;
    // Openings low in the crown, where the great limbs show.
    if (live && u < 0.3 && lump.noise(Math.cos(az) * 1.7, 2.3, Math.sin(az) * 1.7) > -0.08) continue;
    // A flat crown's leaves are a shell over the limbs, not a filling between them.
    if (live && q < R * lerp(0.82, 0.2, smoothstep(0.05, 0.6, u))) continue;
    marks.push(v3(Math.cos(az) * q, lo + u * long, Math.sin(az) * q));
  }
  const near = new Int32Array(want).fill(-1);
  const gap = new Float32Array(want).fill(Infinity);
  const stale = new Uint8Array(want);
  const alive = new Uint8Array(want).fill(1);
  const look = (from: number) => {
    for (let k = 0; k < marks.length; k++) {
      if (!alive[k]) continue;
      const m = marks[k]!;
      for (let i = from; i < nodes.length; i++) {
        const n = nodes[i]!;
        // Limbs leave the stem inside the crown, never the bare bole.
        if (n.stem && (live || n.p.y < lo * 0.92)) continue;
        const d = n.p.distanceToSquared(m);
        if (d < gap[k]!) {
          gap[k] = d;
          near[k] = i;
          stale[k] = 0;
        }
      }
    }
  };
  look(0);
  const kill = (step * 1.25) ** 2;
  const climb = live ? 0.05 : species === "whiteoak" ? 0.12 : species === "poplar" ? 0.42 : 0.3;
  const pull = new THREE.Vector3();
  for (let pass = 0; pass < 90; pass++) {
    const pulls = new Map<number, THREE.Vector3>();
    for (let k = 0; k < marks.length; k++) {
      if (!alive[k]) continue;
      if (gap[k]! < kill || stale[k]! > 3) {
        alive[k] = 0;
        continue;
      }
      stale[k] = stale[k]! + 1;
      const i = near[k]!;
      pull.subVectors(marks[k]!, nodes[i]!.p).normalize();
      const sum = pulls.get(i);
      if (sum) sum.add(pull);
      else pulls.set(i, pull.clone());
    }
    if (!pulls.size) break;
    const before = nodes.length;
    for (const [i, d] of pulls) {
      const n = nodes[i]!;
      d.normalize();
      // Wood keeps its heading: a twig bends toward the light, it does not turn on the spot.
      if (!n.stem && n.parent >= 0) d.addScaledVector(pull.subVectors(n.p, nodes[n.parent]!.p).normalize(), 0.55);
      d.y += climb;
      d.x += (r() - 0.5) * 0.5;
      d.y += (r() - 0.5) * 0.4;
      d.z += (r() - 0.5) * 0.5;
      nodes.push({ p: n.p.clone().addScaledVector(d.normalize(), step), parent: i, r: 0, stem: false, join: n.stem ? n.p.y : n.join, out: n.out + step });
    }
    look(before);
  }
  // Pipe model: a limb's girth follows from the shoots it feeds.
  const kids: number[][] = nodes.map(() => []);
  nodes.forEach((n, i) => n.parent >= 0 && kids[n.parent]!.push(i));
  const load = new Float64Array(nodes.length);
  for (let i = nodes.length - 1; i >= 0; i--) {
    load[i] = kids[i]!.length ? kids[i]!.reduce((a, k) => a + load[k]!, 0) : 1;
  }
  // Near the bole a limb keeps close to its share of the section; toward the tips, each of which stands for a shoot of
  // several twigs, it thins faster, down to the 14 mm such a shoot is at its foot.
  const breast = nodes.findIndex((n) => n.p.y >= 1.37);
  const all = Math.log(load[breast]!);
  nodes.forEach((n, i) => {
    const pipe = 0.007 * (s.dbh / 2 / 0.007) ** ((Math.log(load[i]!) / all) ** 0.84);
    if (!n.stem) n.r = kids[i]!.length ? pipe : 0.004;
    // The bole thins a little between limbs as well as at them.
    else n.r = Math.max(0.02, pipe * (1 + 0.1 * (1 - Math.min(1, Math.max(0, n.p.y) / Math.max(lo, 1.5)))));
  });
  // Ease the kinks out of single runs.
  for (let pass = 0; pass < 2; pass++)
    for (let i = trunk; i < nodes.length; i++) {
      const k = kids[i]!;
      if (k.length !== 1) continue;
      nodes[i]!.p.multiplyScalar(0.5).addScaledVector(nodes[nodes[i]!.parent]!.p, 0.25).addScaledVector(nodes[k[0]!]!.p, 0.25);
    }
  // Leafy shoots on every thin twig, thickest at the ends.
  const sprays: Spray[] = [];
  const thin = nodes.flatMap((n, i) => (n.stem || load[i]! > 5 || n.p.y < lo * 0.8 ? [] : [i]));
  const weight = thin.map((i) => (kids[i]!.length ? 0.55 : 1.5));
  const per = s.sprays.near / weight.reduce((a, b) => a + b, 0);
  thin.forEach((i, j) => {
    const n = nodes[i]!;
    const back = nodes[n.parent]!.p;
    const d = n.p.clone().sub(back).normalize();
    const count = Math.floor(per * weight[j]! + r());
    for (let k = 0; k < count; k++) {
      const p = back.clone().lerp(n.p, 0.25 + 0.85 * r()).add(heading(r() * TAU, (r() - 0.5) * 2.4).multiplyScalar(0.3 * r()));
      const e = d.clone().multiplyScalar(0.7).add(heading(r() * TAU, lerp(-0.7, 0.9, r())));
      sprays.push({ p, d: e.normalize(), size: s.spray * lerp(0.7, 1.12, r()), join: n.join, out: n.out, lit: 1 });
    }
  });
  // Spanish moss (Tillandsia usneoides) hangs in beards under a live oak's limbs all along the coastal plain.
  if (live)
    nodes.forEach((n) => {
      if (n.stem || n.r > 0.2 || n.out < 2.5 || r() > 0.085) return;
      const size = lerp(0.5, 1.5, r() ** 1.5);
      if (n.p.y - size > 1.4) sprays.push({ p: n.p.clone().add(v3((r() - 0.5) * 0.1, -n.r * 0.5, (r() - 0.5) * 0.1)), d: v3((r() - 0.5) * 0.08, -1, (r() - 0.5) * 0.08).normalize(), size, join: n.join, out: n.out, lit: 1, moss: true });
    });
  return { nodes, sprays, cones: [], height: s.height, reach: s.crown };
}

/** How much sky each spray can see, from the leaves between it and six directions of light. */
function light(sk: Skeleton) {
  const cell = 0.9;
  const grid = new Map<number, number>();
  const key = (x: number, y: number, z: number) => (Math.floor(x / cell) + 512) * 1048576 + (Math.floor(y / cell) + 512) * 1024 + Math.floor(z / cell) + 512;
  for (const s of sk.sprays) if (!s.moss) grid.set(key(s.p.x, s.p.y, s.p.z), (grid.get(key(s.p.x, s.p.y, s.p.z)) ?? 0) + s.size * s.size);
  let total = 0;
  for (const v of grid.values()) total += v;
  const thick = 0.62 / (total / grid.size);
  const rays = [v3(0, 1, 0), v3(0.7, 0.7, 0), v3(-0.7, 0.7, 0), v3(0, 0.7, 0.7), v3(0, 0.7, -0.7)];
  const q = new THREE.Vector3();
  for (const s of sk.sprays) {
    let sum = 0;
    const out = v3(s.p.x, 0.25 * sk.reach, s.p.z).normalize();
    for (const ray of [...rays, out]) {
      let depth = 0;
      for (let k = 1; k <= 5; k++) {
        q.copy(s.p).addScaledVector(ray, k * cell);
        depth += grid.get(key(q.x, q.y, q.z)) ?? 0;
      }
      sum += Math.exp(-depth * thick);
    }
    s.lit = sum / 6;
  }
  const all = sk.sprays.map((s) => s.lit).sort((a, b) => a - b);
  const [lo, hi] = [all[Math.floor(all.length * 0.04)]!, all[Math.floor(all.length * 0.96)]!];
  for (const s of sk.sprays) s.lit = clamp01((s.lit - lo) / (hi - lo || 1));
}

const skeletons = new Map<string, Skeleton>();
function skeleton(species: Species, seed: number): Skeleton {
  const id = `${species}:${seed}`;
  let sk = skeletons.get(id);
  if (!sk) {
    const s = SPECIES[species];
    const r = rng(seed * 2654435 + species.charCodeAt(1) * 97);
    sk = species === "loblolly" ? growPine(s, r) : species === "redcedar" ? growCedar(s, r) : growBroad(species, s, r);
    light(sk);
    skeletons.set(id, sk);
  }
  return sk;
}

/* ---------- Skeleton to surface ---------- */

const RINGS: Record<Lod, { thin: number; skip: number; sides(r: number): number }> = {
  near: { thin: 0, skip: 1, sides: (r) => (r > 0.3 ? 28 : r > 0.12 ? 14 : r > 0.05 ? 7 : r > 0.024 ? 5 : 3) },
  mid: { thin: 0.032, skip: 3, sides: (r) => (r > 0.12 ? 8 : r > 0.05 ? 5 : 3) },
  far: { thin: 0.07, skip: 6, sides: (r) => (r > 0.12 ? 5 : 3) },
};

function woodGeometry(species: Species, sk: Skeleton, lod: Lod, seed: number): THREE.BufferGeometry {
  const s = SPECIES[species];
  const { skip, sides } = RINGS[lod];
  // On broadleaves the last few centimetres of twig are drawn on the leaf cards.
  // Far off, a stout tree shows no more limbs than a slight one.
  const thin = Math.max(RINGS[lod].thin, s.conifer ? 0 : 0.0045, lod === "far" ? s.dbh * 0.09 : 0);
  const tile = BARK[species]().tile;
  const { nodes } = sk;
  const kids: number[][] = nodes.map(() => []);
  nodes.forEach((n, i) => n.parent >= 0 && kids[n.parent]!.push(i));
  const pos: number[] = [];
  const nrm: number[] = [];
  const uv: number[] = [];
  const col: number[] = [];
  const wind: number[] = [];
  const index: number[] = [];
  const noise = new Noise3(seed + 17);
  const flex = (n: Node) => s.whip * (n.out / sk.reach) ** 2 * 0.5;
  const starts: [from: number, first: number][] = [[-1, 0]];
  while (starts.length) {
    const [from, first] = starts.pop()!;
    const chain: number[] = from >= 0 ? [from] : [];
    for (let i = first; ; ) {
      chain.push(i);
      const next = kids[i]!;
      if (!next.length) break;
      // The stem goes on as the stem; elsewhere the stoutest shoot is the limb and the others leave it.
      let lead = next[0]!;
      for (const k of next) if (nodes[k]!.stem && !nodes[lead]!.stem ? true : nodes[k]!.stem === nodes[lead]!.stem && nodes[k]!.r > nodes[lead]!.r) lead = k;
      for (const k of next) if (k !== lead && nodes[k]!.r >= thin) starts.push([i, k]);
      if (nodes[lead]!.r < thin) break;
      i = lead;
    }
    if (chain.length < 2) continue;
    const isStem = nodes[chain[1]!]!.stem;
    let list = chain.map((i) => nodes[i]!);
    if (skip > 1 || (!isStem && list[1]!.r < 0.03)) {
      const every = Math.max(skip, list[1]!.r < 0.014 ? 4 : 2);
      list = list.filter((_, i) => i === 0 || i === list.length - 1 || i % every === 0 || (isStem && lod !== "far" && list[i]!.p.y < 1.2));
    }
    // A limb starts inside the wood it leaves, with a collar.
    const own = nodes[chain[1]!]!.r;
    const n = sides(isStem ? s.dbh / 2 : own);
    const start = pos.length / 3;
    const T = new THREE.Vector3();
    const N = new THREE.Vector3();
    const B = new THREE.Vector3();
    let v = 0;
    const round = Math.max(1, Math.round((TAU * own * (isStem ? 1.25 : 1)) / tile[0]));
    list.forEach((nd, i) => {
      const a = list[Math.max(0, i - 1)]!.p;
      const b = list[Math.min(list.length - 1, i + 1)]!.p;
      T.subVectors(b, a).normalize();
      if (i === 0) N.crossVectors(T, Math.abs(T.y) > 0.9 ? v3(1, 0, 0) : UP).normalize();
      else N.addScaledVector(T, -N.dot(T)).normalize();
      B.crossVectors(T, N);
      if (i) v += (nd.p.distanceTo(list[i - 1]!.p) * Math.max(1, (round * tile[0]) / (TAU * own))) / tile[1];
      let radius = !isStem && from >= 0 && i === 0 ? Math.min(own * 1.45, nd.r * 0.96) : nd.r;
      if (i === list.length - 1 && !isStem) radius = Math.min(radius, 0.005);
      const y = nd.p.y;
      for (let k = 0; k <= n; k++) {
        const t = (k / n) * TAU;
        let q = radius;
        if (isStem && y < 2.2) {
          // Root flare: buttresses that die out by head height.
          const fall = Math.exp(-Math.max(0, y + 0.15) / (0.32 + s.dbh * 0.35));
          const c = Math.cos(t);
          const e = Math.sin(t);
          q *= 1 + fall * (0.34 + 0.5 * Math.max(0, noise.noise(c * 1.9 + 3, 1.7, e * 1.9)) * 1.6 + 0.12 * Math.sin(t * 5 + seed));
        }
        // Boles are not lathe-turned: a slow swell round and along them.
        if (lod === "near" && radius > 0.05) q *= 1 + 0.06 * noise.noise(Math.cos(t) * 1.1, y * 0.6 + nd.out, Math.sin(t) * 1.1);
        const cx = N.x * Math.cos(t) + B.x * Math.sin(t);
        const cy = N.y * Math.cos(t) + B.y * Math.sin(t);
        const cz = N.z * Math.cos(t) + B.z * Math.sin(t);
        pos.push(nd.p.x + cx * q, nd.p.y + cy * q, nd.p.z + cz * q);
        nrm.push(cx, cy, cz);
        uv.push((k / n) * round, v);
        const tint = barkTint(species, nd, isStem, s);
        col.push(...tint);
        wind.push((nd.stem ? Math.max(0, y) : nd.join) / s.height, nd.stem ? 0 : flex(nd));
      }
    });
    for (let i = 0; i < list.length - 1; i++)
      for (let k = 0; k < n; k++) {
        const a = start + i * (n + 1) + k;
        const b = a + n + 1;
        index.push(a, a + 1, b + 1, a, b + 1, b);
      }
  }
  if (sk.cones.length && lod === "near") {
    // Cones: a stack of scale rings that narrows to a point, 10 cm long.
    for (const c of sk.cones) {
      const T = c.d.clone().normalize();
      const N = v3().crossVectors(T, UP).normalize();
      const B = v3().crossVectors(T, N);
      const start = pos.length / 3;
      const prof: [number, number][] = [[0.012, 0], [0.03, 0.012], [0.024, 0.02], [0.036, 0.036], [0.028, 0.044], [0.032, 0.06], [0.022, 0.068], [0.022, 0.082], [0.002, 0.1]];
      for (const [q, h] of prof)
        for (let k = 0; k <= 7; k++) {
          const t = (k / 7) * TAU;
          const d = N.clone().multiplyScalar(Math.cos(t)).addScaledVector(B, Math.sin(t));
          pos.push(c.p.x + T.x * h + d.x * q, c.p.y + T.y * h + d.y * q, c.p.z + T.z * h + d.z * q);
          nrm.push(d.x, d.y, d.z);
          uv.push(k / 7, h * 3);
          col.push(0.62, 0.5, 0.42, 0);
          wind.push(c.join / s.height, s.whip * (c.out / sk.reach) ** 2 * 0.5);
        }
      for (let i = 0; i < prof.length - 1; i++)
        for (let k = 0; k < 7; k++) {
          const a = start + i * 8 + k;
          index.push(a, a + 1, a + 9, a, a + 9, a + 8);
        }
    }
  }
  return pack({ position: [pos, 3], normal: [nrm, 3], uv: [uv, 2], color: [col, 4], wind: [wind, 2] }, index);
}
/** Bark changes up a tree: loblolly turns orange and flaky aloft, twigs are smooth and carry their own colour. */
function barkTint(species: Species, n: Node, isStem: boolean, s: Spec): [number, number, number, number] {
  const twig = smoothstep(0.03, 0.008, n.r);
  const foot = isStem ? smoothstep(0.9, 0, n.p.y) * 0.32 : 0;
  const up = clamp01(n.p.y / s.height);
  const [a, b]: [Rgb, Rgb] =
    species === "loblolly" ? [[lerp(1, 1.22, up), lerp(1, 1.02, up), lerp(1, 0.86, up)], [0.95, 0.78, 0.62]]
    : species === "redcedar" ? [[1, 1, 1], [0.95, 0.8, 0.7]]
    : species === "whiteoak" ? [[1, 1, 1], [0.82, 0.8, 0.76]]
    : species === "liveoak" ? [[1, 1, 1], [1.05, 1.05, 1]]
    : [[1, 1, 1], [0.9, 0.84, 0.74]];
  const c = blend(a, b, twig);
  return [c[0] * (1 - foot), c[1] * (1 - foot), c[2] * (1 - foot * 1.15), smoothstep(0.012, 0.11, n.r)];
}

function pack(parts: Record<string, [number[], number]>, index: number[]) {
  const g = new THREE.BufferGeometry();
  for (const [name, [data, size]] of Object.entries(parts)) g.setAttribute(name, new THREE.Float32BufferAttribute(data, size));
  g.setIndex(index);
  g.computeBoundingSphere();
  return g;
}

/** Joins neighbouring sprays until about `want` are left, each as large as the space it now fills. */
function gather(sprays: Spray[], want: number): Spray[] {
  if (sprays.length <= want * 1.1) return sprays;
  const key = (p: THREE.Vector3, cell: number) => (Math.floor(p.x / cell) + 512) * 1048576 + (Math.floor(p.y / cell) + 512) * 1024 + Math.floor(p.z / cell) + 512;
  const bin = (cell: number) => {
    const m = new Map<number, Spray[]>();
    for (const s of sprays) {
      const k = key(s.p, cell);
      const l = m.get(k);
      if (l) l.push(s);
      else m.set(k, [s]);
    }
    return m;
  };
  let [lo, hi] = [0.1, 6];
  for (let i = 0; i < 9; i++) {
    const c = (lo + hi) / 2;
    if (new Set(sprays.map((q) => key(q.p, c))).size > want) lo = c;
    else hi = c;
  }
  const cell = hi;
  const typical = sprays.length / bin(cell).size;
  return [...bin(cell).values()].map((l) => {
    const [p, d] = [v3(), v3()];
    let [size, join, out, lit] = [0, 0, 0, 0];
    for (const s of l) {
      p.add(s.p);
      d.add(s.d);
      size += s.size;
      join += s.join;
      out += s.out;
      lit += s.lit;
    }
    const n = l.length;
    const full = Math.min(1.25, Math.sqrt(n / typical));
    return { p: p.multiplyScalar(1 / n), d: d.normalize(), size: Math.max((size / n) * 1.3, cell * lerp(0.8, 1.42, clamp01(full))), join: join / n, out: out / n, lit: lit / n };
  });
}

function leafGeometry(species: Species, sk: Skeleton, lod: Lod, seed: number): THREE.BufferGeometry {
  const s = SPECIES[species];
  const pine = species === "loblolly";
  const r = rng(seed + 99);
  const moss = sk.sprays.filter((q) => q.moss);
  const list = [...gather(sk.sprays.filter((q) => !q.moss), s.sprays[lod]), ...(lod === "far" ? [] : gather(moss, lod === "near" ? moss.length : s.sprays.mid / 12)).map((q) => ({ ...q, d: v3(0, -1, 0) }))];
  const pos: number[] = [];
  const nrm: number[] = [];
  const uv: number[] = [];
  const col: number[] = [];
  const wind: number[] = [];
  const index: number[] = [];
  const mid = v3(0, lerp(s.base * s.height, s.height, 0.42), 0);
  const [X, Y, Z, O, C] = [v3(), v3(), v3(), v3(), v3()];
  const quad = (sp: Spray, x: THREE.Vector3, y: THREE.Vector3, tile: number, w: number, h: number, back: number) => {
    const start = pos.length / 3;
    const flip = r() < 0.5 ? -1 : 1;
    // Leaves deep in the crown get little sky; those on top are young and bright.
    const shade = (sp.moss ? 0.9 : lerp(0.4, 1.08, sp.lit ** 0.8)) * lerp(0.86, 1.12, r());
    const warm = (r() - 0.45) * 0.16;
    for (const [a, b] of [[-0.5, 0], [0.5, 0], [0.5, 1], [-0.5, 1]] as const) {
      C.copy(sp.p).addScaledVector(x, a * w).addScaledVector(y, b * h - back * h);
      pos.push(C.x, C.y, C.z);
      // Shading normal: the way this part of the crown faces, bent by the spray's own bulge.
      Z.subVectors(C, sp.p).multiplyScalar(1.1 / sp.size).addScaledVector(O, 1.15);
      Z.y += 0.28;
      Z.normalize();
      nrm.push(Z.x, Z.y, Z.z);
      uv.push(((tile % 2) + 0.5 + a * flip * 0.99) / 2, (Math.floor(tile / 2) + 0.005 + b * 0.99) / 2);
      // Under a blue sky a leaf's own warm green needs its full red.
      col.push(shade * ((s.conifer ? 1.02 : 1.14) + warm), shade * ((s.conifer ? 1.12 : 0.98) + warm * 0.25), shade * (sp.moss ? 1 : 0.76 - warm));
      wind.push(sp.join / s.height, s.whip * (sp.out / sk.reach) ** 2 * 0.5);
    }
    index.push(start, start + 1, start + 2, start, start + 2, start + 3);
  };
  for (const sp of list) {
    O.subVectors(sp.p, mid);
    O.y *= s.crown / ((s.height * (1 - s.base)) / 2);
    O.normalize();
    Y.copy(sp.d);
    if (pine) {
      // A tuft is round: two crossed views along the shoot and one straight down its tip.
      X.crossVectors(Y, heading(r() * TAU, 0.2)).normalize();
      const back = lod === "near" ? 0.12 : 0.5;
      quad(sp, X, Y, Math.floor(r() * 3), sp.size, sp.size, back);
      if (lod !== "far") {
        Z.crossVectors(X, Y).normalize();
        quad(sp, Z.clone(), Y, Math.floor(r() * 3), sp.size, sp.size, back);
      }
      if (lod === "near" && r() < 0.6) {
        const tip = { ...sp, p: sp.p.clone().addScaledVector(Y, sp.size * 0.36) };
        quad(tip, X.clone(), v3().crossVectors(X, Y).normalize(), 3, sp.size * 0.92, sp.size * 0.92, 0.5);
      }
      continue;
    }
    if (sp.moss) {
      X.copy(heading(r() * TAU, 0));
      const half = lod === "far" ? 0.7 : 0.5;
      quad(sp, X.clone(), Y.clone(), 3, sp.size * half, sp.size, 0);
      if (lod === "near") quad(sp, v3(-X.z, 0, X.x), Y.clone(), 3, sp.size * half, sp.size, 0);
      continue;
    }
    // Cards face outward and upward more often than not, but far from always, so no side of the crown is thin.
    X.set(r() - 0.5, r() - 0.5, r() - 0.5).multiplyScalar(2).addScaledVector(O, 0.75);
    X.y += 0.35;
    X.cross(Y).normalize();
    quad(sp, X.clone(), Y.clone(), Math.floor(r() * (species === "liveoak" ? 3 : 4)), sp.size, sp.size, lod === "near" ? 0.05 : 0.5);
  }
  return pack({ position: [pos, 3], normal: [nrm, 3], uv: [uv, 2], color: [col, 3], wind: [wind, 2] }, index);
}

/* ---------- Trees and forests ---------- */

interface Look {
  wood: THREE.MeshStandardMaterial;
  /** Cards of one spray each, for near trees, and of whole clumps, for the rest. */
  leaf: Record<"spray" | "clump", { lit: THREE.MeshStandardMaterial; depth: THREE.MeshDepthMaterial }>;
  woodDepth: THREE.MeshDepthMaterial;
}
/** A species' bark and leaves, painted once for every forest. */
const paints = new Map<Species, { bark: ReturnType<typeof barkMaps> extends Generator<void, infer T> ? T : never; sheet: ReturnType<typeof leafSheet> extends Generator<void, infer T> ? T : never }>();
function* paint(species: Species) {
  let p = paints.get(species);
  if (!p) paints.set(species, (p = { bark: yield* barkMaps(species), sheet: yield* leafSheet(species) }));
  return p;
}
const looks = new Map<Species, Look>();
function look(species: Species): Look {
  let l = looks.get(species);
  if (!l) {
    const s = SPECIES[species];
    const mode = swayMode(treePhysics(species)).shape;
    const sway: Sway = { uTall: { value: s.height }, uMode: { value: new THREE.Vector3(...mode) } };
    const { bark, sheet } = atOnce(paint(species));
    const through = new THREE.Color(species === "redcedar" ? "#8a9a48" : species === "loblolly" ? "#a9b04a" : species === "liveoak" ? "#a3b84a" : "#d6e86a");
    const depth = (map?: THREE.Texture) => bends(new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking, ...(map ? { map, alphaTest: 0.5 } : {}) }), sway, undefined, undefined, map && s.conifer ? 1 : 0);
    const leaves = (map: THREE.DataTexture) => ({
      lit: bends(
        new THREE.MeshStandardMaterial({ name: `${species}:leaf`, map, alphaTest: 0.5, side: THREE.DoubleSide, roughness: s.conifer ? 0.75 : 0.62, vertexColors: true, envMapIntensity: 0.9 }),
        sway,
        through,
        undefined,
        s.conifer ? 1 : 0,
      ),
      depth: depth(map),
    });
    l = {
      wood: bends(new THREE.MeshStandardMaterial({ map: bark.map, normalMap: bark.normalMap, roughness: 0.94, vertexColors: true }), sway, undefined, bark.mean),
      leaf: { spray: leaves(sheet.spray), clump: leaves(sheet.clump) },
      woodDepth: depth(),
    };
    l.wood.name = `${species}:wood`;
    looks.set(species, l);
  }
  return l;
}

const shapes = new Map<string, { wood: THREE.BufferGeometry; leaf: THREE.BufferGeometry }>();
function shape(species: Species, seed: number, lod: Lod) {
  const id = `${species}:${seed}:${lod}`;
  let g = shapes.get(id);
  if (!g) {
    const sk = skeleton(species, seed);
    g = { wood: woodGeometry(species, sk, lod, seed), leaf: leafGeometry(species, sk, lod, seed) };
    shapes.set(id, g);
  }
  return g;
}

export interface Placement {
  species: Species;
  x: number;
  y?: number;
  z: number;
  /** Metres; the species' own height when left out. */
  height?: number;
  yaw?: number;
}
export interface Forest {
  group: THREE.Group;
  readonly count: number;
  /** The physical inputs of one tree, for whatever works out its sway. */
  physics(i: number): TreePhysics;
  /** Deflection of tree `i`'s tip, metres along x and z. Call `flush` once after setting a frame's worth. */
  sway(i: number, x: number, z: number): void;
  flush(): void;
  /** Gives each tree the detail its distance from `eye` calls for. */
  look(eye: THREE.Vector3): void;
  dispose(): void;
}
export interface ForestOptions {
  seed?: number;
  /** Different trees grown per species. More variety costs two draw calls each, per level of detail in use. */
  variants?: number;
  /** Level of detail to start with, before `look` is called. */
  lod?: Lod;
  /** Distances, metres, at which near gives way to mid, and mid to far. */
  reach?: [near: number, mid: number];
  /** Smooth leaf edges with multisampling. Leave off on a see-through canvas. */
  smooth?: boolean;
}
const LODS: Lod[] = ["near", "mid", "far"];
/** The seed one of a forest's different trees grows from. */
const seedOf = (o: ForestOptions, variant: number) => variant + 1 + (o.seed ?? 1) * 10;

let before: Promise<unknown> = Promise.resolve();
/**
 * Paints and grows the trees a forest needs, a few milliseconds at a time, so that `makeForest` with the same options
 * finds them ready. Forests that ask together take turns, and share what they have in common.
 */
export function prepareTrees(species: Iterable<Species>, o: ForestOptions = {}): Promise<void> {
  const job = function* () {
    for (const s of new Set(species)) {
      yield* paint(s);
      for (let v = 0; v < (o.variants ?? 2); v++) {
        shape(s, seedOf(o, v), o.lod ?? "far");
        yield;
      }
    }
  };
  const mine = before.then(() => slowly(job()));
  before = mine.catch(() => {});
  return mine;
}

/** Many trees in few draw calls: each species, variant and level of detail is one pair of instanced meshes. */
export function makeForest(placements: Placement[], o: ForestOptions = {}): Forest {
  const group = new THREE.Group();
  group.name = "forest";
  const variants = o.variants ?? 2;
  const reach = o.reach ?? [28, 110];
  const r = rng(o.seed ?? 1);
  const trees = placements.map((p) => {
    const s = SPECIES[p.species];
    const k = (p.height ?? s.height) / s.height;
    // Girth varies a little more than height does.
    const wide = k * lerp(0.92, 1.1, r());
    const matrix = new THREE.Matrix4().compose(v3(p.x, p.y ?? 0, p.z), new THREE.Quaternion().setFromAxisAngle(UP, p.yaw ?? r() * TAU), v3(wide, k, wide));
    // Trees differ in depth of green first and in warmth second.
    const deep = lerp(0.84, 1.12, r());
    const warm = (r() - 0.5) * 0.16;
    const tint = new THREE.Color().setRGB(deep * (1 + warm), deep, deep * (1 - warm));
    return { p, matrix, tint, variant: Math.floor(r() * variants), height: p.height ?? s.height, wide, lod: o.lod ?? ("far" as Lod), at: v3(p.x, (p.y ?? 0) + (s.height * k) / 2, p.z), sway: [0, 0] as [number, number], slot: 0, set: undefined as Batch | undefined };
  });
  interface Batch {
    wood: THREE.InstancedMesh;
    leaf: THREE.InstancedMesh;
    sway: THREE.InstancedBufferAttribute;
    n: number;
  }
  const batches = new Map<string, Batch>();
  const batch = (species: Species, variant: number, lod: Lod): Batch => {
    const id = `${species}:${variant}:${lod}`;
    let b = batches.get(id);
    if (!b) {
      const room = trees.filter((t) => t.p.species === species && t.variant === variant).length;
      const g = shape(species, seedOf(o, variant), lod);
      const l = look(species);
      const leaf = l.leaf[lod === "near" ? "spray" : "clump"];
      const sway = new THREE.InstancedBufferAttribute(new Float32Array(room * 2), 2).setUsage(THREE.DynamicDrawUsage);
      const mesh = (geo: THREE.BufferGeometry, m: THREE.Material, d: THREE.Material) => {
        // The geometry is shared between forests; the sway of these trees is not.
        const own = new THREE.BufferGeometry();
        for (const [k, a] of Object.entries(geo.attributes)) own.setAttribute(k, a);
        own.setIndex(geo.index);
        own.boundingSphere = geo.boundingSphere;
        own.setAttribute("aSway", sway);
        const i = new THREE.InstancedMesh(own, m, room);
        i.customDepthMaterial = d;
        i.castShadow = i.receiveShadow = true;
        i.count = 0;
        i.name = id;
        group.add(i);
        return i;
      };
      b = { wood: mesh(g.wood, l.wood, l.woodDepth), leaf: mesh(g.leaf, leaf.lit, leaf.depth), sway, n: 0 };
      if (o.smooth) {
        leaf.lit.alphaToCoverage = true;
        // The edge's alpha picks samples; it must not also thin what is already opaque behind it.
        leaf.lit.blending = THREE.CustomBlending;
        leaf.lit.blendSrc = leaf.lit.blendSrcAlpha = leaf.lit.blendDstAlpha = THREE.OneFactor;
        leaf.lit.blendDst = THREE.ZeroFactor;
        leaf.lit.needsUpdate = true;
      }
      batches.set(id, b);
    }
    return b;
  };
  const white = new THREE.Color(1, 1, 1);
  const arrange = () => {
    for (const b of batches.values()) b.n = 0;
    for (const t of trees) {
      const b = batch(t.p.species, t.variant, t.lod);
      t.set = b;
      t.slot = b.n++;
      b.wood.setMatrixAt(t.slot, t.matrix);
      b.leaf.setMatrixAt(t.slot, t.matrix);
      b.leaf.setColorAt(t.slot, t.tint);
      b.wood.setColorAt(t.slot, white);
      b.sway.setXY(t.slot, ...t.sway);
    }
    for (const b of batches.values()) {
      for (const m of [b.wood, b.leaf]) {
        m.count = b.n;
        m.visible = b.n > 0;
        m.instanceMatrix.needsUpdate = true;
        if (m.instanceColor) m.instanceColor.needsUpdate = true;
        if (b.n) m.computeBoundingSphere();
      }
      b.sway.needsUpdate = true;
    }
  };
  arrange();
  return {
    group,
    count: trees.length,
    physics(i) {
      const t = trees[i]!;
      const s = SPECIES[t.p.species];
      return treePhysics(t.p.species, { height: t.height, dbh: s.dbh * t.wide });
    },
    sway(i, x, z) {
      const t = trees[i]!;
      t.sway[0] = x;
      t.sway[1] = z;
      t.set!.sway.setXY(t.slot, x, z);
    },
    flush() {
      for (const b of batches.values()) if (b.n) b.sway.needsUpdate = true;
    },
    look(eye) {
      let moved = false;
      for (const t of trees) {
        const d = t.at.distanceTo(eye);
        // A tree changes a little late, both ways, so none flickers on the line.
        const slack = (k: number) => (LODS.indexOf(t.lod) <= k ? 1.06 : 0.94);
        const want = LODS[d < reach[0] * slack(0) ? 0 : d < reach[1] * slack(1) ? 1 : 2]!;
        if (want !== t.lod) {
          t.lod = want;
          moved = true;
        }
      }
      if (moved) arrange();
    },
    dispose() {
      for (const b of batches.values())
        for (const m of [b.wood, b.leaf]) {
          m.dispose();
          m.geometry.dispose();
        }
      group.clear();
    },
  };
}

/** One tree on the origin. */
export const makeTree = (species: Species, o: { seed?: number; lod?: Lod; height?: number; smooth?: boolean } = {}) =>
  makeForest([{ species, x: 0, z: 0, yaw: 0, height: o.height }], { variants: 1, seed: o.seed ?? 1, lod: o.lod ?? "near", smooth: o.smooth });

/* ---------- Cap turf ---------- */

export interface Turf {
  mesh: THREE.InstancedMesh;
  /** How far the tip of a 30 cm blade is blown, metres along x and z. */
  set(x: number, z: number): void;
  dispose(): void;
}
export interface TurfOptions {
  /** Tufts to a square metre. */
  density?: number;
  /** Blade length, metres. */
  height?: number;
  seed?: number;
  /** Blades in a tuft: 18 up close, 7 from a distance. */
  blades?: number;
  /** Ground height, for turf on a slope. */
  ground?(x: number, z: number): number;
  /** Leaves out tufts where this is false. */
  where?(x: number, z: number): boolean;
}
/** Tufted grass over a rectangle: tall fescue and bermuda as they stand on a landfill cap, green at the heart and straw at the tips. */
export function makeTurf(area: [x0: number, z0: number, x1: number, z1: number], o: TurfOptions = {}): Turf {
  const r = rng(o.seed ?? 5);
  const tall = o.height ?? 0.24;
  const blades = o.blades ?? 18;
  const pos: number[] = [];
  const nrm: number[] = [];
  const col: number[] = [];
  const bend: number[] = [];
  const index: number[] = [];
  const tones = ["#5d7a34", "#718a3f", "#4b682c", "#8d8f4a", "#a89a5c"].map((h) => new THREE.Color(h));
  const straw = new THREE.Color("#c2ad72");
  const root = new THREE.Color("#4a4a2a");
  const c = new THREE.Color();
  for (let i = 0; i < blades; i++) {
    const a = r() * TAU;
    const from = 0.05 * Math.sqrt(r());
    const len = tall * lerp(0.55, 1.2, r());
    const lean = lerp(0.12, 0.75, r() ** 1.4);
    const face = a + (r() - 0.5) * 1.2;
    const w = lerp(0.0028, 0.0052, r()) * (blades < 10 ? 2.2 : 1);
    const base = tones[Math.floor(r() ** 1.5 * tones.length)]!;
    const dry = r() < 0.18 ? 0.8 : 0.25 * r();
    const start = pos.length / 3;
    const steps = 3;
    for (let k = 0; k <= steps; k++) {
      const t = k / steps;
      // Each blade arches: its slope grows toward the tip.
      const out = from + len * lean * t * t;
      const y = len * t * (1 - 0.32 * lean * t);
      const half = w * (1 - t ** 2.2) + 0.0002;
      const [sx, sz] = [-Math.sin(face) * half, Math.cos(face) * half];
      c.copy(root).lerp(base, smoothstep(0, 0.45, t)).lerp(straw, dry * smoothstep(0.45, 1, t));
      for (const q of k === steps ? [0] : [-1, 1]) {
        pos.push(Math.cos(a) * out + sx * q, y, Math.sin(a) * out + sz * q);
        const n = v3(Math.cos(a) * -0.35 + sx * q * 40, 1, Math.sin(a) * -0.35 + sz * q * 40).normalize();
        nrm.push(n.x, n.y, n.z);
        col.push(c.r, c.g, c.b);
        bend.push(t * (len / 0.3));
      }
    }
    for (let k = 0; k < steps - 1; k++) {
      const q = start + k * 2;
      index.push(q, q + 1, q + 3, q, q + 3, q + 2);
    }
    const q = start + (steps - 1) * 2;
    index.push(q, q + 1, q + 2);
  }
  const g = pack({ position: [pos, 3], normal: [nrm, 3], color: [col, 3], bend: [bend, 1] }, index);
  const uBlow = { value: new THREE.Vector2() };
  const patch = <M extends THREE.Material>(m: M, lit: boolean): M => {
    m.onBeforeCompile = (shader) => {
      shader.uniforms.uBlow = uBlow;
      shader.vertexShader = shader.vertexShader.replace("#include <common>", "#include <common>\nattribute float bend;\nuniform vec2 uBlow;").replace(
        "#include <begin_vertex>",
        `#include <begin_vertex>
vec3 bx = instanceMatrix[0].xyz; vec3 bz = instanceMatrix[2].xyz;
vec3 bw = vec3(uBlow.x, 0.0, uBlow.y);
vec2 bd = vec2(dot(bx, bw), dot(bz, bw)) / dot(bx, bx) * bend * bend;
transformed.xz += bd;
transformed.y -= dot(bd, bd) / (2.0 * max(transformed.y, 0.05));`,
      );
      if (lit) shader.fragmentShader = shader.fragmentShader.replace("#include <normal_fragment_begin>", THREE.ShaderChunk.normal_fragment_begin.replace("normal *= faceDirection;", ""));
    };
    m.customProgramCacheKey = () => "turf-1" + m.type;
    return m;
  };
  const material = patch(new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.8, side: THREE.DoubleSide }), true);
  const [x0, z0, x1, z1] = area;
  const count = Math.round((x1 - x0) * (z1 - z0) * (o.density ?? 22));
  const mesh = new THREE.InstancedMesh(g, material, count);
  const patchy = new Noise3((o.seed ?? 5) + 40);
  const [m4, q4, p3, s3] = [new THREE.Matrix4(), new THREE.Quaternion(), v3(), v3()];
  let n = 0;
  for (let i = 0; i < count; i++) {
    const [x, z] = [lerp(x0, x1, r()), lerp(z0, z1, r())];
    if (o.where && !o.where(x, z)) continue;
    // Turf grows in patches: thick and green here, thin and dry there.
    const rich = clamp01(0.5 + 0.8 * patchy.fbm(x * 0.12, 0, z * 0.12, 3));
    if (r() > 0.45 + rich) continue;
    const k = lerp(0.62, 1.3, rich) * lerp(0.7, 1.2, r());
    m4.compose(p3.set(x, (o.ground?.(x, z) ?? 0) - 0.01, z), q4.setFromAxisAngle(UP, r() * TAU), s3.set(k * lerp(0.9, 1.4, r()), k, k * lerp(0.9, 1.4, r())));
    mesh.setMatrixAt(n, m4);
    c.setRGB(lerp(1.28, 0.86, rich), lerp(1.08, 1, rich), lerp(0.86, 0.82, rich)).multiplyScalar(lerp(0.85, 1.12, r()));
    mesh.setColorAt(n++, c);
  }
  mesh.count = n;
  mesh.receiveShadow = true;
  mesh.name = "turf";
  mesh.customDepthMaterial = patch(new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking }), false);
  mesh.computeBoundingSphere();
  return {
    mesh,
    set: (x, z) => void uBlow.value.set(x, z),
    dispose() {
      g.dispose();
      material.dispose();
      mesh.dispose();
    },
  };
}

/* ---------- For src/studio.ts ---------- */

/**
 * `option` holds a species, or `line` (all six side by side), `lods` (one species three ways), `forest` (400 trees) or
 * `turf`; and optionally `near`, `mid` or `far`, `seed=3` and `sway=1.5` (metres at the tip).
 */
export function exhibit(option: string) {
  const all = Object.keys(SPECIES) as Species[];
  const num = (name: string, d: number) => Number(new RegExp(`${name}=(-?[\\d.]+)`).exec(option)?.[1] ?? d);
  const species = all.find((s) => option.includes(s)) ?? "loblolly";
  const lod = LODS.find((l) => new RegExp(`\\b${l}\\b`).test(option)) ?? "near";
  const seed = num("seed", 1);
  const object = new THREE.Group();
  const t0 = performance.now();
  let forest: Forest;
  let reach = 16;
  if (option.includes("forest")) {
    const r = rng(seed);
    const mix: Species[] = ["loblolly", "loblolly", "loblolly", "sweetgum", "poplar", "whiteoak"];
    const spots = Array.from({ length: 400 }, (): Placement => {
      const sp = mix[Math.floor(r() * mix.length)]!;
      return { species: sp, x: (r() - 0.5) * 190, z: -20 - r() * 95, height: SPECIES[sp].height * lerp(0.72, 1.1, r()) };
    });
    forest = makeForest(spots, { seed, variants: 2, smooth: true });
    forest.look(v3(0, 6, 60));
    reach = 110;
  } else if (option.includes("line")) {
    let x = -52;
    forest = makeForest(all.map((s, i): Placement => {
      x += i ? SPECIES[all[i - 1]!].crown + SPECIES[s].crown + 1.5 : 0;
      return { species: s, x, z: 0, yaw: 0 };
    }), { seed, variants: 1, lod, smooth: true });
    reach = 58;
  } else if (option.includes("lods")) {
    const group = new THREE.Group();
    LODS.forEach((l, i) => {
      const one = makeTree(species, { seed, lod: l, smooth: true });
      one.group.position.x = (i - 1) * SPECIES[species].crown * 2.4;
      group.add(one.group);
    });
    object.add(group);
    forest = makeForest([]);
    reach = 40;
  } else {
    forest = makeTree(species, { seed, lod, smooth: true });
    reach = SPECIES[species].crown * 1.4 + SPECIES[species].height * 0.4;
  }
  object.add(forest.group);
  let turf: Turf | undefined;
  if (option.includes("turf")) {
    turf = makeTurf([-9, -9, 9, 9], { density: 30 });
    object.add(turf.mesh);
  }
  console.log(`studio: built in ${Math.round(performance.now() - t0)} ms`);
  const push = num("sway", 0);
  for (let i = 0; i < forest.count; i++) forest.sway(i, push, push * 0.3);
  forest.flush();
  turf?.set(push * 0.1, push * 0.03);
  return { object, reach };
}
