/**
 * The rigs that work a landfill: a conventional day-cab 6x4 tractor on its own, with a walking-floor transfer trailer, or
 * with a leachate tanker. No maker's name or badge.
 *
 * The tractor keeps the published size of a 116 in day cab (Freightliner body builder's book: 2,970 mm bumper to back of
 * cab, 4,325 mm wheelbase, 1,315 mm ahead of the steer axle, 3,030 mm to the roof), on 34 in frame rails with a 52 in
 * tandem and a 47 in fifth wheel. Trailers are in trailer.ts.
 *
 * What moves is linked as it is on the road: the steer wheels turn about their kingpins at Ackermann angles and drag the
 * tie rod, the drive shafts turn at the axle ratio through their universal joints, the trailer turns on its kingpin and
 * the air lines follow it.
 *
 * Metres. y is up, +z forward, +x to the driver's left. A rig's origin is on the ground midway between the drive axles.
 */
import * as THREE from "three";
import { toCreasedNormals } from "three/examples/jsm/utils/BufferGeometryUtils.js";
import { bakeFree, bakingFree, bar, beam, box, cyl, lamp, lenses, mats, node, paint, prism, sphere, tube, v3, type Lenses, type V3 } from "./kit";
import { makePerson } from "./person";
import { atOnce } from "./slowly";
import {
  FLOOR, LOAD, TANKER, TRAILER, WEAR, WHEEL, airSpring, alu, brakeChamber, bright, chassis, dualAxling, grating, heaped, lightWheels, panel, polished, sides, steerWheel, tankering, tape, turn, walkingFloor,
  type Trailer, type WalkingFloorTrailer,
} from "./trailer";

export { FLOOR, LOAD, TANKER, TRAILER, heaped };

const TAU = Math.PI * 2;
const deg = Math.PI / 180;

export const TRACTOR = {
  wheelbase: 4.325,
  /** Bumper face and back of cab. */
  front: 5.64,
  back: 2.67,
  height: 3.03,
  spread: 1.32,
  /** Kingpin ahead of the middle of the tandem. */
  kingpinZ: 0.3,
  plateY: 1.19,
  steerX: 1.04,
  driveX: 0.914,
  frameX: 0.432,
  frameTop: 1.0,
  /** Turns of the drive shaft for one of the wheels. */
  axleRatio: 3.55,
  steerMax: 40 * deg,
  hitchMax: 85 * deg,
} as const;
const { wheelbase: STEER_Z, frameX, frameTop } = TRACTOR;
const { axleY } = WHEEL;

const glazing = new THREE.MeshPhysicalMaterial({
  color: "#1d2a2a", metalness: 0, roughness: 0.03, transparent: true, opacity: 0.3, envMapIntensity: 3, side: THREE.DoubleSide, depthWrite: false,
});
const lampCover = new THREE.MeshPhysicalMaterial({
  color: "#ffffff", metalness: 0, roughness: 0.04, transparent: true, opacity: 0.13, envMapIntensity: 3, depthWrite: false,
});
const trim = new THREE.MeshStandardMaterial({ color: "#3a3b3d", roughness: 0.85 });
const dial = new THREE.MeshStandardMaterial({ color: "#0b1013", emissive: "#7fd0e0", emissiveIntensity: 0.35, roughness: 0.25 });

/* ---------- Cab ---------- */

// Half the plan of the cab, from the middle of the windshield round to the middle of the back wall, at any height.
const PLAN: [y: number, w: number, zf: number, sweep: number, rf: number, zb: number, rb: number][] = [
  [1.08, 1.0, 4.0, 0.2, 0.14, 2.69, 0.07],
  [1.35, 1.03, 4.01, 0.2, 0.14, 2.67, 0.08],
  [1.75, 1.04, 4.01, 0.2, 0.15, 2.67, 0.08],
  [2.02, 1.03, 4.0, 0.2, 0.15, 2.67, 0.09],
  [2.4, 0.985, 3.83, 0.2, 0.16, 2.685, 0.1],
  [2.78, 0.93, 3.64, 0.19, 0.17, 2.71, 0.12],
  [2.88, 0.895, 3.56, 0.18, 0.19, 2.735, 0.14],
  [2.955, 0.82, 3.44, 0.16, 0.21, 2.79, 0.17],
  [3.005, 0.66, 3.28, 0.12, 0.22, 2.88, 0.18],
  [3.03, 0.36, 3.12, 0.05, 0.14, 2.98, 0.06],
];
const SIDE = [0.045, 0.06, 0.3, 0.5, 0.7, 0.715, 0.86, 1];
/** Columns of the plan: windshield 0 to 10, A-pillar to 13, door 14 to 17, rear corner 20 to 24, back wall to 28. */
function planPoint(k: number, y: number, out = 0): V3 {
  let i = 0;
  while (i < PLAN.length - 2 && PLAN[i + 1]![0] < y) i++;
  const [a, b] = [PLAN[i]!, PLAN[i + 1]!];
  const t = Math.min(1, Math.max(0, (y - a[0]) / (b[0] - a[0])));
  const [w, zf, sweep, rf, zb, rb] = [1, 2, 3, 4, 5, 6].map((c) => a[c]! + (b[c]! - a[c]!) * t) as [number, number, number, number, number, number];
  const n = Math.abs(k);
  const edge = w - rf;
  const start = zf - sweep * (edge / w) ** 2 - rf;
  let [x, z, nx, nz] = [0, 0, 0, 1];
  if (n <= 7) {
    x = (n / 7) * edge;
    z = zf - sweep * (x / w) ** 2;
  } else if (n <= 12) {
    const th = ((12 - n + 0) / 5) * (Math.PI / 2);
    x = edge + rf * Math.cos(th);
    z = start + rf * Math.sin(th);
    [nx, nz] = [Math.cos(th), Math.sin(th)];
  } else if (n <= 20) {
    x = w;
    z = start + (zb + rb - start) * SIDE[n - 13]!;
    [nx, nz] = [1, 0];
  } else if (n <= 24) {
    const th = ((n - 20) / 4) * (Math.PI / 2);
    x = w - rb + rb * Math.cos(th);
    z = zb + rb - rb * Math.sin(th);
    [nx, nz] = [Math.cos(th), -Math.sin(th)];
  } else {
    x = (w - rb) * (1 - (n - 24) / 4);
    z = zb;
    [nx, nz] = [0, -1];
  }
  const s = k < 0 ? -1 : 1;
  return v3(s * (x + nx * out), y, z + nz * out);
}
const CAB_IN = v3(0, 2.1, 3.3);
/** A piece of the cab's skin between two columns of the plan and through the given heights. */
function skin(parent: THREE.Object3D, mat: THREE.Material, k0: number, k1: number, ys: number[], t = 0.022, out = 0, step = 1) {
  const columns: number[] = [];
  for (let k = k0; k < k1; k += step) columns.push(k);
  columns.push(k1);
  return panel(parent, mat, ys.map((y) => columns.map((k) => planPoint(k, y, out))), t, CAB_IN, 40);
}

