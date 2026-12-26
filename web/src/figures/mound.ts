/**
 * A block cut from the middle of a landfill, at true scale: the working deck, the benched side, the road round the
 * foot, and one layer for each year's waste, as thick as the engine says that waste is by now. The fill and gas twins
 * both stand on it. The shape comes from the filed footprint and the permitted volume (models/landfill-ground.ts), so
 * the deck stands where that volume of waste would put it.
 */
import * as THREE from "three";
import { physics, type Burning, type Physics } from "../client/physics";
import type { Compactor } from "../models/compactor";
import { rows, settle } from "../models/crawl";
import { blowing, FLARE, flaring, makeBlowerSkid, makeFlare, makeWellhead, pipe, plantMats, SKID, type BlowerSkid, type Flare } from "../models/gasplant";
import { fusing, movers } from "../models/fuse";
import { clamp01, Noise3, rng, smoothstep } from "../models/kit";
import { blocking, designing, FACE, makeBlock, onSurface, outline, OUTSIDE, pipes, shapeOf, TEXELS, YARD, type Block, type PipeRun, type Shape } from "../models/landfill-ground";
import { GOLDEN, type Weather } from "../models/light";
import { makeEdge, STEP, type Edge, type Lift } from "../models/liner";
import { compiled } from "../models/shaders";
import { atOnce, slowly } from "../models/slowly";
import { makeForest, prepareTrees, type Forest, type Placement } from "../models/trees";
import { type Kind, kinds, pick } from "../models/woods";
import { rigging } from "../models/truck";
import { litterShaping, makeLitter, prepareWaste, wasteMaterial, type Litter } from "../models/waste";
import { makeYard, PULL, tankerWay, yarding } from "../models/yard";
import { clamp, mix, quiet, reduced } from "./lib";
import { stage, type Options, type Stage, type View } from "./stage";

export interface Packing {
  density: number;
  soil: number;
  strain: number;
}
/** The middle case in twin.rs, which the filed years are always read at. */
export const MIDDLE: Packing = { density: 0.8, soil: 12, strain: 15 };
/** Flare flow in cubic metres per second, approaching what the wells send. */
export function flareFlow(flow: number, target: number, dt: number): number {
  const gap = target - flow;
  // At the end of the transition, run the burner at the actual set point.
  return Math.abs(gap) > 0.002 ? flow + gap * (1 - Math.exp(-dt / 1.2)) : target;
}
export interface Fill {
  start: number;
  known: number;
  permit_m3: number;
  tons: number[];
  volume: number[];
  settled: number[];
  closes: number | null;
  filed_closes: number | null;
  takes: number;
  filed_takes: number;
  worth: number;
  gas?: { made: number[]; decades: number[][]; at_filing: number; collected: number; with_better: number; next_30: number };
}
/** The volume each year's waste takes up at a moment, counted in years from the first of January of the first. */
export function layers(f: Fill, plan: Packing, t: number) {
  return f.tons.map((tons, n) => {
    const placed = clamp(t - n, 0, 1);
    if (!placed) return 0;
    const p = n < f.known ? MIDDLE : plan;
    const age = Math.max(0, t - n - 1);
    const i = Math.min(f.settled.length - 1, Math.floor(age));
    const s = mix(f.settled[i]!, f.settled[Math.min(f.settled.length - 1, i + 1)]!, age - Math.floor(age));
    return ((tons * placed) / p.density) * (1 + p.soil / 100 - (plan.strain / 100) * s);
  });
}
let model: Shape | undefined;
/** How high the deck of a landfill stands once a share of its volume is full, in metres from the ground: a middling site's, or any shape's. */
export const heightOf = (share: number, shape = (model ??= shapeOf({ area: 400_000, volume: 12e6 }))) => shape.levelAt(share);

/** Sets the color of a year's layer, as displayed, and gives how hard it is working, 0 to 1, where that is drawn. */
export type Paint = (n: number, into: THREE.Color) => number | void;
/** What the camera can stand beside. */
export type Stop = "flare" | "blower";
/** A year at the bottom as it lies over the drain: metres thick when it was full, and now. */
export interface Sunk {
  year: number;
  was: number;
  now: number;
}
/** What lies loose on the working face, as tipped. */
const FACE_LITTER = { count: 240, seed: 12, grain: 0.06, kinds: { scrap: 6, bottle: 0, can: 0, bag: 26, box: 14, card: 16, torn: 16, film: 8, pallet: 2.5, cushion: 3, timber: 6, tyre: 2 } };

export interface Mound {
  st: Stage;
  /** Builds the landfill of a site: square metres, cubic metres, and how many gas wells it filed. */
  site(area: number, volume: number, where: { state: string; at: [lon: number, lat: number] }, wells?: number | null): void;
  /** Works out a landfill's shape and builds its ground ahead of `site()`, which then finds them made: a step at a time,
   *  as the shape alone took a phone 150 to 250 ms. */
  prepare(area: number, volume: number): Promise<void>;
  /** Draws the waste at a moment. `paint` colors each year's layer. */
  show(f: Fill, plan: Packing, t: number, paint: Paint): number;
  /** Tonnes of methane made this year, the share the wells catch, and the most it ever makes. */
  gas(made: number, share: number, most: number): void;
  /** Goes down to the gas plant, where the flare and the blower stand open, or with no stop back up. Gives where to look from. */
  plant(stop: Stop | undefined, wide: boolean, aspect: number): Partial<View>;
  /** Goes down to the foot of the cut, where the liner is drawn out in steps under the first years' waste, or back up. Gives where to look from. */
  edge(on: boolean, wide: boolean, aspect: number): Partial<View>;
  /** Settles once there is something there to go down to. */
  dug(): Promise<void>;
  /** The first year to lie there. Nothing until that year is full. */
  readonly sunk: Sunk | undefined;
  /** The flare as it burns now, once the combustion model has it. */
  readonly burning: Burning | undefined;
  /** A rounded temperature or power reading can repeat before the flow has settled. */
  readonly flareSettled: boolean;
  /** Where labels go, in the scene: on the deck, on the finished design, at the first loads, over the flare, at its flame and at the blower; and at the foot of the cut, on the first year, the liner and the drain. */
  spots: Record<"deck" | "design" | "first" | "flare" | "flame" | "blower" | "year" | "liner" | "drain", THREE.Vector3>;
  /** Metres of waste under the deck's label. */
  readonly deep: number;
}

/** The blower's motor at full load on 60 Hz, and how many times slower the page turns it so that it can be seen turning. */
export const [RPM, SLOWED] = [3550, 100];
/** Scene units across the block. The cameras, and those of the share cards, are set for this. */
const ACROSS = 90;
/** Where the gas plant stands, in the block's metres: the flare, then the blower skid in line with its inlet, and the header coming in to that from the side. */
const FLARE_AT = { x: 32, z: 17 };
const SKID_AT = { x: FLARE_AT.x + 1.12, z: FLARE_AT.z - FLARE.gas.inlet + 3.4 + SKID.length / 2 + 0.2 };
const LEAD_AT = { x: SKID_AT.x + SKID.pot.z, z: SKID_AT.z + SKID.length / 2 + 2.6 };
/** The gas main's radius, metres. */
const MAIN = 0.23;
/** The cut's place in the scene. */
const CUT = 12;
const DUSK: Weather = { ...GOLDEN, elevation: 14, azimuth: 128, turbidity: 6, rayleigh: 2, sun: 4.6, sunColor: "#ffc08c", sky: 0.95, exposure: 0.92 };
const DAY: Weather = { ...GOLDEN, elevation: 31, azimuth: 122, turbidity: 3.2, rayleigh: 1.2, sun: 4.6, sunColor: "#ffe6c4", sky: 0.72, exposure: 0.66 };

