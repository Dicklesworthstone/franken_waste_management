/**
 * The compactor's engine, sawn open down the middle: an 18.1-litre in-line six with the published 145 mm bore and 183 mm
 * stroke, one camshaft in the head, four valves and a unit injector to each cylinder, worked by roller rockers.
 *
 * Everything that moves is placed from the crank's angle. Pistons follow the crank and rod. The cam is driven at half
 * speed by a train of gears that mesh, and each lobe is the exact shape that rolls its follower through the valve lift, so
 * the parts stay in touch all the way round. Rod length, valve lift and timing are typical for an engine this size.
 *
 * The crank lies on z. The fan end is at -z and the flywheel at +z; y is up; the side towards +x has been sawn away.
 */
import * as THREE from "three";
import { PRESSURE_20, spur, type GearSpec } from "./gears";
import { atOnce } from "./slowly";
import { Solid, arc, at, block, circle, coil, copies, pipe, ring, rod, sawn, slab, turned, wall, type XY } from "./solid";

const TAU = Math.PI * 2;
export const BORE = 0.145;
export const STROKE = 0.183;
const THROW = STROKE / 2;
const CON_ROD = 0.27;
/** Wrist pin to crown, and the top of the block above the crank. */
const CROWN = 0.085;
const DECK = THROW + CON_ROD + CROWN + 0.001;
const HEAD = DECK + 0.115;
const PITCH = 0.184;
/** Where each cylinder stands, from the first. */
export const cylinder = (i: number) => i * PITCH;
/** The crank angle at which each cylinder fires: 1-5-3-6-2-4, evenly over two turns. */
export const FIRES = [0, 4, 2, 5, 1, 3].map((k) => (k * TAU) / 3);
/**
 * When each follower starts to rise, in degrees of crank past top dead centre on the firing stroke, and for how long it
 * rises, stays up and falls. The injector is pushed down quickly and let up slowly, which its roller can follow.
 */
const EVENTS = {
  exhaust: { from: 125, up: 120, hold: 7, down: 120, lift: 0.0135 },
  injector: { from: -60, up: 90, hold: 30, down: 220, lift: 0.013 },
  intake: { from: 350, up: 112, hold: 6, down: 112, lift: 0.0135 },
} as const;
export type Event = keyof typeof EVENTS;
const KINDS: Event[] = ["exhaust", "injector", "intake"];
/** Along the crank from the cylinder's middle. */
const PLACE: Record<Event, number> = { exhaust: -0.039, injector: 0, intake: 0.039 };

/** How far open, 0 to 1, at a crank angle past top dead centre on the firing stroke. */
export function open(kind: Event, crank: number): number {
  const { from, up, hold, down } = EVENTS[kind];
  const past = ((((crank * 360) / TAU - from) % 720) + 720) % 720;
  // A polynomial cam: it starts, stops and turns round without a jerk.
  const ease = (t: number) => (t >= 1 ? 1 : t * t * t * (t * (t * 6 - 15) + 10));
  return past < up + hold ? ease(past / up) : 1 - ease((past - up - hold) / down);
}

/** The rocker: its pivot, the pad over the valves on one side, and the roller on the other. */
const PIVOT: XY = [0.078, HEAD + 0.11];
const PAD: XY = [-0.078, -0.017];
const ROLLER: XY = [0.074, 0];
const ROLLER_R = 0.0165;
const CAM_BASE = 0.034;
const CAM: XY = [PIVOT[0] + ROLLER[0], PIVOT[1] - ROLLER_R - CAM_BASE];
const turnedBy = ([x, y]: XY, a: number): XY => [x * Math.cos(a) - y * Math.sin(a), x * Math.sin(a) + y * Math.cos(a)];
const FULL = Object.fromEntries(KINDS.map((k) => [k, Math.asin(EVENTS[k].lift / 0.078)])) as Record<Event, number>;
/** How far the rocker has turned, and how far that has pushed the pad down. */
const rock = (kind: Event, crank: number) => FULL[kind] * open(kind, crank);
const pushed = (angle: number) => PAD[1] - turnedBy(PAD, angle)[1];

