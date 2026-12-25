/**
 * Everything between the pistons and the wheels of the compactor.
 *
 * The engine (six.ts) turns a torque converter. Its turbine drives a constant-mesh gearbox: clutches lock either the
 * forward pair or the reverse train to the input shaft, and either speed to the countershaft. A differential in the
 * gearbox shares the torque between two shafts, one straight back to the rocking axle and one through the hitch on a pair
 * of universal joints. Each axle has a spiral bevel pair and a differential of its own, and each wheel a planetary final
 * drive. FrankenSim's machine drives through the same tooth counts, so its angles place every part here.
 *
 * Every gear is an involute (gears.ts) set at its working centres and in phase with the gear it runs with. The published
 * figures are the engine's, the speeds and the outside of the machine; the gearbox's teeth are chosen to give those
 * speeds. Drawn in the compactor's own axes: y up, +z forward, +x to the left, the hitch over the origin.
 */
import * as THREE from "three";
import { PRESSURE_20, bevel, spur, type BevelSpec, type GearSpec } from "./gears";
import { assembling, FLYWHEEL, meet, mesh } from "./six";
import { atOnce } from "./slowly";
import { Solid, arc, at, belt, block, circle, leftOf, metals, pipe, ring, rod, sawn, slab, turned, type Metal, type XY } from "./solid";

const TAU = Math.PI * 2;
const AXLE_Y = 1.0625;
const AXLE_Z = 2.275;
/** Modules in metres. The input shaft stands 0.78 m over the shafts to the axles. */
const M = 0.009;
export const GEARBOX = { forward: [23, 57], reverse: [22, 24, 52], low: [25, 71], high: [37, 59], module: M } as const;
export const BEVEL = { pinion: 11, crown: 37, module: 0.0125, face: 0.07, spiral: (28 * Math.PI) / 180 } as const;
const FINAL = 1 + 67 / 17;
export const CRANK_Y = AXLE_Y + 0.78;
const FIRST_CYLINDER = -4.28;
/** The universal joints stand the same distance each side of the hitch, so each bends by half the turn. */
const JOINT = 0.42;

const gap = (a: number, b: number) => ((a + b) * M) / 2;
const way = (a: XY, b: XY) => Math.atan2(b[1] - a[1], b[0] - a[0]);
export const INPUT: XY = [0, CRANK_Y];
export const OUTPUT: XY = [0, AXLE_Y];
export const COUNTER = meet(INPUT, gap(...GEARBOX.forward), OUTPUT, gap(...GEARBOX.low));
export const IDLER = meet(INPUT, gap(22, 24), COUNTER, gap(24, 52));
/** Where each pair of gears stands along z. */
const PLANE = { forward: -1.44, reverse: -1.25, low: -1.14, high: -0.94 } as const;
const FACE = 0.05;

const gear = (teeth: number, internal = false): GearSpec => ({ teeth, module: M, pressure: PRESSURE_20, backlash: 0.0003, internal });
const wheelOf = (teeth: number, bore: number) => {
  const pitch = (teeth * M) / 2;
  const room = pitch - bore - 0.05;
  return spur(gear(teeth), FACE, room > 0.09 ? { bore, holes: { n: 6, r: room * 0.32, on: bore + 0.02 + room / 2 } } : { bore });
};

/** A rolling bearing: two races and the balls between them. */
function bearing(to: Solid, r: number, x: number, y: number, z: number, width = 0.024) {
  const [mid, ball] = [r + 0.017, 0.0085];
  to.add(ring(z - width / 2, z + width / 2, r, r + 0.01, 32), "ground", at(x, y)).add(ring(z - width / 2, z + width / 2, r + 0.024, r + 0.034, 32), "ground", at(x, y));
  const n = Math.floor((TAU * mid) / 0.021);
  for (let i = 0; i < n; i++) to.add(new THREE.SphereGeometry(ball, 10, 7), "steel", at(x + mid * Math.cos((i * TAU) / n), y + mid * Math.sin((i * TAU) / n), z));
}

