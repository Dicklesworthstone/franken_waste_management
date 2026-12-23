/**
 * A block cut out of a working face, whose top is the ground a compactor's engine works on: one vertex for each of its
 * columns of waste, at the height and the density the engine gives it. The block can be cut along the outside of a
 * wheel track, so that the layer is seen from the side as the drums squeeze it. What lies under the layer was packed
 * and covered on earlier days.
 *
 * Metres. The engine's x runs forward, y to the left and z up; drawn, those are z, x and y.
 */
import * as THREE from "three";
import { rng, smoothstep, v3 } from "./kit";
import { cutMaterial, makeLitter, wasteMaterial } from "./waste";

export interface Columns {
  nx: number;
  ny: number;
  cell: number;
  x0: number;
  y0: number;
}

/** Loose from the truck, and as tight as a heavy machine leaves fresh waste, kg/m³. */
export const LOOSE = 237;
export const TIGHT = 950;
const STOPS = ["#2f1d17", "#8c4a1c", "#e0912a", "#ffe07a"];
/** The color a density is shown in, on the block and in the figures beside it. */
export function heat(density: number, into = new THREE.Color()): THREE.Color {
  const t = Math.min(0.9999, Math.max(0, (density - LOOSE) / (TIGHT - LOOSE))) * (STOPS.length - 1);
  return into.set(STOPS[Math.floor(t)]!).lerp(new THREE.Color(STOPS[Math.floor(t) + 1]!), t % 1);
}
const HEAT_GLSL = (() => {
  const c = STOPS.map((s) => {
    const { r, g, b } = new THREE.Color(s);
    return `vec3(${[r, g, b].map((v) => v.toFixed(5)).join(", ")})`;
  });
  return `uniform float uHeat;
vec3 heatOf(float density) {
  float t = clamp((density - ${LOOSE.toFixed(1)}) / ${(TIGHT - LOOSE).toFixed(1)}, 0.0, 1.0) * 3.0;
  return t < 1.0 ? mix(${c[0]}, ${c[1]}, t) : t < 2.0 ? mix(${c[1]}, ${c[2]}, t - 1.0) : mix(${c[2]}, ${c[3]}, t - 2.0);
}`;
})();

/** One side of the block: the columns along it, in the order of its own x. */
interface Side {
  group: THREE.Group;
  ids: Uint32Array;
  along: Float32Array;
  /** The top of what was there before the layer being worked. */
  base: Float32Array;
  live: Band;
}
interface Band {
  geometry: THREE.BufferGeometry;
  position: THREE.BufferAttribute;
  density: THREE.BufferAttribute;
}
const ROWS = 6;

export interface LiftBlock {
  group: THREE.Group;
  /** Shows densities as colors, 0 to 1. */
  heat: THREE.IUniform<number>;
  /** Starts a job on a face rising by `grade` along z: `heights` and `densities` are the engine's, straight after laying. */
  begin(grade: number, heights: Float32Array, densities: Float32Array): void;
  /** The engine has laid the next lift on what was here. */
  raise(heights: Float32Array, densities: Float32Array): void;
  /** Follows the engine. Only what moved is sent to the GPU. */
  follow(heights: Float32Array, densities: Float32Array): void;
  /** Height of the surface under a point, metres. */
  at(x: number, z: number): number;
  dispose(): void;
}

