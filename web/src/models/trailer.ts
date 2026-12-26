/**
 * What the tractor pulls: a 48 ft walking-floor transfer trailer and a leachate tanker, with the road wheels, axles and
 * lamps every rig shares.
 *
 * The floor is the real mechanism of the KEITH Running Floor II and Workhorse manuals: 24 aluminium slats on plastic
 * bearings, every third slat bolted to the same cross-drive, and three hydraulic cylinders of 102 mm bore and 200 mm
 * stroke, each with its 45 mm rod clamped to one cross-drive. A slat, its drive shoe, the cross-drive and the rod are one
 * rigid body here, as they are there.
 *
 * Sources: Hale and Titan moving-floor listings (48 ft by 102 in, 36 in kingpin, 77.5 in axle track, 114 to 130 cubic
 * yards, kingpin to tandem no more than 41 ft); Alcoa 22.5 x 8.25 hub-pilot wheel (ten studs on 285.75 mm, 220.1 mm bore,
 * 167.64 mm outset); Michelin XDS 2 (41.8 in across, 11.0 in wide, 26/32 in tread); Polar, Heil and MAC LTT DOT 407
 * listings (7,000 gal straight round barrel, insulated under a stainless jacket). Where those are silent the size is
 * ordinary US practice: 49 in tandem spread, 13 ft 6 in overall.
 *
 * Metres. y is up, +z forward, +x to the driver's left. A trailer's origin is on the ground under its kingpin.
 */
import * as THREE from "three";
import { mergeVertices, toCreasedNormals } from "three/examples/jsm/utils/BufferGeometryUtils.js";
import { Noise3, bakeFree, bakingFree, bar, beam, box, cyl, grime, ladder, lamp, mats, node, paint, plate, prism, rail, rng, tube, v3, type Lenses, type Place, type V3, type Wear } from "./kit";
import { wasteMaterial } from "./waste";

export const sides = [1, -1] as const;
const TAU = Math.PI * 2;
const deg = Math.PI / 180;

export const WHEEL = {
  /** Tread radius and section width of an 11R22.5. */
  r: 0.531,
  w: 0.279,
  /** Height the axles run at: the tyre settles a little under load. */
  axleY: 0.514,
  /** From the middle of the rim to the face that bolts to the hub. Two wheels back to back stand twice this apart. */
  offset: 0.1676,
  bead: 0.28575,
} as const;

export const TRAILER = {
  length: 14.63,
  width: 2.59,
  height: 4.115,
  /** The nose stands this far ahead of the kingpin. */
  setback: 0.914,
  plateY: 1.19,
  /** The rear axle stands 40 ft behind the kingpin, the most California allows. */
  tandem: -11.57,
  spread: 1.245,
  /** Centre of a pair of wheels from the middle of the trailer: 77.5 in track. */
  trackX: 0.984,
  floorY: 1.36,
  innerW: 2.47,
  railY: 4.04,
  landing: -2.79,
} as const;
const NOSE = TRAILER.setback;
const TAIL = NOSE - TRAILER.length;

export const FLOOR = {
  slats: 24,
  groups: 3,
  stroke: 0.2,
  bore: 0.102,
  rod: 0.045,
  slatW: 0.0889,
  slatH: 0.032,
  pitch: TRAILER.innerW / 24,
  /** Middle of the drive unit. */
  driveZ: -5.4,
  /** One cross-drive to the next, wide enough for each to run its stroke clear of its neighbour. */
  step: 0.38,
} as const;

/** The grid the load's surface is given on: `nx` points across from the left wall, `nz` along from the doors to the nose. */
export const LOAD = { nx: 19, nz: 121, x0: TRAILER.innerW / 2, x1: -TRAILER.innerW / 2, z0: TAIL + 0.06, z1: NOSE - 0.08 } as const;

/** The barrel inside 5 in of insulation is 1.67 m across and 12.9 m long, which holds the 7,000 gal with room to spare. `manway` is the middle of the hatch in its top, measured from the kingpin like the rest. */
export const TANKER = { front: 0.86, barrel: 12.88, tandem: -10.85, spread: 1.245, radius: 0.965, slope: 0.95 * deg, manway: -5.26 } as const;

export const WEAR: Wear = { mudTop: 1.9, mudBottom: 0.15, mud: 0.55, dust: 0.5 };

/* ---------- Materials ---------- */

export const alu = grime(new THREE.MeshStandardMaterial({ color: "#c2c7ca", metalness: 0.82, roughness: 0.4 }), { mudAmount: 0.75, variation: 0.8 });
export const polished = grime(new THREE.MeshStandardMaterial({ color: "#d9dcde", metalness: 0.96, roughness: 0.17 }), { mudAmount: 0.55, dustAmount: 0.5, variation: 0.35 });
export const chassis = paint("#1c1d1e", { rough: 0.58, coat: 0.15 });
export const bright = new THREE.MeshStandardMaterial({ color: "#d4d7d9", metalness: 0.95, roughness: 0.22 });
const drivePaint = paint("#b8321f", { rough: 0.45, coat: 0.3 });
const plastic = new THREE.MeshStandardMaterial({ color: "#e9e6da", roughness: 0.6 });
/** Retroreflective tape: 11 in of red to 7 in of white, one texel to the inch. */
const tapeStripes = (() => {
  const px = new Uint8Array(18 * 4);
  for (let i = 0; i < 18; i++) px.set(i < 11 ? [186, 18, 12, 255] : [236, 238, 236, 255], i * 4);
  const t = new THREE.DataTexture(px, 18, 1);
  t.colorSpace = THREE.SRGBColorSpace;
  t.wrapS = THREE.RepeatWrapping;
  t.generateMipmaps = true;
  t.minFilter = THREE.LinearMipmapLinearFilter;
  t.anisotropy = 8;
  t.needsUpdate = true;
  return t;
})();
const tapeMat = new THREE.MeshStandardMaterial({ map: tapeStripes, emissiveMap: tapeStripes, emissive: "#ffffff", emissiveIntensity: 0.12, roughness: 0.32 });
const canvas = grime(new THREE.MeshStandardMaterial({ color: "#23394a", roughness: 0.85, side: THREE.DoubleSide }), { mudAmount: 0.4 });

/* ---------- Turned, bent and lofted parts ---------- */

/**
 * A turned part: (radius, distance along the axis) pairs, listed so that increasing distance faces outward. Corners
 * sharper than 35° keep a hard edge.
 */
export function turn(parent: THREE.Object3D, mat: THREE.Material, profile: [r: number, h: number][], x: number, y: number, z: number, p: Place & { axis?: "x" | "y" | "z"; seg?: number } = {}) {
  const pts: THREE.Vector2[] = [];
  profile.forEach(([r, h], i) => {
    const point = new THREE.Vector2(r, h);
    pts.push(point);
    const [a, b] = [profile[i - 1], profile[i + 1]];
    if (!a || !b) return;
    const bend = Math.abs(Math.atan2(h - a[1], r - a[0]) - Math.atan2(b[1] - h, b[0] - r)) % TAU;
    if (Math.min(bend, TAU - bend) > 35 * deg) pts.push(point.clone());
  });
  const g = new THREE.LatheGeometry(pts, p.seg ?? 32);
  // Doubled corners and points on the axis leave triangles with no area.
  const [at, all] = [g.getAttribute("position"), g.getIndex()!.array];
  const same = (a: number, b: number) => Math.abs(at.getX(a) - at.getX(b)) + Math.abs(at.getY(a) - at.getY(b)) + Math.abs(at.getZ(a) - at.getZ(b)) < 1e-7;
  const kept: number[] = [];
  for (let i = 0; i < all.length; i += 3) {
    const [a, b, c] = [all[i]!, all[i + 1]!, all[i + 2]!];
    if (!same(a, b) && !same(b, c) && !same(c, a)) kept.push(a, b, c);
  }
  g.setIndex(kept);
  if (p.axis === "x") g.rotateZ(-Math.PI / 2);
  else if (p.axis === "z") g.rotateX(Math.PI / 2);
  const m = new THREE.Mesh(g, mat);
  m.position.set(x, y, z);
  m.rotation.set(p.rx ?? 0, p.ry ?? 0, p.rz ?? 0);
  if (p.wear) m.userData.wear = p.wear;
  parent.add(m);
  return m;
}

/**
 * A curved panel of thickness `t` whose outer face runs through a grid of points. `inside` is any point behind it, which
 * says which way is out. Bends sharper than `crease` degrees keep a hard edge.
 */