/* ---------- Bevel differential ---------- */
const SIDE = 20;
const SPIDER = 12;
export interface Differential {
  /** Turn about +z of the cage and of the two gears it shares its torque between, the first at +z. */
  set(cage: number, plus: number, minus: number): void;
  cage: THREE.Group;
}
/** In short steps, for `slowly`. */
export function* dividing(parent: THREE.Object3D, m: number, extra?: (cage: Solid) => Generator<void, void>): Generator<void, Differential> {
  const spec = (teeth: number, mate: number): BevelSpec => ({ teeth, mate, module: m, pressure: (22.5 * Math.PI) / 180, face: 0.27 * m * Math.hypot(SIDE, SPIDER) * 0.5 * 2 * 0.55, spiral: 0 });
  const cage = new THREE.Group();
  parent.add(cage);
  const r = m * 12.6;
  const shell = new Solid();
  // Two bells joined by four bars, open between them so the gears show.
  for (const s of [-1, 1] as const) shell.add(turned([[0.045, s * m * 9.4], [r, s * m * 9.4], [r, s * m * 7.6], [r - 0.012, s * m * 7.6], [r - 0.016, s * m * 8.5], [0.045, s * m * 8.5], [0.045, s * m * 9.4]], 44), "dark");
  for (const a of [0.25, 0.75, 1.25, 1.75]) shell.add(ring(-m * 7.8, m * 7.8, r - 0.012, r, 44, a * Math.PI - 0.2, 0.4), "dark");
  for (const a of [0, Math.PI]) shell.add(ring(-m * 3, m * 3, r - 0.012, r, 44, a - 0.3, 0.6), "dark");
  for (const s of [-1, 1] as const) for (const a of [0, Math.PI]) shell.add(ring(s > 0 ? m * 2.8 : -m * 7.8, s > 0 ? m * 7.8 : -m * 2.8, r - 0.012, r, 44, a - 0.12, 0.24), "dark");
  shell.add(rod(-r, r, m * 2.1, 24), "ground", at(0, 0, 0, 0, Math.PI / 2));
  if (extra) yield* extra(shell);
  shell.mesh(cage);
  yield;
  const sideGear = bevel(spec(SIDE, SPIDER), 0.03, 0.008);
  const plus = new Solid().add(sideGear, "steel").mesh(parent);
  // The other side gear faces it: its own axis is -z.
  const other = new THREE.Group();
  other.rotation.x = Math.PI;
  parent.add(other);
  const minus = new Solid().add(sideGear, "steel").mesh(other);
  yield;
  const small = new Solid().add(bevel(spec(SPIDER, SIDE), m * 2.1, 0.006), "bronze");
  const shape = small.build();
  const spiders = [1, -1].map((s) => {
    const seat = new THREE.Group();
    // Its axis points out along x, and its first tooth towards the gear at +z.
    seat.matrixAutoUpdate = false;
    seat.matrix.makeBasis(new THREE.Vector3(0, 0, 1), new THREE.Vector3(0, -s, 0), new THREE.Vector3(s, 0, 0));
    cage.add(seat);
    const g = new THREE.Mesh(shape, metals());
    g.castShadow = g.receiveShadow = true;
    seat.add(g);
    return g;
  });
  return {
    cage,
    set(c, a, b) {
      cage.rotation.z = c;
      plus.rotation.z = a;
      minus.rotation.z = -b;
      for (const s of spiders) s.rotation.z = Math.PI / SPIDER - ((a - c) * SIDE) / SPIDER;
    },
  };
}

