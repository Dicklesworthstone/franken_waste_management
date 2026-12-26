/**
 * The bottom of a landfill, where the block is cut: what lies under the waste drawn out in steps like the leaves of a
 * drawing board, and the first years' waste standing over it as the things it is made of.
 *
 * The parts are those of 40 CFR 258.40: compacted clay, at least 2 ft of it; a 60 mil (1.5 mm) sheet of HDPE welded
 * from rolls 6.9 m wide; and over that enough drainage to keep leachate less than 30 cm deep. Here the drainage is
 * 0.6 m of washed stone between two needle-punched fabrics, falling to a perforated 8 in DR 11 pipe (219 mm across,
 * 20 mm thick) in every fold of the floor.
 *
 * Metres, in the axes of landfill-ground.ts: the cut is the plane z = 0, the waste is behind it and the steps in front.
 */
import * as THREE from "three";
import { detail, dirtyWater, finish, plantMats, turned, wall } from "./gasplant";
import { clamp01, colourHeap, gravelling, gravelNormal, grime, heapMaterial, Noise3, rng, rockGeometry, rockMaterial, smoothstep, v3 } from "./kit";
import { FOLD, OUTSIDE, type Shape } from "./landfill-ground";
import { atOnce } from "./slowly";
import { makeLitter, type Litter, type LitterKind } from "./waste";

/** How far the steps come out of the cut, and where each part ends on them. */
export const STEP = { clay: 3, sheet: 2.45, seam: 2.18, cushion: 1.92, stone: 1.5, crest: 0.62, filter: 0.95 };
/** Thicknesses: washed stone, clay. */
export const [STONE, CLAY] = [0.6, 0.9];
/** The pipe: outside and inside radius, and how far its middle is under the top of the stone. */
export const DRAIN = { outer: 0.1095, inner: 0.0896, under: 0.3, opened: 1.42 };
/** Round washed stone stands at about this slope: metres up for each metre along. */
const REPOSE = STONE / (STEP.stone - STEP.crest);
/** The stretch that is built stone by stone, each way from the pipe, and how high up the waste is. */
const NEAR = { left: 12, right: 11, high: 6.2 };

/** A year's waste: the level its top has sunk to, the share of its height that is cover soil, and how much of it is there yet, 0 to 1. */
export interface Lift {
  level: number;
  soil: number;
  full: number;
}
export interface Edge {
  group: THREE.Group;
  /** Where the pipe is, along the cut. */
  readonly x: number;
  /** How far below the top of the liner system its clay is, along the cut. */
  under(x: number): number;
  /** Lays the years as they are now, from the first up. */
  lay(lifts: Lift[]): void;
  /** How high the top of a year stands at a place along the cut. */
  top(level: number, x: number): number;
  /** Draws the steps out of the cut, 0 to 1. */
  out(share: number): void;
  tick(dt: number): void;
  dispose(): void;
}

/* ---------- The same noise the cut's shader draws its layers with ---------- */

const fract = (v: number) => v - Math.floor(v);
const hash = (x: number, y: number) => {
  let [a, b] = [fract(x * 0.1031), fract(y * 0.1137)];
  const d = a * (b + 33.33) + b * (a + 33.33);
  [a, b] = [a + d, b + d];
  return fract((a + b) * a);
};
/** `wasteNoise` of waste.ts. */
export function wasteNoise(x: number, y: number) {
  const [i, j] = [Math.floor(x), Math.floor(y)];
  const [u, v] = [x - i, y - j].map((f) => f * f * (3 - 2 * f)) as [number, number];
  const row = (k: number) => hash(i, j + k) + (hash(i + 1, j + k) - hash(i, j + k)) * u;
  return row(0) + (row(1) - row(0)) * v;
}
/** How far below its level a seam between two years has sunk, as the cut's shader has it, `up` metres over the liner. `u` is the shader's own x. */
const sag = (u: number, y: number, up: number) =>
  smoothstep(0, 5, up) *
  (1.3 * (wasteNoise(u * 0.043, y * 0.05) - 0.5) + 0.7 * (wasteNoise(u * 0.15, y * 0.21) - 0.5) + 0.22 * (wasteNoise(u * 0.6, y * 0.9) - 0.5));

/* ---------- Water in the pipe ---------- */