/* ---------- Machines seen from a few hundred metres ---------- */

interface Rolling {
  group: THREE.Object3D;
  trailer: THREE.Object3D;
}
/** Fused rigs, one of each kind and color, then copies of them. */
const rigs = new Map<string, Rolling>();
function* rig(kind: "walking-floor" | "tanker", colour: string): Generator<void, Rolling> {
  const id = kind + colour;
  let r = rigs.get(id);
  if (!r) {
    const made = yield* rigging(kind, colour, "light");
    made.set({ tarp: 1 });
    const moving = movers(made.group, () => made.set({ hitch: 0.3 }), 3);
    made.set({ hitch: 0 });
    r = { group: yield* fusing(made.group, moving, 0.07), trailer: made.trailer! };
    r.trailer.name = "trailer";
    rigs.set(id, r);
  }
  const group = r.group.clone(true);
  return { group, trailer: group.getObjectByName("trailer")! };
}

/** The gas plant seen from a few hundred metres: the blower skid with its pipes, and the flare. Every landfill has the same; only the height of the pad differs. */
interface Pad {
  plumbing: THREE.Object3D;
  blower: THREE.Object3D;
  flare: Flare;
}
function* padding(): Generator<void, Pad> {
  const skid = yield* blowing({ light: true });
  skid.group.position.set(SKID_AT.x, 0, SKID_AT.z);
  skid.group.rotation.y = Math.PI / 2;
  skid.group.updateMatrixWorld(true);
  const [suction, pressure] = [skid.ports.inlet.at, skid.ports.outlet.at].map((v) => v.clone().applyMatrix4(skid.group.matrix));
  yield;
  // The header rises to the skid's knock-out pot, and the blower pushes the gas on to the flare.
  const plumbing = new THREE.Group();
  const at = (x: number, h: number, z: number) => new THREE.Vector3(x, h, z);
  pipe(plumbing, plantMats.hdpe(), [at(LEAD_AT.x - 5.2, MAIN * 1.3, LEAD_AT.z), at(LEAD_AT.x, MAIN * 1.3, LEAD_AT.z), at(LEAD_AT.x, suction!.y, LEAD_AT.z), at(LEAD_AT.x, suction!.y, suction!.z)], SKID.main, { weld: false });
  pipe(plumbing, plantMats.gasPipe(), [pressure!, at(FLARE_AT.x, pressure!.y, FLARE_AT.z - FLARE.gas.inlet)], FLARE.gas.radius);
  yield* fusing(plumbing, new Set(), 0.05);
  const blower = new THREE.Group();
  blower.add(skid.group);
  yield* fusing(blower, new Set(), 0.05);
  const flare = yield* flaring({ light: true });
  flare.group.rotation.y = Math.PI / 2;
  return { plumbing, blower, flare };
}

/** What works at the landfill: the tanker and the yard it loads in, and where waste still comes in, the rigs that bring it. */
export interface Crew {
  tanker: Rolling;
  works: ReturnType<typeof makeYard>;
  haulage?: { tipping: Rolling; hauler: Rolling; second: Rolling };
  /** At a landfill that burns its gas. */
  pad?: Pad;
}
/** Builds them in steps, before the stage is there. */
export function* muster(gas = false): Generator<void, Crew> {
  const tanker = yield* rig("tanker", "#d8d4c8");
  /* The leachate tank and the rack the tanker loads at, merged but for the arm. */
  const works = yield* yarding({ light: true, fence: gas });
  yield;
  // Nothing here works in the dirt, and rain washes a tank's wall.
  yield* fusing(works.works, movers(works.works, () => works.set({ arm: 0.7 }), 0.1), 0.05, { dust: 0.02 });
  works.set({ arm: 0 });
  if (gas) return { tanker, works, pad: yield* padding() };
  return { tanker, works, haulage: { tipping: yield* rig("walking-floor", "#7a2f2a"), hauler: yield* rig("walking-floor", "#1f5a4c"), second: yield* rig("walking-floor", "#274a72") } };
}

/** From the kingpin to the middle of the trailer's axles, metres. */
const TOW = 11.4;
/** Seconds the tanker stands under the loading arm. */
const LOADING = 34;
/** How a loaded rig gathers speed and how its driver brakes for a stop, m/s². */
const [PULLS, BRAKES] = [0.45, 0.8];
/** A rig on a road: it follows its line at a loaded truck's pace, and the trailer follows its kingpin. */
class Driver {
  private spots: THREE.Vector3[] = [];
  private length = 1;
  private s = 0;
  private tail = Number.NaN;
  private v = 0;
  /** Where on its line it stops, as a share of it, and for how long. */
  private stop?: { s: number; seconds: number };
  private served = false;
  /** Seconds it has stood at its stop, while it does. */
  stood = Number.NaN;
  constructor(
    readonly rig: Rolling,
    start: number,
    private readonly pace: number,
    private readonly tow = TOW,
  ) {
    this.s = start;
    this.v = pace;
  }
  /** A closed line of points on the ground. `start` was a share of it. */
  route(points: [x: number, z: number][], stop?: { at: [x: number, z: number]; seconds: number; from: number }) {
    const curve = new THREE.CatmullRomCurve3(points.map(([x, z]) => new THREE.Vector3(x, 0, z)), false, "centripetal");
    curve.arcLengthDivisions = Math.max(200, points.length * 3);
    this.length = curve.getLength();
    this.spots = curve.getSpacedPoints(Math.ceil(this.length / 2));
    this.tail = this.stood = Number.NaN;
    this.served = false;
    this.stop = undefined;
    if (!stop) return;
    let near = Infinity;
    const [x, z] = stop.at;
    for (let i = 0; i + 1 < this.spots.length; i++) {
      const [a, b] = [this.spots[i]!, this.spots[i + 1]!];
      const [dx, dz] = [b.x - a.x, b.z - a.z];
      const t = clamp01(((x - a.x) * dx + (z - a.z) * dz) / (dx * dx + dz * dz));
      const off = Math.hypot(a.x + dx * t - x, a.z + dz * t - z);
      if (off < near) [near, this.stop] = [off, { s: (i + t) / (this.spots.length - 1), seconds: stop.seconds }];
    }
    // It comes into view on its way there.
    this.s = Math.max(0, this.stop!.s - stop.from / this.length);
  }
  private at(s: number) {
    const t = (((s % 1) + 1) % 1) * (this.spots.length - 1);
    const i = Math.min(this.spots.length - 2, Math.floor(t));
    const [a, b] = [this.spots[i]!, this.spots[i + 1]!];
    return { x: mix(a.x, b.x, t - i), z: mix(a.z, b.z, t - i), yaw: Math.atan2(b.x - a.x, b.z - a.z) };
  }
  /** Goes on for so many seconds, and gives how far it went. */
  private move(dt: number) {
    const { stop } = this;
    if (this.stood >= 0) {
      this.stood += dt;
      if (this.stood < stop!.seconds) return 0;
      [this.stood, this.served] = [Number.NaN, true];
    }
    // Slower where the road bends.
    const bend = Math.abs(turn(this.at(this.s + 9 / this.length).yaw, this.at(this.s).yaw));
    const to = stop && !this.served && this.s <= stop.s ? (stop.s - this.s) * this.length : Infinity;
    if (to < 0.02) {
      [this.s, this.v, this.stood] = [stop!.s, 0, 0];
      return 0;
    }
    this.v = Math.min(this.pace * (1 - 0.68 * clamp01(bend / 0.7)), Math.sqrt(2 * BRAKES * to), this.v + PULLS * dt);
    const gone = Math.min(this.v * dt, to);
    this.s += gone / this.length;
    if (this.s >= 1) [this.s, this.served, this.tail] = [this.s % 1, false, Number.NaN];
    return gone;
  }
  /** The trailer's wheels can only roll along it, so it swings by how far the kingpin moves across it. */
  private swing(yaw: number, gone: number) {
    this.tail += (gone / this.tow) * Math.sin(turn(yaw, this.tail));
  }
  drive(dt: number, height: (x: number, z: number) => number, shown: (x: number, z: number) => boolean) {
    if (!this.spots.length) return;
    const gone = this.move(dt);
    const p = this.at(this.s);
    const { group, trailer } = this.rig;
    group.visible = shown(p.x, p.z);
    if (Number.isNaN(this.tail)) {
      // As it stands after being pulled along the line this far.
      const from = Math.max(0, this.s * this.length - 90);
      this.tail = this.at(from / this.length).yaw;
      for (let d = from; d < this.s * this.length; d++) this.swing(this.at(d / this.length).yaw, 1);
    }
    this.swing(p.yaw, gone);
    const nose = height(p.x + Math.sin(p.yaw) * 3, p.z + Math.cos(p.yaw) * 3);
    const back = height(p.x - Math.sin(p.yaw) * 3, p.z - Math.cos(p.yaw) * 3);
    group.position.set(p.x, (nose + back) / 2, p.z);
    group.rotation.set(-Math.atan2(nose - back, 6), p.yaw, 0, "YXZ");
    trailer.rotation.y = turn(this.tail, p.yaw);
  }
}
const turn = (to: number, from: number) => Math.atan2(Math.sin(to - from), Math.cos(to - from));

