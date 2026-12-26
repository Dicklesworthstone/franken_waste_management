/**
 * A 56-tonne landfill compactor, to the published dimensions of a Cat 836K (specification AEHQ7077): 4.550 m wheelbase,
 * 10.182 m long with the blade down, 4.280 m over wheels 1.400 m wide and 2.125 m across the tips, 40 tips a wheel.
 * The machine wears no maker's name.
 *
 * It is built as it moves. The rear frame carries engine, cab and an axle that rocks 13° each way; the front frame turns
 * 43° each way on the hitch; the blade swings on arms over the front axle. The hinge pins are placed so that the sheet's
 * cylinder strokes give the sheet's travel: 1.021 m of lift cylinder for 1.730 m of blade, 0.740 m of steering cylinder
 * for 86° of turn. Every wheel turns on a planetary final drive whose teeth mesh (see gears.ts).
 *
 * Metres. y is up, +z forward, +x to the driver's left. The hitch stands over the origin and the tips touch y = 0.
 */
import * as THREE from "three";
import { PRESSURE_20, planetPhase, radii, ringPhase, spur, type GearSpec } from "./gears";
import type { Machine } from "../client/physics";
import { fusing, movers } from "./fuse";
import { seating } from "./person";
import { coupling } from "./powertrain";
import { atOnce } from "./slowly";
import {
  bakeFree, bakingFree, bar, beacon, beam, bottle, box, cyl, deck, grime, lamp, lathe, lenses, mats, mirror, node, paint, plate, prism, rail, sphere, stairs, tube, v3,
  type Lenses, type Wear,
} from "./kit";

export const COMPACTOR = {
  wheelbase: 4.55,
  axleZ: 2.275,
  axleY: 1.0625,
  /** Centre of a wheel to the centre of the machine. */
  trackX: 1.44,
  drumR: 0.885,
  tipR: 1.0625,
  drumW: 1.4,
  steerMax: (43 * Math.PI) / 180,
  rockMax: (13 * Math.PI) / 180,
  /** Blade arm pivot, arm end of the lift cylinder, and the trunnion on the tower, as (y, z). */
  arm: { y: 1.65, z: 1.2 },
  liftArm: { x: 0.5, y: 1.0, z: 3.6 },
  liftTower: { x: 0.5, y: 2.95, z: 2.5 },
  bladeUp: (26.3 * Math.PI) / 180,
  bladeDown: (-6.1 * Math.PI) / 180,
  /** Steering cylinder pins: on the rear frame behind the hitch and on the front frame ahead of it. */
  steerRear: { x: 0.474, z: -1.0 },
  steerFront: { x: 0.5265, z: 0.5265 },
  steerY: 1.32,
  edgeZ: 4.72,
} as const;

/** The planetary set in each wheel: the sun drives, the ring is held, the planet carrier turns the wheel. */
export const FINAL = { sun: 17, planet: 25, ring: 67, planets: 3, module: 0.01, face: 0.12, ratio: 1 + 67 / 17 } as const;
/** The spiral bevel pair in each axle. */
export const CROWN = { pinion: 11, crown: 37, module: 0.0125, face: 0.07 } as const;

export interface Tip {
  /** From straight down, turning forward, with the wheel at rest. */
  angle: number;
  /** Along the axle from the middle of the drum, outward. */
  lateral: number;
  kind: "paddle" | "plus";
}
/** Forty tips in five rows of eight. Taken round the drum they come 9° apart, so the machine rides level. */
export const TIPS: Tip[] = [-2, -1, 0, 1, 2].flatMap((row, i) =>
  Array.from({ length: 8 }, (_, k): Tip => ({
    angle: ((k * 45 + ((i * 18) % 45)) * Math.PI) / 180,
    lateral: row * 0.285,
    kind: Math.abs(row) === 2 ? "plus" : "paddle",
  })),
);

const { axleY, axleZ, trackX, drumR, tipR, drumW } = COMPACTOR;
const sides = [1, -1] as const;
const WEAR: Wear = { mudTop: 2.1, mudBottom: 0.2, mud: 0.75, dust: 0.75 };
const deg = Math.PI / 180;

const tipSteel = () => tipMat;
const tipMat = grime(new THREE.MeshStandardMaterial({ color: "#b4b2ab", metalness: 0.92, roughness: 0.33 }), { mudAmount: 0.7, variation: 0.8 });
const drumMat = grime(new THREE.MeshStandardMaterial({ color: "#7d6a4b", metalness: 0.55, roughness: 0.58 }), { mudAmount: 0.9, variation: 1 });
const gearSteel = new THREE.MeshStandardMaterial({ color: "#c3c7ca", metalness: 0.95, roughness: 0.24 });
const gearDark = new THREE.MeshStandardMaterial({ color: "#7f868c", metalness: 0.9, roughness: 0.34 });
const bronze = new THREE.MeshStandardMaterial({ color: "#b98a4a", metalness: 0.9, roughness: 0.35 });
const cabGlass = new THREE.MeshPhysicalMaterial({
  color: "#a9bfc4", metalness: 0, roughness: 0.03, transparent: true, opacity: 0.2, envMapIntensity: 2.6, side: THREE.DoubleSide, depthWrite: false,
});
const seatCloth = new THREE.MeshStandardMaterial({ color: "#26282b", roughness: 0.95 });
const screen = new THREE.MeshStandardMaterial({ color: "#0a1418", emissive: "#5fc7d8", emissiveIntensity: 0.7, roughness: 0.2 });

/* ---------- Wheel ---------- */

/** One cast tip, standing on the drum with its working face at the tip radius. Local y points out of the drum, x along the axle. */
function tip(parent: THREE.Object3D, kind: Tip["kind"]) {
  const h = tipR - drumR;
  const solid = (rings: [y: number, x: number, z: number][], mat: THREE.Material) => {
    const pos: number[] = [];
    const at = ([y, x, z]: [number, number, number]) => [v3(-x, y, -z), v3(x, y, -z), v3(x, y, z), v3(-x, y, z)];
    const quad = (a: THREE.Vector3, b: THREE.Vector3, c: THREE.Vector3, d: THREE.Vector3) => {
      for (const p of [a, c, b, a, d, c]) pos.push(p.x, p.y, p.z);
    };
    for (let i = 0; i < rings.length - 1; i++) {
      const lo = at(rings[i]!);
      const hi = at(rings[i + 1]!);
      for (let k = 0; k < 4; k++) quad(lo[k]!, lo[(k + 1) % 4]!, hi[(k + 1) % 4]!, hi[k]!);
    }
    const top = at(rings.at(-1)!);
    quad(top[0]!, top[1]!, top[2]!, top[3]!);
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    g.computeVertexNormals();
    parent.add(new THREE.Mesh(g, mat));
  };
  // The weld-on base, then the hard casting: a blade across the drum, and for a plus tip one along it as well.
  solid([[-0.02, 0.112, 0.105], [0.035, 0.108, 0.098], [0.06, 0.098, 0.078]], drumMat);
  solid([[0.05, 0.1, 0.05], [0.1, 0.1, 0.04], [h - 0.012, 0.098, 0.031], [h, 0.09, 0.024]], tipSteel());
  if (kind === "plus") solid([[0.05, 0.05, 0.1], [0.1, 0.04, 0.098], [h - 0.012, 0.031, 0.092], [h, 0.024, 0.085]], tipSteel());
  else for (const s of sides) solid([[0.05, 0.026, 0.098], [0.085, 0.022, 0.07], [0.125, 0.016, 0.036]], tipSteel());
}

