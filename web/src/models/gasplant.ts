/**
 * Landfill gas, from the well to the flame: an extraction well, the pipe that carries the gas, a blower skid and an
 * enclosed ground flare. None of it wears a maker's name.
 *
 * Sizes and where they come from:
 *  - Flare: 9 ft across and 40 ft tall, the size the Cimarron enclosed-flare chart gives for 2,225 scfm of half-methane
 *    gas, with that sheet's A-36 shell, 2 in ceramic blanket, air dampers, pilot, UV sensor and flame arrester. Five
 *    8 ft courses make the 40 ft.
 *  - Blower skid: 10 by 20 ft with a 30 hp multistage blower moving 2,000 scfm (PRM flare-skid sheet). At 3,550 rpm a
 *    20 in impeller runs at 94 m/s; four such stages lift landfill gas about 60 in of water, which is what 30 hp buys.
 *  - Well: a 36 in bore with a slotted casing, gravel to about 6 in over the slots and a bentonite plug above that
 *    (EPA LFG project handbook ch. 7; US patent 4,483,396 for the 3 ft bore; Bridgeton 2021 construction report for the
 *    gravel and 2 ft seal).
 *
 * Metres, y up. Every assembly stands on y = 0. Pipe ends that another assembly bolts to are given as `ports`.
 */
import * as THREE from "three";
import { atOnce } from "./slowly";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import {
  SITE, Noise3, bakeFree, bakingFree, bar, beam, box, clamp01, cyl, discard, grime, lamp, mats, node, noiseTexture, noising, paint, plate, prism, rail, rng, rockGeometry, rockMaterial,
  smoothstep, sphere, stats, tube, v3, type Wear,
} from "./kit";

const TAU = Math.PI * 2;
const DEG = Math.PI / 180;
const INCH = 0.0254;
const FOOT = 0.3048;
type V3 = THREE.Vector3;

/* ════════════════════════ Parts that pipework shares (leachate.ts uses them too) ════════════════════════ */

/** Whether the part being built is for a close view. Far copies leave out bolts and turn fewer facets. */
let fine = true;
/** Builds with or without close-up detail. */
export function detail<T>(close: boolean, build: () => T): T {
  const before = fine;
  fine = close;
  try {
    return build();
  } finally {
    fine = before;
  }
}
/**
 * detail() for a part built in steps (atOnce, slowly): close or not holds only while each of its steps runs, so that
 * whatever the page builds between them is built as it would be.
 */
export function* detailing<T>(close: boolean, steps: Generator<void, T>): Generator<void, T> {
  for (;;) {
    const before = fine;
    fine = close;
    let r: IteratorResult<void, T>;
    try {
      r = steps.next();
    } finally {
      fine = before;
    }
    if (r.done) return r.value;
    yield;
  }
}
export const isFine = () => fine;
const facets = (n: number) => (fine ? n : Math.max(6, Math.round(n * 0.25)));
/**
 * Merges a built part by material. A far copy first loses whatever is under 10 cm across, the rounding of its boxes and
 * most of the rings of its bent tubes: none of that covers a pixel from where far copies are seen.
 */
export function finish(root: THREE.Object3D, wear?: Wear) {
  lighten(root);
  return bakeFree(root, wear);
}
/** finish() in steps, for a part built in steps. */
export function* finishing(root: THREE.Object3D, wear?: Wear): Generator<void, THREE.Group> {
  lighten(root);
  return yield* bakingFree(root, wear);
}
/** What a far copy leaves out or simplifies, before it is merged. */
function lighten(root: THREE.Object3D) {
  if (!fine) {
    const small: THREE.Mesh[] = [];
    root.traverse((o) => {
      const m = o as THREE.Mesh;
      if (!m.isMesh) return;
      const g = m.geometry;
      g.computeBoundingSphere();
      if (g.boundingSphere!.radius < 0.05) small.push(m);
      else if (g instanceof RoundedBoxGeometry) {
        g.computeBoundingBox();
        const size = g.boundingBox!.getSize(new THREE.Vector3());
        m.geometry = new THREE.BoxGeometry(size.x, size.y, size.z);
        g.dispose();
      } else if (g instanceof THREE.TubeGeometry) {
        const { path, tubularSegments, radius, closed } = g.parameters;
        m.geometry = new THREE.TubeGeometry(path, Math.max(4, Math.round(tubularSegments * 0.3)), radius, 5, closed);
        g.dispose();
      } else if (g instanceof THREE.CylinderGeometry && g.parameters.radialSegments > 8) {
        // Its axis was turned after it was made, so read it back from its size.
        const { radiusTop, radiusBottom, height, openEnded } = g.parameters;
        g.computeBoundingBox();
        const size = g.boundingBox!.getSize(new THREE.Vector3());
        const is = (v: number) => Math.abs(v - height) < 1e-4;
        const axis = is(size.y) ? "y" : is(size.x) ? "x" : is(size.z) ? "z" : null;
        if (!axis || [size.x, size.y, size.z].filter(is).length > 1) return;
        const wide = Math.max(radiusTop, radiusBottom) > 0.2;
        const c = new THREE.CylinderGeometry(radiusTop, radiusBottom, height, wide ? 14 : 8, 1, openEnded);
        if (axis === "x") c.rotateZ(-Math.PI / 2);
        else if (axis === "z") c.rotateX(Math.PI / 2);
        m.geometry = c;
        g.dispose();
      }
    });
    for (const m of small) {
      m.removeFromParent();
      m.geometry.dispose();
    }
  }
}

export const plantMats = {
  /** The faces a section cut leaves, painted red the way a cutaway in a museum is. */
  cut: () => cutMat,
  stainless: () => stainlessMat,
  copper: () => copperMat,
  iron: () => paint("#3f6f86", { rough: 0.5, coat: 0.3, mudAmount: 0.5 }),
  shell: () => paint("#c3c4bd", { rough: 0.55, coat: 0.12, mudAmount: 0.6 }),
  checker: () => checkerPlate(),
  hdpe: () => hdpeMat,
  pvc: () => paint("#d9d8d0", { rough: 0.42, coat: 0.15, mudAmount: 0.8 }),
  face: () => faceMat,
  safety: () => paint("#e8620f", { rough: 0.5, coat: 0.3 }),
  handrail: () => paint("#e3b21a", { rough: 0.45, coat: 0.4 }),
  gasPipe: () => paint("#d8b13a", { rough: 0.5, coat: 0.3, mudAmount: 0.5 }),
};
const cutMat = new THREE.MeshStandardMaterial({ color: "#a92a20", roughness: 0.55 });
const stainlessMat = grime(new THREE.MeshStandardMaterial({ color: "#c6c8c8", metalness: 0.9, roughness: 0.3 }), { mudAmount: 0.4, dustAmount: 0.5 });
const copperMat = new THREE.MeshStandardMaterial({ color: "#b4602f", metalness: 0.85, roughness: 0.38 });
const machined = new THREE.MeshStandardMaterial({ color: "#c4c8cb", metalness: 0.95, roughness: 0.25 });
const cast = new THREE.MeshStandardMaterial({ color: "#8b9094", metalness: 0.75, roughness: 0.5 });
/** Impellers are cast aluminium, blasted: duller and paler than turned steel. */
const wheelMetal = new THREE.MeshStandardMaterial({ color: "#b9bec2", metalness: 0.45, roughness: 0.46 });
const laminations = new THREE.MeshStandardMaterial({ color: "#7b8288", metalness: 0.55, roughness: 0.5 });
const faceMat = new THREE.MeshStandardMaterial({ color: "#f1f0ea", roughness: 0.35 });
const hdpeMat = grime(new THREE.MeshStandardMaterial({ color: "#1b1c1d", roughness: 0.42 }), { mudAmount: 0.9, dustAmount: 1, variation: 0.7 });
const glassTube = new THREE.MeshPhysicalMaterial({ color: "#cfe4e8", roughness: 0.03, transparent: true, opacity: 0.32, depthWrite: false, envMapIntensity: 2.4 });
export const sightGlass = () => glassTube;
/** Condensate and leachate: dark, clear at the edge, still. */
export const dirtyWater = new THREE.MeshPhysicalMaterial({ color: "#2b2113", roughness: 0.06, metalness: 0, clearcoat: 1, clearcoatRoughness: 0.04, transparent: true, opacity: 0.9, envMapIntensity: 1.6 });

export type Loop = [radius: number, along: number][];
type Axis = "x" | "y" | "z";
export interface Turned {
  axis?: Axis;
  /** First angle and how far round, radians. About y, 0 is +x and a quarter turn is +z; about x, 0 is up and a quarter turn is +z. */
  from?: number;
  sweep?: number;
  seg?: number;
  /** What the two faces of a part-turn wear. Without it they wear the part's own material. */
  cut?: THREE.Material;
  at?: V3;
}
const spin = (axis: Axis, r: number, h: number, a: number): V3 =>
  axis === "y" ? v3(r * Math.cos(a), h, r * Math.sin(a)) : axis === "x" ? v3(h, r * Math.cos(a), r * Math.sin(a)) : v3(r * Math.cos(a), r * Math.sin(a), h);