export function panel(parent: THREE.Object3D, mat: THREE.Material, rows: V3[][], t: number, inside: V3, crease = 32): THREE.Mesh {
  const [nr, nc] = [rows.length, rows[0]!.length];
  const at = (i: number, j: number) => rows[Math.min(nr - 1, Math.max(0, i))]![Math.min(nc - 1, Math.max(0, j))]!;
  const [du, dv, look] = [v3(), v3(), v3()];
  let sense = 0;
  const normals = rows.map((row, i) =>
    row.map((_, j) => {
      const n = v3().crossVectors(du.subVectors(at(i, j + 1), at(i, j - 1)), dv.subVectors(at(i + 1, j), at(i - 1, j))).normalize();
      sense += n.dot(look.subVectors(at(i, j), inside).normalize());
      return n;
    }),
  );
  const flip = sense < 0;
  const back = rows.map((row, i) => row.map((p, j) => p.clone().addScaledVector(normals[i]![j]!, flip ? t : -t)));
  const pos: number[] = [];
  const tri = (a: V3, b: V3, c: V3) => pos.push(a.x, a.y, a.z, b.x, b.y, b.z, c.x, c.y, c.z);
  // `quad` runs a → b along a row and d → c along the next, facing out before `flip`.
  const quad = (a: V3, b: V3, c: V3, d: V3, turned: boolean) => {
    if (turned !== flip) {
      tri(a, c, b);
      tri(a, d, c);
    } else {
      tri(a, b, c);
      tri(a, c, d);
    }
  };
  for (let i = 0; i < nr - 1; i++)
    for (let j = 0; j < nc - 1; j++) {
      quad(rows[i]![j]!, rows[i]![j + 1]!, rows[i + 1]![j + 1]!, rows[i + 1]![j]!, false);
      quad(back[i]![j]!, back[i]![j + 1]!, back[i + 1]![j + 1]!, back[i + 1]![j]!, true);
    }
  for (let j = 0; j < nc - 1; j++) {
    quad(rows[0]![j]!, rows[0]![j + 1]!, back[0]![j + 1]!, back[0]![j]!, true);
    quad(rows[nr - 1]![j]!, rows[nr - 1]![j + 1]!, back[nr - 1]![j + 1]!, back[nr - 1]![j]!, false);
  }
  for (let i = 0; i < nr - 1; i++) {
    quad(rows[i]![0]!, rows[i + 1]![0]!, back[i + 1]![0]!, back[i]![0]!, false);
    quad(rows[i]![nc - 1]!, rows[i + 1]![nc - 1]!, back[i + 1]![nc - 1]!, back[i]![nc - 1]!, true);
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  const m = new THREE.Mesh(toCreasedNormals(g, crease * deg), mat);
  parent.add(m);
  return m;
}

/* ---------- Road wheels ---------- */

/** An 11R22.5 round the x axis. Steer and trailer tyres run on ribs; drive tyres bite with blocks 26/32 in deep. */
function tyre(parent: THREE.Object3D, x: number, drive: boolean, seg: number) {
  const rubber = mats.rubber();
  const { r } = WHEEL;
  const half: [r: number, a: number][] = [
    [0.284, 0.1], [0.292, 0.112], [0.302, 0.1135], [0.31, 0.118], [0.345, 0.1315], [0.352, 0.1345], [0.358, 0.1345],
    [0.405, 0.1395], [0.445, 0.138], [0.452, 0.1395], [0.462, 0.1375], [0.49, 0.129],
  ];
  const depth = drive ? 0.0206 : 0.0145;
  const crown: [number, number][] = drive
    ? [[r - depth - 0.002, 0.111], [r - depth, 0.06], [r - depth, 0]]
    : [[r - 0.012, 0.115], [r - 0.004, 0.1075], [r - 0.003, 0.074], [r - depth, 0.072], [r - depth, 0.063], [r - 0.001, 0.061], [r, 0.034], [r - depth, 0.032], [r - depth, 0.023], [r, 0.021], [r, 0]];
  const outer = [...half, ...crown];
  const profile = [...outer.map(([a, b]): [number, number] => [a, -b]), ...outer.slice(0, -1).reverse()];
  turn(parent, rubber, profile, x, 0, 0, { axis: "x", seg, wear: { mud: 0.4, dust: 0.6 } });
  if (!drive) return;
  // Four rows of blocks, each a frustum standing on the casing.
  const pos: number[] = [];
  const n = 46;
  const p = (a: number, th: number, rad: number) => v3(x + a, rad * Math.cos(th), rad * Math.sin(th));
  const quad = (a: V3, b: V3, c: V3, d: V3) => {
    for (const q of [a, b, c, a, c, d]) pos.push(q.x, q.y, q.z);
  };
  for (const [a0, a1, skew, phase] of [[-0.116, -0.064, 0.3, 0], [-0.055, -0.006, -0.35, 0.5], [0.006, 0.055, 0.35, 0], [0.064, 0.116, -0.3, 0.5]] as const)
    for (let k = 0; k < n; k++) {
      const c = ((k + phase) * TAU) / n;
      const h = (0.39 * TAU) / n;
      const lean = (skew * TAU) / n / 2;
      const [f, g] = [r - depth - 0.004, 0.86];
      const top = (a: number) => r - 0.0015 - Math.max(0, Math.abs(a) - 0.1) * 0.6;
      const [am, wa] = [(a0 + a1) / 2, (a1 - a0) / 2];
      const corner = (s: number, t: number, up: boolean) => {
        const k2 = up ? g : 1;
        return p(am + s * wa * (up ? 0.95 : 1), c + s * lean + t * h * k2, up ? top(am + s * wa) : f);
      };
      const [A, B, C, D] = [corner(-1, -1, true), corner(1, -1, true), corner(1, 1, true), corner(-1, 1, true)];
      const [E, F, G, H] = [corner(-1, -1, false), corner(1, -1, false), corner(1, 1, false), corner(-1, 1, false)];
      quad(A, D, C, B);
      quad(E, A, B, F);
      quad(F, B, C, G);
      quad(G, C, D, H);
      quad(H, D, A, E);
    }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.computeVertexNormals();
  const m = new THREE.Mesh(g, rubber);
  m.userData.wear = { mud: 0.5, dust: 0.8 };
  parent.add(m);
}

const [DISH0, DISH1] = [0.176, 0.2585];
/** How far the dished part of the disc stands from the middle of the rim at radius `r`, and its slope. */
function dish(r: number): [x: number, slope: number] {
  const t = (r - DISH0) / (DISH1 - DISH0);
  const k = 0.052 - WHEEL.offset;
  return [WHEEL.offset + k * t * t * (1.6 - 0.6 * t), (k * t * (3.2 - 1.8 * t)) / (DISH1 - DISH0)];
}
/** The dish with its ten hand holes, drawn sector by sector from each hole's edge out to the sector's. */
function dishGeometry(front: boolean): THREE.BufferGeometry {
  const [pos, nrm, idx]: [number[], number[], number[]] = [[], [], []];
  const [rh, hole, half, thick] = [0.2175, 0.0285, Math.PI / 10, 0.015];
  const edge: [number, number][] = [];
  const walk = (a: [number, number], b: [number, number], n: number) => {
    for (let i = 0; i < n; i++) edge.push([a[0] + ((b[0] - a[0]) * i) / n, a[1] + ((b[1] - a[1]) * i) / n]);
  };
  walk([DISH0, -half], [DISH1, -half], 4);
  walk([DISH1, -half], [DISH1, half], 8);
  walk([DISH1, half], [DISH0, half], 4);
  walk([DISH0, half], [DISH0, -half], 6);
  const n = edge.length;
  const put = (x: number, r: number, th: number, nx: number, nr: number, nt: number) => {
    const [c, s] = [Math.cos(th), Math.sin(th)];
    pos.push(x, r * c, r * s);
    nrm.push(nx, nr * c - nt * s, nr * s + nt * c);
  };
  for (let k = 0; k < 10; k++) {
    const mid = (2 * k + 1) * half;
    for (const side of front ? [1, -1] : [-1]) {
      const start = pos.length / 3;
      const rings = side > 0 || !front ? [0, 0.14, 0.5, 1] : [0, 1];
      for (const t of rings)
        for (const [r1, th1] of edge) {
          const a = Math.atan2(th1 * rh, r1 - rh);
          const [px, py] = [rh + hole * Math.cos(a), hole * Math.sin(a)];
          const r = Math.hypot(px, py) * (1 - t) + r1 * t;
          const [x, slope] = dish(r);
          const l = Math.hypot(1, slope);
          put(x - (side > 0 ? 0 : thick) - (t ? 0 : side * 0.003), r, mid + Math.atan2(py, px) * (1 - t) + th1 * t, side / l, (-side * slope) / l, 0);
        }
      for (let i = 0; i < rings.length - 1; i++)
        for (let j = 0; j < n; j++) {
          const [a, b] = [start + i * n + j, start + i * n + ((j + 1) % n)];
          if (side > 0) idx.push(a, a + n, b, b, a + n, b + n);
          else idx.push(a, b, a + n, b, b + n, a + n);
        }
    }
    // The wall of the hole.
    const start = pos.length / 3;
    for (const depth of [0.003, thick - 0.003])
      for (let j = 0; j < 20; j++) {
        const a = (j * TAU) / 20;
        const [px, py] = [rh + hole * Math.cos(a), hole * Math.sin(a)];
        const r = Math.hypot(px, py);
        put(dish(r)[0] - depth, r, mid + Math.atan2(py, px), 0, -Math.cos(a), -Math.sin(a));
      }
    for (let j = 0; j < 20; j++) {
      const [a, b] = [start + j, start + ((j + 1) % 20)];
      idx.push(a, b, a + 20, b, b + 20, a + 20);
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(nrm, 3));
  g.setIndex(idx);
  return g;
}
/** A forged 22.5 x 8.25 wheel about the x axis, dished towards `face`. Bolted back to back in a pair it shows only its back. */
function disc(parent: THREE.Object3D, x: number, face: 1 | -1, seg: number, front: boolean) {
  const g = node(parent, x, 0, 0, face < 0 ? { ry: Math.PI } : undefined);
  const metal = polished;
  const o = WHEEL.offset;
  // Rim: flanges, bead seats and the drop centre, inside and out.
  turn(g, metal, [[0.284, -0.118], [0.298, -0.118], [0.3, -0.112], [0.298, -0.106], [0.286, -0.104], [0.268, -0.03], [0.268, 0.03], [0.286, 0.104], [0.298, 0.106], [0.3, 0.112], [0.298, 0.118], [0.284, 0.118]], 0, 0, 0, { axis: "x", seg });
  turn(g, metal, [[0.284, 0.118], [0.272, 0.1], [0.2585, 0.052], [0.256, -0.03], [0.272, -0.1], [0.284, -0.118]], 0, 0, 0, { axis: "x", seg });
  g.add(new THREE.Mesh(dishGeometry(front), metal));
  if (front) turn(g, metal, [[0.176, o], [0.108, o], [0.108, o - 0.016]], 0, 0, 0, { axis: "x", seg });
  turn(g, metal, [[0.108, o - 0.0155], [0.176, o - 0.015]], 0, 0, 0, { axis: "x", seg });
}
/** Ten flanged nuts on the 285.75 mm circle, outer ends at `x`. */
function nuts(parent: THREE.Object3D, x: number) {
  for (let i = 0; i < 10; i++) {
    const a = (i * TAU) / 10;
    const [y, z] = [Math.cos(a) * 0.142875, Math.sin(a) * 0.142875];
    cyl(parent, chassis, 0.023, 0.006, x + 0.003, y, z, { axis: "x", seg: 14 });
    cyl(parent, chassis, 0.0188, 0.024, x + 0.017, y, z, { axis: "x", seg: 6 });
    cyl(parent, polished, 0.011, 0.02, x + 0.036, y, z, { axis: "x", seg: 8 });
  }
}

/** A steer wheel for the left side: outer face to +x, tyre centred on x = 0. */
export function steerWheel(seg = 56): THREE.Group {
  const g = new THREE.Group();
  tyre(g, 0, false, seg);
  disc(g, 0, 1, seg, true);
  const o = WHEEL.offset;
  nuts(g, o + 0.002);
  turn(g, chassis, [[0.108, o - 0.02], [0.108, o + 0.03], [0.096, o + 0.04], [0.09, o + 0.075]], 0, 0, 0, { axis: "x", seg: 32 });
  turn(g, polished, [[0.09, o + 0.07], [0.088, o + 0.1], [0.07, o + 0.112], [0, o + 0.114]], 0, 0, 0, { axis: "x", seg: 32 });
  turn(g, chassis, [[0.21, -0.1], [0.215, 0.09], [0.12, 0.14]], 0, 0, 0, { axis: "x", seg: 32 });
  return bakeFree(g, { mudTop: 5, mudBottom: -1, mud: 0.35, dust: 0.3 });
}

/** Both pairs of wheels on one axle, turning together, a wheel a step. `drive` axles show the bolted shaft flange, others an oil cap. */
export function* dualAxling(trackX: number, drive: boolean, seg = 48): Generator<void, THREE.Group> {
  const g = new THREE.Group();
  const o = WHEEL.offset;
  for (const s of sides) {
    const w = node(g, s * trackX, 0, 0, s < 0 ? { ry: Math.PI } : undefined);
    for (const [x, face] of [[-o, 1], [o, -1]] as const) {
      tyre(w, x, drive, seg);
      disc(w, x, face, seg, false);
      yield;
    }
    nuts(w, 0.022);
    turn(w, chassis, [[0.21, -o - 0.1], [0.215, -o + 0.09], [0.12, -0.02]], 0, 0, 0, { axis: "x", seg: 32 });
    if (drive) {
      turn(w, chassis, [[0.108, -0.02], [0.108, 0.05], [0.094, 0.07], [0.09, 0.13], [0.112, 0.14], [0.112, 0.157], [0.05, 0.16], [0.046, 0.176], [0, 0.178]], 0, 0, 0, { axis: "x", seg: 32 });
      for (let i = 0; i < 8; i++) cyl(w, polished, 0.0125, 0.022, 0.168, Math.cos((i * TAU) / 8) * 0.088, Math.sin((i * TAU) / 8) * 0.088, { axis: "x", seg: 6 });
    } else {
      turn(w, chassis, [[0.108, -0.02], [0.108, 0.05], [0.09, 0.07], [0.086, 0.115]], 0, 0, 0, { axis: "x", seg: 32 });
      turn(w, polished, [[0.086, 0.112], [0.094, 0.116], [0.094, 0.126], [0.07, 0.13], [0.066, 0.158], [0, 0.162]], 0, 0, 0, { axis: "x", seg: 28 });
      for (let i = 0; i < 6; i++) cyl(w, polished, 0.008, 0.012, 0.13, Math.cos((i * TAU) / 6) * 0.082, Math.sin((i * TAU) / 6) * 0.082, { axis: "x", seg: 6 });
    }
    yield;
  }
  return yield* bakingFree(g, { mudTop: 5, mudBottom: -1, mud: 0.35, dust: 0.3 });
}

/* ---------- Parts trailers share ---------- */

/** A convoluted air spring between two plates. */
export function airSpring(parent: THREE.Object3D, x: number, y0: number, y1: number, z: number, r = 0.125) {
  const h = y1 - y0;
  const rubber = mats.hose();
  turn(parent, rubber, [[r * 0.62, 0], [r * 0.95, h * 0.1], [r, h * 0.25], [r * 0.93, h * 0.42], [r * 0.86, h * 0.5], [r * 0.93, h * 0.58], [r, h * 0.75], [r * 0.95, h * 0.9], [r * 0.62, h]], x, y0, z, { seg: 26 });
  cyl(parent, chassis, r * 0.72, 0.012, x, y0, z, { seg: 22 });
  cyl(parent, chassis, r * 0.72, 0.012, x, y1, z, { seg: 22 });
}
/** A spring brake chamber lying along z. */
export function brakeChamber(parent: THREE.Object3D, x: number, y: number, z: number, dir = 1) {
  turn(parent, chassis, [[0.03, -0.14], [0.07, -0.13], [0.08, -0.06], [0.086, -0.055], [0.086, -0.035], [0.08, -0.03], [0.08, 0.03], [0.086, 0.035], [0.086, 0.055], [0.076, 0.06], [0.05, 0.09], [0.02, 0.095]], x, y, z, { axis: "z", seg: 24 });
  bar(parent, bright, v3(x, y, z + dir * 0.09), v3(x, y, z + dir * 0.2), 0.011, 8);
}
/** An axle beam under trailing arms with air springs, brakes and dampers. `frameY` is the underside of the frame. */
function trailerAxle(g: THREE.Object3D, z: number, trackX: number, frameY: number, armX: number) {
  const y = WHEEL.axleY;
  cyl(g, chassis, 0.0635, 2 * trackX - 0.3, 0, y, z, { axis: "x", seg: 24 });
  for (const s of sides) {
    const x = s * armX;
    // Hanger, trailing arm and spring seat.
    prism(g, chassis, [[z + 0.62, frameY], [z + 0.4, frameY], [z + 0.44, y + 0.06], [z + 0.5, y - 0.02], [z + 0.56, y - 0.02], [z + 0.6, y + 0.06]], 0.11, "zy", x, { bevel: 0.008 });
    cyl(g, bright, 0.035, 0.16, x, y + 0.05, z + 0.51, { axis: "x", seg: 16 });
    prism(g, chassis, [[z + 0.52, y + 0.1], [z + 0.1, y + 0.13], [z - 0.36, y + 0.1], [z - 0.36, y + 0.06], [z - 0.1, y - 0.02], [z + 0.1, y - 0.03], [z + 0.52, y]], 0.08, "zy", x, { bevel: 0.008 });
    box(g, chassis, 0.13, 0.22, 0.2, x, y + 0.01, z, { r: 0.02 });
    airSpring(g, x, y + 0.105, frameY, z - 0.3, 0.13);
    bar(g, chassis, v3(x - s * 0.1, y + 0.08, z + 0.1), v3(x - s * 0.1, frameY, z + 0.32), 0.03, 14);
    bar(g, bright, v3(x - s * 0.1, y + 0.02, z + 0.07), v3(x - s * 0.1, y + 0.16, z + 0.15), 0.016, 10);
    brakeChamber(g, s * (armX - 0.17), y + 0.14, z - 0.2);
    // Camshaft and slack adjuster.
    bar(g, bright, v3(s * (armX - 0.19), y + 0.02, z + 0.08), v3(s * (trackX - 0.3), y + 0.02, z + 0.08), 0.019, 10);
    box(g, bright, 0.03, 0.17, 0.05, s * (armX - 0.17), y + 0.09, z + 0.045, { rx: -0.3 });
  }
}
/** Two-speed landing gear, wound up for the road. */
function landingGear(g: THREE.Object3D, z: number, top: number, x: number) {
  for (const s of sides) {
    box(g, chassis, 0.115, top - 0.62, 0.115, s * x, (top + 0.62) / 2, z, { r: 0.012 });
    box(g, bright, 0.092, 0.24, 0.092, s * x, 0.54, z, { r: 0.008 });
    box(g, chassis, 0.27, 0.022, 0.27, s * x, 0.385, z, { r: 0.006 });
    cyl(g, chassis, 0.03, 0.16, s * x, 0.415, z, { axis: "x", seg: 12 });
    box(g, chassis, 0.2, 0.14, 0.17, s * x, top - 0.28, z, { r: 0.015 });
    beam(g, chassis, v3(s * x, 0.82, z - 0.04), v3(s * (x - 0.16), top - 0.01, z - 0.62), 0.05, 0.05);
    beam(g, chassis, v3(s * x, 0.9, z), v3(s * 0.12, top - 0.04, z), 0.045, 0.045);
  }
  bar(g, bright, v3(x, top - 0.28, z), v3(-x, top - 0.28, z), 0.016, 10);
  // Crank on the driver's side, folded away.
  tube(g, bright, [v3(x + 0.08, top - 0.28, z), v3(x + 0.2, top - 0.28, z), v3(x + 0.23, top - 0.31, z + 0.03), v3(x + 0.24, top - 0.34, z + 0.33), v3(x + 0.14, top - 0.34, z + 0.37)], 0.011, { seg: 24 });
}
/** A run of 2 in reflective tape from `a` to `b` on a surface facing `out`; `white` for a plain strip. */
export function tape(g: THREE.Object3D, a: V3, b: V3, out: V3, white = false, w = 0.05) {
  const d = b.clone().sub(a);
  const len = d.length();
  d.normalize();
  const strip = new THREE.PlaneGeometry(len, w);
  const uv = strip.getAttribute("uv");
  for (let i = 0; i < uv.count; i++) uv.setX(i, white ? 0.8 : (uv.getX(i) * len) / 0.457);
  const m = new THREE.Mesh(strip, tapeMat);
  m.quaternion.setFromRotationMatrix(new THREE.Matrix4().makeBasis(d, v3().crossVectors(out, d), out));
  m.position.copy(a).add(b).multiplyScalar(0.5).addScaledVector(out, 0.0015);
  g.add(m);
}
/** Open grating: bearing bars along z and cross rods. */
export function grating(g: THREE.Object3D, mat: THREE.Material, w: number, d: number, x: number, y: number, z: number, ry = 0) {
  const n = node(g, x, y, z, { ry });
  const [bars, rods] = [Math.round(w / 0.036), Math.round(d / 0.1)];
  for (let i = 0; i <= bars; i++) box(n, mat, 0.005, 0.03, d, -w / 2 + (i * w) / bars, 0, 0, { r: 0 });
  for (let i = 0; i <= rods; i++) box(n, mat, w, i % rods ? 0.008 : 0.03, 0.006, 0, i % rods ? 0.01 : 0, -d / 2 + (i * d) / rods, { r: 0 });
}
/** A small sealed marker lamp facing `yaw`. */
function marker(g: THREE.Object3D, lens: THREE.Material, x: number, y: number, z: number, yaw: number) {
  const n = node(g, x, y, z, { ry: yaw });
  box(n, chassis, 0.1, 0.05, 0.014, 0, 0, 0.004, { r: 0.006 });
  box(n, lens, 0.082, 0.034, 0.016, 0, 0, 0.014, { r: 0.008 });
}
/** The round stop, tail and turn lamps, three a side, in a steel light box. */
function tailLamps(g: THREE.Object3D, lens: Lenses, y: number, z: number, x: number) {
  for (const s of sides) {
    box(g, chassis, 0.5, 0.15, 0.05, s * x, y, z + 0.025, { r: 0.012 });
    [lens.red, lens.red, lens.amber].forEach((m, i) => {
      const lx = s * (x - 0.16 + i * 0.16);
      cyl(g, chassis, 0.062, 0.02, lx, y, z - 0.004, { axis: "z", seg: 24 });
      cyl(g, m, 0.052, 0.022, lx, y, z - 0.012, { axis: "z", seg: 24 });
    });
  }
}
/** The same wheels with a tenth of the triangles, for wide shots: one steer wheel, or both pairs on an axle. */
export function lightWheels(trackX?: number): THREE.Group {
  const g = new THREE.Group();
  const seg = 16;
  const o = WHEEL.offset;
  const rubber: [number, number][] = [[0.29, -0.118], [0.42, -0.14], [0.531, -0.1], [0.531, 0.1], [0.42, 0.14], [0.29, 0.118]];
  const out: [number, number][] = [[0.3, 0.115], [0.262, 0.05], [0.18, o], [0.11, o], [0.095, o + 0.09], [0, o + 0.1]];
  const deep: [number, number][] = [[0.3, 0.115], [0.256, -0.03], [0.18, -o + 0.02], [0.1, -o + 0.02], [0.1, 0], [0, 0.01]];
  for (const s of trackX ? sides : [1]) {
    const w = node(g, trackX ? s * trackX : 0, 0, 0, s < 0 ? { ry: Math.PI } : undefined);
    for (const x of trackX ? [-o, o] : [0]) turn(w, mats.rubber(), rubber, x, 0, 0, { axis: "x", seg });
    turn(w, polished, trackX ? deep : out, trackX ? o : 0, 0, 0, { axis: "x", seg });
    turn(w, polished, [[0, -0.12], [0.285, -0.115]], trackX ? -o : 0, 0, 0, { axis: "x", seg });
  }
  return bakeFree(g, { mudTop: 5, mudBottom: -1, mud: 0.35, dust: 0.3 });
}
function mudFlap(g: THREE.Object3D, x: number, z: number, top: number, w = 0.6) {
  box(g, mats.hose(), w, top - 0.24, 0.012, x, (top + 0.24) / 2, z, { r: 0.004 });
  beam(g, bright, v3(x - w / 2, top, z), v3(x + w / 2, top, z), 0.03, 0.03);
  box(g, alu, w * 0.98, 0.09, 0.004, x, 0.3, z - 0.009, { r: 0 });
}
/** The upper coupler: a flat plate with the 2 in kingpin under it. */
function coupler(g: THREE.Object3D) {
  const y = TRAILER.plateY;
  box(g, bright, 1.1, 0.012, 1.5, 0, y + 0.006, 0.1, { r: 0.003 });
  turn(g, bright, [[0, -0.088], [0.044, -0.088], [0.044, -0.066], [0.0254, -0.06], [0.0254, -0.03], [0.0365, -0.024], [0.0365, 0]], 0, y, 0, { seg: 24 });
}

/** What every trailer can do. */
export interface Trailer {
  group: THREE.Group;
  /** Where the lines from the tractor plug in, in the trailer's frame. */
  sockets: V3[];
  roll(angle: number): void;
}

/* ---------- The walking-floor trailer ---------- */

export interface WalkingFloorTrailer extends Trailer {
  /** Slat groups, metres from the discharge end of their stroke towards the nose, 0 to 0.2. */
  floor(at: readonly [number, number, number]): void;
  /** Barn doors: 0 shut, 1 folded right back along the outside of the walls. */
  doors(open: number): void;
  /** Roll tarp: 0 rolled up on the left rail, 1 drawn over the load. */
  tarp(cover: number): void;
  /**
   * The load's surface: heights above the floor in metres on the {@link LOAD} grid, across from the left wall then along
   * from the doors. `moved` is how far the load has travelled towards the doors, so what lies on top travels with it.
   * Null empties the trailer.
   */
  setLoad(heights: ArrayLike<number> | null, moved?: number): void;
  /** Takes the left wall and the load away, to show the slats and what drives them. */
  open(on: boolean): void;
}

/** The slat: a hollow aluminium extrusion that clips over its bearings, seen along its length. */
function slatShape(): THREE.Shape {
  const [w, h, t] = [FLOOR.slatW / 2, FLOOR.slatH, 0.0045];
  const s = new THREE.Shape();
  const pts: [number, number][] = [
    [-w, 0], [w, 0], [w, -0.012], [w + 0.005, -0.014], [w + 0.005, -0.018], [w, -0.02], [w, -h], [w - 0.018, -h], [w - 0.018, -h + t], [w - t, -h + t], [w - t, -t], [-w + t, -t],
    [-w + t, -h + t], [-w + 0.018, -h + t], [-w + 0.018, -h], [-w, -h], [-w, -0.02], [-w - 0.005, -0.018], [-w - 0.005, -0.014], [-w, -0.012],
  ];
  s.setFromPoints(pts.reverse().map(([x, y]) => new THREE.Vector2(x, y)));
  return s;
}
/** Which group slat `i` belongs to: 1, 4, 7… then 2, 5, 8… then 3, 6, 9…. */
const slatX = (i: number) => TRAILER.innerW / 2 - (i + 0.5) * FLOOR.pitch;

/** One moving group: its eight slats, their shoes, the cross-drive, the clamps and the rod. It moves as one piece. */
function floorGroup(k: number): THREE.Group {
  const g = new THREE.Group();
  const { floorY } = TRAILER;
  const { driveZ, step, slats, groups, rod } = FLOOR;
  const [z0, z1] = [TAIL + 0.05, NOSE - 0.3];
  const shape = slatShape();
  const z = driveZ + (1 - k) * step - FLOOR.stroke / 2;
  const under = floorY - FLOOR.slatH;
  const tubeY = under - 0.1;
  for (let i = k; i < slats; i += groups) {
    const geometry = new THREE.ExtrudeGeometry(shape, { depth: z1 - z0, bevelEnabled: false, steps: 1 });
    const m = new THREE.Mesh(geometry, alu);
    m.position.set(slatX(i), floorY, z0);
    m.userData.wear = { mud: 0.35, dust: 0.35 };
    g.add(m);
    // Drive shoe: a steel bridge bolted up into the slat through its top.
    box(g, bright, 0.052, 0.075, 0.17, slatX(i), under - 0.03, z, { r: 0.006 });
    box(g, bright, 0.058, 0.014, 0.24, slatX(i), under + 0.008, z, { r: 0.004 });
    for (const dz of [-0.095, 0.095]) cyl(g, bright, 0.009, 0.004, slatX(i), floorY + 0.0005, z + dz, { seg: 14 });
    for (const dz of [-0.06, 0.06]) cyl(g, bright, 0.01, 0.014, slatX(i), under - 0.071, z + dz, { seg: 6 });
  }
  // Cross-drive: a box tube from slat to slat, and the split clamp that grips the rod under it.
  const [xa, xb] = [slatX(k), slatX(slats - groups + k)];
  box(g, drivePaint, xa - xb + 0.12, 0.062, 0.12, (xa + xb) / 2, tubeY, z, { r: 0.01 });
  const x = cylinderX(k);
  const y = CYL_Y;
  for (const dz of [-0.07, 0.07]) {
    box(g, drivePaint, 0.118, 0.1, 0.05, x, y + 0.04, z + dz, { r: 0.012 });
    box(g, bright, 0.118, 0.045, 0.05, x, y - 0.043, z + dz, { r: 0.012 });
    for (const s of sides) cyl(g, bright, 0.009, 0.13, x + s * 0.048, y - 0.01, z + dz, { seg: 6 });
  }
  // The rod, and the thicker extension that carries it past the other cross-drives to its front bearing.
  const gland = driveZ - 0.86;
  cyl(g, bright, rod / 2, 0.62, x, y, gland - 0.62 / 2 + 0.06, { axis: "z", seg: 24 });
  cyl(g, bright, 0.034, driveZ + 0.82 - gland - 0.06, x, y, (driveZ + 0.82 + gland + 0.06) / 2, { axis: "z", seg: 24 });
  return bakeFree(g, { mudTop: 1.4, mudBottom: 0.6, mud: 0.4, dust: 0.3 });
}
/** The cylinders lie side by side, 5 in apart, the first on the driver's side. */
const cylinderX = (k: number) => (1 - k) * 0.127;
const CYL_Y = 1.135;

/** What holds the floor up and pushes it: channels, bearings and the drive unit's fixed half. */
function floorBed(g: THREE.Object3D) {
  const { floorY } = TRAILER;
  const { driveZ, slats, bore } = FLOOR;
  const under = floorY - FLOOR.slatH;
  const [bay0, bay1] = [driveZ - 0.68, driveZ + 0.68];
  for (let i = 0; i < slats; i++) {
    for (const [a, b] of [[TAIL + 0.08, bay0], [bay1, NOSE - 0.1]] as const) {
      box(g, alu, 0.034, 0.03, b - a, slatX(i), under - 0.015, (a + b) / 2, { r: 0 });
      // Plastic bearings saddle the channel at every second cross-member.
      for (let z = a + 0.2; z < b; z += 0.61) box(g, plastic, 0.07, 0.022, 0.15, slatX(i), under + 0.012, z, { r: 0 });
    }
    // The seal that closes the gap between this slat and the next.
    if (i) box(g, mats.hose(), FLOOR.pitch - FLOOR.slatW - 0.002, 0.004, TRAILER.length - 0.2, (slatX(i) + slatX(i - 1)) / 2, floorY - 0.0085, (TAIL + NOSE) / 2, { r: 0 });
  }
  // Drive frame: two heavy cross channels, side plates, and the front bearing block for the rods.
  for (const z of [driveZ - 0.86, driveZ + 0.7]) {
    box(g, chassis, 2.42, 0.17, 0.014, 0, 1.215, z, { r: 0.002 });
    for (const y of [1.14, 1.295]) box(g, chassis, 2.42, 0.014, 0.08, 0, y, z + 0.04, { r: 0.002 });
  }
  for (const s of sides) box(g, chassis, 0.014, 0.12, 1.56, s * 0.42, 1.12, driveZ - 0.08, { r: 0.002 });
  for (const s of sides) {
    // Rails the cross-drives ride on, faced with plastic.
    box(g, chassis, 0.05, 0.03, 1.2, s * 0.9, 1.17, driveZ - 0.1);
    box(g, plastic, 0.05, 0.008, 1.2, s * 0.9, 1.189, driveZ - 0.1, { r: 0 });
  }
  for (let k = 0; k < 3; k++) {
    const x = cylinderX(k);
    const back = driveZ - 0.86;
    // Barrel, end cap, gland and mounting block.
    cyl(g, drivePaint, bore / 2 + 0.008, 0.36, x, CYL_Y, back - 0.24, { axis: "z", seg: 30 });
    box(g, bright, 0.123, 0.13, 0.07, x, CYL_Y, back - 0.035, { r: 0.012 });
    box(g, bright, 0.123, 0.13, 0.08, x, CYL_Y, back - 0.45, { r: 0.012 });
    for (const [dx, dy] of [[1, 1], [1, -1], [-1, 1], [-1, -1]] as const) cyl(g, bright, 0.009, 0.02, x + dx * 0.048, CYL_Y + dy * 0.048, back + 0.012, { axis: "z", seg: 6 });
    cyl(g, bright, 0.042, 0.1, x, CYL_Y, back - 0.53, { axis: "z", seg: 20 });
    box(g, bright, 0.123, 0.12, 0.06, x, CYL_Y, driveZ + 0.7, { r: 0.012 });
    // Pressure and return lines to the valve block.
    for (const [dz, dy] of [[-0.05, 0], [-0.45, 0.02]] as const)
      tube(g, bright, [v3(x, CYL_Y - 0.065, back + dz), v3(x, CYL_Y - 0.11 - dy, back + dz), v3(x - 0.05, CYL_Y - 0.125 - dy, back + dz - 0.02), v3(-0.36, CYL_Y - 0.125 - dy, back + dz - 0.02 - k * 0.03), v3(-0.42, CYL_Y - 0.06, back - 0.24 - k * 0.03)], 0.0085, { seg: 26, radial: 8 });
  }
  box(g, bright, 0.16, 0.14, 0.26, -0.5, CYL_Y + 0.01, driveZ - 1.1, { r: 0.01 });
  box(g, bright, 0.1, 0.09, 0.3, -0.5, CYL_Y - 0.01, driveZ - 0.45, { r: 0.01 });
  cyl(g, bright, 0.016, 0.16, -0.62, CYL_Y + 0.02, driveZ - 1.1, { axis: "x", seg: 10 });
  // The rod the last cross-drive trips to switch the valve at each end of the stroke.
  bar(g, bright, v3(-0.5, CYL_Y + 0.02, driveZ - 0.9), v3(-0.5, CYL_Y + 0.02, driveZ + 0.62), 0.008, 8);
  // Supply pipes from the nose.
  for (const x of [-0.56, -0.62]) tube(g, bright, [v3(x, 1.24, 0.86), v3(x, 1.165, 0.7), v3(x, 1.165, 0.4), v3(x, 1.155, -1), v3(x, 1.155, driveZ + 0.8), v3(x + 0.06, 1.14, driveZ - 0.95)], 0.0135, { seg: 40 });
}

function* trailerBody(lens: Lenses): Generator<void, { body: THREE.Group; left: THREE.Group }> {
  const body = new THREE.Group();
  const left = new THREE.Group();
  const { width, railY, innerW, tandem, spread, trackX } = TRAILER;
  const hw = width / 2;
  const wallX = innerW / 2;
  const [z0, z1] = [TAIL + 0.1, NOSE];

  yield;
  // Cross-members, bottom rails and the box frame under the wheels.
  for (let z = NOSE - 0.12; z > TAIL + 0.1; z -= 0.305) {
    if (Math.abs(z - FLOOR.driveZ + 0.08) < 0.9) continue;
    box(body, alu, 2 * wallX, 0.007, 0.07, 0, 1.294, z, { r: 0 });
    box(body, alu, 2 * wallX, 0.09, 0.006, 0, 1.248, z, { r: 0 });
    box(body, alu, 2 * wallX, 0.007, 0.07, 0, 1.202, z, { r: 0 });
  }
  floorBed(body);
  box(body, alu, 2 * wallX, 0.006, 0.34, 0, TRAILER.floorY + 0.006, NOSE - 0.22, { r: 0 });
  coupler(body);
  for (const s of sides) {
    const wall = s > 0 ? left : body;
    prism(body, alu, [[1.17, 0], [hw, 0], [hw, 0.035], [hw - 0.012, 0.05], [hw - 0.012, 0.2], [hw - 0.03, 0.235], [wallX, 0.235], [wallX, 0.12], [1.17, 0.12]].map(([x, y]): [number, number] => [s * x!, 1.165 + y!]), z1 - z0, "xy", (z0 + z1) / 2, { bevel: 0 });
    // Smooth sheet inside, hat-section posts outside every 24 in.
    box(wall, alu, 0.006, railY - 1.38, z1 - z0 - 0.02, s * (wallX + 0.004), (railY + 1.38) / 2, (z0 + z1) / 2, { r: 0 });
    for (let i = 0; i <= 23; i++) {
      const z = z1 - 0.13 - i * 0.6095;
      const hat: [number, number][] = [[0.007, -0.075], [0.01, -0.075], [0.01, -0.047], [0.045, -0.034], [0.051, -0.028], [0.051, 0.028], [0.045, 0.034], [0.01, 0.047], [0.01, 0.075], [0.007, 0.075]];
      prism(wall, alu, hat.map(([x, dz]): [number, number] => [s * (wallX + x), z + dz]), railY - 1.42, "xz", (railY + 1.38) / 2, { bevel: 0 });
      for (const y of [1.46, 1.52, railY - 0.12, railY - 0.06]) for (const dz of [-0.061, 0.061]) cyl(wall, alu, 0.007, 0.006, s * (wallX + 0.0125), y, z + dz, { axis: "x", seg: 6 });
    }
    // Top rail.
    prism(wall, alu, [[wallX - 0.004, railY - 0.13], [wallX - 0.004, railY], [hw - 0.01, railY], [hw, railY - 0.01], [hw, railY - 0.1], [wallX + 0.02, railY - 0.13]].map(([x, y]): [number, number] => [s * x!, y!]), z1 - z0, "xy", (z0 + z1) / 2, { bevel: 0 });
    // Reflective tape along the bottom rail and marker lamps front, middle and rear.
    tape(body, v3(s * (hw - 0.012), 1.29, z1 - 0.3), v3(s * (hw - 0.012), 1.29, z1 - 4.1), v3(s, 0, 0));
    tape(body, v3(s * (hw - 0.012), 1.29, z1 - 5.4), v3(s * (hw - 0.012), 1.29, z1 - 9.2), v3(s, 0, 0));
    tape(body, v3(s * (hw - 0.012), 1.29, z1 - 10.4), v3(s * (hw - 0.012), 1.29, z0 + 0.1), v3(s, 0, 0));
    marker(body, lens.amber, s * (hw - 0.012), 1.22, z1 - 0.12, (s * Math.PI) / 2);
    marker(body, lens.amber, s * (hw - 0.012), 1.22, (z0 + z1) / 2, (s * Math.PI) / 2);
    marker(body, lens.red, s * (hw - 0.012), 1.22, z0 + 0.12, (s * Math.PI) / 2);
  }

  yield;
  // Nose: a ribbed bulkhead between round corner posts, with a step ladder and a window to watch the load.
  box(body, alu, 2 * wallX, railY - 1.2, 0.008, 0, (railY + 1.2) / 2, NOSE - 0.045, { r: 0 });
  for (const s of sides) turn(body, alu, [[0.05, 1.17], [0.05, railY]], s * (hw - 0.055), 0, NOSE - 0.055, { seg: 20 });
  for (const x of [-0.95, -0.48, 0, 0.48, 0.95]) box(body, alu, 0.09, railY - 1.3, 0.045, x, (railY + 1.26) / 2, NOSE - 0.02, { r: 0.006 });
  box(body, alu, 2 * wallX, 0.11, 0.09, 0, railY - 0.055, NOSE - 0.02, { r: 0.01 });
  box(body, alu, 2 * wallX, 0.16, 0.06, 0, 1.25, NOSE - 0.02, { r: 0.006 });
  ladder(body, alu, v3(-0.72, 1.35, NOSE + 0.09), v3(-0.72, railY - 0.02, NOSE + 0.09), 0.4, 0.305);
  for (const y of [1.5, 2.6, railY - 0.1]) for (const dx of [-0.2, 0.2]) bar(body, alu, v3(-0.72 + dx, y, NOSE), v3(-0.72 + dx, y, NOSE + 0.09), 0.014, 6);
  for (const s of sides) marker(body, lens.amber, s * 1.14, railY - 0.055, NOSE + 0.025, 0);
  box(body, chassis, 0.5, 0.2, 0.012, 0, 1.6, NOSE + 0.008, { r: 0.003 });
  for (const [x, y] of [[0.16, 1.62], [-0.16, 1.62], [0, 1.56]] as const) turn(body, bright, [[0.034, 0], [0.034, 0.02], [0.022, 0.026], [0.02, 0.045], [0, 0.046]], x, y, NOSE + 0.01, { axis: "z", seg: 16 });

  yield;
  // Rear frame, sill, lamps and the under-ride guard, its lower edge 22 in off the road.
  const rz = TAIL + 0.05;
  for (const s of sides) box(body, alu, 0.075, railY - 1.17, 0.1, s * (hw - 0.0375), (railY + 1.17) / 2, rz, { r: 0.008 });
  box(body, alu, 2 * hw, 0.16, 0.1, 0, 1.235, rz, { r: 0.008 });
  box(body, alu, 2 * hw - 0.02, 0.1, 0.08, 0, railY - 0.03, rz, { r: 0.01 });
  tailLamps(body, lens, 1.235, TAIL - 0.003, 0.9);
  for (const x of [-0.16, 0, 0.16]) marker(body, lens.red, x, 1.27, TAIL - 0.001, Math.PI);
  tape(body, v3(-0.56, 1.195, TAIL), v3(0.56, 1.195, TAIL), v3(0, 0, -1));
  for (const s of sides) {
    const up = v3(s * (hw - 0.0375), railY - 0.02, TAIL);
    tape(body, up, up.clone().add(v3(0, -0.3, 0)), v3(0, 0, -1), true);
    tape(body, up.clone().add(v3(-s * 0.03, 0, 0)), up.clone().add(v3(-s * 0.33, 0, 0)), v3(0, 0, -1), true);
    beam(body, chassis, v3(s * 0.62, 1.16, TAIL + 0.12), v3(s * 0.62, 0.6, TAIL + 0.09), 0.08, 0.1);
    beam(body, chassis, v3(s * 0.62, 0.66, TAIL + 0.14), v3(s * 0.62, 1.15, TAIL + 0.75), 0.06, 0.06);
  }
  box(body, chassis, 2.42, 0.11, 0.1, 0, 0.614, TAIL + 0.07, { r: 0.012 });
  tape(body, v3(-1.2, 0.614, TAIL + 0.02), v3(1.2, 0.614, TAIL + 0.02), v3(0, 0, -1));

  yield;
  // Running gear: sub-frame rails, axles, tanks, flaps.
  for (const s of sides) {
    box(body, chassis, 0.09, 0.2, 3.6, s * 0.52, 1.095, tandem + 0.12, { r: 0.008 });
    mudFlap(body, s * trackX, tandem - spread / 2 - 0.68, 1.02);
  }
  for (const z of [tandem + 1.7, tandem + 0.62, tandem, tandem - 0.62, tandem - 1.4]) box(body, chassis, 0.96, 0.12, 0.07, 0, 1.09, z);
  for (const d of [1, -1]) trailerAxle(body, tandem + (d * spread) / 2, trackX, 0.995, 0.52);
  for (const z of [tandem + 1.32, tandem - 1.12]) turn(body, chassis, [[0, -0.36], [0.09, -0.345], [0.12, -0.31], [0.12, 0.31], [0.09, 0.345], [0, 0.36]], 0, 0.88, z, { axis: "x", seg: 28 });
  landingGear(body, TRAILER.landing, 1.198, 0.92);
  for (const s of sides) box(body, chassis, 0.2, 0.05, 1.4, s * 0.88, 1.175, TRAILER.landing - 0.3);
  yield;
  // Air tanks' lines run along the frame to the brakes.
  for (const s of sides) tube(body, mats.hose(), [v3(s * 0.2, 1.17, NOSE), v3(s * 0.25, 1.17, 0.6), v3(s * 0.3, 1.175, -2), v3(s * 0.32, 1.175, -4.3), v3(s * 0.7, 1.16, -5.4), v3(s * 0.4, 1.16, -7), v3(s * 0.3, 1.15, -10), v3(s * 0.12, 1.0, tandem + 1.3)], 0.0095, { seg: 60, radial: 6 });

  yield;
  // Tarp bows and the ridge strap, kept inside 13 ft 6 in.
  for (let i = 0; i <= 9; i++) {
    const z = NOSE - 0.7 - i * 1.46;
    tube(body, bright, Array.from({ length: 7 }, (_, k) => v3((k / 3 - 1) * wallX, bow(k / 6), z)), 0.0135, { seg: 14, radial: 8 });
  }
  return { body, left };
}
/** Height of the tarp bows across the trailer. */
const bow = (u: number) => TRAILER.railY - 0.012 + 0.055 * Math.sin(u * Math.PI);

/** Folded back, a door comes to rest on its lock rods against the side of the trailer. */
const DOOR_SWING = 260 * deg;
function barnDoor(s: number, light: boolean): THREE.Group {
  // Built shut, about its hinge line at the rear corner.
  const g = new THREE.Group();
  const [w, y0, y1] = [TRAILER.width / 2 - 0.012, 1.33, TRAILER.railY - 0.09];
  const x = (d: number) => -s * d;
  const h = y1 - y0;
  box(g, alu, w - 0.02, h, 0.008, x(w / 2), (y0 + y1) / 2, -0.02, { r: 0 });
  const soft = { r: light ? 0 : 0.006 };
  for (const d of [0.05, w - 0.045]) box(g, alu, 0.08, h, 0.05, x(d), (y0 + y1) / 2, -0.03, soft);
  for (let i = 0; i <= 6; i++) box(g, alu, w - 0.02, 0.075, 0.046, x(w / 2), y0 + 0.04 + (i * (h - 0.08)) / 6, -0.03, soft);
  if (s > 0) box(g, chassis, 0.05, h, 0.02, x(w - 0.002), (y0 + y1) / 2, -0.016, { r: 0 });
  // Hinge straps and pins.
  for (let i = 0; i < 6 && !light; i++) {
    const y = y0 + 0.14 + (i * (h - 0.28)) / 5;
    box(g, bright, 0.265, 0.05, 0.01, x(0.1075), y, -0.058, { r: 0.003 });
    cyl(g, bright, 0.014, 0.085, x(-0.025), y, -0.058, { seg: 12 });
    box(g, bright, 0.03, 0.03, 0.06, x(-0.012), y, -0.028, { r: 0.004 });
  }
  // Two lock rods with cams top and bottom, guides and a hinged handle.
  for (const d of [w * 0.44, w - 0.16]) {
    bar(g, bright, v3(x(d), y0 - 0.06, -0.085), v3(x(d), y1 + 0.05, -0.085), 0.0135, light ? 4 : 12);
    if (light) continue;
    for (const y of [y0 - 0.05, y1 + 0.04]) box(g, bright, 0.055, 0.03, 0.05, x(d), y, -0.075, { r: 0.006 });
    for (const y of [y0 + 0.25, y0 + 0.95, y0 + 1.75, y1 - 0.25]) box(g, bright, 0.07, 0.035, 0.05, x(d), y, -0.075, { r: 0.006 });
    const hy = y0 + (d > w / 2 ? 0.52 : 0.4);
    box(g, bright, 0.42, 0.035, 0.012, x(d - 0.2), hy, -0.1, { r: 0.005 });
    box(g, bright, 0.05, 0.08, 0.04, x(d - 0.38), hy, -0.08, { r: 0.006 });
  }
  tape(g, v3(x(0.12), y0 + 0.03, -0.054), v3(x(w - 0.1), y0 + 0.03, -0.054), v3(0, 0, -1));
  const baked = bakeFree(g, WEAR);
  // The pins stand outboard of the door's face, so that it can fold right back outside the wall.
  const hinge = new THREE.Group();
  hinge.position.set(s * (TRAILER.width / 2 + 0.02), 0, TAIL - 0.062);
  baked.position.set(-s * 0.025, 0, 0.058);
  hinge.add(baked);
  return hinge;
}

/** The walking-floor body for wide shots, from the same dimensions. */
/** A light rig's trailer body, a side a step: made at once, it took 4 to 12 ms in bun. */
function* lightBody(lens: Lenses): Generator<void, { body: THREE.Group; left: THREE.Group }> {
  const [body, left] = [new THREE.Group(), new THREE.Group()];
  const { width, railY, innerW, tandem, spread, trackX } = TRAILER;
  const [hw, wallX] = [width / 2, innerW / 2];
  const mid = (NOSE + TAIL) / 2;
  const flat = { r: 0 };
  box(body, alu, innerW, 0.06, TRAILER.length - 0.2, 0, 1.25, mid, flat);
  box(body, drivePaint, 0.5, 0.16, 1.9, 0, 1.13, FLOOR.driveZ - 0.2, flat);
  for (const s of sides) {
    const wall = s > 0 ? left : body;
    box(body, alu, hw - 1.17, 0.235, TRAILER.length - 0.1, s * (hw + 1.17) * 0.5, 1.282, mid, flat);
    box(wall, alu, 0.006, railY - 1.38, TRAILER.length - 0.12, s * (wallX + 0.004), (railY + 1.38) / 2, mid, flat);
    box(wall, alu, 0.06, 0.13, TRAILER.length - 0.1, s * (hw - 0.03), railY - 0.065, mid, flat);
    for (let i = 0; i <= 23; i++) box(wall, alu, 0.044, railY - 1.42, 0.08, s * (wallX + 0.029), (railY + 1.38) / 2, NOSE - 0.13 - i * 0.6095, flat);
    tape(body, v3(s * hw, 1.29, NOSE - 0.3), v3(s * hw, 1.29, TAIL + 0.2), v3(s, 0, 0));
    box(body, chassis, 0.115, 0.8, 0.115, s * 0.92, 0.8, TRAILER.landing, flat);
    box(body, chassis, 0.27, 0.022, 0.27, s * 0.92, 0.385, TRAILER.landing, flat);
    box(body, chassis, 0.09, 0.2, 3.6, s * 0.52, 1.095, tandem + 0.12, flat);
    box(body, chassis, 0.6, 0.78, 0.012, s * trackX, 0.63, tandem - spread / 2 - 0.68, flat);
    box(body, chassis, 0.08, 0.56, 0.1, s * 0.62, 0.88, TAIL + 0.1, flat);
    box(body, alu, 0.075, railY - 1.17, 0.1, s * (hw - 0.0375), (railY + 1.17) / 2, TAIL + 0.05, flat);
    box(body, lens.red, 0.3, 0.1, 0.02, s * 0.84, 1.235, TAIL - 0.005, flat);
    box(body, lens.amber, 0.1, 0.1, 0.02, s * 1.08, 1.235, TAIL - 0.005, flat);
    yield;
  }
  for (const d of [1, -1]) cyl(body, chassis, 0.0635, 1.7, 0, WHEEL.axleY, tandem + (d * spread) / 2, { axis: "x", seg: 6 });
  box(body, chassis, 2.42, 0.11, 0.1, 0, 0.614, TAIL + 0.07, flat);
  tape(body, v3(-1.2, 0.614, TAIL + 0.02), v3(1.2, 0.614, TAIL + 0.02), v3(0, 0, -1));
  box(body, alu, 2 * hw, 0.16, 0.1, 0, 1.235, TAIL + 0.05, flat);
  box(body, alu, 2 * wallX, railY - 1.2, 0.05, 0, (railY + 1.2) / 2, NOSE - 0.03, flat);
  for (const x of [-0.95, -0.48, 0, 0.48, 0.95]) box(body, alu, 0.09, railY - 1.3, 0.045, x, (railY + 1.26) / 2, NOSE - 0.005, flat);
  for (let i = 0; i <= 9; i++) tube(body, alu, [-1, -0.5, 0, 0.5, 1].map((u) => v3(u * wallX, bow((u + 1) / 2), NOSE - 0.7 - i * 1.46)), 0.0135, { seg: 4, radial: 3 });
  return { body, left };
}
function lightSlats(k: number): THREE.Group {
  const g = new THREE.Group();
  for (let i = k; i < FLOOR.slats; i += FLOOR.groups) box(g, alu, FLOOR.slatW, FLOOR.slatH, TRAILER.length - 0.36, slatX(i), TRAILER.floorY - FLOOR.slatH / 2, (NOSE + TAIL) / 2 - 0.12, { r: 0 });
  return bakeFree(g, WEAR);
}

/** Mixed waste as a surface, with the bags, boxes and sheet that lie on top of it. */
function loadModel(light: boolean) {
  const { x0, x1, z0, z1 } = LOAD;
  // The light model reads every third point across and every sixth along.
  const [sx, sz] = light ? [3, 6] : [1, 1];
  const [nx, nz] = [(LOAD.nx - 1) / sx + 1, (LOAD.nz - 1) / sz + 1];
  const group = new THREE.Group();
  const noise = new Noise3(41);
  const X = (i: number) => x0 + ((x1 - x0) * i) / (nx - 1);
  const Z = (j: number) => z0 + ((z1 - z0) * j) / (nz - 1);
  // The top, a plain skirt where the walls hide it, and the face at the doors, which is broken ground from top to floor.
  const levels = light ? 4 : 13;
  const ring: number[] = [];
  for (let j = 0; j < nz; j++) ring.push(j * nx + nx - 1);
  for (let i = nx - 2; i >= 0; i--) ring.push((nz - 1) * nx + i);
  for (let j = nz - 2; j >= 0; j--) ring.push(j * nx);
  const [base, face] = [nx * nz, nx * nz + ring.length * 2];
  const count = face + nx * levels;
  const pos = new Float32Array(count * 3);
  const idx: number[] = [];
  const grid = (start: number, rows: number, up: boolean) => {
    for (let j = 0; j < rows - 1; j++)
      for (let i = 0; i < nx - 1; i++) {
        const a = start + j * nx + i;
        if (up) idx.push(a, a + 1, a + nx, a + 1, a + nx + 1, a + nx);
        else idx.push(a, a + nx, a + 1, a + 1, a + nx, a + nx + 1);
      }
  };
  grid(0, nz, true);
  grid(face, levels, false);
  for (let k = 0; k < ring.length - 1; k++) idx.push(base + k, base + ring.length + k, base + k + 1, base + k + 1, base + ring.length + k, base + ring.length + k + 1);
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
  g.setIndex(idx);
  // The top rides along with the load. Its face slumps from top to floor for each metre that goes over the edge.
  const slide = { value: new THREE.Vector3() };
  const waste = wasteMaterial({ slide });
  waste.side = THREE.DoubleSide;
  const surface = new THREE.Mesh(g, waste);
  surface.castShadow = surface.receiveShadow = true;
  surface.frustumCulled = false;
  group.add(surface);
  // The lumps of the top belong to the load, so they are worked out once and slid along as it moves.
  const rows = 2 * nz;
  const dz = (z1 - z0) / (nz - 1);
  const grain = new Float32Array(rows * nx);
  for (let j = 0; j < rows; j++) for (let i = 0; i < nx; i++) grain[j * nx + i] = noise.fbm(X(i) * 2.1, 7, (z0 + j * dz) * 2.1, 3) * 0.34;

  // What lies on it: tied bags, cartons and crumpled film, each fixed to its place in the load.
  const r = rng(77);
  const crumple = (geometry: THREE.BufferGeometry, k: number, f: number) => {
    const p = geometry.getAttribute("position");
    for (let i = 0; i < p.count; i++) {
      const [x, y, z] = [p.getX(i), p.getY(i), p.getZ(i)];
      const d = 1 + k * noise.fbm(x * f + 3, y * f, z * f, 3);
      p.setXYZ(i, x * d, y * d, z * d);
    }
    geometry.computeVertexNormals();
    return geometry;
  };
  const ball = new THREE.IcosahedronGeometry(0.5, light ? 0 : 2);
  ball.deleteAttribute("normal");
  ball.deleteAttribute("uv");
  const film = new THREE.PlaneGeometry(1, 1, light ? 2 : 5, light ? 2 : 5).rotateX(-Math.PI / 2);
  {
    const p = film.getAttribute("position");
    for (let i = 0; i < p.count; i++) p.setY(i, 0.35 * noise.fbm(p.getX(i) * 4, 5, p.getZ(i) * 4, 3));
    film.computeVertexNormals();
  }
  const kinds: { geometry: THREE.BufferGeometry; material: THREE.MeshStandardMaterial; top: number; face: number; size: [number, number]; flat: number; colours: string[] }[] = [
    { geometry: crumple(mergeVertices(ball), 0.8, 3.6), material: new THREE.MeshStandardMaterial({ roughness: 0.34, metalness: 0.05 }), top: 330, face: 90, size: [0.32, 0.72], flat: 0.62, colours: ["#17181a", "#1d1e20", "#e4e4e0", "#dcdcd6", "#22262b", "#3f6d8d", "#e9e9e6"] },
    { geometry: crumple(new THREE.BoxGeometry(1, 0.7, 0.8, light ? 1 : 3, light ? 1 : 2, light ? 1 : 2), 0.13, 2.4), material: new THREE.MeshStandardMaterial({ roughness: 0.92 }), top: 260, face: 80, size: [0.2, 0.6], flat: 0.75, colours: ["#a3794b", "#b58a59", "#8f6a42", "#c19a6b", "#d9d3c4", "#7a5a38"] },
    { geometry: film, material: new THREE.MeshStandardMaterial({ roughness: 0.45, side: THREE.DoubleSide }), top: 300, face: 110, size: [0.3, 0.95], flat: 1, colours: ["#ececea", "#cfd6d8", "#3f76a8", "#b9352b", "#e0b23c", "#4d8a56", "#d7d2c4", "#f2f2ef"] },
  ];
  const items = kinds.map((k) => {
    const [top, front] = light ? [Math.round(k.top / 8), Math.round(k.face / 4)] : [k.top, k.face];
    const mesh = new THREE.InstancedMesh(k.geometry, k.material, top + front);
    mesh.castShadow = mesh.receiveShadow = true;
    mesh.frustumCulled = false;
    group.add(mesh);
    const at = Array.from({ length: top + front }, (_, i) => {
      const size = k.size[0] + (k.size[1] - k.size[0]) * r() ** 1.6;
      mesh.setColorAt(i, new THREE.Color(k.colours[Math.floor(r() * k.colours.length)]!).multiplyScalar(0.8 + 0.3 * r()));
      const upright = i >= top ? 1.3 : 0;
      const q = new THREE.Quaternion().setFromEuler(new THREE.Euler(-upright * r() + (r() - 0.5) * 0.9, r() * TAU, (r() - 0.5) * 0.9));
      const end = (size * 0.8) / (z1 - z0);
      return { face: i >= top, x: (r() * 2 - 1) * (x0 - size * 0.66), u: end + r() * (1 - 2 * end), v: r(), q, size, s: v3(size, size * k.flat, size * (0.7 + 0.5 * r())), sink: 0.1 + 0.25 * r() };
    });
    return { mesh, at };
  });
  const m4 = new THREE.Matrix4();
  const p = v3();
  const none = v3(0, 0, 0);
  const length = z1 - z0;
  const y0 = TRAILER.floorY + 0.002;
  /** The slice of the load behind its face that the pieces there are drawn from, over and over as it moves out. */
  const slice = 0.5;
  const hash = (a: number, b: number) => {
    const h = Math.sin(a * 12.9898 + b * 78.233) * 43758.5453;
    return h - Math.floor(h);
  };
  return {
    group,
    set(heights: ArrayLike<number> | null, moved = 0) {
      group.visible = !!heights;
      if (!heights) return;
      slide.value.set(0, moved * 2.6, moved);
      const shift = Math.floor(moved / dz);
      const part = moved / dz - shift;
      for (let j = 0; j < nz; j++)
        for (let i = 0; i < nx; i++) {
          const k = j * nx + i;
          const h = heights[j * sz * LOAD.nx + i * sx] ?? 0;
          const [a, b] = [(((j + shift) % rows + rows) % rows) * nx + i, (((j + shift + 1) % rows + rows) % rows) * nx + i];
          const lump = grain[a]! * (1 - part) + grain[b]! * part;
          // Lumps the size of a bag ride on the given surface and thin out with it.
          pos[k * 3] = X(i);
          pos[k * 3 + 1] = Math.min(TRAILER.railY - 0.08, y0 + Math.max(0, h + lump * Math.min(1, h * 1.6)));
          pos[k * 3 + 2] = Z(j);
        }
      ring.forEach((k, n) => {
        const [a, b] = [base + n, base + ring.length + n];
        pos.set([pos[k * 3]!, pos[k * 3 + 1]!, pos[k * 3 + 2]!], a * 3);
        pos.set([pos[k * 3]!, y0, pos[k * 3 + 2]!], b * 3);
      });
      for (let l = 0; l < levels; l++)
        for (let i = 0; i < nx; i++) {
          const k = face + l * nx + i;
          const [x, y] = [X(i), y0 + (pos[i * 3 + 1]! - y0) * (1 - l / (levels - 1))];
          pos.set([x, y, z0 + (l ? 0.16 + 0.3 * noise.fbm(x * 2.6, y * 2.6, moved * 2.6, 3) : 0)], k * 3);
        }
      g.getAttribute("position").needsUpdate = true;
      g.computeVertexNormals();
      const height = (x: number, z: number) => {
        const [fi, fj] = [((x0 - x) / (x0 - x1)) * (nx - 1), ((z - z0) / length) * (nz - 1)];
        return fj >= 0 && fj <= nz - 1 ? pos[(Math.round(fj) * nx + Math.round(fi)) * 3 + 1]! - y0 : 0;
      };
      for (const { mesh, at } of items) {
        at.forEach((o, i) => {
          if (o.face) {
            const turns = o.u - moved / slice;
            const lap = Math.floor(turns);
            const x = lap ? (hash(i, lap) * 2 - 1) * (x0 - o.size * 0.66) : o.x;
            const h = height(x, z0);
            const v = lap ? hash(i + 0.5, lap) : o.v;
            if (h < o.size) m4.compose(p.set(x, y0, z0), o.q, none);
            else m4.compose(p.set(x, y0 + o.size * 0.4 + v * (h - o.size * 0.8), z0 + o.size * 0.6 + (turns - lap) * slice * 0.6), o.q, o.s);
          } else {
            const z = z0 + o.u * length - moved;
            const h = height(o.x, z);
            if (h < 0.05) m4.compose(p.set(o.x, y0, z), o.q, none);
            else m4.compose(p.set(o.x, Math.min(TRAILER.railY - 0.06 - o.size * 0.5, y0 + h - o.sink * o.s.y * 0.5), z), o.q, o.s);
          }
          mesh.setMatrixAt(i, m4);
        });
        mesh.instanceMatrix.needsUpdate = true;
      }
    },
  };
}

/** A load as a transfer station leaves it: full, mounded along the middle, sloped off at the doors. */
export function heaped(fill = 0.92): Float32Array {
  const { nx, nz } = LOAD;
  const out = new Float32Array(nx * nz);
  const depth = (TRAILER.railY - TRAILER.floorY) * fill;
  for (let j = 0; j < nz; j++)
    for (let i = 0; i < nx; i++) {
      const [u, w] = [i / (nx - 1), j / (nz - 1)];
      out[j * nx + i] = depth * (0.9 + 0.1 * Math.sin(u * Math.PI)) * Math.min(1, 0.84 + w * 2) * Math.min(1, 0.9 + (1 - w) * 2) * (1 - 0.05 * Math.sin(w * 19));
    }
  return out;
}

/** Built in steps, for a page that has something else to do. */
export function* walkingFloor(lens: Lenses, light = false): Generator<void, WalkingFloorTrailer> {
  const group = new THREE.Group();
  group.name = "walking-floor";
  const { body, left } = light ? yield* lightBody(lens) : yield* trailerBody(lens);
  yield;
  group.add(yield* bakingFree(body, WEAR));
  yield;
  const nearWall = yield* bakingFree(left, WEAR);
  group.add(nearWall);
  yield;
  const slats: THREE.Group[] = [];
  for (const k of [0, 1, 2]) {
    slats.push(light ? lightSlats(k) : floorGroup(k));
    group.add(slats[k]!);
    yield;
  }
  const doors: { s: number; g: THREE.Group }[] = [];
  for (const s of sides) {
    const g = barnDoor(s, light);
    group.add(g);
    doors.push({ s, g });
    yield;
  }
  const wheels = light ? lightWheels(TRAILER.trackX) : yield* dualAxling(TRAILER.trackX, false);
  yield;
  const axles = [1, -1].map((d) => {
    const a = d > 0 ? wheels : wheels.clone();
    a.position.set(0, WHEEL.axleY, TRAILER.tandem + (d * TRAILER.spread) / 2);
    group.add(a);
    return a;
  });

  // The tarp winds off a tube that walks across the bows from the left rail.
  const [t0, t1] = [TAIL + 0.02, NOSE - 0.02];
  const cols = light ? 8 : 24;
  const sheetGeometry = new THREE.PlaneGeometry(1, 1, cols, 1);
  sheetGeometry.setAttribute("wear", new THREE.BufferAttribute(new Float32Array((cols + 1) * 6), 3));
  const sheet = new THREE.Mesh(sheetGeometry, canvas);
  sheet.castShadow = sheet.receiveShadow = true;
  sheet.frustumCulled = false;
  const rollParts = new THREE.Group();
  cyl(rollParts, canvas, 1, t1 - t0, 0, 0, 0, { axis: "z", seg: light ? 8 : 22 });
  const roller = bakeFree(rollParts);
  const crankParts = new THREE.Group();
  bar(crankParts, bright, v3(0, 0, t0 - 0.08), v3(0, 0, t1 + 0.08), 0.019, light ? 4 : 12);
  const crank = bakeFree(crankParts);
  group.add(sheet, roller, crank);
  const hw = TRAILER.width / 2;
  const tarp = (cover: number) => {
    const c = Math.min(1, Math.max(0, cover));
    const p = sheetGeometry.getAttribute("position");
    const at = (u: number): [number, number] => (u <= 0 ? [hw + 0.03, TRAILER.railY - 0.02] : [hw - 0.005 - u * (2 * hw - 0.01), bow(u) + 0.024]);
    for (let i = 0; i <= cols; i++) {
      const [x, y] = at((i / cols) * c);
      p.setXYZ(i, x, y, t1);
      p.setXYZ(cols + 1 + i, x, y, t0);
    }
    p.needsUpdate = true;
    sheetGeometry.computeVertexNormals();
    sheet.visible = c > 0.01;
    // What is not spread is still on the tube, 1.4 mm of cloth and slack to a turn.
    const r = Math.sqrt(0.021 ** 2 + ((1 - c) * 2.9 * 0.0014) / Math.PI) + 0.012;
    const [x, y] = c > 0.01 ? at(c) : [hw + 0.055, TRAILER.railY - 0.03];
    roller.scale.set(r, r, 1);
    roller.position.set(x - (c >= 1 ? 0.03 : 0), y + (c > 0.01 && c < 1 ? r : 0) - (c >= 1 ? 0.05 : 0), (t0 + t1) / 2);
    crank.position.set(roller.position.x, roller.position.y, 0);
  };
  tarp(0);
  yield;

  const load = loadModel(light);
  group.add(load.group);
  load.set(null);
  let shown: ArrayLike<number> | null = null;
  let opened = false;
  return {
    group,
    sockets: [v3(0.16, 1.62, NOSE + 0.03), v3(-0.16, 1.62, NOSE + 0.03), v3(0, 1.56, NOSE + 0.03), v3(-0.56, 1.26, NOSE - 0.02), v3(-0.62, 1.26, NOSE - 0.02)],
    roll(a) {
      for (const w of axles) w.rotation.x = a;
    },
    floor(at) {
      slats.forEach((g, k) => (g.position.z = Math.min(FLOOR.stroke, Math.max(0, at[k]!))));
    },
    doors(open) {
      for (const { s, g } of doors) g.rotation.y = -s * open * DOOR_SWING;
    },
    tarp,
    setLoad(heights, moved) {
      shown = heights;
      load.set(opened ? null : heights, moved);
    },
    open(on) {
      opened = on;
      nearWall.visible = !on;
      if (on) tarp(0);
      roller.visible = crank.visible = !on;
      load.group.visible = !on && !!shown;
    },
  };
}

/* ---------- The leachate tanker ---------- */

function* fullTanker(g: THREE.Object3D, lens: Lenses): Generator<void, void> {
  const { tandem, spread, radius: R, slope, front } = TANKER;
  const back = front - TANKER.barrel;
  const mid = (front + back) / 2;
  const L = front - back;
  yield;
  // The barrel slopes to its outlet, so it is drawn level in a frame that is tilted.
  const barrel = node(g, 0, 2.115, mid, { rx: -slope });
  const y = (z: number) => 2.115 + (z - mid) * Math.sin(slope);
  yield;
  // Polished jacket over 5 in of insulation, with dished heads.
  const head = (dir: number): [number, number][] => Array.from({ length: 9 }, (_, i) => {
    const a = (i / 8) * (Math.PI / 2);
    return [R * Math.sin(a), dir * (L / 2 - 0.24 + 0.24 * Math.cos(a))];
  });
  turn(barrel, polished, [...head(-1), ...head(1).reverse()], 0, 0, 0, { axis: "z", seg: 72, wear: { mud: 0.5, dust: 0.45 } });
  for (const d of [1, -1]) turn(barrel, polished, [[R + 0.001, -0.03], [R + 0.012, -0.022], [R + 0.012, 0.022], [R + 0.001, 0.03]], 0, 0, d * (L / 2 - 0.24), { axis: "z", seg: 72 });
  const bands = 9;
  for (let i = 1; i < bands; i++) turn(barrel, polished, [[R, -0.026], [R + 0.009, -0.02], [R + 0.009, 0.02], [R, 0.026]], 0, 0, -L / 2 + 0.24 + (i * (L - 0.48)) / bands, { axis: "z", seg: 72 });
  yield;
  // Lengthwise jacket seams.
  for (const a of [0.35, Math.PI - 0.35, -0.8, Math.PI + 0.8]) box(barrel, polished, 0.03, 0.006, L - 0.5, Math.cos(a) * (R + 0.001), Math.sin(a) * (R + 0.001), 0, { rz: a + Math.PI / 2, r: 0 });

  yield;
  // Top: the manway in its spill dam, vents, walkway and rails.
  const top = R;
  const dam = node(barrel, 0, top - 0.02, 0.1);
  for (const s of sides) {
    box(dam, polished, 0.012, 0.19, 1.6, s * 0.36, 0.07, 0, { r: 0.004 });
    box(dam, polished, 0.72, 0.19, 0.012, 0, 0.07, s * 0.8, { r: 0.004 });
  }
  turn(dam, polished, [[0.262, -0.02], [0.262, 0.1], [0.285, 0.1], [0.285, 0.118]], 0, 0, 0.22, { seg: 40 });
  turn(dam, polished, [[0.29, 0.118], [0.29, 0.138], [0.24, 0.158], [0.12, 0.176], [0, 0.18]], 0, 0, 0.22, { seg: 40 });
  for (let i = 0; i < 6; i++) {
    const a = (i * TAU) / 6;
    const c = node(dam, Math.cos(a) * 0.3, 0.12, 0.22 + Math.sin(a) * 0.3, { ry: -a });
    box(c, bright, 0.07, 0.03, 0.035, -0.01, 0.03, 0, { r: 0.006 });
    cyl(c, bright, 0.009, 0.12, 0.022, 0.02, 0, { seg: 8 });
    box(c, bright, 0.018, 0.02, 0.09, 0.022, 0.075, 0, { r: 0.006 });
  }
  box(dam, bright, 0.3, 0.02, 0.03, 0, 0.2, 0.22, { r: 0.008 });
  for (const [z, h, r] of [[-0.28, 0.17, 0.045], [-0.48, 0.12, 0.055], [-0.64, 0.15, 0.03]] as const) {
    cyl(dam, polished, r * 0.7, h, 0, h / 2, z, { seg: 20 });
    turn(dam, bright, [[0, 0], [r * 1.3, 0], [r * 1.3, 0.03], [r, 0.05], [0, 0.055]], 0, h, z, { seg: 20 });
  }
  for (const s of sides) {
    grating(barrel, alu, 0.36, 2.9, s * 0.56, top - 0.09, -0.1);
    for (const z of [-1.4, -0.7, 0, 0.7, 1.25]) box(barrel, polished, 0.03, 0.2, 0.04, s * 0.62, top - 0.18, z, { r: 0 });
  }
  rail(barrel, polished, [v3(-0.76, top - 0.08, 1.3), v3(-0.76, top - 0.08, -1.5)], { h: 0.95, posts: 1.4, r: 0.019 });
  yield;
  // Ladder up the curb side to the walkway.
  for (const dz of [-0.2, 0.2]) tube(g, polished, [v3(-R - 0.1, 0.72, mid - 1.1 + dz), v3(-R - 0.1, 1.5, mid - 1.1 + dz), v3(-R - 0.09, 2.2, mid - 1.1 + dz), v3(-R * 0.94, 2.72, mid - 1.1 + dz), v3(-0.72, y(mid - 1.1) + top - 0.06, mid - 1.1 + dz)], 0.019, { seg: 30, radial: 10 });
  for (let i = 0; i < 8; i++) {
    const h = 0.86 + i * 0.27;
    const x = h < 2.2 ? R + 0.098 : R + 0.098 - (h - 2.2) ** 2 * 0.62;
    bar(g, polished, v3(-x, h, mid - 1.3), v3(-x, h, mid - 0.9), 0.014, 8);
  }

  yield;
  // Cradles that carry the barrel on the coupler and the sub-frame.
  coupler(g);
  const saddle = (z: number, base: number, w: number) => {
    const arc: [number, number][] = Array.from({ length: 13 }, (_, i) => {
      const a = (-90 - 52 + i * (104 / 12)) * deg;
      return [Math.cos(a) * (R + 0.002), y(z) + Math.sin(a) * (R + 0.002)];
    });
    prism(g, polished, [[-w, base], [w, base], [arc[12]![0], arc[12]![1]], ...arc.slice(0, 12).reverse()], 0.02, "xy", z, { bevel: 0 });
  };
  for (const z of [0.72, 0.1, -0.55]) saddle(z, TRAILER.plateY + 0.01, 0.52);
  for (const z of [-3, -2.55]) saddle(z, 1.08, 0.6);
  for (const s of sides) {
    box(g, polished, 0.08, 0.1, 1.42, s * 0.5, TRAILER.plateY + 0.06, 0.1, { r: 0.006 });
    box(g, chassis, 0.09, 0.14, 3.4, s * 0.52, 0.93, tandem + 0.45, { r: 0.008 });
  }
  for (const z of [tandem + 1.9, tandem + 0.62, tandem - 0.7]) {
    saddle(z, 0.99, 0.6);
    box(g, chassis, 1.05, 0.1, 0.07, 0, 0.93, z);
  }
  for (const d of [1, -1]) trailerAxle(g, tandem + (d * spread) / 2, TRAILER.trackX, 0.865, 0.52);
  landingGear(g, -2.78, 1.12, 0.86);
  yield;
  // Aluminium fenders over the tandem.
  for (const s of sides) {
    const arch: [number, number][] = [];
    for (const [c, from, to] of [[tandem - spread / 2, 175, 90], [tandem + spread / 2, 90, 5]] as const) for (let i = 0; i <= 7; i++) {
      const a = (from + ((to - from) * i) / 7) * deg;
      arch.push([c + Math.cos(a) * 0.63, WHEEL.axleY + Math.sin(a) * 0.63]);
    }
    const rows = [s * 0.66, s * 1.29, s * 1.3].map((x, k) => arch.map(([z, h]) => v3(x, k === 2 ? h - 0.05 : h, z)));
    panel(g, polished, rows, 0.004, v3(s * 0.95, 0.4, tandem));
    for (const z of [tandem + spread / 2 + 0.6, tandem, tandem - spread / 2 - 0.6]) bar(g, polished, v3(s * 0.56, 0.97, z), v3(s * 0.95, z === tandem ? 1.13 : 0.62, z), 0.02, 8);
    mudFlap(g, s * TRAILER.trackX, tandem - spread / 2 - 0.68, 0.72);
    // Hose tubes slung along each side.
    const hx = s * 0.99;
    const [ha, hb] = [-3.4, tandem + 2.2];
    turn(g, polished, [[0, (hb - ha) / 2], [0.105, (hb - ha) / 2], [0.105, (ha - hb) / 2], [0, (ha - hb) / 2]], hx, 1.0, (ha + hb) / 2, { axis: "z", seg: 28 });
    for (const z of [ha, hb]) turn(g, chassis, [[0, -0.02], [0.112, -0.02], [0.112, 0.02], [0, 0.02]], hx, 1.0, z, { axis: "z", seg: 28 });
    for (const z of [ha - 0.6, (ha + hb) / 2, hb + 0.6]) beam(g, polished, v3(hx, 1.08, z), v3(s * 0.72, y(z) - R * 0.68, z), 0.05, 0.05);
  }

  yield;
  // Rear: outlet with its internal valve, butterfly valve and capped cam-lock, guarded by the bumper.
  const rz = back + 0.2;
  const ry = y(rz) - R;
  tube(g, polished, [v3(0, ry + 0.06, rz + 0.3), v3(0, ry - 0.12, rz + 0.3), v3(0, ry - 0.2, rz + 0.22), v3(0, ry - 0.21, rz - 0.05)], 0.052, { seg: 24, radial: 20 });
  for (const z of [0.02, -0.05]) turn(g, polished, [[0, -0.01], [0.1, -0.01], [0.1, 0.01], [0, 0.01]], 0, ry - 0.21, rz + z, { axis: "z", seg: 28 });
  turn(g, bright, [[0, -0.045], [0.088, -0.045], [0.088, 0.02], [0, 0.02]], 0, ry - 0.21, rz - 0.075, { axis: "z", seg: 28 });
  box(g, mats.red(), 0.22, 0.02, 0.03, 0.12, ry - 0.1, rz - 0.08, { r: 0.006, rz: 0.4 });
  turn(g, bright, [[0, -0.07], [0.06, -0.07], [0.066, -0.05], [0.066, 0.05], [0, 0.05]], 0, ry - 0.21, rz - 0.17, { axis: "z", seg: 28 });
  for (const s of sides) box(g, bright, 0.014, 0.05, 0.1, s * 0.075, ry - 0.21, rz - 0.18, { r: 0.005 });
  const bz = back - 0.24;
  for (const s of sides) {
    beam(g, chassis, v3(s * 0.52, 0.93, tandem - 1.2), v3(s * 0.52, 0.93, bz + 0.05), 0.08, 0.12);
    beam(g, chassis, v3(s * 0.52, 0.93, bz + 0.07), v3(s * 0.52, 0.6, bz + 0.05), 0.08, 0.09);
  }
  box(g, polished, 2.4, 0.12, 0.09, 0, 0.62, bz, { r: 0.012 });
  tape(g, v3(-1.18, 0.62, bz - 0.046), v3(1.18, 0.62, bz - 0.046), v3(0, 0, -1));
  box(g, polished, 2.3, 0.2, 0.03, 0, 0.93, bz + 0.02, { r: 0.008 });
  tailLamps(g, lens, 0.93, bz - 0.022, 0.84);
  for (const x of [-0.16, 0, 0.16]) marker(g, lens.red, x, 0.99, bz + 0.004, Math.PI);
  for (const s of sides) {
    tape(g, v3(s * 1.1, 1.0, -3.5), v3(s * 1.1, 1.0, -8.4), v3(s, 0, 0));
    marker(g, lens.amber, s * (R + 0.012), y(0.4) - 0.2, 0.4, (s * Math.PI) / 2);
    marker(g, lens.red, s * 1.16, 0.93, bz + 0.04, (s * Math.PI) / 2);
  }
  box(g, chassis, 0.5, 0.26, 0.05, 0, 1.6, front + 0.005, { r: 0.01 });
  for (const s of sides) tube(g, mats.hose(), [v3(s * 0.2, 1.52, front), v3(s * 0.3, 1.3, 0.8), v3(s * 0.42, 1.22, -0.2), v3(s * 0.42, 1.0, -3), v3(s * 0.42, 0.96, -7), v3(s * 0.2, 0.9, tandem + 1)], 0.0095, { seg: 50, radial: 6 });
}
/** The tanker for wide shots, from the same dimensions. */
function lightTanker(g: THREE.Object3D, lens: Lenses) {
  const { tandem, spread, radius: R, slope, front } = TANKER;
  const [L, back] = [TANKER.barrel, front - TANKER.barrel];
  const mid = (front + back) / 2;
  const flat = { r: 0 };
  const barrel = node(g, 0, 2.115, mid, { rx: -slope });
  const heads: [number, number][] = [[0, 0.24], [R * 0.5, 0.208], [R * 0.866, 0.12], [R, 0]];
  const shell = [...heads.map(([r, h]): [number, number] => [r, -L / 2 + 0.24 - h]), ...[...heads].reverse().map(([r, h]): [number, number] => [r, L / 2 - 0.24 + h])];
  turn(barrel, polished, shell, 0, 0, 0, { axis: "z", seg: 32, wear: { mud: 0.5, dust: 0.45 } });
  for (let i = 0; i <= 9; i++) turn(barrel, polished, [[R + 0.01, -0.024], [R + 0.01, 0.024]], 0, 0, -L / 2 + 0.24 + (i * (L - 0.48)) / 9, { axis: "z", seg: 32 });
  box(barrel, polished, 0.72, 0.19, 1.6, 0, R + 0.05, 0.1, flat);
  for (const s of sides) box(barrel, alu, 0.36, 0.03, 2.9, s * 0.56, R - 0.09, -0.1, flat);
  for (const [y, z0, z1] of [[0.87, 1.3, -1.5], [0.42, 1.3, -1.5]] as const) bar(barrel, polished, v3(-0.76, R + y, z0), v3(-0.76, R + y, z1), 0.019, 4);
  for (const z of [1.3, -0.1, -1.5]) bar(barrel, polished, v3(-0.76, R - 0.08, z), v3(-0.76, R + 0.87, z), 0.019, 4);
  for (const dz of [-0.2, 0.2]) bar(g, polished, v3(-R - 0.1, 0.72, mid - 1.1 + dz), v3(-0.8, 2.98, mid - 1.1 + dz), 0.019, 4);
  box(g, chassis, 1.1, 0.12, 1.5, 0, TRAILER.plateY + 0.06, 0.1, flat);
  for (const s of sides) {
    box(g, chassis, 0.09, 0.14, 3.4, s * 0.52, 0.93, tandem + 0.45, flat);
    box(g, polished, 0.02, 0.25, 1.4, s * 0.5, 1.2, 0.1, flat);
    box(g, polished, 0.02, 0.3, 2.4, s * 0.55, 1.12, tandem + 0.6, flat);
    box(g, chassis, 0.115, 0.8, 0.115, s * 0.86, 0.8, -2.78, flat);
    turn(g, polished, [[0, -8.65], [0.105, -8.65], [0.105, -3.4], [0, -3.4]], s * 0.99, 1.0, 0, { axis: "z", seg: 10 });
    tape(g, v3(s * 1.1, 1.0, -3.5), v3(s * 1.1, 1.0, -8.4), v3(s, 0, 0));
    const arch = [-1, -0.8, -0.35, 0.35, 0.8, 1].map((u): [number, number] => [tandem + u * (spread / 2 + 0.63), WHEEL.axleY + (Math.abs(u) === 1 ? 0.1 : Math.abs(u) === 0.8 ? 0.5 : 0.64)]);
    panel(g, polished, [0.66, 1.3].map((x) => arch.map(([z, h]) => v3(s * x, h, z))), 0.01, v3(s * 0.95, 0.4, tandem));
    box(g, lens.red, 0.3, 0.1, 0.02, s * 0.8, 0.93, back - 0.24, flat);
    box(g, chassis, 0.08, 0.12, 1.1, s * 0.52, 0.93, back + 0.3, flat);
  }
  for (const d of [1, -1]) cyl(g, chassis, 0.0635, 1.7, 0, WHEEL.axleY, tandem + (d * spread) / 2, { axis: "x", seg: 6 });
  box(g, polished, 2.4, 0.12, 0.09, 0, 0.62, back - 0.24, flat);
  box(g, polished, 2.3, 0.2, 0.03, 0, 0.93, back - 0.22, flat);
  tape(g, v3(-1.18, 0.62, back - 0.286), v3(1.18, 0.62, back - 0.286), v3(0, 0, -1));
}

/** A tanker trailer, in short steps for `slowly`. */
export function* tankering(lens: Lenses, light = false): Generator<void, Trailer> {
  const group = new THREE.Group();
  group.name = "tanker";
  const g = new THREE.Group();
  const { tandem, spread, front } = TANKER;
  if (light) lightTanker(g, lens);
  else yield* fullTanker(g, lens);
  yield;
  group.add(yield* bakingFree(g, WEAR));
  yield;

  const wheels = light ? lightWheels(TRAILER.trackX) : yield* dualAxling(TRAILER.trackX, false);
  const axles = [1, -1].map((d) => {
    const a = d > 0 ? wheels : wheels.clone();
    a.position.set(0, WHEEL.axleY, tandem + (d * spread) / 2);
    group.add(a);
    return a;
  });
  return {
    group,
    sockets: [v3(0.16, 1.64, front + 0.04), v3(-0.16, 1.64, front + 0.04), v3(0, 1.56, front + 0.04)],
    roll(a) {
      for (const w of axles) w.rotation.x = a;
    },
  };
}