/** What the tips of a right-hand drum are ahead by, so that each row of a pair of drums starts its turn together. */
const LEAD = (18 * Math.PI) / 180;
/** A wheel for the left side, its dished face to +x. The right side wears the same wheel turned round. `hand` -1 sets the rows of tips in the other order. */
function wheel(hand: 1 | -1): THREE.Group {
  const g = new THREE.Group();
  const w = drumW / 2;
  // Drum, its two dished ends and the bolted hub flange, as one turned section.
  lathe(g, drumMat, [[drumR - 0.05, -w], [drumR, -w], [drumR, w], [drumR - 0.05, w], [drumR - 0.055, w - 0.05], [0.47, 0.3], [0.47, 0.24], [0.4, 0.24]], 0, 0, 0, { axis: "x", seg: 72 });
  lathe(g, drumMat, [[0.42, -0.3], [0.44, -0.34], [drumR - 0.055, -w + 0.05], [drumR - 0.05, -w]], 0, 0, 0, { axis: "x", seg: 72 });
  // Wear ring round the outer rim, polished by the ground.
  lathe(g, tipSteel(), [[drumR - 0.03, w - 0.002], [drumR + 0.012, w - 0.002], [drumR + 0.012, w + 0.012], [drumR - 0.05, w + 0.012]], 0, 0, 0, { axis: "x", seg: 72 });
  for (const t of TIPS) {
    const n = node(g, hand * t.lateral, -Math.cos(t.angle) * drumR, Math.sin(t.angle) * drumR);
    n.rotation.x = Math.PI - t.angle;
    tip(n, t.kind);
  }
  // Hub flange and its studs.
  lathe(g, mats.dark(), [[0.4, 0.2], [0.465, 0.2], [0.465, 0.275], [0.455, 0.285], [0.4, 0.285]], 0, 0, 0, { axis: "x", seg: 60 });
  for (let i = 0; i < 36; i++) {
    const a = (i * Math.PI) / 18;
    cyl(g, mats.steel(), 0.0165, 0.045, 0.305, Math.cos(a) * 0.434, Math.sin(a) * 0.434, { axis: "x", seg: 6 });
  }
  return bakeFree(g, { mudTop: 5, mudBottom: -1, mud: 0.55, dust: 0.35 });
}

/** The final-drive cover that turns with the wheel. Taken off, it shows the planetary set. */
function hubCover(): THREE.Group {
  const g = new THREE.Group();
  lathe(g, drumMat, [[0.402, 0.24], [0.402, 0.305], [0.385, 0.325], [0.2, 0.34], [0.185, 0.355], [0, 0.355]], 0, 0, 0, { axis: "x", seg: 48 });
  for (let i = 0; i < 12; i++) {
    const a = (i * Math.PI) / 6;
    cyl(g, mats.steel(), 0.012, 0.03, 0.335, Math.cos(a) * 0.35, Math.sin(a) * 0.35, { axis: "x", seg: 6 });
  }
  for (const a of [0.6, 0.6 + Math.PI]) cyl(g, mats.steel(), 0.024, 0.03, 0.355, Math.cos(a) * 0.12, Math.sin(a) * 0.12, { axis: "x", seg: 6 });
  return bakeFree(g, { mudTop: 5, mudBottom: -1, mud: 0.5, dust: 0.3 });
}

const SUN: GearSpec = { teeth: FINAL.sun, module: FINAL.module, pressure: PRESSURE_20, backlash: 0.0003 };
const PLANET: GearSpec = { teeth: FINAL.planet, module: FINAL.module, pressure: PRESSURE_20, backlash: 0.0003 };
const RING: GearSpec = { teeth: FINAL.ring, module: FINAL.module, pressure: PRESSURE_20, internal: true, backlash: 0.0003 };

interface FinalDrive {
  group: THREE.Group;
  /** Sets the wheel's turn; the sun, planets and carrier follow through their teeth. */
  set(wheel: number): void;
}
let finalTpl: { sun: THREE.BufferGeometry; planet: THREE.BufferGeometry; ring: THREE.BufferGeometry; carrier: THREE.Group } | undefined;
/** One planetary final drive, axis along x, its open face to +x. */
/** The gears every final drive shares. */
function* gearing(): Generator<void, NonNullable<typeof finalTpl>> {
  if (!finalTpl) {
    const carrier = new THREE.Group();
    const orbit = radii(SUN).pitch + radii(PLANET).pitch;
    // The carrier: a three-armed plate behind the gears, with the pins the planets turn on and their retaining caps.
    lathe(carrier, gearDark, [[0.06, -0.085], [0.305, -0.085], [0.305, -0.066], [0.06, -0.066]], 0, 0, 0, { axis: "z", seg: 48 });
    for (let i = 0; i < FINAL.planets; i++) {
      const a = (i * 2 * Math.PI) / FINAL.planets;
      const [x, y] = [orbit * Math.cos(a), orbit * Math.sin(a)];
      cyl(carrier, gearDark, 0.048, 0.17, x, y, -0.005, { axis: "z", seg: 24 });
      cyl(carrier, bronze, 0.062, 0.006, x, y, 0.063, { axis: "z", seg: 28 });
      cyl(carrier, mats.steel(), 0.013, 0.02, x, y, 0.086, { axis: "z", seg: 6 });
      // Webs between the planets tie the pins together.
      const b = a + Math.PI / FINAL.planets;
      const web = box(carrier, gearDark, 0.07, 0.12, 0.13, 0.245 * Math.cos(b), 0.245 * Math.sin(b), 0, { r: 0.012 });
      web.rotation.z = b;
    }
    const sun = spur(SUN, FINAL.face, { bore: 0.034 });
    yield;
    const planet = spur(PLANET, FINAL.face, { bore: 0.05 });
    yield;
    const ring = spur(RING, FINAL.face, { bore: 0.392 });
    yield;
    finalTpl = { sun, planet, ring, carrier: bakeFree(carrier) };
  }
  return finalTpl;
}
function finalDrive(): FinalDrive {
  const t = atOnce(gearing());
  const group = new THREE.Group();
  // The gears are drawn about z; this lays their axis along x and keeps the sense of rotation.
  const lay = node(group, 0.155, 0, 0, { ry: Math.PI / 2 });
  const orbit = radii(SUN).pitch + radii(PLANET).pitch;
  const mesh = (g: THREE.BufferGeometry, m: THREE.Material) => {
    const o = new THREE.Mesh(g, m);
    o.castShadow = o.receiveShadow = true;
    lay.add(o);
    return o;
  };
  const sun = mesh(t.sun, gearSteel);
  const ring = mesh(t.ring, gearDark);
  const planets = Array.from({ length: FINAL.planets }, () => mesh(t.planet, gearSteel));
  const carrier = t.carrier.clone();
  lay.add(carrier);
  const shaft = new THREE.Mesh(new THREE.CylinderGeometry(0.036, 0.036, 0.3, 24).rotateX(Math.PI / 2), gearSteel);
  shaft.position.z = -0.08;
  lay.add(shaft);
  const set = (w: number) => {
    const s = w * FINAL.ratio;
    sun.rotation.z = s;
    carrier.rotation.z = w;
    planets.forEach((p, i) => {
      const at = w + (i * 2 * Math.PI) / FINAL.planets;
      p.position.set(orbit * Math.cos(at), orbit * Math.sin(at), 0);
      p.rotation.z = planetPhase(FINAL.sun, FINAL.planet, at, s);
    });
  };
  set(0);
  ring.rotation.z = ringPhase(FINAL.planet, FINAL.ring, 0, planets[0]!.rotation.z);
  return { group, set };
}

/* ---------- Hydraulic cylinder ---------- */