/** What flows part full down a pipe by gravity: Manning's equation, solved for the depth. Metres and seconds. */
export function trickle(flow: number, radius: number, grade: number, rough = 0.01) {
  const at = (depth: number) => {
    const half = Math.acos(1 - depth / radius);
    const area = radius * radius * (half - Math.sin(half) * Math.cos(half));
    const speed = ((area / (2 * radius * half)) ** (2 / 3) * Math.sqrt(grade)) / rough;
    return { depth, speed, area, width: 2 * radius * Math.sin(half) };
  };
  // It carries more the deeper it is, up to nine tenths full.
  let [lo, hi] = [1e-6, 1.8 * radius];
  for (let i = 0; i < 60; i++) {
    const mid = (lo + hi) / 2;
    const w = at(mid);
    if (w.area * w.speed < flow) lo = mid;
    else hi = mid;
  }
  return at(hi);
}

/* ---------- Materials ---------- */

const soil = (color: THREE.ColorRepresentation, o: { rough?: number; bumps?: number; every?: number } = {}) => {
  const normal = gravelNormal().clone();
  normal.repeat.setScalar(1 / (o.every ?? 0.7));
  normal.needsUpdate = true;
  return grime(new THREE.MeshStandardMaterial({ color, roughness: o.rough ?? 1, normalMap: normal, normalScale: new THREE.Vector2(o.bumps ?? 0.6, o.bumps ?? 0.6), side: THREE.DoubleSide }), { scale: 0.7, variation: 2, mudAmount: 1, dustAmount: 0.5 });
};
let looks: Record<"clay" | "sheet" | "weld" | "cushion" | "filter" | "cover", THREE.MeshStandardMaterial> | undefined;
const mats = () =>
  (looks ??= {
    // The clay's colour in the cut's shader.
    clay: soil(new THREE.Color(0.245, 0.17, 0.115), { bumps: 0.1, every: 0.9 }),
    sheet: grime(new THREE.MeshStandardMaterial({ color: "#131415", roughness: 0.38, side: THREE.DoubleSide }), { mudAmount: 0.8, dustAmount: 0.8, scale: 0.5, variation: 0.6 }),
    weld: new THREE.MeshStandardMaterial({ color: "#08090a", roughness: 0.22 }),
    cushion: soil("#a3a49f", { bumps: 0.12, every: 0.09 }),
    filter: soil("#86847a", { bumps: 0.14, every: 0.09 }),
    cover: soil("#86725a", { bumps: 0.16, every: 0.4 }),
  });

/** A strip along the cut: at each x, points from the cut outward. `wear` is how muddy and how dusty each one is. */
function strip(xs: number[], rows: number, at: (x: number, row: number) => [y: number, z: number], wear: (x: number, z: number) => [mud: number, dust: number] = () => [0.1, 0.2]) {
  const n = xs.length;
  const [p, w, uv] = [new Float32Array(n * rows * 3), new Float32Array(n * rows * 3), new Float32Array(n * rows * 2)];
  const index: number[] = [];
  xs.forEach((x, i) => {
    for (let j = 0; j < rows; j++) {
      const k = i * rows + j;
      const [y, z] = at(x, j);
      p.set([x, y, z], k * 3);
      w.set(wear(x, z), k * 3);
      uv.set([x, z - y], k * 2);
      if (i + 1 < n && j + 1 < rows) index.push(k, k + rows, k + 1, k + 1, k + rows, k + rows + 1);
    }
  });
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(p, 3));
  g.setAttribute("wear", new THREE.BufferAttribute(w, 3));
  g.setAttribute("uv", new THREE.BufferAttribute(uv, 2));
  g.setIndex(index);
  g.computeVertexNormals();
  return g;
}

/* ---------- A levelling staff ---------- */