/** A section for a far copy: corners that stand less than 15 mm off the line between their neighbors go, as long as it keeps its size. */
function plain(loop: Loop): Loop {
  const area = (l: Loop) => Math.abs(l.reduce((s, a, i) => s + a[0] * l[(i + 1) % l.length]![1] - l[(i + 1) % l.length]![0] * a[1], 0)) / 2;
  const whole = area(loop);
  const out = [...loop];
  for (;;) {
    let best = 0.015;
    let at = -1;
    if (out.length > 4)
      out.forEach((p, i) => {
        const [a, b] = [out[(i + out.length - 1) % out.length]!, out[(i + 1) % out.length]!];
        const base = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1e-9;
        const off = Math.abs((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / base;
        if (off < best && Math.abs(area(out.filter((_, k) => k !== i)) - whole) < whole * 0.2) [best, at] = [off, i];
      });
    if (at < 0) return out;
    out.splice(at, 1);
  }
}
/**
 * Turns a closed section round an axis, all the way or part of it. Corners sharper than 40° stay sharp, and a part-turn
 * closes its two ends with the section itself, so a cut shows the true thickness of what was cut.
 */
export function turned(parent: THREE.Object3D, mat: THREE.Material, section: Loop, o: Turned = {}): THREE.Mesh {
  const loop = fine ? section : plain(section);
  const axis = o.axis ?? "y";
  const sweep = o.sweep ?? TAU;
  const from = o.from ?? 0;
  const seg = Math.max(2, Math.round((facets(o.seg ?? 48) * sweep) / TAU));
  let area = 0;
  for (let i = 0; i < loop.length; i++) {
    const [a, b] = [loop[i]!, loop[(i + 1) % loop.length]!];
    area += a[0] * b[1] - b[0] * a[1];
  }
  const ring = area < 0 ? [...loop].reverse() : loop;
  const n = ring.length;
  const flat = ring.map((a, i) => {
    const b = ring[(i + 1) % n]!;
    const [dr, dh] = [b[0] - a[0], b[1] - a[1]];
    const l = Math.hypot(dr, dh) || 1;
    return [dh / l, -dr / l] as const;
  });
  const blend = (p: readonly [number, number], q: readonly [number, number]) => {
    if (p[0] * q[0] + p[1] * q[1] < 0.766) return p;
    const l = Math.hypot(p[0] + q[0], p[1] + q[1]);
    return [(p[0] + q[0]) / l, (p[1] + q[1]) / l] as const;
  };
  const pos: number[] = [];
  const nrm: number[] = [];
  const uv: number[] = [];
  const idx: number[] = [];
  const at = o.at ?? v3();
  const big = Math.max(...ring.map(([r]) => r));
  // About x or z the radius, the axis and the turn make a left-handed set, so faces wind the other way.
  const flip = axis !== "y";
  let along = 0;
  for (let i = 0; i < n; i++) {
    const [a, b] = [ring[i]!, ring[(i + 1) % n]!];
    const len = Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (len < 1e-7) continue;
    if (a[0] < 1e-6 && b[0] < 1e-6) continue;
    const [na, nb] = [blend(flat[i]!, flat[(i + n - 1) % n]!), blend(flat[i]!, flat[(i + 1) % n]!)];
    const base = pos.length / 3;
    for (let k = 0; k <= seg; k++) {
      const t = from + (sweep * k) / seg;
      for (const [p, m, s] of [[a, na, along], [b, nb, along + len]] as const) {
        const q = spin(axis, p[0], p[1], t).add(at);
        const w = spin(axis, m[0], m[1], t);
        pos.push(q.x, q.y, q.z);
        nrm.push(w.x, w.y, w.z);
        uv.push(t * big, s);
      }
    }
    for (let k = 0; k < seg; k++) {
      const [p, q, r, s] = [base + 2 * k, base + 2 * k + 1, base + 2 * k + 3, base + 2 * k + 2];
      if (flip) idx.push(p, r, q, p, s, r);
      else idx.push(p, q, r, p, r, s);
    }
    along += len;
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(nrm, 3));
  g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
  g.setIndex(idx);
  const m = new THREE.Mesh(g, mat);
  parent.add(m);
  if (sweep < TAU - 1e-4) {
    const flatRing = ring.map(([r, h]) => new THREE.Vector2(r, h));
    const tris = THREE.ShapeUtils.triangulateShape(flatRing, []);
    const cp: number[] = [];
    const cu: number[] = [];
    for (const end of [0, 1]) {
      const t = from + sweep * end;
      for (const [i, j, k] of tris as [number, number, number][]) {
        // The section runs counter-clockwise seen from the far end, so the near end takes it backwards.
        const order = (end === 1) !== flip ? [i, j, k] : [i, k, j];
        for (const v of order) {
          const q = spin(axis, ring[v]![0], ring[v]![1], t).add(at);
          cp.push(q.x, q.y, q.z);
          cu.push(ring[v]![0], ring[v]![1]);
        }
      }
    }
    const c = new THREE.BufferGeometry();
    c.setAttribute("position", new THREE.Float32BufferAttribute(cp, 3));
    c.setAttribute("uv", new THREE.Float32BufferAttribute(cu, 2));
    c.computeVertexNormals();
    parent.add(new THREE.Mesh(c, o.cut ?? mat));
  }
  return m;
}
/** The section of a plain wall between two radii and two heights. */
export const wall = (r0: number, r1: number, h0: number, h1: number): Loop => [[r0, h0], [r1, h0], [r1, h1], [r0, h1]];

/** Sweeps a round section along points, its radius given by distance travelled. Frames are carried along without twist. */
export function sweep(parent: THREE.Object3D, mat: THREE.Material, pts: V3[], radius: number | ((s: number, i: number) => number), radial = 20): THREE.Mesh {
  const seg = facets(radial);
  const pos: number[] = [];
  const nrm: number[] = [];
  const uv: number[] = [];
  const idx: number[] = [];
  const t = new THREE.Vector3();
  const u = new THREE.Vector3();
  const w = new THREE.Vector3();
  let s = 0;
  const rAt = (d: number, i: number) => (typeof radius === "number" ? radius : radius(d, i));
  const lengths = pts.map((p, i) => (i ? (s += p.distanceTo(pts[i - 1]!)) : 0));
  pts.forEach((p, i) => {
    t.subVectors(pts[Math.min(i + 1, pts.length - 1)]!, pts[Math.max(i - 1, 0)]!).normalize();
    if (i === 0) u.set(0, 1, 0).cross(t).lengthSq() < 0.01 ? u.set(1, 0, 0) : u.set(0, 1, 0);
    u.addScaledVector(t, -u.dot(t)).normalize();
    w.crossVectors(t, u);
    const r = rAt(lengths[i]!, i);
    const [a, b] = [Math.max(i - 1, 0), Math.min(i + 1, pts.length - 1)];
    const slope = (rAt(lengths[b]!, b) - rAt(lengths[a]!, a)) / Math.max(1e-6, lengths[b]! - lengths[a]!);
    for (let k = 0; k <= seg; k++) {
      const c = Math.cos((k * TAU) / seg);
      const q = Math.sin((k * TAU) / seg);
      const [nx, ny, nz] = [u.x * c + w.x * q, u.y * c + w.y * q, u.z * c + w.z * q];
      pos.push(p.x + nx * r, p.y + ny * r, p.z + nz * r);
      const l = Math.hypot(1, slope);
      nrm.push((nx - t.x * slope) / l, (ny - t.y * slope) / l, (nz - t.z * slope) / l);
      uv.push(lengths[i]!, (k * TAU * r) / seg);
    }
  });
  for (let i = 0; i < pts.length - 1; i++)
    for (let k = 0; k < seg; k++) {
      const a = i * (seg + 1) + k;
      const b = a + seg + 1;
      idx.push(a, b + 1, b, a, a + 1, b + 1);
    }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(nrm, 3));
  g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
  g.setIndex(idx);
  const m = new THREE.Mesh(g, mat);
  parent.add(m);
  return m;
}

/** Points of a run of pipe through corners, each corner a true elbow of the given bend radius. Also says where the elbows begin and end. */
export function route(corners: V3[], bend: number): { pts: V3[]; joints: { at: V3; dir: V3 }[] } {
  const pts: V3[] = [corners[0]!.clone()];
  const joints: { at: V3; dir: V3 }[] = [];
  for (let i = 1; i < corners.length - 1; i++) {
    const p = corners[i]!;
    const a = p.clone().sub(corners[i - 1]!).normalize();
    const b = corners[i + 1]!.clone().sub(p).normalize();
    const turn = Math.acos(THREE.MathUtils.clamp(a.dot(b), -1, 1));
    if (turn < 0.02) {
      pts.push(p.clone());
      continue;
    }
    const back = bend * Math.tan(turn / 2);
    const start = p.clone().addScaledVector(a, -back);
    const inward = b.clone().addScaledVector(a, -b.dot(a)).normalize();
    const n = Math.max(2, Math.ceil((turn / (Math.PI / 2)) * (fine ? 10 : 4)));
    for (let k = 0; k <= n; k++) {
      const t = (turn * k) / n;
      pts.push(start.clone().addScaledVector(a, bend * Math.sin(t)).addScaledVector(inward, bend * (1 - Math.cos(t))));
    }
    joints.push({ at: start, dir: a }, { at: pts.at(-1)!.clone(), dir: b });
  }
  pts.push(corners.at(-1)!.clone());
  return { pts, joints };
}
const UP = new THREE.Vector3(0, 1, 0);
const along = (parent: THREE.Object3D, at: V3, dir: V3) => {
  const n = node(parent, at.x, at.y, at.z);
  n.quaternion.setFromUnitVectors(UP, dir.clone().normalize());
  return n;
};
export { along as standAlong };
/** A run of steel pipe with long-radius elbows and a weld bead at each end of every elbow. */
export function pipe(parent: THREE.Object3D, mat: THREE.Material, corners: V3[], r: number, o: { bend?: number; radial?: number; weld?: boolean } = {}) {
  const { pts, joints } = route(corners, o.bend ?? r * 3);
  sweep(parent, mat, pts, r, o.radial ?? 28);
  if (fine && o.weld !== false)
    for (const j of joints) {
      const n = along(parent, j.at, j.dir);
      turned(n, mat, [[r - 0.002, -0.007], [r + 0.0035, -0.003], [r + 0.0035, 0.003], [r - 0.002, 0.007]], { seg: 28 });
    }
}
/** A bolted pair of flanges on a pipe of radius `r`, square to `dir`. Sizes follow ASME B16.5 class 150. */
export function flanges(parent: THREE.Object3D, mat: THREE.Material, at: V3, dir: V3, r: number, o: { blind?: boolean; single?: boolean } = {}) {
  const n = along(parent, at, dir);
  const face = r + (r > 0.12 ? 0.066 : r > 0.09 ? 0.062 : 0.05);
  const t = r > 0.09 ? 0.029 : 0.022;
  const bolts = r > 0.12 ? 12 : r > 0.05 ? 8 : 4;
  const ring = face - 0.022;
  if (!fine) {
    turned(n, mat, wall(o.blind ? 0 : r - 0.004, face, -t, o.single ? 0 : t), { seg: 24 });
    return;
  }
  const hub: Loop = o.blind ? wall(0, face, 0.002, t) : [[r - 0.004, 0.002], [face, 0.002], [face, t], [r + 0.02, t], [r + 0.004, t + 0.03], [r - 0.004, t + 0.03]];
  if (!o.single) turned(n, mat, hub.map(([a, h]): [number, number] => [a, h]), { seg: 40 });
  turned(n, mat, [[r - 0.004, -0.002], [face, -0.002], [face, -t], [r + 0.02, -t], [r + 0.004, -t - 0.03], [r - 0.004, -t - 0.03]], { seg: 40 });
  turned(n, mats.black(), wall(r, ring - 0.012, -0.002, 0.002), { seg: 32 });
  for (let i = 0; i < bolts; i++) {
    const a = ((i + 0.5) * TAU) / bolts;
    const [x, z] = [Math.cos(a) * ring, Math.sin(a) * ring];
    cyl(n, mats.galv(), 0.0085, 2 * t + 0.05, x, 0, z, { seg: 6 });
    for (const y of [t + 0.007, -t - 0.007]) cyl(n, mats.galv(), 0.0145, 0.014, x, y, z, { seg: 6 });
  }
}
/** A dial gauge on a short stem: `at` is where it taps the pipe, `out` the way the stem leaves it and `look` the way the dial faces. */
export function gauge(parent: THREE.Object3D, at: V3, out: V3, look: V3, reading = 0.4, size = 0.055) {
  const stem = Math.max(0.05, size * 1.5);
  const o = out.clone().normalize();
  bar(parent, mats.steel(), at, at.clone().addScaledVector(o, stem), 0.008, 8);
  const c = at.clone().addScaledVector(o, stem + size);
  const n = along(parent, c, look);
  turned(n, mats.steel(), [[0, -0.022], [size, -0.022], [size, 0.012], [size - 0.006, 0.014], [size - 0.006, 0.006], [0, 0.006]], { seg: 28 });
  if (!fine) return;
  turned(n, faceMat, wall(0, size - 0.006, 0.004, 0.0075), { seg: 28 });
  const dial = node(n, 0, 0.0085, 0);
  for (let i = 0; i <= 10; i++) {
    const a = (-135 + i * 27) * DEG;
    const k = box(dial, mats.black(), 0.0016, 0.0008, i % 5 ? 0.006 : 0.011, Math.sin(a) * size * 0.74, 0, Math.cos(a) * size * 0.74, { r: 0 });
    k.rotation.y = a;
  }
  const a = (-135 + reading * 270) * DEG;
  const hand = box(dial, mats.red(), 0.0026, 0.0012, size * 0.72, Math.sin(a) * size * 0.27, 0.001, Math.cos(a) * size * 0.27, { r: 0 });
  hand.rotation.y = a;
}
/** A quarter-turn ball valve with its lever, on a small line. */
export function ballValve(parent: THREE.Object3D, at: V3, dir: V3, r: number, open = true) {
  const n = along(parent, at, dir);
  const b = plantMats.stainless();
  sphere(n, b, r * 1.75, 0, 0, 0, { seg: facets(18) });
  for (const y of [-1, 1]) cyl(n, b, r * 1.5, r * 1.1, 0, y * r * 1.9, 0, { seg: 6 });
  cyl(n, b, r * 0.4, r * 1.4, 0, 0, r * 2.1, { axis: "z", seg: 10 });
  const lever = node(n, 0, 0, r * 2.7);
  if (!open) lever.rotation.z = Math.PI / 2;
  box(lever, mats.red(), r * 0.9, r * 6, 0.004, 0, r * 2.4, 0, { r: 0.001 });
}
/** A handwheel of radius `r`, its shaft along local y. */
export function handwheel(parent: THREE.Object3D, mat: THREE.Material, r: number, spokes = 4) {
  const g = new THREE.TorusGeometry(r, r * 0.095, facets(10), facets(32)).rotateX(Math.PI / 2);
  parent.add(new THREE.Mesh(g, mat));
  cyl(parent, mat, r * 0.2, r * 0.3, 0, 0, 0, { seg: facets(16) });
  for (let i = 0; i < spokes; i++) bar(parent, mat, v3(), v3(Math.cos((i * TAU) / spokes) * r, 0, Math.sin((i * TAU) / spokes) * r), r * 0.075, facets(8));
  return parent;
}
/** A wafer butterfly valve between flanges. Its disc and stem come back separately, on the stem's axis, to be turned. */
export function butterfly(parent: THREE.Object3D, mat: THREE.Material, at: V3, dir: V3, r: number, up: V3): { stem: V3; neck: number } {
  flanges(parent, mat, at.clone().addScaledVector(dir, -0.034), dir, r, { single: true });
  flanges(parent, mat, at.clone().addScaledVector(dir, 0.034), dir.clone().negate(), r, { single: true });
  const n = along(parent, at, dir);
  turned(n, plantMats.iron(), wall(r - 0.004, r + 0.052, -0.031, 0.031), { seg: 36 });
  const neck = r + 0.16;
  bar(parent, plantMats.iron(), at.clone().addScaledVector(up, r + 0.03), at.clone().addScaledVector(up, neck), 0.034, facets(16));
  return { stem: up.clone(), neck };
}

/** A small instanced set of one baked part: every material becomes one draw call however many copies stand. */
export function repeat(part: THREE.Object3D, count: number, wear?: Wear): { group: THREE.Group; set(i: number, m: THREE.Matrix4): void; done(): void } {
  const baked = finish(part, wear);
  const group = new THREE.Group();
  const meshes = baked.children.map((c) => {
    const m = c as THREE.Mesh;
    const im = new THREE.InstancedMesh(m.geometry, m.material as THREE.Material, count);
    im.castShadow = im.receiveShadow = true;
    // Copies move inside a small space, so the set is never worth culling on its own.
    im.frustumCulled = false;
    group.add(im);
    return im;
  });
  return {
    group,
    set: (i, m) => meshes.forEach((im) => im.setMatrixAt(i, m)),
    done: () => meshes.forEach((im) => (im.instanceMatrix.needsUpdate = true)),
  };
}

const PLANT_WEAR: Wear = { mudTop: 0.9, mudBottom: 0, mud: 0.5, dust: 0.55 };
/** A group that stands on a round shell at angle `az`: local +z points straight out, x runs round the shell. */
export const onShell = (parent: THREE.Object3D, az: number, y = 0) => node(parent, 0, y, 0, { ry: Math.PI / 2 - az });

/** A caged ladder up a round shell of radius `R` to a deck at `deckY`. OSHA 1910.23: rungs a foot apart, the cage from 8 ft up. */
export function cagedLadder(parent: THREE.Object3D, mat: THREE.Material, az: number, R: number, deckY: number) {
  const L = onShell(parent, az);
  const zl = R + 0.24;
  for (const s of [-1, 1]) box(L, mat, 0.012, deckY + 1.1, 0.065, s * 0.21, (deckY + 1.1) / 2 + 0.04, zl, { r: 0.002 });
  const rungs = fine ? Math.floor(deckY / FOOT) : Math.floor(deckY / 0.9);
  for (let i = 1; i <= rungs; i++) bar(L, mat, v3(-0.21, (i * deckY) / rungs, zl), v3(0.21, (i * deckY) / rungs, zl), 0.0105, facets(8));
  for (let y = 1.8; y < deckY; y += 2.3) for (const s of [-1, 1]) box(L, mat, 0.05, 0.012, 0.24, s * 0.21, y, R + 0.12, { r: 0.002 });
  const cage = (k: number) => {
    const a = (-105 + (210 * k) / 12) * DEG;
    return [Math.sin(a) * 0.36, zl + 0.33 + Math.cos(a) * 0.36] as const;
  };
  for (let y = 8 * FOOT; y < deckY + 1.2; y += fine ? 1.2 : 2.4) {
    const pts = Array.from({ length: 13 }, (_, k) => v3(cage(k)[0], y, cage(k)[1]));
    if (fine) for (let k = 0; k < 12; k++) beam(L, mat, pts[k]!, pts[k + 1]!, 0.008, 0.05);
    else for (let k = 0; k < 12; k += 3) beam(L, mat, pts[k]!, pts[k + 3]!, 0.01, 0.05);
    for (const s of [0, 12] as const) beam(L, mat, pts[s]!, v3(s ? 0.21 : -0.21, y, zl), 0.008, 0.05);
  }
  for (const k of fine ? [0, 2, 4, 6, 8, 10, 12] : [0, 6, 12]) {
    const [x, z] = cage(k);
    box(L, mat, 0.04, deckY + 1.0 - 8 * FOOT, 0.006, x, (deckY + 1.0 + 8 * FOOT) / 2, z, { r: 0 }).rotation.y = Math.atan2(x, z - zl - 0.33);
  }
}

/* ════════════════════════ Enclosed flare ════════════════════════ */

export const FLARE = {
  /** Shell radius and height: 9 by 40 ft. */
  radius: (9 * FOOT) / 2,
  height: 40 * FOOT,
  plate: 0.25 * INCH,
  blanket: 2 * INCH,
  /** The shell's own zero stands on the pad. */
  pad: 0.15,
  course: 8 * FOOT,
  /** Angles of the four air dampers, and the clear opening of each. */
  dampers: [45, 135, 225, 315].map((d) => d * DEG),
  opening: { width: 1.0, low: 0.3, high: 1.25, blades: 6 },
  /** The side that comes off, as angles round the shell and heights on it. */
  cut: { from: 32 * DEG, sweep: 116 * DEG, low: 1.4, high: 32 * FOOT },
  /** Height of the burner tips on the shell. */
  tips: 1.86,
  gas: { radius: 5.375 * INCH, y: 0.85, inlet: -5.0 },
} as const;
/** Ten burners on three legs of the manifold, as (x, z). */
export const BURNERS: [x: number, z: number][] = [-0.78, 0, 0.78].flatMap((z) => (z ? [-0.56, 0, 0.56] : [-0.93, -0.31, 0.31, 0.93]).map((x): [number, number] => [x, z]));

export interface Burn {
  /** Height of the flame above the burner tips, metres. */
  height: number;
  /** Temperature of the gas in the flame zone and up the stack, kelvin. */
  kelvin: number;
  /** Gas flow as a share of what the flare is built for. */
  flow: number;
  /** How fast the hot gas climbs the stack, metres a second. */
  speed: number;
}
export interface FlareState {
  /** Air dampers, 0 shut to 1 wide open. */
  dampers: number;
  /** Slam-shut valve, 0 shut to 1 open. */
  valve: number;
  burn: Burn;
}
export interface Flare {
  group: THREE.Group;
  set(s: Partial<FlareState>): void;
  /** Moves flame and shimmer on to this moment, in seconds. */
  tick(seconds: number): void;
  /** Takes one side of the shell and its lining off, or puts it back. */
  open(on: boolean): void;
  /** Where the gas main bolts on, and the way the gas is going there. */
  ports: { inlet: { at: V3; dir: V3 } };
}

/** The colour a body glows at a temperature, linear RGB with its brightest channel at 1 (fit to the Planck locus, 800–3,000 K). */
export function glow(kelvin: number): THREE.Color {
  const t = Math.min(3000, Math.max(800, kelvin)) / 100;
  // Tanner Helland's fit works in display values, so it comes back through the sRGB curve.
  const g = Math.max(0, 99.4708 * Math.log(t) - 161.1196) / 255;
  const b = t <= 19 ? 0 : (138.5177 * Math.log(t - 10) - 305.0448) / 255;
  return new THREE.Color().setRGB(1, clamp01(g), clamp01(b), THREE.SRGBColorSpace);
}

let blanketTex: { colour: THREE.DataTexture; normal: THREE.DataTexture } | undefined;
/** One foot of blanket: fibre quilted down by a stainless pin and washer. Tiles both ways. */
function blanketTextures() {
  return blanketTex ?? atOnce(blanketing());
}
/** blanketTextures(), 16 rows a step: made at once, it took 25 ms in bun. Made once, it is found made. */
export function* blanketing(): Generator<void, { colour: THREE.DataTexture; normal: THREE.DataTexture }> {
  if (blanketTex) return blanketTex;
  const S = 128;
  const height = new Float32Array(S * S);
  const n = new Noise3(19);
  const colour = new Uint8Array(S * S * 4);
  for (let j = 0; j < S; j++) {
    if (j % 16 === 15) yield;
    for (let i = 0; i < S; i++) {
      const [x, y] = [i / S - 0.5, j / S - 0.5];
      const d = Math.hypot(x, y);
      // Fibre runs along the strip; the noise is wrapped on a torus so the tile has no edge.
      const [a, b] = [(i / S) * TAU, (j / S) * TAU];
      const wrap = n.noise(Math.cos(a) * 1.6 + 5, Math.sin(a) * 1.6 + Math.cos(b) * 3, Math.sin(b) * 3) + 0.5 * n.noise(Math.cos(a) * 6 + 5, Math.sin(a) * 6 + Math.cos(b) * 14, Math.sin(b) * 14);
      const seam = Math.exp(-((Math.abs(y) - 0.5) ** 2) / 0.0004);
      const washer = d < 0.055 ? 1 : 0;
      height[j * S + i] = Math.min(1, d * 3.2) ** 0.6 * 1.2 - seam * 0.5 + wrap * 0.09 + washer * 0.25;
      const k = washer ? 0.42 + (d < 0.018 ? 0.25 : 0) : 0.86 + wrap * 0.07 - seam * 0.2 - 0.12 * Math.exp(-d * 9);
      const o = (j * S + i) * 4;
      colour[o] = 255 * clamp01(k);
      colour[o + 1] = 255 * clamp01(k * (washer ? 0.98 : 0.965));
      colour[o + 2] = 255 * clamp01(k * (washer ? 0.95 : 0.9));
      colour[o + 3] = 255;
    }
  }
  yield;
  const normal = new Uint8Array(S * S * 4);
  for (let j = 0; j < S; j++)
    for (let i = 0; i < S; i++) {
      const at = (x: number, y: number) => height[((y + S) % S) * S + ((x + S) % S)]!;
      const [dx, dy] = [(at(i - 1, j) - at(i + 1, j)) * 2.4, (at(i, j - 1) - at(i, j + 1)) * 2.4];
      const l = Math.hypot(dx, dy, 1);
      normal.set([(dx / l) * 127 + 128, (dy / l) * 127 + 128, (1 / l) * 127 + 128, 255], (j * S + i) * 4);
    }
  const tex = (d: Uint8Array, srgb: boolean) => {
    const t = new THREE.DataTexture(d, S, S, THREE.RGBAFormat);
    t.wrapS = t.wrapT = THREE.RepeatWrapping;
    // The blanket's uvs are metres, and a tile is a foot.
    t.repeat.set(1 / FOOT, 1 / FOOT);
    t.magFilter = THREE.LinearFilter;
    t.minFilter = THREE.LinearMipmapLinearFilter;
    t.generateMipmaps = true;
    t.anisotropy = 8;
    t.colorSpace = srgb ? THREE.SRGBColorSpace : THREE.NoColorSpace;
    t.needsUpdate = true;
    return t;
  };
  // Another run may have made it meanwhile, and what has that one keeps it.
  return (blanketTex ??= { colour: tex(colour, true), normal: tex(normal, false) });
}

interface Lining {
  mat: THREE.MeshStandardMaterial;
  set(burn: Burn): void;
}
/** Ceramic-fibre lining that glows with the heat of the flame in front of it. */
function lining(): Lining {
  const t = blanketTextures();
  const mat = new THREE.MeshStandardMaterial({ map: t.colour, normalMap: t.normal, normalScale: new THREE.Vector2(0.9, 0.9), roughness: 1 });
  const uniforms = { fGlow: { value: new THREE.Color(0, 0, 0) }, fTop: { value: 4 }, fBase: { value: FLARE.pad + FLARE.tips } };
  mat.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms);
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nvarying float vHeat;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\nvHeat = position.y;");
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying float vHeat;\nuniform vec3 fGlow;\nuniform float fTop;\nuniform float fBase;")
      .replace(
        "#include <emissivemap_fragment>",
        `float fH = (vHeat - fBase) / max(fTop, 0.2);
float fK = smoothstep(-0.35, 0.25, fH) * mix(1.0, 0.16, smoothstep(0.6, 2.2, fH));
totalEmissiveRadiance += fGlow * fK * (0.55 + 0.45 * diffuseColor.r);`,
      );
  };
  mat.customProgramCacheKey = () => "flare-lining";
  return {
    mat,
    set(b) {
      const on = b.flow > 0.001 ? 1 : 0;
      // Radiance goes as the fourth power of temperature; 1,150 K is a dull orange that daylight nearly hides.
      uniforms.fGlow.value.copy(glow(b.kelvin)).multiplyScalar(on * 0.16 * (b.kelvin / 1150) ** 4);
      uniforms.fTop.value = Math.max(0.3, b.height);
    },
  };
}

interface Flame {
  mesh: THREE.Mesh;
  set(b: Burn): void;
  tick(s: number): void;
}
/**
 * The flame: ten diffusion flames that lean, lick and join as they climb. Light is added up along the view ray through
 * the stack, so it is a volume from every side. Near the tips it is the blue of burning methane; higher up what little
 * soot there is glows at the flame's own temperature.
 */
function flameVolume(radius: number): Flame {
  const uniforms = {
    tNoise: { value: noiseTexture() },
    uTime: { value: 0 },
    uUp: { value: 0 },
    uHeight: { value: 3 },
    uFlow: { value: 0 },
    uSoot: { value: new THREE.Color("#ff9a3c") },
    uSootGain: { value: 1 },
    uTips: { value: BURNERS.map(([x, z]) => new THREE.Vector2(x, z)) },
    uR: { value: radius },
    uTop: { value: 6 },
  };
  const top = 1;
  const g = new THREE.CylinderGeometry(radius, radius, top, 32, 1).translate(0, top / 2, 0);
  const mat = new THREE.ShaderMaterial({
    uniforms,
    side: THREE.BackSide,
    transparent: true,
    depthWrite: false,
    // Adds its own light and hides a little of what is behind it, as soot does.
    blending: THREE.CustomBlending,
    blendSrc: THREE.OneFactor,
    blendDst: THREE.OneMinusSrcAlphaFactor,
    toneMapped: false,
    vertexShader: `varying vec3 vP;
varying vec3 vEye;
void main() {
  vP = (modelMatrix * vec4(position, 1.0)).xyz;
  mat4 m = modelMatrix;
  // Work in the stack's own frame, in metres: the mesh is stretched to the flame's height.
  vP = vec3(position.x, position.y * length(m[1].xyz) / length(m[0].xyz), position.z);
  vec3 e = (inverse(m) * vec4(cameraPosition, 1.0)).xyz;
  vEye = vec3(e.x, e.y * length(m[1].xyz) / length(m[0].xyz), e.z);
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}`,
    fragmentShader: `precision highp float;
uniform sampler2D tNoise;
uniform float uTime, uUp, uHeight, uFlow, uSootGain, uR, uTop;
uniform vec3 uSoot;
uniform vec2 uTips[${BURNERS.length}];
varying vec3 vP;
varying vec3 vEye;
float n2(vec2 p) { return texture2D(tNoise, p).r; }
void main() {
  if (uFlow < 0.002) discard;
  vec3 d = normalize(vP - vEye);
  // Where the ray meets the round wall and the floor and top of the volume.
  float a = dot(d.xz, d.xz);
  float b = dot(vEye.xz, d.xz);
  float c = dot(vEye.xz, vEye.xz) - uR * uR;
  float q = b * b - a * c;
  if (q <= 0.0) discard;
  float s = sqrt(q);
  float t0 = (-b - s) / a;
  float t1 = (-b + s) / a;
  if (abs(d.y) > 1e-4) {
    float y0 = (0.0 - vEye.y) / d.y;
    float y1 = (uTop - vEye.y) / d.y;
    t0 = max(t0, min(y0, y1));
    t1 = min(t1, max(y0, y1));
  }
  t0 = max(t0, 0.0);
  if (t1 <= t0) discard;
  const int N = 44;
  float dt = (t1 - t0) / float(N);
  float j = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453);
  vec3 sum = vec3(0.0);
  for (int i = 0; i < N; i++) {
    vec3 p = vEye + d * (t0 + (float(i) + j) * dt);
    float h = p.y / uHeight;
    if (h < 0.0 || h > 1.25) continue;
    // Eddies climb with the gas and grow with height: a slow sway, and wrinkles a hand's breadth across.
    float k = 0.04 + 0.30 * h;
    float up = p.y - uUp;
    vec2 sway = vec2(n2(vec2(p.x * 0.23 + 0.11, up * 0.16) + p.z * 0.17), n2(vec2(p.z * 0.23 + 0.53, up * 0.16 + 0.37) + p.x * 0.17)) - 0.5;
    vec2 x = p.xz + sway * k * 2.2;
    float wrinkle = (n2(vec2(p.x + 0.35 * p.z, up * 0.42) * 0.62) + n2(vec2(p.z - 0.35 * p.x + 2.7, up * 0.42) * 0.62) + 0.55 * n2(vec2(p.x - p.z, up * 0.5) * 1.5)) / 2.55 - 0.5;
    float gas = 0.0;
    for (int m = 0; m < ${BURNERS.length}; m++) {
      vec2 o = uTips[m];
      float lag = n2(o * 0.37 + vec2(0.0, uTime * 0.31)) * 0.5;
      float reach = 1.0 - smoothstep(0.35, 1.05, h + lag * 0.7 - 0.15);
      float r = length(x - o * (1.0 - 0.45 * h)) / (0.10 + 0.27 * sqrt(h));
      gas = max(gas, reach * exp(-r * r));
    }
    // Fuel share, torn by the eddies. Gas burns in the thin sheet where it meets air, not inside.
    float mixed = gas + wrinkle * (0.5 + 2.4 * h) * smoothstep(0.02, 0.25, gas);
    float s1 = (mixed - 0.42) / 0.11;
    float sheet = exp(-s1 * s1);
    float inner = smoothstep(0.42, 0.85, mixed);
    vec3 blue = vec3(0.10, 0.33, 1.0) * sheet * (1.6 * exp(-h * 3.6) + 0.10) + vec3(0.25, 0.55, 1.0) * inner * exp(-p.y * 9.0) * 1.5;
    vec3 soot = uSoot * (inner * 1.0 + sheet * 0.3) * uSootGain * smoothstep(0.14, 0.62, h + wrinkle * 0.9);
    sum += (blue + soot) * dt;
  }
  // Colors here are as the eye sees them; the film curve would turn the orange pink.
  sum = 1.0 - exp(-sum * (0.9 + 0.8 * uFlow));
  gl_FragColor = vec4(sum, dot(sum, vec3(0.3, 0.4, 0.1)));
}`,
  });
  const mesh = new THREE.Mesh(g, mat);
  mesh.name = "flame";
  mesh.renderOrder = 6;
  mesh.userData.noShadow = true;
  mesh.frustumCulled = false;
  const climb = climber();
  return {
    mesh,
    set(b) {
      climb.speed = b.speed;
      uniforms.uHeight.value = Math.max(0.05, b.height);
      uniforms.uFlow.value = clamp01(b.flow);
      uniforms.uTop.value = Math.max(0.05, b.height * 1.25);
      mesh.scale.y = uniforms.uTop.value;
      mesh.visible = b.flow > 0.002 && b.height > 0.05;
      // Soot is hotter than the mean gas round it: the flame sheet burns some 700 K above what the stack thermocouple reads.
      uniforms.uSoot.value.copy(glow(b.kelvin + 700)).convertLinearToSRGB();
      uniforms.uSootGain.value = Math.min(2, (b.kelvin / 1150) ** 4);
    },
    tick(s) {
      uniforms.uTime.value = s;
      uniforms.uUp.value = climb.to(s);
    },
  };
}
/** How far the eddies have climbed by a moment, at a speed that may change on the way. It starts over where the noise repeats. */
function climber() {
  let [up, was] = [0, 0];
  return {
    speed: 0,
    to(s: number) {
      up = (up + Math.max(0, s - was) * this.speed) % 10_000;
      was = s;
      return up;
    },
  };
}