interface Ram {
  /** Stretches the cylinder between its two pins. */
  set(a: THREE.Vector3, b: THREE.Vector3): void;
}
/** A cylinder whose barrel hangs from pin `a` and whose rod reaches pin `b`. `ahead` is how far the barrel runs past its pin. */
function ram(parent: THREE.Object3D, bore: number, barrel: number, rod: number, colour: THREE.Material, ahead = barrel): Ram {
  const r = bore / 2 + 0.018;
  const body = new THREE.Group();
  const back = ahead - barrel;
  cyl(body, colour, r, barrel, 0, back + barrel / 2, 0, { seg: 24 });
  cyl(body, colour, r + 0.016, 0.07, 0, ahead - 0.035, 0, { seg: 24 });
  for (let i = 0; i < 8; i++) cyl(body, mats.steel(), 0.011, 0.02, Math.cos(i * 0.785) * (r - 0.004), ahead + 0.006, Math.sin(i * 0.785) * (r - 0.004), { seg: 6 });
  if (back === 0) cyl(body, colour, r * 0.85, 0.12, 0, 0, 0, { axis: "x", seg: 20 });
  else {
    // Trunnion mount: a collar with two stub pins part-way up the barrel.
    cyl(body, colour, r + 0.03, 0.16, 0, 0, 0, { seg: 24 });
    cyl(body, mats.steel(), 0.045, 2 * r + 0.24, 0, 0, 0, { axis: "x", seg: 18 });
    cyl(body, colour, r + 0.01, 0.05, 0, back + 0.02, 0, { seg: 24 });
  }
  // Ports and the hard line that feeds the rod end.
  box(body, mats.dark(), 0.07, 0.07, 0.08, 0, back + 0.12, r + 0.02, { r: 0.01 });
  box(body, mats.dark(), 0.07, 0.07, 0.08, 0, ahead - 0.12, r + 0.02, { r: 0.01 });
  bar(body, mats.steel(), v3(0.03, back + 0.12, r + 0.05), v3(0.03, ahead - 0.12, r + 0.05), 0.012, 8);
  const stick = new THREE.Group();
  cyl(stick, mats.chrome(), rod / 2, 1.02 * barrel, 0, -0.51 * barrel, 0, { seg: 24 });
  cyl(stick, colour, rod * 0.85, 0.11, 0, 0, 0, { axis: "x", seg: 20 });
  cyl(stick, mats.steel(), 0.04, 0.2, 0, 0, 0, { axis: "x", seg: 16 });
  const a = bakeFree(body, WEAR);
  const b = bakeFree(stick, WEAR);
  parent.add(a, b);
  const d = new THREE.Vector3();
  const up = new THREE.Vector3(0, 1, 0);
  return {
    set(p, q) {
      d.subVectors(q, p).normalize();
      a.position.copy(p);
      a.quaternion.setFromUnitVectors(up, d);
      b.position.copy(q);
      b.quaternion.copy(a.quaternion);
    },
  };
}

/* ---------- Frames and bodywork ---------- */

/** A framed panel of pressed louvres on the side of the hood, facing ±x. */
function louvres(parent: THREE.Object3D, frame: THREE.Material, s: number, x: number, y0: number, y1: number, z0: number, z1: number) {
  const [w, h] = [z1 - z0, y1 - y0];
  box(parent, mats.black(), 0.02, h, w, s * (x - 0.03), (y0 + y1) / 2, (z0 + z1) / 2, { r: 0 });
  for (const z of [z0, z1]) box(parent, frame, 0.03, h + 0.06, 0.045, s * x, (y0 + y1) / 2, z);
  for (const y of [y0, y1]) box(parent, frame, 0.03, 0.045, w + 0.045, s * x, y, (z0 + z1) / 2);
  const n = Math.round(h / 0.062);
  for (let i = 0; i < n; i++) box(parent, frame, 0.008, 0.062, w - 0.03, s * (x - 0.004), y0 + ((i + 0.5) * h) / n, (z0 + z1) / 2, { rz: s * 0.62, r: 0 });
}
/** Hinges, a latch and a seam: what makes a panel a door. */
function door(parent: THREE.Object3D, mat: THREE.Material, s: number, x: number, y0: number, y1: number, z0: number, z1: number) {
  box(parent, mat, 0.026, y1 - y0, z1 - z0, s * x, (y0 + y1) / 2, (z0 + z1) / 2, { r: 0.01 });
  for (const y of [y0 + 0.16, y1 - 0.16]) cyl(parent, mats.dark(), 0.014, 0.1, s * (x + 0.02), y, z1 - 0.01, { seg: 8 });
  box(parent, mats.black(), 0.02, 0.12, 0.05, s * (x + 0.016), (y0 + y1) / 2, z0 + 0.09, { r: 0.006 });
}

/** The striker bars that keep waste from packing between the tips: a beam ahead of the wheel and a finger for each gap. */
function strikers(parent: THREE.Object3D, mat: THREE.Material, s: number, z: number, dir: number, y: number = axleY) {
  const at = z + dir * 1.3;
  box(parent, mat, 1.46, 0.2, 0.17, s * (trackX - 0.02), y, at, { r: 0.012 });
  box(parent, mats.black(), 0.02, 0.12, 0.1, s * (trackX + 0.715), y, at, { r: 0 });
  for (const lateral of [-0.43, -0.1425, 0.1425, 0.43]) {
    const x = s * (trackX + lateral);
    beam(parent, tipSteel(), v3(x, y, at - dir * 0.05), v3(x, y - 0.02, z + dir * (drumR + 0.03)), 0.06, 0.12);
    box(parent, mat, 0.1, 0.16, 0.05, x, y, at - dir * 0.1);
    for (const u of [-0.05, 0.05]) cyl(parent, mats.steel(), 0.012, 0.03, x + u * 0.5, y + 0.06, at + dir * 0.095, { axis: "z", seg: 6 });
  }
}