/** The lobe for one follower, on a cam at rest. The cam turns backwards at half the crank's speed. */
export function lobe(kind: Event, n = 180): XY[] {
  const centre = (crank: number): XY => {
    const [x, y] = turnedBy(ROLLER, rock(kind, crank));
    return turnedBy([PIVOT[0] + x - CAM[0], PIVOT[1] + y - CAM[1]], crank / 2);
  };
  return Array.from({ length: n }, (_, i): XY => {
    const crank = (i / n) * 2 * TAU;
    const [p, a, b] = [centre(crank), centre(crank - 1e-3), centre(crank + 1e-3)];
    const d = Math.hypot(b[0] - a[0], b[1] - a[1]);
    // The roller's centre runs anticlockwise round the cam, so the cam lies to its left.
    return [p[0] - ((b[1] - a[1]) / d) * ROLLER_R, p[1] + ((b[0] - a[0]) / d) * ROLLER_R];
  });
}

/* ---------- Timing gears: crank, two idlers, cam ---------- */
const M = 0.0035;
export const TIMING = { crank: 40, first: 64, second: 60, cam: 80 } as const;
const gear = (teeth: number): GearSpec => ({ teeth, module: M, pressure: PRESSURE_20, backlash: 0.00012 });
const gap = (a: number, b: number) => ((a + b) * M) / 2;
/** Where two circles round `a` and `b` cross, on the left of the way from `a` to `b`. */
export function meet(a: XY, ra: number, b: XY, rb: number): XY {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const d = Math.hypot(dx, dy);
  const along = (ra * ra - rb * rb + d * d) / (2 * d);
  const off = Math.sqrt(ra * ra - along * along);
  if (!(off >= 0)) throw Error(`gears ${ra.toFixed(3)} and ${rb.toFixed(3)} m apart cannot span ${d.toFixed(3)} m`);
  return [a[0] + (dx * along - dy * off) / d, a[1] + (dy * along + dx * off) / d];
}
const toCam = Math.atan2(CAM[1], CAM[0]);
const FIRST: XY = [gap(40, 64) * Math.cos(toCam), gap(40, 64) * Math.sin(toCam)];
const SECOND = meet(FIRST, gap(64, 60), CAM, gap(60, 80));
/** The turn of a gear of `n2` teeth that meshes with one of `n1` turned by `a`, standing in the direction `way` from it. */
export const mesh = (a: number, n1: number, n2: number, way: number) => way + Math.PI + Math.PI / n2 - ((a - way) * n1) / n2;
const way = (a: XY, b: XY) => Math.atan2(b[1] - a[1], b[0] - a[0]);
const train = (crank: number) => {
  const first = mesh(crank, TIMING.crank, TIMING.first, way([0, 0], FIRST));
  const second = mesh(first, TIMING.first, TIMING.second, way(FIRST, SECOND));
  return { first, second, cam: mesh(second, TIMING.second, TIMING.cam, way(SECOND, CAM)) };
};

export interface Six {
  group: THREE.Group;
  /** Places every part for an angle of the crank within its two turns, radians. */
  set(crank: number): void;
}

/** `flywheel` is where the flywheel's far face ends, along z from the first cylinder. */
export const FLYWHEEL = cylinder(5) + 0.215;
const FAN_END = -0.21;