interface Shimmer {
  mesh: THREE.Mesh;
  set(b: Burn): void;
  tick(s: number): void;
}
/**
 * Heat haze over the rim. Hot gas is thinner than air, so light bends through it: by Gladstone and Dale the refractive
 * index falls as density does (n − 1 = 2.26e-4 m³/kg × ρ). The picture behind the plume is copied and shifted by the
 * angle that gives, which is about a thousandth of a radian. Nothing is painted on.
 */
function shimmer(radius: number, tall: number): Shimmer {
  const behind = new THREE.FramebufferTexture(1, 1);
  behind.minFilter = behind.magFilter = THREE.LinearFilter;
  const uniforms = {
    tBehind: { value: behind as THREE.Texture },
    tNoise: { value: noiseTexture() },
    uUp: { value: 0 },
    uBend: { value: 0 },
    uSize: { value: new THREE.Vector2(1, 1) },
    uPixels: { value: 1 },
  };
  const mat = new THREE.ShaderMaterial({
    uniforms,
    transparent: true,
    depthWrite: false,
    vertexShader: `varying vec3 vN; varying vec3 vV; varying vec3 vL;
void main() {
  vL = position;
  vec4 v = modelViewMatrix * vec4(position, 1.0);
  vN = normalize(normalMatrix * normal);
  vV = normalize(-v.xyz);
  gl_Position = projectionMatrix * v;
}`,
    fragmentShader: `precision highp float;
uniform sampler2D tBehind, tNoise;
uniform float uUp, uBend, uPixels;
uniform vec2 uSize;
varying vec3 vN; varying vec3 vV; varying vec3 vL;
void main() {
  // The path through the plume is longest where it faces the eye and nothing at its edge.
  float through = pow(max(dot(normalize(vN), normalize(vV)), 0.0), 1.5);
  // Things close behind the plume hardly shift; the rim itself is inside it and does not shift at all.
  float fade = through * smoothstep(0.1, 1.6, vL.y) * (1.0 - smoothstep(0.35, 1.0, vL.y / ${tall.toFixed(3)}));
  // Eddies carried up with the gas. The noise is blurred so light bends smoothly, and scaled to a spread of one.
  vec2 p = vec2(atan(vL.z, vL.x) / 6.2831853 * 2.0, (vL.y - uUp) * 0.17);
  vec2 g = vec2(texture2D(tNoise, p, 2.5).r - 0.493, texture2D(tNoise, p + 0.37, 2.5).g - 0.51) * 5.0
    + vec2(texture2D(tNoise, p * vec2(3.0, 2.3) + 0.3, 2.0).r - 0.493, texture2D(tNoise, p * vec2(3.0, 2.3) + 0.6, 2.0).g - 0.51) * 2.2;
  vec2 uv = gl_FragCoord.xy / uSize + g * uBend * uPixels * fade / uSize;
  gl_FragColor = vec4(texture2D(tBehind, uv).rgb, 1.0);
}`,
  });
  const g = new THREE.CylinderGeometry(radius * 1.35, radius, tall, 40, 12, true).translate(0, tall / 2, 0);
  const mesh = new THREE.Mesh(g, mat);
  mesh.name = "shimmer";
  const climb = climber();
  mesh.renderOrder = 20;
  mesh.userData.noShadow = true;
  const size = new THREE.Vector2();
  const corner = new THREE.Vector2(0, 0);
  mesh.onBeforeRender = (renderer, _scene, camera) => {
    // Off-screen targets keep their own copy of nothing to look through.
    if (renderer.getRenderTarget()) return;
    renderer.getDrawingBufferSize(size);
    if (behind.image.width !== size.x || behind.image.height !== size.y) {
      behind.image.width = size.x;
      behind.image.height = size.y;
      behind.dispose();
    }
    renderer.copyFramebufferToTexture(behind, corner as unknown as THREE.Vector2);
    uniforms.uSize.value.copy(size);
    // Pixels per radian at this lens.
    const lens = camera as THREE.PerspectiveCamera;
    uniforms.uPixels.value = lens.isPerspectiveCamera ? size.y / (2 * Math.tan((lens.fov * DEG) / 2)) : 0;
  };
  return {
    mesh,
    set(b) {
      const air = 353 / 293;
      const hot = 353 / Math.max(300, b.kelvin);
      const thinner = 2.26e-4 * (air - hot);
      // Random walk of the ray through eddies a sixth of the stack wide.
      const eddy = radius / 3;
      uniforms.uBend.value = (thinner / eddy) * Math.sqrt(2 * radius * eddy);
      mesh.visible = b.flow > 0.002;
      climb.speed = b.speed;
    },
    tick(s) {
      uniforms.uUp.value = climb.to(s);
    },
  };
}

let weathered: THREE.MeshPhysicalMaterial | undefined;
/** The shell's paint after some years of heat: chalky low down, browned above the flame, with rust run down from seams and rim. */
function flareShell() {
  if (weathered) return weathered;
  const m = grime(new THREE.MeshPhysicalMaterial({ color: "#c3c4bd", roughness: 0.55, clearcoat: 0.12, clearcoatRoughness: 0.4 }), { mudAmount: 0.6, dustAmount: 0.8 });
  const base = m.onBeforeCompile;
  m.onBeforeCompile = (shader, renderer) => {
    base.call(m, shader, renderer);
    shader.fragmentShader = shader.fragmentShader.replace(
      "float gDirt = max(gMud, gDust);",
      `float gDirt = max(gMud, gDust);
float fA = atan(vGPos.z, vGPos.x) * ${FLARE.radius.toFixed(3)};
float fY = vGPos.y;
float fN = texture2D(gNoise, vec2(fA * 0.11, fY * 0.07)).r;
float fHot = smoothstep(4.6, 11.6, fY + (fN - 0.5) * 4.5);
diffuseColor.rgb = mix(diffuseColor.rgb, diffuseColor.rgb * vec3(0.86, 0.76, 0.62), fHot * 0.62);
float fRun = texture2D(gNoise, vec2(fA * 0.9, fY * 0.035)).a * 0.6 + texture2D(gNoise, vec2(fA * 2.7 + 0.3, fY * 0.06)).a * 0.4;
float fSeam = 0.0;
for (int i = 1; i < 6; i++) { float d = float(i) * ${FLARE.course.toFixed(3)} - fY; fSeam = max(fSeam, step(0.0, d) * exp(-d * 2.1)); }
float fRust = smoothstep(0.60, 0.80, fRun + fSeam * 0.22 - 0.05 + fHot * 0.03) * (0.25 + 0.75 * fSeam);
diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.24, 0.105, 0.045), fRust * 0.55);
diffuseColor.rgb *= 1.0 - 0.45 * smoothstep(11.55, 12.15, fY + (fRun - 0.5) * 0.9);
gDirt = max(gDirt, fRust * 0.6);`,
    );
  };
  m.customProgramCacheKey = () => "flare-shell";
  return (weathered = m);
}

/** Shell plate or lining between two heights and angles, with the plate's outer face on the shell radius. */
function shellPart(skin: THREE.Object3D, liner: THREE.Object3D, blanket: THREE.Material, from: number, turn: number, y0: number, y1: number, lined = true) {
  const { radius: R, plate: t, blanket: b } = FLARE;
  turned(skin, flareShell(), wall(R - t, R, y0, y1), { from, sweep: turn, seg: 96, cut: cutMat });
  if (lined) turned(liner, blanket, wall(R - t - b, R - t - 0.001, y0, y1), { from, sweep: turn, seg: 72 });
}

/** One damper frame, in shell coordinates: +z out of the shell. The blades and their bar are instanced apart. */
function damperFrame(parent: THREE.Object3D, az: number) {
  const { radius: R, opening: o } = FLARE;
  const n = onShell(parent, az);
  const m = flareShell();
  const steel = mats.galv();
  const mid = (o.low + o.high) / 2;
  const h = o.high - o.low;
  // A collar carries the flat frame off the round shell.
  const zf = R + 0.09;
  const inset = Math.sqrt(R * R - (o.width / 2) ** 2);
  for (const s of [-1, 1]) {
    plate(n, m, [v3(s * (o.width / 2 + 0.012), o.low - 0.012, inset - 0.02), v3(s * (o.width / 2 + 0.012), o.low - 0.012, zf), v3(s * (o.width / 2 + 0.012), o.high + 0.012, zf), v3(s * (o.width / 2 + 0.012), o.high + 0.012, inset - 0.02)], 0.006, { out: v3(s, 0, 0) });
    box(n, steel, 0.05, h + 0.13, 0.13, s * (o.width / 2 + 0.03), mid, zf + 0.06, { r: 0.004 });
  }
  for (const [y, s] of [[o.low, -1], [o.high, 1]] as const) {
    const arc: V3[] = [];
    for (let i = 0; i <= 8; i++) {
      const x = -o.width / 2 + (o.width * i) / 8;
      arc.push(v3(x, y + s * 0.006, Math.sqrt(R * R - x * x) - 0.01));
    }
    plate(n, m, [...arc, v3(o.width / 2, y + s * 0.006, zf), v3(-o.width / 2, y + s * 0.006, zf)], 0.006, { out: v3(0, s, 0) });
    box(n, steel, o.width + 0.11, 0.05, 0.13, 0, y + s * 0.03, zf + 0.06, { r: 0.004 });
  }
  if (!fine) return;
  // Bearings on the frame for every blade, bird screen behind, and bolts round the frame.
  for (let i = 0; i < o.blades; i++) {
    const y = o.low + ((i + 0.5) * h) / o.blades;
    for (const s of [-1, 1]) cyl(n, mats.steel(), 0.017, 0.02, s * (o.width / 2 + 0.062), y, zf + 0.06, { axis: "x", seg: 12 });
  }
  for (let i = 1; i < 16; i++) bar(n, steel, v3(-o.width / 2 + (i * o.width) / 16, o.low, zf - 0.012), v3(-o.width / 2 + (i * o.width) / 16, o.high, zf - 0.012), 0.0022, 4);
  for (let i = 1; i < 15; i++) bar(n, steel, v3(-o.width / 2, o.low + (i * h) / 15, zf - 0.015), v3(o.width / 2, o.low + (i * h) / 15, zf - 0.015), 0.0022, 4);
  for (let i = 0; i < 6; i++)
    for (const s of [-1, 1]) cyl(n, mats.steel(), 0.008, 0.01, s * (o.width / 2 + 0.03), o.low + ((i + 0.5) * h) / 6, zf + 0.13, { axis: "z", seg: 6 });
  // The motor that turns them, on a bracket beside the frame.
  const x = o.width / 2 + 0.15;
  box(n, mats.dark(), 0.15, 0.26, 0.13, x, mid + 0.02, zf + 0.075, { r: 0.015 });
  box(n, plantMats.safety(), 0.08, 0.03, 0.05, x, mid + 0.165, zf + 0.075, { r: 0.006 });
  cyl(n, mats.steel(), 0.011, 0.14, o.width / 2 + 0.12, mid + 0.02, zf + 0.06, { axis: "x", seg: 10 });
  tube(n, mats.hose(), [v3(x, mid - 0.11, zf + 0.08), v3(x + 0.01, mid - 0.3, zf + 0.09), v3(x + 0.03, 0.12, zf - 0.02), v3(x + 0.03, 0.03, zf - 0.05)], 0.011, { seg: 14, radial: 6 });
}

/** The burners, four a step: made in one step with the gas train, 636 parts, they took 120 to 200 ms in Chrome with the
 * processor four times slower, on a busy machine. */
function* burnerSet(parent: THREE.Object3D): Generator<void> {
  const { gas, tips, radius: R } = FLARE;
  const steel = plantMats.stainless();
  const y = gas.y;
  // The main comes in through the shell to a header across the flare; three legs carry the burners.
  pipe(parent, steel, [v3(-R + 0.028, y, 0), v3(0.0, y, 0)], gas.radius, { radial: 24 });
  pipe(parent, steel, [v3(0, y, -0.86), v3(0, y, 0.86)], 0.11, { radial: 20 });
  for (const s of [-1, 1]) turned(along(parent, v3(0, y, s * 0.86), v3(0, 0, s)), steel, [[0, 0.05], [0.05, 0.042], [0.09, 0.02], [0.11, 0], [0, 0]], { seg: 20 });
  for (const z of [-0.78, 0, 0.78]) {
    const reach = z ? 0.64 : 1.01;
    pipe(parent, steel, [v3(-reach, y + 0.19, z), v3(reach, y + 0.19, z)], 0.07, { radial: 18 });
    for (const s of [-1, 1]) sphere(parent, steel, 0.07, s * reach, y + 0.19, z, { seg: facets(14) });
    cyl(parent, steel, 0.075, 0.16, 0, y + 0.11, z, { seg: facets(18) });
    for (const s of [-1, 1]) beam(parent, mats.galv(), v3(s * (reach - 0.12), y + 0.12, z), v3(s * (reach - 0.12), 0.03, z), 0.05);
  }
  for (const [k, [x, z]] of BURNERS.entries()) {
    if (k % 4 === 0) yield;
    // Riser, orifice spud, an air-inspirating bell, and the slotted crown the flame sits on.
    cyl(parent, steel, 0.034, 0.34, x, y + 0.4, z, { seg: facets(16) });
    cyl(parent, copperMat, 0.045, 0.045, x, y + 0.5, z, { seg: 6 });
    turned(parent, steel, [[0.058, 1.4], [0.105, 1.35], [0.108, 1.353], [0.062, 1.41], [0.062, 1.66], [0.1, 1.74], [0.1, tips], [0.094, tips], [0.094, 1.745], [0.058, 1.665]], { at: v3(x, 0, z), seg: 24 });
    if (fine) {
      for (let i = 0; i < 12; i++) {
        const a = (i * TAU) / 12;
        const f = box(parent, steel, 0.052, 0.03, 0.004, x + Math.cos(a) * 0.066, tips + 0.012, z + Math.sin(a) * 0.066, { r: 0 });
        f.rotation.y = -a;
      }
      for (let i = 0; i < 3; i++) {
        const a = (i * TAU) / 3 + 0.4;
        bar(parent, steel, v3(x + Math.cos(a) * 0.034, y + 0.44, z + Math.sin(a) * 0.034), v3(x + Math.cos(a) * 0.062, 1.42, z + Math.sin(a) * 0.062), 0.006, 6);
      }
    }
    turned(parent, steel, [[0, tips + 0.006], [0.042, tips + 0.006], [0.042, tips + 0.03], [0, tips + 0.045]], { at: v3(x, 0, z), seg: 18 });
  }
}

/** A thermocouple head on a welded half-coupling. */
function thermocouple(parent: THREE.Object3D, az: number, y: number) {
  const n = onShell(parent, az, y);
  const R = FLARE.radius;
  cyl(n, mats.steel(), 0.026, 0.09, 0, 0, R + 0.04, { axis: "z", seg: facets(14) });
  cyl(n, mats.steel(), 0.011, 0.12, 0, 0, R + 0.13, { axis: "z", seg: 10 });
  cyl(n, mats.galv(), 0.045, 0.075, 0, 0, R + 0.21, { axis: "z", seg: facets(18) });
  cyl(n, mats.galv(), 0.05, 0.02, 0, 0, R + 0.257, { axis: "z", seg: facets(18) });
  cyl(n, mats.steel(), 0.009, 0.42, 0, 0, R - 0.2, { axis: "z", seg: 8 });
}

