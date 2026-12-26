/**
 * The yard at the foot of a landfill, at true size: the leachate tank inside its containment, the rack that loads tankers
 * from it, the lane they drive, and the fence round the gas plant. The plan itself is `YARD` in models/landfill-ground.ts.
 *
 * The lane is laid out for the trailer. Its axles roll along a line of straights and eased bends, and the kingpin is always
 * one wheelbase ahead of them along the trailer, so the tractor swings wide of every corner as a driver has to, and the
 * trailer stands straight under the loading arm.
 *
 * Fence: ASTM F567 lets line posts stand no more than 10 ft apart. The rest is ordinary commercial fence and not from a
 * drawing: 7 ft of 2 in, 9 gauge fabric, 2 3/8 in line posts and 2 7/8 in terminals, a top rail, and three strands of
 * barbed wire on arms that lean out.
 *
 * Metres, y up, in the axes of the landfill's block.
 */
import * as THREE from "three";
import { detailing, finish, finishing, pipe, plantMats } from "./gasplant";
import { bar, cyl, mats, node, v3 } from "./kit";
import { makeBlock, shapeOf, YARD } from "./landfill-ground";
import { racking, tanking } from "./leachate";
import { atOnce } from "./slowly";
import { TANKER } from "./trailer";
import { TRACTOR } from "./truck";

/* ---------- The lane ---------- */

/** A corner of the lane, and how tightly the axles turn there: radius, and the metres over which the wheel is turned. */
type Corner = [x: number, z: number, radius?: number, ease?: number];
export interface Along {
  x: number;
  z: number;
  /** The way it points. */
  tx: number;
  tz: number;
}

/** A line through corners, straight between them. Each bend eases into its curve and out of it, so no wheel turns at once. */
export function eased(corners: Corner[], step = 0.25): Along[] {
  const out: Along[] = [];
  const [first, last] = [corners[0]!, corners.at(-1)!];
  let [x, z] = [first[0], first[1]];
  const straight = (to: [number, number], ux: number, uz: number) => {
    const far = Math.hypot(to[0] - x, to[1] - z);
    if ((to[0] - x) * ux + (to[1] - z) * uz < 0) throw new Error(`the bend that starts at ${to} runs into the one before it`);
    const [tx, tz] = [(to[0] - x) / far, (to[1] - z) / far];
    const n = Math.max(1, Math.round(far / step));
    for (let i = 0; i < n; i++) out.push({ x: x + (tx * far * i) / n, z: z + (tz * far * i) / n, tx, tz });
    [x, z] = to;
  };
  for (let k = 1; k + 1 < corners.length; k++) {
    const [a, b, c] = [corners[k - 1]!, corners[k]!, corners[k + 1]!];
    const [, , radius = 9.5, ease = 5] = b;
    const unit = (p: Corner, q: Corner) => {
      const m = Math.hypot(q[0] - p[0], q[1] - p[1]);
      return [(q[0] - p[0]) / m, (q[1] - p[1]) / m] as const;
    };
    const [[ux, uz], [wx, wz]] = [unit(a, b), unit(b, c)];
    const by = Math.atan2(ux * wz - uz * wx, ux * wx + uz * wz);
    // Curvature rises smoothly over `ease`, holds, and falls the same way. A slight bend never reaches the full curve.
    const most = Math.min(1 / radius, Math.abs(by) / ease);
    const long = Math.abs(by) / most + ease;
    const n = Math.ceil(long / step);
    const ds = long / n;
    const curve = (s: number) => {
      const t = Math.min(1, Math.min(s, long - s) / ease);
      return most * t * t * (3 - 2 * t);
    };
    // Drawn along x first, then turned to stand between its two straights.
    const local: [along: number, aside: number, yaw: number][] = [[0, 0, 0]];
    let [p, q, yaw] = [0, 0, 0];
    for (let i = 0; i < n; i++) {
      const mid = yaw + (curve((i + 0.25) * ds) * ds) / 2;
      p += Math.cos(mid) * ds;
      q += Math.sin(mid) * ds;
      yaw += curve((i + 0.5) * ds) * ds;
      local.push([p, q, yaw]);
    }
    const back = q / Math.sin(yaw);
    const side = Math.sign(by);
    straight([b[0] - ux * back, b[1] - uz * back], ux, uz);
    const [ox, oz] = [x, z];
    for (const [i, [f, g, h]] of local.entries()) {
      const at = { x: ox + ux * f - uz * g * side, z: oz + uz * f + ux * g * side, tx: ux * Math.cos(h) - uz * Math.sin(h) * side, tz: uz * Math.cos(h) + ux * Math.sin(h) * side };
      [x, z] = [at.x, at.z];
      if (i < n) out.push(at);
    }
  }
  const end = out.at(-1)!;
  straight([last[0], last[1]], end.tx, end.tz);
  out.push({ x, z, tx: out.at(-1)!.tx, tz: out.at(-1)!.tz });
  return out;
}