/** `from` and `to` are where the block is cut, in the engine's y. `deep` is how much older waste shows under it. */
export function makeLiftBlock(c: Columns, o: { from?: number; to?: number; deep?: number; litter?: number; seed?: number }): LiftBlock {
  const { nx, cell } = c;
  const row = (y: number) => (y - c.y0) / cell - 0.5;
  const j0 = Math.max(0, Math.ceil(row(o.from ?? -Infinity)));
  const nj = Math.min(c.ny - 1, Math.floor(row(o.to ?? Infinity))) - j0 + 1;
  const skip = j0 * nx;
  const count = nx * nj;
  const deep = o.deep ?? 2.7;
  const zOf = (i: number) => c.x0 + (i + 0.5) * cell;
  const xOf = (j: number) => c.y0 + (j0 + j + 0.5) * cell;
  const group = new THREE.Group();
  group.name = "lift";
  const uHeat: THREE.IUniform<number> = { value: 0 };

  /* ---------- The top ---------- */
  const position = new THREE.BufferAttribute(new Float32Array(count * 3), 3);
  const normal = new THREE.BufferAttribute(new Float32Array(count * 3), 3);
  const density = new THREE.BufferAttribute(new Float32Array(count), 1);
  const [pos, nrm, den] = [position.array, normal.array, density.array] as [Float32Array, Float32Array, Float32Array];
  for (const a of [position, normal, density]) a.setUsage(THREE.DynamicDrawUsage);
  for (let j = 0; j < nj; j++)
    for (let i = 0; i < nx; i++) {
      pos[(j * nx + i) * 3] = xOf(j);
      pos[(j * nx + i) * 3 + 2] = zOf(i);
    }
  const index: number[] = [];
  for (let j = 0; j < nj - 1; j++)
    for (let i = 0; i < nx - 1; i++) {
      const k = j * nx + i;
      index.push(k, k + 1, k + nx, k + 1, k + nx + 1, k + nx);
    }
  const top = new THREE.BufferGeometry();
  top.setAttribute("position", position);
  top.setAttribute("normal", normal);
  top.setAttribute("density", density);
  top.setIndex(index);
  top.boundingSphere = new THREE.Sphere(v3((xOf(0) + xOf(nj - 1)) / 2, 0, 0), 40);
  const surface = new THREE.Mesh(
    top,
    wasteMaterial({ declare: HEAT_GLSL, uniforms: { uHeat }, shade: "diffuseColor.rgb = mix(diffuseColor.rgb, heatOf(vDensity) * (0.62 + 1.7 * dot(wC.rgb, vec3(0.333))), uHeat * 0.92);" }),
  );
  surface.receiveShadow = surface.castShadow = true;
  group.add(surface);
  /** Slopes of a patch of columns, from their neighbors' heights. */
  const lean = (i0: number, i1: number, a: number, b: number) => {
    for (let j = a; j <= b; j++)
      for (let i = i0; i <= i1; i++) {
        const k = j * nx + i;
        const [l, r] = [Math.max(0, j - 1), Math.min(nj - 1, j + 1)];
        const [d, u] = [Math.max(0, i - 1), Math.min(nx - 1, i + 1)];
        const sx = (pos[(r * nx + i) * 3 + 1]! - pos[(l * nx + i) * 3 + 1]!) / ((r - l) * cell);
        const sz = (pos[(j * nx + u) * 3 + 1]! - pos[(j * nx + d) * 3 + 1]!) / ((u - d) * cell);
        const m = 1 / Math.sqrt(sx * sx + sz * sz + 1);
        nrm[k * 3] = -sx * m;
        nrm[k * 3 + 1] = m;
        nrm[k * 3 + 2] = -sz * m;
      }
  };

  /* ---------- Its cut sides ---------- */
  const fresh = cutMaterial({
    declare: `varying float vDensity;\n${HEAT_GLSL}`,
    uniforms: { uHeat },
    vertexDeclare: "attribute float density; attribute float loose; varying float vDensity;",
    vertex: "vDensity = density;",
    // Waste is squeezed where it lies, so a point keeps the picture it had when it was loose.
    source: "vec3(transformed.x * 0.55, loose * 0.55, transformed.z)",
    shade: `float cTight = smoothstep(300.0, 800.0, vDensity);
cut = pow(cut, vec3(mix(0.82, 1.0, cTight))) * mix(vec3(1.15, 1.16, 1.2), vec3(0.84, 0.78, 0.7), cTight);
cut = mix(cut, heatOf(vDensity) * (0.62 + 1.7 * dot(cut, vec3(0.333))), uHeat * 0.92);
glow += heatOf(vDensity) * 0.1 * uHeat;`,
  });
  const older = cutMaterial({
    vertexDeclare: "attribute float under; varying float vUnder;",
    vertex: "vUnder = under;",
    declare: `varying float vUnder;\n${HEAT_GLSL}`,
    uniforms: { uHeat },
    // Rolled layers a foot thick, and each evening's soil over seven of them: six inches by rule (40 CFR 258.21), more or
    // less as the dozer left it. Each layer is a patchwork of loads, and none of it lies quite level once it has settled.
    shade: `float cPx = max(fwidth(at.y), 0.002);
float cSag = 0.20 * (wasteNoise(vec2(at.x * 0.11, 2.0)) - 0.5) + 0.07 * (wasteNoise(vec2(at.x * 0.43, 5.0)) - 0.5);
float cAt = vUnder + cSag * smoothstep(0.0, 0.5, vUnder);
float cDayN = floor(cAt / 2.3), cDay = cAt - cDayN * 2.3;
float cBlot = wasteNoise(at.xy * vec2(0.4, 1.6)) * 0.6 + wasteNoise(at.xy * vec2(1.9, 5.0)) * 0.4;
vec3 cDirt = mix(vec3(0.150, 0.100, 0.058), vec3(0.265, 0.190, 0.115), cBlot) * (0.82 + 0.36 * wasteNoise(at.xy * 11.0));
float cThick = 0.15 + 0.11 * (wasteNoise(vec2(at.x * 0.27, cDayN * 7.0 + 1.0)) - 0.45);
float cRag = 0.045 * (wasteNoise(at.xy * vec2(2.3, 7.0)) - 0.5) + 0.02 * (wasteNoise(at.xy * vec2(9.0, 19.0)) - 0.5);
float cSoil = 1.0 - smoothstep(cThick + cRag, cThick + cRag + max(cPx, 0.015), cDay);
// Waste the next lift's drums pushed down into it, and soil smeared over the top of the layer below.
cSoil *= 1.0 - 0.8 * smoothstep(0.62, 0.8, wasteNoise(at.xy * vec2(1.3, 3.0) + 9.0)) * smoothstep(cThick * 0.4, cThick, cDay);
float cLay = (cDay - cThick) / 0.31 + 0.55 * (wasteNoise(at.xy * vec2(0.35, 1.1) + 3.0) - 0.5) + 0.2 * (wasteNoise(at.xy * vec2(1.4, 3.5) + 8.0) - 0.5);
float cJoint = floor(cLay);
// A dozer spreads each load as a wedge pushed forward, so one load runs out over the last on a slant.
float cRun = (at.x + 3.5 * 0.31 * (cLay - cJoint) + 0.5 * (wasteNoise(vec2(at.y * 2.2, at.x * 0.6 + cJoint)) - 0.5)) / 2.6 + 3.0 * wasteHash(vec2(cJoint, cDayN + 5.0));
float cN = floor(cRun), cIn = cRun - cN;
vec2 cA = vec2(cN, cJoint + 31.0 * cDayN), cB = cA + vec2(cIn > 0.5 ? 1.0 : -1.0, 0.0);
vec3 cOf = mix(vec3(wasteHash(cA), wasteHash(cA + 41.0), wasteHash(cA + 83.0)), vec3(wasteHash(cB), wasteHash(cB + 41.0), wasteHash(cB + 83.0)),
  0.5 * smoothstep(0.075, 0.0, min(cIn, 1.0 - cIn)));
// Loads finer than a pixel show their average.
cOf = mix(cOf, vec3(0.5), smoothstep(0.08, 0.3, cPx));
cut *= mix(0.76, 1.16, cOf.x) * mix(vec3(1.06, 0.98, 0.88), vec3(0.95, 0.98, 1.02), cOf.y);
// Now and then a load is mostly soil, or wet and dark.
cut = mix(cut, cDirt * 1.2, 0.55 * smoothstep(0.88, 0.93, cOf.z));
cut *= 1.0 - 0.3 * smoothstep(0.08, 0.02, cOf.z);
// The top of each rolled layer is where the cleats left fines, broken where a load rode over it.
float cSeam = 1.0 - smoothstep(0.0, max(0.05, cPx * 1.5) / 0.31, fract(cLay));
cSeam *= smoothstep(0.3, 0.55, wasteNoise(at.xy * vec2(0.5, 1.4) + 21.0)) * (1.0 - cSoil);
cut = mix(cut, cDirt * 1.1, cSeam * 0.6);
cut = mix(cut, cDirt, cSoil);
cut *= 1.0 - 0.35 * uHeat;`,
  });
  const band = (into: THREE.Group, along: Float32Array, from: (i: number) => number, to: (i: number) => number, mat: THREE.Material): Band => {
    const n = along.length;
    const [p, q, d, l, u] = [new Float32Array(n * (ROWS + 1) * 3), new Float32Array(n * (ROWS + 1) * 3), new Float32Array(n * (ROWS + 1)), new Float32Array(n * (ROWS + 1)), new Float32Array(n * (ROWS + 1))];
    const ix: number[] = [];
    for (let i = 0; i < n; i++)
      for (let r = 0; r <= ROWS; r++) {
        const k = i * (ROWS + 1) + r;
        const y = from(i) + ((to(i) - from(i)) * r) / ROWS;
        p.set([along[i]!, y, 0], k * 3);
        q[k * 3 + 2] = 1;
        l[k] = y;
        u[k] = to(i) - y;
        d[k] = LOOSE;
        if (i < n - 1 && r < ROWS) ix.push(k, k + ROWS + 1, k + 1, k + 1, k + ROWS + 1, k + ROWS + 2);
      }
    const g = new THREE.BufferGeometry();
    const position = new THREE.BufferAttribute(p, 3).setUsage(THREE.DynamicDrawUsage);
    const dens = new THREE.BufferAttribute(d, 1).setUsage(THREE.DynamicDrawUsage);
    g.setAttribute("position", position);
    g.setAttribute("normal", new THREE.BufferAttribute(q, 3));
    g.setAttribute("age", new THREE.BufferAttribute(new Float32Array(d.length).fill(0.4), 1));
    g.setAttribute("density", dens);
    g.setAttribute("loose", new THREE.BufferAttribute(l, 1));
    g.setAttribute("under", new THREE.BufferAttribute(u, 1));
    g.setIndex(ix);
    g.boundingSphere = new THREE.Sphere(v3(), 60);
    const m = new THREE.Mesh(g, mat);
    m.receiveShadow = true;
    into.add(m);
    return { geometry: g, position, density: dens };
  };
  const range = (n: number, f: (i: number) => number) => Uint32Array.from({ length: n }, (_, i) => f(i));
  const sides = (
    [
      [-Math.PI / 2, xOf(0), 0, range(nx, (i) => i), Float32Array.from({ length: nx }, (_, i) => zOf(i))],
      [Math.PI / 2, xOf(nj - 1), 0, range(nx, (i) => (nj - 1) * nx + nx - 1 - i), Float32Array.from({ length: nx }, (_, i) => -zOf(nx - 1 - i))],
      [0, 0, zOf(nx - 1), range(nj, (j) => j * nx + nx - 1), Float32Array.from({ length: nj }, (_, j) => xOf(j))],
      [Math.PI, 0, zOf(0), range(nj, (j) => (nj - 1 - j) * nx), Float32Array.from({ length: nj }, (_, j) => -xOf(nj - 1 - j))],
    ] as [number, number, number, Uint32Array, Float32Array][]
  ).map(([turn, x, z, ids, along]) => {
    const g = new THREE.Group();
    g.rotation.y = turn;
    g.position.set(x, 0, z);
    group.add(g);
    return { group: g, ids, along, base: new Float32Array(ids.length) } as Side;
  });
  const y = (id: number) => pos[id * 3 + 1]!;
  const squeeze = (s: Side) => {
    const [p, d] = [s.live.position.array, s.live.density.array];
    s.ids.forEach((id, i) => {
      const [from, to] = [s.base[i]!, y(id)];
      for (let r = 0; r <= ROWS; r++) {
        const k = i * (ROWS + 1) + r;
        p[k * 3 + 1] = from + ((to - from) * r) / ROWS;
        d[k] = den[id]!;
      }
    });
    s.live.position.needsUpdate = s.live.density.needsUpdate = true;
  };

  /* ---------- What lies on it ---------- */
  const litter = makeLitter(o.litter ?? 420, o.seed ?? 5, { dirt: 0.22 });
  group.add(litter.group);
  const r = rng(o.seed ?? 5);
  const things = Array.from({ length: litter.count }, () => ({ i: 0, j: 0, yaw: 0, sunk: 0, y: NaN }));
  const scatter = () => {
    for (const t of things) Object.assign(t, { i: Math.floor(3 + r() * (nx - 6)), j: Math.floor(5 + r() * (nj - 10)), yaw: r() * Math.PI * 2, sunk: 0.1 + 0.25 * r(), y: NaN });
  };
  const up = v3();
  const settle = () => {
    let moved = false;
    things.forEach((t, n) => {
      const k = t.j * nx + t.i;
      if (Math.abs(pos[k * 3 + 1]! - t.y) < 0.002) return;
      moved = true;
      t.y = pos[k * 3 + 1]!;
      const tight = smoothstep(320, 720, den[k]!);
      litter.lay(n, { x: pos[k * 3]!, y: t.y, z: pos[k * 3 + 2]!, normal: up.set(nrm[k * 3]!, nrm[k * 3 + 1]!, nrm[k * 3 + 2]!), yaw: t.yaw, sink: t.sunk + (0.62 - t.sunk) * tight, crush: tight });
    });
    if (moved) litter.flush();
  };

  /** Takes in the engine's columns. Says whether any of them moved, and sends those that did. */
  const take = (h: Float32Array, d: Float32Array, all: boolean) => {
    let [i0, i1, a, b] = [nx, -1, nj, -1];
    for (let j = 0, k = 0; j < nj; j++)
      for (let i = 0; i < nx; i++, k++) {
        const v = h[skip + k]!;
        if (!all && Math.abs(v - pos[k * 3 + 1]!) < 1e-5) continue;
        pos[k * 3 + 1] = v;
        den[k] = d[skip + k]!;
        if (i < i0) i0 = i;
        if (i > i1) i1 = i;
        if (j < a) a = j;
        b = j;
      }
    if (b < 0) return false;
    [i0, i1, a, b] = [Math.max(0, i0 - 1), Math.min(nx - 1, i1 + 1), Math.max(0, a - 1), Math.min(nj - 1, b + 1)];
    lean(i0, i1, a, b);
    for (const at of [position, normal, density]) {
      at.clearUpdateRanges();
      if (!all) at.addUpdateRange(a * nx * at.itemSize, (b - a + 1) * nx * at.itemSize);
      at.needsUpdate = true;
    }
    return true;
  };
  const lay = () => {
    for (const s of sides) {
      s.live = band(s.group, s.along, (i) => s.base[i]!, (i) => y(s.ids[i]!), fresh);
      squeeze(s);
    }
    scatter();
    settle();
  };
  return {
    group,
    heat: uHeat,
    begin(grade, h, d) {
      for (const s of sides) {
        for (const m of [...s.group.children] as THREE.Mesh[]) m.geometry.dispose();
        s.group.clear();
      }
      take(h, d, true);
      const floor = -Math.abs(grade * zOf(nx - 1)) - deep;
      for (const s of sides) {
        s.ids.forEach((id, i) => (s.base[i] = grade * pos[id * 3 + 2]!));
        band(s.group, s.along, () => floor, (i) => s.base[i]!, older);
      }
      lay();
    },
    raise(h, d) {
      for (const s of sides) s.ids.forEach((id, i) => (s.base[i] = y(id)));
      take(h, d, true);
      lay();
    },
    follow(h, d) {
      if (!take(h, d, false)) return;
      for (const s of sides) squeeze(s);
      settle();
    },
    at(x, z) {
      const i = Math.min(nx - 1, Math.max(0, Math.round((z - c.x0) / cell - 0.5)));
      const j = Math.min(nj - 1, Math.max(0, Math.round((x - xOf(0)) / cell)));
      return pos[(j * nx + i) * 3 + 1]!;
    },
    dispose() {
      top.dispose();
      for (const s of sides) for (const m of s.group.children as THREE.Mesh[]) m.geometry.dispose();
      litter.dispose();
    },
  };
}

