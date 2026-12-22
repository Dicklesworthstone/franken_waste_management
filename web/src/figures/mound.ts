/**
 * A block cut from the middle of a landfill, at true scale: the working deck, the benched side, the road round the
 * foot, and one layer for each year's waste, as thick as the engine says that waste is by now. The fill and gas twins
 * both stand on it. The shape comes from the filed footprint and the permitted volume (models/landfill-ground.ts), so
 * the deck stands where that volume of waste would put it.
 */
import * as THREE from "three";
import { physics, type Physics } from "../client/physics";
import { COMPACTOR, makeCompactor } from "../models/compactor";
import { FLARE, makeBlowerSkid, makeFlare, makeWellhead, pipe, plantMats, SKID, type Flare } from "../models/gasplant";
import { fuse, movers } from "../models/fuse";
import { clamp01, Noise3, rng, smoothstep } from "../models/kit";
import { FACE, makeBlock, onSurface, outline, OUTSIDE, pipes, shapeOf, TEXELS, YARD, type Block, type PipeRun, type Shape } from "../models/landfill-ground";
import { GOLDEN, type Weather } from "../models/light";
import { makeForest, prepareTrees, type Forest, type Placement, type Species } from "../models/trees";
import { makeRig } from "../models/truck";
import { makeLitter, prepareWaste, wasteMaterial, type Litter } from "../models/waste";
import { makeYard, PULL, tankerWay } from "../models/yard";
import { clamp, mix, reduced } from "./lib";
import { stage, type Options, type Stage } from "./stage";

export interface Packing {
  density: number;
  soil: number;
  strain: number;
}
/** The middle case in twin.rs, which the filed years are always read at. */
export const MIDDLE: Packing = { density: 0.8, soil: 12, strain: 15 };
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
export interface Mound {
  st: Stage;
  /** Builds the landfill of a site: square metres, cubic metres, and how many gas wells it filed. */
  site(area: number, volume: number, wells?: number | null): void;
  /** Draws the waste at a moment. `paint` colors each year's layer. */
  show(f: Fill, plan: Packing, t: number, paint: Paint): number;
  /** Tonnes of methane made this year, the share the wells catch, and the most it ever makes. */
  gas(made: number, share: number, most: number): void;
  /** Where labels go, in the scene: on the deck, on the finished design, at the first loads, and at the flare. */
  spots: Record<"deck" | "design" | "first" | "flare", THREE.Vector3>;
  /** Metres of waste under the deck's label. */
  readonly deep: number;
}