function* rearFrame(yellow: THREE.Material, lens: Lenses): Generator<void, { skin: THREE.Group; frame: THREE.Group }> {
  const skin = new THREE.Group();
  const frame = new THREE.Group();
  const dark = mats.dark();
  const black = mats.black();
  const steel = mats.steel();
  const grate = mats.grate();

  // Two deep box rails from the counterweight to the hitch, and the cross-members between them.
  for (const s of sides) {
    prism(frame, yellow, [[-5.0, 1.15], [-5.0, 1.62], [-3.2, 1.7], [-1.25, 1.7], [-0.25, 1.95], [-0.02, 1.95], [-0.02, 1.6], [-0.35, 1.5], [-0.35, 1.02], [-0.02, 0.92], [-0.02, 0.68], [-0.5, 0.68], [-1.2, 0.86], [-1.7, 1.36], [-2.85, 1.36], [-3.3, 1.15]], 0.09, "zy", s * 0.44, { bevel: 0.008 });
    box(frame, yellow, 0.16, 0.08, 0.6, s * 0.47, 1.64, -3.6);
    // Trunnion blocks the oscillating axle hangs in.
    box(frame, yellow, 0.2, 0.34, 0.24, s * 0.3, 1.5, axleZ * -1 + 0.62);
    box(frame, yellow, 0.2, 0.34, 0.24, s * 0.3, 1.5, axleZ * -1 - 0.62);
  }
  box(frame, yellow, 0.98, 0.36, 0.09, 0, 1.4, -4.9);
  // These two pass under the converter and over the drive shaft.
  box(frame, yellow, 0.88, 0.3, 0.1, 0, 1.22, -3.05);
  box(frame, yellow, 0.88, 0.2, 0.08, 0, 1.36, -0.59);
  // Hitch yoke: upper and lower plates bored for the pins.
  for (const y of [1.76, 0.8]) {
    prism(frame, yellow, [[-0.52, -0.5], [0.52, -0.5], [0.4, -0.05], [0.17, 0.16], [-0.17, 0.16], [-0.4, -0.05]], 0.11, "xz", y, { bevel: 0.012 });
    cyl(frame, steel, 0.085, 0.3, 0, y, 0, { seg: 28 });
    cyl(frame, dark, 0.125, 0.03, 0, y + (y > 1 ? 0.09 : -0.09), 0, { seg: 28 });
    for (let i = 0; i < 6; i++) cyl(frame, steel, 0.012, 0.03, Math.cos(i * 1.047) * 0.1, y + (y > 1 ? 0.11 : -0.11), Math.sin(i * 1.047) * 0.1, { seg: 6 });
  }
  for (const s of sides) {
    const p = COMPACTOR.steerRear;
    for (const dy of [-0.1, 0.1]) box(frame, yellow, 0.2, 0.045, 0.24, s * p.x, COMPACTOR.steerY + dy, p.z, { r: 0.01 });
    cyl(frame, steel, 0.042, 0.3, s * p.x, COMPACTOR.steerY, p.z, { seg: 18 });
  }

  // Counterweight and bumper, with the corner steps and the guard rack over it.
  yield;
  prism(skin, yellow, [[-1.32, -4.55], [-1.32, -5.12], [-0.98, -5.45], [0.98, -5.45], [1.32, -5.12], [1.32, -4.55]], 0.5, "xz", 1.279, { bevel: 0.035 });
  box(skin, black, 1.0, 0.14, 0.02, 0, 1.3, -5.462, { r: 0.01 });
  for (const s of sides) {
    lamp(skin, dark, lens.red, s * 0.82, 1.34, -5.46, { w: 0.2, h: 0.11, d: 0.05, yaw: Math.PI });
    box(skin, yellow, 0.07, 0.86, 0.1, s * 0.86, 1.93, -5.36);
    box(skin, yellow, 0.07, 0.07, 0.5, s * 0.86, 2.3, -5.12);
    for (const [y, z] of [[0.52, -4.72], [0.82, -4.72]] as const) box(skin, grate, 0.5, 0.05, 0.24, s * 1.5, y, z);
    for (const x of [1.27, 1.73]) bar(skin, black, v3(s * x, 1.1, -4.72), v3(s * x, 0.5, -4.72), 0.02);
    box(skin, yellow, 0.56, 0.3, 0.75, s * 1.55, 1.36, -4.62, { r: 0.03 });
    box(skin, grate, 0.54, 0.03, 0.72, s * 1.55, 1.525, -4.62, { r: 0.004 });
  }
  for (let i = 0; i < 6; i++) box(skin, yellow, 1.76, 0.045, 0.05, 0, 1.62 + i * 0.125, -5.4, { r: 0.012 });
  for (const x of [-0.45, 0, 0.45]) box(skin, yellow, 0.05, 0.8, 0.05, x, 1.93, -5.35);
  // Tow pin.
  box(skin, yellow, 0.4, 0.3, 0.24, 0, 0.98, -5.3);
  cyl(skin, steel, 0.045, 0.42, 0, 1.0, -5.34, { seg: 16 });

  // Radiator guard: a hinged black frame with a rod mesh, the cooling fan and the cores behind it.
  yield;
  const rz = -4.86;
  for (const s of sides) box(skin, black, 0.13, 1.72, 0.32, s * 0.84, 2.42, rz, { r: 0.03 });
  box(skin, black, 1.8, 0.14, 0.32, 0, 3.24, rz, { r: 0.03 });
  box(skin, black, 1.8, 0.12, 0.32, 0, 1.6, rz, { r: 0.03 });
  for (let i = 1; i < 26; i++) bar(skin, black, v3(-0.8 + (i * 1.6) / 26, 1.65, rz - 0.15), v3(-0.8 + (i * 1.6) / 26, 3.18, rz - 0.15), 0.007, 5);
  for (let i = 1; i < 12; i++) bar(skin, black, v3(-0.8, 1.62 + (i * 1.58) / 12, rz - 0.158), v3(0.8, 1.62 + (i * 1.58) / 12, rz - 0.158), 0.007, 5);
  box(skin, mats.grate(), 1.58, 1.5, 0.05, 0, 2.42, rz + 0.12, { r: 0 });
  lathe(skin, black, [[0.7, -0.05], [0.72, 0], [0.7, 0.05]], 0, 2.4, rz + 0.02, { axis: "z", seg: 40 });

  // Hood: a chamfered shell over the engine with louvred doors.
  yield;
  const hood = (z0: number, z1: number, top: number) =>
    prism(skin, yellow, [[-0.9, 1.72], [-0.9, top - 0.2], [-0.68, top], [0.68, top], [0.9, top - 0.2], [0.9, 1.72]], z1 - z0, "xy", (z0 + z1) / 2, { bevel: 0.02, holes: [[[-0.86, 1.68], [0.86, 1.68], [0.86, top - 0.22], [0.66, top - 0.04], [-0.66, top - 0.04], [-0.86, top - 0.22]]] });
  hood(-4.7, -3.52, 3.4);
  hood(-3.5, -1.36, 3.421);
  for (const s of sides) {
    louvres(skin, yellow, s, 0.915, 1.95, 3.08, -4.55, -3.75);
    louvres(skin, yellow, s, 0.915, 2.55, 3.08, -3.38, -2.75);
    door(skin, yellow, s, 0.91, 2.5, 3.12, -2.6, -2.02);
    door(skin, yellow, s, 0.91, 2.5, 3.12, -1.98, -1.42);
    // A dark band along the hood breaks up the flank.
    box(skin, black, 0.012, 0.1, 3.1, s * 0.907, 3.17, -3.0, { r: 0 });
  }
  for (const z of [-4.2, -3.05, -1.9]) bar(skin, black, v3(-0.2, 3.44, z), v3(0.2, 3.44, z), 0.013);

  // Exhaust, the engine's air intake with its precleaner, and the smaller one that feeds the cab and cooler.
  yield;
  const stack = v3(0.3, 3.4, -2.85);
  cyl(skin, black, 0.16, 0.06, stack.x, 3.44, stack.z, { seg: 28 });
  cyl(skin, black, 0.125, 0.75, stack.x, 3.82, stack.z, { seg: 28 });
  tube(skin, black, [v3(0.3, 4.15, -2.85), v3(0.3, 4.38, -2.86), v3(0.3, 4.48, -2.98), v3(0.3, 4.52, -3.1)], 0.095, { radial: 20, seg: 18 });
  const precleaner = (x: number, z: number, y: number, r: number) => {
    cyl(skin, black, r * 0.55, y - 3.38, x, (y + 3.38) / 2, z, { seg: 24 });
    lathe(skin, black, [[r * 0.6, 0], [r, 0.04], [r * 1.04, 0.1], [r * 1.04, 0.26], [r * 0.95, 0.31], [r * 0.4, 0.34], [0, 0.34]], x, y, z, { seg: 32 });
    for (let i = 0; i < 28; i++) box(skin, black, 0.012, 0.13, 0.02, x + Math.cos(i * 0.2244) * r * 1.05, y + 0.18, z + Math.sin(i * 0.2244) * r * 1.05, { ry: -i * 0.2244, r: 0 });
  };
  precleaner(-0.25, -2.15, 3.95, 0.21);
  precleaner(0, -3.95, 3.47, 0.19);

  // Decks over the rear wheels, their rails, and stairs down to the corner steps on both sides.
  yield;
  const dy = 2.42;
  for (const s of sides) {
    const x = s * 1.36;
    deck(skin, grate, 0.94, 2.55, x, dy, -2.32);
    box(skin, yellow, 0.05, 0.16, 2.6, s * 1.84, dy - 0.06, -2.32);
    for (const z of [-3.55, -2.3, -1.1]) box(skin, yellow, 0.92, 0.12, 0.07, x, dy - 0.12, z);
    rail(skin, yellow, [v3(s * 1.8, dy, -3.55), v3(s * 1.8, dy, -1.08)], { h: 1.05, posts: 1.25, r: 0.021 });
    stairs(skin, yellow, grate, yellow, v3(x + s * 0.18, 1.54, -4.72), v3(x + s * 0.18, dy, -3.62), 0.56, { left: s > 0, right: s < 0 });
    // Fender skirts follow the wheel.
    const arch: [number, number][] = [];
    for (let i = 0; i <= 14; i++) {
      const a = (28 + (i * 124) / 14) * deg;
      arch.push([-axleZ - Math.cos(a) * 1.24, axleY + Math.sin(a) * 1.24]);
    }
    prism(skin, yellow, [[-3.62, 1.64], ...arch, [-1.12, 1.64], [-1.12, dy - 0.02], [-3.62, dy - 0.02]], 0.05, "zy", s * 0.8, { bevel: 0.006 });
    bottle(skin, mats.red(), steel, s * 1.05, dy, -3.4, 0.62, 0.09);
  }

  // The pedestal under the cab holds the hydraulic tank on one side and the fuel tank on the other.
  yield;
  for (const s of sides) {
    prism(skin, yellow, [[-1.02, 1.05], [-1.02, 2.38], [0.05, 2.38], [0.05, 1.7], [-0.12, 1.3], [-0.42, 1.05]], 0.58, "zy", s * 0.84, { bevel: 0.03 });
    door(skin, yellow, s, 1.145, 1.45, 2.2, -0.9, -0.18);
    cyl(skin, black, 0.06, 0.07, s * 0.86, 2.41, -0.92, { seg: 18 });
    box(skin, black, 0.02, 0.24, 0.05, s * 1.145, 1.24, -0.6, { r: 0.006 });
    for (const y of [1.0, 0.72]) box(skin, grate, 0.36, 0.04, 0.22, s * 1.0, y, -0.66);
    for (const z of [-0.78, -0.54]) bar(skin, black, v3(s * 1.0, 1.1, z), v3(s * 1.0, 0.72, z), 0.016);
  }
  deck(skin, grate, 2.7, 0.62, 0, dy, 0.06);
  box(skin, yellow, 2.74, 0.14, 0.05, 0, dy - 0.06, 0.38);
  for (const s of sides) {
    deck(skin, grate, 0.5, 1.35, s * 1.12, dy, -0.42);
    rail(skin, yellow, [v3(s * 1.34, dy, -0.75), v3(s * 1.34, dy, 0.34)], { h: 1.05, r: 0.021 });
  }
  return { skin, frame };
}