function* flareStatic(frame: THREE.Group, skin: THREE.Group, side: THREE.Group, liner: THREE.Group, sideLiner: THREE.Group, blanket: THREE.Material): Generator<void, void> {
  const { radius: R, height: H, plate: t, blanket: b, course, cut, opening: o, gas } = FLARE;
  const shell = flareShell();
  const galv = mats.galv();
  const yellow = plantMats.handrail();
  const steel = mats.steel();

  // Pad, base ring, gussets and anchor bolts.
  prism(frame, mats.concrete(), [[-2.3, -2.3], [2.3, -2.3], [2.3, 2.3], [-2.3, 2.3]], 0.34, "xz", -FLARE.pad + 0.02 - 0.04, { bevel: 0.02 });
  turned(frame, shell, wall(R - 0.09, R + 0.11, 0, 0.022), { seg: 96 });
  for (let i = 0; i < 24; i++) {
    const n = onShell(frame, ((i + 0.5) * TAU) / 24);
    if (fine) for (const x of [-0.055, 0.055]) plate(n, shell, [v3(x, 0.022, R), v3(x, 0.022, R + 0.1), v3(x, 0.07, R + 0.1), v3(x, 0.2, R)], 0.008);
    if (fine) cyl(n, galv, 0.013, 0.11, 0, 0.06, R + 0.068, { seg: 8 });
    if (fine) cyl(n, galv, 0.023, 0.022, 0, 0.034, R + 0.068, { seg: 6 });
  }
  yield;

  // The lower band, whole all the way round, broken only by the dampers.
  const half = o.width / 2 / R;
  turned(skin, shell, wall(R - t, R, 0.02, o.low), { seg: 96 });
  turned(skin, shell, wall(R - t, R, o.high, cut.low), { seg: 96 });
  turned(liner, blanket, wall(R - t - b, R - t - 0.001, o.high + 0.03, cut.low), { seg: 72 });
  for (let i = 0; i < 4; i++) {
    const from = FLARE.dampers[i]! + half;
    turned(skin, shell, wall(R - t, R, o.low, o.high), { from, sweep: Math.PI / 2 - 2 * half, seg: 96 });
    damperFrame(skin, FLARE.dampers[i]!);
  }
  // Above it: the fixed side, the side that comes off, and the whole courses at the top.
  shellPart(skin, liner, blanket, cut.from + cut.sweep, TAU - cut.sweep, cut.low, cut.high);
  shellPart(side, sideLiner, blanket, cut.from, cut.sweep, cut.low, cut.high);
  shellPart(skin, liner, blanket, 0, TAU, cut.high, H - 0.012);
  // Rim: the blanket is turned over the top and held by a stainless band.
  turned(skin, plantMats.stainless(), [[R - t - b - 0.004, H - 0.09], [R - t - b - 0.001, H - 0.09], [R - t - b, H], [R + 0.004, H], [R + 0.004, H - 0.07], [R + 0.007, H - 0.07], [R + 0.007, H + 0.006], [R - t - b - 0.004, H + 0.006]], { seg: 72 });
  yield;

  // Weld beads: round the shell at every course, up each of a course's two plates, staggered course by course.
  const bead = (into: THREE.Object3D, y: number, from: number, turn: number) => turned(into, shell, [[R - 0.001, y - 0.009], [R + 0.004, y - 0.004], [R + 0.004, y + 0.004], [R - 0.001, y + 0.009]], { from, sweep: turn, seg: 96 });
  for (let c = 1; c < 5 && fine; c++) {
    const y = c * course;
    if (y < cut.high - 0.01) {
      bead(skin, y, cut.from + cut.sweep, TAU - cut.sweep);
      bead(side, y, cut.from, cut.sweep);
    } else bead(skin, y, 0, TAU);
  }
  if (fine)
    for (let c = 0; c < 5; c++)
      for (const k of [0, 1]) {
        const a = (c * 47 + 20 + k * 180) * DEG;
        const y0 = c ? c * course : cut.low;
        const inCut = a % TAU > cut.from && a % TAU < cut.from + cut.sweep && y0 < cut.high - 0.01;
        const n = onShell(inCut ? side : skin, a);
        box(n, shell, 0.016, Math.min((c + 1) * course, H - 0.02) - y0, 0.007, 0, (y0 + Math.min((c + 1) * course, H - 0.02)) / 2, R + 0.001, { r: 0.002 });
      }
  // Rolled-angle stiffeners at the platform and under the rim.
  for (const y of [cut.high + 0.03, H - 0.35]) turned(skin, shell, [[R, y], [R + 0.075, y], [R + 0.075, y + 0.008], [R + 0.008, y + 0.008], [R + 0.008, y + 0.075], [R, y + 0.075]], { seg: 96 });
  // Lifting lugs.
  for (const a of [70, 250]) {
    const n = onShell(skin, a * DEG, H - 0.62);
    prism(n, shell, [[R, -0.12], [R + 0.13, -0.03], [R + 0.13, 0.06], [R, 0.12]], 0.025, "zy", 0, { bevel: 0.003 });
  }

  // Door into the base, between the two front dampers.
  const door = onShell(skin, Math.PI / 2, (o.low + o.high) / 2);
  box(door, shell, 0.62, 0.76, 0.03, 0, 0, R + 0.012, { r: 0.012 });
  box(door, shell, 0.52, 0.66, 0.03, 0, 0, R + 0.04, { r: 0.05, seg: 3 });
  if (fine) {
    for (let i = 0; i < 14; i++) {
      const p = i < 4 ? [-0.21 + i * 0.14, 0.33] : i < 8 ? [-0.21 + (i - 4) * 0.14, -0.33] : [i % 2 ? 0.265 : -0.265, -0.2 + Math.floor((i - 8) / 2) * 0.2];
      cyl(door, galv, 0.012, 0.02, p[0]!, p[1]!, R + 0.06, { axis: "z", seg: 6 });
    }
    for (const x of [-0.14, 0.14]) tube(door, steel, [v3(x, -0.1, R + 0.05), v3(x, -0.08, R + 0.1), v3(x, 0.08, R + 0.1), v3(x, 0.1, R + 0.05)], 0.009, { seg: 14 });
  }
  yield;

  const deckY = cut.high + 0.1;
  cagedLadder(frame, yellow, -24 * DEG, R, deckY);

  // Platform: grating on knee braces, handrail and toe board, and the two sample ports a quarter turn apart.
  const [p0, p1] = [-12 * DEG, 118 * DEG];
  const outer = R + 1.0;
  turned(frame, mats.grate(), wall(R + 0.03, outer, deckY - 0.035, deckY), { from: p0, sweep: p1 - p0, seg: 64 });
  turned(frame, yellow, wall(outer, outer + 0.008, deckY - 0.1, deckY + 0.1), { from: p0, sweep: p1 - p0, seg: 64 });
  for (let i = 0; i <= 5; i++) {
    const n = onShell(frame, p0 + ((p1 - p0) * i) / 5);
    beam(n, yellow, v3(0, deckY - 0.07, R), v3(0, deckY - 0.07, outer), 0.05, 0.07);
    beam(n, yellow, v3(0, deckY - 0.95, R + 0.01), v3(0, deckY - 0.1, outer - 0.12), 0.05, 0.05);
    box(n, shell, 0.12, 0.2, 0.012, 0, deckY - 0.95, R + 0.006, { r: 0.003 });
  }
  const edge = (a: number, r = outer - 0.02) => v3(Math.cos(a) * r, deckY, Math.sin(a) * r);
  const steps = fine ? 9 : 4;
  rail(frame, yellow, [edge(p0, R + 0.1), ...Array.from({ length: steps + 1 }, (_, i) => edge(p0 + ((p1 - p0) * i) / steps)), edge(p1, R + 0.1)].slice(1), { h: 1.07, posts: 1.3, r: 0.02 });
  for (const a of [5 * DEG, 95 * DEG]) {
    const n = onShell(skin, a, deckY + 1.1);
    cyl(n, shell, 0.057, 0.17, 0, 0, R + 0.08, { axis: "z", seg: facets(24) });
    flanges(n, shell, v3(0, 0, R + 0.19), v3(0, 0, 1), 0.057, { blind: true });
    if (fine) turned(along(n, v3(0, 0, R + 0.002), v3(0, 0, 1)), shell, wall(0.05, 0.12, 0, 0.008), { seg: 24 });
  }
  // Lamp over the platform.
  const lampAt = onShell(frame, p1 - 0.12, deckY);
  bar(lampAt, galv, v3(0, 1.07, outer - 0.02), v3(0, 2.15, outer - 0.02), 0.021, 8);
  lamp(lampAt, mats.dark(), mats.reflector(), 0, 2.15, outer - 0.1, { w: 0.26, h: 0.12, d: 0.14, yaw: Math.PI, pitch: 0.6 });
  yield;

  // Three thermocouples, one above another, and the conduit that ties them to the junction box.
  const ta = 168 * DEG;
  for (const y of [2 * course + 0.35, 3 * course + 0.2, 4 * course + 1.35]) thermocouple(skin, ta, y);
  const c = onShell(skin, ta + 0.09);
  bar(c, galv, v3(0, 1.8, R + 0.045), v3(0, 4 * course + 1.35, R + 0.045), 0.0135, facets(10));
  for (let y = 2.4; y < 11; y += fine ? 1.2 : 20) box(c, galv, 0.07, 0.02, 0.045, 0, y, R + 0.025, { r: 0.002 });
  for (const y of [2 * course + 0.35, 3 * course + 0.2, 4 * course + 1.35]) tube(c, mats.hose(), [v3(0, y - 0.12, R + 0.045), v3(0.05, y - 0.05, R + 0.14), v3(0.12, y - 0.045, R + 0.21)], 0.009, { seg: 8, radial: 6 });
  box(c, mats.galv(), 0.34, 0.42, 0.17, 0, 1.6, R + 0.13, { r: 0.012 });
  if (fine) {
    box(c, mats.galv(), 0.31, 0.39, 0.012, 0, 1.6, R + 0.222, { r: 0.004 });
    for (const y of [1.46, 1.74]) box(c, mats.black(), 0.025, 0.05, 0.02, 0.165, y, R + 0.215, { r: 0.004 });
  }

  // Flame scanner: a sight tube slanting down at the burner tips, with its purge line.
  const uv = onShell(skin, 24 * DEG, FLARE.tips + 0.42);
  const aim = v3(0, -0.42, -0.9).normalize();
  bar(uv, steel, v3(0, 0, R - 0.1), v3(0, 0, R - 0.1).addScaledVector(aim, -0.42), 0.027, facets(16));
  const head = v3(0, 0, R - 0.1).addScaledVector(aim, -0.55);
  bar(uv, plantMats.safety(), v3(0, 0, R - 0.1).addScaledVector(aim, -0.4), head, 0.045, facets(20), undefined, false);
  tube(uv, mats.hose(), [head, head.clone().addScaledVector(aim, -0.07), head.clone().add(v3(0.09, -0.22, 0.03)), v3(0.17, -0.5, R + 0.045)], 0.009, { seg: 16, radial: 6 });
  bar(uv, galv, v3(0.17, -0.48, R + 0.035), v3(0.17, -FLARE.tips - 0.36, R + 0.035), 0.0135, facets(10));
  for (const y of [-0.62, -1.35, -2.05]) box(uv, galv, 0.07, 0.02, 0.04, 0.17, y, R + 0.02, { r: 0.002 });

  // Pilot: a small premix burner that reaches the nearest main burner, its propane line, regulator and igniter box.
  const pa = 196 * DEG;
  const pl = onShell(skin, pa, FLARE.tips - 0.16);
  flanges(pl, shell, v3(0, 0, R + 0.07), v3(0, 0, 1), 0.045, { blind: true });
  cyl(pl, shell, 0.045, 0.08, 0, 0, R + 0.03, { axis: "z", seg: facets(20) });
  bar(pl, plantMats.stainless(), v3(0, 0, R + 0.1), v3(0, 0, R - 0.36), 0.019, facets(12));
  bar(pl, plantMats.stainless(), v3(0, 0, R - 0.34), v3(0, 0.15, R - 0.4), 0.027, facets(12));
  pipe(pl, copperMat, [v3(0, 0, R + 0.1), v3(0, 0, R + 0.2), v3(0.12, 0, R + 0.2), v3(0.12, -1.5, R + 0.2)], 0.0085, { bend: 0.03, radial: 10 });
  cyl(pl, plantMats.gasPipe(), 0.05, 0.05, 0.12, -0.55, R + 0.2, { seg: facets(20) });
  cyl(pl, plantMats.gasPipe(), 0.028, 0.06, 0.12, -0.55, R + 0.25, { axis: "z", seg: facets(14) });
  box(pl, plantMats.safety(), 0.2, 0.26, 0.13, -0.24, 0.02, R + 0.08, { r: 0.012 });
  tube(pl, mats.hose(), [v3(-0.14, 0, R + 0.1), v3(-0.08, 0.03, R + 0.15), v3(-0.02, 0.02, R + 0.1)], 0.008, { seg: 10, radial: 6 });
  yield;

  // The gas train outside: pipe, arrester, the slam-shut valve, the hand valve, taps, and saddles to stand on.
  const pip = plantMats.gasPipe();
  const X = v3(1, 0, 0);
  const x0 = gas.inlet;
  pipe(frame, pip, [v3(x0, gas.y, 0), v3(-3.02, gas.y, 0)], gas.radius);
  pipe(frame, pip, [v3(-2.1, gas.y, 0), v3(-R + 0.03, gas.y, 0)], gas.radius);
  turned(skin, shell, wall(gas.radius, gas.radius + 0.13, -0.004, 0.012), { axis: "x", at: v3(-R - 0.012, gas.y, 0), seg: 32 });
  flanges(frame, pip, v3(x0 + 0.03, gas.y, 0), X, gas.radius, { single: true });
  flanges(frame, pip, v3(-1.86, gas.y, 0), X, gas.radius);
  // Flame arrester: reducers into a drum that holds the crimped-foil element, drawn together by long studs.
  const fa = node(frame, -2.55, gas.y, 0);
  turned(fa, plantMats.iron(), [[gas.radius, -0.46], [gas.radius + 0.012, -0.46], [0.3, -0.18], [0.36, -0.18], [0.36, -0.145], [0.31, -0.145], [0.31, 0.145], [0.36, 0.145], [0.36, 0.18], [0.3, 0.18], [gas.radius + 0.012, 0.46], [gas.radius, 0.46]], { axis: "x", seg: 48 });
  for (const s of [-1, 1]) flanges(frame, pip, v3(-2.55 + s * 0.47, gas.y, 0), X, gas.radius);
  for (let i = 0; i < (fine ? 12 : 4); i++) {
    const a = (i * TAU) / 12;
    cyl(fa, galv, 0.0095, 0.44, 0, Math.cos(a) * 0.336, Math.sin(a) * 0.336, { axis: "x", seg: 6 });
    if (fine) for (const s of [-1, 1]) cyl(fa, galv, 0.017, 0.018, s * 0.189, Math.cos(a) * 0.336, Math.sin(a) * 0.336, { axis: "x", seg: 6 });
  }
  if (fine) for (const s of [-1, 1]) gauge(frame, v3(-2.55 + s * 0.62, gas.y + gas.radius, 0), UP, v3(0, 0, 1), s > 0 ? 0.42 : 0.48);
  yield;
  // Slam-shut valve: the body and yoke stand still; the crank and cylinder rod are set by `valve`.
  butterfly(frame, pip, v3(-3.5, gas.y, 0), X, gas.radius, UP);
  box(frame, mats.galv(), 0.2, 0.012, 0.16, -3.5, gas.y + gas.radius + 0.17, 0, { r: 0.003 });
  // Hand valve with a worm-gear operator.
  butterfly(frame, pip, v3(-4.3, gas.y, 0), X, gas.radius, UP);
  const op = node(frame, -4.3, gas.y + gas.radius + 0.2, 0);
  box(op, plantMats.iron(), 0.15, 0.09, 0.13, 0, 0, 0.01, { r: 0.02 });
  bar(op, steel, v3(0.04, 0, 0.06), v3(0.04, 0, 0.2), 0.01, 8);
  handwheel(node(op, 0.04, 0, 0.2, { rx: Math.PI / 2 }), mats.red(), 0.13, 3);
  if (fine) {
    gauge(frame, v3(-4.68, gas.y + gas.radius, 0), UP, v3(0, 0, 1), 0.36);
    ballValve(frame, v3(-3.9, gas.y - gas.radius - 0.08, 0), UP, 0.0135);
    bar(frame, steel, v3(-3.9, gas.y - gas.radius, 0), v3(-3.9, gas.y - gas.radius - 0.17, 0), 0.0135, 8);
  }
  yield;
  for (const x of [-4.72, -3.1, -2.02]) {
    turned(frame, galv, [[gas.radius, -0.05], [gas.radius + 0.008, -0.05], [gas.radius + 0.008, 0.05], [gas.radius, 0.05]], { axis: "x", from: Math.PI / 2, sweep: Math.PI, at: v3(x, gas.y, 0), seg: 32 });
    const foot = x < -2.3 ? -FLARE.pad : 0;
    box(frame, galv, 0.09, gas.y - gas.radius - foot, 0.09, x, (gas.y - gas.radius + foot) / 2, 0, { r: 0.004 });
    box(frame, galv, 0.24, 0.012, 0.24, x, foot + 0.012, 0, { r: 0.002 });
    if (x < -2.3) box(frame, mats.concrete(), 0.45, 0.24, 0.45, x, -FLARE.pad - 0.06, 0, { r: 0.02 });
  }
}

export function makeFlare(o: { light?: boolean } = {}): Flare {
  return atOnce(flaring(o));
}
/** Built in steps, for a page that has something else to do: 30 to 60 ms on a phone at once. */
export function* flaring(o: { light?: boolean } = {}): Generator<void, Flare> {
  return yield* detailing(!o.light, flareSteps(o));
}
function* flareSteps(o: { light?: boolean }): Generator<void, Flare> {
  const group = new THREE.Group();
  group.name = "flare";
  const body = new THREE.Group();
  body.position.y = FLARE.pad;
  group.add(body);
  const frame = new THREE.Group();
  const skin = new THREE.Group();
  const side = new THREE.Group();
  const liner = new THREE.Group();
  const sideLiner = new THREE.Group();
  // The lining's blanket, made ahead of it.
  yield* blanketing();
  const heat = lining();
  yield* flareStatic(frame, skin, side, liner, sideLiner, heat.mat);
  if (fine) yield* burnerSet(frame);
  yield;
  function* into(to: THREE.Object3D, ...from: THREE.Group[]): Generator<void, THREE.Group> {
    const all = new THREE.Group();
    all.add(...from);
    const b = yield* finishing(all, PLANT_WEAR);
    to.add(b);
    return b;
  }
  yield* into(body, frame, skin, liner);
  yield;
  const off = yield* into(body, side, sideLiner);
  yield;

  // Damper blades: airfoil slats on pins, all cranked by one bar.
  const { opening: op, radius: R } = FLARE;
  const pitch = (op.high - op.low) / op.blades;
  const slat = new THREE.Group();
  const m = mats.galv();
  prism(slat, m, [[-pitch * 0.53, 0], [-pitch * 0.2, 0.009], [pitch * 0.2, 0.009], [pitch * 0.53, 0], [pitch * 0.2, -0.009], [-pitch * 0.2, -0.009]], op.width - 0.012, "zy", 0, { bevel: 0 });
  cyl(slat, mats.steel(), 0.009, op.width + 0.13, 0, 0, 0, { axis: "x", seg: 10 });
  const arm = 0.06;
  if (fine) {
    box(slat, mats.steel(), 0.008, 0.024, arm + 0.03, -op.width / 2 - 0.075, 0, arm / 2, { r: 0.002 });
    cyl(slat, mats.steel(), 0.007, 0.03, -op.width / 2 - 0.08, 0, arm, { axis: "x", seg: 8 });
  }
  const slats = repeat(slat, 4 * op.blades, { mud: 0.4, dust: 0.5, mudTop: 1, mudBottom: -1 });
  const link = new THREE.Group();
  box(link, mats.steel(), 0.007, op.high - op.low + 0.02, 0.024, 0, 0, 0, { r: 0.002 });
  const links = repeat(link, 4, { mud: 0.3, dust: 0.3 });
  body.add(slats.group);
  if (fine) body.add(links.group);
  yield;

  // Slam-shut actuator: a spring-loaded cylinder that pulls a crank on the valve stem.
  const { gas } = FLARE;
  const act = v3(-3.5, gas.y + gas.radius + 0.21, 0);
  const crank = new THREE.Group();
  cyl(crank, mats.steel(), 0.014, 0.1, 0, -0.02, 0, { seg: 12 });
  cyl(crank, plantMats.safety(), 0.035, 0.022, 0, 0, 0, { seg: facets(20) });
  box(crank, plantMats.safety(), 0.028, 0.014, 0.15, 0, 0, 0.075, { r: 0.004 });
  cyl(crank, mats.steel(), 0.009, 0.05, 0, 0.012, 0.13, { seg: 10 });
  // A flag on the stem shows how the disc stands: along the pipe is open.
  box(crank, faceMat, 0.012, 0.05, 0.14, 0, 0.055, 0, { r: 0.003 });
  const crankMesh = finish(crank);
  crankMesh.position.copy(act);
  const can = new THREE.Group();
  const canLen = 0.42;
  turned(can, plantMats.safety(), [[0, 0], [0.07, 0], [0.075, 0.01], [0.075, canLen - 0.01], [0.07, canLen], [0, canLen]], { seg: 28 });
  for (const y of [0.02, canLen * 0.55, canLen - 0.02]) turned(can, mats.dark(), wall(0.074, 0.083, y - 0.01, y + 0.01), { seg: 28 });
  cyl(can, mats.steel(), 0.012, 0.05, 0, -0.02, 0, { axis: "y", seg: 10 });
  const rod = new THREE.Group();
  cyl(rod, mats.chrome(), 0.0105, 0.4, 0, -0.2, 0, { seg: 12 });
  box(rod, mats.steel(), 0.034, 0.05, 0.03, 0, 0, 0, { r: 0.004 });
  const canMesh = finish(can);
  const rodMesh = finish(rod);
  // The can swings on a pivot at the end of a bracket along the pipe.
  const pivot = act.clone().add(v3(-0.62, 0.014, 0.1));
  const bracket = new THREE.Group();
  beam(bracket, mats.galv(), act.clone().add(v3(0, -0.035, 0)), v3(pivot.x, act.y - 0.035, pivot.z), 0.06, 0.012);
  cyl(bracket, mats.steel(), 0.012, 0.12, pivot.x, pivot.y - 0.02, pivot.z, { seg: 10 });
  if (fine) body.add(crankMesh, canMesh, rodMesh, finish(bracket));
  yield;

  // The flame and the haze draw with the worn paint's noise: made here in steps, if the job grime() started has not
  // made it yet.
  yield* noising();
  const flame = flameVolume(R - FLARE.plate - FLARE.blanket - 0.02);
  flame.mesh.position.y = FLARE.tips;
  const haze = shimmer(R * 0.95, 7);
  haze.mesh.position.y = FLARE.height;
  body.add(flame.mesh);
  if (fine) body.add(haze.mesh);

  const state: FlareState = { dampers: 0.35, valve: 1, burn: { height: 3.6, kelvin: 1150, flow: 0.8, speed: 8 } };
  const m4 = new THREE.Matrix4();
  const q = new THREE.Quaternion();
  const p = new THREE.Vector3();
  const one = new THREE.Vector3(1, 1, 1);
  const frames = FLARE.dampers.map((az) => new THREE.Matrix4().makeRotationY(Math.PI / 2 - az));
  const apply = () => {
    // Shut, a blade stands on edge and laps the next; open, it lies flat to the air. Its outer edge hangs, to shed rain.
    const a = (1 - clamp01(state.dampers)) * 84 * DEG;
    q.setFromAxisAngle(new THREE.Vector3(1, 0, 0), a);
    const z = R + 0.15;
    for (let d = 0; d < 4; d++) {
      for (let i = 0; i < op.blades; i++) slats.set(d * op.blades + i, m4.compose(p.set(0, op.low + (i + 0.5) * pitch, z), q, one).premultiply(frames[d]!));
      links.set(d, m4.makeTranslation(-op.width / 2 - 0.09, (op.low + op.high) / 2 - arm * Math.sin(a), z + arm * Math.cos(a)).premultiply(frames[d]!));
    }
    slats.done();
    links.done();
    const turn = -45 * DEG + clamp01(state.valve) * 90 * DEG;
    crankMesh.rotation.y = turn;
    const pin = act.clone().add(v3(Math.sin(turn) * 0.13, 0.014, Math.cos(turn) * 0.13));
    const dir = pin.clone().sub(pivot).normalize();
    canMesh.position.copy(pivot);
    canMesh.quaternion.setFromUnitVectors(UP, dir);
    rodMesh.position.copy(pin);
    rodMesh.quaternion.copy(canMesh.quaternion);
    flame.set(state.burn);
    haze.set(state.burn);
    heat.set(state.burn);
  };
  apply();
  return {
    group,
    ports: { inlet: { at: v3(gas.inlet, gas.y + FLARE.pad, 0), dir: v3(1, 0, 0) } },
    set(s) {
      Object.assign(state, s, s.burn ? { burn: { ...state.burn, ...s.burn } } : {});
      apply();
    },
    tick(t) {
      flame.tick(t);
      haze.tick(t);
    },
    open(on) {
      off.visible = !on;
    },
  };
}

/* ════════════════════════ Blower skid ════════════════════════ */

export const SKID = {
  length: 20 * FOOT,
  width: 10 * FOOT,
  deck: 0.26,
  /** The blower's shaft line. */
  shaft: { y: 1.04, z: 0.42 },
  stages: 4,
  impeller: { radius: 10 * INCH, eye: 0.115, pitch: 0.15 },
  /** The section cut through blower, motor and coupling guard: from just past the nozzles round to below the middle. */
  cut: { from: 30 * DEG, sweep: 112 * DEG },
  pot: { x: -2.25, z: -0.5, radius: 15 * INCH, low: 0.98, high: 2.62 },
  main: 5.375 * INCH,
  out: 4.3125 * INCH,
} as const;

export interface BlowerSkid {
  group: THREE.Group;
  /** Turns shaft, impellers, coupling and motor rotor together, radians. */
  set(s: { shaft: number }): void;
  /** Opens the blower, the motor and the knock-out pot. */
  open(on: boolean): void;
  ports: { inlet: { at: V3; dir: V3 }; outlet: { at: V3; dir: V3 } };
}