/** The flat middle of the roof. */
function crown(g: THREE.Object3D, body: THREE.Material, step: number) {
  const ring: [number, number][] = [];
  for (let k = -28; k < 28; k += step) {
    const p = planPoint(k, 3.03);
    ring.push([p.x, p.z]);
  }
  prism(g, body, ring, 0.02, "xz", 3.0195, { bevel: 0 });
}
function* cab(g: THREE.Object3D, glass: THREE.Object3D, body: THREE.Material, lens: Lenses): Generator<void, void> {
  const black = chassis;
  const chrome = mats.chrome();
  yield;
  // Firewall, back wall and roof, then the pillars.
  skin(g, body, -13, 13, [1.3, 1.5, 1.75, 2.02]);
  for (const s of sides) {
    const at = (a: number, b: number): [number, number] => (s > 0 ? [a, b] : [-b, -a]);
    skin(g, body, ...at(18, 28), [1.08, 1.2, 1.35, 1.75, 2.02, 2.1]);
    skin(g, body, ...at(10, 13), [2.02, 2.2, 2.4, 2.6, 2.78], 0.05);
    skin(g, body, ...at(18, 24), [2.1, 2.25, 2.4, 2.6, 2.78], 0.05);
    skin(g, body, ...at(24, 28), [2.62, 2.7, 2.78], 0.04);
    skin(g, body, ...at(13, 18), [2.735, 2.78], 0.05);
    skin(g, body, ...at(13, 18), [1.08, 1.12], 0.05);
    // Door: a black jamb behind the gap, the skin, and the framed window.
    skin(g, black, ...at(13, 18), [1.1, 1.35, 1.75, 2.02], 0.01, -0.022);
    skin(g, body, ...at(14, 17), [1.135, 1.2, 1.35, 1.75, 1.99], 0.02, 0.002);
    skin(g, black, ...at(14, 17), [1.99, 2.04], 0.03, 0.006);
    skin(g, black, ...at(13, 14), [2.02, 2.2, 2.4, 2.6, 2.74], 0.04, 0.001);
    skin(g, black, ...at(17, 18), [2.02, 2.2, 2.4, 2.6, 2.74], 0.04, 0.001);
    skin(g, black, ...at(14, 17), [2.7, 2.735], 0.03, 0.001);
    skin(glass, glazing, ...at(14, 17), [2.04, 2.2, 2.4, 2.6, 2.7], 0.005, -0.012);
    // Vent-window post, pressed swage line, handle and keyhole.
    const q = (k: number, y: number, o = 0) => planPoint(s * k, y, o);
    bar(g, black, q(15, 2.03, -0.004), q(15, 2.71, -0.004), 0.011, 6);
    box(g, chrome, 0.018, 0.035, 0.15, q(17, 1.9, 0.02).x, 1.9, q(17, 1.9).z + 0.13, { r: 0.008 });
    box(g, black, 0.01, 0.07, 0.18, q(17, 1.9, 0.004).x, 1.9, q(17, 1.9).z + 0.13, { r: 0.004 });
    // Grab rails behind the door and on the A-pillar.
    const hz = q(18, 2).z - 0.06;
    tube(g, chrome, [v3(s * 1.035, 1.22, hz), v3(s * 1.1, 1.26, hz), v3(s * 1.1, 1.7, hz), v3(s * 1.09, 2.12, hz), v3(s * 1.02, 2.16, hz)], 0.0155, { radial: 12, seg: 30 });
    // Mirrors: a tall flat glass over a round convex one, on a looped arm.
    const m = v3(s * 1.36, 2.36, 3.78);
    tube(g, black, [q(13, 2.62, 0.01), v3(s * 1.2, 2.68, 3.72), m.clone().setY(2.62)], 0.016, { radial: 8 });
    tube(g, black, [q(13, 2.04, 0.01), v3(s * 1.22, 2.02, 3.72), m.clone().setY(1.98)], 0.016, { radial: 8 });
    bar(g, black, m.clone().setY(2.66), m.clone().setY(1.92), 0.014, 8);
    box(g, chrome, 0.2, 0.4, 0.075, m.x, 2.42, m.z + 0.02, { r: 0.03, seg: 3 });
    box(g, mats.glass(), 0.175, 0.37, 0.01, m.x, 2.42, m.z - 0.022, { r: 0.004 });
    box(g, chrome, 0.2, 0.17, 0.075, m.x, 2.07, m.z + 0.02, { r: 0.03, seg: 3 });
    turn(g, mats.glass(), [[0, -0.034], [0.03, -0.032], [0.06, -0.025], [0.077, -0.016]], m.x, 2.07, m.z, { axis: "z", seg: 24 });
  }
  skin(g, body, -28, 28, [2.78, 2.83, 2.88, 2.92, 2.955, 2.98, 3.005, 3.02, 3.03], 0.02);
  crown(g, body, 1);
  skin(g, body, -13, 13, [2.72, 2.78], 0.04);
  skin(g, black, -11, 11, [2.02, 2.05], 0.03, 0.004);
  skin(glass, glazing, -10, 10, [2.05, 2.2, 2.4, 2.6, 2.72], 0.006, -0.006);
  for (const [a, b] of [[24, 28], [-28, -24]] as const) skin(glass, glazing, a, b, [2.1, 2.4, 2.62], 0.005, -0.012);
  yield;
  // A black band round the glass, as the bonding shows.
  skin(g, black, -10, 10, [2.7, 2.722], 0.012, 0.001);
  yield;
  // Visor over the windshield, five clearance lamps, horns.
  const visor = [[2.775, 0.012], [2.755, 0.1], [2.71, 0.17], [2.695, 0.175]] as const;
  panel(g, body, visor.map(([y, o]) => Array.from({ length: 21 }, (_, i) => planPoint(i - 10, y, o))), 0.004, v3(0, 2.5, 3.4), 50);
  for (const x of [-0.72, -0.16, 0, 0.16, 0.72]) {
    const z = 3.5 - 0.17 * (x / 0.86) ** 2;
    box(g, black, 0.09, 0.02, 0.14, x, 2.905 - Math.abs(x) * 0.018, z - 0.02, { r: 0.008 });
    turn(g, lens.amber, [[0, -0.05], [0.026, -0.045], [0.026, 0.03], [0.018, 0.05], [0, 0.055]], x, 2.93 - Math.abs(x) * 0.018, z, { axis: "z", seg: 16 });
  }
  for (const x of [0.36, 0.5]) turn(g, chrome, [[0.012, -0.34], [0.014, -0.1], [0.022, 0.02], [0.045, 0.1], [0.062, 0.125], [0.058, 0.125], [0.02, 0.03]], x, 3.06, 3.16, { axis: "z", seg: 24 });
  yield;
  // Wipers parked on the glass.
  for (const x of [-0.18, 0.62]) {
    const a = planPoint(x > 0 ? 5 : -1, 2.07, 0.02);
    const b = planPoint(x > 0 ? 1 : -6, 2.2, 0.018);
    bar(g, black, a, b, 0.007, 6);
    bar(g, black, b.clone().add(v3(0.26, 0.02, -0.012)), b.clone().add(v3(-0.26, 0.05, -0.03)), 0.008, 6);
  }

  yield;
  // Inside: floor, seats, dash, wheel, shifter and roof lining.
  box(g, trim, 1.9, 0.04, 1.02, 0, 1.3, 3.22, { r: 0 });
  skin(g, trim, -12, 12, [1.32, 1.6, 1.9, 2.0], 0.01, -0.05);
  skin(g, trim, -28, -18, [1.32, 1.6, 2.02], 0.01, -0.045);
  skin(g, trim, 18, 28, [1.32, 1.6, 2.02], 0.01, -0.045);
  for (const s of sides) {
    const seat = node(g, s * 0.5, 1.32, 3.0);
    box(seat, chassis, 0.34, 0.26, 0.36, 0, 0.13, 0.02, { r: 0.03 });
    box(seat, trim, 0.5, 0.13, 0.5, 0, 0.36, 0.05, { r: 0.05, seg: 3 });
    box(seat, trim, 0.48, 0.66, 0.12, 0, 0.72, -0.2, { r: 0.05, seg: 3, rx: -0.13 });
    box(seat, trim, 0.27, 0.19, 0.09, 0, 1.13, -0.25, { r: 0.04, seg: 3, rx: -0.13 });
    box(seat, trim, 0.07, 0.05, 0.3, -0.28, 0.6, 0.02, { r: 0.02, seg: 2 });
    // The driver sits on the left, hands on either side of the wheel.
    if (s > 0) makePerson(seat, { cushion: 0.425, hands: [v3(0.2, 0.62, 0.36), v3(-0.2, 0.62, 0.36)], feet: [v3(0.13, 0.04, 0.6), v3(-0.13, 0.06, 0.62)] });
  }
  prism(g, trim, [[3.78, 1.55], [3.62, 1.6], [3.52, 1.78], [3.55, 1.98], [3.66, 2.03], [3.86, 2.02]], 1.72, "zy", 0, { bevel: 0.02 });
  box(g, dial, 0.36, 0.1, 0.01, 0.5, 1.885, 3.517, { r: 0, rx: 0.12 });
  box(g, dial, 0.24, 0.13, 0.01, 0.04, 1.86, 3.515, { r: 0, rx: 0.12 });
  prism(g, trim, [[3.44, 1.965], [3.44, 1.985], [3.6, 2.02], [3.6, 1.97]], 0.46, "zy", 0.5, { bevel: 0.004 });
  const wheel = node(g, 0.5, 1.9, 3.38, { rx: -0.95 });
  wheel.add(new THREE.Mesh(new THREE.TorusGeometry(0.225, 0.015, 10, 40), chassis));
  for (const a of [Math.PI / 2, Math.PI * 1.17, Math.PI * 1.83]) bar(wheel, chassis, v3(0, 0, -0.03), v3(Math.cos(a) * 0.22, Math.sin(a) * 0.22, 0), 0.013, 6);
  cyl(wheel, chassis, 0.055, 0.04, 0, 0, -0.03, { axis: "z", seg: 20 });
  bar(g, chassis, v3(0.5, 1.88, 3.4), v3(0.5, 1.68, 3.62), 0.035, 12);
  bar(g, chassis, v3(0.14, 1.3, 3.3), v3(0.18, 1.78, 3.22), 0.013, 8);
  sphere(g, chassis, 0.034, 0.18, 1.8, 3.215);
}