/* ---------- Axles ---------- */
export interface Axle {
  group: THREE.Group;
  /** Angles of the shafts to the left and right wheels; returns the pinion's, about +z. */
  set(left: number, right: number): number;
}
/** `ahead` is 1 where the drive shaft arrives from the front of the axle, and `reach` how far off its flange stands. */
/** In short steps, for `slowly`. */
export function* axle(ahead: 1 | -1, reach: number): Generator<void, Axle> {
  const group = new THREE.Group();
  // The gears' own axis is z; this lays it along the axle and keeps the sense of rotation.
  const across = new THREE.Group();
  across.rotation.y = Math.PI / 2;
  group.add(across);
  // The crown wheel stands on the side that turns both axles' shafts the same way.
  const side = -ahead;
  const spec = (teeth: number, mate: number, spiral: number): BevelSpec => ({ teeth, mate, module: BEVEL.module, pressure: PRESSURE_20, face: BEVEL.face, spiral });
  const m = 0.0085;
  const diff = yield* dividing(across, m, function* (cage) {
    const at0 = (BEVEL.pinion * BEVEL.module) / 2;
    cage.add(ring(side * (at0 + 0.004), side * (at0 + 0.022), m * 12.4, 0.2, 48), "dark");
    for (let i = 0; i < 12; i++) cage.add(rod(0, 0.013, 0.0095, 6, 0.001), "steel", at(0.165 * Math.cos((i * TAU) / 12), 0.165 * Math.sin((i * TAU) / 12), side > 0 ? at0 + 0.022 : -at0 - 0.035));
  });
  // Local x points at the pinion and local z out along the crown's axis.
  const crownSeat = new THREE.Group();
  crownSeat.matrixAutoUpdate = false;
  crownSeat.matrix.makeBasis(new THREE.Vector3(0, 0, ahead), new THREE.Vector3(0, 1, 0), new THREE.Vector3(side, 0, 0));
  group.add(crownSeat);
  yield;
  const crown = new Solid().add(bevel(spec(BEVEL.crown, BEVEL.pinion, -BEVEL.spiral), 0.118, 0.006), "steel").mesh(crownSeat);
  yield;
  const pinionSeat = new THREE.Group();
  pinionSeat.matrixAutoUpdate = false;
  pinionSeat.matrix.makeBasis(new THREE.Vector3(side, 0, 0), new THREE.Vector3(0, -1, 0), new THREE.Vector3(0, 0, ahead));
  group.add(pinionSeat);
  const stem = new Solid().add(bevel(spec(BEVEL.pinion, BEVEL.crown, BEVEL.spiral), 0.02, 0.004), "steel", at(0, 0, 0, 0, 0, Math.PI / BEVEL.pinion));
  stem.add(rod(0.235, reach, 0.04, 32), "ground").add(turned([[0.04, reach - 0.05], [0.055, reach - 0.045], [0.06, reach - 0.016], [0.092, reach - 0.016], [0.092, reach], [0, reach]], 36), "steel");
  for (let i = 0; i < 8; i++) stem.add(rod(0, 0.01, 0.0085, 6, 0.001), "dark", at(0.076 * Math.cos((i * TAU) / 8), 0.076 * Math.sin((i * TAU) / 8), reach - 0.026));
  const pinion = stem.mesh(pinionSeat);
  yield;
  const still = new Solid();
  for (const z of [0.3, 0.5]) bearing(still, 0.04, 0, 0, ahead * z, 0.03);
  still.mesh(group);
  const shafts = [1, -1].map((s) => {
    const g = new Solid();
    g.add(rod(m * 5, 1.44, 0.0345, 24), "ground");
    // Splines where the shaft enters the side gear.
    for (let i = 0; i < 16; i++) g.add(block(0.006, 0.004, 0.05), "ground", at(0.0355 * Math.cos((i * TAU) / 16), 0.0355 * Math.sin((i * TAU) / 16), m * 9.4 + 0.03, 0, 0, (i * TAU) / 16));
    const seat = new THREE.Group();
    if (s < 0) seat.rotation.x = Math.PI;
    across.add(seat);
    return g.mesh(seat);
  });
  return {
    group,
    set(left, right) {
      const c = (left + right) / 2;
      diff.set(c, left, right);
      crown.rotation.z = side * c;
      const turn = (c * BEVEL.crown) / BEVEL.pinion;
      pinion.rotation.z = ahead * turn;
      shafts[0]!.rotation.z = left;
      shafts[1]!.rotation.z = -right;
      return turn;
    },
  };
}

