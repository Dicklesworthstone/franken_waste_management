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

/**
 * Points on a plane, kept by square of `side`, so that the nearest of them to a place is found among those in the
 * squares around it rather than among all of them.
 */
export function nearby(points: readonly (readonly [number, number])[], side = 16) {
  const key = (i: number, j: number) => (i + 1048576) * 2097152 + j + 1048576;
  const squares = new Map<number, (readonly [number, number])[]>();
  for (const p of points) {
    const k = key(Math.floor(p[0] / side), Math.floor(p[1] / side));
    const some = squares.get(k);
    if (some) some.push(p);
    else squares.set(k, [p]);
  }
  return {
    /**
     * The square of the distance to the nearest point that could be within `reach` of (x, z), or Infinity where none
     * is near. Any point closer than `reach` is found, and its square is computed as `(a - x) ** 2 + (b - z) ** 2`, to
     * the bit, so comparing the answer with `reach ** 2` decides just as looking at every point would.
     */
    nearest(x: number, z: number, reach: number) {
      let least = Infinity;
      // A metre more on each side, so that rounding at a square's edge never leaves a point out.
      const [i0, i1] = [Math.floor((x - reach - 1) / side), Math.floor((x + reach + 1) / side)];
      const [j0, j1] = [Math.floor((z - reach - 1) / side), Math.floor((z + reach + 1) / side)];
      for (let i = i0; i <= i1; i++)
        for (let j = j0; j <= j1; j++) {
          const some = squares.get(key(i, j));
          if (some) for (const [a, b] of some) least = Math.min(least, (a - x) ** 2 + (b - z) ** 2);
        }
      return least;
    },
  };
}

/**
 * A mesh's smooth normals, as three.js's computeVertexNormals makes them for an indexed mesh, to the bit: each
 * triangle's (C - B) x (A - B) added to its three corners in the index's order, each sum rounded to 32 bits as it is
 * stored, and each corner's then scaled to length 1. It works on the bare arrays, without three's vectors and
 * accessors, which took most of the time.
 */
export function smoothNormals(position: Float32Array, index: Uint32Array | Uint16Array, normal: Float32Array) {
  normal.fill(0);
  for (let i = 0; i < index.length; i += 3) {
    const a = index[i]! * 3;
    const b = index[i + 1]! * 3;
    const c = index[i + 2]! * 3;
    const bx = position[b]!;
    const by = position[b + 1]!;
    const bz = position[b + 2]!;
    const cbx = position[c]! - bx;
    const cby = position[c + 1]! - by;
    const cbz = position[c + 2]! - bz;
    const abx = position[a]! - bx;
    const aby = position[a + 1]! - by;
    const abz = position[a + 2]! - bz;
    const x = cby * abz - cbz * aby;
    const y = cbz * abx - cbx * abz;
    const z = cbx * aby - cby * abx;
    // All three corners are read before any is written, as three does.
    const ax = normal[a]! + x;
    const ay = normal[a + 1]! + y;
    const az = normal[a + 2]! + z;
    const bxs = normal[b]! + x;
    const bys = normal[b + 1]! + y;
    const bzs = normal[b + 2]! + z;
    const cx = normal[c]! + x;
    const cy = normal[c + 1]! + y;
    const cz = normal[c + 2]! + z;
    normal[a] = ax;
    normal[a + 1] = ay;
    normal[a + 2] = az;
    normal[b] = bxs;
    normal[b + 1] = bys;
    normal[b + 2] = bzs;
    normal[c] = cx;
    normal[c + 1] = cy;
    normal[c + 2] = cz;
  }
  for (let i = 0; i < normal.length; i += 3) {
    const [x, y, z] = [normal[i]!, normal[i + 1]!, normal[i + 2]!];
    const s = 1 / (Math.sqrt(x * x + y * y + z * z) || 1);
    normal[i] = x * s;
    normal[i + 1] = y * s;
    normal[i + 2] = z * s;
  }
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