/** One curved vane between two radii, `lean` radians from the tangent at each end, standing from x0 to x1. Backward for a shaft turning forward about +x. */
function vane(parent: THREE.Object3D, mat: THREE.Material, r0: number, r1: number, lean0: number, lean1: number, start: number, x0: (r: number) => number, x1: number, sense = 1, t = 0.0032) {
  const n = fine ? 9 : 4;
  const pts: { y: number; z: number; r: number }[] = [];
  let a = start;
  for (let i = 0; i <= n; i++) {
    const r = r0 + ((r1 - r0) * i) / n;
    if (i) {
      const rm = r - (r1 - r0) / n / 2;
      const lean = lean0 + ((lean1 - lean0) * (i - 0.5)) / n;
      a -= (sense * ((r1 - r0) / n)) / (rm * Math.tan(lean));
    }
    pts.push({ y: Math.cos(a) * r, z: Math.sin(a) * r, r });
  }
  const pos: number[] = [];
  const nrm: number[] = [];
  /** A quad; `ends` are the two points whose blade normals shade it, and `face` the side they are on. Without them it is flat. */
  const quad = (p: V3, q: V3, r: V3, s: V3, ends?: [number, number, number, number], face = 1) => {
    const flat = q.clone().sub(p).cross(r.clone().sub(p)).normalize();
    const of = (k: number) => (ends ? v3(0, side[ends[k]!]![0], side[ends[k]!]![1]).multiplyScalar((face * 2) / t) : flat);
    for (const [v, k] of [[p, 0], [q, 1], [r, 2], [p, 0], [r, 2], [s, 3]] as const) {
      const w = of(k);
      pos.push(v.x, v.y, v.z);
      nrm.push(w.x, w.y, w.z);
    }
  };
  const side = pts.map((p, i) => {
    const [u, w] = [pts[Math.max(0, i - 1)]!, pts[Math.min(n, i + 1)]!];
    const l = Math.hypot(w.y - u.y, w.z - u.z);
    return [(-(w.z - u.z) / l) * (t / 2), ((w.y - u.y) / l) * (t / 2)] as const;
  });
  const at = (i: number, x: number, s: number) => v3(x, pts[i]!.y + side[i]![0] * s, pts[i]!.z + side[i]![1] * s);
  for (let i = 0; i < n; i++) {
    const [lo, hi] = [x0(pts[i]!.r), x0(pts[i + 1]!.r)];
    quad(at(i, lo, 1), at(i + 1, hi, 1), at(i + 1, x1, 1), at(i, x1, 1), [i, i + 1, i + 1, i]);
    quad(at(i, x1, -1), at(i + 1, x1, -1), at(i + 1, hi, -1), at(i, lo, -1), [i, i + 1, i + 1, i], -1);
    quad(at(i, lo, -1), at(i + 1, hi, -1), at(i + 1, hi, 1), at(i, lo, 1));
  }
  quad(at(n, x0(r1), 1), at(n, x0(r1), -1), at(n, x1, -1), at(n, x1, 1));
  quad(at(0, x1, 1), at(0, x1, -1), at(0, x0(r0), -1), at(0, x0(r0), 1));
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(nrm, 3));
  const m = new THREE.Mesh(g, mat);
  parent.add(m);
  return m;
}

/** A closed impeller, its eye towards −x. Part of the front shroud is cut away so the vanes show. */
function impeller(parent: THREE.Object3D, x: number, o: { radius: number; eye: number; hub: number; width: number; vanes: number; mat: THREE.Material; bore?: number; window?: boolean }) {
  const { radius: R, eye, hub, width: w, mat } = o;
  const g = node(parent, x, 0, 0);
  const bore = o.bore ?? 0;
  const front = (r: number) => -w + (w * 0.42 * (r - eye)) / (R - eye);
  turned(g, mat, [[bore, 0.012], [bore, -w * 0.9], [hub, -w * 0.9], [hub * 1.12, -w * 0.45], [hub * 1.6, 0], [R, 0], [R, 0.004], [hub * 1.6, 0.005], [hub * 1.3, 0.012]], { axis: "x", seg: 64 });
  const shroud: Loop = [[eye, -w - 0.02], [eye + 0.005, -w - 0.02], [eye + 0.008, -w - 0.003], [R, front(R) - 0.003], [R, front(R)], [eye + 0.006, -w], [eye, -w - 0.004]];
  turned(g, mat, shroud, { axis: "x", seg: 64, ...(o.window ? { from: 165 * DEG, sweep: TAU - 160 * DEG, cut: cutMat } : {}) });
  for (let i = 0; i < o.vanes; i++) vane(g, mat, eye * 1.04, R * 0.995, 30 * DEG, 46 * DEG, (i * TAU) / o.vanes, front, 0.001);
  return g;
}
export { impeller, vane };

interface Machine {
  whole: THREE.Group;
  shell: THREE.Group;
  piece: THREE.Group;
  rotor: THREE.Group;
}
/** The blower and its motor on one shaft line along x, as fixed body, removable piece and rotor. */
function* blower(): Generator<void, Machine> {
  const shell = new THREE.Group();
  const piece = new THREE.Group();
  const whole = new THREE.Group();
  const rotor = new THREE.Group();
  const body = plantMats.iron();
  const { from, sweep: turn } = SKID.cut;
  const pitch = SKID.impeller.pitch;
  const x0 = -0.72;
  const x1 = x0 + SKID.stages * pitch;
  /** The same section, part fixed and part removable. */
  const both = (mat: THREE.Material, loop: Loop, seg = 64, cut: THREE.Material = cutMat) => {
    turned(shell, mat, loop, { axis: "x", from: from + turn, sweep: TAU - turn, seg, cut });
    turned(piece, mat, loop, { axis: "x", from, sweep: turn, seg, cut });
  };
  const steel = mats.steel();

  // Inlet head: end wall, gas chamber and the bearing bracket cast on its outside.
  both(body, [[0.075, x0 - 0.27], [0.11, x0 - 0.27], [0.16, x0 - 0.235], [0.33, x0 - 0.225], [0.385, x0 - 0.19], [0.385, x0 - 0.035], [0.44, x0 - 0.03], [0.44, x0], [0.13, x0], [0.13, x0 - 0.018], [0.345, x0 - 0.022], [0.355, x0 - 0.05], [0.355, x0 - 0.175], [0.32, x0 - 0.2], [0.15, x0 - 0.208], [0.075, x0 - 0.23]]);
  for (let i = 0; i < SKID.stages; i++) {
    const x = x0 + i * pitch;
    // Stage ring with a rib at each joint.
    both(body, [[0.3, x], [0.44, x], [0.44, x + 0.022], [0.395, x + 0.03], [0.395, x + pitch - 0.03], [0.44, x + pitch - 0.022], [0.44, x + pitch], [0.3, x + pitch], [0.3, x + pitch - 0.012], [0.335, x + pitch - 0.03], [0.335, x + 0.03], [0.3, x + 0.012]]);
    if (i === SKID.stages - 1 || !fine) continue;
    // Diaphragm: gas leaves the wheel, turns round the edge of this disc, and is brought back in by its vanes.
    both(cast, [[0.062, x + 0.094], [0.272, x + 0.094], [0.279, x + 0.099], [0.272, x + 0.104], [0.062, x + 0.104]], 56);
    both(cast, wall(0.128, 0.301, x + pitch - 0.012, x + pitch), 56);
    for (let k = 0; k < 12; k++) {
      const start = (k * TAU) / 12;
      const mid = ((start + 0.35) % TAU) - from;
      vane(mid > 0.02 && mid < turn - 0.02 ? piece : shell, cast, 0.13, 0.262, 78 * DEG, 32 * DEG, start, () => x + 0.104, x + pitch - 0.012, -1, 0.004);
    }
    // Labyrinth at the shaft.
    for (let k = 0; k < 3; k++) both(copperMat, wall(0.0465, 0.062, x + 0.095 + k * 0.0032, x + 0.0966 + k * 0.0032), 32);
  }
  yield;
  // Outlet head.
  both(body, [[0.075, x1 + 0.27], [0.11, x1 + 0.27], [0.16, x1 + 0.235], [0.33, x1 + 0.225], [0.385, x1 + 0.19], [0.385, x1 + 0.035], [0.44, x1 + 0.03], [0.44, x1], [0.355, x1], [0.355, x1 + 0.175], [0.32, x1 + 0.2], [0.15, x1 + 0.208], [0.075, x1 + 0.23]]);
  // Tie rods hold heads and stages together. Those in the removed sector go with it.
  for (let i = 0; i < 16; i++) {
    const a = ((i + 0.5) * TAU) / 16;
    const g = a > from && a < from + turn ? piece : shell;
    const [y, z] = [Math.cos(a) * 0.418, Math.sin(a) * 0.418];
    if (fine) cyl(g, mats.galv(), 0.0095, x1 - x0 + 0.13, (x0 + x1) / 2, y, z, { axis: "x", seg: 8 });
    if (fine) for (const x of [x0 - 0.042, x1 + 0.042]) cyl(g, mats.galv(), 0.0175, 0.018, x, y, z, { axis: "x", seg: 6 });
  }
  yield;
  // Bearing housings with oil cups, sight glasses and a cooling-finned cap.
  for (const s of [-1, 1]) {
    const x = s < 0 ? x0 - 0.33 : x1 + 0.33;
    turned(whole, body, [[0.043, x - 0.07], [0.1, x - 0.07], [0.105, x - 0.05], [0.105, x + 0.05], [0.1, x + 0.07], [0.043, x + 0.07]], { axis: "x", seg: 32 });
    if (fine) for (let i = -2; i <= 2; i++) turned(whole, body, wall(0.1, 0.118, x + i * 0.018 - 0.003, x + i * 0.018 + 0.003), { axis: "x", seg: 32 });
    box(whole, body, 0.09, 0.05, 0.3, x, -0.1, 0, { r: 0.01 });
    for (const z of [-0.09, 0.09]) beam(whole, body, v3(x, -0.08, z), v3(x - s * 0.1, -0.2, z * 1.6), 0.03, 0.05);
    if (fine) {
      cyl(whole, glassTube, 0.022, 0.05, x, 0.02, 0.135, { seg: 16 });
      cyl(whole, copperMat, 0.024, 0.02, x, -0.012, 0.135, { seg: 16 });
      bar(whole, steel, v3(x, -0.03, 0.1), v3(x, -0.03, 0.135), 0.007, 8);
      cyl(whole, steel, 0.012, 0.03, x, 0.12, 0, { seg: 10 });
      // Vibration probe and its lead.
      box(whole, steel, 0.03, 0.04, 0.03, x + 0.035, 0.125, -0.02, { r: 0.004 });
      tube(whole, mats.hose(), [v3(x + 0.035, 0.145, -0.02), v3(x + 0.04, 0.22, -0.08), v3(x + 0.05, 0.05, -0.36), v3(x + 0.05, -0.7, -0.47)], 0.005, { seg: 16, radial: 6 });
    }
  }
  // Feet under both heads.
  const down = SKID.shaft.y - SKID.deck;
  for (const x of [x0 - 0.11, x1 + 0.11])
    for (const z of [-0.27, 0.27]) {
      prism(whole, body, [[-0.075, -0.26], [0.075, -0.26], [0.1, -down + 0.16], [-0.1, -down + 0.16]], 0.05, "xy", z, { bevel: 0.006 }).position.x = x;
      box(whole, body, 0.26, 0.025, 0.16, x, -down + 0.16, z, { r: 0.004 });
      if (fine) for (const k of [-0.09, 0.09]) cyl(whole, mats.galv(), 0.013, 0.05, x + k, -down + 0.18, z, { seg: 6 });
    }

  yield;
  // Rotor: stepped shaft, wheels, sleeves between them, coupling, motor rotor and fan.
  const mx = 0.98;
  const shaftEnd = mx + 0.55;
  turned(rotor, machined, [[0, x0 - 0.42], [0.03, x0 - 0.42], [0.03, x0 - 0.4], [0.04, x0 - 0.4], [0.04, x0 - 0.24], [0.046, x0 - 0.24], [0.046, x1 + 0.24], [0.04, x1 + 0.24], [0.04, x1 + 0.4], [0.03, x1 + 0.4], [0.03, x1 + 0.51], [0, x1 + 0.51]], { axis: "x", seg: 28 });
  for (let i = 0; i < SKID.stages; i++)
    impeller(rotor, x0 + i * pitch + 0.082, { radius: SKID.impeller.radius, eye: SKID.impeller.eye, hub: 0.062, width: 0.052, vanes: 10, mat: wheelMetal, bore: 0.046, window: true });
  const cx = x1 + 0.53;
  for (const s of [-1, 1]) {
    turned(rotor, cast, [[0.03, cx + s * 0.012], [0.082, cx + s * 0.012], [0.082, cx + s * 0.034], [0.052, cx + s * 0.04], [0.052, cx + s * 0.085], [0.03, cx + s * 0.085]], { axis: "x", seg: 36 });
    if (fine) for (let i = 0; i < 6; i++) cyl(rotor, steel, 0.0085, 0.016, cx + s * 0.042, Math.cos((i * TAU) / 6) * 0.068, Math.sin((i * TAU) / 6) * 0.068, { axis: "x", seg: 6 });
  }
  turned(rotor, plantMats.safety(), wall(0.035, 0.076, cx - 0.012, cx + 0.012), { axis: "x", seg: 36 });
  const m0 = mx - 0.14;
  const m1 = mx + 0.22;
  turned(rotor, machined, [[0, cx + 0.02], [0.024, cx + 0.02], [0.024, m0 - 0.1], [0.032, m0 - 0.1], [0.032, m1 + 0.12], [0.022, m1 + 0.12], [0.022, shaftEnd], [0, shaftEnd]], { axis: "x", seg: 24 });
  turned(rotor, laminations, wall(0.032, 0.0985, m0, m1), { axis: "x", seg: 48 });
  if (fine) {
    // Cast cage: end rings with stub blades, and bars that run skewed under the rotor's skin.
    for (const x of [m0, m1]) {
      const s = x === m0 ? -1 : 1;
      turned(rotor, machined, wall(0.06, 0.097, x, x + s * 0.022), { axis: "x", seg: 48 });
      for (let i = 0; i < 9; i++) {
        const a = (i * TAU) / 9;
        const b = box(rotor, machined, 0.035, 0.03, 0.005, x + s * 0.037, Math.cos(a) * 0.08, Math.sin(a) * 0.08, { r: 0 });
        b.rotation.x = a;
      }
    }
    for (let i = 0; i < 28; i++) {
      const a = (i * TAU) / 28;
      bar(rotor, machined, v3(m0, Math.cos(a) * 0.0965, Math.sin(a) * 0.0965), v3(m1, Math.cos(a + 0.2) * 0.0965, Math.sin(a + 0.2) * 0.0965), 0.0032, 5);
    }
  }
  const fx = m1 + 0.2;
  turned(rotor, mats.black(), [[0.022, fx - 0.02], [0.05, fx - 0.02], [0.05, fx + 0.02], [0.022, fx + 0.02]], { axis: "x", seg: 20 });
  for (let i = 0; i < 7; i++) {
    const a = (i * TAU) / 7;
    const b = box(rotor, mats.black(), 0.045, 0.1, 0.005, fx, Math.cos(a) * 0.095, Math.sin(a) * 0.095, { r: 0 });
    b.rotation.x = a;
  }

  yield;
  // Motor: finned frame (NEMA 286TS, 30 hp, two poles), stator, end windings, end bells and fan cowl.
  const motor = plantMats.iron();
  both(motor, wall(0.166, 0.176, m0 - 0.1, m1 + 0.1), 56);
  both(motor, [[0.036, m0 - 0.135], [0.07, m0 - 0.135], [0.09, m0 - 0.118], [0.176, m0 - 0.112], [0.183, m0 - 0.1], [0.166, m0 - 0.1], [0.08, m0 - 0.106], [0.036, m0 - 0.118]], 56);
  both(motor, [[0.036, m1 + 0.135], [0.07, m1 + 0.135], [0.09, m1 + 0.118], [0.176, m1 + 0.112], [0.183, m1 + 0.1], [0.166, m1 + 0.1], [0.08, m1 + 0.106], [0.036, m1 + 0.118]], 56);
  both(laminations, wall(0.1005, 0.165, m0, m1), 56, laminations);
  for (const s of [-1, 1]) {
    const x = s < 0 ? m0 : m1;
    both(copperMat, [[0.112, x], [0.156, x], [0.158, x + s * 0.03], [0.15, x + s * 0.052], [0.126, x + s * 0.056], [0.114, x + s * 0.035]], 56, copperMat);
  }
  if (fine)
    for (let i = 0; i < 40; i++) {
      const a = (i * TAU) / 40;
      if (Math.abs(a - Math.PI) < 0.32 || a < 0.2 || a > TAU - 0.2) continue;
      const f = box(a > from + 0.03 && a < from + turn - 0.03 ? piece : shell, motor, m1 - m0 + 0.17, 0.026, 0.0045, (m0 + m1) / 2, Math.cos(a) * 0.186, Math.sin(a) * 0.186, { r: 0 });
      f.rotation.x = a;
    }
  turned(whole, mats.black(), [[0.186, m1 + 0.1], [0.19, m1 + 0.1], [0.19, m1 + 0.27], [0.17, m1 + 0.29], [0.166, m1 + 0.286], [0.186, m1 + 0.266]], { axis: "x", seg: 40 });
  if (fine) {
    for (let r = 0.03; r < 0.17; r += 0.02) turned(whole, mats.black(), wall(r, r + 0.004, m1 + 0.286, m1 + 0.29), { axis: "x", seg: 32 });
    for (let i = 0; i < 6; i++) bar(whole, mats.black(), v3(m1 + 0.288, Math.cos((i * TAU) / 6) * 0.03, Math.sin((i * TAU) / 6) * 0.03), v3(m1 + 0.288, Math.cos((i * TAU) / 6) * 0.17, Math.sin((i * TAU) / 6) * 0.17), 0.003, 5);
  }
  yield;
  // Terminal box, feet, pedestal and a lifting eye.
  box(whole, motor, 0.17, 0.12, 0.16, (m0 + m1) / 2, 0.04, -0.25, { r: 0.012 });
  box(whole, motor, 0.012, 0.13, 0.17, (m0 + m1) / 2 - 0.09, 0.04, -0.25, { r: 0.004 });
  tube(whole, mats.hose(), [v3((m0 + m1) / 2, -0.02, -0.25), v3((m0 + m1) / 2, -0.3, -0.28), v3((m0 + m1) / 2 + 0.04, -down + 0.3, -0.42), v3((m0 + m1) / 2 + 0.04, -down + 0.06, -0.47)], 0.019, { seg: 20 });
  whole.add(new THREE.Mesh(new THREE.TorusGeometry(0.024, 0.008, 8, 16).translate((m0 + m1) / 2, 0.215, 0), steel));
  const ped = down - 0.178;
  for (const z of [-0.14, 0.14]) box(whole, motor, m1 - m0 + 0.1, 0.05, 0.07, (m0 + m1) / 2, -0.166, z, { r: 0.008 });
  // A welded stand: top and bottom plates, two webs with a hand hole each, and end plates.
  const frameMat = plantMats.shell();
  const [st, sb] = [-0.205, -0.192 - ped + 0.012];
  box(whole, frameMat, m1 - m0 + 0.24, 0.02, 0.42, (m0 + m1) / 2, st + 0.004, 0, { r: 0.003 });
  box(whole, frameMat, m1 - m0 + 0.34, 0.02, 0.5, (m0 + m1) / 2, sb, 0, { r: 0.003 });
  const hole = (cx: number): [number, number][] => Array.from({ length: fine ? 28 : 8 }, (_, i) => {
    const a = (-i * TAU) / (fine ? 28 : 8);
    return [cx + Math.sign(Math.cos(a)) * 0.07 + 0.08 * Math.cos(a), (st + sb) / 2 + 0.08 * Math.sin(a)];
  });
  for (const z of [-0.17, 0.17]) prism(whole, frameMat, [[m0 - 0.08, st], [m1 + 0.08, st], [m1 + 0.12, sb], [m0 - 0.12, sb]], 0.014, "xy", z, { bevel: 0.001, holes: [hole((m0 + m1) / 2)] });
  for (const x of [m0 - 0.06, m1 + 0.06]) box(whole, frameMat, 0.014, st - sb, 0.33, x, (st + sb) / 2, 0, { r: 0.001 });
  if (fine) for (const x of [m0 - 0.02, m1 + 0.02]) for (const z of [-0.155, 0.155]) cyl(whole, mats.galv(), 0.011, 0.03, x, -0.135, z, { seg: 6 });

  yield;
  // Coupling guard: rolled bands and slats you can see through, in safety orange.
  const orange = plantMats.safety();
  for (const x of [cx - 0.14, cx - 0.07, cx, cx + 0.07, cx + 0.14]) turned(whole, orange, wall(0.122, 0.127, x - 0.006, x + 0.006), { axis: "x", from: -125 * DEG, sweep: 250 * DEG, seg: 40 });
  for (let i = 0; i <= 14; i++) {
    const a = (-125 + (250 * i) / 14) * DEG;
    bar(whole, orange, v3(cx - 0.146, Math.cos(a) * 0.1245, Math.sin(a) * 0.1245), v3(cx + 0.146, Math.cos(a) * 0.1245, Math.sin(a) * 0.1245), 0.003, 5);
  }
  for (const s of [-1, 1]) for (const z of [-0.1, 0.1]) beam(whole, orange, v3(cx + s * 0.13, -0.07, z), v3(cx + s * 0.13, -down, z), 0.03, 0.006);
  return { whole, shell, piece, rotor };
}