/* ---------- Hood, fenders, grille and bumper ---------- */

/** Half-width, top and lower edge of the hood at stations along it. */
const HOOD: [z: number, a: number, top: number, base: number][] = [
  [4.02, 0.82, 2.005, 1.2], [4.2, 0.808, 1.99, 1.2], [4.5, 0.782, 1.955, 1.2], [4.8, 0.75, 1.905, 1.18], [5.05, 0.718, 1.85, 1.12], [5.25, 0.688, 1.788, 1.02], [5.36, 0.668, 1.735, 0.94], [5.41, 0.652, 1.69, 0.9],
];
function hoodRow([z, a, top, base]: [number, number, number, number], n = 12): V3[] {
  const half: V3[] = [];
  const drop = 0.3;
  for (let i = 0; i <= n; i++) {
    const th = (i / n) * (Math.PI / 2);
    // A superellipse: nearly flat on top, rounding into upright sides, with a shallow crease along each shoulder.
    const x = a * Math.sin(th) ** 0.62;
    const y = top - drop + drop * Math.cos(th) ** 0.62;
    // The back edge follows the sweep of the windshield.
    half.push(v3(x, y, z - (z < 4.03 ? 0.2 * (x / 1.03) ** 2 : 0)));
  }
  half.push(v3(a + 0.004, (top - drop + base) / 2, half.at(-1)!.z), v3(a, base, half.at(-1)!.z));
  return [...half.slice(1).reverse().map((p) => v3(-p.x, p.y, p.z)), ...half];
}

function* nose(g: THREE.Object3D, glass: THREE.Object3D, body: THREE.Material, lens: Lenses): Generator<void, void> {
  const chrome = mats.chrome();
  const black = chassis;
  panel(g, body, HOOD.map((h) => hoodRow(h)), 0.012, v3(0, 1.2, 4.7), 40);
  yield;
  // Raised spine down the middle of the hood, side vents and rubber latches.
  panel(g, body, HOOD.slice(1, 7).map(([z, , top]) => [-0.11, -0.085, 0, 0.085, 0.11].map((x, i) => v3(x, top + (i % 4 ? 0.014 : -0.004), z))), 0.004, v3(0, 1, 4.7), 20);
  for (const s of sides) {
    box(g, black, 0.012, 0.2, 0.5, s * 0.788, 1.6, 4.36, { r: 0.004, ry: s * 0.09 });
    for (let i = 0; i < 6; i++) box(g, chrome, 0.012, 0.012, 0.47, s * 0.797, 1.522 + i * 0.031, 4.36, { r: 0.004, ry: s * 0.09, rz: s * 0.4 });
    box(g, mats.hose(), 0.02, 0.13, 0.035, s * 0.83, 1.35, 4.08, { r: 0.008 });
  }

  for (const s of sides) {
    const arch = fender(g, body, s, 18);
    // Wheel-arch flare in black rubber.
    const flare = arch.map(([z, y]) => v3(s * 1.205, y, z));
    tube(g, mats.hose(), flare, 0.014, { seg: 40, radial: 6 });
    // Headlamp: a deep chrome bezel with a projector and a turn lamp behind one lens.
    const pod = node(g, s * 0.945, 0.9, 5.46, { rx: -0.1, ry: s * 0.1 });
    const frame = (w: number, h: number, r: number): [number, number][] =>
      Array.from({ length: 24 }, (_, i) => {
        const [q, a] = [Math.floor(i / 6), ((Math.floor(i / 6) + (i % 6) / 5) * Math.PI) / 2];
        return [(q === 0 || q === 3 ? 1 : -1) * (w / 2 - r) + r * Math.cos(a), (q < 2 ? 1 : -1) * (h / 2 - r) + r * Math.sin(a)];
      });
    prism(pod, chrome, frame(0.42, 0.25, 0.045), 0.09, "xy", 0.005, { bevel: 0.008, holes: [frame(0.372, 0.202, 0.03)] });
    box(pod, black, 0.39, 0.22, 0.03, 0, 0, -0.002, { r: 0 });
    for (const x of [-0.085, 0.045]) {
      turn(pod, bright, [[0.08, 0.05], [0.074, 0.05], [0.066, 0.036], [0.05, 0.024], [0.028, 0.018]], -s * x, 0.004, 0, { axis: "z", seg: 30 });
      turn(pod, black, [[0.036, 0.016], [0.036, 0.04], [0.03, 0.042]], -s * x, 0.004, 0, { axis: "z", seg: 24 });
      turn(pod, lens.white, [[0.031, 0.04], [0.027, 0.047], [0.017, 0.052], [0, 0.054]], -s * x, 0.004, 0, { axis: "z", seg: 24 });
    }
    const cover = node(glass, s * 0.945, 0.9, 5.46, { rx: -0.1, ry: s * 0.1 });
    box(cover, lampCover, 0.38, 0.21, 0.006, 0, 0, 0.056, { r: 0.002 });
    box(pod, lens.amber, 0.045, 0.15, 0.02, s * 0.155, 0.004, 0.03, { r: 0.008 });
    // Small mirrors on the fenders.
    const f = v3(s * 1.0, 1.24, 4.95);
    tube(g, chrome, [f, f.clone().add(v3(s * 0.05, 0.16, 0.02)), f.clone().add(v3(s * 0.12, 0.27, 0.02))], 0.009, { radial: 8 });
    turn(g, chrome, [[0, -0.03], [0.088, -0.022], [0.096, -0.015], [0.09, 0.012], [0.072, 0.036], [0.042, 0.052], [0, 0.058]], f.x + s * 0.13, 1.54, 4.97, { axis: "z", seg: 24 });
  }

  yield;
  // Grille: a chrome shell that follows the hood's section, a stone screen and horizontal bars.
  const [z, a, top] = [5.41, 0.655, 1.695];
  const section = (inset: number): [number, number][] => {
    const row = hoodRow([z, a - inset, top - inset, 0.76 + inset]);
    return row.map((p) => [p.x, p.y]);
  };
  prism(g, chrome, section(-0.004), 0.07, "xy", z + 0.025, { bevel: 0.022, holes: [section(0.055)] });
  prism(g, black, section(0.05), 0.01, "xy", z - 0.05, { bevel: 0 });
  for (let i = 0; i < 13; i++) {
    const y = 0.84 + i * 0.062;
    const w = y > top - 0.3 ? (a - 0.05) * (1 - ((y - (top - 0.3)) / 0.27) ** 3.2) ** 0.31 : a - 0.055;
    box(g, chrome, 2 * w, 0.02, 0.04, 0, y, z + 0.02, { r: 0.007, rx: 0.35 });
  }
  for (const x of [-0.32, 0, 0.32]) box(g, chrome, 0.02, 0.8, 0.03, x, 1.21, z + 0.005, { r: 0.006 });

  bumper(g, chrome, 41);
  for (const s of sides) {
    box(g, black, 0.13, 0.1, 0.03, s * 0.42, 0.53, 5.632, { r: 0.015 });
    tube(g, mats.steel(), [v3(s * 0.42 - 0.03, 0.53, 5.6), v3(s * 0.42 - 0.025, 0.53, 5.69), v3(s * 0.42 + 0.025, 0.53, 5.69), v3(s * 0.42 + 0.03, 0.53, 5.6)], 0.013, { radial: 8 });
    lamp(g, chrome, lens.white, s * 0.82, 0.54, 5.595, { w: 0.15, h: 0.12, d: 0.1, round: true, yaw: s * 0.14 });
    beam(g, chassis, v3(s * 0.42, 0.62, 5.3), v3(s * 0.42, 0.58, 5.6), 0.08, 0.16);
  }
  tape(g, v3(-0.155, 0.53, 5.65), v3(0.155, 0.53, 5.65), v3(0, 0, 1), true, 0.155);
}
/** The bumper: a rolled steel face, bowed in plan and wrapped round at the ends. */
function bumper(g: THREE.Object3D, mat: THREE.Material, n: number) {
  const plan = (u: number): [number, number] => {
    const bowed = (x: number) => TRACTOR.front - 0.2 * (x / 1.2) ** 3.2;
    const a = Math.abs(u);
    if (a <= 0.8) return [(u / 0.8) * 1.08, bowed((a / 0.8) * 1.08)];
    const t = (a - 0.8) / 0.2;
    const q = (p0: number, p1: number, p2: number) => p0 * (1 - t) ** 2 + 2 * p1 * t * (1 - t) + p2 * t * t;
    return [Math.sign(u) * q(1.08, 1.215, 1.215), q(bowed(1.08), bowed(1.08) - 0.055, bowed(1.08) - 0.3)];
  };
  const face: [number, number][] = n > 20 ? [[0.7, -0.07], [0.715, -0.02], [0.7, 0], [0.55, 0.006], [0.4, 0], [0.365, -0.03], [0.36, -0.08]] : [[0.715, -0.03], [0.69, 0], [0.4, 0], [0.36, -0.05]];
  const rows = face.map(([y, o]) => Array.from({ length: n }, (_, i) => {
    const u = -1 + (2 * i) / (n - 1);
    const [[x, z], [ax, az], [bx, bz]] = [plan(u), plan(Math.max(-1, u - 0.01)), plan(Math.min(1, u + 0.01))];
    const l = Math.hypot(bx - ax, bz - az);
    return v3(x - ((bz - az) / l) * o, y, z + ((bx - ax) / l) * o);
  }));
  panel(g, mat, rows, 0.006, v3(0, 0.54, 4.6), 60);
}
/** A front fender: one pressing, thick over the tyre and rounded into the lamp pod. Returns the edge of its arch as (z, y). */
function fender(g: THREE.Object3D, body: THREE.Material, s: number, n: number): [number, number][] {
  const arch: [number, number][] = [];
  for (let i = 0; i <= n; i++) {
    const a = (10 + (i * 146) / n) * deg;
    arch.push([STEER_Z + Math.cos(a) * 0.615, axleY + Math.sin(a) * 0.615]);
  }
  const top = [[3.665, 0.86], [3.675, 1.05], [3.76, 1.19], [3.95, 1.285], [4.3, 1.325], [4.7, 1.295], [5.05, 1.215], [5.3, 1.11], [5.42, 0.99], [5.455, 0.86], [5.452, 0.765]];
  const over = new THREE.CatmullRomCurve3(top.map(([z, y]) => v3(0, y, z)), false, "centripetal").getPoints(2 * n - 2).map((p): [number, number] => [p.z, p.y]);
  const outline: [number, number][] = [...over, [5.42, 0.735], [5.16, 0.73], [5.08, 0.64], [4.95, 0.61], ...arch, [3.7, 0.765]];
  const geometry = new THREE.ExtrudeGeometry(new THREE.Shape(outline.map(([z, y]) => new THREE.Vector2(z, y))), {
    depth: 0.46, bevelEnabled: true, bevelThickness: 0.075, bevelSize: 0.05, bevelOffset: -0.05, bevelSegments: n > 9 ? 5 : 1,
  });
  // Outline (z, y) extruded to the side.
  geometry.applyMatrix4(new THREE.Matrix4().makeBasis(v3(0, 0, 1), v3(0, 1, 0), v3(s, 0, 0)).setPosition(s * 0.665, 0, 0));
  if (s > 0) flip(geometry);
  g.add(new THREE.Mesh(toCreasedNormals(geometry, 28 * deg), body));
  return arch;
}
/** Reverses the winding of a non-indexed geometry, which a mirroring matrix leaves inside out. */
function flip(g: THREE.BufferGeometry) {
  for (const name of ["position", "normal", "uv"]) {
    const a = g.getAttribute(name);
    if (!a) continue;
    const n = a.itemSize;
    const v = a.array as Float32Array;
    for (let i = 0; i < a.count; i += 3)
      for (let c = 0; c < n; c++) {
        const [p, q] = [(i + 1) * n + c, (i + 2) * n + c];
        [v[p], v[q]] = [v[q]!, v[p]!];
      }
  }
}