/* ---------- The scene ---------- */

export function mound(root: HTMLElement, { tanker: tank, works, haulage, pad }: Crew, o: { gas?: boolean; /** Works the open face, if there is one. */ machine?: Compactor } & Pick<Options, "view" | "tick" | "tired">): Mound | undefined {
  const st = stage(root, { fov: 27, sway: 6, shadows: true, weather: o.gas ? DUSK : DAY, view: o.view, tick: (dt, clock) => tick(dt, clock), tired: o.tired });
  if (!st) return undefined;
  const { scene, renderer } = st;
  const there = st.wait();
  st.light!.shadowAt(CUT - 36, 2, 0, 62);
  // Scene units are big here, and the bias is in them.
  st.light!.sun.shadow.normalBias = 0.09;
  // Nothing here moves a shadow by a pixel in one frame, so the stage draws them every sixth.
  renderer.shadowMap.autoUpdate = false;
  void prepareWaste(renderer).finally(st.wait());

  /** Everything below is in metres, with the axes of models/landfill-ground.ts. */
  const ground = new THREE.Group();
  scene.add(ground);
  let shape: Shape;
  let block: Block;
  /** The ground the latest prepare() built, for the site() that follows it; `asked` counts prepare's calls. */
  let readyBlock: { shape: Shape; block: Block } | undefined;
  let asked = 0;
  let level = 0;
  let working = false;
  let deep = 0;
  const height = (x: number, z: number) => shape.surface(x, z, level, working);
  const spots = { deck: new THREE.Vector3(), design: new THREE.Vector3(), first: new THREE.Vector3(), flare: new THREE.Vector3(), flame: new THREE.Vector3(), blower: new THREE.Vector3(), year: new THREE.Vector3(), liner: new THREE.Vector3(), drain: new THREE.Vector3() };
  const put = (v: THREE.Vector3, x: number, y: number, z: number) => v.set(x, y, z).applyMatrix4(ground.matrix);
  const clear = (list: THREE.Object3D[]) => {
    for (const x of list.splice(0)) {
      x.removeFromParent();
      x.traverse((m) => m instanceof THREE.Mesh && m.userData.own && m.geometry.dispose());
    }
  };
  const built: THREE.Object3D[] = [];
  const add = <T extends THREE.Object3D>(x: T) => {
    built.push(x);
    ground.add(x);
    return x;
  };
  const own = <T extends THREE.Mesh | THREE.LineSegments>(m: T) => {
    m.userData.own = true;
    return m;
  };

  /* The working face: the waste itself, and a compactor and rigs at true size. */
  const crew = new THREE.Group();
  const fresh = wasteMaterial();
  let face: { group: THREE.Group; litter: Litter; follow(level: number): void } | undefined;
  const { machine } = o;
  if (machine) crew.add(machine.group);
  const tipping = haulage?.tipping;
  if (tipping) crew.add(tipping.group);
  const hauler = haulage && new Driver(haulage.hauler, 0.62, 6.4);
  const second = haulage && new Driver(haulage.second, 0.12, 6.4);
  const tanker = new Driver(tank, 0.3, 7.5, PULL);
  let arm = 0;

  const layFace = () => {
    const n = new Noise3(23);
    const { x: fx, z: fz } = shape.face;
    const reach = FACE.high * FACE.run;
    const [x0, x1, z0, z1] = [Math.max(fx - FACE.x - 5, OUTSIDE - shape.across + 0.1), fx + FACE.x + reach + 11, Math.max(0.04, fz - FACE.z - reach - 4), fz + FACE.z + reach + 4];
    const step = 0.46;
    const [nx, nz] = [Math.round((x1 - x0) / step), Math.round((z1 - z0) / step)];
    const g = new THREE.PlaneGeometry(x1 - x0, z1 - z0, nx, nz).rotateX(-Math.PI / 2).translate((x0 + x1) / 2, 0, (z0 + z1) / 2);
    const p = g.getAttribute("position");
    const density = new Float32Array(p.count);
    const foot = fx + FACE.x + reach;
    // Loads as the trucks leave them at the foot of the slope, for the compactor to push up.
    const loads: [number, number, number][] = [[foot + 1.5, fz + 8, 1.7], [foot - 2.5, fz + 1.5, 1.4], [foot + 0.5, fz - 5, 1.5], [foot - 4, fz - 10, 1.0]];
    const rise = (x: number, z: number) => {
      const loose = loads.reduce((s, [a, b, h]) => s + h * Math.exp(-(((x - a) / 2.6) ** 2 + ((z - b) / 2.9) ** 2)), 0);
      const packed = 1 - smoothstep(0.05, 0.7, loose);
      // Nothing narrower than the mesh can follow: see figures/landfill.ts.
      const rough = 0.12 * n.noise(x * 0.4, 0, z * 0.4) + (0.09 + 0.26 * (1 - packed)) * n.noise(x * 0.85, 3, z * 0.85);
      // The waste ends in a ragged line, where the cover soil begins.
      const edge = Math.min((x - x0) / 5, (x1 - x) / 7, (z1 - z) / 7, z0 > 0.1 ? (z - z0) / 7 : 9) + 0.75 * n.noise(x * 0.2, 9, z * 0.2) + 0.3 * n.noise(x * 0.7, 11, z * 0.7);
      const kept = smoothstep(0, 0.35, edge);
      return { y: (0.14 + loose + rough * smoothstep(0, 1.2, z)) * kept - 0.4 * (1 - kept), packed, kept };
    };
    const lid = (x: number, z: number) => shape.deck(x, z) + shape.bump(x, z);
    for (let i = 0; i < p.count; i++) {
      const [x, z] = [p.getX(i), p.getZ(i)];
      const r = rise(x, z);
      p.setY(i, lid(x, z) + r.y);
      const slope = smoothstep(foot + 2, fx + FACE.x, x);
      density[i] = mix(400, 470 + 360 * slope, r.packed) + 90 * n.noise(x * 0.3, 2, z * 0.3);
    }
    g.setAttribute("density", new THREE.BufferAttribute(density, 1));
    g.computeVertexNormals();
    const mesh = own(new THREE.Mesh(g, fresh));
    mesh.receiveShadow = true;
    const litter = makeLitter(FACE_LITTER.count, FACE_LITTER.seed, FACE_LITTER);
    // Their shadows are smaller than the shadow map's texels.
    litter.group.traverse((x) => (x.castShadow = false));
    const r = rng(31);
    const lying: { i: number; x: number; y: number; z: number; yaw: number; crush: number; d: number }[] = [];
    for (let i = 0; i < litter.count; i++) {
      const load = loads[i % loads.length]!;
      const heaped = r() < 0.72;
      const [x, z] = heaped ? [load[0] + (r() + r() - 1) * 5, load[1] + (r() + r() - 1) * 5.4] : [mix(x0 + 5, foot + 3, r()), mix(z0 + 6, z1 - 6, r())];
      const at = rise(x, z);
      if (z < 0.7 || at.kept < 0.9) continue;
      lying.push({ i, x, y: lid(x, z) + at.y, z, yaw: r() * 6.3, crush: at.packed * 0.9, d: shape.inward(x, z) });
    }
    // The deck steepens as it rises, and all that lies on it goes with it.
    const [lies, into] = [Float32Array.from({ length: p.count }, (_, i) => p.getY(i)), Float32Array.from({ length: p.count }, (_, i) => shape.inward(p.getX(i), p.getZ(i)))];
    let last = Number.NaN;
    const follow = (level: number) => {
      if (Math.abs(level - last) < 0.005) return;
      last = level;
      for (let i = 0; i < p.count; i++) p.setY(i, lies[i]! + level * (1 + shape.lean * into[i]!));
      p.needsUpdate = true;
      for (const l of lying) litter.lay(l.i, { ...l, y: l.y + level * (1 + shape.lean * l.d), sink: 0.2 });
      litter.flush();
    };
    mesh.frustumCulled = false;
    const group = new THREE.Group();
    group.add(mesh, litter.group);
    face = { group, litter, follow };
    add(group);
  };

  /* Trees where the ground is not the landfill's to use. */
  let forest: Forest | undefined;
  let planting = 0;
  const plant = async (local: Kind[]) => {
    const mine = ++planting;
    const r = rng(77);
    const n = new Noise3(5);
    const list: Placement[] = [];
    // As close as a second-growth wood stands, thinned toward the front so that it hides nothing.
    const gap = Math.max(6.5, shape.across / 42);
    for (let z = 8; z < shape.deep - 3; z += gap)
      for (let x = 27; x < OUTSIDE - 2; x += gap) {
        const [a, b] = [x + (r() - 0.5) * gap, z + (r() - 0.5) * gap];
        const back = smoothstep(0.28 * shape.deep + 20, 0.72 * shape.deep, b);
        const wood = back + 0.55 * n.noise(a / 30, 0, b / 30) - 0.32 + 0.3 * smoothstep(40, 58, a) * back;
        // The yard where the plant stands and trucks turn.
        const yard = a < 63 && b < 104;
        if (r() > wood * 1.6 || yard) continue;
        const { species, height, crown } = pick(local, r());
        const grown = (0.58 + 0.36 * r()) * (0.72 + 0.28 * back);
        list.push({ species, x: a, z: b, y: shape.final(a, b) - 0.1, height: height * grown, crown: crown * grown });
      }
    forest?.dispose();
    forest = undefined;
    const like = { seed: 3, variants: 1, lod: "far", smooth: true, small: true, wind: { speed: 5, toward: [0.8, -0.6] } } as const;
    await prepareTrees(list.map((t) => t.species), like);
    if (mine !== planting) return;
    const made = makeForest(list.slice(0, 150), like);
    // Its shaders are made before it joins the scene, so that the first frame with it doesn't wait for them.
    await compiled(renderer, made.group, st.camera, scene).catch(() => {});
    if (mine !== planting) return made.dispose();
    forest = made;
    add(forest.group);
    st.poke();
  };

  /* The foot of the cut, seen from beside it. */
  let edge: { made: Edge; under: THREE.Group } | undefined;
  /** Drawn out of the cut as the camera arrives, 0 to 1, and where that is going. */
  let [drawn, drawing] = [0, 0];
  let digging = 0;
  const waiting: (() => void)[] = [];
  let lifts: Lift[] = [];
  let sunk: Sunk | undefined;
  /** Every year at a moment: the level its waste comes up to, and how much of it is cover. */
  const lie = (f: Fill, plan: Packing, t: number): Lift[] => {
    let sum = 0;
    return layers(f, plan, t).map((m3, n) => {
      const full = clamp(t - n, 0, 1);
      const p = n < f.known ? MIDDLE : plan;
      return { level: shape.levelAt((sum += m3) / f.permit_m3), soil: m3 > 0 ? clamp01(((f.tons[n]! * full) / p.density) * (p.soil / 100) / m3) : 0, full };
    });
  };
  /** Builds it between frames, before anyone asks for it. */
  const dig = async (all: Lift[]) => {
    const mine = ++digging;
    await quiet();
    const made = await slowly(makeEdge(shape, all));
    if (mine !== digging) return made.dispose();
    const under = block.apron(STEP.clay, made.under);
    under.visible = made.group.visible = false;
    add(made.group);
    edge = { made, under };
    const aside = made.x + (st.size[0] >= 700 ? -1.6 : 1.9);
    put(spots.liner, aside, shape.base(aside, 0) - 0.58, -STEP.seam);
    put(spots.drain, made.x, shape.base(made.x, 0) - 0.2, -1.25);
    made.lay(lifts);
    await compiled(renderer, made.group, st.camera, scene).catch(() => {});
    draw();
    for (const go of waiting.splice(0)) go();
  };
  const draw = () => {
    if (!edge) return;
    edge.under.scale.z = Math.max(0.001, drawn);
    edge.under.visible = drawn > 0;
    edge.made.out(drawn);
    block.near(drawn);
  };

  /* The gas field. */
  const heads: { mesh: THREE.InstancedMesh; local: THREE.Matrix4 }[] = [];
  let wells: { x: number; z: number; on: boolean }[] = [];
  let flares: Flare[] = [];
  /** What stands on the pad seen from a few hundred metres, and what stands there opened up when the camera is beside it. */
  let far: THREE.Object3D[] = [];
  let near: { flare: Flare; blower: BlowerSkid } | undefined;
  const made: Partial<NonNullable<typeof near>> = {};
  let beside = false;
  let burners: ReturnType<Physics["burner"]> | undefined;
  let burning: Burning | undefined;
  /** Cubic metres a second the flare is burning, on its way to what the wells send it. */
  let flow = 0;
  let engine: Physics | undefined;
  let last: [made: number, share: number, most: number] = [0, 0, 1];
  // Three keeps the uniforms a material first compiled with, so one that outlives a site has its own copy of the level.
  const pulse = { uFlow: { value: 0 }, uPull: { value: 0 }, uDot: { value: 0.4 }, uLevel: { value: 0 }, uLean: { value: 0 }, uWork: { value: 0 } };
  const black = new THREE.MeshStandardMaterial({ color: "#17181a", roughness: 0.45 });
  /** Gas in the pipes, brighter where there is more of it, and moving at the speed it has in the main. */
  const stream = new THREE.ShaderMaterial({ transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, uniforms: pulse });
  const LAMBDA = 22;
  /** A well filed for every so many square metres stands in a triangular grid, with one row along the cut. */
  const drill = (count: number) => {
    const s = clamp(Math.sqrt(shape.area / count / 0.866), 26, 130);
    wells = [];
    const runs: PipeRun[] = [];
    const [PADX, PADZ] = [LEAD_AT.x - 5, LEAD_AT.z];
    const lay = (x: number) => Math.abs(x - PADZ) + PADX;
    const cutX: number[] = [];
    for (let j = 0; j * s * 0.866 < shape.deep - 4; j++) {
      const z = j * s * 0.866;
      const row: number[] = [];
      for (let x = -17 - (j % 2 ? s / 2 : 0); x > OUTSIDE - shape.across + 3; x -= s) if (shape.final(x, z) - shape.base(x, z) > 7 && shape.inward(x, z) > 8) row.push(x);
      if (!row.length) continue;
      row.forEach((x) => wells.push({ x, z: z + (j ? 0 : 0.75), on: false }));
      if (!j) cutX.push(...row);
      const at = z + 1.9;
      runs.push({ path: [[row.at(-1)!, at], [1.6, at]], radius: 0.109, left: lay(at), flow: [1 / count, row.length / count] });
    }
    // The wells on the rest of the footprint feed the same main, half from each way round.
    const rest = Math.max(0, 1 - wells.length / count) / 2;
    runs.push({ path: [[1.6, shape.deep - 0.5], [1.6, PADZ]], radius: MAIN, left: PADX, flow: [rest, rest + (wells.length / count) * 0.7] });
    runs.push({ path: [[1.6, 1.9], [1.6, PADZ]], radius: MAIN, left: PADX, flow: [1 / count, (wells.length / count) * 0.3 + rest] });
    runs.push({ path: [[1.6, PADZ], [PADX, PADZ]], radius: MAIN, left: 0, flow: [1, 1], under: (x) => 1.4 * smoothstep(9.8, 11, x) * (1 - smoothstep(20.5, 22, x)) });
    block.wells(cutX, s);
    const line = own(new THREE.Mesh(pipes(shape, runs, 1), onSurface(black.clone(), block.uniforms, { key: "pipe" })));
    line.castShadow = line.receiveShadow = true;
    line.frustumCulled = false;
    const halo = own(new THREE.Mesh(pipes(shape, runs, 1, 8), stream));
    halo.frustumCulled = false;
    halo.renderOrder = 3;
    add(line);
    add(halo);
    stream.vertexShader = `
attribute vec4 aLevel; attribute float aIn; attribute float aAlong; attribute float aFlow;
uniform float uLevel; uniform float uWork; uniform float uLean; uniform float uDot;
varying float vAlong; varying float vFlow; varying float vRim;
void main() {
  float lid = aIn > 0.0 ? uLevel * (1.0 + uLean * aIn) + aLevel.y : 1e4;
  float up = max(aLevel.w, min(aLevel.x, lid));
  vAlong = aAlong; vFlow = aFlow;
  // As wide as it takes to be seen from wherever the camera is, and wider where it carries more.
  float far_ = -(modelViewMatrix * vec4(position.x, position.y + up, position.z, 1.0)).z;
  vec3 p = position + normal * max(0.03, uDot * far_ * (0.55 + 0.75 * sqrt(aFlow)));
  vec4 v = modelViewMatrix * vec4(p.x, p.y + up, p.z, 1.0);
  vRim = abs(normalize(normalMatrix * normal).z);
  gl_Position = projectionMatrix * v;
  gl_Position.z -= 0.0006 * gl_Position.w;
}`;
    stream.fragmentShader = `
uniform float uFlow; uniform float uPull; varying float vAlong; varying float vFlow; varying float vRim;
void main() {
  float f = fract(vAlong / ${LAMBDA.toFixed(1)} + uFlow);
  float parcel = 0.5 - 0.5 * cos(6.2832 * f);
  parcel *= parcel;
  float bright = (0.30 + 0.75 * parcel) * (0.22 + 1.1 * sqrt(vFlow)) * uPull * vRim * vRim;
  gl_FragColor = vec4(mix(vec3(1.0, 0.36, 0.10), vec3(1.0, 0.70, 0.34), parcel) * bright, 1.0);
  #include <colorspace_fragment>
}`;

    // Heads on the wells, every part drawn once for all of them.
    heads.length = 0;
    const head = makeWellhead({ light: true });
    head.set({ valve: 0.6 });
    head.group.updateMatrixWorld(true);
    const all = new THREE.Group();
    head.group.traverse((x) => {
      if (!(x instanceof THREE.Mesh) || x instanceof THREE.InstancedMesh) return;
      const im = new THREE.InstancedMesh(x.geometry, x.material as THREE.Material, wells.length);
      im.castShadow = im.receiveShadow = true;
      im.frustumCulled = false;
      heads.push({ mesh: im, local: x.matrixWorld.clone() });
      all.add(im);
    });
    add(all);
    add(bores(cutX));
  };
  /** The bores the cut runs through, at their real width: casing in gravel, with a bentonite plug under the cover. */
  const bores = (xs: number[]) => {
    const [pos, nrm, lev, ins, foot]: number[][] = [[], [], [], [], []];
    const half = 0.4572;
    for (const x of xs) {
      const bottom = shape.base(x, 0) + 3.2;
      const l = [shape.final(x, 0), shape.deck(x, 0), shape.bump(x, 0), shape.base(x, 0)];
      for (const [u, h] of [[-1, 0], [1, 0], [1, 1], [-1, 0], [1, 1], [-1, 1]] as const) {
        pos!.push(x + u * half, h, -0.07);
        nrm!.push(u, 0, -1);
        lev!.push(...l);
        ins!.push(shape.inward(x, 0));
        foot!.push(bottom);
      }
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(pos!, 3));
    g.setAttribute("normal", new THREE.Float32BufferAttribute(nrm!, 3));
    g.setAttribute("aLevel", new THREE.Float32BufferAttribute(lev!, 4));
    g.setAttribute("aIn", new THREE.Float32BufferAttribute(ins!, 1));
    g.setAttribute("aFoot", new THREE.Float32BufferAttribute(foot!, 1));
    const m = onSurface(new THREE.MeshStandardMaterial({ roughness: 0.95, side: THREE.BackSide }), block.uniforms, {
      key: "bore",
      uniforms: { uFlow: pulse.uFlow, uPull: pulse.uPull },
      varying: "attribute float aFoot;\nvarying vec3 vBore;",
      // The hook has just put the surface's height on top: these points go to the surface or to the foot of the bore.
      vertex: "float headAt = shownAt();\ntransformed.y = position.y > 0.5 ? max(headAt, aFoot) : aFoot;\nvBore = vec3(normal.x, transformed.y, max(headAt, aFoot) - transformed.y);\nvNormal = normalize(normalMatrix * vec3(0.0, 0.0, -1.0));",
      fragment: (s) =>
        s
          .replace("#include <common>", "#include <common>\nuniform float uFlow; uniform float uPull; varying vec3 vBore;\nfloat bHash(vec2 p) { p = fract(p * vec2(0.1031, 0.1137)); p += dot(p, p.yx + 33.33); return fract((p.x + p.y) * p.x); }")
          .replace(
            "#include <color_fragment>",
            `#include <color_fragment>
vec2 stoneAt = vec2(vBore.x * 9.0, vBore.y * 18.0);
vec3 fill_ = mix(vec3(0.24, 0.23, 0.21), vec3(0.62, 0.59, 0.53), bHash(floor(stoneAt)));
fill_ = mix(fill_, vec3(0.30, 0.27, 0.22), step(vBore.z, 3.3));
fill_ = mix(fill_, vec3(0.22, 0.155, 0.09), step(vBore.z, 0.9));
float wide = max(0.24, fwidth(vBore.x) * 0.9);
float pipe_ = smoothstep(wide + fwidth(vBore.x), wide, abs(vBore.x));
diffuseColor.rgb = mix(fill_, vec3(0.02), pipe_);`,
          )
          .replace(
            "#include <emissivemap_fragment>",
            `#include <emissivemap_fragment>
// More of it the higher up the well, since every metre of screen lets more in.
float gather = clamp(1.0 - vBore.z / 40.0, 0.3, 1.0);
float up_ = fract(-vBore.y / 9.0 + uFlow);
totalEmissiveRadiance += vec3(1.0, 0.72, 0.36) * uPull * gather * (0.45 + 0.9 * pow(0.5 - 0.5 * cos(6.2832 * up_), 2.0)) * (pipe_ + 0.18);`,
          ),
    });
    const mesh = own(new THREE.Mesh(g, m));
    mesh.frustumCulled = false;
    return mesh;
  };
  const plantPad = () => {
    flares = [];
    const y = shape.final(FLARE_AT.x, FLARE_AT.z);
    // Made in steps with the rest of the crew, and moved from one landfill to the next.
    const { plumbing, blower, flare } = (pad ??= atOnce(padding()));
    plumbing.position.y = y;
    add(plumbing);
    blower.position.y = y;
    add(blower);
    flare.group.position.set(FLARE_AT.x, y, FLARE_AT.z);
    // No flame until the combustion model says what it is.
    flare.set({ dampers: 0, valve: 0, burn: { height: 0, kelvin: 300, flow: 0, speed: 0 } });
    flares.push(flare);
    add(flare.group);
    far = [blower, flare.group];
    put(spots.flame, FLARE_AT.x, y + FLARE.pad + FLARE.tips + 3.4, FLARE_AT.z);
    // On the coupling between the blower and its motor, so that the label covers neither.
    put(spots.blower, SKID_AT.x + SKID.shaft.z, y + SKID.shaft.y + 0.2, SKID_AT.z - 0.5);
    if (near) open();
    else void ahead();
  };
  /** Makes the open machines before anyone asks for them, one at a time between frames, and has the graphics card ready for them. */
  const ahead = async () => {
    // In steps: each is 30 to 60 ms on a phone at once. One that open() made meanwhile, for someone who asked, stays.
    await quiet();
    const flare = await slowly(flaring());
    made.flare ??= flare;
    await quiet();
    const blower = await slowly(blowing());
    made.blower ??= blower;
    open();
    for (const x of [made.flare!, made.blower!]) await compiled(renderer, x.group, st.camera, scene).catch(() => {});
  };
  /** The same two machines with every part, opened as for a visitor: a side off the flare, and the blower and its motor cut through. */
  const open = () => {
    if (!near) {
      near = { flare: (made.flare ??= makeFlare()), blower: (made.blower ??= makeBlowerSkid()) };
      near.flare.open(true);
      near.blower.open(true);
    }
    const { flare, blower } = near;
    if (flares.includes(flare)) return;
    const y = shape.final(FLARE_AT.x, FLARE_AT.z);
    flare.group.position.set(FLARE_AT.x, y, FLARE_AT.z);
    blower.group.position.set(SKID_AT.x, y, SKID_AT.z);
    for (const { group } of [flare, blower]) {
      group.rotation.y = Math.PI / 2;
      group.visible = beside;
      add(group);
    }
    for (const x of far) x.visible = !beside;
    flares.push(flare);
    fire();
  };
  /** Sets the flare to what it burns now. */
  const fire = () => {
    if (!burners) return;
    const b = (burning = burners.hold(Math.max(0.01, flow), 1144));
    const lit = flow > 0.01;
    for (const x of flares) x.set({ dampers: b.opening, valve: lit ? 1 : 0, burn: { height: lit ? b.flame : 0, kelvin: b.kelvin, flow: clamp01(flow / BUILT), speed: b.speed } });
  };

  /** Whether this site's edge is built or being built. */
  let dug = false;
  const c = new THREE.Color();
  /** Lines the trucks drive, for the deck as it stands. */
  let routed = Number.NaN;
  const route = () => {
    if (!hauler || Math.abs(level - routed) < 0.4) return;
    routed = level;
    const [gx, gz, below] = shape.gateAt(level);
    // Off the perimeter road, up the haul road as far as the deck, and only the part near the block: the rest is a drive nobody sees.
    const up = shape.climb.slice(0, Math.max(1, below));
    const [ux, , uz] = up[0]!;
    const seen = (x: number, z: number) => x > OUTSIDE - shape.across - 30 && z < shape.deep + 24;
    const ramp = up.filter((_, i) => i % 3 === 0).map(([x, , z]): [number, number] => [x, z]);
    if (seen(ux, uz)) {
      const road = shape.around(16);
      ramp.unshift(...road.slice(0, road.findLastIndex(([x, z]) => (uz > shape.half - shape.corner - 20 ? x < ux - 30 : z > uz + 30)) + 1));
    }
    const first = ramp.findIndex((a) => seen(...a));
    ramp.splice(0, first < 0 ? ramp.length : Math.max(0, first - 1));
    const foot = shape.face.x + FACE.x + FACE.high * FACE.run;
    const [ex, ez] = [foot + 26, shape.face.z + 6];
    /** The same way, so many metres to the right of its middle. */
    const lane = (list: [number, number][], by: number) =>
      list.map(([x, z], i): [number, number] => {
        const [a, b] = [list[Math.max(0, i - 1)]!, list[Math.min(list.length - 1, i + 1)]!];
        const m = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
        return [x - ((b[1] - a[1]) / m) * by, z + ((b[0] - a[0]) / m) * by];
      });
    const way: [number, number][] = [...ramp, [gx, gz], [mix(gx, ex, 0.33), mix(gz, ez, 0.33)], [mix(gx, ex, 0.66), mix(gz, ez, 0.66)]];
    const line: [number, number][] = [...lane(way, 3), [ex + 12, ez + 14], [ex + 15, ez], [ex + 4, ez - 13], [ex - 9, ez - 9], [ex - 14, ez + 4], [ex - 7, ez + 15], ...lane([...way].reverse(), 3)];
    hauler.route(line);
    second!.route(line);
  };
  const yard = () => {
    const seen = (list: [number, number][]) => list.filter(([x, z]) => z < shape.deep + 24 && x > OUTSIDE - shape.across - 24 && (x < 0 || z > 112));
    const { line, stop } = tankerWay();
    // Loading takes a tanker some twenty minutes. Here it takes as long as the arm needs to be seen going in and coming out.
    tanker.route([...seen(shape.around(14)), ...line, ...seen(shape.around(18)).reverse()], { at: stop, seconds: LOADING, from: reduced ? 0 : 34 });
    works.group.position.y = shape.final(YARD.tank.x, YARD.tank.z);
    add(works.group);
  };
  const inside = (x: number, z: number) => z < shape.deep - 9 && x > OUTSIDE - shape.across + 9;

  const api: Mound = {
    st,
    spots,
    get deep() {
      return deep;
    },
    prepare(area, volume) {
      const mine = ++asked;
      return slowly(
        (function* () {
          const made = yield* designing({ area, volume });
          if (mine !== asked || readyBlock?.shape === made) return;
          const next = yield* blocking(made, { gas: o.gas });
          // A later call came meanwhile, and builds its own.
          if (mine !== asked) return next.dispose();
          readyBlock?.block.dispose();
          readyBlock = { shape: made, block: next };
          // A landfill that is still filling has a working face, and waste lying on it.
          if (!o.gas) yield* litterShaping(FACE_LITTER.seed, FACE_LITTER);
        })(),
      ).then(() => {});
    },
    site(area, volume, where, count) {
      clear(built);
      edge?.made.dispose();
      edge = undefined;
      digging++;
      dug = false;
      face?.litter.dispose();
      face = undefined;
      const old = block;
      burners?.free();
      burners = undefined;
      shape = shapeOf({ area, volume });
      block = readyBlock?.shape === shape ? readyBlock.block : makeBlock(shape, { gas: o.gas });
      if (readyBlock && readyBlock.block !== block) readyBlock.block.dispose();
      readyBlock = undefined;
      const s = ACROSS / shape.across;
      ground.scale.setScalar(s);
      // The cut faces +x in the scene, and the side of the landfill +z. It stands where the share cards' cameras look.
      ground.rotation.y = -Math.PI / 2;
      ground.position.set(CUT, 0, ACROSS / 2 - OUTSIDE * s);
      ground.updateMatrix();
      add(block.group);
      // Every block draws with the same shaders. Taken up by this one before the last one lets go of them, they are not
      // made again, and the first frame of it doesn't wait on them.
      if (old) {
        renderer.compile(block.group, st.camera, scene);
        old.dispose();
      }
      // The permitted shape, in outline.
      add(own(outline(shape, block.uniforms, { color: o.gas ? "#b8a7ff" : "#d4f53c", opacity: o.gas ? 0.24 : 0.5 })));
      void plant(kinds(where.state, where.at)).finally(there);
      yard();
      add(tanker.rig.group);
      routed = Number.NaN;
      if (o.gas) {
        pulse.uDot.value = 0.0008 / s;
        drill(Math.max(6, count ?? Math.round(area / 5000)));
        plantPad();
      } else {
        layFace();
        add(crew);
        add(hauler!.rig.group);
        add(second!.rig.group);
      }
    },
    show(f, plan, t, paint) {
      const v = layers(f, plan, t);
      const total = v.reduce((a, b) => a + b, 0);
      const share = total / f.permit_m3;
      const ended = f.tons.findLastIndex((x) => x > 0) + 1;
      // Open until the last load, or for as long as the run lasts where there is room left at the end of it.
      const open = !o.gas && share < 0.997 && (t < ended || (f.closes === null && f.tons.length > f.known));
      const face_ = shape.face;
      const foot = face_.x + FACE.x + FACE.high * FACE.run;
      // Machines need the deck under the whole of the face, and room to turn before its edge.
      const under = [face_.x, foot, foot + 26].map((x) => ({ x, d: shape.inward(x, face_.z) }));
      const deck = (x: number, d: number) => level * (1 + shape.lean * d) + shape.deck(x, face_.z);
      level = shape.levelAt(share, true);
      working = open && under.every(({ x, d }) => Math.abs(shape.surface(x, face_.z, level, true) - deck(x, d) - shape.bump(x, face_.z)) < 0.1);
      if (!working) level = shape.levelAt(share);
      // Where there is no room for a face as high as that, they work on level ground. Once it is full they are gone.
      const level_ = under.every(({ x, d }) => d > shape.run + 2 || Math.abs(height(x, face_.z) - deck(x, d)) < 0.1);
      crew.visible = working || (open && level_ && share > 0.02);
      if (face) {
        face.group.visible = working;
        if (working) face.follow(level);
      }
      block.set(level, working);
      // Taken as open five days a week. The filings give the tonnes and not the days.
      const years = f.tons.filter((x) => x > 0);
      const placed = years.reduce((a, b) => a + b, 0) / Math.max(1, years.length);
      block.pace(((placed / MIDDLE.density) * (1 + MIDDLE.soil / 100)) / 260);
      [pulse.uLevel.value, pulse.uLean.value] = [level, shape.lean];
      block.uniforms.uRest.value = working ? 0 : smoothstep(0, 3, t - ended);

      const pic = block.strata.image.data as Uint8Array;
      const span = shape.high - shape.low;
      let sum = 0;
      let texel = 0;
      for (let n = 0; n < v.length && texel < TEXELS; n++) {
        if (!v[n]) continue;
        sum += v[n]!;
        const to = Math.min(TEXELS, Math.round(((shape.levelAt(sum / f.permit_m3) - shape.low) / span) * TEXELS));
        const hot = paint(n, c) ?? 0;
        const [r, g, b] = [c.r, c.g, c.b].map((x) => Math.round(clamp(x, 0, 1) * 255)) as [number, number, number];
        const age = Math.min(255, Math.max(0, t - n) * 2.55);
        const seam = Math.max(1, Math.round((0.2 / span) * TEXELS));
        const from = texel;
        for (; texel < to; texel++) {
          // A skin of cover soil between one year and the next.
          const skin = to - from > seam * 3 && texel >= to - seam;
          pic.set([r, g, b, skin ? 60 : 255, age, clamp01(hot) * 255, 0, 255], texel * 8);
        }
      }
      for (; texel < TEXELS; texel++) if (texel) pic.copyWithin(texel * 8, (texel - 1) * 8, texel * 8);
      block.strata.needsUpdate = true;

      if (!o.gas) {
        lifts = lie(f, plan, t).filter((l) => l.full > 0);
        if (!dug) {
          dug = true;
          void dig(lie(f, plan, f.tons.length));
        }
        if (edge && drawing) edge.made.lay(lifts);
        const x = edge?.made.x ?? 0;
        sunk = undefined;
        if (edge) {
          /** Year `n`'s waste over the drain, from its bottom to its top. */
          const thick = (all: Lift[], n: number) => edge!.made.top(all[n]!.level, x) - (n ? edge!.made.top(all[n - 1]!.level, x) : shape.base(x, 0));
          // The first year to lie over the drain. In some landfills the first loads of all go in farther from this side.
          for (let n = 0; n + 1 <= t && !sunk; n++) {
            const was = thick(lie(f, plan, n + 1), n);
            if (was < 0.04) continue;
            sunk = { year: f.start + n, was, now: thick(lifts, n) };
            const low = n ? edge.made.top(lifts[n - 1]!.level, x) : shape.base(x, 0);
            put(spots.year, x - 0.5, low + shape.base(x - 0.5, 0) - shape.base(x, 0) + Math.min(sunk.now * 0.55, 1.1), -0.3);
          }
        }
      }

      const run = shape.run;
      const [x0, z1] = [OUTSIDE - shape.across, shape.deep];
      // The label stands where the deck is clear of the panels, or if there is no waste there yet, over the most there is.
      const places = [[o.gas ? 0.3 : 0.02, o.gas ? 0.72 : 0.88], [0.3, 0.55], [0.6, 0.4], [0.97, 0.3]].map(([a, b]) => {
        const [x, z] = [mix(-run, x0, a!), z1 * b!];
        return { x, z, y: height(x, z), deep: Math.max(0, height(x, z) - shape.base(x, z)) };
      });
      const most = Math.max(...places.map((q) => q.deep));
      const spot = places.find((q) => q.deep >= most * 0.6)!;
      deep = spot.deep;
      put(spots.deck, spot.x, spot.y + 1.5, spot.z);
      put(spots.design, x0 * 0.98, shape.final(x0 * 0.98, z1 * 0.75) + 0.5, z1 * 0.75);
      put(spots.first, -run * 0.62, shape.base(-run * 0.62, 0) + 1.2, 0);

      if (hauler && crew.visible) route();
      for (const w of wells) w.on = height(w.x, w.z) - shape.base(w.x, w.z) > 7;
      const m = new THREE.Matrix4();
      const stand = new THREE.Matrix4();
      heads.forEach(({ mesh, local }) => {
        wells.forEach((w, i) => {
          stand.makeRotationY(Math.PI).setPosition(w.x, height(w.x, w.z), w.z);
          if (!w.on) stand.scale(new THREE.Vector3(0, 0, 0));
          mesh.setMatrixAt(i, m.multiplyMatrices(stand, local));
        });
        mesh.instanceMatrix.needsUpdate = true;
      });
      return total;
    },
    gas(made, share, most) {
      last = [made, share, most];
      const live = wells.some((w) => w.on) ? 1 : 0;
      const caught = made * share;
      const pull = (caught / Math.max(1, most)) * live;
      pulse.uPull.value = pull <= 0 ? 0 : 0.25 + 0.95 * pull;
      block.uniforms.uPull.value = pulse.uPull.value;
      put(spots.flare, FLARE_AT.x, shape.final(FLARE_AT.x, FLARE_AT.z) + FLARE.height + 1.2, FLARE_AT.z);
      // Nobody turns a flare up in an instant. Where nothing moves it is simply there.
      if (reduced) {
        flow = sent();
        fire();
      }
    },
    get burning() {
      return burning;
    },
    get flareSettled() {
      return !!burning && flow === sent();
    },
    get sunk() {
      return sunk;
    },
    dug: () => (edge ? Promise.resolve() : new Promise((go) => waiting.push(go))),
    edge(on, wide, aspect) {
      drawing = on ? 1 : 0;
      if (reduced) drawn = drawing;
      const s = ground.scale.x;
      if (!edge) return {};
      if (on) edge.made.lay(lifts);
      draw();
      const at = new THREE.Vector3();
      const { x } = edge.made;
      const y = shape.base(x, 0);
      put(at, x, y + 1, -0.8);
      if (on) st.light!.shadowAt(at.x, at.y, at.z, 9 * s);
      else st.light!.shadowAt(CUT - 36, 2, 0, 62);
      st.light!.sun.shadow.normalBias = on ? 0.02 * s : 0.09;
      renderer.shadowMap.needsUpdate = true;
      put(at, x + (wide ? 0.1 : 0), y + (wide ? -0.75 : 0.5), -0.9);
      return { az: 66, el: 15, back: (wide ? 13 : 11 / clamp(aspect, 0.72, 1.3)) * s, target: at.toArray() };
    },
    plant(stop, wide, aspect) {
      const on = (beside = !!stop);
      open();
      for (const x of far) x.visible = !on;
      for (const x of near ? [near.flare, near.blower] : []) x.group.visible = on;
      const s = ground.scale.x;
      const y = shape.final(FLARE_AT.x, FLARE_AT.z);
      const at = new THREE.Vector3();
      put(at, FLARE_AT.x, y + 2.6, stop === "blower" ? SKID_AT.z : (FLARE_AT.z + SKID_AT.z) / 2);
      if (on) st.light!.shadowAt(at.x, at.y, at.z, (stop === "blower" ? 8 : 17) * s);
      else st.light!.shadowAt(CUT - 36, 2, 0, 62);
      st.light!.sun.shadow.normalBias = on ? 0.02 * s : 0.09;
      renderer.shadowMap.needsUpdate = true;
      // On a wide screen the cards leave the upper middle free, so what is looked at stands above the middle of the picture.
      if (stop === "blower") {
        put(at, SKID_AT.x + SKID.shaft.z, y + (wide ? 0.55 : 1.1), SKID_AT.z);
        return { az: 10, el: 13, back: (wide ? 10.5 : 7.4 / clamp(aspect, 0.72, 1.3)) * s, target: at.toArray() };
      }
      put(at, FLARE_AT.x, y + (wide ? 2.3 : 3.6), FLARE_AT.z);
      return { az: -24, el: 9, back: (wide ? 25 : 19) * s, target: at.toArray() };
    },
  };
  const sent = () => Math.min(BUILT, blown(last[0] * last[1]) * (wells.some((w) => w.on) ? 1 : 0));
  /** Cubic metres a second of landfill gas, half of it methane, for tonnes of methane a year. */
  const blown = (tonnes: number) => (tonnes * 1000) / 0.678 / 0.5 / 31_557_600;
  /** What one flare of this size is built to take: 2,500 cubic feet a minute. */
  const BUILT = 1.18;
  /** The blower is bolted to a two-pole motor, which turns at 3,550 rpm however much gas the inlet valve lets by. It is shown slowed. */
  const [SHAFT, SLOW] = [(RPM * 2 * Math.PI) / 60, 1 / SLOWED];
  let shaft = 0;
  if (o.gas)
    void physics().then((p) => {
      if (!p) return;
      engine = p;
      // The scene may still be on its way. It lights the flare itself when it gets here.
      if (block) light();
    });
  const light = () => {
    burners = engine!.burner({ inside: 2.63, height: 10.33, dampers: 3.2, burners: 10, burnerDiameter: 0.25, methane: 0.5, co2: 0.5 });
    flow = sent();
    fire();
    st.poke();
  };

  /** Seconds the compactor has worked, and the rows it drives on this landfill's face. */
  let driven = 0;
  let round: (ReturnType<typeof rows> & { at: number }) | undefined;
  const tick = (dt: number, clock: number) => {
    o.tick(dt, clock);
    if (!shape) return;
    const go = reduced ? 0 : dt;
    if (engine && !burners && o.gas && block) light();
    block.uniforms.uTime.value = clock;
    // The gas in the main at its own speed; in the waste, where it takes years, as many times faster as it takes to see it.
    const speed = blown(last[0] * last[1]) / (Math.PI * MAIN * MAIN * 0.9);
    pulse.uFlow.value = (pulse.uFlow.value + (go * clamp(speed, 0, 14)) / LAMBDA) % 1;
    block.uniforms.uFlow.value += go * 0.16 * clamp01(last[0] / Math.max(1, last[2]));
    if (burners) {
      const next = flareFlow(flow, sent(), go);
      if (flow !== next) {
        flow = next;
        fire();
      }
    }
    for (const f of flares) f.tick(clock);
    if (beside && flow > 0.01) near?.blower.set({ shaft: (shaft = (shaft + go * SHAFT * SLOW) % (2 * Math.PI)) });
    forest?.step(go);
    if (edge && (drawn || drawing)) {
      if (drawn !== drawing) {
        // Out like a drawer once the camera is on its way, and back in behind it.
        drawn = clamp01(drawn + Math.sign(drawing - drawn) * go * 0.9);
        draw();
        renderer.shadowMap.needsUpdate = true;
      }
      edge.made.tick(go);
    }
    tanker.drive(go, (x, z) => shape.final(x, z), inside);
    const at = tanker.stood;
    const reach = reduced ? 1 : at >= 0 ? smoothstep(1.5, 9, at) * (1 - smoothstep(LOADING - 9, LOADING - 1.5, at)) : 0;
    if (reach !== arm) works.set({ arm: (arm = reach) });
    if (!machine) return;
    for (const h of [hauler!, second!]) {
      if (crew.visible) h.drive(go, height, inside);
      else h.rig.group.visible = false;
    }
    if (!crew.visible) return;
    const { x: fx, z: fz } = shape.face;
    const foot = fx + FACE.x + FACE.high * FACE.run;
    // Up the slope and back down it, a drum's width over each time.
    driven += go;
    if (round?.at !== fx) round = { at: fx, ...rows({ low: foot - 2.5, high: fx + 3, from: fz - 9.6, gauge: 2.6, count: 7 }) };
    const p = round.pose(driven);
    settle(machine, p, (x, z) => height(x, z) + 0.05, { blade: p.speed > 0 ? 0.02 : 0.24 });
    const [tx, tz] = [foot + 18.5, fz - 17];
    const [nose, tail] = [height(tx + 3, tz), height(tx - 3, tz)];
    tipping!.group.position.set(tx, (nose + tail) / 2, tz);
    tipping!.group.rotation.set(-Math.atan2(nose - tail, 6), Math.PI / 2, 0, "YXZ");
  };
  return api;
}