function knockOutPot(frame: THREE.Object3D, shell: THREE.Object3D, piece: THREE.Object3D) {
  const { x, z, radius: R, low, high } = SKID.pot;
  const m = plantMats.shell();
  const at = v3(x, 0, z);
  const cutFrom = 38 * DEG;
  const turn = 100 * DEG;
  const t = 0.0095;
  const both = (loop: Loop, mat: THREE.Material = m) => {
    turned(shell, mat, loop, { at, from: cutFrom + turn, sweep: TAU - turn, seg: 56, cut: cutMat });
    turned(piece, mat, loop, { at, from: cutFrom, sweep: turn, seg: 56, cut: cutMat });
  };
  both(wall(R - t, R, low, 2.28));
  // Body flange, so the demister can be lifted out.
  turned(frame, m, [[R - t, 2.28], [R + 0.075, 2.28], [R + 0.075, 2.312], [R - t, 2.312]], { at, seg: 56 });
  turned(frame, m, [[R - t, 2.316], [R + 0.075, 2.316], [R + 0.075, 2.348], [R, 2.348], [R, high], [R - t, high]], { at, seg: 56 });
  if (fine)
    for (let i = 0; i < 24; i++) {
      const a = ((i + 0.5) * TAU) / 24;
      const [px, pz] = [x + Math.cos(a) * (R + 0.047), z + Math.sin(a) * (R + 0.047)];
      cyl(frame, mats.galv(), 0.0095, 0.12, px, 2.314, pz, { seg: 6 });
      for (const y of [2.264, 2.364]) cyl(frame, mats.galv(), 0.0165, 0.015, px, y, pz, { seg: 6 });
    }
  // Two-to-one heads.
  const dome = (y: number, s: number): Loop => {
    const out: Loop = [];
    for (let i = 0; i <= 10; i++) out.push([R * Math.cos((i * Math.PI) / 20), y + (s * R * Math.sin((i * Math.PI) / 20)) / 2]);
    for (let i = 10; i >= 0; i--) out.push([(R - t) * Math.cos((i * Math.PI) / 20), y + (s * (R - t) * Math.sin((i * Math.PI) / 20)) / 2]);
    return out;
  };
  turned(frame, m, dome(high, 1), { at, seg: 56 });
  turned(frame, m, dome(low, -1), { at, seg: 56 });
  if (fine) for (const y of [low, high]) turned(frame, m, [[R - 0.001, y - 0.006], [R + 0.003, y], [R - 0.001, y + 0.006]], { at, seg: 56 });
  // Legs.
  for (let i = 0; i < 4; i++) {
    const a = 45 * DEG + (i * TAU) / 4;
    const [px, pz] = [x + Math.cos(a) * (R + 0.02), z + Math.sin(a) * (R + 0.02)];
    box(frame, m, 0.075, low + 0.25 - SKID.deck, 0.075, px, (low + 0.25 + SKID.deck) / 2, pz, { r: 0.004, ry: -a });
    box(frame, m, 0.16, 0.014, 0.16, px, SKID.deck + 0.007, pz, { r: 0.002, ry: -a });
  }
  // Inlet nozzle low on the side, outlet nozzle at the top.
  const r = SKID.main;
  const iy = 1.5;
  pipe(frame, plantMats.gasPipe(), [v3(-SKID.length / 2 - 0.2, iy, z), v3(x - R + 0.03, iy, z)], r);
  turned(frame, m, wall(r, r + 0.09, -0.006, 0.01), { axis: "x", at: v3(x - R + 0.012, iy, z), seg: 32 });
  flanges(frame, plantMats.gasPipe(), v3(-SKID.length / 2 - 0.17, iy, z), v3(1, 0, 0), r, { single: true });
  flanges(frame, plantMats.gasPipe(), v3(x, high + R / 2 + 0.1, z), UP, r);
  cyl(frame, m, r, 0.12, x, high + R / 2 + 0.01, z, { seg: facets(28) });

  // Inside: the deflector that throws the first drops down, the demister on its grid, and the water it has caught.
  const ss = plantMats.stainless();
  plate(frame, ss, [v3(x - 0.14, iy + 0.26, z - 0.22), v3(x - 0.05, iy + 0.02, z - 0.24), v3(x - 0.05, iy + 0.02, z + 0.24), v3(x - 0.14, iy + 0.26, z + 0.22)], 0.006);
  plate(frame, ss, [v3(x - 0.05, iy + 0.02, z - 0.24), v3(x - 0.16, iy - 0.22, z - 0.22), v3(x - 0.16, iy - 0.22, z + 0.22), v3(x - 0.05, iy + 0.02, z + 0.24)], 0.006);
  turned(frame, demister(), wall(0, R - t - 0.003, 1.93, 2.08), { at, seg: 48 });
  for (const y of [1.918, 2.092]) {
    turned(frame, ss, wall(R - t - 0.03, R - t - 0.002, y - 0.006, y + 0.006), { at, seg: 48 });
    if (fine)
      for (let i = -4; i <= 4; i++) {
        const w = Math.sqrt(Math.max(0, (R - t - 0.02) ** 2 - (i * 0.08) ** 2));
        bar(frame, ss, v3(x - w, y, z + i * 0.08), v3(x + w, y, z + i * 0.08), 0.004, 5);
      }
  }
  turned(frame, dirtyWater, [[0, low - 0.1], [R - t - 0.02, low - 0.02], [R - t - 0.002, low], [R - t - 0.002, low + 0.13], [0, low + 0.13]], { at, seg: 48 }).userData.noShadow = true;

  // Level glass between two gauge cocks, a float switch above it, and the drain.
  const ga = 16 * DEG;
  const g = node(frame, x, 0, z, { ry: Math.PI / 2 - ga });
  for (const y of [low + 0.02, low + 0.56]) {
    bar(g, ss, v3(0, y, R - 0.01), v3(0, y, R + 0.1), 0.0105, facets(10));
    cyl(g, ss, 0.021, 0.055, 0, y, R + 0.1, { seg: 6 });
    if (fine) handwheel(node(g, 0, y, R + 0.15, { rx: Math.PI / 2 }), mats.red(), 0.022, 3);
  }
  cyl(g, glassTube, 0.0095, 0.5, 0, low + 0.29, R + 0.1, { seg: facets(14) });
  cyl(g, dirtyWater, 0.007, 0.1, 0, low + 0.08, R + 0.1, { seg: facets(10) });
  for (const k of [-0.022, 0.022]) bar(g, ss, v3(k, low + 0.03, R + 0.1), v3(k, low + 0.55, R + 0.1), 0.003, 5);
  cyl(g, mats.galv(), 0.026, 0.12, 0.2, low + 0.62, R - 0.02, { axis: "z", seg: facets(18) });
  cyl(g, mats.galv(), 0.042, 0.09, 0.2, low + 0.62, R + 0.07, { axis: "z", seg: facets(18) });
  gauge(frame, v3(x + 0.1, high + R / 2 - 0.02, z + 0.08), v3(0, 1, 0.15), v3(0, 0, 1), 0.3);
  const dy = SKID.deck + 0.12;
  pipe(frame, ss, [v3(x, low - R / 2, z), v3(x, dy, z), v3(x, dy, SKID.width / 2 - 0.06)], 0.03, { bend: 0.08 });
  ballValve(frame, v3(x, dy, SKID.width / 2 - 0.35), v3(0, 0, 1), 0.03, false);
}
let knit: THREE.MeshStandardMaterial | undefined;
/** Knitted wire, layer on layer: loops of 0.28 mm wire seen edge on. */
function demister() {
  return knit ?? atOnce(demisting());
}
/** demister(), its texture a few rows a step. Made once, it is found made. */
export function* demisting(): Generator<void, THREE.MeshStandardMaterial> {
  if (knit) return knit;
  const t = yield* relieving(
    128,
    (x, y) => {
      let h = 0;
      for (let k = 0; k < 6; k++) {
        const row = (y * 6 + k * 0.37) % 1;
        const wave = 0.5 + 0.42 * Math.sin((x * (5 + (k % 3)) + k * 0.31) * TAU);
        h = Math.max(h, (1 - Math.min(1, Math.abs(row - wave) * 7)) * (0.55 + 0.09 * k));
      }
      return h;
    },
    3,
  );
  if (knit) return knit;
  for (const m of [t.normal, t.height]) m.repeat.set(9, 9);
  return (knit = new THREE.MeshStandardMaterial({ color: "#c9cdce", metalness: 0.55, roughness: 0.5, map: t.height, normalMap: t.normal }));
}
let checker: THREE.MeshStandardMaterial | undefined;
/** Checker plate: lens-shaped lugs 25 mm long, each at right angles to its neighbors. Its uvs are metres. */
function checkerPlate() {
  return checker ?? atOnce(checkering());
}
/** checkerPlate(), its texture a few rows a step. Made once, it is found made. */
export function* checkering(): Generator<void, THREE.MeshStandardMaterial> {
  if (checker) return checker;
  const t = yield* relieving(
    128,
    (x, y) => {
      let h = 0;
      for (const [cx, cy, a] of [[0.25, 0.25, 1], [0.75, 0.25, -1], [0.25, 0.75, -1], [0.75, 0.75, 1]] as const) {
        const [dx, dy] = [x - cx, y - cy];
        const u = (dx + a * dy) * Math.SQRT1_2;
        const w = (dx - a * dy) * Math.SQRT1_2;
        h = Math.max(h, 1 - smoothstep(0.35, 1, Math.hypot(u / 0.235, w / 0.062)));
      }
      return h;
    },
    2.4,
  );
  if (checker) return checker;
  // Two lugs each way to a tile, 30 mm apart.
  t.normal.repeat.set(1 / 0.06, 1 / 0.06);
  checker = grime(new THREE.MeshStandardMaterial({ color: "#83888a", metalness: 0.62, roughness: 0.48, normalMap: t.normal, normalScale: new THREE.Vector2(1.3, 1.3) }), { mudAmount: 0.45, dustAmount: 0.55, variation: 1.6 });
  return checker;
}
/**
 * A tiling texture from a height between 0 and 1: its slopes as a normal map, and the height itself as shade. 32 rows
 * a step: the demister's and the checker plate's took 12 and 18 ms in bun at once.
 */