/* ---------- Chassis ---------- */

function* frame(g: THREE.Object3D, body: THREE.Material, lens: Lenses): Generator<void, void> {
  const steel = mats.steel();
  const black = chassis;
  const chrome = mats.chrome();
  const [z0, z1] = [-1.62, 5.3];
  const mid = (z0 + z1) / 2;
  for (const s of sides) {
    // 10 5/8 in channel rails, open side in, with the bolts that hold the brackets on.
    box(g, chassis, 0.008, 0.27, z1 - z0, s * (frameX - 0.004), frameTop - 0.135, mid, { r: 0 });
    for (const y of [frameTop - 0.004, frameTop - 0.266]) box(g, chassis, 0.089, 0.008, z1 - z0, s * (frameX - 0.0445), y, mid, { r: 0 });
    for (let z = -1.5; z < 2.6; z += 0.19) for (const y of [0.8, 0.93]) cyl(g, steel, 0.012, 0.014, s * (frameX + 0.006), y, z, { axis: "x", seg: 6 });
  }
  for (const z of [-1.56, -0.66, 0, 0.66, 1.5, 2.3, 3.3]) {
    box(g, chassis, 2 * frameX - 0.02, 0.18, 0.01, 0, 0.87, z, { r: 0 });
    for (const y of [0.785, 0.955]) box(g, chassis, 2 * frameX - 0.02, 0.01, 0.07, 0, y, z + 0.03, { r: 0 });
  }

  yield;
  // Steer axle: a dropped I-beam on tapered leaves, with dampers and U-bolts.
  const zs = STEER_Z;
  const drop: [number, number][] = [[-0.9, 0.57], [-0.8, 0.56], [-0.62, 0.46], [-0.5, 0.435], [0.5, 0.435], [0.62, 0.46], [0.8, 0.56], [0.9, 0.57]];
  for (const [t, w, dy] of [[0.024, 0.1, 0.045], [0.07, 0.022, 0], [0.024, 0.1, -0.045]] as const)
    prism(g, chassis, [...drop.map(([x, y]): [number, number] => [x, y + dy + t / 2]), ...[...drop].reverse().map(([x, y]): [number, number] => [x, y + dy - t / 2])], w, "xy", zs, { bevel: 0 });
  for (const s of sides) {
    const x = s * 0.415;
    for (let i = 0; i < 2; i++) {
      const len = 0.74 - i * 0.05;
      const leaf: [number, number][] = [];
      for (let k = 0; k <= 12; k++) {
        const u = -1 + k / 6;
        leaf.push([zs + u * len, 0.545 - i * 0.026 + 0.17 * u * u]);
      }
      prism(g, chassis, [...leaf.map(([z, y]): [number, number] => [z, y + 0.011 - 0.005 * Math.abs((z - zs) / len)]), ...[...leaf].reverse().map(([z, y]): [number, number] => [z, y - 0.011 + 0.005 * Math.abs((z - zs) / len)])], 0.089, "zy", x, { bevel: 0 });
    }
    box(g, chassis, 0.11, 0.06, 0.16, x, 0.58, zs, { r: 0.01 });
    for (const dz of [-0.055, 0.055]) for (const dx of [-0.052, 0.052]) cyl(g, steel, 0.009, 0.24, x + dx, 0.5, zs + dz, { seg: 8 });
    prism(g, chassis, [[zs + 0.86, 0.98], [zs + 0.62, 0.98], [zs + 0.68, 0.7], [zs + 0.8, 0.7]], 0.1, "zy", x, { bevel: 0.006 });
    prism(g, chassis, [[zs - 0.62, 0.98], [zs - 0.9, 0.98], [zs - 0.82, 0.84], [zs - 0.72, 0.84]], 0.1, "zy", x, { bevel: 0.006 });
    for (const dx of [-0.052, 0.052]) beam(g, steel, v3(x + dx, 0.86, zs - 0.77), v3(x + dx, 0.71, zs - 0.74), 0.012, 0.045);
    bar(g, black, v3(s * 0.52, 0.74, zs + 0.16), v3(s * 0.5, 0.98, zs + 0.2), 0.032, 14);
    bar(g, mats.chrome(), v3(s * 0.54, 0.48, zs + 0.1), v3(s * 0.52, 0.76, zs + 0.16), 0.012, 8);
  }

  yield;
  // Drive axles: banjo housings under trailing arms, air springs behind, brakes and dampers.
  for (const dz of [0.66, -0.66]) {
    const front = dz > 0;
    turn(g, chassis, [[0.075, -0.78], [0.075, -0.3], [0.1, -0.24], [0.2, -0.1], [0.215, 0], [0.2, 0.1], [0.1, 0.24], [0.075, 0.3], [0.075, 0.78]], 0, axleY, dz, { axis: "x", seg: 32 });
    turn(g, chassis, [[0, -0.23], [0.1, -0.225], [0.17, -0.15], [0.18, 0]], 0, axleY, dz, { axis: "z", seg: 32 });
    turn(g, steel, [[0.18, 0], [0.18, 0.1], [0.15, 0.14], [0.1, 0.2], [0.085, 0.36], [0, 0.37]], 0, axleY + 0.045, dz, { axis: "z", seg: 32 });
    for (let i = 0; i < 12; i++) cyl(g, steel, 0.009, 0.02, Math.cos((i * TAU) / 12) * 0.168, axleY + 0.045 + Math.sin((i * TAU) / 12) * 0.168, dz + 0.105, { axis: "z", seg: 6 });
    // The forward axle's divider passes the drive through to the rear one.
    if (front) turn(g, steel, [[0, -0.36], [0.065, -0.35], [0.075, -0.2], [0.1, -0.15], [0.1, 0.1]], 0, axleY + 0.13, dz, { axis: "z", seg: 28 });
    for (const s of sides) {
      const x = s * 0.44;
      prism(g, chassis, [[dz + 0.56, 0.74], [dz + 0.4, 0.74], [dz + 0.44, 0.5], [dz + 0.52, 0.5]], 0.1, "zy", x, { bevel: 0.006 });
      const arm: [number, number][] = [[dz + 0.5, 0.555], [dz + 0.2, 0.635], [dz - 0.12, 0.625], [dz - 0.26, 0.46], [dz - 0.54, 0.43]];
      prism(g, chassis, [...arm, ...[...arm].reverse().map(([z, y]): [number, number] => [z, y - 0.045])], 0.075, "zy", x, { bevel: 0.004 });
      box(g, chassis, 0.12, 0.05, 0.2, x, 0.6, dz, { r: 0.01 });
      for (const k of [-0.07, 0.07]) for (const dx of [-0.05, 0.05]) cyl(g, steel, 0.01, 0.26, x + dx, 0.53, dz + k, { seg: 8 });
      airSpring(g, x, 0.44, 0.735, dz - 0.41, 0.135);
      bar(g, black, v3(s * 0.55, 0.56, dz - 0.16), v3(s * 0.5, 0.95, dz - 0.3), 0.03, 14);
      brakeChamber(g, s * 0.3, axleY + 0.17, dz - 0.18);
      bar(g, steel, v3(s * 0.28, axleY + 0.05, dz - 0.12), v3(s * 0.62, axleY + 0.05, dz - 0.12), 0.018, 10);
    }
    // Torque rod up to the frame.
    bar(g, chassis, v3(0.05, axleY + 0.24, dz), v3(frameX - 0.03, 0.86, dz + 0.06), 0.024, 10);
  }

  yield;
  // Engine, gearbox and radiator under the hood.
  box(g, chassis, 0.5, 0.62, 1.2, 0, 1.22, 4.42, { r: 0.05 });
  box(g, chassis, 0.4, 0.22, 1.1, 0, 0.82, 4.42, { r: 0.06 });
  box(g, black, 1.05, 0.95, 0.12, 0, 1.24, 5.2, { r: 0.02 });
  turn(g, steel, [[0, -0.86], [0.07, -0.85], [0.075, -0.72], [0.16, -0.66], [0.17, -0.2], [0.27, -0.02], [0.27, 0.04]], 0, 0.9, 3.76, { axis: "z", seg: 32 });

  yield;
  // Fuel tanks, polished, strapped to the frame.
  for (const s of sides) {
    const [a, b, x, y, r] = [1.4, 2.84, s * 0.83, 0.7, 0.31];
    turn(g, polished, [[0, a], [r - 0.09, a + 0.006], [r - 0.02, a + 0.03], [r, a + 0.08], [r, b - 0.08], [r - 0.02, b - 0.03], [r - 0.09, b - 0.006], [0, b]], x, y, 0, { axis: "z", seg: 48, wear: { mud: 0.35, dust: 0.4 } });
    for (const z of [a + 0.24, b - 0.24]) {
      turn(g, chrome, [[r, z - 0.026], [r + 0.006, z - 0.024], [r + 0.006, z + 0.024], [r, z + 0.026]], x, y, 0, { axis: "z", seg: 48 });
      prism(g, chassis, [[s * 0.44, 0.98], [s * 0.44, 0.44], [s * 0.56, 0.4], [s * 0.53, 0.7], [s * 0.6, 0.94]], 0.06, "xy", z, { bevel: 0.004 });
    }
    cyl(g, chrome, 0.05, 0.05, s * 0.93, y + r - 0.005, b - 0.45, { seg: 24, rz: -s * 0.35 });
    // Step box under each door: batteries on the left, exhaust treatment on the right.
    const [sa, sb] = [2.93, 3.6];
    box(g, s > 0 ? black : polished, 0.4, 0.58, sb - sa, s * 0.82, 0.74, (sa + sb) / 2, { r: 0.02 });
    for (const [h, reach] of [[0.44, 1.17], [0.79, 1.13]] as const) {
      box(g, alu, 0.2, 0.03, sb - sa, s * (reach - 0.09), h, (sa + sb) / 2, { r: 0.006 });
      for (let i = 0; i < 9; i++) box(g, chrome, 0.17, 0.008, 0.016, s * (reach - 0.09), h + 0.017, sa + 0.07 + i * 0.066, { r: 0 });
    }
    for (const z of [sa, sb]) prism(g, alu, [[s * 0.98, 0.42], [s * 1.17, 0.42], [s * 1.17, 0.5], [s * 1.13, 0.83], [s * 0.98, 0.83]], 0.012, "xy", z, { bevel: 0 });
    // Skirt between the step box and the cab.
    box(g, body, 0.03, 0.12, 0.72, s * 0.99, 1.04, 3.27, { r: 0.008 });
  }

  yield;
  // Deck, air tanks, wet-kit reservoir, exhaust and the mast that carries the lines to the trailer.
  grating(g, alu, 0.72, 0.9, 0, frameTop + 0.018, 1.74, Math.PI / 2);
  for (const z of [2.95, 3.25]) turn(g, black, [[0, -0.33], [0.09, -0.31], [0.12, -0.27], [0.12, 0.27], [0.09, 0.31], [0, 0.33]], 0, 0.62, z, { axis: "x", seg: 24 });
  box(g, polished, 0.62, 0.72, 0.3, 0.36, 1.4, 2.42, { r: 0.03, seg: 2 });
  for (const y of [1.2, 1.6]) box(g, chrome, 0.63, 0.04, 0.31, 0.36, y, 2.42, { r: 0.006 });
  cyl(g, black, 0.05, 0.06, 0.36, 1.78, 2.42, { seg: 20 });
  const ex = v3(-0.86, 0, 2.5);
  tube(g, chrome, [v3(-0.86, 0.72, 2.95), v3(-0.86, 0.76, 2.62), v3(-0.86, 0.92, 2.5), v3(-0.86, 1.3, 2.5)], 0.062, { seg: 26, radial: 20 });
  turn(g, chrome, [[0.063, 1.25], [0.11, 1.32], [0.115, 1.36], [0.115, 2.5], [0.11, 2.54], [0.063, 2.6], [0.063, 3.3]], ex.x, 0, ex.z, { seg: 32 });
  tube(g, chrome, [v3(ex.x, 3.25, ex.z), v3(ex.x, 3.5, ex.z), v3(ex.x, 3.6, ex.z - 0.03), v3(ex.x, 3.68, ex.z - 0.12)], 0.063, { seg: 18, radial: 24 });
  tube(g, black, [v3(ex.x, 3.665, ex.z - 0.1), v3(ex.x, 3.683, ex.z - 0.124)], 0.054, { seg: 2, radial: 20 });
  yield;
  // Slots in the heat shield.
  for (let i = 0; i < 11; i++) for (let k = 0; k < 9; k++) {
    const a = (k * TAU) / 9 + (i % 2 ? 0.35 : 0);
    box(g, black, 0.004, 0.055, 0.02, ex.x + Math.cos(a) * 0.1145, 1.44 + i * 0.1, ex.z + Math.sin(a) * 0.1145, { r: 0, ry: -a });
  }
  for (const y of [1.55, 2.35]) beam(g, chrome, v3(ex.x, y, ex.z + 0.1), v3(ex.x, y, 2.7), 0.05, 0.03);
  bar(g, chrome, v3(-0.1, 1.02, 2.2), v3(-0.1, 2.18, 2.2), 0.018, 12);
  bar(g, chrome, v3(-0.38, 2.16, 2.2), v3(0.18, 2.16, 2.2), 0.012, 10);
  beam(g, chassis, v3(-0.1, 1.25, 2.2), v3(-0.1, 1.25, 2.67), 0.04, 0.04);
  for (const x of [-0.26, -0.1, 0.06]) turn(g, black, [[0.02, -0.03], [0.036, -0.025], [0.036, 0.02], [0.02, 0.03]], x, 1.72, 2.66, { axis: "z", seg: 16 });

  yield;
  // Half-fenders ahead of the drive tyres, flaps and lamps behind.
  for (const s of sides) {
    const rows = [0.62, 0.65, 1.17, 1.2].map((x, k) => Array.from({ length: 9 }, (_, i) => {
      const a = (8 + i * 9.5) * deg;
      const r = k % 3 ? 0.625 : 0.6;
      return v3(s * x, axleY + Math.sin(a) * r, 0.66 + Math.cos(a) * r);
    }));
    panel(g, mats.hose(), rows, 0.006, v3(s * 0.9, axleY, 0.66), 40);
    bar(g, steel, v3(s * 0.44, 0.93, 1.22), v3(s * 0.8, 0.9, 1.14), 0.018, 8);
    beam(g, chassis, v3(s * 0.43, 0.9, -1.45), v3(s * 1.2, 0.93, -1.5), 0.04, 0.04);
    box(g, mats.hose(), 0.6, 0.62, 0.012, s * 0.9, 0.59, -1.51, { r: 0.004 });
    box(g, chrome, 0.59, 0.07, 0.004, s * 0.9, 0.33, -1.518, { r: 0 });
  }
  box(g, chassis, 2 * frameX, 0.22, 0.03, 0, 0.87, z0, { r: 0.008 });
  for (const s of sides) for (const [i, m] of [lens.red, lens.white].entries()) {
    cyl(g, black, 0.06, 0.02, s * (0.33 - i * 0.14), 0.88, z0 - 0.02, { axis: "z", seg: 22 });
    cyl(g, m, 0.05, 0.022, s * (0.33 - i * 0.14), 0.88, z0 - 0.028, { axis: "z", seg: 22 });
  }

  yield;
  // Fifth wheel: a greased plate with its throat open to the rear, on brackets it can rock in.
  const kz = TRACTOR.kingpinZ;
  const y = TRACTOR.plateY;
  const half: [number, number][] = [[0.027, 0.03], [0.034, -0.05], [0.06, -0.14], [0.19, -0.42], [0.21, -0.45], [0.42, -0.45], [0.44, -0.42], [0.452, -0.2]];
  for (let i = 0; i <= 10; i++) half.push([0.457 * Math.cos((i / 10) * (Math.PI / 2) * 0.999), 0.457 * Math.sin((i / 10) * (Math.PI / 2))]);
  yield;
  // Black with grease, bright where trailers have rubbed its ramps.
  prism(g, chassis, [...half, ...half.slice(0, -1).reverse().map(([x, z]): [number, number] => [-x, z])].map(([x, z]): [number, number] => [x, z + kz]), 0.036, "xz", y - 0.0195, { bevel: 0.006, wear: { mud: 0.2, dust: 0.05 } });
  for (const s of sides) {
    // Approach ramps, side skirts, pivot pins and stands.
    const ramp = [v3(s * 0.21, y - 0.012, kz - 0.44), v3(s * 0.42, y - 0.012, kz - 0.44), v3(s * 0.4, y - 0.1, kz - 0.64), v3(s * 0.24, y - 0.1, kz - 0.64)];
    beam(g, steel, ramp[0]!.clone().lerp(ramp[1]!, 0.5), ramp[2]!.clone().lerp(ramp[3]!, 0.5), 0.19, 0.022);
    box(g, chassis, 0.025, 0.1, 0.62, s * 0.43, y - 0.085, kz - 0.06, { r: 0.006 });
    cyl(g, steel, 0.032, 0.12, s * 0.45, y - 0.1, kz, { axis: "x", seg: 20 });
    prism(g, chassis, [[kz - 0.2, frameTop + 0.012], [kz + 0.2, frameTop + 0.012], [kz + 0.07, y - 0.055], [kz - 0.07, y - 0.055]], 0.05, "zy", s * 0.47, { bevel: 0.008 });
    box(g, chassis, 0.13, 0.022, 1.15, s * 0.44, frameTop + 0.011, kz, { r: 0.004 });
    for (let i = 0; i < 9; i++) box(g, black, 0.02, 0.006, 0.05, s * 0.4, frameTop + 0.024, kz - 0.46 + i * 0.115, { r: 0 });
  }
  box(g, chassis, 0.8, 0.07, 0.05, 0, y - 0.07, kz + 0.22, { r: 0.008 });
  box(g, chassis, 0.8, 0.07, 0.05, 0, y - 0.07, kz - 0.05, { r: 0.008 });
  yield;
  // Locking jaws round the pin, and the release handle.
  for (const s of sides) box(g, chassis, 0.075, 0.045, 0.16, s * 0.072, y - 0.062, kz - 0.005, { r: 0.012 });
  tube(g, steel, [v3(0.1, y - 0.075, kz + 0.1), v3(0.42, y - 0.09, kz + 0.12), v3(0.6, y - 0.09, kz + 0.13), v3(0.64, y - 0.12, kz + 0.13), v3(0.64, y - 0.16, kz + 0.13)], 0.011, { seg: 24 });
}

