/**
 * Leaves and bark, painted from what `species.ts` and `bark.ts` say of each tree: every leaf, needle and scale is drawn at
 * its true size and shape. Plain data with no three.js in it, so a worker can do the painting.
 */
import type { Bark, Rgb } from "./bark";
import { clamp01, lerp, rng, smoothstep } from "./maths";
import { type Blade, type Frond, type Scales, type Species, SPECIES, type Tuft } from "./species";

const TAU = Math.PI * 2;

/* ---------- Drawing on data textures ---------- */

const hex = (h: string): Rgb => [parseInt(h.slice(1, 3), 16), parseInt(h.slice(3, 5), 16), parseInt(h.slice(5, 7), 16)];
export const blend = (a: Rgb, b: Rgb, t: number): Rgb => [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)];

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

/** A picture at one size: red, green, blue and alpha. */
export interface Mip {
  data: Uint8Array;
  width: number;
  height: number;
}
/**
 * The canvas at every size down to one pixel. Each keeps the share of the picture that passes the alpha test, so distant
 * trees keep their leaves. `skip` leaves out so many of the largest.
 */
function* cutout(canvas: Canvas, soft: boolean, skip: number): Generator<void, Mip[]> {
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
  const mipmaps: Mip[] = [];
  for (let n = 0; ; n++) {
    if (n >= skip) {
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
    }
    if (s === 1) return mipmaps;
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
}

/* ---------- Leaves ---------- */

const ATLAS = 1024;
/** Four different sprays, one in each quarter of the sheet, growing up from the middle of its lower edge. */
function* leafSheet(species: Species, fine: boolean): Generator<void, { spray?: Mip[]; clump: Mip[] }> {
  const canvas = new Canvas(ATLAS);
  const tile = ATLAS / 2;
  const r = rng(species.length * 7919 + species.charCodeAt(0));
  for (let n = 0; n < 4; n++) {
    const ox = (n % 2) * tile;
    const oy = Math.floor(n / 2) * tile;
    const clip: [number, number, number, number] = [ox + 3, oy + 3, ox + tile - 4, oy + tile - 4];
    const { leaf, moss, spray } = SPECIES[species];
    if (moss && n === 3) mossBeard(canvas, ox, oy, tile, clip, r);
    else if (leaf.kind === "tuft") needleTuft(canvas, leaf, tile / spray, ox, oy, tile, clip, r, n);
    else if (leaf.kind === "cord") cedarSpray(canvas, leaf, ox, oy, tile, clip, r);
    else if (leaf.kind === "frond") frond(canvas, leaf, tile / spray, ox, oy, tile, clip, r, n);
    else broadSpray(canvas, leaf, ox, oy, tile, clip, r);
    yield;
  }
  // From a distance one card stands for many sprays, and shows them at their own size.
  const { habit, moss, conifer } = SPECIES[species];
  const far = new Canvas(ATLAS);
  for (let n = 0; n < 4; n++) {
    const ox = (n % 2) * tile;
    const oy = Math.floor(n / 2) * tile;
    const clip: [number, number, number, number] = [ox + 3, oy + 3, ox + tile - 4, oy + tile - 4];
    if (moss && n === 3) {
      for (let i = 0; i < 6; i++) stamp(canvas, 3, far, ox + tile * lerp(0.2, 0.8, i / 5), oy + 3 + tile * 0.12 * r(), 0, lerp(0.4, 0.8, r()), lerp(0.8, 1.05, r()), clip);
      continue;
    }
    if (habit.kind === "tier") {
      yield* bough(canvas, far, ox, oy, tile, clip, r);
      continue;
    }
    const count = 13;
    for (let i = 0; i < count; i++) {
      const a = i * 2.4 + r() * 0.8;
      const q = 0.31 * Math.sqrt(1 - i / count);
      const scale = lerp(0.36, 0.5, r());
      const turn = a + (r() - 0.5) * 1.6;
      const [x, y] = [ox + tile * (0.5 + Math.sin(a) * q), oy + tile * (0.5 + Math.cos(a) * q)];
      stamp(canvas, Math.floor(r() * (moss ? 3 : 4)), far, x - (Math.sin(turn) * tile * scale) / 2, y - (Math.cos(turn) * tile * scale) / 2, turn, scale, lerp(0.86, 1.2, i / count) * lerp(0.94, 1.08, r()), clip);
      yield;
    }
  }
  return { ...(fine ? { spray: yield* cutout(canvas, conifer, 0) } : {}), clump: yield* cutout(far, conifer, fine ? 0 : 1) };
}

/** Broad leaves on a twig: simple or compound, by turns or in pairs. */
function broadSpray(canvas: Canvas, b: Blade, ox: number, oy: number, tile: number, clip: [number, number, number, number], r: () => number) {
  const { long, tone, count } = b;
  const [deep, fresh, under] = tone.map(hex) as [Rgb, Rgb, Rgb];
  const twig: Rgb = hex(b.twig);
  const shoots = b.shoots ?? 3;
  // The twig, with side shoots, more of them for small-leaved kinds.
  const stems: { x: number; y: number; a: number; len: number; w: number }[] = [];
  stems.push({ x: ox + tile * 0.5, y: oy + tile * 0.02, a: (r() - 0.5) * 0.25, len: tile * 0.74, w: tile * 0.012 });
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
    if (b.opposite) {
      // A pair at each joint and one leaf at the end, or a pair with it.
      const pairs = Math.max(1, Math.round(m / 2));
      for (let i = 0; i < pairs; i++) {
        const t = lerp(s === stems[0] ? 0.24 : 0.4, 1, pairs === 1 ? 1 : i / (pairs - 1));
        const wide = lerp(1.15, 0.6, t) * lerp(0.85, 1.15, r());
        for (const side of i === pairs - 1 ? [-1, 0, 1] : [-1, 1])
          leaves.push({ x: s.x + Math.sin(s.a) * s.len * t, y: s.y + Math.cos(s.a) * s.len * t, a: s.a + side * wide + (r() - 0.5) * 0.3, s: tile * long * lerp(0.72, 1.12, r()) });
      }
      continue;
    }
    for (let i = 0; i < m; i++) {
      const t = i === m - 1 ? 1 : lerp(s === stems[0] ? 0.2 : 0.25, 0.97, (i + 0.5 * r()) / (m - 1));
      const side = (i + (s === stems[0] ? 0 : 1)) % 2 ? 1 : -1;
      const a = s.a + (i === m - 1 ? (r() - 0.5) * 0.5 : side * lerp(0.55, 1.35, r()));
      leaves.push({ x: s.x + Math.sin(s.a) * s.len * t, y: s.y + Math.cos(s.a) * s.len * t, a, s: tile * long * lerp(0.72, 1.12, r()) });
    }
  }
  leaves.sort(() => r() - 0.5);
  // Gumballs: spiny fruit, 3 cm across, hung on long stalks.
  if (b.gumballs)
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
    const lit = lerp(0.72, 1.12, r()) * lerp(0.82, 1.06, i / leaves.length);
    const base = back ? under : blend(deep, fresh, r() ** 2 * 0.75);
    if (!b.compound) return blade(canvas, b, leaf, wide, lit, base, clip);
    const [c, n] = [Math.cos(leaf.a), Math.sin(leaf.a)];
    const at = (x: number, y: number): [number, number] => [leaf.x + (x * wide * c + y * n) * leaf.s, leaf.y + (-x * wide * n + y * c) * leaf.s];
    const stalk = hex(b.stalk ?? b.twig);
    for (const [x0, y0, x1, y1] of b.compound.stalks) canvas.stroke(...at(x0, y0), ...at(x1, y1), 2.2, 1.3, stalk, clip, 0.3);
    for (const q of b.compound.leaflets) {
      const [x, y] = at(q.x, q.y);
      blade(canvas, b, { x, y, a: leaf.a + q.a * lerp(0.88, 1.12, r()), s: leaf.s * q.s * lerp(0.9, 1.08, r()) }, wide * lerp(0.86, 1, r()), lit * lerp(0.9, 1.1, r()), base, clip);
    }
  });
  if (b.bloom && r() < b.bloom.share * 4) {
    // A head of cup-shaped flowers at the shoot's end, edged with yellow.
    const s = stems[0]!;
    const [x, y] = [s.x + Math.sin(s.a) * s.len, s.y + Math.cos(s.a) * s.len];
    const [red, gold] = b.bloom.tones.map(hex) as [Rgb, Rgb];
    for (let k = 0; k < 15; k++) {
      const a = k * 2.4;
      const q = tile * 0.018 * Math.sqrt(k + 0.5);
      const [X, Y] = [x + Math.sin(a) * q, y + Math.cos(a) * q];
      const lum = lerp(0.8, 1.15, r());
      const cup: Rgb = [red[0] * lum, red[1] * lum, red[2] * lum];
      canvas.stroke(X, Y, X + Math.sin(a) * tile * 0.05, Y + Math.cos(a) * tile * 0.05, tile * 0.018, tile * 0.046, cup, clip, 0.35);
      canvas.stroke(X + Math.sin(a) * tile * 0.058, Y + Math.cos(a) * tile * 0.058, X + Math.sin(a) * tile * 0.062, Y + Math.cos(a) * tile * 0.062, tile * 0.044, tile * 0.03, blend(cup, gold, 0.8), clip);
    }
  }
}
/** One blade with its veins, `wide` of its full width across as it is seen. */
function blade(canvas: Canvas, b: Blade, leaf: { x: number; y: number; a: number; s: number }, wide: number, lit: number, base: Rgb, clip: [number, number, number, number]) {
  const [c, n] = [Math.cos(leaf.a), Math.sin(leaf.a)];
  const vein = blend(base, [214, 220, 150], b.vein);
  const { palm } = b;
  // The stalk of a simple leaf is part of its outline, and may have a colour of its own.
  const stalk = palm && b.stalk ? hex(b.stalk) : undefined;
  canvas.fill(
    b.outline,
    ([x, y]) => [leaf.x + (x * wide * c + y * n) * leaf.s, leaf.y + (-x * wide * n + y * c) * leaf.s],
    (x, y) => {
      if (stalk && y < palm!.from && Math.abs(x) < 0.016) return [stalk[0] * lit, stalk[1] * lit, stalk[2] * lit];
      const ax = Math.abs(x);
      // Midrib and side veins: from the leaf's base for palmate leaves, along the midrib for the rest.
      let v = smoothstep(0.013, 0.004, ax);
      if (palm && y > palm.from - 0.03) {
        const a = Math.atan2(ax, y - palm.from);
        for (const k of palm.at) v = Math.max(v, smoothstep(0.045, 0.012, Math.abs(a - k)) * 0.8);
      } else if (b.ribs) {
        const f = (y - ax * 0.75) * b.ribs;
        v = Math.max(v, smoothstep(0.13, 0.03, Math.abs(f - Math.round(f))) * smoothstep(0.34, 0.05, ax) * 0.55);
      }
      // Each half of the blade tips its own way, and the blade cups toward its edge.
      const tone = lit * (x > 0 ? 1.07 : 0.93) * (1 - ax * 0.22);
      const p = blend(base, vein, v);
      return [p[0] * tone, p[1] * tone, p[2] * tone];
    },
    clip,
  );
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

/** A pine's shoot: three quarters show it from the side, brushed with needles in bundles; the last looks down its tip. `px` is pixels to a metre. */
function needleTuft(canvas: Canvas, t: Tuft, px: number, ox: number, oy: number, tile: number, clip: [number, number, number, number], r: () => number, n: number) {
  const tones = t.tones.map(hex);
  const old = hex(t.old);
  const twig = hex(t.twig);
  const half = (t.per - 1) / 2;
  const fascicle = (x: number, y: number, a: number, len: number, lit: number) => {
    const c = r() < 0.05 ? old : tones[Math.floor(r() * 4)]!;
    for (let k = -half; k <= half; k++) {
      const spread = a + k * lerp(0.02, 0.07, r());
      const l = len * lerp(0.92, 1.05, r());
      const mid = spread + (r() - 0.5) * 0.08;
      const [mx, my] = [x + Math.sin(mid) * l * 0.5, y + Math.cos(mid) * l * 0.5];
      const end = spread + (r() - 0.5) * 0.22;
      const lum = lit * lerp(0.86, 1.14, r());
      const col: Rgb = [c[0] * lum, c[1] * lum, c[2] * lum];
      canvas.stroke(x, y, mx, my, t.wide, t.wide, col, clip, 0.2);
      canvas.stroke(mx, my, mx + Math.sin(end) * l * 0.5, my + Math.cos(end) * l * 0.5, t.wide, t.wide * (1.1 / 1.9), col, clip, 0.2);
    }
  };
  const [short, long] = t.long;
  if (n === 3) {
    const [cx, cy] = [ox + tile / 2, oy + tile / 2];
    for (let i = 0; i < t.count[1]; i++) fascicle(cx + (r() - 0.5) * 8, cy + (r() - 0.5) * 8, r() * TAU, px * lerp(short * (0.13 / 0.145), long * (0.195 / 0.2), r()), lerp(0.6, 1.1, i / t.count[1]));
    canvas.stroke(cx - 2, cy, cx + 2, cy, 9, 9, hex(t.bud), clip);
    return;
  }
  // A shoot: needles stand out low on it and lie forward at its end.
  const x0 = ox + tile / 2;
  const y0 = oy + 6;
  const lean = (r() - 0.5) * 0.16;
  const reach = tile * 0.5;
  const count = t.count[0];
  for (let i = 0; i < count; i++) {
    if (i === Math.floor(count * 0.42)) canvas.stroke(x0, y0, x0 + lean * reach, y0 + reach, 7, 5, twig, clip, 0.45);
    const at = Math.sqrt(r());
    const side = r() < 0.5 ? -1 : 1;
    const a = lean + side * lerp(1.45, 0.75, at ** 1.6) * r() ** 0.8;
    fascicle(x0 + lean * reach * at, y0 + reach * at, a, px * lerp(short, long, r()), lerp(0.62, 1.12, i / count));
  }
}

/** Hemlock, spruce or fir: a shoot that forks into flat side twigs, set with short needles. The last quarter shows its pale underside. */
function frond(canvas: Canvas, f: Frond, px: number, ox: number, oy: number, tile: number, clip: [number, number, number, number], r: () => number, n: number) {
  const tones = f.tones.map(hex);
  const [fresh, under, wood] = [hex(f.fresh), hex(f.under), hex(f.twig)];
  const below = n === 3;
  const shoot = (x: number, y: number, a: number, len: number, wide: number, lit: number) => {
    // A shoot curves a little, and every needle takes its angle from where it stands.
    const curl = (r() - 0.5) * 0.35;
    const steps = Math.max(3, Math.round(len / 2.6));
    const path: [number, number, number][] = [];
    let [px_, py_] = [x, y];
    for (let i = 0; i <= steps; i++) {
      const b = a + curl * (i / steps);
      path.push([px_, py_, b]);
      px_ += (Math.sin(b) * len) / steps;
      py_ += (Math.cos(b) * len) / steps;
    }
    const twig = () => {
      for (let i = 0; i < steps; i += 3) {
        const [p, q] = [path[i]!, path[Math.min(steps, i + 3)]!];
        canvas.stroke(p[0], p[1], q[0], q[1], wide * (1 - (0.6 * i) / steps), wide * (1 - (0.6 * (i + 3)) / steps), wood, clip, 0.4);
      }
    };
    if (below) twig();
    const each = f.flat ? 1 : 2;
    for (let i = 0; i <= steps; i++) {
      const [qx, qy, b] = path[i]!;
      const t = i / steps;
      for (let k = 0; k < each; k++)
        for (const side of [-1, 1]) {
          if (r() < 0.08) continue;
          const l = px * lerp(f.long[0], f.long[1], r()) * (1 - 0.4 * t ** 4);
          const turn = b + side * lerp(f.splay[0], f.splay[1], r()) * (1 - 0.45 * t ** 3) * (k ? 0.45 : 1);
          const c = below ? blend(under, tones[1]!, r() * 0.45) : blend(tones[Math.floor(r() * 4)]!, fresh, smoothstep(0.62, 1, t) * lerp(0.3, 0.9, r()));
          const lum = lit * lerp(0.78, 1.18, r());
          canvas.stroke(qx, qy, qx + Math.sin(turn) * l, qy + Math.cos(turn) * l, 2.3, 1.5, [c[0] * lum, c[1] * lum, c[2] * lum], clip, 0.25);
        }
    }
    if (!below) {
      if (!f.flat) twig();
      // Short needles lie along the top of the shoot and all but hide its wood.
      else for (let i = 0; i <= steps; i += 2) {
        const [qx, qy, b] = path[i]!;
        const l = px * f.long[0] * 0.8;
        const c = tones[Math.floor(r() * 4)]!;
        const lum = lit * lerp(0.95, 1.25, r());
        const turn = b + (r() - 0.5) * 0.8;
        canvas.stroke(qx, qy, qx + Math.sin(turn) * l, qy + Math.cos(turn) * l, 2.2, 1.4, [c[0] * lum, c[1] * lum, c[2] * lum], clip);
      }
    }
    return path;
  };
  // Side twigs first, from the foot up, then the shoot over them.
  const long = tile * 0.93;
  const lean = (r() - 0.5) * 0.12;
  const x0 = ox + tile / 2;
  const y0 = oy + 5;
  const at = (t: number): [number, number] => [x0 + Math.sin(lean) * long * t, y0 + Math.cos(lean) * long * t];
  for (let k = 0; k < f.twigs * 2; k++) {
    const t = lerp(0.04, 0.9, (k + r() * 0.6) / (f.twigs * 2));
    const side = k % 2 ? 1 : -1;
    const len = tile * f.reach * lerp(0.55, 1.15, r()) * (1 - t) ** 0.72 * smoothstep(-0.12, 0.2, t) + px * f.long[1];
    const [x, y] = at(t);
    const a = lean + side * lerp(0.72, 1.05, r());
    const lit = lerp(0.72, 1.04, r());
    for (let j = 0; j < f.forks; j++) {
      const q = lerp(0.18, 0.85, (j + r() * 0.5) / f.forks);
      shoot(x + Math.sin(a) * len * q, y + Math.cos(a) * len * q, a + (j % 2 ? 1 : -1) * lerp(0.55, 0.9, r()), len * 0.5 * (1 - q) + px * f.long[0], 1.8, lit * 0.92);
    }
    const path = shoot(x, y, a, len, 2.6, lit);
    if (f.cone && r() < 0.13) {
      const [cx, cy] = path.at(-1)!;
      const c = hex(f.cone);
      for (let j = 0; j < 5; j++) canvas.stroke(cx, cy + j * 3.4, cx + 0.5, cy + j * 3.4, px * lerp(0.013, 0.006, j / 5), px * lerp(0.013, 0.006, j / 5), [c[0] * lerp(0.7, 1.15, r()), c[1] * lerp(0.7, 1.15, r()), c[2] * lerp(0.7, 1.15, r())], clip, 0.6);
    }
  }
  shoot(x0, y0, lean, long, 4.4, 1.05);
}
/** The end of a hemlock's or a spruce's limb from far off: its shoots in a fan either side, drawn small from the sprays already painted. */
function* bough(from: Canvas, to: Canvas, ox: number, oy: number, tile: number, clip: [number, number, number, number], r: () => number): Generator<void> {
  const count = 17;
  for (let i = 0; i < count; i++) {
    // From the foot to the tip, so that each shoot overlaps the ones behind it.
    const t = i / (count - 1);
    const side = i === count - 1 ? 0 : i % 2 ? 1 : -1;
    const scale = lerp(0.56, 0.4, t) * lerp(0.9, 1.1, r());
    stamp(from, Math.floor(r() * (r() < 0.25 ? 4 : 3)), to, ox + tile * (0.5 + side * 0.03), oy + tile * lerp(0.02, 0.6, t), side * lerp(1.15, 0.45, t) * lerp(0.85, 1.1, r()), scale, lerp(0.84, 1.14, t) * lerp(0.92, 1.08, r()), clip);
    yield;
  }
}

/** Junipers and western redcedar: cords of scale leaves, forking again and again into a dense, blunt plume. */
function cedarSpray(canvas: Canvas, scales: Scales, ox: number, oy: number, tile: number, clip: [number, number, number, number], r: () => number) {
  const tones = scales.tones.map(hex);
  const twig = hex(scales.twig);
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
  // Berry-like cones, pale with bloom.
  const [pale, ripe] = (scales.berry ?? []).map(hex);
  if (pale && ripe) for (let i = 0; i < 9; i++) {
    const s = segs[Math.floor(r() * segs.length)]!;
    canvas.stroke(s.X, s.Y, s.X + 1, s.Y + 1, 8, 8, blend(pale, ripe, r()), clip, 0.5);
  }
}

/** Colour and relief of the bark, one repeat of it, and its average colour, 0 to 1. */
export interface BarkMaps {
  size: number;
  colour: Uint8Array;
  normal: Uint8Array;
  mean: Rgb;
}
function* barkMaps(species: Species, fine: boolean): Generator<void, BarkMaps> {
  const S = fine ? 512 : 256;
  const b = SPECIES[species].bark();
  const h = new Float32Array(S * S);
  const colour = new Uint8Array(S * S * 4);
  const normal = new Uint8Array(S * S * 4);
  const [low, mid, high, accent] = b.tone.map(hex) as [Rgb, Rgb, Rgb, Rgb];
  const mean: Rgb = [0, 0, 0];
  // Relief is per pixel of the full size.
  const depth = (b.depth * S) / 512;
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
      const dx = (h[y * S + ((x + 1) % S)]! - h[y * S + ((x + S - 1) % S)]!) * depth;
      const dy = (h[((y + 1) % S) * S + x]! - h[((y + S - 1) % S) * S + x]!) * depth;
      const l = Math.hypot(dx, dy, 1);
      normal.set([(-dx / l) * 127 + 128, (-dy / l) * 127 + 128, (1 / l) * 127 + 128, 255], (y * S + x) * 4);
    }
  }
  return { size: S, colour, normal, mean: mean.map((v) => v / 255) as Rgb };
}

/** What a species looks like, painted: the bark, whole clumps of leaves for trees a way off, and single sprays for near ones. */
export interface Painted {
  bark: BarkMaps;
  clump: Mip[];
  spray?: Mip[];
}
/** `fine` is for trees within a few tens of metres. The rest get by on half the size, and no single sprays. */
export function* painting(species: Species, fine: boolean): Generator<void, Painted> {
  return { bark: yield* barkMaps(species, fine), ...(yield* leafSheet(species, fine)) };
}