/* ---------- Universal joints ---------- */
/** A yoke whose ears stand on x at the origin, on a shaft that comes from -z. */
function yoke(to: Solid, back: number, place?: THREE.Matrix4) {
  const put = (g: THREE.BufferGeometry, m: Metal) => to.add(g, m, place);
  put(turned([[0, -back], [0.045, -back], [0.045, -0.085], [0.062, -0.07], [0.062, -0.056], [0, -0.056]], 32), "steel");
  for (const s of [-1, 1] as const) {
    put(slab([[s * 0.036, -0.032], [s * 0.068, -0.032], [s * 0.068, 0.032], [s * 0.036, 0.032]], -0.07, 0.004, [], 0.003), "steel");
    put(ring(-0.016, 0.016, 0.0165, 0.034, 28).applyMatrix4(at(s * 0.052, 0, 0, 0, Math.PI / 2)), "steel");
    put(ring(-0.004, 0.004, 0, 0.0165, 20).applyMatrix4(at(s * 0.069, 0, 0, 0, Math.PI / 2)), "bronze");
  }
}
export interface Joints {
  /** The input yoke's angle about +z, and the front frame's turn. Returns the output yoke's, in the front frame. */
  set(angle: number, steer: number): number;
}
/** The pair of joints through the hitch, with the telescoping shaft between them. */
function hitchShaft(parent: THREE.Object3D): Joints {
  const crossShape = new Solid().add(rod(-0.062, 0.062, 0.0155, 20), "ground", at(0, 0, 0, 0, Math.PI / 2)).add(rod(-0.062, 0.062, 0.0155, 20), "ground", at(0, 0, 0, Math.PI / 2)).add(block(0.044, 0.044, 0.034), "ground").build();
  const crosses = [0, 1].map(() => {
    const m = new THREE.Mesh(crossShape, metals());
    m.castShadow = true;
    m.matrixAutoUpdate = false;
    parent.add(m);
    return m;
  });
  const tube = new Solid();
  yoke(tube, 0.12, at(0, 0, 0, 0, Math.PI));
  tube.add(turned([[0.036, 0.1], [0.045, 0.1], [0.052, 0.13], [0.052, 0.46], [0.036, 0.46], [0.036, 0.1]], 36), "steel");
  const spline = new Solid();
  yoke(spline, 0.12);
  spline.add(rod(-0.52, -0.1, 0.032, 24), "ground");
  for (let i = 0; i < 14; i++) spline.add(block(0.008, 0.0055, 0.3), "ground", at(0.0335 * Math.cos((i * TAU) / 14), 0.0335 * Math.sin((i * TAU) / 14), -0.36, 0, 0, (i * TAU) / 14));
  const [near, far] = [tube.mesh(parent), spline.mesh(parent)];
  near.matrixAutoUpdate = far.matrixAutoUpdate = false;
  const [a, b, d, e, p1, p2, p4, y] = Array.from({ length: 8 }, () => new THREE.Vector3()) as [THREE.Vector3, THREE.Vector3, THREE.Vector3, THREE.Vector3, THREE.Vector3, THREE.Vector3, THREE.Vector3, THREE.Vector3];
  const basis = (o: THREE.Object3D, x: THREE.Vector3, z: THREE.Vector3, p: THREE.Vector3) => o.matrix.makeBasis(x, y.crossVectors(z, x), z).setPosition(p);
  return {
    set(angle, steer) {
      a.set(0, AXLE_Y, -JOINT);
      e.set(Math.sin(steer), 0, Math.cos(steer));
      b.set(e.x * JOINT, AXLE_Y, e.z * JOINT);
      d.subVectors(b, a).normalize();
      p1.set(Math.cos(angle), Math.sin(angle), 0);
      // The cross holds its two pins square to each other, and each pin square to the shaft that carries it.
      p2.crossVectors(d, p1).normalize();
      p4.crossVectors(p2, e).normalize();
      basis(near, p2, d, a);
      basis(far, p2, d, b);
      basis(crosses[0]!, p1, y.crossVectors(p1, p2).clone(), a);
      basis(crosses[1]!, p2, y.crossVectors(p2, p4).clone(), b);
      // Back into the front frame's own axes.
      return Math.atan2(p4.y, p4.x * Math.cos(steer) - p4.z * Math.sin(steer));
    },
  };
}

/* ---------- Torque converter ---------- */
/** Its ring of oil: the middle of the ring, and the radius of its section. */
const OIL = { r: 0.142, z: 0.14, shell: 0.072, core: 0.03 } as const;
function converter(rear: THREE.Object3D) {
  const z0 = FIRST_CYLINDER + FLYWHEEL;
  const group = new THREE.Group();
  group.position.set(0, CRANK_Y, z0);
  rear.add(group);
  const half = (r: number, s: 1 | -1, n = 14): XY[] => arc(r, s > 0 ? 0 : 0, s > 0 ? Math.PI : -Math.PI, n).map(([x, y]): XY => [OIL.r + x, OIL.z + s * 0.004 + y]);
  const vane = (s: 1 | -1) => {
    const line = [...half(OIL.shell - 0.002, s), ...half(OIL.core, s).reverse()];
    return new THREE.ShapeGeometry(new THREE.Shape(line.map(([r, z]) => new THREE.Vector2(r, z)))).applyMatrix4(new THREE.Matrix4().makeBasis(new THREE.Vector3(1, 0, 0), new THREE.Vector3(0, 0, 1), new THREE.Vector3(0, -1, 0)));
  };
  const bladed = (to: Solid, s: 1 | -1, n: number, metal: Metal) => {
    const v = vane(s);
    for (let i = 0; i < n; i++) to.add(v, metal, at(0, 0, 0, 0, 0, (i * TAU) / n));
    to.add(turned(half(OIL.core, s), 60), metal);
  };
  // The impeller turns with the engine, inside a cover bolted to the flywheel. Windows are sawn in the cover.
  const pump = new Solid();
  bladed(pump, 1, 31, "alloy");
  for (let i = 0; i < 3; i++) {
    const from = (i * TAU) / 3;
    pump.add(turned([...half(OIL.shell + 0.003, 1, 18)], 60, from, 1.25), "steel");
    pump.add(turned([[0.05, 0.004], [0.2, 0.004], [0.226, 0.02], [0.226, OIL.z + 0.02], [0.214, OIL.z + 0.02], [0.214, 0.026], [0.195, 0.016], [0.05, 0.016], [0.05, 0.004]], 60, from, 1.25), "dark");
  }
  pump.add(ring(OIL.z + 0.004, OIL.z + 0.022, OIL.r + OIL.shell, 0.232, 60), "dark").add(ring(OIL.z + 0.02, OIL.z + 0.13, 0.052, 0.062, 36), "ground").add(ring(OIL.z + 0.04, OIL.z + 0.05, 0.06, OIL.r - OIL.shell + 0.012, 36), "steel");
  const impeller = pump.mesh(group);
  const wheel = new Solid();
  bladed(wheel, -1, 29, "bronze");
  wheel.add(turned(half(OIL.shell - 0.001, -1, 18), 60), "bronze").add(ring(OIL.z - 0.05, OIL.z - 0.03, 0.03, OIL.r - OIL.shell + 0.02, 40), "bronze").add(rod(0.03, 0.42, 0.031, 28), "ground");
  const turbine = wheel.mesh(group);
  // The stator stands still on its sleeve and turns the oil back the way the engine is going.
  const guide = new Solid();
  guide.add(ring(OIL.z - 0.018, OIL.z + 0.018, 0.04, 0.052, 36), "steel").add(ring(OIL.z + 0.018, OIL.z + 0.15, 0.036, 0.046, 32), "steel");
  for (let i = 0; i < 17; i++) guide.add(new THREE.SphereGeometry(0.02, 10, 8).scale(0.95, 0.16, 0.8), "alloy", at(0.07, 0, OIL.z).premultiply(at(0, 0, 0, 0, 0, (i * TAU) / 17)).multiply(at(0, 0, 0, 0.7)));
  guide.mesh(group);
  // The housing, sawn open towards the viewer.
  const cast: XY[] = [[0.268, -0.09], [0.29, -0.09], [0.29, 0.01], [0.275, 0.05], [0.262, 0.22], [0.2, 0.31], [0.09, 0.335], [0.09, 0.315], [0.19, 0.29], [0.245, 0.21], [0.258, 0.05], [0.268, 0.01], [0.268, -0.09]];
  const [from, length] = [Math.PI / 2, Math.PI];
  new Solid().add(turned(cast, 64, from, length), "casting").add(sawn(cast, from, length), "cut").mesh(group);
  return { impeller, turbine };
}