/** The tractor for wide shots, from the same outlines. */
/** The tractor of a light rig, in steps: made at once, it took 22 to 30 ms in bun the first time. */
function* lightTractor(g: THREE.Object3D, body: THREE.Material, lens: Lenses) {
  const chrome = mats.chrome();
  const pane = mats.glass();
  const flat = { r: 0 };
  const coarse = (mat: THREE.Material, ks: number[], ys: number[]) => panel(g, mat, ys.map((y) => ks.map((k) => planPoint(k, y))), 0.02, CAB_IN, 40);
  coarse(body, [-13, -10, -7, 0, 7, 10, 13], [1.3, 2.02]);
  coarse(pane, [-10, -8, -5, 0, 5, 8, 10], [2.02, 2.4, 2.74]);
  yield;
  for (const s of sides) {
    const at = (ks: number[]) => (s > 0 ? ks : ks.map((k) => -k).reverse());
    coarse(body, at([13, 20, 22, 24, 28]), [1.08, 1.35, 2.02]);
    coarse(body, at([10, 13]), [2.02, 2.4, 2.78]);
    coarse(pane, at([13, 17]), [2.02, 2.4, 2.74]);
    coarse(body, at([17, 20, 22, 24, 28]), [2.02, 2.4, 2.78]);
    fender(g, body, s, 7);
    box(g, chrome, 0.2, 0.62, 0.075, s * 1.36, 2.32, 3.8, flat);
    box(g, chassis, 0.34, 0.02, 0.02, s * 1.18, 2.62, 3.74, flat);
    box(g, chrome, 0.4, 0.24, 0.1, s * 0.945, 0.9, 5.42, flat);
    box(g, lens.white, 0.26, 0.12, 0.02, s * 0.94, 0.9, 5.475, flat);
    box(g, chassis, 0.09, 0.27, 6.9, s * (frameX - 0.045), frameTop - 0.135, 1.84, flat);
    turn(g, polished, [[0, 1.4], [0.31, 1.4], [0.31, 2.84], [0, 2.84]], s * 0.83, 0.7, 0, { axis: "z", seg: 14 });
    box(g, chassis, 0.4, 0.58, 0.67, s * 0.82, 0.74, 3.265, flat);
    for (const [h, x] of [[0.44, 1.08], [0.79, 1.04]] as const) box(g, polished, 0.2, 0.03, 0.67, s * x, h, 3.265, flat);
    box(g, chassis, 0.6, 0.62, 0.012, s * 0.9, 0.59, -1.51, flat);
    box(g, lens.red, 0.12, 0.1, 0.02, s * 0.33, 0.88, -1.64, flat);
    box(g, chassis, 0.05, 0.2, 0.3, s * 0.47, 1.1, TRACTOR.kingpinZ, flat);
    yield;
  }
  coarse(body, [-28, -24, -22, -20, -13, -10, -7, 0, 7, 10, 13, 20, 22, 24, 28], [2.74, 2.88, 2.955, 3.005, 3.03]);
  crown(g, body, 4);
  panel(g, body, [HOOD[0]!, HOOD[2]!, HOOD[4]!, HOOD[7]!].map((h) => hoodRow(h, 5)), 0.012, v3(0, 1.2, 4.7), 40);
  yield;
  box(g, chassis, 1.22, 0.86, 0.06, 0, 1.2, 5.38, flat);
  box(g, chrome, 1.3, 0.07, 0.09, 0, 1.66, 5.4, flat);
  for (let i = 0; i < 6; i++) box(g, chrome, 1.18, 0.04, 0.03, 0, 0.84 + i * 0.135, 5.425, flat);
  bumper(g, chrome, 11);
  yield;
  for (const x of [-0.72, -0.16, 0, 0.16, 0.72]) box(g, lens.amber, 0.05, 0.05, 0.1, x, 2.93 - Math.abs(x) * 0.018, 3.5 - 0.17 * (x / 0.86) ** 2, flat);
  box(g, polished, 0.62, 0.72, 0.3, 0.36, 1.4, 2.42, flat);
  turn(g, chrome, [[0.063, 0.8], [0.063, 1.25], [0.115, 1.36], [0.115, 2.5], [0.063, 2.6], [0.063, 3.65]], -0.86, 0, 2.5, { seg: 10 });
  box(g, chassis, 0.9, 0.04, 0.84, 0, TRACTOR.plateY - 0.02, TRACTOR.kingpinZ, flat);
  cyl(g, chassis, 0.06, 1.8, 0, 0.46, STEER_Z, { axis: "x", seg: 6 });
  for (const d of [1, -1]) {
    cyl(g, chassis, 0.08, 1.6, 0, axleY, (d * TRACTOR.spread) / 2, { axis: "x", seg: 6 });
    sphere(g, chassis, 0.21, 0, axleY, (d * TRACTOR.spread) / 2, { seg: 8 });
  }
}