/** From the trailer's axles to the point of the tractor its place is given by, which is the middle of the tandem. */
export const PULL = -TANKER.tandem - TRACTOR.kingpinZ;
/** Where the axles stop, so that the hatch is under the arm. */
const HATCH = YARD.lane.hold - TANKER.tandem + TANKER.manway;

/** The way through the yard for a trailer's axles, from one lane of the perimeter road and back to the other. */
export const LANE = (() => {
  const { x: [x0, x1], z: [z0, z1], radius, ease } = YARD.lane;
  const [[ax, az], [bx, bz]] = YARD.enter;
  return eased([[ax, az + 12], [ax, az, 20, 10], [bx, bz, 20, 10], [x0, z0, radius, ease], [x1, z0, radius, ease], [x1, z1, radius, ease], [YARD.leave, z1, radius, ease], [YARD.leave, z1 + 18]]);
})();
/** The line the tractor drives to pull them along it, and where it stands while it loads. */
export const tankerWay = (): { line: [x: number, z: number][]; stop: [x: number, z: number] } => ({
  line: LANE.filter((_, i) => i % 4 === 0).map((p) => [p.x + p.tx * PULL, p.z + p.tz * PULL]),
  stop: [YARD.lane.x[1], YARD.lane.hold + PULL],
});

/* ---------- The fence ---------- */

const [INCH, FOOT] = [0.0254, 0.3048];
export const FENCE = { fabric: 7 * FOOT, apart: 10 * FOOT, mesh: 2 * INCH, wire: 0.148 * INCH, line: 1.1875 * INCH, end: 1.4375 * INCH, rail: 0.83 * INCH, gate: 6 } as const;

/** One diamond of the fabric. Its smaller copies average to how much of the view the wire covers. */
let woven: THREE.DataTexture | undefined;
function fabric() {
  if (!woven) {
    const N = 64;
    const px = new Uint8Array(N * N * 4);
    // Across the wires the pattern repeats every 2 in, which is every 2√2 in along the ground.
    const half = FENCE.wire / FENCE.mesh / 2;
    for (let j = 0; j < N; j++)
      for (let i = 0; i < N; i++) {
        const [u, v] = [(i + 0.5) / N, (j + 0.5) / N];
        const near = Math.min(...[u + v, u - v + 1].map((t) => Math.abs(t - Math.round(t))));
        const on = Math.min(1, Math.max(0, (half - near) * N * 0.7 + 0.5));
        px.set([255, 255, 255, on * 255], (j * N + i) * 4);
      }
    woven = new THREE.DataTexture(px, N, N);
    woven.wrapS = woven.wrapT = THREE.RepeatWrapping;
    woven.generateMipmaps = true;
    woven.minFilter = THREE.LinearMipmapLinearFilter;
    woven.magFilter = THREE.LinearFilter;
    woven.anisotropy = 8;
    woven.needsUpdate = true;
  }
  return woven;
}