function* cab(yellow: THREE.Material, lens: Lenses): Generator<void, { g: THREE.Group; glass: THREE.Group }> {
  const g = new THREE.Group();
  const black = mats.black();
  const dark = mats.dark();
  const [y0, y1] = [2.5, 4.1];
  const [zb, zf] = [-1.24, 0.22];
  const w = 0.82;
  box(g, yellow, 2 * w, 0.14, zf - zb, 0, y0 - 0.01, (zb + zf) / 2);
  // Four roll-over posts carry the roof; the windshield leans back from the sill.
  const front = (y: number) => zf + 0.1 - ((y - y0) / (y1 - y0)) * 0.16;
  for (const s of sides) {
    beam(g, black, v3(s * (w - 0.05), y0, front(y0)), v3(s * (w - 0.05), y1, front(y1)), 0.09, 0.11);
    beam(g, black, v3(s * (w - 0.05), y0, zb), v3(s * (w - 0.05), y1, zb), 0.13, 0.13);
    beam(g, black, v3(s * w, y0 + 0.04, -0.52), v3(s * w, y1, -0.52), 0.05, 0.07);
    beam(g, black, v3(s * w, y0 + 0.05, zb), v3(s * w, y0 + 0.05, front(y0)), 0.06, 0.1);
    beam(g, black, v3(s * w, y1 - 0.03, zb), v3(s * w, y1 - 0.03, front(y1)), 0.06, 0.09);
    // Lower door panel, handle and grab rail.
    box(g, yellow, 0.035, 0.42, 0.72, s * w, y0 + 0.27, -0.14, { r: 0.012 });
    box(g, yellow, 0.035, 0.42, 0.66, s * w, y0 + 0.27, -0.87, { r: 0.012 });
    box(g, black, 0.03, 0.05, 0.16, s * (w + 0.03), y0 + 0.6, -0.42, { r: 0.01 });
    tube(g, black, [v3(s * (w + 0.02), y0 + 0.15, -0.58), v3(s * (w + 0.1), y0 + 0.2, -0.58), v3(s * (w + 0.1), y1 - 0.3, -0.58), v3(s * (w + 0.02), y1 - 0.25, -0.58)], 0.016);
    mirror(g, black, mats.glass(), v3(s * 0.85, 3.95, 0.26), v3(s * 1.28, 3.75, 0.42), 0.5, s * 0.15);
    for (const [x, z, yaw] of [[0.72, 0.42, 0], [0.45, 0.44, 0], [0.76, -1.42, Math.PI]] as const) lamp(g, black, lens.white, s * x, 4.33, z, { w: 0.2, h: 0.15, d: 0.13, yaw, pitch: yaw ? -0.2 : 0.2 });
    yield;
  }
  beam(g, black, v3(-w, y0 + 0.05, front(y0)), v3(w, y0 + 0.05, front(y0)), 0.1, 0.1);
  beam(g, black, v3(-w, y1 - 0.03, front(y1)), v3(w, y1 - 0.03, front(y1)), 0.08, 0.08);
  beam(g, black, v3(-w, y0 + 0.62, zb), v3(w, y0 + 0.62, zb), 0.06, 0.06);
  box(g, yellow, 2 * w - 0.1, 0.6, 0.05, 0, y0 + 0.33, zb);
  // Roof, air conditioner and strobe, to the sheet's heights.
  prism(g, yellow, [[-0.94, -1.38], [-0.94, 0.3], [-0.8, 0.44], [0.8, 0.44], [0.94, 0.3], [0.94, -1.38]], 0.15, "xz", 4.209, { bevel: 0.035 });
  box(g, yellow, 0.92, 0.36, 0.72, 0, 4.47, -0.86, { r: 0.06, seg: 3 });
  for (let i = 0; i < 9; i++) box(g, black, 0.7, 0.014, 0.02, 0, 4.35 + i * 0.03, -1.225, { r: 0 });
  cyl(g, black, 0.02, 0.3, 0.7, 4.42, -1.2, { seg: 8 });
  beacon(g, black, lens.amber, 0.7, 4.57, -1.2, 1.2);
  bar(g, black, v3(-0.75, 4.28, -1.2), v3(-0.75, 5.5, -1.32), 0.006, 6);
  // Wiper.
  bar(g, black, v3(0.05, y0 + 0.12, front(y0 + 0.12) + 0.07), v3(-0.32, y0 + 0.95, front(y0 + 0.95) + 0.06), 0.009, 6);

  // Seat, consoles, sticks, monitor and pedals.
  yield;
  const seat = node(g, 0, y0 + 0.06, -0.62);
  cyl(seat, black, 0.17, 0.2, 0, 0.1, 0, { seg: 20 });
  box(seat, seatCloth, 0.52, 0.13, 0.5, 0, 0.42, 0.03, { r: 0.05, seg: 3 });
  box(seat, seatCloth, 0.5, 0.66, 0.13, 0, 0.78, -0.25, { r: 0.05, seg: 3, rx: -0.14 });
  box(seat, seatCloth, 0.28, 0.2, 0.1, 0, 1.21, -0.3, { r: 0.04, seg: 3, rx: -0.14 });
  for (const s of sides) {
    box(seat, dark, 0.13, 0.09, 0.46, s * 0.36, 0.62, 0.08, { r: 0.03 });
    cyl(seat, black, 0.016, 0.17, s * 0.36, 0.74, 0.24, { seg: 10 });
    sphere(seat, black, 0.034, s * 0.36, 0.84, 0.24);
  }
  yield* seating(seat, { cushion: 0.485, hands: [v3(0.36, 0.835, 0.17), v3(-0.36, 0.835, 0.17)], feet: [v3(0.17, 0.09, 0.62), v3(-0.17, 0.09, 0.62)] });
  yield;
  box(g, black, 0.3, 0.2, 0.03, -0.55, y0 + 0.92, 0.1, { ry: 0.5, r: 0.012 });
  box(g, screen, 0.26, 0.16, 0.01, -0.543, y0 + 0.92, 0.083, { ry: 0.5, r: 0 });
  for (const x of [-0.16, 0.16]) box(g, black, 0.09, 0.02, 0.17, x, y0 + 0.13, 0.1, { rx: -0.6 });

  // Glass.
  const glass = new THREE.Group();
  const pane = (...p: THREE.Vector3[]) => plate(glass, cabGlass, p, 0.004);
  const [lo, hi] = [y0 + 0.1, y1 - 0.07];
  pane(v3(-w + 0.08, lo, front(lo)), v3(w - 0.08, lo, front(lo)), v3(w - 0.08, hi, front(hi)), v3(-w + 0.08, hi, front(hi)));
  pane(v3(-w + 0.08, y0 + 0.66, zb), v3(w - 0.08, y0 + 0.66, zb), v3(w - 0.08, hi, zb), v3(-w + 0.08, hi, zb));
  for (const s of sides) {
    const x = s * (w - 0.01);
    pane(v3(x, y0 + 0.5, -0.48), v3(x, y0 + 0.5, front(y0 + 0.5) - 0.05), v3(x, hi, front(hi) - 0.05), v3(x, hi, -0.48));
    pane(v3(x, y0 + 0.5, zb + 0.06), v3(x, y0 + 0.5, -0.55), v3(x, hi, -0.55), v3(x, hi, zb + 0.06));
  }
  return { g, glass };
}