/* ---------- Moving links ---------- */

/** A rod of any length between two moving points. */
function rod(parent: THREE.Object3D, mat: THREE.Material, r: number) {
  const m = new THREE.Mesh(new THREE.CylinderGeometry(r, r, 1, 14).translate(0, 0.5, 0), mat);
  m.castShadow = true;
  parent.add(m);
  const d = v3();
  const up = v3(0, 1, 0);
  return (a: V3, b: V3) => {
    d.subVectors(b, a);
    m.scale.set(1, d.length(), 1);
    m.position.copy(a);
    m.quaternion.setFromUnitVectors(up, d.normalize());
  };
}
/** A drive shaft from `a` to `b` with a universal joint at each end. */
function driveShaft(parent: THREE.Object3D, a: V3, b: V3) {
  const axis = b.clone().sub(a);
  const len = axis.length();
  axis.normalize();
  const line = new THREE.Group();
  line.position.copy(a);
  line.quaternion.setFromUnitVectors(v3(0, 0, -1), axis);
  parent.add(line);
  const metal = mats.steel();
  const yoke = (g: THREE.Object3D, z: number, dir: number, turned: boolean) => {
    const y = node(g, 0, 0, z, { rz: turned ? Math.PI / 2 : 0 });
    for (const s of sides) box(y, metal, 0.024, 0.06, 0.085, s * 0.052, 0, dir * 0.03, { r: 0.01, seg: 2 });
    cyl(y, metal, 0.062, 0.03, 0, 0, dir * 0.075, { axis: "z", seg: 24 });
  };
  const shaft = new THREE.Group();
  cyl(shaft, metal, 0.05, len - 0.24, 0, 0, -len / 2, { axis: "z", seg: 28 });
  cyl(shaft, metal, 0.057, 0.12, 0, 0, -0.22, { axis: "z", seg: 24 });
  for (const [z, dir] of [[0, -1], [-len, 1]] as const) {
    yoke(shaft, z, dir, false);
    for (const axis of ["x", "y"] as const) cyl(shaft, metal, 0.014, 0.115, 0, 0, z, { axis, seg: 14 });
  }
  const spin = bakeFree(shaft, WEAR);
  line.add(spin);
  // The yokes on the gearbox and the axle turn about the truck's own axis.
  const ends = [a, b].map((p, i) => {
    const e = new THREE.Group();
    yoke(e, 0, i ? -1 : 1, true);
    const baked = bakeFree(e, WEAR);
    baked.position.copy(p);
    parent.add(baked);
    return baked;
  });
  const cos = Math.abs(axis.z);
  return (turnBy: number) => {
    for (const e of ends) e.rotation.z = turnBy;
    // A joint at an angle runs its far side a little ahead and behind twice a turn.
    const n = Math.round(turnBy / Math.PI);
    spin.rotation.z = Math.atan(Math.tan(turnBy - n * Math.PI) * cos) + n * Math.PI;
  };
}