/* ---------- For src/studio.ts ---------- */

/** A lift with one track pressed into it by hand, to look at the surface and the cut. The site's ground comes from the engine. */
export function exhibit(option: string) {
  const c = { nx: 250, ny: 108, cell: 0.1, x0: -12.5, y0: -5.4 };
  const grade = Number(/grade=(-?[\d.]+)/.exec(option)?.[1] ?? 0.1);
  const lift = Number(/lift=([\d.]+)/.exec(option)?.[1] ?? 0.6);
  const block = makeLiftBlock(c, { from: -3.55, seed: 7, litter: 460 });
  const r = rng(3);
  const h = new Float32Array(c.nx * c.ny);
  const d = new Float32Array(h.length).fill(LOOSE);
  for (let j = 0; j < c.ny; j++)
    for (let i = 0; i < c.nx; i++) {
      const x = c.x0 + (i + 0.5) * c.cell;
      const end = Math.min(1, (12.5 - Math.abs(x)) / 4);
      h[j * c.nx + i] = grade * x + lift * (0.35 + 0.65 * end * end * (3 - 2 * end)) * (0.92 + 0.16 * r());
    }
  block.begin(grade, h, d);
  for (let j = 0; j < c.ny; j++)
    for (let i = 0; i < c.nx; i++) {
      const [x, y] = [c.x0 + (i + 0.5) * c.cell, c.y0 + (j + 0.5) * c.cell];
      const off = Math.min(Math.abs(y + 2.94), Math.abs(y + 0.06));
      if (off > 0.7 || x > 4) continue;
      const print = (i * 7 + Math.floor((y + 9) / 0.285) * 11) % 14 < 3 ? 0.12 : 0;
      const k = j * c.nx + i;
      const strain = 0.5 + print;
      h[k] = grade * x + (h[k]! - grade * x) * (1 - strain);
      d[k] = LOOSE / (1 - strain);
    }
  block.follow(h, d);
  block.heat.value = option.includes("heat") ? 1 : 0;
  return { object: block.group, reach: 14 };
}