function frontFrame(yellow: THREE.Material, lens: Lenses) {
  const g = new THREE.Group();
  const dark = mats.dark();
  const steel = mats.steel();
  // Side plates: the hitch nose, the tower that carries the lift cylinders, and the saddle over the axle.
  for (const s of sides) {
    prism(g, yellow, [[0.62, 0.86], [0.62, 1.94], [0.98, 2.2], [1.5, 2.42], [2.2, 3.06], [2.72, 3.06], [2.86, 2.5], [2.92, 1.55], [2.78, 1.42], [1.78, 1.42], [1.62, 1.2], [1.4, 0.86]], 0.07, "zy", s * 0.33, { bevel: 0.01 });
    // Boss the blade arm turns on.
    cyl(g, yellow, 0.19, 0.12, s * 0.4, COMPACTOR.arm.y, COMPACTOR.arm.z, { axis: "x", seg: 32 });
    cyl(g, steel, 0.085, 0.5, s * 0.5, COMPACTOR.arm.y, COMPACTOR.arm.z, { axis: "x", seg: 24 });
    // Trunnion yoke for the lift cylinder.
    const t = COMPACTOR.liftTower;
    for (const x of [t.x - 0.145, t.x + 0.145]) box(g, yellow, 0.05, 0.26, 0.24, s * x, t.y, t.z, { r: 0.02 });
    box(g, yellow, 0.34, 0.1, 0.26, s * (t.x - 0.01), t.y - 0.17, t.z);
    box(g, yellow, 0.03, 0.6, 0.05, s * 0.375, 2.2, 1.9);
    // Steering cylinder ears.
    const p = COMPACTOR.steerFront;
    for (const dy of [-0.1, 0.1]) box(g, yellow, 0.3, 0.045, 0.24, s * (p.x - 0.06), COMPACTOR.steerY + dy, p.z + 0.03, { r: 0.01 });
    cyl(g, steel, 0.042, 0.3, s * p.x, COMPACTOR.steerY, p.z, { seg: 18 });
    // Work lamps on the tower.
    lamp(g, dark, lens.white, s * 0.2, 3.12, 2.72, { w: 0.24, h: 0.17, d: 0.14, pitch: 0.12 });
  }
  // Webs that close the box: nose, rear wall, tower top and sloped cover.
  prism(g, yellow, [[-0.33, 0.62], [0.33, 0.62], [0.16, 0.06], [0.1, -0.12], [-0.1, -0.12], [-0.16, 0.06]], 0.13, "xz", 1.6, { bevel: 0.012 });
  prism(g, yellow, [[-0.33, 0.62], [0.33, 0.62], [0.16, 0.06], [0.1, -0.12], [-0.1, -0.12], [-0.16, 0.06]], 0.09, "xz", 0.91, { bevel: 0.012 });
  box(g, yellow, 0.66, 0.36, 0.06, 0, 1.36, 0.64);
  plate(g, yellow, [v3(-0.36, 2.2, 0.98), v3(0.36, 2.2, 0.98), v3(0.36, 2.42, 1.5), v3(-0.36, 2.42, 1.5)], 0.02);
  plate(g, yellow, [v3(-0.36, 2.42, 1.5), v3(0.36, 2.42, 1.5), v3(0.36, 3.06, 2.2), v3(-0.36, 3.06, 2.2)], 0.02);
  box(g, yellow, 0.72, 0.03, 0.54, 0, 3.05, 2.46);
  box(g, yellow, 0.62, 1.5, 0.04, 0, 2.28, 2.84);
  box(g, dark, 0.44, 0.3, 0.02, 0, 2.72, 2.868, { r: 0.006 });
  // The front axle is bolted solid to the frame.
  for (const s of sides) box(g, yellow, 0.3, 0.16, 0.62, s * 0.3, 1.36, axleZ);
  for (const s of sides)
    for (const dir of [1, -1]) {
      strikers(g, yellow, s, axleZ, dir);
      beam(g, yellow, v3(s * 0.62, axleY + 0.1, axleZ + dir * 1.3), v3(s * 0.34, 1.42, axleZ + dir * 0.55), 0.12, 0.16);
    }
  // Hoses arch from the tower to the cylinders.
  for (const s of sides)
    for (const k of [0, 1]) tube(g, mats.hose(), [v3(s * (0.2 + k * 0.07), 3.05, 2.2), v3(s * (0.24 + k * 0.07), 3.3, 2.25), v3(s * (0.36 + k * 0.05), 3.32, 2.42), v3(s * (0.44 + k * 0.05), 3.05, 2.58)], 0.02, { seg: 20 });
  return g;
}

/** The axle housing with its differential bowl, seen between the wheels. */
function axleHousing(yellow: THREE.Material, rocking: boolean) {
  const g = new THREE.Group();
  lathe(g, yellow, [[0.2, -0.76], [0.2, -0.5], [0.24, -0.34], [0.36, -0.2], [0.4, 0], [0.36, 0.2], [0.24, 0.34], [0.2, 0.5], [0.2, 0.76]], 0, 0, 0, { axis: "x", seg: 40 });
  for (const s of sides) {
    // The spindle that reaches into the wheel and holds the ring gear still.
    cyl(g, mats.steel(), 0.26, 0.05, s * 0.76, 0, 0, { axis: "x", seg: 36 });
    cyl(g, yellow, 0.21, 0.5, s * 1.02, 0, 0, { axis: "x", seg: 32 });
    for (let i = 0; i < 14; i++) cyl(g, mats.steel(), 0.014, 0.03, s * 0.725, Math.cos(i * 0.4488) * 0.232, Math.sin(i * 0.4488) * 0.232, { axis: "x", seg: 6 });
  }
  const nose = rocking ? 1 : -1;
  cyl(g, yellow, 0.2, 0.34, 0, 0, nose * 0.46, { axis: "z", seg: 32, r2: rocking ? 0.16 : undefined });
  if (rocking) for (const z of [-0.62, 0.62]) cyl(g, mats.steel(), 0.16, 0.2, 0, 0.3, z, { axis: "z", seg: 32 });
  if (rocking) for (const z of [-0.5, 0.5]) box(g, yellow, 0.5, 0.42, 0.12, 0, 0.22, z);
  return g;
}