/* ---------- Gearbox ---------- */
/** A pair of clutch packs back to back in one drum. The plates light where oil holds a pack shut. */
function clutch(parent: THREE.Object3D, z0: number, z1: number) {
  const drum = new Solid();
  const mid = (z0 + z1) / 2;
  drum.add(ring(mid - 0.007, mid + 0.007, 0.03, 0.088, 44), "steel");
  for (let i = 0; i < 6; i++) drum.add(ring(z0, z1, 0.081, 0.088, 60, (i * TAU) / 6, 0.55), "steel");
  const packs = [
    [z0, mid - 0.007],
    [mid + 0.007, z1],
  ].map(([a, b]) => {
    const n = 5;
    const step = (b! - a!) / (n + 0.5);
    for (let i = 0; i < n; i++) drum.add(ring(a! + (i + 0.55) * step, a! + (i + 0.8) * step, 0.048, 0.0805, 40), "ground");
    const face = new THREE.MeshStandardMaterial({ color: "#4a3f33", roughness: 0.8, emissive: "#c8f031", emissiveIntensity: 0 });
    const g = new Solid();
    for (let i = 0; i < n; i++) g.add(ring(a! + (i + 0.2) * step, a! + (i + 0.45) * step, 0.044, 0.079, 40), "lining");
    const plates = new THREE.Mesh(g.build(), face);
    parent.add(plates);
    return face;
  });
  drum.mesh(parent);
  return (which: 0 | 1 | undefined) => packs.forEach((p, i) => (p.emissiveIntensity = i === which ? 1.1 : 0));
}

export interface Drive {
  /** Crank angle within its two turns; wheels rear left, rear right, front left, front right; all radians. */
  crank: number;
  wheels: readonly [number, number, number, number];
  steer: number;
  rock: number;
  reverse: boolean;
  /** Clutch open: the gears turn, and nothing drives them. */
  idle?: boolean;
  high?: boolean;
}
export interface Powertrain {
  /** Stands in the rear frame. */
  rear: THREE.Group;
  /** Hangs in the rear axle, at its middle, and rocks with it. */
  rearAxle: THREE.Group;
  /** Stands in the front frame. */
  front: THREE.Group;
  set(d: Drive): void;
  /** With the machine closed, only the shafts between the frames can be seen, and only they are drawn. */
  show(all: boolean): void;
}