/** A chain-link fence round a rectangle, with a double gate in the middle of the side at the greater z. */
export function makeFence(o: { x: readonly [number, number]; z: readonly [number, number] }) {
  const group = new THREE.Group();
  group.name = "fence";
  const steel = new THREE.Group();
  const galv = mats.galv();
  const h = FENCE.fabric;
  const [[x0, x1], [z0, z1]] = [o.x, o.z];
  const mid = (x0 + x1) / 2;
  const posts: { x: number; z: number; end: boolean }[] = [];
  const [pos, uv, idx]: [number[], number[], number[]] = [[], [], []];
  const tile = FENCE.mesh * Math.SQRT2;
  const panel = (a: THREE.Vector3, b: THREE.Vector3, low: number, high: number) => {
    const n = pos.length / 3;
    const long = Math.hypot(b.x - a.x, b.z - a.z);
    pos.push(a.x, a.y + low, a.z, b.x, b.y + low, b.z, b.x, b.y + high, b.z, a.x, a.y + high, a.z);
    uv.push(0, low / tile, long / tile, low / tile, long / tile, high / tile, 0, high / tile);
    idx.push(n, n + 1, n + 2, n, n + 2, n + 3);
  };
  const strand = (a: THREE.Vector3, b: THREE.Vector3, r: number) => bar(steel, galv, a, b, r, 4);
  const side = (a: [number, number], b: [number, number]) => {
    const long = Math.hypot(b[0] - a[0], b[1] - a[1]);
    const n = Math.ceil(long / FENCE.apart - 1e-9);
    // Out from the plot, to the right of the way round it.
    const [ox, oz] = [(b[1] - a[1]) / long, -(b[0] - a[0]) / long];
    const at = Array.from({ length: n + 1 }, (_, i) => {
      const [x, z] = [a[0] + ((b[0] - a[0]) * i) / n, a[1] + ((b[1] - a[1]) * i) / n];
      return v3(x, 0, z);
    });
    at.forEach((p, i) => {
      const end = i === 0 || i === n;
      if (!posts.some((q) => Math.hypot(q.x - p.x, q.z - p.z) < 0.01)) {
        posts.push({ x: p.x, z: p.z, end });
        const r = end ? FENCE.end : FENCE.line;
        cyl(steel, galv, r, h + 0.1, p.x, p.y + h / 2 + 0.03, p.z, { seg: 10 });
        cyl(steel, mats.concrete(), 0.15, 0.06, p.x, p.y + 0.01, p.z, { seg: 12 });
      }
      bar(steel, galv, p.clone().setY(p.y + h + 0.02), v3(p.x + ox * 0.26, p.y + h + 0.28, p.z + oz * 0.26), 0.014, 5);
      if (!i) return;
      const q = at[i - 1]!;
      panel(q, p, 0.05, h);
      bar(steel, galv, q.clone().setY(q.y + h), p.clone().setY(p.y + h), FENCE.rail, 7);
      strand(q.clone().setY(q.y + 0.06), p.clone().setY(p.y + 0.06), 0.0025);
      for (const f of [0.34, 0.67, 1]) {
        const lift = (u: THREE.Vector3) => v3(u.x + ox * 0.26 * f, u.y + h + 0.02 + 0.26 * f, u.z + oz * 0.26 * f);
        strand(lift(q), lift(p), 0.003);
      }
    });
  };
  const [g0, g1] = [mid - FENCE.gate / 2, mid + FENCE.gate / 2];
  // Round it one way, so that the arms all lean out.
  side([g0, z1], [x0, z1]);
  side([x0, z1], [x0, z0]);
  side([x0, z0], [x1, z0]);
  side([x1, z0], [x1, z1]);
  side([x1, z1], [g1, z1]);
  // Two leaves, shut, with a chain between them.
  for (const [a, b] of [[g0 + 0.07, mid - 0.04], [mid + 0.04, g1 - 0.07]] as const) {
    const [p, q] = [v3(a, 0, z1), v3(b, 0, z1)];
    const up = (u: THREE.Vector3, k: number) => u.clone().setY(u.y + k);
    for (const k of [0.1, h * 0.55, h]) bar(steel, galv, up(p, k), up(q, k), 0.024, 7);
    for (const u of [p, q]) bar(steel, galv, up(u, 0.1), up(u, h), 0.024, 7);
    bar(steel, galv, up(p, h), up(q, 0.1), 0.006, 5);
    panel(p, q, 0.1, h);
  }
  bar(steel, mats.steel(), v3(mid - 0.09, 1.15, z1 + 0.03), v3(mid + 0.09, 1.08, z1 + 0.03), 0.012, 5);
  group.add(finish(steel, { mudTop: 0.5, mudBottom: 0, mud: 0.4, dust: 0.3 }));
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
  g.setIndex(idx);
  g.computeVertexNormals();
  const cloth = new THREE.Mesh(g, new THREE.MeshStandardMaterial({ color: "#9da2a0", metalness: 0.5, roughness: 0.55, map: fabric(), transparent: true, depthWrite: false, side: THREE.DoubleSide }));
  cloth.name = "fabric";
  group.add(cloth);
  return { group, posts };
}