/** Rows of the 3 by 5 digits a staff is printed with, top first. */
const FIGURES: string[][] = [
  ["111", "101", "101", "101", "111"], ["010", "110", "010", "010", "111"], ["111", "001", "111", "100", "111"], ["111", "001", "111", "001", "111"], ["101", "101", "111", "001", "001"],
  ["111", "100", "111", "001", "111"], ["111", "100", "111", "101", "111"], ["111", "001", "010", "010", "010"], ["111", "101", "111", "101", "111"], ["111", "101", "111", "001", "111"],
];
/** The E face of a 4 m staff, a texel to the centimetre: red and black by turns, each E five of them tall, and the decimetre beside it. */
export function staffFace() {
  const [w, h] = [7, 400];
  const d = new Uint8Array(w * h * 4);
  const ink = [[176, 34, 28], [22, 22, 24]];
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const dm = Math.floor(y / 10);
      const cm = y % 10;
      const c = ink[Math.floor(y / 100) % 2]!;
      // Two Es to a decimetre, the lower on the left and the upper on the right of the scale.
      const half = cm < 5 ? 0 : 2;
      const e = x >= half && x < half + 2 && (cm % 5 === 0 || cm % 5 === 2 || cm % 5 === 4 || x === (half ? 3 : 0));
      const row = FIGURES[dm % 10]![4 - (cm - 2)];
      const digit = x >= 4 && cm >= 2 && cm < 7 && row?.[x - 4] === "1";
      d.set([...(e || digit ? c : [236, 235, 228]), 255], (y * w + x) * 4);
    }
  const t = new THREE.DataTexture(d, w, h);
  t.colorSpace = THREE.SRGBColorSpace;
  t.magFilter = THREE.NearestFilter;
  t.minFilter = THREE.LinearMipmapLinearFilter;
  t.generateMipmaps = true;
  t.anisotropy = 8;
  t.needsUpdate = true;
  return t;
}
function staff() {
  const g = new THREE.Group();
  const [w, h, d] = [0.07, 4, 0.028];
  const face = new THREE.MeshStandardMaterial({ map: staffFace(), roughness: 0.45 });
  const metal = new THREE.MeshStandardMaterial({ color: "#b9bcbd", metalness: 0.8, roughness: 0.4 });
  const body = new THREE.BoxGeometry(w, h, d).translate(0, h / 2, 0);
  // Right, left, top, foot, the side in the waste, and the one that is read: that is the side toward −z.
  g.add(new THREE.Mesh(body, [metal, metal, metal, metal, metal, face]));
  g.add(new THREE.Mesh(new THREE.BoxGeometry(w + 0.014, 0.03, d + 0.014).translate(0, 0.015, 0), metal));
  for (const y of [1.36, 2.7]) g.add(new THREE.Mesh(new THREE.BoxGeometry(w + 0.008, 0.02, d + 0.006).translate(0, y, 0.002), metal));
  return g;
}

/* ---------- The edge ---------- */

/** Nothing long or hard goes in the first lift, so that nothing can go through the liner. */
const HARD = new Set<LitterKind>(["timber", "pallet", "tyre", "pail", "cushion"]);
const SELECT = 1.5;