/** Scene units across the block. The cameras, and those of the share cards, are set for this. */
const ACROSS = 90;
/** Where the gas plant stands, in the block's metres: the flare, then the blower skid in line with its inlet, and the header coming in to that from the side. */
const FLARE_AT = { x: 32, z: 17 };
const SKID_AT = { x: FLARE_AT.x + 1.12, z: FLARE_AT.z - FLARE.gas.inlet + 3.4 + SKID.length / 2 + 0.2 };
const LEAD_AT = { x: SKID_AT.x + SKID.pot.z, z: SKID_AT.z + SKID.length / 2 + 2.6 };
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
function rig(kind: "walking-floor" | "tanker", colour: string): Rolling {
  const id = kind + colour;
  let r = rigs.get(id);
  if (!r) {
    const made = makeRig(kind, colour, "light");
    made.set({ tarp: 1 });
    const moving = movers(made.group, () => made.set({ hitch: 0.3 }), 3);
    made.set({ hitch: 0 });
    r = { group: fuse(made.group, moving, 0.07), trailer: made.trailer! };
    r.trailer.name = "trailer";
    rigs.set(id, r);
  }
  const group = r.group.clone(true);
  return { group, trailer: group.getObjectByName("trailer")! };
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

export function mound(root: HTMLElement, o: { gas?: boolean } & Pick<Options, "view" | "tick" | "tired">): Mound | undefined {
  const st = stage(root, { fov: 27, sway: 6, shadows: true, weather: o.gas ? DUSK : DAY, view: o.view, tick: (dt, clock) => tick(dt, clock), tired: o.tired });
  if (!st) return undefined;
  const { scene, renderer } = st;
  const there = st.wait();
  st.light!.shadowAt(CUT - 36, 2, 0, 62);
  // Scene units are big here, and the bias is in them.
  st.light!.sun.shadow.normalBias = 0.09;
  // Nothing here moves a shadow by a pixel in one frame, so the stage draws them every sixth.
  renderer.shadowMap.autoUpdate = false;
  prepareWaste(renderer);

  /** Everything below is in metres, with the axes of models/landfill-ground.ts. */
  const ground = new THREE.Group();
  scene.add(ground);
  let shape: Shape;
  let block: Block;
  let level = 0;
  let working = false;
  let deep = 0;
  const height = (x: number, z: number) => shape.surface(x, z, level, working);
  const spots = { deck: new THREE.Vector3(), design: new THREE.Vector3(), first: new THREE.Vector3(), flare: new THREE.Vector3() };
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
  const machine = o.gas
    ? undefined
    : (() => {
        const c = makeCompactor();
        const moving = movers(c.group, () => c.set({ steer: 0.2, rock: 0.05, blade: 0.2, wheels: [1, 1, 1, 1] }), 0.7);
        c.set({ steer: 0, rock: 0, blade: 0, wheels: [0, 0, 0, 0] });
        fuse(c.group, moving, 0.09);
        return c;
      })();
  if (machine) crew.add(machine.group);
  const tipping = o.gas ? undefined : rig("walking-floor", "#7a2f2a");
  if (tipping) crew.add(tipping.group);
  const hauler = o.gas ? undefined : new Driver(rig("walking-floor", "#1f5a4c"), 0.62, 6.4);
  const second = o.gas ? undefined : new Driver(rig("walking-floor", "#274a72"), 0.12, 6.4);
  const tanker = new Driver(rig("tanker", "#d8d4c8"), 0.3, 7.5, PULL);
  /* The leachate tank and the rack the tanker loads at, merged but for the arm. */
  const works = makeYard({ light: true, fence: !!o.gas });
  fuse(works.works, movers(works.works, () => works.set({ arm: 0.7 }), 0.1), 0.05);
  works.set({ arm: 0 });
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
      const rough = 0.1 * n.noise(x * 0.5, 0, z * 0.5) + (0.07 + 0.22 * (1 - packed)) * n.noise(x * 1.3, 3, z * 1.3) + (0.05 + 0.12 * (1 - packed)) * n.noise(x * 3.1, 5, z * 3.1);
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
    const litter = makeLitter(240, 12, { grain: 0.06, kinds: { scrap: 6, bottle: 0, can: 0, bag: 26, box: 14, card: 16, torn: 16, film: 8, pallet: 2.5, cushion: 3, timber: 6, tyre: 2 } });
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
  const plant = async () => {
    const mine = ++planting;
    const r = rng(77);
    const n = new Noise3(5);
    const list: Placement[] = [];
    const mixed: Species[] = ["loblolly", "loblolly", "loblolly", "sweetgum", "sweetgum", "poplar", "whiteoak", "redcedar"];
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
        const species = mixed[Math.floor(r() * mixed.length)]!;
        const full = { loblolly: 23, sweetgum: 21, poplar: 27, whiteoak: 20, redcedar: 10, liveoak: 14 }[species];
        list.push({ species, x: a, z: b, y: shape.final(a, b) - 0.1, height: full * (0.62 + 0.4 * r()) * (0.72 + 0.28 * back) });
      }
    forest?.dispose();
    forest = undefined;
    const like = { seed: 3, variants: 1, lod: "far", smooth: true } as const;
    await prepareTrees(mixed, like);
    if (mine !== planting) return;
    forest = makeForest(list.slice(0, 150), like);
    add(forest.group);
    st.poke();
  };

  /* The gas field. */
  const heads: { mesh: THREE.InstancedMesh; local: THREE.Matrix4 }[] = [];
  let wells: { x: number; z: number; on: boolean }[] = [];
  let flares: Flare[] = [];
  let burners: { hold(gas: number, kelvin: number): { kelvin: number; opening: number; flame: number }; free(): void } | undefined;
  let engine: Physics | undefined;
  let last: [made: number, share: number, most: number] = [0, 0, 1];
  // Three keeps the uniforms a material first compiled with, so one that outlives a site has its own copy of the level.
  const pulse = { uFlow: { value: 0 }, uPull: { value: 0 }, uDot: { value: 0.4 }, uLevel: { value: 0 }, uLean: { value: 0 }, uWork: { value: 0 } };
  const black = new THREE.MeshStandardMaterial({ color: "#17181a", roughness: 0.45 });
  /** Gas in the pipes, brighter where there is more of it, and moving at the speed it has in the main. */
  const stream = new THREE.ShaderMaterial({ transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, uniforms: pulse });
  const [LAMBDA, MAIN] = [22, 0.23];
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
    const skid = makeBlowerSkid({ light: true });
    skid.group.position.set(SKID_AT.x, 0, SKID_AT.z);
    skid.group.rotation.y = Math.PI / 2;
    skid.group.updateMatrixWorld(true);
    const [suction, pressure] = [skid.ports.inlet.at, skid.ports.outlet.at].map((v) => v.clone().applyMatrix4(skid.group.matrix));
    // The header rises to the skid's knock-out pot, and the blower pushes the gas on to the flare.
    const plumbing = new THREE.Group();
    const at = (x: number, h: number, z: number) => new THREE.Vector3(x, h, z);
    pipe(plumbing, plantMats.hdpe(), [at(LEAD_AT.x - 5.2, MAIN * 1.3, LEAD_AT.z), at(LEAD_AT.x, MAIN * 1.3, LEAD_AT.z), at(LEAD_AT.x, suction!.y, LEAD_AT.z), at(LEAD_AT.x, suction!.y, suction!.z)], SKID.main, { weld: false });
    pipe(plumbing, plantMats.gasPipe(), [pressure!, at(FLARE_AT.x, pressure!.y, FLARE_AT.z - FLARE.gas.inlet)], FLARE.gas.radius);
    plumbing.add(skid.group);
    fuse(plumbing, new Set(), 0.05);
    plumbing.position.y = y;
    add(plumbing);
    const flare = makeFlare({ light: true });
    flare.group.position.set(FLARE_AT.x, y, FLARE_AT.z);
    flare.group.rotation.y = Math.PI / 2;
    // No flame until the combustion model says what it is.
    flare.set({ dampers: 0, valve: 0, burn: { height: 0, kelvin: 300, flow: 0 } });
    flares.push(flare);
    add(flare.group);
  };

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
    site(area, volume, count) {
      clear(built);
      face?.litter.dispose();
      face = undefined;
      block?.dispose();
      burners?.free();
      burners = undefined;
      shape = shapeOf({ area, volume });
      block = makeBlock(shape, { gas: o.gas });
      const s = ACROSS / shape.across;
      ground.scale.setScalar(s);
      // The cut faces +x in the scene, and the side of the landfill +z. It stands where the share cards' cameras look.
      ground.rotation.y = -Math.PI / 2;
      ground.position.set(CUT, 0, ACROSS / 2 - OUTSIDE * s);
      ground.updateMatrix();
      add(block.group);
      // The permitted shape, in outline.
      add(own(outline(shape, block.uniforms, { color: o.gas ? "#b8a7ff" : "#d4f53c", opacity: o.gas ? 0.24 : 0.5 })));
      void plant().finally(there);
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
      // Where there is no room for a face as high as that, and once it is full, they spread cover on level ground.
      const level_ = under.every(({ x, d }) => d > shape.run + 2 || Math.abs(height(x, face_.z) - deck(x, d)) < 0.1);
      crew.visible = working || (!o.gas && t <= ended + 0.5 && level_ && share > 0.02);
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
      if (!burners) return;
      const flow = blown(caught);
      const b = burners.hold(Math.max(0.01, Math.min(BUILT, flow)), 1144);
      for (const x of flares) x.set({ dampers: b.opening, valve: 1, burn: { height: flow > 0.01 ? b.flame : 0, kelvin: b.kelvin, flow: clamp01(flow / BUILT) } });
    },
  };
  /** Cubic metres a second of landfill gas, half of it methane, for tonnes of methane a year. */
  const blown = (tonnes: number) => (tonnes * 1000) / 0.678 / 0.5 / 31_557_600;
  /** What one flare of this size is built to take: 2,500 cubic feet a minute. */
  const BUILT = 1.18;
  if (o.gas)
    void physics().then((p) => {
      if (!p) return;
      engine = p;
      light();
    });
  const light = () => {
    burners = engine!.burner({ inside: 2.63, height: 10.33, dampers: 3.2, burners: 10, burnerDiameter: 0.25, methane: 0.5, co2: 0.5 });
    api.gas(...last);
    st.poke();
  };

  /** Metres the compactor has driven, and the lane it is on. */
  let driven = 0;
  const tick = (dt: number, clock: number) => {
    o.tick(dt, clock);
    if (!shape) return;
    const go = reduced ? 0 : dt;
    if (engine && !burners && o.gas) light();
    block.uniforms.uTime.value = clock;
    // The gas in the main at its own speed; in the waste, where it takes years, as many times faster as it takes to see it.
    const speed = blown(last[0] * last[1]) / (Math.PI * MAIN * MAIN * 0.9);
    pulse.uFlow.value = (pulse.uFlow.value + (go * clamp(speed, 0, 14)) / LAMBDA) % 1;
    block.uniforms.uFlow.value += go * 0.16 * clamp01(last[0] / Math.max(1, last[2]));
    for (const f of flares) f.tick(clock);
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
    const [low, high] = [foot - 2.5, fx + 3];
    const length = low - high;
    driven += go * 1.9;
    const laps = driven / length;
    const half = laps % 2;
    const x = half < 1 ? low - half * length : high + (half - 1) * length;
    const lane = Math.floor(laps / 2) % 6;
    const z = fz + 6 - lane * 2.6 - 2.6 * smoothstep(1.55, 2, half);
    const wheel = 2.28;
    const [a, b] = [height(x - wheel, z), height(x + wheel, z)];
    machine.group.position.set(x, (a + b) / 2 + 0.05, z);
    machine.group.rotation.set(-Math.atan2(a - b, wheel * 2), -Math.PI / 2, 0, "YXZ");
    const roll = ((half < 1 ? half : 2 - half) * length) / COMPACTOR.tipR;
    machine.set({ wheels: [roll, roll, roll, roll], blade: half < 1 ? 0.02 : 0.24 });
    const [tx, tz] = [foot + 18.5, fz - 17];
    const [p, q] = [height(tx + 3, tz), height(tx - 3, tz)];
    tipping!.group.position.set(tx, (p + q) / 2, tz);
    tipping!.group.rotation.set(-Math.atan2(p - q, 6), Math.PI / 2, 0, "YXZ");
  };
  return api;
}