export const makePowertrain = () => atOnce(coupling());
/** The same in short steps, for `slowly`. */
export function* coupling(): Generator<void, Powertrain> {
  const rear = new THREE.Group();
  const front = new THREE.Group();
  const six = yield* assembling();
  six.group.position.set(0, CRANK_Y, FIRST_CYLINDER);
  rear.add(six.group);
  yield;
  const oil = converter(rear);
  yield;

  const spin = (p: XY, build: (s: Solid) => void, s = new Solid()) => {
    const seat = new THREE.Group();
    seat.position.set(p[0], p[1], 0);
    rear.add(seat);
    build(s);
    const m = s.mesh(seat);
    return Object.assign(seat, { part: m });
  };
  const onto = (z: number) => at(0, 0, z);

  /* The shaft from the converter to the gearbox passes over the rear axle. */
  const input = spin(INPUT, (s) => {
    s.add(rod(-1.56, PLANE.reverse + 0.06, 0.029, 28), "ground");
    s.add(rod(-2.6, -1.72, 0.042, 32), "steel");
    yoke(s, 0.14, at(0, 0, -2.66));
    yoke(s, 0.12, at(0, 0, -2.66, 0, Math.PI, Math.PI / 2));
    yoke(s, 0.12, at(0, 0, -1.65, 0, 0, Math.PI / 2));
    yoke(s, 0.11, at(0, 0, -1.65, 0, Math.PI));
    for (const z of [-2.66, -1.65]) s.add(rod(-0.062, 0.062, 0.0155, 20), "ground", at(0, 0, z, 0, Math.PI / 2)).add(rod(-0.062, 0.062, 0.0155, 20), "ground", at(0, 0, z, Math.PI / 2)).add(block(0.044, 0.044, 0.034), "ground", at(0, 0, z));
  });
  yield;
  const directions = clutch(input, PLANE.forward + 0.035, PLANE.reverse - 0.035);
  const [f1, f2] = GEARBOX.forward;
  const [r1, r2, r3] = GEARBOX.reverse;
  const [l1, l2] = GEARBOX.low;
  const [h1, h2] = GEARBOX.high;
  const hub = (s: Solid, z: number, side: 1 | -1) => s.add(ring(Math.min(z, z + side * 0.05), Math.max(z, z + side * 0.05), 0.031, 0.044, 28), "steel");
  yield;
  const forward = spin(INPUT, (s) => hub(s.add(wheelOf(f1, 0.031), "steel", onto(PLANE.forward)), PLANE.forward, 1));
  yield;
  const reverse = spin(INPUT, (s) => hub(s.add(wheelOf(r1, 0.031), "steel", onto(PLANE.reverse)), PLANE.reverse, -1));
  yield;
  const idler = spin(IDLER, (s) => s.add(wheelOf(r2, 0.026), "bronze", onto(PLANE.reverse)).add(rod(PLANE.reverse - 0.09, PLANE.reverse + 0.07, 0.0255, 24), "ground"));
  yield;
  const counterFirst = new Solid().add(wheelOf(f2, 0.03), "steel", onto(PLANE.forward));
  yield;
  const counter = spin(
    COUNTER,
    (s) => {
      s.add(wheelOf(r3, 0.03), "steel", onto(PLANE.reverse)).add(rod(-1.51, -0.86, 0.03, 28), "ground");
      s.add(ring(PLANE.forward + 0.025, PLANE.reverse - 0.025, 0.03, 0.042, 28), "steel");
    },
    counterFirst,
  );
  yield;
  const speeds = clutch(counter, PLANE.low + 0.035, PLANE.high - 0.035);
  yield;
  const low = spin(COUNTER, (s) => hub(s.add(wheelOf(l1, 0.032), "steel", onto(PLANE.low)), PLANE.low, 1));
  yield;
  const high = spin(COUNTER, (s) => hub(s.add(wheelOf(h1, 0.032), "steel", onto(PLANE.high)), PLANE.high, -1));
  // The two big gears turn the cage of the differential, and the shaft to the rear axle runs back through them.
  const DIFF = -0.8;
  const share = new THREE.Group();
  share.position.set(OUTPUT[0], OUTPUT[1], DIFF);
  rear.add(share);
  yield;
  const middle = yield* dividing(share, 0.0072, function* (cage) {
    yield;
    cage.add(wheelOf(l2, 0.05), "steel", onto(PLANE.low - DIFF));
    yield;
    cage.add(wheelOf(h2, 0.05), "steel", onto(PLANE.high - DIFF));
    cage.add(ring(PLANE.low - DIFF - 0.1, -0.06, 0.041, 0.052, 36), "ground");
  });
  yield;
  const back = spin(OUTPUT, (s) => {
    s.add(rod(-1.56, DIFF - 0.036, 0.035, 28), "ground").add(turned([[0, -1.575], [0.092, -1.575], [0.092, -1.559], [0.058, -1.559], [0.052, -1.53], [0.035, -1.525]], 36), "steel");
    for (let i = 0; i < 8; i++) s.add(rod(0, 0.01, 0.0085, 6, 0.001), "dark", at(0.076 * Math.cos((i * TAU) / 8), 0.076 * Math.sin((i * TAU) / 8), -1.559));
  });
  const ahead = spin(OUTPUT, (s) => {
    s.add(rod(DIFF + 0.036, -JOINT - 0.1, 0.035, 28), "ground");
    yoke(s, 0.14, at(0, 0, -JOINT));
  });
  const between = new THREE.Group();
  rear.add(between);
  yield;
  const joints = hitchShaft(between);

  /* The gearbox's case: the half away from the viewer, with the bearings that carry each shaft. */
  const shell = belt([[...INPUT, 0.135], [...COUNTER, 0.292], [...OUTPUT, 0.356], [...IDLER, 0.128]]);
  const inner = belt([[...INPUT, 0.121], [...COUNTER, 0.278], [...OUTPUT, 0.342], [...IDLER, 0.114]]);
  const [Z0, Z1] = [-1.52, -0.67];
  yield;
  const box = new Solid();
  const [o, i] = [leftOf(shell, 0), leftOf(inner, 0)];
  box.add(slab([...o, ...[...i].reverse()], Z0, Z1), "casting");
  const rims = [o[0]!, o.at(-1)!].map((p, k) => [p, k ? i.at(-1)! : i[0]!] as const);
  for (const [a, b] of rims) box.add(block(0.0016, Math.abs(a[1] - b[1]), Z1 - Z0), "cut", at(0.0008, (a[1] + b[1]) / 2, (Z0 + Z1) / 2));
  for (const z of [Z0, Z1 - 0.018]) {
    const bite = (p: XY, r: number) => arc(r, -Math.PI / 2, -Math.PI * 1.5, 16, p[0], p[1]);
    const line: XY[] = [...o, ...bite(OUTPUT, 0.074), ...bite(INPUT, z === Z0 ? 0.064 : 0.03)];
    box.add(slab(line, z, z + 0.018), "casting");
    const cuts: [number, number][] = z === Z0 ? [[o.at(-1)![1], AXLE_Y - 0.074], [AXLE_Y + 0.074, CRANK_Y - 0.064], [CRANK_Y + 0.064, o[0]![1]]] : [[o.at(-1)![1], AXLE_Y - 0.074], [AXLE_Y + 0.074, CRANK_Y - 0.03], [CRANK_Y + 0.03, o[0]![1]]];
    for (const [a, b] of cuts) box.add(block(0.0016, b - a, 0.018), "cut", at(0.0008, (a + b) / 2, z + 0.009));
  }
  // Arms reach out from the case to the countershaft and the idler, which stand on this side of the saw cut.
  const arm = (from: XY, to: XY, r: number, z: number) => {
    const a = way(from, to);
    const [c, s] = [Math.cos(a + Math.PI / 2) * 0.03, Math.sin(a + Math.PI / 2) * 0.03];
    const reach = Math.hypot(to[0] - from[0], to[1] - from[1]) - r;
    const end: XY = [from[0] + Math.cos(a) * reach, from[1] + Math.sin(a) * reach];
    box.add(slab([[from[0] + c, from[1] + s], [from[0] - c, from[1] - s], [end[0] - c, end[1] - s], [end[0] + c, end[1] + s]], z - 0.009, z + 0.009), "casting").add(ring(z - 0.014, z + 0.014, r, r + 0.014, 32), "casting", at(to[0], to[1]));
  };
  yield;
  for (const z of [Z0 + 0.012, -0.875]) {
    arm([-0.02, COUNTER[1]], COUNTER, 0.064, z);
    bearing(box, 0.03, COUNTER[0], COUNTER[1], z);
  }
  yield;
  for (const z of [PLANE.reverse - 0.07, PLANE.reverse + 0.055]) {
    arm([0, CRANK_Y + 0.12], IDLER, 0.0605, z);
    bearing(box, 0.0265, IDLER[0], IDLER[1], z);
  }
  yield;
  bearing(box, 0.03, ...INPUT, Z0 + 0.009);
  bearing(box, 0.03, ...INPUT, PLANE.reverse + 0.045);
  bearing(box, 0.04, ...OUTPUT, Z0 + 0.012);
  bearing(box, 0.04, ...OUTPUT, Z1 - 0.012);
  box.add(slab([[-0.17, CRANK_Y + 0.02], [-0.02, CRANK_Y + 0.02], [-0.02, CRANK_Y + 0.066], [-0.12, CRANK_Y + 0.066]], PLANE.reverse + 0.036, PLANE.reverse + 0.054), "casting");
  // Oil lines from the pump on the converter to the clutches' control valve on the case.
  box.add(block(0.09, 0.2, 0.3), "alloy", at(-0.27, 1.72, -1.12, 0, 0, 0.35));
  for (const k of [0, 1, 2]) box.add(pipe([[-0.2 - k * 0.035, CRANK_Y + 0.16, -2.98], [-0.24 - k * 0.035, CRANK_Y + 0.2, -2.4], [-0.25 - k * 0.03, CRANK_Y + 0.12, -1.6], [-0.27 - k * 0.02, 1.8, -1.25]], 0.011, 40, 8), "black");
  box.add(rod(-0.07, 0.07, 0.055), "iron", at(-0.24, CRANK_Y + 0.13, -2.99));
  box.mesh(rear);

  /* The front half of the drive line, and both axles. */
  yield;
  const rearAxle = yield* axle(1, AXLE_Z - 1.575);
  yield;
  const frontAxle = yield* axle(-1, 1.0);
  yield;
  frontAxle.group.position.set(0, AXLE_Y, AXLE_Z);
  front.add(frontAxle.group);
  const line = new Solid();
  yoke(line, 0.14, at(0, 0, JOINT, 0, Math.PI));
  line.add(rod(JOINT + 0.1, AXLE_Z - 1.0, 0.042, 32), "steel").add(turned([[0, AXLE_Z - 1.0], [0.092, AXLE_Z - 1.0], [0.092, AXLE_Z - 1.016], [0.06, AXLE_Z - 1.016], [0.055, AXLE_Z - 1.045], [0.042, AXLE_Z - 1.05]], 36), "steel");
  const lead = line.mesh(front);
  lead.position.y = AXLE_Y;
  const pillow = new Solid();
  bearing(pillow, 0.043, 0, AXLE_Y, 0.78, 0.034);
  pillow.add(slab([[-0.12, -0.13], [0.12, -0.13], [0.12, -0.105], [0.085, -0.02], ...arc(0.085, 0, Math.PI, 18), [-0.085, -0.02], [-0.12, -0.105]], 0.765, 0.795, [circle(0.0775, 32)]), "casting", at(0, AXLE_Y));
  pillow.mesh(front);

  let turbine = 0;
  let shaft = 0;
  let shown = true;
  let last: { f: number; r: number; l: number; h: number } | undefined;
  return {
    rear,
    rearAxle: rearAxle.group,
    front,
    show(all) {
      shown = all;
      for (const c of rear.children) c.visible = all || c === between || c === ahead;
      rearAxle.group.visible = frontAxle.group.visible = all;
    },
    set(d) {
      if (shown) six.set(d.crank);
      oil.impeller.rotation.z = d.crank;
      const [rl, rr, fl, fr] = d.wheels.map((w) => w * FINAL) as [number, number, number, number];
      // The rear axle's pinion turns in a housing that rocks.
      const toRear = rearAxle.set(rl, rr) + d.rock;
      const toFront = frontAxle.set(fl, fr);
      const cage = (toRear + toFront) / 2;
      middle.set(cage, toFront, toRear);
      back.rotation.z = toRear;
      ahead.rotation.z = toFront;
      lead.rotation.z = toFront;
      joints.set(toFront, d.steer);
      const l = mesh(cage, l2, l1, way(OUTPUT, COUNTER));
      const h = mesh(cage, h2, h1, way(OUTPUT, COUNTER));
      low.rotation.z = l;
      high.rotation.z = h;
      // The countershaft follows whichever speed its clutches hold, and the input shaft whichever direction.
      if (last) shaft += d.high ? h - last.h : l - last.l;
      const f = mesh(shaft, f2, f1, way(COUNTER, INPUT));
      const j = mesh(shaft, r3, r2, way(COUNTER, IDLER));
      const r = mesh(j, r2, r1, way(IDLER, INPUT));
      counter.rotation.z = shaft;
      forward.rotation.z = f;
      idler.rotation.z = j;
      reverse.rotation.z = r;
      if (last) turbine += d.reverse ? r - last.r : f - last.f;
      input.rotation.z = oil.turbine.rotation.z = turbine;
      last = { f, r, l, h };
      directions(d.idle ? undefined : d.reverse ? 1 : 0);
      speeds(d.high ? 1 : 0);
    },
  };
}

/** For the tests: the joints on their own. */
export const jointsAlone = () => hitchShaft(new THREE.Group());

export function exhibit(option: string) {
  const p = makePowertrain();
  const all = new THREE.Group();
  p.rearAxle.position.set(0, AXLE_Y, -AXLE_Z);
  const steer = Number(/steer=(-?[\d.]+)/.exec(option)?.[1] ?? 0);
  p.front.rotation.y = steer;
  all.add(p.rear, p.rearAxle, p.front);
  return {
    object: all,
    reach: 5,
    at: (t: number) => p.set({ crank: t * 5, wheels: [t * 0.05, t * 0.05, t * 0.05, t * 0.05], steer, rock: 0, reverse: option.includes("reverse") }),
  };
}