function* relieving(S: number, height: (x: number, y: number) => number, depth: number): Generator<void, { normal: THREE.DataTexture; height: THREE.DataTexture }> {
  const h = new Float32Array(S * S);
  for (let j = 0; j < S; j++) {
    if (j % 32 === 31) yield;
    for (let i = 0; i < S; i++) h[j * S + i] = height(i / S, j / S);
  }
  const n = new Uint8Array(S * S * 4);
  const c = new Uint8Array(S * S * 4);
  const at = (x: number, y: number) => h[((y + S) % S) * S + ((x + S) % S)]!;
  for (let j = 0; j < S; j++) {
    if (j % 32 === 31) yield;
    for (let i = 0; i < S; i++) {
      const [dx, dy] = [(at(i - 1, j) - at(i + 1, j)) * depth, (at(i, j - 1) - at(i, j + 1)) * depth];
      const l = Math.hypot(dx, dy, 1);
      n.set([(dx / l) * 127 + 128, (dy / l) * 127 + 128, (1 / l) * 127 + 128, 255], (j * S + i) * 4);
      const k = 40 + 215 * at(i, j);
      c.set([k, k, k, 255], (j * S + i) * 4);
    }
  }
  const tex = (d: Uint8Array, srgb: boolean) => {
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
  return { normal: tex(n, false), height: tex(c, true) };
}
/** A flat plate whose texture runs in metres, top face at y. */
export function sheet(parent: THREE.Object3D, mat: THREE.Material, w: number, d: number, t: number, x: number, y: number, z: number) {
  const g = new THREE.BoxGeometry(w, t, d);
  const [P, N, U] = [g.getAttribute("position"), g.getAttribute("normal"), g.getAttribute("uv")];
  for (let i = 0; i < P.count; i++) {
    const n = Math.abs(N.getX(i)) > 0.5 ? 0 : Math.abs(N.getY(i)) > 0.5 ? 1 : 2;
    U.setXY(i, n === 0 ? P.getZ(i) : P.getX(i), n === 1 ? P.getZ(i) : P.getY(i));
  }
  const m = new THREE.Mesh(g, mat);
  m.position.set(x, y - t / 2, z);
  parent.add(m);
  return m;
}

/** An expansion joint: a rubber bellows with a single arch between flanges, and the rods that limit its stretch. */
function bellows(parent: THREE.Object3D, mat: THREE.Material, at: V3, dir: V3, r: number) {
  const n = along(parent, at, dir);
  const L = 0.11;
  const loop: Loop = [[r - 0.012, -L], [r + 0.012, -L]];
  for (let i = 0; i <= 10; i++) loop.push([r + 0.012 + 0.05 * Math.sin((i * Math.PI) / 10) ** 1.5, -0.055 + i * 0.011]);
  loop.push([r + 0.012, L], [r - 0.012, L]);
  turned(n, mats.black(), loop, { seg: 36 });
  for (const s of [-1, 1]) flanges(parent, mat, at.clone().addScaledVector(dir, s * (L + 0.02)), dir.clone().multiplyScalar(s), r, { single: true });
  for (let i = 0; i < 3; i++) {
    const a = (i * TAU) / 3 + 0.3;
    // Limit rods run between lugs that stand out from the flanges.
    const arm = node(n, 0, 0, 0, { ry: -a });
    cyl(arm, mats.galv(), 0.007, 2 * L + 0.14, r + 0.085, 0, 0, { seg: 8 });
    for (const y of [-1, 1]) {
      box(arm, mat, 0.05, 0.012, 0.034, r + 0.076, y * (L + 0.038), 0, { r: 0.003 });
      if (fine) cyl(arm, mats.galv(), 0.0125, 0.012, r + 0.085, y * (L + 0.05), 0, { seg: 6 });
    }
  }
}

function* skidStatic(g: THREE.Group): Generator<void, void> {
  const { length: L, width: W, deck, shaft, pot, main: r, out: ro } = SKID;
  const paintwork = plantMats.shell();
  const gas = plantMats.gasPipe();
  const X = v3(1, 0, 0);
  const H = 0.2;
  // Wide-flange perimeter, cross-members, checker-plate deck, lifting eyes.
  const beamI = (a: V3, b: V3) => {
    for (const y of [0.012, H - 0.012]) beam(g, paintwork, a.clone().setY(y), b.clone().setY(y), 0.1, 0.012);
    beam(g, paintwork, a.clone().setY(H / 2), b.clone().setY(H / 2), 0.008, H - 0.02);
  };
  for (const z of [-W / 2 + 0.05, W / 2 - 0.05, 0]) beamI(v3(-L / 2, 0, z), v3(L / 2, 0, z));
  for (const x of [-L / 2 + 0.05, -1.5, 0, 1.5, L / 2 - 0.05]) beamI(v3(x, 0, -W / 2 + 0.056), v3(x, 0, W / 2 - 0.056));
  if (fine) for (let x = -L / 2 + 0.6; x < L / 2 - 0.3; x += 0.75) for (const s of [-1, 1]) box(g, paintwork, 0.01, H - 0.024, 0.044, x, H / 2, s * (W / 2 - 0.024), { r: 0 });
  sheet(g, plantMats.checker(), L - 0.02, W - 0.02, 0.01, 0, H + 0.012, 0);
  // A pressed plate sits on battens at deck height under the machines.
  box(g, paintwork, 2.8, deck - H - 0.012, 1.0, 0.35, (deck + H + 0.012) / 2, shaft.z, { r: 0.004 });
  box(g, paintwork, 1.0, deck - H - 0.012, 1.0, pot.x, (deck + H + 0.012) / 2, pot.z, { r: 0.004 });
  if (fine) {
    for (const x of [-L / 2, L / 2]) for (const z of [-W / 2 + 0.3, W / 2 - 0.3]) prism(g, plantMats.safety(), [[z - 0.09, 0.05], [z + 0.09, 0.05], [z + 0.06, 0.17], [z - 0.06, 0.17]], 0.03, "zy", x, { bevel: 0.004 });
  }

  yield;
  // Suction: out of the top of the pot, over, and down into the blower's inlet head.
  const ix = -0.72 - 0.11;
  const ox = -0.72 + SKID.stages * SKID.impeller.pitch + 0.11;
  const top = 3.3;
  const potTop = pot.high + pot.radius / 2 + 0.12;
  pipe(g, gas, [v3(pot.x, potTop, pot.z), v3(pot.x, top, pot.z), v3(ix, top, pot.z), v3(ix, top, shaft.z), v3(ix, 2.52, shaft.z)], r, { bend: 0.38 });
  bellows(g, gas, v3(ix, 2.3, shaft.z), UP, r);
  pipe(g, gas, [v3(ix, 2.14, shaft.z), v3(ix, 2.02, shaft.z)], r);
  butterfly(g, gas, v3(ix, 1.92, shaft.z), UP, r, v3(0, 0, 1));
  const lever = node(g, ix, 1.92, shaft.z + r + 0.17);
  box(lever, mats.red(), 0.3, 0.028, 0.012, 0.12, 0, 0, { r: 0.004 });
  box(lever, mats.galv(), 0.12, 0.12, 0.005, 0, 0, -0.02, { r: 0.001 });
  const nozzle = (x: number, rad: number, y: number) => {
    cyl(g, plantMats.iron(), rad, y - shaft.y - 0.33, x, (y + shaft.y + 0.33) / 2, shaft.z, { seg: facets(32) });
    flanges(g, plantMats.iron(), v3(x, y + 0.03, shaft.z), UP, rad);
  };
  nozzle(ix, r, 1.78);
  yield;
  // Discharge: up through its own bellows, back over the skid, down, and out past the check valve and meter.
  nozzle(ox, ro, 1.62);
  bellows(g, gas, v3(ox, 1.86, shaft.z), UP, ro);
  const bz = -1.12;
  const ex = L / 2 + 0.2;
  const oy = FLARE.pad + FLARE.gas.y;
  pipe(g, gas, [v3(ox, 2.0, shaft.z), v3(ox, 2.86, shaft.z), v3(ox, 2.86, bz), v3(1.35, 2.86, bz), v3(1.35, oy, bz), v3(1.75, oy, bz)], ro, { bend: 0.33 });
  // Reducer up to the flare main.
  turned(g, gas, [[ro - 0.005, 1.74], [ro, 1.74], [r, 1.92], [r - 0.005, 1.92]], { axis: "x", at: v3(0, oy, bz), seg: 36 });
  // Dual-plate check valve, then the meter run.
  for (const x of [2.06, 2.24]) flanges(g, gas, v3(x, oy, bz), X, r);
  turned(g, plantMats.iron(), wall(r - 0.004, r + 0.05, 2.1, 2.2), { axis: "x", at: v3(0, oy, bz), seg: 36 });
  pipe(g, gas, [v3(1.92, oy, bz), v3(2.05, oy, bz)], r);
  pipe(g, gas, [v3(2.25, oy, bz), v3(ex, oy, bz)], r);
  flanges(g, gas, v3(ex - 0.03, oy, bz), X, r, { single: true });
  // Insertion flow meter with its transmitter head.
  bar(g, plantMats.stainless(), v3(2.75, oy + r - 0.01, bz), v3(2.75, oy + r + 0.24, bz), 0.0135, facets(12));
  cyl(g, plantMats.stainless(), 0.027, 0.06, 2.75, oy + r + 0.03, bz, { seg: 6 });
  cyl(g, mats.white(), 0.06, 0.13, 2.75, oy + r + 0.3, bz, { axis: "z", seg: facets(24) });
  cyl(g, screenMat, 0.044, 0.006, 2.75, oy + r + 0.3, bz + 0.067, { axis: "z", seg: facets(24) });
  yield;
  // Gauges and taps.
  gauge(g, v3(ix, 2.45, shaft.z + r), v3(0, 0.25, 1), v3(0.2, 0, 1), 0.62);
  gauge(g, v3(ox + ro, 2.12, shaft.z), v3(1, 0.3, 0.2), v3(0.2, 0, 1), 0.45);
  gauge(g, v3(2.45, oy + r, bz), UP, v3(0, 0, 1), 0.4);
  if (fine) ballValve(g, v3(2.45, oy - r - 0.06, bz), UP, 0.0135);
  // Posts and saddles under the overhead pipe.
  const post = (x: number, y: number, z: number, rad: number) => {
    box(g, paintwork, 0.1, y - rad - H, 0.1, x, (y - rad + H) / 2, z, { r: 0.006 });
    box(g, paintwork, 0.22, 0.014, 0.22, x, H + 0.018, z, { r: 0.002 });
    turned(g, mats.galv(), wall(rad, rad + 0.007, -0.04, 0.04), { axis: "x", from: Math.PI / 2, sweep: Math.PI, at: v3(x, y, z), seg: 28 });
  };
  post(-1.4, top, pot.z, r);
  post(0.75, 2.86, bz, ro);
  post(2.9, oy, bz, r);

  yield;
  // Control cabinet: disconnect, drive keypad, pilot lights, vents, rain hood and conduit.
  const cab = node(g, 2.45, H + 0.012, 0.75);
  const white = mats.white();
  box(cab, mats.dark(), 0.98, 0.1, 0.46, 0, 0.05, 0, { r: 0.004 });
  box(cab, white, 1.0, 1.9, 0.48, 0, 1.05, 0, { r: 0.012 });
  for (const s of [-1, 1]) {
    box(cab, white, 0.482, 1.8, 0.03, s * 0.246, 1.05, 0.25, { r: 0.008 });
    if (fine) for (const y of [0.4, 1.05, 1.7]) cyl(cab, mats.dark(), 0.01, 0.09, s * 0.492, y, 0.262, { seg: 8 });
  }
  prism(cab, white, [[-0.3, 2.0], [0.42, 2.0], [0.42, 2.02], [-0.3, 2.1]], 1.12, "zy", 0, { bevel: 0.004 });
  box(cab, mats.black(), 0.04, 0.2, 0.05, 0.03, 1.02, 0.28, { r: 0.008 });
  box(cab, mats.black(), 0.21, 0.3, 0.02, -0.25, 1.46, 0.272, { r: 0.008 });
  box(cab, screenMat, 0.16, 0.1, 0.006, -0.25, 1.53, 0.284, { r: 0 });
  if (fine) {
    for (let i = 0; i < 6; i++) box(cab, mats.galv(), 0.035, 0.02, 0.006, -0.3 + (i % 3) * 0.05, 1.42 - Math.floor(i / 3) * 0.04, 0.284, { r: 0.002 });
    for (const [i, m] of ([mats.red(), greenLens, plantMats.safety()] as THREE.Material[]).entries()) {
      cyl(cab, mats.galv(), 0.022, 0.012, 0.14 + i * 0.09, 1.62, 0.27, { axis: "z", seg: 20 });
      cyl(cab, m, 0.016, 0.02, 0.14 + i * 0.09, 1.62, 0.28, { axis: "z", seg: 20 });
    }
    // Emergency stop.
    cyl(cab, plantMats.handrail(), 0.045, 0.01, 0.23, 1.42, 0.27, { axis: "z", seg: 24 });
    cyl(cab, mats.red(), 0.028, 0.045, 0.23, 1.42, 0.29, { axis: "z", seg: 24 });
    for (let i = 0; i < 9; i++) box(cab, mats.dark(), 0.26, 0.008, 0.012, 0.25, 0.34 + i * 0.026, 0.268, { r: 0, rx: 0.5 });
    for (const y of [0.42, 1.62]) box(cab, mats.dark(), 0.03, 0.12, 0.05, 0.5 + 0.012, y, 0, { r: 0.006 });
  }
  yield;
  // A covered wireway runs the length of the skid behind the machines; every cable drops into it.
  box(g, mats.galv(), 4.35, 0.09, 0.12, 0.1, H + 0.07, -0.06, { r: 0.004 });
  box(g, mats.galv(), 4.37, 0.008, 0.135, 0.1, H + 0.118, -0.06, { r: 0.002 });
  if (fine) for (let x = -1.9; x < 2.3; x += 0.6) box(g, mats.galv(), 0.02, 0.1, 0.142, x, H + 0.072, -0.06, { r: 0.002 });
  for (const x of [2.09, 2.18]) pipe(g, mats.galv(), [v3(x, H + 0.08, 0), v3(x, H + 0.08, 0.52)], 0.0165, { radial: 12 });
  pipe(g, mats.galv(), [v3(-1.62, H + 0.11, -0.06), v3(-1.62, 1.6, -0.06), v3(-1.62, 1.6, -0.56), v3(-1.76, 1.6, -0.56)], 0.0125, { bend: 0.05, radial: 10 });
  // Work light on a pole.
  bar(g, mats.galv(), v3(2.98, H, 1.3), v3(2.98, 3.6, 1.3), 0.03, facets(12));
  lamp(g, mats.dark(), mats.reflector(), 2.9, 3.55, 1.25, { w: 0.34, h: 0.2, d: 0.15, yaw: -2.2, pitch: 0.6 });
}
const screenMat = new THREE.MeshStandardMaterial({ color: "#0a1418", emissive: "#7fd6b0", emissiveIntensity: 0.55, roughness: 0.25 });
const greenLens = new THREE.MeshStandardMaterial({ color: "#1d8a45", emissive: "#22ff77", emissiveIntensity: 0.6, roughness: 0.2 });

export function makeBlowerSkid(o: { light?: boolean } = {}): BlowerSkid {
  return atOnce(blowing(o));
}
/** Built in steps, for a page that has something else to do. */
export function* blowing(o: { light?: boolean } = {}): Generator<void, BlowerSkid> {
  return yield* detailing(!o.light, skidSteps(o));
}
function* skidSteps(o: { light?: boolean }): Generator<void, BlowerSkid> {
  const group = new THREE.Group();
  group.name = "blower-skid";
  const frame = new THREE.Group();
  const potPiece = new THREE.Group();
  // The deck's checker plate and the pot's demister, made ahead of them.
  yield* checkering();
  yield* skidStatic(frame);
  yield;
  yield* demisting();
  knockOutPot(frame, frame, potPiece);
  yield;
  const m = yield* blower();
  yield;
  for (const g of [m.whole, m.shell, m.piece]) g.position.set(0, SKID.shaft.y, SKID.shaft.z);
  frame.add(m.whole, m.shell);
  const lids = new THREE.Group();
  lids.add(potPiece, m.piece);
  const wear: Wear = { mudTop: 0.6, mudBottom: 0, mud: 0.45, dust: 0.45 };
  group.add(yield* finishing(frame, wear));
  yield;
  const lid = yield* finishing(lids, wear);
  yield;
  group.add(lid);
  const rotor = yield* finishing(m.rotor, { mud: 0, dust: 0 });
  rotor.position.set(0, SKID.shaft.y, SKID.shaft.z);
  group.add(rotor);
  // Far off, what is inside is never seen, so a far copy has none of it and does not open.
  if (!fine) discard(rotor.removeFromParent());
  const L = SKID.length / 2;
  return {
    group,
    set: ({ shaft }) => void (rotor.rotation.x = shaft),
    open(on) {
      lid.visible = !on || !!o.light;
    },
    ports: {
      inlet: { at: v3(-L - 0.2, 1.5, SKID.pot.z), dir: v3(1, 0, 0) },
      outlet: { at: v3(L + 0.2, FLARE.pad + FLARE.gas.y, -1.12), dir: v3(1, 0, 0) },
    },
  };
}

/* ════════════════════════ Extraction well ════════════════════════ */

export const WELL = {
  /** 36 in bore, 6 in casing above ground on 8 in slotted casing in the waste. */
  bore: 18 * INCH,
  casing: 3.3125 * INCH,
  screen: 4.3125 * INCH,
  /** Depths below ground: cover, bentonite plug, gravel, first slot, bottom of casing, bottom of bore. */
  cover: 0.9,
  plug: [2.4, 3.3],
  gravel: 3.3,
  slots: 3.46,
  toe: 8.9,
  bottom: 9.2,
  top: 0.95,
  /** 3 in rising-stem gate valve: how far the stem lifts, and its thread. */
  lift: 0.082,
  pitch: 0.0064,
} as const;

export interface Wellhead {
  group: THREE.Group;
  /** Gate valve, 0 shut to 1 open. The handwheel turns and climbs with its stem. */
  set(s: { valve: number }): void;
  /** Where the flexible hose reaches the lateral: the lateral's stub stands here. */
  ports: { lateral: { at: V3; dir: V3 } };
}

/** Corrugated gas hose along a curve, clamped at both ends. */
export function hose(parent: THREE.Object3D, mat: THREE.Material, pts: V3[], r: number, rib = 0.0145) {
  const curve = new THREE.CatmullRomCurve3(pts, false, "centripetal");
  const len = curve.getLength();
  const n = fine ? Math.round((len / rib) * 4) : 18;
  const line = curve.getSpacedPoints(n);
  sweep(parent, mat, line, fine ? (_s, i) => r + [0, 0.004, 0.0055, 0.004][i % 4]! - (i < 10 || i > n - 10 ? 0.002 : 0) : r + 0.003, 18);
  for (const [a, b] of [[0, 1], [n, n - 1]] as const) {
    const dir = line[b]!.clone().sub(line[a]!).normalize();
    for (const k of [0.02, 0.05]) {
      const c = along(parent, line[a]!.clone().addScaledVector(dir, k), dir);
      turned(c, plantMats.stainless(), wall(r + 0.004, r + 0.0075, -0.006, 0.006), { seg: 24 });
      if (fine) box(c, plantMats.stainless(), 0.018, 0.012, 0.016, r + 0.013, 0, 0, { r: 0.002 });
    }
  }
}

function wellTop(g: THREE.Group, hoseTo: V3, foot: number) {
  const pvc = plantMats.pvc();
  const pe = plantMats.hdpe();
  const ss = plantMats.stainless();
  const { casing: r, top } = WELL;
  // Riser, its flexible cap and band clamps, then the 2 in measuring tube.
  cyl(g, pe, r, top - foot, 0, (top + foot) / 2, 0, { seg: facets(36) });
  turned(g, mats.black(), [[r, top - 0.13], [r + 0.012, top - 0.13], [r + 0.012, top + 0.02], [r - 0.01, top + 0.05], [0.055, top + 0.085], [0.046, top + 0.1], [0.046, top + 0.16], [0.03, top + 0.16], [0.03, top + 0.06]], { seg: 36 });
  for (const [y, rad] of [[top - 0.1, r + 0.012], [top - 0.03, r + 0.012], [top + 0.135, 0.046]] as const) {
    turned(g, ss, wall(rad, rad + 0.003, y - 0.007, y + 0.007), { seg: 36 });
    if (fine) box(g, ss, 0.026, 0.014, 0.016, rad + 0.008, y, 0, { r: 0.002 });
  }
  const t = 0.0302;
  const [y0, y1] = [top + 0.12, top + 0.62];
  cyl(g, pvc, t, y1 - y0, 0, (y0 + y1) / 2, 0, { seg: facets(24) });
  // Orifice union: two collars pinch the plate; a sample port on each side reads the drop across it.
  const oy = top + 0.34;
  turned(g, pvc, [[t, oy - 0.045], [t + 0.014, oy - 0.045], [t + 0.02, oy - 0.03], [t + 0.02, oy + 0.03], [t + 0.014, oy + 0.045], [t, oy + 0.045]], { seg: 8 });
  turned(g, ss, wall(t, t + 0.027, oy - 0.002, oy + 0.002), { seg: 28 });
  for (const y of [oy - 0.09, oy + 0.09]) {
    bar(g, ss, v3(0, y, t - 0.004), v3(0, y, t + 0.03), 0.0075, facets(10), undefined, false);
    bar(g, ss, v3(0, y, t + 0.03), v3(0, y, t + 0.052), 0.0105, 6, undefined, false);
    if (fine) bar(g, mats.red(), v3(0, y, t + 0.052), v3(0, y, t + 0.066), 0.008, 12, undefined, false);
  }
  // Dial thermometer.
  gauge(g, v3(t, oy + 0.15, 0), v3(1, 0.1, 0), v3(0.35, 0.15, 1), 0.36, 0.034);
  // Elbow over to the gate valve.
  const vx = -0.24;
  const vy = top + 0.7;
  pipe(g, pvc, [v3(0, y1 - 0.02, 0), v3(0, vy, 0), v3(vx + 0.09, vy, 0)], t, { bend: 0.055, weld: false });
  for (const [p, d] of [[v3(0, y1 - 0.01, 0), UP], [v3(-0.075, vy, 0), v3(1, 0, 0)]] as const) turned(along(g, p, d), pvc, wall(t, t + 0.006, -0.022, 0.022), { seg: 24 });
  // Gate valve: hubbed body, split bonnet and stem gland.
  const brass = plantMats.stainless();
  turned(g, pvc, [[0.03, -0.1], [0.046, -0.1], [0.046, -0.06], [0.036, -0.045], [0.036, 0.045], [0.046, 0.06], [0.046, 0.1], [0.03, 0.1]], { axis: "x", at: v3(vx, vy, 0), seg: 32 });
  box(g, pvc, 0.052, 0.2, 0.108, vx, vy + 0.05, 0, { r: 0.016, seg: 3 });
  box(g, pvc, 0.066, 0.02, 0.122, vx, vy + 0.15, 0, { r: 0.005 });
  if (fine) for (const z of [-0.048, 0.048]) for (const s of [-1, 1]) cyl(g, brass, 0.005, 0.032, vx + s * 0.02, vy + 0.15, z, { seg: 6 });
  cyl(g, brass, 0.016, 0.035, vx, vy + 0.175, 0, { seg: 6 });
  // Down the far side to the hose.
  pipe(g, pvc, [v3(vx - 0.1, vy, 0), v3(vx - 0.24, vy, 0), v3(vx - 0.24, vy - 0.17, 0)], t, { bend: 0.055, weld: false });
  const from = v3(vx - 0.24, vy - 0.1, 0);
  const d = hoseTo.clone().sub(from);
  hose(g, mats.black(), [from, from.clone().add(v3(0, -0.16, 0)), from.clone().add(v3(d.x * 0.3, -0.5, d.z * 0.3)), hoseTo.clone().add(v3(-d.x * 0.1, 0.42, -d.z * 0.1)), hoseTo.clone().add(v3(0, 0.12, 0)), hoseTo.clone().add(v3(0, -0.04, 0))], t + 0.003);
  // Stub of the lateral.
  cyl(g, pe, 0.057, hoseTo.y + 0.3, hoseTo.x, (hoseTo.y - 0.32) / 2 - 0.08, hoseTo.z, { seg: facets(28) });
  turned(g, pe, [[0.057, hoseTo.y - 0.16], [0.057, hoseTo.y - 0.14], [0.031, hoseTo.y - 0.07], [0.031, hoseTo.y + 0.03], [0.026, hoseTo.y + 0.03], [0.026, hoseTo.y - 0.16]], { at: v3(hoseTo.x, 0, hoseTo.z), seg: 28 });
  // Engraved tag wired to the riser, and a witness post.
  const tag = node(g, 0, top * 0.62, r + 0.004);
  box(tag, plantMats.handrail(), 0.12, 0.075, 0.003, 0, 0, 0, { r: 0.001 });
  if (fine) {
    turned(g, ss, wall(r, r + 0.002, top * 0.62 + 0.03, top * 0.62 + 0.036), { seg: 36 });
    stroke(tag, "GW-14", 0.03, 0.0022);
  }
}

/** Seven-by-five stencil letters laid on a plate that faces +z, centred. Enough for tag numbers. */
const GLYPHS: Record<string, string> = {
  "0": "01110100011001110101110011000101110", "1": "00100011000010000100001000010001110", "2": "01110100010000100010001000100011111", "3": "11111000100010000010000011000101110",
  "4": "00010001100101010010111110001000010", "5": "11111100001111000001000011000101110", "6": "00110010001000011110100011000101110", "7": "11111000010001000100010000100001000",
  "8": "01110100011000101110100011000101110", "9": "01110100011000101111000010001001100", "-": "00000000000000011111000000000000000",
  G: "01110100011000010111100011000101111", W: "10001100011000110101101011010101010", L: "10000100001000010000100001000011111", T: "11111001000010000100001000010000100", P: "11110100011000111110100001000010000",
};
export function stroke(parent: THREE.Object3D, text: string, height: number, proud: number, mat: THREE.Material = mats.black()) {
  const u = height / 7;
  const w = text.length * 6 - 1;
  [...text].forEach((c, i) => {
    const bits = GLYPHS[c];
    if (!bits) return;
    for (let row = 0; row < 7; row++)
      for (let col = 0; col < 5; col++) {
        if (bits[row * 5 + col] !== "1") continue;
        let run = 1;
        while (col + run < 5 && bits[row * 5 + col + run] === "1") run++;
        box(parent, mat, u * run, u, proud, (i * 6 + col + (run - 1) / 2 - w / 2 + 0.5) * u, (3 - row) * u, proud, { r: 0 });
        col += run - 1;
      }
  });
}

/** Ground broken by hand and weather: a low cone of clay with a lumpy face. */
function mound(parent: THREE.Object3D, mat: THREE.Material, r: number, h: number, seed: number, half = false) {
  const n = new Noise3(seed);
  const heap = (x: number, z: number) => {
    const d = Math.hypot(x, z) / r;
    const wob = 1 + 0.12 * n.noise(x * 1.7 + 3, 0, z * 1.7);
    const y = h * (1 - smoothstep(0.12, 1, d / wob)) + 0.02 * n.noise(x * 9, 1, z * 9) * (1 - d) + 0.008 * n.noise(x * 26, 2, z * 26) * (1 - d);
    return d > 0.99 ? -0.05 : y;
  };
  if (half) {
    // The cut face of the mound.
    const rim = Array.from({ length: 41 }, (_, i): [number, number] => [-r + (r * i) / 20, Math.max(0, heap(-r + (r * i) / 20, 0))]);
    prism(parent, mat, [[-r, -0.002], [r, -0.002], ...rim.reverse()], 0.02, "xy", -0.01, { bevel: 0 });
  }
  const [rings, seg] = fine ? [14, 48] : [4, 14];
  const g = new THREE.CylinderGeometry(0, r, 0, seg, rings, true, half ? Math.PI / 2 : 0, half ? Math.PI : TAU);
  const P = g.getAttribute("position");
  for (let i = 0; i < P.count; i++) {
    P.setY(i, heap(P.getX(i), P.getZ(i)));
  }
  g.computeVertexNormals();
  const m = new THREE.Mesh(g, mat);
  parent.add(m);
  return m;
}
const clay = grime(new THREE.MeshStandardMaterial({ color: "#8c7f6b", roughness: 0.98 }), { scale: 0.5, variation: 1.6, mud: "#6a5a45" });
const bentonite = grime(new THREE.MeshStandardMaterial({ color: "#a39f90", roughness: 0.96 }), { scale: 1.4, variation: 2, mudAmount: 0.3, dustAmount: 0.2 });
const backfill = grime(new THREE.MeshStandardMaterial({ color: "#7a634a", roughness: 1 }), { scale: 0.6, variation: 2.2, mudAmount: 0.2, dustAmount: 0.2 });
const topsoil = grime(new THREE.MeshStandardMaterial({ color: "#4a3a28", roughness: 1 }), { scale: 0.8, variation: 2, mudAmount: 0.2, dustAmount: 0.1 });
const oldWaste = grime(new THREE.MeshStandardMaterial({ color: "#5b5246", roughness: 1 }), { scale: 0.35, variation: 3, mudAmount: 0.2, dustAmount: 0.1 });

/** The well below ground, opened down the middle: the half behind the cut stays. */
function wellBelow(group: THREE.Group, fixed: THREE.Group) {
  const W = WELL;
  const half = { from: Math.PI, sweep: Math.PI } as const;
  const pe = plantMats.hdpe();
  const R = W.bore;
  // The bore's layers as half-rounds behind the cut, with their sections on it.
  const layer = (mat: THREE.Material, r0: number, r1: number, a: number, b: number) => turned(fixed, mat, wall(r0, r1, -b, -a), { ...half, seg: 48 });
  layer(backfill, W.casing + 0.001, R, 0, W.plug[0]);
  layer(bentonite, W.casing + 0.001, R, W.plug[0], W.plug[1]);
  // Solid 6 in riser down to a reducing coupling, then the 8 in slotted casing.
  const join = W.slots - 0.1;
  turned(fixed, pe, wall(W.casing - 0.011, W.casing, -join, 0), { ...half, seg: 48, cut: cutMat });
  turned(fixed, pe, [[W.casing - 0.011, -join], [W.casing, -join + 0.02], [W.screen + 0.01, -join - 0.04], [W.screen + 0.01, -join - 0.1], [W.screen - 0.013, -join - 0.1]], { ...half, seg: 48, cut: cutMat });
  const row = 0.15;
  const gap = 0.012;
  const lands = 4;
  const slot = 0.62;
  for (let y = W.slots; y < W.toe - 0.25; y += row) {
    turned(fixed, pe, wall(W.screen - 0.013, W.screen, -(y + row - gap), -y), { ...half, seg: 40, cut: cutMat });
    // Slots stagger from row to row; the pipe between them is what is left.
    const shift = Math.round((y - W.slots) / row) % 2 ? 0.5 : 0;
    for (let k = -1; k < lands; k++) {
      const a0 = Math.max(0, ((k + shift + slot) * Math.PI) / lands);
      const a1 = Math.min(Math.PI, ((k + 1 + shift) * Math.PI) / lands);
      if (a1 - a0 > 0.02) turned(fixed, pe, wall(W.screen - 0.013, W.screen, -(y + row), -(y + row - gap)), { from: Math.PI + a0, sweep: a1 - a0, seg: 40, cut: a0 === 0 || a1 === Math.PI ? cutMat : pe });
    }
  }
  turned(fixed, pe, [[0, -W.toe], [W.screen, -W.toe], [W.screen, -W.toe + 0.2], [W.screen - 0.013, -W.toe + 0.2], [W.screen - 0.013, -W.toe + 0.013], [0, -W.toe + 0.013]], { ...half, seg: 40, cut: cutMat });
  // Dark behind the stones, so gaps between them look into gravel.
  turned(fixed, gravelBed, wall(W.screen + 0.001, R + 0.004, -W.bottom, -W.gravel), { from: Math.PI + 0.09, sweep: Math.PI - 0.18, seg: 40 });

  // Gravel pack: washed stone of 1 to 2 in, standing at the cut and against the casing.
  const size = 0.052;
  const spots: [number, number][] = [];
  for (let y = -W.bottom + 0.025; y < -W.gravel - 0.01; y += size * 0.78) for (let x = W.screen + 0.024; x < R - 0.004; x += size * 0.86) spots.push([x, y], [-x, y]);
  for (let y = -W.bottom + 0.02; y < -W.toe - 0.02; y += size * 0.78) for (let x = -W.screen; x < W.screen; x += size * 0.86) spots.push([x, y]);
  gravelFace(group, spots, size, 5);

  // Ground either side, cut on the same plane: topsoil, clay cap with its liner, daily soil and old waste.
  const [w, deep] = [1.9, 0.55];
  const strata: [THREE.Material, number, number][] = [[topsoil, 0, 0.16], [clay, 0.16, W.cover], [backfill, W.cover, 1.25], [oldWaste, 1.25, 3.7], [backfill, 3.7, 3.88], [oldWaste, 3.88, 6.6], [backfill, 6.6, 6.78], [oldWaste, 6.78, W.bottom + 0.5]];
  const n = new Noise3(3);
  for (const s of [-1, 1])
    for (const [i, [mat, a, b]] of strata.entries()) {
      const edge = (d: number, k: number): [number, number][] =>
        Array.from({ length: 13 }, (_, j) => {
          const x = R + ((w - R) * j) / 12;
          return [s * x, -d + (k && d ? 0.035 * n.noise(x * 2.2 + s * 4, d * 3, 0.5) * (j ? 1 : 0.4) : 0)];
        });
      prism(fixed, mat, [...edge(a, i), ...edge(b, 1).reverse()], deep, "xy", -deep / 2, { bevel: 0 });
    }
  const bands = [[1.3, 3.65], [3.93, 6.55], [6.83, W.bottom + 0.35]] as const;
  const depth = bands.reduce((a, [t, b]) => a + (b - t), 0);
  wasteFace(
    group,
    depth * (w - R) * 2,
    (r, width) => {
      let at = r() * depth;
      const band = bands.find(([t, b]) => (at -= b - t) < 0) ?? bands[0];
      return [(r() < 0.5 ? -1 : 1) * (R + 0.02 + width * 0.45 + r() * Math.max(0.01, w - R - 0.02 - width * 0.9)), -(band[0] + r() * (band[1] - band[0]))];
    },
    23,
  );
  prism(fixed, oldWaste, [[-R, -W.bottom], [R, -W.bottom], [R, -W.bottom - 0.5], [-R, -W.bottom - 0.5]], deep, "xy", -deep / 2, { bevel: 0 });
  // The cover's plastic liner, booted to the riser.
  for (const s of [-1, 1]) box(fixed, plantMats.hdpe(), w - W.casing, 0.006, deep, (s * (w + W.casing)) / 2, -0.52, -deep / 2 + 0.004, { r: 0 });
}
/** What a cut through old waste shows: flattened bags, sheet plastic, cardboard, cloth, wood and can, lying in layers. */
export function wasteFace(group: THREE.Group, area: number, place: (r: () => number, width: number) => [x: number, y: number], seed: number, scale = 1) {
  const r = rng(seed);
  const scrap = (() => {
    // A sheet folded on itself by the weight above it.
    const g = new THREE.PlaneGeometry(1, 1, 6, 3).rotateX(-Math.PI / 2);
    const n = new Noise3(seed);
    const P = g.getAttribute("position");
    for (let i = 0; i < P.count; i++) {
      const [x, z] = [P.getX(i), P.getZ(i)];
      P.setXYZ(i, x + 0.13 * n.noise(z * 3, 4, 0), 0.16 * n.noise(x * 2.6, 0, z * 2.6) + 0.05 * n.noise(x * 7, 2, z * 7), z + 0.13 * n.noise(x * 3, 9, 0));
    }
    const flat = g.toNonIndexed();
    flat.computeVertexNormals();
    return flat;
  })();
  const kinds: { geometry: THREE.BufferGeometry; share: number; size: () => [number, number, number]; colours: string[]; rough: number }[] = [
    { geometry: rockGeometry(seed, 0), share: 0.34, size: () => [0.07 + r() * r() * 0.3, 0.025 + r() * 0.055, 0.1], colours: ["#1d1d1f", "#26262a", "#d7d5cc", "#e4e1d6", "#3d5a78", "#6f7f5f", "#b9b1a0"], rough: 0.5 },
    { geometry: scrap, share: 0.42, size: () => [0.07 + r() * 0.26, 0.08 + r() * 0.22, 0.12], colours: ["#e6e3da", "#cfcabd", "#a98c62", "#8f7347", "#3f6d99", "#b5503c", "#caa93d", "#52704b", "#7d7566"], rough: 0.7 },
    { geometry: new THREE.BoxGeometry(1, 1, 1), share: 0.24, size: () => (r() < 0.6 ? [0.12 + r() * 0.34, 0.018 + r() * 0.022, 0.05] : [0.1 + r() * 0.12, 0.05 + r() * 0.05, 0.08]), colours: ["#8a6a43", "#6d5233", "#a5875a", "#77604a", "#9da0a0", "#7c4a35"], rough: 0.85 },
  ];
  const c = new THREE.Color();
  const earth = new THREE.Color("#4c4134");
  const e = new THREE.Euler();
  const q = new THREE.Quaternion();
  const m = new THREE.Matrix4();
  for (const k of kinds) {
    const count = Math.round((area * 120 * k.share) / scale ** 2);
    const im = new THREE.InstancedMesh(k.geometry, new THREE.MeshStandardMaterial({ color: "#ffffff", roughness: k.rough, side: THREE.DoubleSide }), count);
    for (let i = 0; i < count; i++) {
      const [w, h, d] = k.size().map((s, axis) => (axis < 2 ? s * scale : s)) as [number, number, number];
      const [x, y] = place(r, w);
      e.set((r() - 0.5) * 0.5, (r() - 0.5) * 0.9, (r() - 0.5) * 0.32);
      im.setMatrixAt(i, m.compose(v3(x, y, -d * 0.36 + r() * 0.012), q.setFromEuler(e), v3(w, h, d)));
      // Years in the ground bring every color some way towards brown.
      im.setColorAt(i, c.set(k.colours[Math.floor(r() * k.colours.length)]!).lerp(earth, 0.3 + r() * 0.45));
    }
    im.castShadow = im.receiveShadow = true;
    im.computeBoundingSphere();
    group.add(im);
  }
}
const gravelBed = new THREE.MeshStandardMaterial({ color: "#2e2a24", roughness: 1 });
/** Washed stones standing in a cut at z = 0, one near each spot. */
export function gravelFace(group: THREE.Group, spots: [x: number, y: number][], size: number, seed: number) {
  const r = rng(seed);
  const shapes = 4;
  const heaps: THREE.Matrix4[][] = Array.from({ length: shapes }, () => []);
  const q = new THREE.Quaternion();
  const e = new THREE.Euler();
  const j = size * 0.42;
  for (const [x, y] of spots) {
    e.set(r() * 6.3, r() * 6.3, r() * 6.3);
    const s = size * (0.8 + r() * 0.55);
    heaps[Math.floor(r() * shapes)]!.push(new THREE.Matrix4().compose(v3(x + (r() - 0.5) * j, y + (r() - 0.5) * j, -0.012 - r() * 0.02), q.setFromEuler(e), v3(s, s, s)));
  }
  const c = new THREE.Color();
  heaps.forEach((h, k) => {
    const im = new THREE.InstancedMesh(rockGeometry(k + 9, 0), rockMaterial(), h.length);
    h.forEach((m, i) => {
      im.setMatrixAt(i, m);
      im.setColorAt(i, c.set(["#a8a294", "#8f8a7f", "#b9b2a2", "#7c776d", "#9a8f7c"][i % 5]!));
    });
    im.receiveShadow = im.castShadow = true;
    im.computeBoundingSphere();
    group.add(im);
  });
}
/** What the ground and the machines are made of, for the section drawings in leachate.ts. */
export const soils = { clay, bentonite, backfill, topsoil, oldWaste, gravelBed };
export const metals = { machined, cast, wheel: wheelMetal, laminations };
export { bellows, screenMat };

export function makeWellhead(o: { light?: boolean; below?: boolean; lateral?: V3 } = {}): Wellhead {
  return detail(!o.light, () => {
    const group = new THREE.Group();
    group.name = "wellhead";
    const to = o.lateral ?? v3(-0.95, 0.42, o.below ? -0.28 : 0.12);
    const fixed = new THREE.Group();
    wellTop(fixed, to, o.below ? 0 : -0.3);
    mound(fixed, bentonite, 0.75, 0.24, 7, o.below);
    group.add(finish(fixed, { mudTop: 0.45, mudBottom: 0, mud: 0.6, dust: 0.5 }));
    if (o.below) {
      const under = new THREE.Group();
      wellBelow(group, under);
      group.add(finish(under, { mudTop: -100, mudBottom: -101, mud: 0, dust: 0.1 }));
    }

    // Handwheel, threaded stem and the gate under it move as one: this valve's stem rises.
    const wheel = new THREE.Group();
    cyl(wheel, plantMats.stainless(), 0.0065, 0.19, 0, -0.085, 0, { seg: facets(12) });
    if (fine) for (let i = 0; i < 12; i++) turned(wheel, plantMats.stainless(), [[0.006, -0.02 - i * WELL.pitch], [0.0079, -0.0232 - i * WELL.pitch], [0.006, -0.0264 - i * WELL.pitch]], { seg: 14 });
    handwheel(wheel, mats.red(), 0.055, 4);
    cyl(wheel, plantMats.stainless(), 0.009, 0.014, 0, 0.014, 0, { seg: 6 });
    const w = finish(wheel, { mud: 0, dust: 0.4 });
    const y0 = WELL.top + 0.7 + 0.21;
    group.add(w);
    const set = ({ valve }: { valve: number }) => {
      const lift = clamp01(valve) * WELL.lift;
      w.position.set(-0.24, y0 + lift, 0);
      w.rotation.y = -(lift / WELL.pitch) * TAU;
    };
    set({ valve: 0.4 });
    return { group, set, ports: { lateral: { at: to.clone(), dir: v3(0, -1, 0) } } };
  });
}

/* ════════════════════════ Gas header on the ground ════════════════════════ */

export interface Header {
  group: THREE.Group;
  /** Length laid, metres. */
  length: number;
}
/**
 * HDPE pipe laid over ground. It follows `surface`, bends no tighter than the pipe allows, and carries the double bead
 * a butt-fusion machine leaves every 40 ft and at every tee. `tees` are distances along it where a lateral stands up;
 * `sump` is where condensate drops out; `road` buries it in a steel sleeve under a ramp.
 */
export function makeHeader(o: {
  path: [x: number, z: number][];
  surface: (x: number, z: number) => number;
  /** Outside diameter, metres. 0.324 is 12 in IPS. */
  od?: number;
  tees?: number[];
  sump?: number;
  road?: { at: number; width: number };
  light?: boolean;
}): Header {
  return detail(!o.light, () => {
    const r = (o.od ?? 0.3239) / 2;
    const group = new THREE.Group();
    group.name = "gas-header";
    const g = new THREE.Group();
    const pe = plantMats.hdpe();
    const flat = new THREE.CatmullRomCurve3(o.path.map(([x, z]) => v3(x, 0, z)), false, "centripetal");
    const length = flat.getLength();
    const n = Math.max(8, Math.ceil(length / (o.light ? 1.6 : 0.4)));
    const raw = flat.getSpacedPoints(n).map((p) => p.setY(o.surface(p.x, p.z)));
    // The pipe is stiff: it bridges hollows instead of dipping into them.
    const span = Math.max(1, Math.round((r * 26) / (length / n)));
    const pts = raw.map((p, i) => {
      let y = 0;
      let k = 0;
      for (let j = Math.max(0, i - span); j <= Math.min(n, i + span); j++) {
        y += raw[j]!.y;
        k++;
      }
      return v3(p.x, Math.max(y / k, p.y - 0.02) + r - 0.015, p.z);
    });
    const at = (s: number) => {
      const f = THREE.MathUtils.clamp((s / length) * n, 0, n - 1e-6);
      const i = Math.floor(f);
      return { p: pts[i]!.clone().lerp(pts[i + 1]!, f - i), dir: pts[i + 1]!.clone().sub(pts[i]!).normalize() };
    };
    sweep(g, pe, pts, r, 28);
    const bead = (p: V3, dir: V3, rad = r) => {
      const b = along(g, p, dir);
      for (const s of [-1, 1]) turned(b, pe, [[rad - 0.002, s * 0.001], [rad + 0.004, s * 0.001], [rad + 0.011, s * 0.007], [rad + 0.006, s * 0.015], [rad - 0.002, s * 0.017]], { seg: 28 });
    };
    if (fine) for (let s = 6; s < length; s += 40 * FOOT) bead(at(s).p, at(s).dir);
    for (const s of o.tees ?? []) {
      const { p, dir } = at(s);
      const tee = r * 0.55;
      cyl(g, pe, tee, r + 0.34, p.x, p.y + (r + 0.34) / 2, p.z, { seg: facets(26) });
      turned(g, pe, [[tee, r * 0.75], [r * 1.02, r * 0.6], [tee + 0.02, r + 0.05], [tee, r + 0.05]], { at: v3(p.x, p.y, p.z), seg: 26 });
      if (fine) for (const k of [-1, 1]) bead(p.clone().addScaledVector(dir, k * (r + 0.12)), dir);
      flanges(g, pe, v3(p.x, p.y + r + 0.36, p.z), UP, tee, { blind: true });
    }
    // Sandbags or saddles every few metres hold it on a slope.
    if (o.sump !== undefined) {
      // Condensate sump: a 24 in standpipe on the low point, with a bolted lid, a pump-out line and an air line.
      const { p, dir } = at(o.sump);
      const side = new THREE.Vector3().crossVectors(dir, UP).normalize();
      const c = p.clone().addScaledVector(side, r + 0.55);
      const gy = o.surface(c.x, c.z);
      const R = 12 * INCH;
      cyl(g, pe, R, 1.15, c.x, gy + 0.32, c.z, { seg: facets(40) });
      const lid = along(g, v3(c.x, gy + 0.9, c.z), UP);
      turned(lid, pe, [[0, 0.012], [R + 0.07, 0.012], [R + 0.07, 0.045], [0.1, 0.06], [0, 0.06]], { seg: 40 });
      turned(lid, pe, wall(R - 0.01, R + 0.07, -0.03, 0.004), { seg: 40 });
      if (fine) for (let i = 0; i < 16; i++) cyl(lid, mats.galv(), 0.0115, 0.1, Math.cos((i * TAU) / 16) * (R + 0.04), 0.012, Math.sin((i * TAU) / 16) * (R + 0.04), { seg: 6 });
      const low = v3(c.x, p.y - r * 0.3, c.z);
      bar(g, pe, p, low, 0.057, facets(20));
      if (fine) bead(p.clone().addScaledVector(low.clone().sub(p).normalize(), r + 0.14), low.clone().sub(p).normalize(), 0.057);
      const q = v3(c.x + dir.x * 0.12, gy + 0.96, c.z + dir.z * 0.12);
      pipe(g, plantMats.stainless(), [q, q.clone().add(v3(0, 0.28, 0)), q.clone().add(v3(0, 0.28, 0)).addScaledVector(dir, 0.5), q.clone().add(v3(0, -0.94, 0)).addScaledVector(dir, 0.5)], 0.024, { bend: 0.06 });
      ballValve(g, q.clone().add(v3(0, 0.28, 0)).addScaledVector(dir, 0.26), dir, 0.024);
      tube(g, plantMats.gasPipe(), [v3(c.x - dir.x * 0.1, gy + 0.96, c.z - dir.z * 0.1), v3(c.x - dir.x * 0.12, gy + 1.12, c.z - dir.z * 0.12), v3(c.x - dir.x * 0.5, gy + 0.7, c.z - dir.z * 0.5), v3(c.x - dir.x * 0.7, gy + 0.02, c.z - dir.z * 0.7)], 0.011, { seg: 20, radial: 8 });
      gauge(g, v3(c.x, gy + 0.96, c.z), UP, v3(side.x, 0.2, side.z), 0.55, 0.045);
    }
    if (o.road) {
      // Road crossing: a corrugated steel sleeve round the pipe and a gravel ramp over it.
      const { at: s, width } = o.road;
      const { p, dir } = at(s);
      const sleeve = r + 0.11;
      const len = width + 2.2;
      const m = fine ? Math.round(len / 0.017) : 2;
      const line = Array.from({ length: m + 1 }, (_, i) => p.clone().addScaledVector(dir, -len / 2 + (len * i) / m));
      sweep(g, mats.galv(), line, fine ? (_d, i) => sleeve + 0.0065 * Math.sin((i * Math.PI) / 2) : sleeve, 30);
      const side = new THREE.Vector3().crossVectors(UP, dir).normalize();
      const [U, V] = fine ? [72, 44] : [10, 8];
      const run = 5.5;
      const noise = new Noise3(17);
      const pos: number[] = [];
      const idx: number[] = [];
      for (let j = 0; j <= V; j++)
        for (let i = 0; i <= U; i++) {
          const a = (i / U - 0.5) * 2 * run;
          const b = (j / V - 0.5) * (width + 1.7);
          const crest = p.y - o.surface(p.x, p.z) + sleeve + 0.28;
          const q = p.clone().addScaledVector(side, a).addScaledVector(dir, b);
          const ragged = 0.35 * noise.noise(q.x * 0.9, 3, q.z * 0.9) + 0.12 * noise.noise(q.x * 3.1, 5, q.z * 3.1);
          const h = crest * (1 - smoothstep(0.6, run - 0.4 + ragged * 1.6, Math.abs(a))) * (1 - smoothstep(width / 2 - 0.1, width / 2 + 0.72 + ragged, Math.abs(b)));
          const rut = -0.03 * Math.exp(-(((Math.abs(b) - 1.0) / 0.3) ** 2)) + 0.02 * noise.noise(q.x * 3, 0, q.z * 3);
          // The skirt of the ramp dives under the ground, so its edge is wherever the two meet.
          pos.push(q.x, o.surface(q.x, q.z) + h + rut * Math.min(1, h * 8) - 0.05 * (1 - Math.min(1, h * 16)), q.z);
        }
      for (let j = 0; j < V; j++)
        for (let i = 0; i < U; i++) {
          const a = j * (U + 1) + i;
          idx.push(a, a + 1, a + U + 2, a, a + U + 2, a + U + 1);
        }
      const ramp = new THREE.BufferGeometry();
      ramp.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
      ramp.setIndex(idx);
      ramp.computeVertexNormals();
      if (ramp.getAttribute("normal").getY(Math.floor((V / 2) * (U + 1) + U / 2)) < 0) {
        ramp.setIndex(idx.reverse());
        ramp.computeVertexNormals();
      }
      g.add(new THREE.Mesh(ramp, roadstone));
      for (const a of [-1, 1])
        for (const b of [-1, 1]) {
          const q = p.clone().addScaledVector(side, a * 1.7).addScaledVector(dir, (b * (width + 1.5)) / 2);
          const y = o.surface(q.x, q.z);
          cyl(g, plantMats.handrail(), 0.045, 1.05, q.x, y + 0.5, q.z, { seg: facets(16) });
          cyl(g, mats.black(), 0.0465, 0.12, q.x, y + 0.82, q.z, { seg: facets(16) });
        }
    }
    group.add(finish(g, { mudTop: -100, mudBottom: -101, mud: 1, dust: 0.42 }));
    return { group, length };
  });
}
const roadstone = grime(new THREE.MeshStandardMaterial({ color: "#8d8474", roughness: 0.98 }), { scale: 0.7, variation: 2.2, mudAmount: 0.5, dustAmount: 0.6 });

/* ════════════════════════ For src/studio.ts ════════════════════════ */

/** `option` names the assembly (`flare`, `blower`, `well`, `header`), and may add `open`, `light`, and `dampers=`, `valve=`, `height=`, `kelvin=`, `flow=`. */
export function exhibit(option: string) {
  const light = option.includes("light");
  const open = option.includes("open");
  const num = (name: string, fallback: number) => Number(new RegExp(`${name}=(-?[\\d.]+)`).exec(option)?.[1] ?? fallback);
  if (option.includes("blower")) {
    const b = makeBlowerSkid({ light });
    b.open(open);
    return { object: b.group, reach: 5, at: (t: number) => b.set({ shaft: t }) };
  }
  if (option.includes("well")) {
    const w = makeWellhead({ light, below: open });
    // The section stands on the studio floor when it is open.
    const lift = new THREE.Group();
    w.group.position.y = open ? WELL.bottom + 0.5 : 0;
    lift.add(w.group);
    return { object: lift, reach: open ? 9 : 3, at: () => w.set({ valve: num("valve", 0.5) }) };
  }
  if (option.includes("header")) {
    const surface = (x: number, z: number) => 0.18 * Math.sin(x * 0.35) + 0.12 * Math.cos(z * 0.5 + x * 0.12);
    const h = makeHeader({ path: [[-11, 1.5], [-5, 0.4], [1, -0.4], [7, 0.8], [12, 0.2]], surface, tees: [4.5, 18.5], sump: 8, road: { at: 13.5, width: 4.2 }, light });
    // Its own ground, so the pipe is seen to lie on something that is not flat.
    const land = new THREE.PlaneGeometry(30, 16, 90, 48).rotateX(-Math.PI / 2);
    const P = land.getAttribute("position");
    for (let i = 0; i < P.count; i++) P.setY(i, surface(P.getX(i), P.getZ(i)));
    land.computeVertexNormals();
    const soil = new THREE.Group();
    soil.add(new THREE.Mesh(land, backfill));
    const all = new THREE.Group();
    all.add(h.group, finish(soil, { mud: 0, dust: 0.3 }));
    all.position.y = 0.35;
    return { object: all, reach: 13 };
  }
  const f = makeFlare({ light });
  f.open(open);
  f.set({ dampers: num("dampers", 0.4), valve: num("valve", 1), burn: { height: num("height", 3.6), kelvin: num("kelvin", 1150), flow: num("flow", 0.8), speed: num("speed", 8) } });
  return { object: f.group, reach: 9, at: (t: number) => f.tick(t) };
}

/** Draw calls and triangles of every assembly, near and far. */
export const census = () =>
  Object.fromEntries(
    ([["flare", makeFlare], ["blower", makeBlowerSkid], ["well", makeWellhead]] as const).flatMap(([name, make]) =>
      [false, true].map((light) => {
        const g = make({ light }).group;
        const s = stats(g);
        discard(g);
        return [light ? `${name} light` : name, s];
      }),
    ),
  );
void SITE;