function blade(yellow: THREE.Material) {
  // Authored in the machine's frame with the edge on the ground, then shifted to the arm pivot.
  const g = new THREE.Group();
  const p = COMPACTOR.arm;
  const steel = tipSteel();
  const w = 4.99 / 2;
  const { edgeZ } = COMPACTOR;
  // The moldboard: a rolled plate 1.217 m high, hollow to the front so waste rolls off it.
  const face = (t: number): [z: number, y: number] => {
    const a = (-38 + t * 76) * deg;
    return [edgeZ - 0.09 - (Math.cos(a) - Math.cos(38 * deg)) * 0.98 + t * 0.13, 0.05 + t * 1.167];
  };
  const front = Array.from({ length: 13 }, (_, i) => face(i / 12));
  const back = [...front].reverse().map(([z, y]): [number, number] => [z - 0.03, y]);
  prism(g, yellow, [...front, ...back], 2 * w, "zy", 0, { bevel: 0.003 });
  // Bolt-on cutting edge, 254 by 25 mm, in three lengths, and the end bits that reach 5.193 m.
  const edge = (x: number, len: number, drop = 0) => {
    const e = box(g, steel, len - 0.01, 0.254, 0.025, x, 0.12 - drop, edgeZ - 0.035, { rx: -0.32, r: 0.004 });
    for (let i = 0; i < Math.round(len / 0.24); i++) cyl(g, mats.steel(), 0.018, 0.02, x - len / 2 + 0.12 + i * 0.24, 0.17 - drop, edgeZ - 0.045, { axis: "z", seg: 8 });
    return e;
  };
  for (const x of [-1.5, 0, 1.5]) edge(x, 1.5);
  for (const s of sides) {
    edge(s * 2.4225, 0.345, 0.012);
    prism(g, yellow, [...front, [front.at(-1)![0] - 0.36, front.at(-1)![1]], [front[0]![0] - 0.42, 0.3]], 0.035, "zy", s * (w - 0.01), { bevel: 0.006 });
  }
  // Back structure: two horizontal box ribs and uprights.
  for (const [y, z, h] of [[0.32, 4.32, 0.24], [1.06, 4.42, 0.2]] as const) box(g, yellow, 2 * w - 0.06, h, 0.26, 0, y, z, { r: 0.02 });
  for (const x of [-2.1, -1.4, -0.72, 0, 0.72, 1.4, 2.1]) prism(g, yellow, [[4.28, 0.3], [4.32, 1.12], [4.56, 1.14], [4.46, 0.68], [4.52, 0.3]], 0.03, "zy", x, { bevel: 0.004 });
  // The open screen on top lets the operator see over 1.217 m of blade and still hold back 2.236 m of waste.
  const sy = [1.23, 2.236] as const;
  const lean = (y: number) => front.at(-1)![0] - 0.02 + (y - 1.217) * 0.1;
  box(g, yellow, 4.86, 0.09, 0.06, 0, sy[1] - 0.045, lean(sy[1]), { r: 0.012 });
  for (let i = 0; i <= 40; i++) {
    const x = -2.4 + i * 0.12;
    const post = i % 8 === 0;
    beam(g, yellow, v3(x, sy[0] - 0.05, lean(sy[0])), v3(x, sy[1] - 0.04, lean(sy[1])), post ? 0.06 : 0.018, post ? 0.08 : 0.05);
  }
  for (let i = 1; i < 6; i++) bar(g, yellow, v3(-2.4, 1.23 + i * 0.165, lean(1.23 + i * 0.165) - 0.02), v3(2.4, 1.23 + i * 0.165, lean(1.23 + i * 0.165) - 0.02), 0.01, 6);
  // Two arms over the axle, box section, tied by a cross tube.
  for (const s of sides) {
    const x = s * 0.52;
    prism(g, yellow, [[1.0, 1.66], [1.04, 1.8], [1.16, 1.87], [1.34, 1.86], [2.9, 1.66], [3.4, 1.3], [4.3, 0.72], [4.36, 0.3], [4.24, 0.26], [3.2, 0.92], [2.78, 1.36], [1.3, 1.45], [1.1, 1.48]], 0.15, "zy", x, { bevel: 0.014 });
    cyl(g, yellow, 0.2, 0.19, x, p.y, p.z, { axis: "x", seg: 32 });
    cyl(g, mats.steel(), 0.06, 0.24, x, p.y, p.z, { axis: "x", seg: 6 });
    const a = COMPACTOR.liftArm;
    cyl(g, mats.steel(), 0.05, 0.3, s * a.x, a.y, a.z, { axis: "x", seg: 18 });
    for (const k of [-0.1, 0.1]) box(g, yellow, 0.035, 0.24, 0.28, s * a.x + k, a.y + 0.02, a.z, { r: 0.02 });
    // Struts out to the blade corners stop it twisting.
    beam(g, yellow, v3(s * 0.6, 0.96, 3.75), v3(s * 1.75, 0.98, 4.32), 0.12, 0.14);
  }
  bar(g, yellow, v3(-0.5, 0.86, 3.72), v3(0.5, 0.86, 3.72), 0.09, 20);
  const baked = bakeFree(g, { ...WEAR, mudTop: 1.9, mud: 1 });
  baked.position.set(0, -p.y, -p.z);
  const swing = new THREE.Group();
  swing.position.set(0, p.y, p.z);
  swing.add(baked);
  return swing;
}

/* ---------- The machine ---------- */

export interface CompactorPose {
  /** Front frame against rear, radians, positive to the left. */
  steer: number;
  /** Rear axle against its frame, radians. */
  rock: number;
  /** Blade arm, radians above the position with the edge on level ground. */
  blade: number;
  /** Turn of each wheel, radians, positive forward: rear left, rear right, front left, front right. */
  wheels: [number, number, number, number];
  /** The crank's angle within its two turns, and which way the gearbox is driving. These show only with the insides in. */
  crank: number;
  reverse: boolean;
  /** No direction clutch holds: the engine runs and drives nothing. */
  idle: boolean;
}
export interface Compactor {
  /** Stands with its hitch over the group's origin. */
  group: THREE.Group;
  lights: Lenses;
  set(pose: Partial<CompactorPose>): void;
  /** Takes the wheel covers off and turns the frames and bodywork to glass, to show what turns inside. */
  open(on: boolean): void;
}

let glassy: THREE.ShaderMaterial | undefined;
/** Bodywork as an x-ray sees it: clear face on, and bright along its edges. */
const xray = () =>
  (glassy ??= new THREE.ShaderMaterial({
    transparent: true,
    depthWrite: false,
    uniforms: { edge: { value: new THREE.Color("#ffd166") } },
    vertexShader: `varying vec3 vN; varying vec3 vE;
void main() { vec4 p = modelViewMatrix * vec4(position, 1.0); vN = normalMatrix * normal; vE = -p.xyz; gl_Position = projectionMatrix * p; }`,
    fragmentShader: `uniform vec3 edge; varying vec3 vN; varying vec3 vE;
void main() { float f = 1.0 - abs(dot(normalize(vN), normalize(vE))); gl_FragColor = vec4(edge, 0.03 + 0.6 * f * f * f);
#include <tonemapping_fragment>
#include <colorspace_fragment>
}`,
  }));