/** `all` is every year as it will lie in the end, which says what is found in which. */
export function* makeEdge(shape: Shape, all: Lift[], { count = 5200, grain = 0.016 } = {}): Generator<void, Edge> {
  const group = new THREE.Group();
  group.name = "edge";
  // The soils' gravel, made ahead of them.
  yield* gravelling();
  const m = mats();
  const r = rng(61);
  const n = new Noise3(29);
  const foot = shape.pit * shape.slope;
  /** The first fold of the floor that is clear of the side slope. */
  const F = -FOLD * Math.ceil((foot + 9) / FOLD);
  const X0 = OUTSIDE - shape.across;
  const [L, R] = [Math.max(X0, F - NEAR.right), F + NEAR.left];
  const floor = (x: number) => shape.base(x, 0);
  /** Where the drainage runs out at the top of the side slope, the sheet comes up to the ground. */
  const under = (x: number) => STONE * smoothstep(0, 2.5, -x);
  const clay = (x: number) => floor(x) - under(x);

  const xs: number[] = [];
  for (let x = X0; x < L; x += 2.5) xs.push(x);
  for (let x = L; x < R; x += 0.09) xs.push(x);
  for (let x = R; x < 0; x += 0.8) xs.push(x);
  xs.push(0);
  const mesh = (g: THREE.BufferGeometry, mat: THREE.Material, to: THREE.Object3D = group) => {
    const x = new THREE.Mesh(g, mat);
    x.castShadow = x.receiveShadow = true;
    x.userData.own = true;
    to.add(x);
    return x;
  };
  const wear = (mud: number, dust: number) => (x: number, z: number): [number, number] => [clamp01(mud + 0.5 * n.noise(x * 0.8, 1, z * 0.8)), clamp01(dust + 0.4 * n.noise(x * 0.5, 7, z * 1.1))];

  /* Clay, rolled smooth, and the sheet on it. Sun on a black sheet makes it longer than its bed, so it lies in wrinkles until it is loaded. */
  // Its front edge turns down over the face, so that no light shows between the two.
  mesh(strip(xs, 6, (x, j) => (j < 5 ? [clay(x) + 0.005 * n.noise(x * 1.5, 0, j), -STEP.clay + (STEP.clay - STEP.sheet + 0.3) * (1 - j / 4)] : [clay(x) - 0.035, -STEP.clay - 0.004]), wear(0.12, 0.3)), m.clay);
  const folds = Array.from({ length: 11 }, (_, i) => ({ x: L + ((i + 0.2 + 0.6 * r()) / 11) * (R - L), high: 0.018 + 0.026 * r(), wide: 0.07 + 0.05 * r(), lean: (r() - 0.5) * 0.35 }));
  const wrinkle = (x: number, z: number) => folds.reduce((s, f) => s + f.high * Math.exp(-(((x - f.x - f.lean * (z + STEP.sheet)) / f.wide) ** 2)), 0) * smoothstep(-STEP.stone + 0.1, -STEP.cushion, z) + 0.004 * n.noise(x * 0.9, 3, z * 2);
  const sheet = (x: number, z: number) => clay(x) + 0.008 + wrinkle(x, z);
  const ragged = (seed: number, by: number) => (x: number) => by * (n.noise(x * 0.45, seed, 0) + 0.5 * n.noise(x * 1.9, seed, 2));
  mesh(strip(xs, 12, (x, j) => { const z = -STEP.sheet + 0.95 * (1 - j / 11); return [sheet(x, z), z]; }, wear(0.16, 0.34)), m.sheet);
  // The next roll laps it by 100 mm and is welded to it along two tracks, with a channel between them that is pumped up to test the weld.
  const lap = (x: number, z: number, lift: number) => sheet(x, z) + lift;
  mesh(strip(xs, 5, (x, j) => { const z = -STEP.seam + 0.16 * (1 - j / 4); return [lap(x, z, j > 3 ? 0.006 + 0.005 * (0.5 + n.noise(x * 2.3, 11, 0)) : 0.004), z]; }, wear(0.1, 0.24)), m.sheet);
  for (const z of [-STEP.seam + 0.035, -STEP.seam + 0.065]) mesh(strip(xs.filter((x) => x >= L && x <= R), 2, (x, j) => [lap(x, z, 0.0065), z + 0.012 * (1 - j)]), m.weld);
  yield;

  /* The cushion that keeps the stone off the sheet. */
  const hem = ragged(5, 0.07);
  mesh(strip(xs, 9, (x, j) => { const z = -STEP.cushion - hem(x) + (0.62 + hem(x)) * (1 - j / 8); return [sheet(x, z) + 0.007 + (j === 8 ? 0.012 * Math.max(0, n.noise(x * 1.4, 21, 0)) : 0), z]; }, wear(0.2, 0.3)), m.cushion);

  /* Stone: a bank at the slope it stands at, and a bed for the pipe that runs out from under it. */
  const sole = STONE - DRAIN.under - DRAIN.outer * 0.55;
  const bank = (x: number, z: number) => {
    const main = z > -STEP.crest ? STONE : STONE - REPOSE * (-STEP.crest - z);
    const bed = Math.min(sole, sole - REPOSE * (Math.abs(x - F) - 0.17)) * smoothstep(-STEP.sheet + 0.05, -STEP.sheet + 0.45, z);
    return Math.max(0, main, bed) * (under(x) / STONE);
  };
  const bankMesh = (() => {
    const cols = xs.filter((x) => x <= 0);
    const rows = 26;
    const g = strip(cols, rows, (x, j) => {
      const z = -(STEP.sheet - 0.02) * (j / (rows - 1)) + 0.1 * (1 - j / (rows - 1));
      const h = bank(x, z);
      const near = x > L && x < R ? 0.03 : 0;
      return [clay(x) + (h > 0.01 ? h - near + 0.02 * n.noise(x * 6, 4, z * 6) : -0.05), z];
    });
    colourHeap(g, ["#6b665b", "#7a7467", "#5d584f"], 4, 0.9);
    return g;
  })();
  mesh(bankMesh, heapMaterial("washed"));
  yield;
  const [Y, end] = [floor(F) - DRAIN.under, -STEP.clay - 0.06];
  const stones: THREE.Matrix4[][] = [[], [], [], []];
  const fine: THREE.Matrix4[][] = [[], [], []];
  const [q, e] = [new THREE.Quaternion(), new THREE.Euler()];
  for (let i = 0; i < 27000; i++) {
    const x = F + (r() + r() - 1) * (R - L) * 0.5 + (R + L) / 2 - F;
    const z = -0.84 - r() * (STEP.sheet - 0.84);
    const h = bank(x, z);
    // One in a few hundred has rolled to the foot of the bank and out on to the fabric.
    const loose = h < 0.012;
    if (x < L || x > R || (loose && r() > 0.012)) continue;
    // None in the pipe, nor where it lies.
    if (Math.hypot(x - F, clay(x) + h - Y) < DRAIN.outer + 0.028 || (Math.abs(x - F) < DRAIN.outer + 0.02 && z < -DRAIN.opened + 0.2 && clay(x) + h > Y - DRAIN.outer)) continue;
    const s = 0.032 + 0.032 * r() ** 1.7;
    e.set(r() * 6.3, r() * 6.3, r() * 6.3);
    const at = v3(x, loose ? sheet(x, z) + 0.007 + s * 0.3 : clay(x) + h + (r() - 0.35) * 0.024, z);
    const mat = new THREE.Matrix4().compose(at, q.setFromEuler(e), v3(s * 1.15, s, s));
    if (Math.abs(x - F) < 4.5) stones[Math.floor(r() * 4)]!.push(mat);
    else fine[Math.floor(r() * 3)]!.push(mat);
  }
  const tones = ["#a8a294", "#8f8a7f", "#c0b9a9", "#77736a", "#9d907b", "#6d6a66"].map((c) => new THREE.Color(c));
  for (const [list, detail_, from] of [[stones, 1, 9], [fine, 0, 15]] as const)
    list.forEach((mm, k) => {
      const im = new THREE.InstancedMesh(rockGeometry(k + from, detail_), rockMaterial(), mm.length);
      mm.forEach((x, i) => {
        im.setMatrixAt(i, x);
        im.setColorAt(i, tones[(i * 7 + k) % tones.length]!);
      });
      im.castShadow = im.receiveShadow = true;
      im.computeBoundingSphere();
      group.add(im);
    });
  yield;

  /* The filter over the stone, with the waste on it. Its edge hangs down the bank. */
  const edge = ragged(9, 0.09);
  const lie = (x: number, z: number) => clay(x) + bank(x, z) + 0.022 + 0.012 * n.noise(x * 2.2, 13, z * 3);
  mesh(strip(xs, 12, (x, j) => { const z = 0.12 - (0.12 + STEP.filter + edge(x)) * (j / 11); return [lie(x, z), z]; }, wear(0.34, 0.4)), m.filter);

  /* The pipe, whole under the stone and opened along its top where it runs out over the steps. */
  const drain = new THREE.Group();
  detail(true, () => {
    turned(drain, plantMats.hdpe(), wall(DRAIN.inner, DRAIN.outer, -DRAIN.opened, 0.3), { axis: "z", seg: 44 });
    turned(drain, plantMats.hdpe(), wall(DRAIN.inner, DRAIN.outer, end, -DRAIN.opened), { axis: "z", seg: 44, from: Math.PI - 0.1, sweep: Math.PI + 0.2, cut: plantMats.cut() });
  });
  finish(drain, { mud: 0.25, dust: 0.3 });
  drain.traverse((x) => (x.castShadow = x.receiveShadow = true));
  drain.position.set(F, Y, 0);
  group.add(drain);
  // Half-inch holes in four rows round the lower half, five inches apart.
  const rows = [-68, -34, 34, 68].map((a) => ((a - 90) * Math.PI) / 180);
  const pitch = 0.127;
  const each = Math.floor((-0.9 - end) / pitch);
  const holes = new THREE.InstancedMesh(new THREE.CircleGeometry(0.0064, 12), new THREE.MeshBasicMaterial({ color: "#020202", side: THREE.DoubleSide }), rows.length * each * 2);
  let k = 0;
  for (const a of rows)
    for (let i = 0; i < each; i++)
      for (const rad of [DRAIN.outer + 0.0008, DRAIN.inner - 0.0008]) {
        const out = v3(Math.cos(a), Math.sin(a), 0);
        holes.setMatrixAt(k++, new THREE.Matrix4().compose(v3(F, Y, end + (i + 0.5) * pitch).addScaledVector(out, rad), q.setFromUnitVectors(v3(0, 0, 1), out), v3(1, 1, 1)));
      }
  holes.computeBoundingSphere();
  group.add(holes);
  /*
   * What gets through the waste to this pipe: a tenth of a metre of rain a year, an ordinary figure for a covered
   * landfill in a wet state, over the strip between two pipes from here to the far side. The pipe falls 1 in 100.
   */
  const flow = (0.1 * FOLD * 2 * shape.half) / 31_557_600;
  const run = trickle(flow, DRAIN.inner, 0.01);
  const ripples = gravelNormal().clone();
  ripples.repeat.set(1 / 0.2, 1 / 0.34);
  ripples.needsUpdate = true;
  const water = dirtyWater.clone();
  water.normalMap = ripples;
  water.normalScale = new THREE.Vector2(0.16, 0.16);
  const film = new THREE.PlaneGeometry(run.width, -DRAIN.opened - end, 1, 1).rotateX(-Math.PI / 2);
  const uv = film.getAttribute("uv");
  const lying = film.getAttribute("position");
  for (let i = 0; i < uv.count; i++) uv.setXY(i, lying.getX(i), lying.getZ(i));
  const stream = mesh(film, water);
  stream.castShadow = false;
  stream.position.set(F, Y - DRAIN.inner + run.depth, (end - DRAIN.opened) / 2);
  yield;

  /* The waste, thing by thing, and the soil spread over each year of it. */
  const span = R - L;
  const kinds = { bag: 6, torn: 17, film: 9, scrap: 66, box: 3, card: 12, cloth: 6, bottle: 5, can: 3, pail: 0.3, tyre: 0.2, timber: 2.4, pallet: 0.12, cushion: 0.5 };
  const litter: Litter = makeLitter(count, 17, { kinds, dirt: 1.3, grain, scale: 0.8 });
  group.add(litter.group);
  yield;
  const EVERY = 0.15;
  const cols = Array.from({ length: Math.floor(span / EVERY) + 1 }, (_, i) => {
    const x = L + i * EVERY;
    return { x, k: 1 + shape.lean * shape.inward(x, 0), tilt: shape.deck(x, 0), floor: floor(x) };
  });
  /** Where a level lies at a place, sagging as the cut is drawn. `from` is where it was found last, to save looking again. */
  const place = (level: number, c: (typeof cols)[number], from?: number) => {
    const flat = level * c.k + c.tilt;
    let y = from ?? flat;
    for (let i = from === undefined ? 5 : 1; i; i--) y = flat - sag(-c.x, y, y - c.floor);
    return y;
  };
  const top = (level: number, x: number) => Math.max(floor(x), place(level, { x, k: 1 + shape.lean * shape.inward(x, 0), tilt: shape.deck(x, 0), floor: floor(x) }));
  /** The years that are seen here, and the lines between them: the first is the floor. */
  const mid = cols[Math.floor(cols.length / 2)]!;
  const YEARS = Math.max(1, all.filter((l) => place(l.level, mid) < mid.floor + NEAR.high + 1).length);
  const lines = Array.from({ length: YEARS + 1 }, (_, y) => Float64Array.from(cols, (c) => (y ? Number.NaN : c.floor)));
  const line = (lifts: Lift[]) => {
    for (let y = 1; y <= YEARS; y++) {
      const [now, below] = [lines[y]!, lines[y - 1]!];
      const l = lifts[y - 1];
      cols.forEach((c, i) => (now[i] = l ? Math.max(below[i]!, place(l.level, c, now[i]! > below[i]! ? now[i] : undefined)) : below[i]!));
    }
  };
  const reading = (y: number, x: number) => {
    const t = Math.min(cols.length - 1.001, Math.max(0, (x - L) / EVERY));
    const i = Math.floor(t);
    return lines[y]![i]! + (lines[y]![i + 1]! - lines[y]![i]!) * (t - i);
  };
  line(all);
  const things = Array.from({ length: count }, (_, i) => {
    // Most of them near the pipe, where the camera stands.
    const x = L + 0.4 + (0.5 + 0.5 * (r() + r() - 1) * (r() < 0.75 ? 0.72 : 1)) * (span - 0.8);
    const hard = HARD.has(litter.kind(i));
    const high = floor(x) + (hard ? SELECT + r() * (NEAR.high - SELECT) : r() ** 0.92 * NEAR.high);
    let lift = 0;
    while (lift < YEARS && reading(lift + 1, x) < high) lift++;
    const low = reading(lift, x);
    const waste = lift < YEARS ? (reading(lift + 1, x) - low) * (1 - all[lift]!.soil) : 0;
    const big = Math.min(0.6, litter.reach(i));
    return {
      x,
      // What hangs out of the face droops, the more the farther it hangs.
      z: 0.05 + big * 0.5 - r() * (0.1 + big * 0.36),
      normal: v3((r() - 0.5) * 0.3, 1, -(0.1 + r() ** 1.7 * 1.25)).normalize(),
      yaw: r() * 6.3,
      crush: 0.72 + 0.26 * r(),
      big,
      lift,
      /** How far up its year's waste it lies. */
      share: waste > 0.01 ? clamp01((high - low) / waste) : 2,
    };
  });

  /* A year's cover: a ledge of soil that stands out of the cut a little, clods and all. One strip holds all the years. */
  const LEDGE = 6;
  const cover = mesh(strip(Array.from({ length: cols.length * YEARS }, (_, i) => i), LEDGE, () => [0, 0], () => [0.25, 0.3]), m.cover);
  cover.frustumCulled = false;
  {
    // The quads that would join one year to the next go.
    const index = cover.geometry.index!;
    const kept: number[] = [];
    for (let i = 0; i < index.count; i += 6) if (Math.floor(index.getX(i) / LEDGE) % cols.length !== cols.length - 1) for (let j = 0; j < 6; j++) kept.push(index.getX(i + j));
    cover.geometry.setIndex(kept);
  }
  const rough = Array.from({ length: YEARS }, (_, y) => cols.map(({ x }) => [0.004 + 0.022 * n.noise(x * 0.9, y * 3.1, 0) + 0.018 * n.noise(x * 6.7, y * 3.1, 5), 0.7 * n.noise(x * 0.5, y * 5.3, 9) + 0.6 * n.noise(x * 2.3, y * 5.3, 3)] as const));
  // Clods that have broken out of it lie along it, and some have gone down over the waste below.
  const clods = Array.from({ length: YEARS * 210 }, (_, i) => {
    const x = L + 0.2 + (0.5 + 0.5 * (r() + r() - 1)) * (span - 0.4);
    const s = 0.018 + 0.075 * r() ** 2.6;
    const fell = r() < 0.4 ? r() ** 2 * 0.2 : 0;
    return { x, y: i % YEARS, down: r(), fell, z: 0.005 - r() * 0.045 - fell * 0.35, turn: new THREE.Quaternion().setFromEuler(new THREE.Euler(r() * 6.3, r() * 6.3, r() * 6.3)), size: v3(s * 1.2, s, s) };
  });
  const crumbs = new THREE.InstancedMesh(rockGeometry(3, 1), rockMaterial("#8d7759", "#a08a6a"), clods.length);
  crumbs.castShadow = crumbs.receiveShadow = true;
  crumbs.frustumCulled = false;
  group.add(crumbs);
  const put = new THREE.Matrix4();
  const nothing = v3(0, 0, 0);
  const up = v3(0, 1, 0);
  const seen = new Float32Array(YEARS).fill(Number.NaN);
  let shown = -1;
  const lay = (lifts: Lift[]) => {
    const list = lifts.slice(0, YEARS);
    if (list.length === shown && list.every((l, i) => Math.abs(l.level - seen[i]!) < 0.002)) return;
    shown = list.length;
    list.forEach((l, i) => (seen[i] = l.level));
    line(list);
    const P = cover.geometry.getAttribute("position") as THREE.BufferAttribute;
    const U = cover.geometry.getAttribute("uv") as THREE.BufferAttribute;
    for (let y = 0; y < YEARS; y++) {
      const l = list[y];
      cols.forEach(({ x, floor: f }, i) => {
        const [out, thick] = rough[y]![i]!;
        const up = lines[y + 1]![i]!;
        const t = l && up - f < NEAR.high ? Math.max(0, (up - lines[y]![i]!) * l.soil * (1 + thick)) : 0;
        const d = t > 0.004 ? Math.max(0.004, out) * Math.min(1, t / 0.05) : 0;
        const at = [up, 0.06, up, -d * 0.8, up - t * 0.12, -d, up - t * 0.55, -d * (0.72 + thick * 0.2), up - t * 0.96, -d * 0.5, up - t, 0.06];
        for (let j = 0; j < LEDGE; j++) {
          const c = (y * cols.length + i) * LEDGE + j;
          P.setXYZ(c, x, at[j * 2]!, at[j * 2 + 1]!);
          U.setXY(c, x, at[j * 2]! + at[j * 2 + 1]!);
        }
      });
    }
    P.needsUpdate = U.needsUpdate = true;
    cover.geometry.computeVertexNormals();

    clods.forEach((k, i) => {
      const l = list[k.y];
      const [low, high] = [reading(k.y, k.x), reading(k.y + 1, k.x)];
      const thick = l && high - floor(k.x) < NEAR.high ? (high - low) * l.soil : 0;
      crumbs.setMatrixAt(i, put.compose(v3(k.x, high - k.down * thick * 1.2 - k.fell, k.z), k.turn, thick > 0.01 ? k.size : nothing));
    });
    crumbs.instanceMatrix.needsUpdate = true;
    things.forEach((t, i) => {
      const l = list[t.lift];
      if (!l || t.share > l.full) return litter.hide(i);
      const [low, high] = [reading(t.lift, t.x), reading(t.lift + 1, t.x)];
      const y = low + 0.03 + (t.share / l.full) * Math.max(0, (high - low) * (1 - l.soil) - 0.05);
      // Near the top it lies as the compactor left it, with nothing standing up out of the deck.
      const flat = clamp01(1.25 - (reading(list.length, t.x) - y) / (0.8 * t.big + 0.1));
      litter.lay(i, { x: t.x, y, z: t.z + flat * 0.4 * t.big, normal: flat ? t.normal.clone().lerp(up, flat).normalize() : t.normal, yaw: t.yaw, crush: t.crush, sink: 0.4 });
    });
    litter.flush();
  };

  /* Four metres of staff stood against it, to read the years off. */
  const rod = staff();
  rod.position.set(F - 1.55, lie(F - 1.55, -0.68) + 0.004, -0.68);
  rod.rotation.set(0.05, 0, 0.012);
  rod.traverse((x) => (x.castShadow = x.receiveShadow = true));
  group.add(rod);

  return {
    group,
    x: F,
    under,
    lay,
    top,
    out(share) {
      group.scale.z = Math.max(0.001, share);
      group.visible = share > 0;
    },
    tick(dt) {
      ripples.offset.y = (ripples.offset.y + (run.speed * dt) / 0.34) % 1;
    },
    dispose() {
      litter.dispose();
      group.traverse((x) => {
        if (x instanceof THREE.InstancedMesh) x.dispose();
        if (x instanceof THREE.Mesh && x.userData.own) x.geometry.dispose();
      });
      water.dispose();
      ripples.dispose();
      rod.traverse((x) => {
        if (!(x instanceof THREE.Mesh)) return;
        x.geometry.dispose();
        for (const mat of [x.material].flat() as THREE.MeshStandardMaterial[]) (mat.map?.dispose(), mat.dispose());
      });
    },
  };
}