export const makeSix = () => atOnce(assembling());
/** The same in short steps, for `slowly`. */
export function* assembling(): Generator<void, Six> {
  const group = new THREE.Group();

  /* Crankshaft, with its counterweights, damper, timing gear and flywheel. */
  const shaft = new Solid();
  const web: XY[] = [...arc(0.064, -0.35, Math.PI + 0.35, 18, 0, THROW), ...arc(0.128, Math.PI + 0.55, TAU - 0.55, 18)];
  for (const [i, fires] of FIRES.entries()) {
    shaft.frame.copy(at(0, 0, cylinder(i), 0, 0, -fires));
    shaft.add(rod(-0.033, 0.033, 0.049), "ground", at(0, THROW));
    for (const s of [-1, 1]) shaft.add(slab(web, s * 0.0465 - 0.0125, s * 0.0465 + 0.0125, [], 0.002), "steel");
    if (i % 2) yield;
  }
  shaft.frame.identity();
  for (let i = 0; i < 7; i++) shaft.add(rod(-0.032, 0.032, 0.06), "ground", at(0, 0, cylinder(i) - PITCH / 2));
  shaft.add(rod(FAN_END - 0.09, -PITCH / 2, 0.038), "ground");
  yield;
  shaft.add(spur(gear(TIMING.crank), 0.03, { bore: 0.037 }), "steel", at(0, 0, FAN_END + 0.075));
  yield;
  shaft.add(turned([[0.037, -0.03], [0.142, -0.03], [0.15, -0.022], [0.15, 0.022], [0.142, 0.03], [0.1, 0.03], [0.09, 0.012], [0.037, 0.012]], 56), "black", at(0, 0, FAN_END - 0.03));
  shaft.add(turned([[0, FLYWHEEL - 0.12], [0.075, FLYWHEEL - 0.12], [0.075, FLYWHEEL - 0.05], [0.232, FLYWHEEL - 0.05], [0.232, FLYWHEEL], [0, FLYWHEEL]], 72), "iron");
  yield;
  shaft.add(spur({ teeth: 118, module: 0.00425, pressure: PRESSURE_20 }, 0.022, { bore: 0.231 }), "steel", at(0, 0, FLYWHEEL - 0.03));
  yield;
  for (let i = 0; i < 10; i++) shaft.add(rod(0, 0.012, 0.011, 6, 0.001), "dark", at(0.052 * Math.cos((i * TAU) / 10), 0.052 * Math.sin((i * TAU) / 10), FLYWHEEL));
  const crank = shaft.mesh(group);

  /* Pistons and rods. */
  const R = BORE / 2 - 0.0004;
  const grooves: XY[] = [[0.071, 0.005], [0.056, 0.004], [0.042, 0.005]].flatMap(([h, w]): XY[] => [[R, h!], [R - 0.006, h!], [R - 0.006, h! - w!], [R, h! - w!]]);
  const crown: XY[] = [[0, CROWN - 0.014], [0.02, CROWN - 0.017], [0.038, CROWN - 0.02], [0.05, CROWN - 0.012], [0.053, CROWN], [R - 0.0015, CROWN], [R, CROWN - 0.0015], ...grooves, [R, -0.052], [R - 0.009, -0.052], [R - 0.009, 0.028], [0, 0.034]];
  const lay = at(0, 0, 0, -Math.PI / 2);
  yield;
  const piston = new Solid().add(turned(crown, 48), "alloy", lay);
  for (const [h, w] of [[0.071, 0.005], [0.056, 0.004], [0.042, 0.005]] as const) piston.add(ring(h - w + 0.0004, h - 0.0004, R - 0.005, R + 0.0005, 48), "ground", lay);
  piston.add(rod(-0.058, 0.058, 0.029), "ground");
  for (const s of [-1, 1]) piston.add(ring(s * 0.04 - 0.012, s * 0.04 + 0.012, 0.029, 0.043, 28), "alloy");
  const pistons = copies(piston.build(), 6, group);
  yield;
  const con = new Solid();
  con.add(ring(-0.031, 0.031, 0.0505, 0.069, 40), "steel").add(ring(-0.0312, 0.0312, 0.049, 0.0505, 40), "bronze").add(ring(-0.024, 0.024, 0.0315, 0.044, 32), "steel", at(0, CON_ROD));
  con.add(ring(-0.0243, 0.0243, 0.029, 0.0315, 32), "bronze", at(0, CON_ROD));
  con.add(slab([[-0.036, 0.05], [0.036, 0.05], [0.022, CON_ROD - 0.034], [-0.022, CON_ROD - 0.034]], -0.006, 0.006), "steel");
  for (const s of [-1, 1] as const) {
    con.add(slab([[s * 0.044, 0.05], [s * 0.033, 0.058], [s * 0.019, CON_ROD - 0.034], [s * 0.027, CON_ROD - 0.034]], -0.017, 0.017), "steel");
    con.add(block(0.022, 0.05, 0.05), "steel", at(s * 0.07, 0));
    for (const z of [-0.014, 0.014]) con.add(rod(-0.036, 0.036, 0.0065, 8), "dark", at(s * 0.071, 0, z, Math.PI / 2));
  }
  const rods = copies(con.build(), 6, group);

  /* Valves, springs, bridges, rockers and the injectors' plungers. */
  const FACE = DECK + 0.001;
  const STEM = HEAD + 0.074 - FACE;
  yield;
  const valve = new Solid();
  valve.add(turned([[0, 0], [0.0235, 0], [0.0245, 0.003], [0.021, 0.0065], [0.0085, 0.018], [0.0047, 0.034], [0.0047, STEM], [0, STEM]], 26), "ground", lay);
  valve.add(turned([[0.0047, STEM - 0.013], [0.0185, STEM - 0.013], [0.0185, STEM - 0.009], [0.0047, STEM - 0.004]], 22), "steel", lay);
  const valves = copies(valve.build(), 24, group);
  const SEAT = HEAD + 0.004;
  const COIL = FACE + STEM - 0.013 - SEAT;
  const springs = copies(new Solid().add(coil(0.0155, 0.0021, COIL, 6.5), "spring").build(), 24, group);
  const bridge = new Solid().add(block(0.094, 0.011, 0.017), "steel", at(0, 0.0055)).add(rod(-0.004, 0.004, 0.009, 18), "ground", at(0, 0.013, 0, Math.PI / 2));
  const bridges = copies(bridge.build(), 12, group);
  const plunger = new Solid().add(rod(0, 0.02, 0.011, 20), "ground", at(0, 0, 0, -Math.PI / 2)).add(ring(-0.016, -0.004, 0.006, 0.019, 24), "steel", lay);
  const plungers = copies(plunger.build(), 6, group);
  yield;
  const arm = new Solid();
  const beam: XY[] = [[-0.088, -0.002], [-0.088, -0.014], [-0.066, -0.012], [-0.02, -0.022], [0.02, -0.022], [0.06, -0.011], [0.079, -0.007], [0.079, 0.008], [0.03, 0.026], [-0.02, 0.026], [-0.07, 0.01]];
  arm.add(slab(beam, -0.0085, 0.0085, [circle(0.0145, 24)], 0.001), "steel").add(ring(-0.0135, 0.0135, 0.0145, 0.0225, 28), "steel");
  arm.add(ring(-0.0075, 0.0075, 0.006, ROLLER_R, 28), "ground", at(ROLLER[0], ROLLER[1], 0)).add(rod(-0.012, 0.012, 0.006, 14), "dark", at(ROLLER[0], ROLLER[1]));
  arm.add(rod(-0.0032, 0.004, 0.0075, 16), "ground", at(PAD[0], PAD[1] + 0.0035, 0, Math.PI / 2));
  const arms = copies(arm.build(), 18, group);

  /* The cam and its gears. */
  const start = train(0);
  yield;
  const camshaft = new Solid();
  const camZ = [FAN_END + 0.06, cylinder(5) + 0.09] as const;
  camshaft.add(rod(...camZ, 0.0235, 28), "ground");
  for (let i = 0; i < 6; i++) {
    for (const kind of KINDS) camshaft.add(slab(lobe(kind), -0.0095, 0.0095), "ground", at(0, 0, cylinder(i) + PLACE[kind], 0, 0, FIRES[i]! / 2));
    if (i % 2) yield;
  }
  for (let i = 0; i < 7; i++) camshaft.add(rod(-0.014, 0.014, 0.037), "ground", at(0, 0, cylinder(i) - PITCH / 2));
  yield;
  camshaft.add(spur(gear(TIMING.cam), 0.028, { bore: 0.022, holes: { n: 6, r: 0.026, on: 0.08 } }), "steel", at(0, 0, FAN_END + 0.075, 0, 0, start.cam));
  yield;
  const cam = camshaft.mesh(group);
  cam.position.set(CAM[0], CAM[1], 0);
  const idler = (teeth: number, [x, y]: XY) => {
    const m = new Solid()
      .add(spur(gear(teeth), 0.028, { bore: 0.03, holes: { n: 5, r: 0.018, on: 0.066 } }), "steel", at(0, 0, FAN_END + 0.075))
      .add(ring(FAN_END + 0.05, FAN_END + 0.1, 0.02, 0.036, 28), "bronze")
      .add(rod(FAN_END + 0.045, -PITCH / 2, 0.0205, 24), "ground")
      .mesh(group);
    m.position.set(x, y, 0);
    return m;
  };
  yield;
  const first = idler(TIMING.first, FIRST);
  yield;
  const second = idler(TIMING.second, SECOND);

  /* The block, head and sump: the half away from the viewer, sawn faces red. */
  const [Z0, Z1] = [-PITCH / 2 - 0.02, cylinder(5) + PITCH / 2 + 0.03];
  yield;
  const cast = new Solid();
  const skin: XY[] = [[-0.133, DECK], [-0.133, 0.2], [-0.215, 0.08], [-0.215, -0.09]];
  cast.add(slab(wall(skin, 0.014), Z0, Z1), "casting");
  for (let i = 0; i < 7; i++) {
    const z = cylinder(i) - PITCH / 2;
    const [a, b] = [z - 0.013, z + 0.013];
    cast.add(slab([[0, 0.17], ...arc(0.0625, Math.PI / 2, Math.PI * 1.5, 18), [0, -0.1], [-0.1, -0.1], [-0.115, -0.03], [-0.203, -0.07], [-0.203, 0.075], [-0.122, 0.2], [-0.122, DECK], [0, DECK]], a, b), "casting");
    cast.add(block(0.0015, 0.108, 0.026), "cut", at(0.0005, 0.117, z)).add(block(0.0015, DECK - 0.172, 0.026), "cut", at(0.0005, (DECK + 0.172) / 2, z)).add(block(0.0015, 0.036, 0.026), "cut", at(0.0005, -0.082, z));
    cast.add(ring(-0.02, 0.02, 0.0602, 0.0626, 24, Math.PI / 2, Math.PI), "bronze", at(0, 0, z));
  }
  yield;
  // Wet liners, with a wide window sawn in each so that the piston and its rings show.
  const liner: XY[] = [[BORE / 2, 0.15], [0.0815, 0.15], [0.0815, DECK - 0.012], [0.0875, DECK - 0.012], [0.0875, DECK], [BORE / 2, DECK], [BORE / 2, 0.15]];
  for (let i = 0; i < 6; i++) {
    const place = at(0, 0, cylinder(i), -Math.PI / 2);
    cast.add(turned(liner, 60, 1.25, TAU - 2.5), "steel", place).add(sawn(liner, 1.25, TAU - 2.5), "cut", place);
  }
  yield;
  const deck: [number, number][] = [[0, Z0], [0, Z1], [-0.133, Z1], [-0.133, Z0]];
  const bores = Array.from({ length: 6 }, (_, i) => circle(0.088, 40, 0, cylinder(i)));
  const top = new THREE.Shape(deck.map(([x, z]) => new THREE.Vector2(x, z)));
  // Half circles bite into the sawn edge of the deck.
  top.setFromPoints([
    ...deck.slice(1).map(([x, z]) => new THREE.Vector2(x, z)),
    ...bores.flatMap((_, i) => arc(0.088, -Math.PI / 2, -Math.PI * 1.5, 20, 0, cylinder(i)).map(([x, z]) => new THREE.Vector2(x, z))),
  ]);
  cast.add(new THREE.ExtrudeGeometry(top, { depth: 0.02, bevelEnabled: false }), "casting", at(0, DECK, 0, Math.PI / 2));

  const cavity: XY[] = [[-0.004, DECK + 0.034], [-0.075, DECK + 0.05], [-0.123, DECK + 0.05], [-0.123, DECK + 0.085], [-0.004, DECK + 0.085]];
  cast.add(slab([[0, DECK + 0.002], [0, HEAD], [-0.138, HEAD], [-0.138, DECK + 0.002]], Z0, Z1, [cavity]), "casting");
  cast.add(slab([[0.0008, DECK + 0.002], [0.0008, DECK + 0.034], [-0.0008, DECK + 0.034], [-0.0008, DECK + 0.002]], Z0, Z1), "cut");
  cast.add(slab([[0.0008, DECK + 0.085], [0.0008, HEAD], [-0.0008, HEAD], [-0.0008, DECK + 0.085]], Z0, Z1), "cut");
  const cover: XY[] = [[0.02, HEAD + 0.178], [-0.1, HEAD + 0.17], [-0.128, HEAD + 0.13], [-0.13, HEAD]];
  cast.add(slab(wall(cover, 0.006), Z0, Z1), "black");
  const sump: XY[] = [[-0.206, -0.09], [-0.2, -0.24], [-0.17, -0.285], [0, -0.29]];
  cast.add(slab(wall(sump, 0.007), Z0, Z1), "black");
  for (const z of [Z0, Z1 - 0.008]) cast.add(slab([[0, -0.09], [-0.206, -0.09], ...sump.slice(1)], z, z + 0.008), "black");
  // Rocker shaft and its stands, valve guides, and the injectors down the middle of each cylinder.
  cast.add(rod(Z0 + 0.02, Z1 - 0.02, 0.0143, 24), "ground", at(PIVOT[0], PIVOT[1]));
  for (let i = 0; i < 7; i++) {
    const z = cylinder(i) - PITCH / 2;
    cast.add(slab([[PIVOT[0] - 0.024, HEAD], [PIVOT[0] + 0.02, HEAD], [PIVOT[0] + 0.02, PIVOT[1] + 0.02], [PIVOT[0] - 0.02, PIVOT[1] + 0.02]], z - 0.011, z + 0.011, [circle(0.0145, 20, PIVOT[0], PIVOT[1])]), "alloy");
    cast.add(ring(-0.012, 0.012, 0.0372, 0.047, 30, Math.PI, Math.PI), "alloy", at(CAM[0], CAM[1], z));
  }
  for (let i = 0; i < 6; i++) {
    cast.add(turned([[0, DECK - 0.002], [0.0045, DECK - 0.002], [0.0055, DECK + 0.012], [0.014, DECK + 0.02], [0.017, HEAD], [0.019, HEAD + 0.03], [0.012, HEAD + 0.045], [0, HEAD + 0.045]], 24), "bronze", at(0, 0, cylinder(i), -Math.PI / 2));
    for (const kind of ["exhaust", "intake"] as const) cast.add(ring(DECK + 0.05, SEAT, 0.0049, 0.0085, 16), "bronze", at(-0.037, 0, cylinder(i) + PLACE[kind], -Math.PI / 2));
  }

  /* The side away from the viewer: manifolds, turbocharger, filters and starter, whole. */
  yield;
  const side = new Solid();
  for (let i = 0; i < 6; i++) {
    side.add(pipe([[-0.13, DECK + 0.07, cylinder(i)], [-0.2, DECK + 0.075, cylinder(i)], [-0.235, DECK + 0.1, cylinder(i) + (0.46 - cylinder(i)) * 0.15]], 0.029), "hot");
    side.add(block(0.014, 0.085, 0.085), "hot", at(-0.145, DECK + 0.07, cylinder(i)));
  }
  side.add(pipe([[-0.24, DECK + 0.1, 0], [-0.24, DECK + 0.1, 0.46], [-0.24, DECK + 0.1, cylinder(5)]], 0.04), "hot");
  const snail = (z: number, r: number, thick: number, metal: "hot" | "alloy") => {
    for (let k = 0; k < 22; k++) {
      const [a, b] = [(k / 22) * 5.7, ((k + 1.2) / 22) * 5.7];
      const w = thick * (0.45 + (0.55 * k) / 22);
      const p = (t: number): [number, number, number] => [-0.27 + r * Math.cos(t), DECK + 0.24 + r * Math.sin(t), z];
      side.add(pipe([p(a), p((a + b) / 2), p(b)], w, 3, 12), metal);
    }
    side.add(ring(z - thick, z + thick, 0.03, r, 36), metal, at(-0.27, DECK + 0.24, 0));
  };
  yield;
  snail(0.53, 0.09, 0.05, "hot");
  snail(0.33, 0.1, 0.05, "alloy");
  yield;
  side.add(rod(0.36, 0.5, 0.045), "iron", at(-0.27, DECK + 0.24, 0)).add(ring(0.24, 0.3, 0.055, 0.063, 32), "alloy", at(-0.27, DECK + 0.24, 0)).add(pipe([[-0.25, DECK + 0.1, 0.5], [-0.27, DECK + 0.15, 0.52]], 0.045), "hot");
  for (const z of [0.08, 0.22, 0.36]) side.add(turned([[0, -0.15], [0.052, -0.15], [0.056, -0.13], [0.056, 0.09], [0.05, 0.11], [0, 0.11]], 28), "alloy", at(-0.29, 0.06, z, -Math.PI / 2));
  side.add(block(0.09, 0.06, 0.44), "casting", at(-0.255, 0.2, 0.22));
  side.add(rod(cylinder(5) - 0.12, cylinder(5) + 0.15, 0.06), "black", at(-0.3, 0.02, 0)).add(rod(cylinder(5) - 0.02, cylinder(5) + 0.13, 0.03), "steel", at(-0.3, 0.1, 0));
  // The case round the timing gears, sawn off flush with their front.
  const caseLine: XY[] = [[0.05, HEAD + 0.12], [-0.12, HEAD + 0.1], [-0.17, 0.3], [-0.19, 0.02], [-0.16, -0.12]];
  side.add(slab(wall(caseLine, 0.012), FAN_END + 0.03, Z0), "alloy");
  side.add(slab([[0.06, HEAD + 0.12], [-0.12, HEAD + 0.1], [-0.17, 0.3], [-0.19, 0.02], [-0.16, -0.12], [0.04, -0.12], [0.1, 0.12], [0.24, 0.3], [0.31, CAM[1] - 0.05], [0.28, CAM[1] + 0.12]], Z0 - 0.012, Z0, [circle(0.05, 24)]), "alloy");
  const fixed = [cast.mesh(group), side.mesh(group)];
  for (const m of fixed) m.receiveShadow = true;

  const m4 = new THREE.Matrix4();
  const set = (angle: number) => {
    crank.rotation.z = angle;
    const t = train(angle);
    cam.rotation.z = t.cam - start.cam;
    first.rotation.z = t.first;
    second.rotation.z = t.second;
    for (let i = 0; i < 6; i++) {
      const z = cylinder(i);
      const past = angle - FIRES[i]!;
      const [px, py] = [-THROW * Math.sin(past), THROW * Math.cos(past)];
      const high = py + Math.sqrt(CON_ROD * CON_ROD - px * px);
      pistons.setMatrixAt(i, m4.makeTranslation(0, high, z));
      rods.setMatrixAt(i, m4.makeRotationZ(Math.asin(px / CON_ROD)).setPosition(px, py, z));
      KINDS.forEach((kind, k) => {
        const lean = rock(kind, past);
        const down = pushed(lean);
        const along = z + PLACE[kind];
        arms.setMatrixAt(i * 3 + k, m4.makeRotationZ(lean).setPosition(PIVOT[0], PIVOT[1], along));
        if (kind === "injector") {
          plungers.setMatrixAt(i, m4.makeTranslation(0, PIVOT[1] + PAD[1] - 0.02 - down, along));
          return;
        }
        const j = i * 2 + (kind === "intake" ? 1 : 0);
        bridges.setMatrixAt(j, m4.makeTranslation(0, FACE + STEM - down, along));
        for (const [e, x] of [-0.037, 0.037].entries()) {
          valves.setMatrixAt(j * 2 + e, m4.makeTranslation(x, FACE - down, along));
          springs.setMatrixAt(j * 2 + e, m4.makeScale(1, (COIL - down) / COIL, 1).setPosition(x, SEAT, along));
        }
      });
    }
    for (const m of [pistons, rods, valves, springs, bridges, plungers, arms]) m.instanceMatrix.needsUpdate = true;
  };
  set(0);
  return { group, set };
}

/** For the tests: where the rocker's roller and the lobe meet, and the pieces that must agree. */
export const GEOMETRY = { THROW, CON_ROD, DECK, CROWN, CAM, PIVOT, ROLLER, ROLLER_R, CAM_BASE, rock, pushed, train, FIRST, SECOND, M, KINDS } as const;

export function exhibit(option: string) {
  const six = makeSix();
  six.group.position.set(0, 0.35, -0.5);
  const from = Number(/crank=(-?[\d.]+)/.exec(option)?.[1] ?? 0);
  return { object: six.group, reach: 1.6, at: (t: number) => six.set(from + t) };
}