/** The lines between tractor and trailer: coiled air and light lines, and plain hydraulic hose for a floor. */
function umbilicals(parent: THREE.Object3D, ends: { from: V3; coil: boolean; colour: string }[]) {
  const [along, radial] = [150, 6];
  const per = (along + 1) * radial;
  const pos = new Float32Array(ends.length * per * 3);
  const colours = new Float32Array(pos.length);
  const idx: number[] = [];
  ends.forEach((e, n) => {
    const c = new THREE.Color(e.colour);
    for (let i = 0; i < per; i++) colours.set([c.r, c.g, c.b], (n * per + i) * 3);
    for (let i = 0; i < along; i++)
      for (let k = 0; k < radial; k++) {
        const [a, b] = [n * per + i * radial + k, n * per + i * radial + ((k + 1) % radial)];
        idx.push(a, b, a + radial, b, b + radial, a + radial);
      }
  });
  const g = new THREE.BufferGeometry();
  const normals = new Float32Array(pos.length);
  g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
  g.setAttribute("normal", new THREE.BufferAttribute(normals, 3));
  g.setAttribute("color", new THREE.BufferAttribute(colours, 3));
  g.setIndex(idx);
  const mesh = new THREE.Mesh(g, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.45 }));
  mesh.castShadow = true;
  mesh.frustumCulled = false;
  parent.add(mesh);
  const [p, q, t, n1, n2, prev] = [v3(), v3(), v3(), v3(), v3(), v3()];
  return (to: V3[]) => {
    ends.forEach((e, n) => {
      const b = to[n]!;
      const span = e.from.distanceTo(b);
      const slack = e.coil ? 0.16 : Math.max(0.12, 0.62 - span * 0.25);
      const [r, turns] = e.coil ? [0.034, 19] : [0, 0];
      const line = (u: number, out: V3) => {
        out.lerpVectors(e.from, b, u);
        out.y -= slack * 4 * u * (1 - u);
        if (r) {
          // The coil has straight tails.
          const m = Math.min(1, Math.min(u, 1 - u) * 14);
          const a = u * turns * TAU;
          out.y += r * m * Math.cos(a);
          out.x += r * m * Math.sin(a);
        }
        return out;
      };
      const thick = e.coil ? 0.0062 : 0.0145;
      for (let i = 0; i <= along; i++) {
        const u = i / along;
        line(u, p);
        t.subVectors(line(Math.min(1, u + 0.002), q), line(Math.max(0, u - 0.002), prev)).normalize();
        n1.set(0.31, 0.2, 0.93).cross(t).normalize();
        n2.crossVectors(t, n1);
        for (let k = 0; k < radial; k++) {
          const [c, s] = [Math.cos((k * TAU) / radial), Math.sin((k * TAU) / radial)];
          const o = (n * per + i * radial + k) * 3;
          normals[o] = n1.x * c + n2.x * s;
          normals[o + 1] = n1.y * c + n2.y * s;
          normals[o + 2] = n1.z * c + n2.z * s;
          pos[o] = p.x + normals[o]! * thick;
          pos[o + 1] = p.y + normals[o + 1]! * thick;
          pos[o + 2] = p.z + normals[o + 2]! * thick;
        }
      }
    });
    g.getAttribute("position").needsUpdate = true;
    g.getAttribute("normal").needsUpdate = true;
  };
}

/* ---------- The rig ---------- */

export type RigKind = "bobtail" | "walking-floor" | "tanker";
export interface RigPose {
  /** Angle of a single wheel midway between the steer wheels, radians, positive to the left. */
  steer: number;
  /** Trailer against tractor about the kingpin, radians, positive when the trailer's nose points left of the tractor's. */
  hitch: number;
  /** Metres the tractor has rolled forward. */
  distance: number;
  /** Metres the trailer's wheels have rolled, where that differs. */
  trailerDistance?: number;
  /** The three slat groups, metres from the discharge end of their stroke, 0 to 0.2. */
  floor: readonly [number, number, number];
  /** Barn doors, 0 shut to 1 pinned back. */
  doors: number;
  /** Tarp, 0 rolled up to 1 drawn. */
  tarp: number;
  lights: boolean;
}
export interface Rig {
  /** Stands with the middle of its drive tandem over the group's origin. */
  group: THREE.Group;
  lights: Lenses;
  /** The trailer's own group: turn or place things in its frame. */
  trailer: THREE.Group | undefined;
  set(pose: Partial<RigPose>): void;
  /** Another haulier's color. */
  paint(colour: string): void;
  /** See {@link WalkingFloorTrailer.setLoad}. Does nothing for other rigs. */
  setLoad(heights: ArrayLike<number> | null, moved?: number): void;
  /** Takes the near wall and the load off a walking-floor trailer. */
  open(on: boolean): void;
}