/* ---------- For src/studio.ts ---------- */

/** `option` is how many years are in, out of twelve. */
export async function exhibit(option: string, renderer: THREE.WebGLRenderer) {
  const { makeBlock, shapeOf } = await import("./landfill-ground");
  const { prepareWaste } = await import("./waste");
  await prepareWaste(renderer);
  const shape = shapeOf({ area: 400_639, volume: 11_913_429 });
  const block = makeBlock(shape, {});
  const years = Number(option || 12);
  const lifts = Array.from({ length: 12 }, (_, i) => ({ level: shape.low + 1 + (i + 1) * 0.55, soil: 0.12, full: 1 }));
  const edge = atOnce(makeEdge(shape, lifts));
  edge.lay(lifts.slice(0, years));
  block.apron(STEP.clay, edge.under);
  block.near(1);
  block.set(lifts[years - 1]!.level, false);
  const pic = block.strata.image.data as Uint8Array;
  for (let i = 0; i < pic.length; i += 8) pic.set([150, 110, 70, 255, 20, 0, 0, 255], i);
  block.strata.needsUpdate = true;
  const inner = new THREE.Group();
  inner.add(block.group, edge.group);
  inner.position.set(-edge.x, -shape.base(edge.x, 0), 0);
  // The cut faces +x, as it does on the page.
  const object = new THREE.Group();
  object.add(inner);
  object.rotation.y = -Math.PI / 2;
  return { object, at: (t: number) => edge.tick(t), grounded: true, reach: 9 };
}