/* ---------- All of it ---------- */

export interface Yard {
  group: THREE.Group;
  /** The tank, the rack and the pipes: what may be merged to draw it from far off. */
  works: THREE.Group;
  /** The loading arm, 0 parked to 1 in the tanker's hatch. */
  set(s: { arm: number }): void;
  /** Where the arm comes down, in the yard's axes. */
  hatch: THREE.Vector3;
}

export function makeYard(o: { light?: boolean; fence?: boolean } = {}): Yard {
  return atOnce(yarding(o));
}
/** Built in steps, for a page that has something else to do: the tank, the rack, then the rest (60 ms on a phone at once). */
export function* yarding(o: { light?: boolean; fence?: boolean } = {}): Generator<void, Yard> {
  return yield* detailing(!o.light, yardSteps(o));
}
function* yardSteps(o: { light?: boolean; fence?: boolean }): Generator<void, Yard> {
  const group = new THREE.Group();
  group.name = "yard";
  const works = new THREE.Group();
  group.add(works);
  const tank = yield* tanking({ light: o.light });
  tank.group.position.set(YARD.tank.x, 0, YARD.tank.z);
  tank.group.rotation.y = Math.PI / 2;
  yield;
  const rack = yield* racking({ light: o.light });
  // Its arm reaches along +z and hangs a little to one side, so it is placed by where that comes down.
  rack.group.rotation.y = Math.PI / 2;
  rack.group.position.set(YARD.lane.x[1] - rack.ports.hatch.z, 0, HATCH + rack.ports.hatch.x);
  works.add(tank.group, rack.group);
  for (const g of [tank.group, rack.group]) g.updateMatrixWorld(true);
  yield;
  /* Lines run underground from one to the next, below the frost and the trucks. */
  const lines = new THREE.Group();
  const buried = (from: THREE.Group, port: { at: THREE.Vector3; dir: THREE.Vector3 }, into: boolean) => {
    const at = port.at.clone().applyMatrix4(from.matrix);
    const dir = port.dir.clone().transformDirection(from.matrix).multiplyScalar(into ? -1 : 1);
    const over = at.clone().addScaledVector(dir, 0.55);
    pipe(lines, plantMats.hdpe(), [at, over, over.clone().setY(-0.5)], 0.057, { bend: 0.16, weld: false });
    return over;
  };
  const spots = [buried(tank.group, tank.ports.outlet, false), buried(tank.group, tank.ports.inlet, false), buried(rack.group, rack.ports.inlet, true)];
  // Bollards wherever a line comes up beside the lane.
  for (const s of [spots[0]!, spots[2]!]) for (const dz of [-0.6, 0.6]) {
    const b = node(lines, s.x + 0.55, 0, s.z + dz);
    cyl(b, plantMats.handrail(), 0.084, 1.1, 0, 0.55, 0, { seg: 14 });
    cyl(b, plantMats.handrail(), 0.06, 0.06, 0, 1.12, 0, { seg: 14 });
  }
  works.add(yield* finishing(lines, { mudTop: 0.5, mudBottom: 0, mud: 0.5, dust: 0.4 }));
  yield;
  if (o.fence !== false) group.add(makeFence(YARD.fence).group);
  const hatch = rack.ports.hatch.clone().applyMatrix4(rack.group.matrix);
  return { group, works, set: ({ arm }) => rack.set({ arm }), hatch };
}

/** For src/studio.ts: the yard on its own ground. `far` is as the page has it. */
export function exhibit(option: string) {
  const shape = shapeOf({ area: 400_000, volume: 12e6 });
  const block = makeBlock(shape, { gas: true });
  block.set(shape.levelAt(1), false);
  const y = makeYard({ light: option.includes("far") });
  y.set({ arm: option.includes("arm") ? 1 : 0 });
  y.group.position.y = shape.final(YARD.tank.x, YARD.tank.z);
  const all = new THREE.Group();
  all.add(block.group, y.group);
  return { object: all, reach: 60, grounded: false };
}