/** `insides` builds the engine, gearbox and shafts too, which show once the machine is opened. `hand` is the drums'. */
interface Make {
  colour?: string;
  insides?: boolean;
  hand?: 1 | -1;
}
export const makeCompactor = (o?: Make) => atOnce(compacting(o));
/** The same in short steps, for `slowly`. */
export function* compacting({ colour = "#e9a21b", insides = false, hand = 1 }: Make = {}): Generator<void, Compactor> {
  const yellow = paint(colour, { rough: 0.5, coat: 0.35 });
  const lights = lenses();
  const group = new THREE.Group();
  group.name = "compactor";

  const rear = yield* rearFrame(yellow, lights);
  yield;
  const house = yield* cab(yellow, lights);
  yield;
  const rearSkin = yield* bakingFree(rear.skin, WEAR);
  yield;
  const rearBones = yield* bakingFree(rear.frame, WEAR);
  yield;
  const cabin = yield* bakingFree(house.g, WEAR);
  yield;
  const panes = yield* bakingFree(house.glass);
  panes.children.forEach((p) => {
    p.castShadow = false;
    p.renderOrder = 2;
  });
  group.add(rearSkin, rearBones, cabin, panes);

  const front = new THREE.Group();
  const frontFrameParts = frontFrame(yellow, lights);
  yield;
  const frontBones = yield* bakingFree(frontFrameParts, WEAR);
  yield;
  front.add(frontBones);
  group.add(front);

  // The rear axle rocks on trunnions; its strikers and wheels go with it.
  const rocker = new THREE.Group();
  rocker.position.set(0, axleY, -axleZ);
  group.add(rocker);
  const rearAxle = axleHousing(yellow, true);
  for (const s of sides)
    for (const dir of [1, -1]) {
      strikers(rearAxle, yellow, s, 0, dir, 0);
      beam(rearAxle, yellow, v3(s * 0.66, 0.02, dir * 1.3), v3(s * 0.56, 0.02, dir * 0.12), 0.12, 0.16);
    }
  yield;
  const rearHousing = yield* bakingFree(rearAxle, { ...WEAR, mudTop: 1 });
  rocker.add(rearHousing);
  yield;
  const frontAxleParts = axleHousing(yellow, false);
  yield;
  const frontAxle = yield* bakingFree(frontAxleParts, { ...WEAR, mudTop: 1 });
  frontAxle.position.set(0, axleY, axleZ);
  front.add(frontAxle);

  yield;
  const wheelTpl = wheel(hand);
  yield;
  const coverTpl = hubCover();
  yield* gearing();
  const covers: THREE.Object3D[] = [];
  const drums: THREE.Object3D[] = [];
  const wheels = [0, 1, 2, 3].map((i) => {
    const s = sides[i % 2]!;
    const seat = new THREE.Group();
    seat.position.set(s * trackX, i < 2 ? 0 : axleY, i < 2 ? 0 : axleZ);
    (i < 2 ? rocker : front).add(seat);
    // A right-hand wheel is the same casting turned to face the other way, so it spins the other way in its own frame.
    if (s < 0) seat.rotation.y = Math.PI;
    const spin = new THREE.Group();
    const cover = coverTpl.clone();
    const drum = wheelTpl.clone();
    if (s < 0) drum.rotation.x = -LEAD;
    spin.add(drum, cover);
    covers.push(cover);
    drums.push(drum);
    const drive = finalDrive();
    seat.add(spin, drive.group);
    return {
      set(a: number) {
        spin.rotation.x = s * a;
        drive.set(s * a);
      },
    };
  });

  yield;
  const arms = blade(yellow);
  yield;
  front.add(arms);
  const lift = sides.map((s) => ({ s, ram: ram(front, 0.1379, 1.24, 0.076, yellow, 0.98) }));
  const steerRams = sides.map((s) => ({ s, ram: ram(group, 0.127, 0.92, 0.07, yellow) }));
  yield;

  const drive = insides ? yield* coupling() : undefined;
  if (drive) {
    group.add(drive.rear);
    rocker.add(drive.rearAxle);
    front.add(drive.front);
    drive.show(false);
  }

  const pose: CompactorPose = { steer: 0, rock: 0, blade: 0, wheels: [0, 0, 0, 0], crank: 0, reverse: false, idle: false };
  const a = new THREE.Vector3();
  const b = new THREE.Vector3();
  const apply = () => {
    front.rotation.y = pose.steer;
    rocker.rotation.z = pose.rock;
    arms.rotation.x = -pose.blade;
    wheels.forEach((w, i) => w.set(pose.wheels[i]!));
    drive?.set(pose);
    const { arm, liftArm, liftTower, steerFront, steerRear, steerY } = COMPACTOR;
    const [c, n] = [Math.cos(pose.blade), Math.sin(pose.blade)];
    const [ry, rz] = [liftArm.y - arm.y, liftArm.z - arm.z];
    for (const { s, ram } of lift) ram.set(a.set(s * liftTower.x, liftTower.y, liftTower.z), b.set(s * liftArm.x, arm.y + ry * c + rz * n, arm.z + rz * c - ry * n));
    const [sc, sn] = [Math.cos(pose.steer), Math.sin(pose.steer)];
    for (const { s, ram } of steerRams) ram.set(a.set(s * steerRear.x, steerY, steerRear.z), b.set(s * steerFront.x * sc + steerFront.z * sn, steerY, steerFront.z * sc - s * steerFront.x * sn));
  };
  apply();
  return {
    group,
    lights,
    set(p) {
      Object.assign(pose, p);
      apply();
    },
    open(on) {
      for (const c of covers) c.visible = !on;
      if (!drive) {
        rearSkin.visible = !on;
        return;
      }
      drive.show(on);
      panes.visible = !on;
      for (const body of [rearSkin, rearBones, cabin, frontBones, rearHousing, frontAxle, arms, ...drums])
        body.traverse((m) => {
          if (!(m instanceof THREE.Mesh)) return;
          const own = (m.userData.own ??= { material: m.material, shadow: m.castShadow }) as { material: THREE.Material; shadow: boolean };
          m.material = on ? xray() : own.material;
          m.castShadow = !on && own.shadow;
          m.renderOrder = on ? 3 : 0;
        });
    },
  };
}

/** One to see from across a landfill: a mesh for each part that moves, with nothing finer than `grain` metres. */
export function* farCompactor(grain: number): Generator<void, Compactor> {
  const c = yield* compacting();
  const moving = movers(c.group, () => c.set({ steer: 0.2, rock: 0.05, blade: 0.2, wheels: [1, 1, 1, 1] }), 0.7);
  c.set({ steer: 0, rock: 0, blade: 0, wheels: [0, 0, 0, 0] });
  yield* fusing(c.group, moving, grain);
  return c;
}

/** Stands a compactor where the engine has its machine, with every joint where the engine has it. */
export function stand(c: Compactor, m: Pick<Machine, "get">) {
  const g: Machine["get"] = (name) => m.get(name);
  c.group.matrixAutoUpdate = false;
  // The engine's x, y and z are drawn as z, x and y.
  c.group.matrix.set(g("r11"), g("r12"), g("r10"), g("y"), g("r21"), g("r22"), g("r20"), g("z"), g("r01"), g("r02"), g("r00"), g("x"), 0, 0, 0, 1);
  c.group.matrixWorldNeedsUpdate = true;
  c.set({ steer: g("steer"), rock: g("rock"), blade: -g("blade"), wheels: [g("rl"), g("rr"), g("fl"), g("fr")], crank: g("crank"), reverse: g("pass") % 2 === 1, idle: Math.abs(g("shaftTorque")) < 1 });
}

/** For src/studio.ts. `option` may hold `inside`, `open`, and `steer=`, `rock=` and `blade=` as shares of full travel. */
export function exhibit(option: string) {
  const c = makeCompactor({ insides: option.includes("inside") });
  c.open(option.includes("open"));
  const share = (name: string) => Number(new RegExp(`${name}=(-?[\\d.]+)`).exec(option)?.[1] ?? 0);
  return {
    object: c.group,
    reach: 8,
    at: (t: number) =>
      c.set({ steer: share("steer") * COMPACTOR.steerMax, rock: share("rock") * COMPACTOR.rockMax, blade: share("blade") * COMPACTOR.bladeUp, wheels: [t, t, t, t], crank: (t * 25) % (4 * Math.PI) }),
  };
}