/** Steer angles of the left and right wheels whose axes meet on the line of the drive tandem. */
export function ackermann(steer: number): [left: number, right: number] {
  if (Math.abs(steer) < 1e-6) return [steer, steer];
  const r = STEER_Z / Math.tan(steer);
  const half = 0.9;
  return [Math.atan(STEER_Z / (r - half)), Math.atan(STEER_Z / (r + half))].map((a) => (Math.sign(a) === Math.sign(steer) ? a : a + Math.sign(steer) * Math.PI)) as [number, number];
}

/** `detail` "light" keeps every motion on under 12,000 triangles, for rigs seen from far off. */
export const makeRig = (kind: RigKind, colour?: string, detail?: "full" | "light") => atOnce(rigging(kind, colour, detail));
/** Built in steps, for a page that has something else to do. */
export function* rigging(kind: RigKind, colour = "#1f5a4c", detail: "full" | "light" = "full"): Generator<void, Rig> {
  const light = detail === "light";
  const coated = (c: string) => paint(c, { rough: 0.36, coat: 0.85, mudAmount: 0.7, dustAmount: 0.6 });
  let body = coated(colour);
  const lights = lenses();
  const group = new THREE.Group();
  group.name = `rig:${kind}`;
  const parts = new THREE.Group();
  const panes = new THREE.Group();
  if (light) yield* lightTractor(parts, body, lights);
  else {
    yield* cab(parts, panes, body, lights);
    yield;
    yield* nose(parts, panes, body, lights);
    yield;
    yield* frame(parts, body, lights);
    yield;
  }
  group.add(yield* bakingFree(parts, WEAR));
  yield;
  const glass = yield* bakingFree(panes);
  glass.children.forEach((p) => {
    p.castShadow = false;
    p.renderOrder = 2;
  });
  group.add(glass);

  // Steer wheels on their knuckles, joined by the tie rod.
  const wheel = light ? lightWheels() : steerWheel();
  yield;
  const knuckleParts = (s: number) => {
    const k = new THREE.Group();
    cyl(k, chassis, 0.034, 0.24, 0, 0.055, 0, { seg: 18 });
    for (const y of [0.15, -0.045]) cyl(k, chassis, 0.04, 0.012, 0, y, 0, { seg: 18 });
    box(k, chassis, 0.13, 0.15, 0.13, s * 0.05, 0.03, 0, { r: 0.03, seg: 2 });
    beam(k, chassis, v3(0, -0.05, 0), v3(-s * 0.045, -0.06, -0.21), 0.035, 0.05);
    sphere(k, chassis, 0.026, -s * 0.045, -0.06, -0.21);
    if (s > 0) beam(k, chassis, v3(0, 0.12, 0), v3(-0.07, 0.16, 0.15), 0.035, 0.05);
    brakeChamber(k, -s * 0.03, 0.17, -0.12);
    return bakeFree(k, WEAR);
  };
  const knuckles = sides.map((s) => {
    const k = new THREE.Group();
    k.position.set(s * 0.9, axleY, STEER_Z);
    const spin = new THREE.Group();
    spin.position.x = s * (TRACTOR.steerX - 0.9);
    if (s < 0) spin.rotation.y = Math.PI;
    const w = wheel.clone();
    spin.add(w);
    k.add(spin);
    if (!light) k.add(knuckleParts(s));
    group.add(k);
    return { s, k, w };
  });
  const tie = light ? undefined : rod(group, mats.steel(), 0.02);
  const drag = light ? undefined : rod(group, mats.steel(), 0.018);
  yield;
  const driveWheels = light ? lightWheels(TRACTOR.driveX) : yield* dualAxling(TRACTOR.driveX, true);
  yield;
  const drives = [1, -1].map((d) => {
    const a = d > 0 ? driveWheels : driveWheels.clone();
    a.position.set(0, axleY, (d * TRACTOR.spread) / 2);
    group.add(a);
    return a;
  });
  const shafts = light ? [] : [
    driveShaft(group, v3(0, 0.9, 2.84), v3(0, axleY + 0.045, 1.1)),
    driveShaft(group, v3(0, axleY + 0.13, 0.25), v3(0, axleY + 0.045, -0.22)),
  ];

  yield;
  const pull: Trailer | undefined = kind === "walking-floor" ? yield* walkingFloor(lights, light) : kind === "tanker" ? yield* tankering(lights, light) : undefined;
  const floor = kind === "walking-floor" ? (pull as WalkingFloorTrailer) : undefined;
  let lines: ((to: V3[]) => void) | undefined;
  if (pull) {
    pull.group.position.z = TRACTOR.kingpinZ;
    group.add(pull.group);
    const ends = [
      { from: v3(-0.26, 1.72, 2.63), coil: true, colour: "#b3201a" },
      { from: v3(0.06, 1.72, 2.63), coil: true, colour: "#1d4fa0" },
      { from: v3(-0.1, 1.72, 2.63), coil: true, colour: "#1c5b34" },
      { from: v3(0.24, 1.12, 2.26), coil: false, colour: "#141414" },
      { from: v3(0.34, 1.12, 2.26), coil: false, colour: "#141414" },
    ];
    if (!light) lines = umbilicals(group, ends.slice(0, pull.sockets.length));
  }

  const pose: RigPose = { steer: 0, hitch: 0, distance: 0, floor: [0, 0, 0], doors: 0, tarp: 0, lights: false };
  const [arms, pitman] = [[v3(), v3()], v3()];
  const y = v3(0, 1, 0);
  let hitched = Number.NaN;
  const apply = () => {
    const turns = ackermann(pose.steer);
    const roll = pose.distance / axleY;
    knuckles.forEach(({ s, k, w }, i) => {
      k.rotation.y = turns[i]!;
      w.rotation.x = s * roll;
      arms[i]!.set(-s * 0.045, -0.06, -0.21).applyAxisAngle(y, turns[i]!).add(k.position);
    });
    tie?.(arms[0]!, arms[1]!);
    pitman.set(-0.07, 0.16, 0.15).applyAxisAngle(y, turns[0]!).add(knuckles[0]!.k.position);
    drag?.(pitman, v3(pitman.x - 0.1, pitman.y + 0.05, pitman.z + 0.62));
    for (const d of drives) d.rotation.x = roll;
    for (const s of shafts) s(roll * TRACTOR.axleRatio);
    if (pull) {
      pull.group.rotation.y = pose.hitch;
      pull.roll((pose.trailerDistance ?? pose.distance) / axleY);
      if (hitched !== pose.hitch) lines?.(pull.sockets.map((p) => p.clone().applyAxisAngle(y, pose.hitch).add(pull.group.position)));
      hitched = pose.hitch;
    }
    floor?.floor(pose.floor);
    floor?.doors(pose.doors);
    floor?.tarp(pose.tarp);
    lights.set(pose.lights, 1.6);
  };
  apply();
  return {
    group,
    lights,
    trailer: pull?.group,
    set(p) {
      Object.assign(pose, p);
      apply();
    },
    paint(to) {
      const next = coated(to);
      group.traverse((x) => x instanceof THREE.Mesh && x.material === body && (x.material = next));
      body = next;
    },
    setLoad(heights, moved) {
      floor?.setLoad(heights, moved);
    },
    open(on) {
      floor?.open(on);
    },
  };
}

/** For src/studio.ts. `option`: walking-floor (default), tanker, bobtail, open, load, light; and steer=, hitch= (degrees), doors=, tarp=, floor=a,b,c. */
export function exhibit(option: string) {
  const value = (name: string) => Number(new RegExp(`${name}=(-?[\\d.]+)`).exec(option)?.[1] ?? 0);
  const kind: RigKind = option.includes("tanker") ? "tanker" : option.includes("bobtail") ? "bobtail" : "walking-floor";
  const rig = makeRig(kind, undefined, option.includes("light") ? "light" : "full");
  if (option.includes("load")) rig.setLoad(heaped());
  rig.open(option.includes("open"));
  const floor = (/floor=([\d.]+),([\d.]+),([\d.]+)/.exec(option)?.slice(1).map(Number) ?? [0, 0, 0]) as [number, number, number];
  return {
    object: rig.group,
    reach: 16,
    at: (t: number) => rig.set({ steer: value("steer") * deg, hitch: value("hitch") * deg, distance: t, doors: value("doors"), tarp: value("tarp"), lights: option.includes("lamps"), floor }),
  };
}
