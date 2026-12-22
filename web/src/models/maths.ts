/** Seeded randomness, noise and blends. No three.js in here, so that workers can load it. */

/** mulberry32: repeatable from its seed. */
export function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export const fade = (t: number) => t * t * t * (t * (t * 6 - 15) + 10);
export const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
export const clamp01 = (v: number) => (v < 0 ? 0 : v > 1 ? 1 : v);
export const smoothstep = (a: number, b: number, v: number) => {
  const t = clamp01((v - a) / (b - a));
  return t * t * (3 - 2 * t);
};

/** Improved Perlin noise in 3D, seeded. Output roughly in [-1, 1]. */
export class Noise3 {
  private readonly p = new Uint8Array(512);
  constructor(seed = 1) {
    const r = rng(seed);
    const q = new Uint8Array(256);
    for (let i = 0; i < 256; i++) q[i] = i;
    for (let i = 255; i > 0; i--) {
      const j = Math.floor(r() * (i + 1));
      const t = q[i]!;
      q[i] = q[j]!;
      q[j] = t;
    }
    for (let i = 0; i < 512; i++) this.p[i] = q[i & 255]!;
  }
  private static grad(h: number, x: number, y: number, z: number) {
    const k = h & 15;
    const u = k < 8 ? x : y;
    const v = k < 4 ? y : k === 12 || k === 14 ? x : z;
    return ((k & 1) === 0 ? u : -u) + ((k & 2) === 0 ? v : -v);
  }
  noise(x: number, y: number, z: number) {
    const P = this.p;
    const X = Math.floor(x) & 255;
    const Y = Math.floor(y) & 255;
    const Z = Math.floor(z) & 255;
    x -= Math.floor(x);
    y -= Math.floor(y);
    z -= Math.floor(z);
    const u = fade(x);
    const v = fade(y);
    const w = fade(z);
    const A = P[X]! + Y;
    const AA = P[A]! + Z;
    const AB = P[A + 1]! + Z;
    const B = P[X + 1]! + Y;
    const BA = P[B]! + Z;
    const BB = P[B + 1]! + Z;
    const g = Noise3.grad;
    return lerp(
      lerp(lerp(g(P[AA]!, x, y, z), g(P[BA]!, x - 1, y, z), u), lerp(g(P[AB]!, x, y - 1, z), g(P[BB]!, x - 1, y - 1, z), u), v),
      lerp(
        lerp(g(P[AA + 1]!, x, y, z - 1), g(P[BA + 1]!, x - 1, y, z - 1), u),
        lerp(g(P[AB + 1]!, x, y - 1, z - 1), g(P[BB + 1]!, x - 1, y - 1, z - 1), u),
        v,
      ),
      w,
    );
  }
  fbm(x: number, y: number, z: number, octaves = 4, gain = 0.5) {
    let a = 1;
    let f = 1;
    let s = 0;
    let n = 0;
    for (let i = 0; i < octaves; i++) {
      s += a * this.noise(x * f, y * f, z * f);
      n += a;
      a *= gain;
      f *= 2.03;
    }
    return s / n;
  }
}
