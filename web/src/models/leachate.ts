/**
 * Leachate, from the bottom of the cell to the truck: a side-slope riser with its pump, a bolted steel tank inside a
 * containment wall, and a loading rack. None of it wears a maker's name.
 *
 * Sizes and where they come from:
 *  - Tank: 29 ft 8 5/8 in across in two rings of staves, 16 ft 1 in to the eave. That is the bolted size the API 12B
 *    tables and the Navy Steelworker manual give for tanks of a few thousand barrels; 20 staves a ring keeps the 4 2/3 ft
 *    stave of the 37-stave, 55 ft tank. It holds 316 m³, about 83,000 gallons.
 *  - Containment: sized here by the common rule of the whole tank and a tenth more. 17.5 m square inside and 1.2 m deep
 *    holds 367 m³, 116% of the tank. Wall thickness, slab and joints are ordinary practice, not from a drawing.
 *  - Riser: 18 in HDPE, the least Wisconsin NR 504 allows for a side-slope riser, SDR 17 as on the Pennsylvania plan set,
 *    on a 3 to 1 slope into a gravel sump. The pump rolls down it on wheels (SCS Engineers, 2019).
 *  - Pump: a multistage submersible 5 1/2 in across. No dimensioned drawing was to be had, so its inside is laid out from how such
 *    pumps are built: stages, then the intake, the seal and a wet motor at the far end.
 *
 * Metres, y up.
 */
import * as THREE from "three";
import { bar, beam, box, clamp01, cyl, grime, lamp, mats, node, paint, plate, prism, rail, sphere, stairs, tube, v3, type Wear } from "./kit";
import {
  ballValve, bellows, butterfly, cagedLadder, detail, detailing, dirtyWater, finish, finishing, flanges, gauge, gravelFace, handwheel, impeller, isFine, metals, onShell, pipe, plantMats,
  route, screenMat, sheet, soils, standAlong, stroke, sweep, turned, wall, wasteFace, type Loop,
} from "./gasplant";
import { atOnce } from "./slowly";

const TAU = Math.PI * 2;
const DEG = Math.PI / 180;
const INCH = 0.0254;
const FOOT = 0.3048;
type V3 = THREE.Vector3;
const UP = v3(0, 1, 0);
const facets = (n: number) => (isFine() ? n : Math.max(6, Math.round(n * 0.25)));
export interface Port {
  at: V3;
  dir: V3;
}

/* ════════════════════════ Tank ════════════════════════ */

export const TANK = {
  radius: (29 * 12 + 8.625) * 0.5 * INCH,
  height: (16 * 12 + 1) * INCH,
  /** Shell plate, 3/16 in, and how far neighbors lap. */
  plate: (3 / 16) * INCH,
  lap: 0.09,
  staves: 20,
  /** Bolts stand 2 in apart. */
  bolts: 2 * INCH,
  /** The ring wall the tank sits on. */
  base: 0.3,
  /** Rise of the roof from eave to middle, 1 in 12. */
  rise: 0.38,
  /** `floor` is how far its floor stands above the yard, and `height` how far its walls do. */
  containment: { half: 9, thick: 0.25, floor: 0.07, height: 1.27 },
} as const;
const SLAB = TANK.containment.floor;

export interface LeachateTank {
  group: THREE.Group;
  /** Depth of leachate, metres. The target on the gauge board falls as it rises. */
  set(s: { level: number }): void;
  /** Takes seven staves off the front, or puts them back. */
  open(on: boolean): void;
  ports: { inlet: Port; outlet: Port };
}

const TANK_WEAR: Wear = { mudTop: 0.7, mudBottom: 0, mud: 0.4, dust: 0.4 };
/** Glass fused to steel: deep blue, glossy, and never repainted. */
const glassCoat = () => paint("#1f3d58", { rough: 0.24, coat: 0.85, mudAmount: 0.6, dustAmount: 0.8 });
const roofPaint = () => paint("#c9cbc7", { rough: 0.42, coat: 0.25, mudAmount: 0.3 });
const sealant = new THREE.MeshStandardMaterial({ color: "#15181b", roughness: 0.75 });

/** A hex bolt head and washer whose underside is on z = 0. */
function boltHead(af: number) {
  const g = new THREE.CylinderGeometry(af * 0.54, af * 0.577, af * 0.5, 6, 1).rotateX(Math.PI / 2).translate(0, 0, af * 0.25);
  // The face against the plate is never seen.
  const side = g.groups[0]!;
  const top = g.groups[1]!;
  const idx = [...g.getIndex()!.array];
  g.setIndex([...idx.slice(side.start, side.start + side.count), ...idx.slice(top.start, top.start + top.count)]);
  g.clearGroups();
  return g;
}

export const makeLeachateTank = (o: { light?: boolean; containment?: boolean } = {}): LeachateTank => atOnce(tanking(o));
/** The same in short steps, for `slowly`. */
export function* tanking(o: { light?: boolean; containment?: boolean } = {}): Generator<void, LeachateTank> {
  return yield* detailing(!o.light, (function* (): Generator<void, LeachateTank> {
    const group = new THREE.Group();
    group.name = "leachate-tank";
    const T = TANK;
    const { radius: R, height: H, plate: t, staves: N, base } = T;
    const fine = isFine();
    const body = new THREE.Group();
    const off = new THREE.Group();
    const steel = glassCoat();
    const roof = roofPaint();
    const galv = mats.galv();
    const yellow = plantMats.handrail();

    /* Shell: every second stave laps outside its neighbors, and the top ring laps outside the bottom one. */
    const step = TAU / N;
    const half = T.lap / 2 / R;
    const mid = H / 2;
    const heads: { fixed: THREE.Matrix4[]; loose: THREE.Matrix4[] } = { fixed: [], loose: [] };
    const turnTo = new THREE.Matrix4();
    const bolt = (loose: boolean, a: number, y: number, r: number) => {
      if (fine) heads[loose ? "loose" : "fixed"].push(turnTo.clone().makeRotationY(Math.PI / 2 - a).setPosition(Math.cos(a) * r, base + y, Math.sin(a) * r));
    };
    for (const ring of [0, 1]) {
      const [y0, y1] = ring ? [mid - T.lap / 2, H] : [0, mid + T.lap / 2];
      const lift = ring * 2 * t;
      const loose = (i: number) => (ring ? i >= 3 && i <= 5 : i >= 3 && i <= 6);
      for (let i = 0; i < N; i++) {
        const a0 = (i + ring * 0.5) * step;
        const outer = i % 2 === 0;
        const r = R + lift + (outer ? t : 0);
        const to = loose(i) ? off : body;
        const over = outer ? half : -0.2 / R / 40;
        turned(to, steel, wall(r, r + t, base + y0, base + y1), { from: a0 - over, sweep: step + 2 * over, seg: fine ? 120 : 60 });
        // A line of sealant squeezed out along each outer edge.
        if (outer && fine)
          for (const s of [-1, 1]) {
            const a = s < 0 ? a0 - over : a0 + step + over;
            const n = onShell(to, a);
            box(n, sealant, 0.007, y1 - y0, 0.006, -s * 0.002, base + (y0 + y1) / 2, r + 0.001, { r: 0 });
          }
        // The seam on this stave's near edge: two rows. It belongs to whichever neighbor comes off.
        const seam = R + lift + 2 * t;
        const both = loose(i) || loose((i + N - 1) % N);
        for (let y = y0 + 0.05; y < y1 - 0.02; y += T.bolts) for (const s of [-1, 1]) bolt(both, a0 + (s * 0.0225) / R, y, seam);
        // The level row between rings, along the top ring's staves; the chime; the eave.
        const across = Math.round((step * R) / T.bolts);
        for (let k = 0; k < across; k++) {
          const a = a0 + ((k + 0.5) * step) / across;
          if (ring) {
            bolt(loose(i), a, mid - 0.018, r + t);
            bolt(loose(i), a, H - 0.028, r + t);
          } else bolt(loose(i), a, 0.03, r + t);
        }
        if (i % 4 === 3) yield;
      }
      yield;
    }
    turned(body, sealant, wall(R - 0.002, R + 3 * t + 0.004, base + mid - T.lap / 2 - 0.004, base + mid - T.lap / 2), { from: 7.5 * step, sweep: TAU - 5.5 * step, seg: 120 });
    // Ring wall, chime angle, eave angle, floor.
    yield;
    turned(body, mats.concrete(), [[R - 0.2, 0], [R + 0.28, 0], [R + 0.28, base - 0.02], [R + 0.26, base], [R - 0.2, base]], { seg: 96 });
    turned(body, steel, [[R + 2 * t, base], [R + 0.07, base], [R + 0.07, base + 0.007], [R + 2 * t + 0.007, base + 0.007], [R + 2 * t + 0.007, base + 0.06], [R + 2 * t, base + 0.06]], { from: 7 * step, sweep: TAU - 4 * step, seg: 120 });
    const top = base + H - 0.02;
    turned(body, steel, [[R + 4 * t, top - 0.045], [R + 4 * t + 0.007, top - 0.045], [R + 4 * t + 0.007, top - 0.007], [R + 0.085, top - 0.007], [R + 0.085, top], [R + 4 * t, top]], { seg: 120 });
    turned(body, steel, wall(0, R, base - 0.002, base + 0.006), { seg: 96 });

    /* Roof: twenty sheets lapped on radial ribs, resting on rafters and one middle post. */
    const eave = base + H;
    const roofY = (r: number) => eave + ((R - r) / R) * T.rise;
    turned(body, roof, [[0.3, roofY(0.3)], [R + 0.11, roofY(R + 0.11)], [R + 0.11, roofY(R + 0.11) + 0.004], [0.3, roofY(0.3) + 0.004]].map(([r, y]): [number, number] => [r!, y!]), { seg: 120 });
    turned(body, roof, [[R + 0.105, roofY(R) - 0.05], [R + 0.112, roofY(R) - 0.05], [R + 0.112, roofY(R + 0.11) + 0.004], [R + 0.105, roofY(R + 0.11)]], { seg: 120 });
    for (let i = 0; i < N; i++) {
      const n = onShell(body, (i + 0.5) * step);
      beam(n, roof, v3(0, roofY(0.34) + 0.012, 0.34), v3(0, roofY(R + 0.1) + 0.012, R + 0.1), 0.07, 0.018, v3(0, 1, 0));
      if (fine) {
        beam(n, galv, v3(0, roofY(0.2) - 0.075, 0.2), v3(0, roofY(R - 0.06) - 0.075, R - 0.06), 0.05, 0.14, v3(0, 1, 0));
        for (let r = 0.5; r < R; r += 0.15) {
          const m = new THREE.Matrix4().makeRotationX(-Math.PI / 2 + Math.atan(T.rise / R)).setPosition(0, roofY(r) + 0.02, r);
          heads.fixed.push(m.premultiply(new THREE.Matrix4().makeRotationY(Math.PI / 2 - (i + 0.5) * step)));
        }
      }
    }
    if (fine) {
      cyl(body, galv, 0.085, H + T.rise - 0.1, 0, base + (H + T.rise - 0.1) / 2, 0, { seg: 20 });
      turned(body, galv, wall(0.08, 0.24, roofY(0.2) - 0.16, roofY(0.2) - 0.02), { seg: 28 });
      box(body, galv, 0.4, 0.02, 0.4, 0, base + 0.016, 0, { r: 0.003 });
    }
    // Middle dome with a mushroom vent, a second gooseneck vent, and the thief hatch by the ladder.
    yield;
    turned(body, roof, [[0, roofY(0) + 0.12], [0.2, roofY(0) + 0.1], [0.4, roofY(0.4) + 0.02], [0.4, roofY(0.4) + 0.004], [0, roofY(0) - 0.01]], { seg: 40 });
    cyl(body, roof, 0.1, 0.34, 0, roofY(0) + 0.25, 0, { seg: facets(28) });
    turned(body, roof, [[0, roofY(0) + 0.56], [0.12, roofY(0) + 0.54], [0.22, roofY(0) + 0.46], [0.225, roofY(0) + 0.4], [0.215, roofY(0) + 0.4], [0.2, roofY(0) + 0.45], [0, roofY(0) + 0.5]], { seg: 32 });
    if (fine) turned(body, galv, wall(0.15, 0.153, roofY(0) + 0.36, roofY(0) + 0.45), { seg: 32 });
    const goose = onShell(body, 200 * DEG);
    pipe(goose, roof, [v3(0, roofY(3), 3), v3(0, roofY(3) + 0.5, 3), v3(0, roofY(3) + 0.5, 3.36), v3(0, roofY(3) + 0.3, 3.36)], 0.057, { bend: 0.12 });

    // The ladder, the level gauge and the manway each take a step: made in one, with the roof's vent, they were 394
    // parts.
    yield;
    /* Ladder, its landing at the eave, and the hatch and gauge you climb up to. */
    const la = 22 * DEG;
    const deckY = eave + 0.06;
    cagedLadder(body, yellow, la, R + 4 * t + 0.05, deckY);
    const land = onShell(body, la + 11.5 * DEG);
    const z0 = R + 0.02;
    box(land, mats.grate(), 1.25, 0.035, 0.85, 0, deckY - 0.018, z0 + 0.45, { r: 0.002 });
    for (const x of [-0.62, 0.62]) {
      beam(land, yellow, v3(x, deckY - 0.08, z0 - 0.02), v3(x, deckY - 0.08, z0 + 0.88), 0.05, 0.08);
      beam(land, yellow, v3(x, deckY - 0.9, R + 0.02), v3(x, deckY - 0.1, z0 + 0.78), 0.05, 0.05);
    }
    rail(land, yellow, [v3(-0.62, deckY, z0 + 0.88), v3(0.62, deckY, z0 + 0.88), v3(0.62, deckY, z0 - 0.35), v3(0.62, deckY + 0.06, z0 - 1.5)], { h: 1.07, posts: 1.2, r: 0.02, toe: yellow });
    const hatch = onShell(body, la + 11 * DEG);
    const hr = R - 0.85;
    const tilt = node(hatch, 0, roofY(hr), hr, { rx: Math.atan(T.rise / R) });
    box(tilt, roof, 0.66, 0.14, 0.66, 0, 0.07, 0, { r: 0.006 });
    box(tilt, galv, 0.74, 0.03, 0.74, 0, 0.155, 0, { r: 0.006 });
    if (fine) {
      for (const x of [-0.22, 0.22]) cyl(tilt, galv, 0.014, 0.12, x, 0.165, -0.38, { axis: "x", seg: 10 });
      tube(tilt, galv, [v3(-0.08, 0.17, 0.25), v3(-0.08, 0.22, 0.25), v3(0.08, 0.22, 0.25), v3(0.08, 0.17, 0.25)], 0.008, { seg: 12 });
    }
    cyl(tilt, mats.white(), 0.12, 0.2, -0.75, 0.1, 0.1, { seg: facets(28) });
    cyl(tilt, mats.white(), 0.14, 0.05, -0.75, 0.22, 0.1, { seg: facets(28) });

    yield;
    /* Level gauge: a float inside pulls a target down a board outside by a cable over two pulleys. */
    const ga = 148 * DEG;
    const gz = R + 4 * t + 0.1;
    const board = onShell(body, ga);
    const [b0, b1] = [base + 0.12, eave - 0.12];
    box(board, mats.white(), 0.3, b1 - b0, 0.012, 0, (b0 + b1) / 2, gz, { r: 0.002 });
    for (const s of [-1, 1]) box(board, galv, 0.02, b1 - b0 + 0.05, 0.035, s * 0.16, (b0 + b1) / 2, gz + 0.004, { r: 0.002 });
    for (const y of [b0 + 0.3, (b0 + b1) / 2, b1 - 0.3]) for (const s of [-1, 1]) box(board, galv, 0.03, 0.05, 0.1, s * 0.12, y, gz - 0.055, { r: 0 });
    const travel = b1 - b0 - 0.16;
    if (fine) {
      const feet = Math.floor(H / FOOT);
      for (let f = 0; f <= feet * 2; f++) {
        if (f && f % 16 === 0) yield;
        // The scale runs downwards: a full tank has its target at the foot of the board.
        const y = b1 - 0.08 - ((f / 2) * FOOT * travel) / H;
        const whole = f % 2 === 0;
        box(board, mats.black(), whole ? 0.09 : 0.05, 0.008, 0.002, 0.14 - (whole ? 0.045 : 0.025), y, gz + 0.0072, { r: 0 });
        if (whole) stroke(node(board, -0.055, y, gz + 0.005), String(f / 2), 0.095, 0.0016);
      }
    }
    for (const [z, y] of [[gz + 0.05, eave + 0.16], [R - 0.55, roofY(R - 0.55) + 0.12]] as const) {
      const p = node(board, 0, y, z);
      turned(p, galv, [[0.012, -0.014], [0.05, -0.014], [0.045, 0], [0.05, 0.014], [0.012, 0.014]], { axis: "x", seg: 24 });
      box(p, galv, 0.05, 0.14, 0.03, 0, -0.06, 0, { r: 0.004 });
    }
    beam(board, galv, v3(0, eave + 0.05, R - 0.1), v3(0, eave + 0.1, gz + 0.06), 0.06, 0.04);
    bar(board, galv, v3(0, eave + 0.21, gz + 0.05), v3(0, roofY(R - 0.55) + 0.17, R - 0.55), 0.0025, 5);

    yield;
    /* Manway, fill and outlet nozzles, overflow, and a level transmitter near the floor. */
    const mw = onShell(body, 58 * DEG + Math.PI, base + 0.75);
    const rs = R + 2 * t;
    cyl(mw, steel, 0.305, 0.2, 0, 0, rs + 0.09, { axis: "z", seg: facets(40) });
    const face = standAlong(mw, v3(0, 0, rs + 0.2), v3(0, 0, 1));
    turned(face, steel, wall(0.28, 0.4, -0.012, 0.004), { seg: 44 });
    turned(face, steel, wall(0, 0.4, 0.007, 0.022), { seg: 44 });
    if (fine) for (let i = 0; i < 20; i++) cyl(face, galv, 0.0145, 0.05, Math.cos((i * TAU) / 20) * 0.355, 0.008, Math.sin((i * TAU) / 20) * 0.355, { seg: 6 });
    tube(mw, steel, [v3(0.42, -0.15, rs + 0.16), v3(0.42, 0.5, rs + 0.16), v3(0.3, 0.56, rs + 0.26), v3(0, 0.56, rs + 0.28), v3(0, 0.42, rs + 0.23)], 0.021, { seg: 18 });
    const pr = 2.25 * INCH;
    const oy = base + 0.32;
    const wallAt = T.containment.half;
    const ss = plantMats.stainless();
    const Z = v3(0, 0, 1);
    // The draw line leaves low on the right, through a hand valve, over the wall and down to the loading pump.
    yield;
    const dx = 3.8;
    const dz = Math.sqrt(rs * rs - dx * dx);
    cyl(body, steel, pr + 0.012, 0.3, dx, oy, dz + 0.05, { axis: "z", seg: facets(24) });
    flanges(body, ss, v3(dx, oy, dz + 0.22), Z, pr);
    butterfly(body, ss, v3(dx, oy, dz + 0.42), Z, pr, UP);
    const lever = node(body, dx, oy + pr + 0.17, dz + 0.42);
    box(lever, mats.red(), 0.02, 0.012, 0.26, 0, 0, 0.09, { r: 0.003 });
    pipe(body, ss, [v3(dx, oy, dz + 0.2), v3(dx, oy, wallAt - 0.6), v3(dx, 1.5, wallAt - 0.6), v3(dx, 1.5, wallAt + 0.6), v3(dx, 0.45, wallAt + 0.6), v3(dx, 0.45, wallAt + 1.2)], pr, { bend: 0.17 });
    flanges(body, ss, v3(dx, 0.45, wallAt + 1.17), Z, pr, { single: true });
    // The fill line climbs the shell and goes in through the roof.
    const fa = 100 * DEG + Math.PI / 2;
    const fill = onShell(body, fa);
    const fz = R + 0.2;
    pipe(fill, ss, [v3(0, 0.45, wallAt + 0.9), v3(0, 0.45, wallAt + 0.45), v3(0, 1.5, wallAt + 0.45), v3(0, 1.5, fz), v3(0, eave + 0.62, fz), v3(0, eave + 0.62, R - 0.7), v3(0, roofY(R - 0.7) - 0.05, R - 0.7)], pr, { bend: 0.17 });
    turned(node(fill, 0, roofY(R - 0.7), R - 0.7), roof, [[pr, 0], [pr + 0.09, 0], [pr + 0.09, 0.012], [pr + 0.012, 0.018], [pr + 0.012, 0.07], [pr, 0.07]], { seg: 28 });
    for (const y of [2.2, 3.3, 4.4]) {
      box(fill, galv, 0.2, 0.05, 0.02, 0, y, R + 4 * t + 0.01, { r: 0.003 });
      box(fill, galv, 0.04, 0.03, 0.2, 0.075, y, R + 0.11, { r: 0.002 });
      turned(node(fill, 0, y, fz), galv, wall(pr, pr + 0.006, -0.02, 0.02), { seg: 20 });
    }
    flanges(fill, ss, v3(0, 0.45, wallAt + 0.87), Z, pr, { single: true });
    // Overflow, with a screened end above the containment floor.
    const ov = onShell(body, 250 * DEG);
    pipe(ov, ss, [v3(0, eave - 0.35, R - 0.02), v3(0, eave - 0.35, R + 0.22), v3(0, 0.5, R + 0.22)], pr, { bend: 0.17 });
    for (const y of [1.6, 3.4]) box(ov, galv, 0.05, 0.05, 0.2, pr + 0.03, y, R + 0.12, { r: 0.002 });
    // Level transmitter on a small nozzle, wired up its own conduit.
    yield;
    const tx = onShell(body, 292 * DEG, base + 0.4);
    cyl(tx, ss, 0.024, 0.14, 0, 0, rs + 0.06, { axis: "z", seg: facets(14) });
    ballValve(tx, v3(0, 0, rs + 0.16), Z, 0.014);
    cyl(tx, mats.white(), 0.055, 0.11, 0, 0.02, rs + 0.3, { axis: "x", seg: facets(22) });
    cyl(tx, screenMat, 0.04, 0.006, 0.058, 0.02, rs + 0.3, { axis: "x", seg: facets(22) });

    /* Containment: a coated floor, four walls with chamfered tops, a stile over one, and a sump in the corner. */
    if (o.containment !== false) {
      const { half: h, thick, height } = T.containment;
      const con = mats.concrete();
      const slab = new THREE.Shape([[-h, -h], [h, -h], [h, h], [-h, h]].map(([x, y]) => new THREE.Vector2(x, y)));
      const [sx, sz, sw] = [-h + 1.1, h - 1.1, 0.35];
      slab.holes.push(new THREE.Path([[sx - sw, -sz - sw], [sx - sw, -sz + sw], [sx + sw, -sz + sw], [sx + sw, -sz - sw]].map(([x, y]) => new THREE.Vector2(x, y))));
      // It stands a little above the yard, so that rain runs off and never in.
      const floor = new THREE.Mesh(new THREE.ExtrudeGeometry(slab, { depth: 0.25, bevelEnabled: false }).rotateX(-Math.PI / 2).translate(0, SLAB - 0.25, 0), coated);
      body.add(floor);
      const section: [number, number][] = [[h - thick, 0], [h, 0], [h, height - 0.02], [h - 0.02, height], [h - thick + 0.02, height], [h - thick, height - 0.02]];
      for (let i = 0; i < 4; i++) {
        const g = node(body, 0, 0, 0, { ry: (i * Math.PI) / 2 });
        prism(g, con, section, 2 * h - (i % 2 ? 2 * thick : 0), "zy", 0, { bevel: 0 });
        // Pour joints every 4.5 m, and form-tie holes in pairs.
        if (fine) {
          for (const x of [-4.5, 0, 4.5]) box(g, sealant, 0.012, height, thick + 0.004, x, height / 2, h - thick / 2, { r: 0 });
          for (let x = -h + 0.75; x < h; x += 1.5) for (const y of [0.35, 0.85]) cyl(g, sealant, 0.014, thick + 0.006, x, y, h - thick / 2, { axis: "z", seg: 8 });
        }
      }
      box(body, mats.black(), 2 * sw, 0.02, 2 * sw, sx, -0.16, sz, { r: 0 });
      if (fine) for (let i = 0; i <= 16; i++) box(body, galv, 2 * sw, 0.03, 0.006, sx, SLAB - 0.012, sz - sw + (i * 2 * sw) / 16, { r: 0 });
      for (const s of [-1, 1]) box(body, galv, 0.03, 0.035, 2 * sw + 0.06, sx + s * (sw + 0.012), SLAB - 0.008, sz, { r: 0 });
      // Stile near the foot of the ladder, on the +x wall.
      const sy = height + 0.12;
      box(body, mats.grate(), thick + 0.7, 0.04, 0.9, h - thick / 2, sy - 0.02, 1.6, { r: 0.003 });
      for (const s of [-1, 1]) {
        const x = h - thick / 2 + (s * (thick + 0.7)) / 2;
        stairs(body, yellow, mats.grate(), yellow, v3(x + s * 1.25, s < 0 ? SLAB : 0.02, 1.6), v3(x, sy, 1.6), 0.8, { rise: 0.2 });
        rail(body, yellow, [v3(h - thick / 2 - (thick + 0.7) / 2, sy, 1.6 + s * 0.43), v3(h - thick / 2 + (thick + 0.7) / 2, sy, 1.6 + s * 0.43)], { h: 1.0, posts: 1.2 });
      }
    }

    yield;
    group.add(yield* finishing(body, TANK_WEAR));
    yield;
    const door = yield* finishing(off, TANK_WEAR);
    group.add(door);
    const boltsOf = (list: THREE.Matrix4[], parent: THREE.Object3D) => {
      if (!list.length) return;
      const im = new THREE.InstancedMesh(boltHead(0.019), galvBolt, list.length);
      list.forEach((m, i) => im.setMatrixAt(i, m));
      im.receiveShadow = true;
      im.computeBoundingSphere();
      parent.add(im);
    };
    boltsOf(heads.fixed, group);
    boltsOf(heads.loose, door);

    // Leachate, the float on it, and the target on the board.
    yield;
    const pool = new THREE.Mesh(new THREE.CylinderGeometry(R - 0.004, R - 0.004, 1, 96, 1).translate(0, 0.5, 0), tankWater);
    pool.position.y = base + 0.008;
    pool.renderOrder = 2;
    pool.userData.noShadow = true;
    group.add(pool);
    const floatParts = new THREE.Group();
    turned(floatParts, ss, [[0, -0.07], [0.18, -0.06], [0.2, 0], [0.18, 0.06], [0, 0.07]], { seg: 32 });
    const floatBody = finish(floatParts);
    const [cx, cz] = [Math.cos(ga) * (R - 0.55), Math.sin(ga) * (R - 0.55)];
    const line = new THREE.Mesh(new THREE.CylinderGeometry(0.0025, 0.0025, 1, 5).translate(0, -0.5, 0), galv);
    line.position.set(cx, roofY(R - 0.55) + 0.12, cz);
    bakeWear(line);
    group.add(floatBody, line);
    const targetParts = new THREE.Group();
    box(targetParts, mats.red(), 0.24, 0.05, 0.014, 0, 0, 0, { r: 0.002 });
    plate(targetParts, mats.red(), [v3(0.1, 0.025, 0), v3(0.17, 0, 0), v3(0.1, -0.025, 0)], 0.012);
    const target = finish(targetParts);
    const cable = new THREE.Mesh(new THREE.CylinderGeometry(0.0025, 0.0025, 1, 5).translate(0, -0.5, 0), galv);
    bakeWear(cable);
    const face2 = onShell(group, ga);
    target.position.z = gz + 0.02;
    cable.position.set(0, eave + 0.16, gz + 0.02);
    face2.add(target, cable);

    const set = ({ level }: { level: number }) => {
      const d = THREE.MathUtils.clamp(level, 0, H - 0.3);
      pool.scale.y = Math.max(0.001, d);
      // A far copy never opens, and its coarser shell would not hide the liquid's edge.
      pool.visible = fine && d > 0.001;
      floatBody.position.set(cx, base + 0.03 + Math.max(0.05, d), cz);
      line.scale.y = line.position.y - floatBody.position.y;
      target.position.y = b1 - 0.08 - (d * travel) / H;
      cable.scale.y = cable.position.y - target.position.y;
    };
    set({ level: 2.4 });
    const open = (on: boolean) => {
      door.visible = !on || !fine;
    };
    const dir = v3(Math.cos(fa), 0, Math.sin(fa));
    return {
      group,
      set,
      open,
      ports: {
        inlet: { at: dir.clone().multiplyScalar(wallAt + 0.9).setY(0.45), dir: dir.clone().negate() },
        outlet: { at: v3(dx, 0.45, wallAt + 1.2), dir: v3(0, 0, 1) },
      },
    };
  })());
}
/** Gives a mesh that was not baked the wear attribute its material's shader reads. */
function bakeWear(m: THREE.Mesh) {
  const n = m.geometry.getAttribute("position").count;
  m.geometry.setAttribute("wear", new THREE.Float32BufferAttribute(new Float32Array(n * 3), 3));
  m.castShadow = m.receiveShadow = true;
}
/** The same leachate under a roof: there is no sky in there for it to reflect. */
const tankWater = dirtyWater.clone();
tankWater.clearcoat = 0;
tankWater.specularIntensity = 0.22;
const galvBolt = new THREE.MeshStandardMaterial({ color: "#a9aeb0", metalness: 0.85, roughness: 0.42 });
/** Concrete under a chemical-resistant coating. */
const coated = grime(new THREE.MeshStandardMaterial({ color: "#7d8482", roughness: 0.55 }), { scale: 0.22, variation: 1.4, mudAmount: 0.6, dustAmount: 0.8 });

/* ════════════════════════ Side-slope riser, sump and pump ════════════════════════ */

export const RISER = {
  /** 18 in IPS, SDR 17. */
  outer: 9 * INCH,
  inner: 9 * INCH * (1 - 2 / 17),
  /** How far the pipe stands off the liner. */
  bed: 0.12,
  /** Three across to one down. */
  slope: 3,
  /** Sump floor below the berm, and the sump's own depth. */
  depth: 5.5,
  sump: 0.9,
  floor: 2.6,
  bend: 1.2,
  slab: 1.3,
  /** Where the pump's middle rests, along x. */
  pump: 18.02,
} as const;

export interface LeachateRiser {
  group: THREE.Group;
  /** `level` is the depth of leachate over the sump floor, metres; `shaft` turns the pump, radians. */
  set(s: { level?: number; shaft?: number }): void;
  /** Where the force main leaves for the tank. */
  ports: { outlet: Port };
  /** The middle of the pump, to look at. */
  pump: V3;
}

/** The back half of a pipe whose line lies in the plane z = 0, opened towards +z, with its wall painted where it is cut. */
function halfPipe(parent: THREE.Object3D, mat: THREE.Material, pts: V3[], r0: number, r1: number, cut: THREE.Material) {
  const seg = facets(28);
  const surface = (r: number, outward: boolean) => {
    const [pos, nrm, uv, idx]: number[][] = [[], [], [], []];
    let s = 0;
    pts.forEach((p, i) => {
      if (i) s += p.distanceTo(pts[i - 1]!);
      const t = pts[Math.min(i + 1, pts.length - 1)]!.clone().sub(pts[Math.max(0, i - 1)]!).normalize();
      for (let k = 0; k <= seg; k++) {
        const a = Math.PI + (Math.PI * k) / seg;
        const d = v3(-t.y * Math.cos(a), t.x * Math.cos(a), Math.sin(a));
        pos!.push(p.x + d.x * r, p.y + d.y * r, d.z * r);
        const f = outward ? 1 : -1;
        nrm!.push(d.x * f, d.y * f, d.z * f);
        uv!.push(s, (k * Math.PI * r) / seg);
      }
    });
    for (let i = 0; i < pts.length - 1; i++)
      for (let k = 0; k < seg; k++) {
        const a = i * (seg + 1) + k;
        const [b, c, d] = [a + seg + 1, a + 1, a + seg + 2];
        if (outward) idx!.push(a, c, b, c, d, b);
        else idx!.push(a, b, c, c, b, d);
      }
    return build(pos!, nrm!, uv!, idx!);
  };
  const build = (pos: number[], nrm: number[], uv: number[], idx: number[]) => {
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    g.setAttribute("normal", new THREE.Float32BufferAttribute(nrm, 3));
    g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
    g.setIndex(idx);
    return g;
  };
  parent.add(new THREE.Mesh(surface(r1, true), mat), new THREE.Mesh(surface(r0, false), mat));
  for (const side of [-1, 1]) {
    const [pos, nrm, uv, idx]: number[][] = [[], [], [], []];
    pts.forEach((p, i) => {
      const t = pts[Math.min(i + 1, pts.length - 1)]!.clone().sub(pts[Math.max(0, i - 1)]!).normalize();
      for (const r of [r0, r1]) {
        pos!.push(p.x - t.y * r * side, p.y + t.x * r * side, 0);
        nrm!.push(0, 0, 1);
        uv!.push(i, r);
      }
      if (!i) return;
      const b = i * 2;
      const [p0, p1, q0, q1] = [b - 2, b - 1, b, b + 1];
      if (side > 0) idx!.push(p0, q0, q1, p0, q1, p1);
      else idx!.push(p0, q1, q0, p0, p1, q1);
    });
    parent.add(new THREE.Mesh(build(pos!, nrm!, uv!, idx!), cut));
  }
}

const cutRed = () => plantMats.cut();
const ceramic = new THREE.MeshStandardMaterial({ color: "#efece2", roughness: 0.25 });
const carbon = new THREE.MeshStandardMaterial({ color: "#1b1c1e", roughness: 0.35, metalness: 0.2 });
const cableSkin = new THREE.MeshStandardMaterial({ color: "#d8661a", roughness: 0.55 });
const feltGrey = new THREE.MeshStandardMaterial({ color: "#c9c9c2", roughness: 0.95 });

/**
 * The pump, lying along x with its discharge towards −x. Its near half is cut away. Leachate comes in at the screen in
 * the middle, is thrown out by each wheel in turn, straightened by the bowl round it and sent on to the next; the motor
 * lies beyond the seal, in the leachate that cools it.
 */
function submersible(still: THREE.Object3D, rotor: THREE.Object3D) {
  const back = { axis: "x", from: Math.PI, sweep: Math.PI, seg: 56 } as const;
  const ss = plantMats.stainless();
  const { machined, wheel, laminations } = metals;
  const R = 0.07;
  const stages = 6;
  const pitch = 0.074;
  const x0 = -0.5;
  const x1 = x0 + stages * pitch;
  const shell = (loop: Loop, mat: THREE.Material = ss, cut: THREE.Material = cutRed()) => turned(still, mat, loop, { ...back, cut });
  // Discharge head and hose tail.
  shell([[0.024, x0 - 0.2], [0.03, x0 - 0.2], [0.032, x0 - 0.1], [R - 0.004, x0 - 0.045], [R, x0 - 0.03], [R, x0], [R - 0.012, x0], [R - 0.014, x0 - 0.03], [0.025, x0 - 0.095]]);
  shell([[0.0135, x0 - 0.03], [0.022, x0 - 0.03], [0.022, x0 - 0.004], [0.0135, x0 - 0.004]], plantMats.copper(), plantMats.copper());
  for (let i = 0; i < stages; i++) {
    const x = x0 + i * pitch;
    // Bowl: the wall, and the diaphragm that carries the return vanes.
    shell([[R - 0.004, x], [R, x], [R, x + pitch - 0.001], [R - 0.004, x + pitch - 0.001]]);
    shell([[0.0145, x + 0.004], [0.053, x + 0.004], [0.058, x + 0.012], [0.058, x + 0.026], [0.0555, x + 0.026], [0.0555, x + 0.013], [0.052, x + 0.0075], [0.0145, x + 0.0075]]);
    shell([[0.0245, x + 0.053], [R - 0.004, x + 0.053], [R - 0.004, x + 0.0555], [0.0245, x + 0.0555]]);
    // The wheel's eye looks towards the intake.
    const flip = node(rotor, x + 0.031, 0, 0, { ry: Math.PI });
    impeller(flip, 0, { radius: 0.053, eye: 0.024, hub: 0.0165, width: 0.0175, vanes: 6, mat: wheel, bore: 0.0125, window: true });
  }
  // Intake: a slotted sleeve and the bracket that joins pump to motor.
  shell([[0.0245, x1], [R, x1], [R, x1 + 0.012], [0.0245, x1 + 0.012]]);
  shell([[0.0135, x1 + 0.094], [R, x1 + 0.094], [R, x1 + 0.12], [0.034, x1 + 0.12], [0.034, x1 + 0.106], [0.0135, x1 + 0.106]]);
  for (let k = 0; k <= 22; k++) {
    const a = Math.PI + (Math.PI * k) / 22;
    bar(still, ss, v3(x1 + 0.012, Math.cos(a) * (R - 0.002), Math.sin(a) * (R - 0.002)), v3(x1 + 0.094, Math.cos(a) * (R - 0.002), Math.sin(a) * (R - 0.002)), 0.0021, 6);
  }
  // Seal: a carbon ring on the shaft pressed by a spring against a ceramic seat in the housing.
  const sx = x1 + 0.12;
  shell([[0.0145, sx], [0.03, sx], [0.03, sx + 0.008], [0.0145, sx + 0.008]], ceramic, ceramic);
  turned(rotor, carbon, wall(0.013, 0.026, sx + 0.0084, sx + 0.016), { axis: "x", seg: 32 });
  turned(rotor, machined, wall(0.0125, 0.0275, sx + 0.016, sx + 0.021), { axis: "x", seg: 32 });
  tube(rotor, machined, Array.from({ length: 61 }, (_, i) => v3(sx + 0.022 + (i / 60) * 0.028, Math.cos((i / 60) * 5 * TAU) * 0.0215, Math.sin((i / 60) * 5 * TAU) * 0.0215)), 0.0017, { seg: 120, radial: 6 });
  turned(rotor, machined, wall(0.0125, 0.0275, sx + 0.05, sx + 0.056), { axis: "x", seg: 32 });
  shell([[0.034, sx], [R, sx], [R, sx + 0.075], [0.016, sx + 0.075], [0.016, sx + 0.063], [0.034, sx + 0.063]]);
  // Motor: canned stator, windings and rotor, a thrust bearing at the end, and the cap.
  const m0 = sx + 0.12;
  const m1 = m0 + 0.36;
  shell([[R - 0.004, sx + 0.075], [R, sx + 0.075], [R, m1 + 0.1], [R - 0.004, m1 + 0.1]]);
  shell(wall(0.0365, R - 0.0045, m0, m1), laminations, laminations);
  for (const s of [-1, 1]) {
    const x = s < 0 ? m0 : m1;
    shell([[0.04, x], [0.061, x], [0.062, x + s * 0.014], [0.057, x + s * 0.026], [0.045, x + s * 0.028], [0.041, x + s * 0.016]], plantMats.copper(), plantMats.copper());
  }
  turned(rotor, laminations, wall(0.0125, 0.0355, m0, m1), { axis: "x", seg: 44 });
  for (let i = 0; i < 18; i++) {
    const a = (i * TAU) / 18;
    bar(rotor, machined, v3(m0, Math.cos(a) * 0.0347, Math.sin(a) * 0.0347), v3(m1, Math.cos(a + 0.25) * 0.0347, Math.sin(a + 0.25) * 0.0347), 0.0016, 5);
  }
  for (const [x, w] of [[m0 - 0.007, 0.007], [m1, 0.007]] as const) turned(rotor, machined, wall(0.02, 0.0345, x, x + w), { axis: "x", seg: 32 });
  turned(rotor, machined, wall(0.0125, 0.042, m1 + 0.045, m1 + 0.053), { axis: "x", seg: 32 });
  shell([[0.0135, m1 + 0.034], [R - 0.004, m1 + 0.034], [R - 0.004, m1 + 0.044], [0.0135, m1 + 0.044]]);
  shell([[0, m1 + 0.06], [0.05, m1 + 0.06], [0.05, m1 + 0.054], [R - 0.004, m1 + 0.054], [R, m1 + 0.1], [0.055, m1 + 0.118], [0, m1 + 0.12]]);
  turned(rotor, machined, [[0, x0 - 0.02], [0.0125, x0 - 0.02], [0.0125, m1 + 0.053], [0, m1 + 0.053]], { axis: "x", seg: 24 });
  // Carriage: two hoops, each on three wheels that bear on the pipe.
  const ri = RISER.inner;
  for (const x of [x0 - 0.02, m1 + 0.02]) {
    turned(still, mats.galv(), wall(R + 0.001, R + 0.009, x - 0.02, x + 0.02), { axis: "x", from: Math.PI * 0.96, sweep: Math.PI * 1.08, seg: 48 });
    for (const a of [Math.PI + 0.62, Math.PI - 0.62, TAU - 0.25]) {
      const n = node(still, x, 0, 0, { rx: a });
      for (const s of [-1, 1]) box(n, mats.galv(), 0.05, ri - R - 0.03, 0.004, 0, (ri + R - 0.02) / 2, s * 0.017, { r: 0.001 });
      cyl(n, mats.black(), 0.03, 0.024, 0, ri - 0.032, 0, { axis: "z", seg: 24 });
      cyl(n, ss, 0.008, 0.048, 0, ri - 0.032, 0, { axis: "z", seg: 10 });
    }
  }
  return { tail: x0 - 0.2, length: m1 + 0.12 - (x0 - 0.2) };
}

/** Points of the stones that fill a closed outline, on a staggered grid. */
function fillSpots(outline: [number, number][], size: number, keep: (x: number, y: number) => boolean): [number, number][] {
  const xs = outline.map((p) => p[0]);
  const ys = outline.map((p) => p[1]);
  const inside = (x: number, y: number) => {
    let hit = false;
    for (let i = 0, j = outline.length - 1; i < outline.length; j = i++) {
      const [[xi, yi], [xj, yj]] = [outline[i]!, outline[j]!];
      if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) hit = !hit;
    }
    return hit;
  };
  const spots: [number, number][] = [];
  let row = 0;
  for (let y = Math.min(...ys); y < Math.max(...ys); y += size * 0.78, row++)
    for (let x = Math.min(...xs) + (row % 2) * size * 0.43; x < Math.max(...xs); x += size * 0.86) if (inside(x, y) && keep(x, y)) spots.push([x, y]);
  return spots;
}

/** `below` draws the ground, the sump and the pump, cut open; without it only what stands on the berm is built. */
export function makeLeachateRiser(o: { light?: boolean; below?: boolean } = {}): LeachateRiser {
  const below = o.below ?? !o.light;
  return detail(!o.light, () => {
    const group = new THREE.Group();
    group.name = "leachate-riser";
    const Q = RISER;
    const fixed = new THREE.Group();
    const earth = new THREE.Group();
    const pe = plantMats.hdpe();
    const ss = plantMats.stainless();
    const galv = mats.galv();
    const D = Q.depth;
    const k = Math.hypot(1, Q.slope);
    /** Upward from the slope, and down along it. */
    const n = v3(1 / k, Q.slope / k, 0);
    const down = v3(Q.slope / k, -1 / k, 0);
    const foot = Q.slope * D;
    const rise = foot + Q.floor;
    const end = rise + Q.sump * 2;
    const right = end + 2.1;
    const level0 = -D + Q.sump;

    /* The pipe's line: out of the berm, down the slope, round into the sump. */
    const origin = n.clone().multiplyScalar(Q.bed + Q.outer);
    const axisY = -D + Q.bed + Q.outer;
    const corner = origin.clone().addScaledVector(down, (origin.y - axisY) / -down.y);
    const head = origin.clone().addScaledVector(down, -1.0);
    const mouth = origin.clone().addScaledVector(down, below ? 1.75 : 3.5);
    const tail = v3(rise - 0.06, axisY, 0);
    const run = route([mouth, corner, tail], Q.bend).pts;
    sweep(fixed, pe, [head, mouth], Q.outer, 44);
    // Fusion beads every 40 ft are out of sight; the one at the cut and one above it are not.
    if (isFine()) for (const s of [0.55]) turned(standAlong(fixed, origin.clone().addScaledVector(down, s), down), pe, [[Q.outer, -0.016], [Q.outer + 0.011, -0.008], [Q.outer + 0.004, 0], [Q.outer + 0.011, 0.008], [Q.outer, 0.016]], { seg: 44 });

    const pumpAt = v3(Q.pump, axisY - 0.012, 0);
    const rotor = new THREE.Group();
    if (below) {
      // The bore stays open where the line is straight, so more points there only help the bend.
      halfPipe(fixed, pe, run, Q.inner, Q.outer, cutRed());
      turned(fixed, pe, wall(0, Q.outer, tail.x, tail.x + 0.03), { axis: "x", from: Math.PI, sweep: Math.PI, at: v3(0, axisY, 0), seg: 48, cut: cutRed() });
      turned(standAlong(fixed, mouth, down), cutRed(), wall(Q.inner, Q.outer + 0.0005, -0.002, 0.002), { seg: 48 });
      if (isFine()) {
        // Half-inch holes, six inches apart, through the length that lies in the sump.
        const hole = new THREE.CylinderGeometry(0.0064, 0.0064, 0.004, 10);
        const rows: THREE.Matrix4[] = [];
        const q = new THREE.Quaternion();
        for (let i = 0, x = corner.x + 0.35; x < tail.x - 0.08; x += 0.0762, i++)
          for (let j = 0; j < 7; j++) {
            const a = Math.PI + ((j + 0.5 + (i % 2) * 0.5) * Math.PI) / 7.5;
            const d = v3(0, Math.cos(a), Math.sin(a));
            rows.push(new THREE.Matrix4().compose(d.clone().multiplyScalar(Q.inner - 0.0005).add(v3(x, axisY, 0)), q.setFromUnitVectors(UP, d).clone(), v3(1, 1, 1)));
          }
        const im = new THREE.InstancedMesh(hole, soils.gravelBed, rows.length);
        rows.forEach((m, i) => im.setMatrixAt(i, m));
        im.computeBoundingSphere();
        group.add(im);
      }

      /* The ground, cut on the pipe's own plane. */
      const z = -Q.slab / 2;
      const slab = (mat: THREE.Material, pts: [number, number][], deep: number = Q.slab, at = z) => prism(earth, mat, pts, deep, "xy", at, { bevel: 0 });
      const left = -6;
      const crest = 1.05;
      const cy = -crest / Q.slope;
      const liner: [number, number][] = [[crest, cy], [foot, -D], [rise, -D], [end, level0], [right, level0]];
      const lifted = (dy: number, dx = 0) => liner.map(([x, y]): [number, number] => [x + dx, y + dy]);
      const clayT = 0.62;
      slab(soils.backfill, [[left, 0], [0, 0], [crest, cy], ...lifted(-clayT), [right, -D - 1.7], [left, -D - 1.7]].map(([x, y]): [number, number] => [x!, y!]));
      slab(soils.clay, [...liner, ...lifted(-clayT).reverse()]);
      // Topsoil and the gravel of the berm road.
      slab(soils.topsoil, [[left, 0], [0, 0], [0, 0.06], [left, 0.06]]);
      // The liner: 60 mil sheet and a cushion under the stone, drawn four times as thick as they are so they can be seen.
      for (const [mat, a, b] of [[pe, 0, 0.012], [feltGrey, 0.012, 0.024]] as const) slab(mat, [...lifted(a), ...lifted(b).reverse()], Q.slab + 0.008, z);
      // It runs back under the berm and down into its anchor trench.
      slab(pe, [[-2.4, cy], [crest, cy], [crest, cy + 0.012], [-2.4, cy + 0.012]], Q.slab + 0.008, z);
      slab(pe, [[-2.4, -1.05], [-2.388, -1.05], [-2.388, cy], [-2.4, cy]], Q.slab + 0.008, z);
      // Stone round the pipe, up to a filter fabric.
      const over = 0.74;
      const flat = level0 + 0.5;
      const meet = (over - flat) * Q.slope;
      const stone: [number, number][] = [...lifted(0.024), [right, flat], [meet, flat], [crest, cy + over]];
      slab(soils.gravelBed, stone, Q.slab - 0.06, z - 0.035);
      slab(feltGrey, [[right, flat], [right, flat + 0.014], [meet + 0.02, flat + 0.014], [crest, cy + over + 0.015], [crest, cy + over], [meet, flat]], Q.slab + 0.006, z);
      if (isFine()) {
        const near = (x: number, y: number) => {
          const p = v3(x, y, 0);
          const along = p.clone().sub(origin).dot(down);
          const onSlope = x < corner.x ? p.clone().sub(origin).addScaledVector(down, -along).length() : Infinity;
          const onFloor = x > corner.x - 0.1 && x < tail.x + 0.05 ? Math.abs(y - axisY) : Infinity;
          return Math.min(onSlope, onFloor);
        };
        const size = 0.075;
        const linerY = (x: number) => Math.min(level0, Math.max(-D, -x / Q.slope, -D + (x - rise) / 2));
        const clear = (x: number, y: number) => near(x, y) > Q.outer + size * 0.42 && x < right - 0.04 && y > linerY(x) + 0.024 + size * 0.5;
        gravelFace(group, fillSpots(stone, size, clear), size, 11);
      }
      // Waste over it with a day's cover part way up, and soil on top.
      const top = (x: number) => (x < 2.4 ? 0.36 + (x - crest) * 0.55 : 1.1 + (x - 2.4) * 0.035);
      const face: [number, number][] = [[crest, cy + over + 0.015], [meet + 0.02, flat + 0.014], [right, flat + 0.014], [right, top(right)], [2.4, top(2.4)], [crest, top(crest)]];
      slab(soils.oldWaste, face);
      slab(soils.backfill, [[crest - 0.35, 0.02], [crest, top(crest)], [2.4, top(2.4)], [right, top(right)], [right, top(right) + 0.3], [2.3, top(2.4) + 0.3], [crest - 0.55, 0.03]]);
      const cover = (x: number) => -1.55 + (x - 8) * 0.02;
      slab(soils.backfill, [[6.7, cover(6.7)], [right, cover(right)], [right, cover(right) + 0.16], [6.25, cover(6.7) + 0.16]], Q.slab + 0.004, z);
      if (isFine()) {
        const spots = (r: () => number, w: number): [number, number] => {
          for (;;) {
            const x = crest + 0.5 + w / 2 + r() * (right - crest - 0.6 - w);
            const y = flat + 0.1 + r() * (top(right) - flat);
            const low = Math.max(flat + 0.08, cy + over + 0.08 - (x - w / 2 - crest) / Q.slope);
            if (y > low && y < top(x) - 0.06 && Math.abs(y - cover(x) - 0.08) > 0.13) return [x, y];
          }
        };
        wasteFace(group, 58, spots, 41, 1.7);
      }

      /* The pump on the floor of the pipe, its hose, cable and the wire rope that hauls it out. */
      const still = new THREE.Group();
      const p = submersible(still, rotor);
      still.position.copy(pumpAt);
      fixed.add(still);
      const lay = (dy: number, dz: number, from: V3) => {
        const line = route([origin.clone().addScaledVector(down, -0.9), corner, tail], Q.bend).pts.map((q) => q.clone().add(v3(0, dy, dz)));
        return [from, ...line.filter((q) => q.x < from.x - 0.35).reverse()];
      };
      const mainHose = lay(-0.12, -0.055, v3(pumpAt.x + p.tail + 0.03, pumpAt.y, 0));
      const smooth = (pts: V3[]) => new THREE.CatmullRomCurve3(pts, false, "centripetal").getPoints(isFine() ? 90 : 20);
      sweep(fixed, mats.hose(), smooth(mainHose), 0.031, 16);
      sweep(fixed, cableSkin, smooth(lay(-0.145, -0.11, v3(pumpAt.x + p.tail + 0.12, pumpAt.y + 0.05, -0.045))), 0.0095, 10);
      sweep(fixed, ss, smooth(lay(-0.07, -0.13, v3(pumpAt.x + p.tail + 0.15, pumpAt.y + 0.075, -0.02))), 0.004, 6);
      if (isFine())
        for (const s of [0.055, 0.095]) turned(standAlong(fixed, v3(pumpAt.x + p.tail + s, pumpAt.y, 0), v3(1, 0, 0)), ss, wall(0.031, 0.0345, -0.006, 0.006), { seg: 24 });
    }

    /* At the head: blind flange with glands, then check valve, meter, gauge, ball valve and the main to the tank. */
    const cap = standAlong(fixed, head, down.clone().negate());
    turned(cap, pe, [[Q.outer - 0.02, -0.06], [Q.outer + 0.075, -0.06], [Q.outer + 0.075, -0.012], [Q.outer - 0.02, -0.012]], { seg: 48 });
    turned(cap, ss, wall(0, Q.outer + 0.075, 0, 0.016), { seg: 48 });
    if (isFine()) for (let i = 0; i < 16; i++) cyl(cap, galv, 0.0145, 0.12, Math.cos((i * TAU) / 16) * (Q.outer + 0.042), -0.022, Math.sin((i * TAU) / 16) * (Q.outer + 0.042), { seg: 6 });
    cyl(cap, ss, 0.044, 0.07, 0.05, 0.04, 0, { seg: 6 });
    cyl(cap, ss, 0.018, 0.05, -0.08, 0.035, 0.08, { seg: 6 });
    const shackle = new THREE.Mesh(new THREE.TorusGeometry(0.03, 0.007, 8, 20), galv);
    shackle.position.set(-0.1, 0.045, -0.06);
    cap.add(shackle);
    const r2 = 1.1875 * INCH;
    const out = head.clone().addScaledVector(down, -0.03);
    const py = 1.12;
    const pz = 0;
    const X = v3(-1, 0, 0);
    pipe(fixed, ss, [out, out.clone().addScaledVector(down, -0.28), v3(out.x - 0.5, py, pz), v3(-4.55, py, pz), v3(-4.55, 0.02, pz)], r2, { bend: 0.1 });
    const spool = v3(0, py, pz);
    const on = (x: number) => spool.clone().setX(x);
    // Swing check: a round body with a bolted cover on top, and its arrow.
    flanges(fixed, ss, on(-1.92), X, r2);
    flanges(fixed, ss, on(-2.24), X, r2);
    sphere(fixed, plantMats.iron(), 0.066, -2.08, py, pz, { seg: facets(24) });
    cyl(fixed, plantMats.iron(), 0.044, 0.25, -2.08, py, pz, { axis: "x", seg: facets(24) });
    cyl(fixed, plantMats.iron(), 0.056, 0.05, -2.08, py + 0.07, pz, { seg: facets(24) });
    cyl(fixed, plantMats.iron(), 0.072, 0.018, -2.08, py + 0.1, pz, { seg: facets(24) });
    if (isFine()) for (let i = 0; i < 6; i++) cyl(fixed, galv, 0.0085, 0.022, -2.08 + Math.cos((i * TAU) / 6) * 0.058, py + 0.115, pz + Math.sin((i * TAU) / 6) * 0.058, { seg: 6 });
    // Magnetic flow meter: a coil housing between flanges, its transmitter on a neck.
    flanges(fixed, ss, on(-2.72), X, r2);
    flanges(fixed, ss, on(-3.02), X, r2);
    turned(fixed, mats.white(), [[r2, -0.1], [0.06, -0.1], [0.084, -0.075], [0.084, 0.075], [0.06, 0.1], [r2, 0.1]], { axis: "x", at: on(-2.87), seg: 36 });
    cyl(fixed, mats.white(), 0.022, 0.12, -2.87, py + 0.12, pz, { seg: facets(18) });
    box(fixed, mats.white(), 0.17, 0.13, 0.1, -2.87, py + 0.24, pz, { r: 0.02, seg: 3 });
    box(fixed, screenMat, 0.1, 0.05, 0.006, -2.87, py + 0.255, pz + 0.051, { r: 0 });
    tube(fixed, mats.hose(), [v3(-2.79, py + 0.2, pz), v3(-2.7, py + 0.08, pz - 0.02), v3(-2.95, 0.78, pz - 0.36), v3(-3.24, 0.74, pz - 0.62), v3(-3.25, 0.92, pz - 0.69)], 0.007, { seg: 24, radial: 6 });
    gauge(fixed, on(-3.32).add(v3(0, r2, 0)), UP, v3(0, 0, 1), 0.38);
    ballValve(fixed, on(-3.75), X, r2);
    // Sample tap.
    bar(fixed, ss, on(-4.1).add(v3(0, 0, r2)), on(-4.1).add(v3(0, 0, r2 + 0.09)), 0.0085, 8);
    ballValve(fixed, on(-4.1).add(v3(0, 0, r2 + 0.1)), v3(0, 0, 1), 0.0085, false);
    tube(fixed, ss, [on(-4.1).add(v3(0, 0, r2 + 0.12)), on(-4.1).add(v3(0, -0.01, r2 + 0.16)), on(-4.1).add(v3(0, -0.07, r2 + 0.17))], 0.0085, { seg: 8, radial: 8 });
    // Containment pipe round the buried main, boot at the ground, and pipe stands.
    cyl(fixed, pe, 0.084, 0.5, -4.55, 0.1, pz, { seg: facets(28) });
    turned(fixed, mats.black(), [[r2, 0.44], [r2 + 0.01, 0.44], [0.092, 0.35], [0.092, 0.27], [0.084, 0.27]], { at: v3(-4.55, 0, pz), seg: 28 });
    for (const x of [-1.72, -2.5, -3.5]) {
      box(fixed, galv, 0.05, py - r2 - 0.05, 0.05, x, (py - r2 + 0.05) / 2, pz, { r: 0.003 });
      box(fixed, galv, 0.2, 0.012, 0.2, x, 0.066, pz, { r: 0.002 });
      turned(fixed, galv, wall(r2, r2 + 0.006, x - 0.025, x + 0.025), { axis: "x", at: v3(0, py, pz), seg: 20 });
    }
    // Pump panel on two posts.
    const panel = node(fixed, -3.35, 0.05, pz - 0.75);
    for (const s of [-1, 1]) box(panel, galv, 0.05, 1.75, 0.05, s * 0.32, 0.875, -0.12, { r: 0.003 });
    for (const y of [0.95, 1.55]) box(panel, galv, 0.72, 0.045, 0.03, 0, y, -0.08, { r: 0.002 });
    box(panel, mats.white(), 0.6, 0.8, 0.26, 0, 1.25, 0.06, { r: 0.012 });
    box(panel, mats.white(), 0.56, 0.76, 0.02, 0, 1.25, 0.2, { r: 0.006 });
    box(panel, mats.black(), 0.2, 0.14, 0.012, -0.12, 1.42, 0.214, { r: 0.004 });
    box(panel, screenMat, 0.16, 0.1, 0.006, -0.12, 1.42, 0.222, { r: 0 });
    for (const [i, m] of [mats.red(), plantMats.safety(), mats.black()].entries()) cyl(panel, m, 0.014, 0.022, 0.1 + i * 0.06, 1.42, 0.22, { axis: "z", seg: facets(18) });
    prism(panel, mats.white(), [[-0.12, 1.68], [0.32, 1.66], [0.32, 1.67], [-0.12, 1.74]], 0.68, "zy", 0, { bevel: 0.003 });
    pipe(panel, galv, [v3(-0.2, 0.86, 0.06), v3(-0.2, 0.1, 0.06), v3(-0.2, 0.1, 0.5), v3(1.9, 0.1, 0.5)], 0.0165, { bend: 0.08 });
    // From the conduit's end the pump cable goes in flexible hose to its gland on the cap.
    const gland = cap.position.clone().add(v3(-0.08, 0.05, 0.08).applyQuaternion(cap.quaternion));
    tube(fixed, mats.hose(), [v3(-1.46, 0.15, pz - 0.25), v3(-1.3, 0.17, pz - 0.16), v3(gland.x - 0.22, gland.y - 0.08, pz + 0.04), gland], 0.0125, { seg: 24, radial: 8 });

    group.add(finish(earth, { mudTop: -100, mudBottom: -101, mud: 0, dust: 0.12 }), finish(fixed, { mudTop: 0.35, mudBottom: 0.06, mud: 0, dust: 0.3 }));
    const spin = finish(rotor);
    spin.position.copy(pumpAt);
    group.add(spin);

    /* Leachate in the sump: its face on the cut and its surface running back from it. */
    const pool = new THREE.BufferGeometry();
    pool.setAttribute("position", new THREE.Float32BufferAttribute(new Float32Array(8 * 3), 3));
    pool.setAttribute("normal", new THREE.Float32BufferAttribute([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0], 3));
    pool.setIndex([0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
    const water = new THREE.Mesh(pool, sumpWater);
    water.renderOrder = 3;
    water.frustumCulled = false;
    water.userData.noShadow = true;
    group.add(water);
    const set = (s: { level?: number; shaft?: number }) => {
      // The wheels face the intake at +x, so they turn backwards about x.
      if (s.shaft !== undefined) spin.rotation.x = -s.shaft;
      if (s.level === undefined) return;
      const h = THREE.MathUtils.clamp(s.level, 0, Q.sump);
      const y = -D + 0.025 + h;
      const [xl, xr] = [foot - h * Q.slope, rise + h * 2];
      const P = pool.getAttribute("position") as THREE.BufferAttribute;
      const f = 0.03;
      [[foot, -D + 0.025, f], [rise, -D + 0.025, f], [xr, y, f], [xl, y, f], [xl, y, f], [xr, y, f], [xr, y, -Q.slab], [xl, y, -Q.slab]].forEach(([a, b, c], i) => P.setXYZ(i, a!, b!, c!));
      P.needsUpdate = true;
      water.visible = below && h > 0.002;
    };
    set({ level: 0.55, shaft: 0 });
    return { group, set, ports: { outlet: { at: v3(-4.55, -0.15, pz), dir: v3(0, -1, 0) } }, pump: pumpAt.clone() };
  });
}
const sumpWater = new THREE.MeshPhysicalMaterial({ color: "#3a2a12", roughness: 0.08, clearcoat: 1, clearcoatRoughness: 0.05, transparent: true, opacity: 0.46, depthWrite: false, envMapIntensity: 0.9 });

/* ════════════════════════ Truck loading rack ════════════════════════ */

export const RACK = {
  /** Deck and the height the arm swings at. */
  deck: 3.35,
  arm: 4.4,
  /** Inner and outer links, and the drop tube. */
  inner: 1.7,
  outer: 1.55,
  drop: 1.85,
  /** Rim of the tanker's manway above the ground, and how far down the drop tube the cone that sits on it is. */
  hatch: 3.2,
  cone: 0.72,
  /** Middle of the truck lane from the rack's own middle. */
  lane: 2.9,
  pipe: 1.75 * INCH,
  base: [-0.9, 0.5] as [x: number, z: number],
  /** Parked, the drop tube hangs past the end of the deck, clear of rail, post and roof. */
  stowed: 32 * DEG,
} as const;

export interface LoadingRack {
  group: THREE.Group;
  /** 0 parked along the rack to 1 in the tanker's hatch. It swings first and lowers last. `shaft` turns the loading pump's coupling. */
  set(s: { arm?: number; shaft?: number }): void;
  /** `hatch` is the middle of the manway rim that the lowered arm sits on: park the tanker so its own is there. `tip` is the end of the drop tube then. */
  ports: { inlet: Port; hatch: V3; tip: V3 };
}

/** A closed motor on its feet, shaft towards −x. */
function motor(parent: THREE.Object3D, r: number, len: number) {
  const m = plantMats.iron();
  turned(parent, m, [[0, 0], [r * 0.5, 0], [r * 0.62, 0.02], [r, 0.035], [r, len - 0.03], [r * 0.96, len], [0, len]], { axis: "x", seg: 40 });
  if (isFine())
    for (let i = 0; i < 32; i++) {
      const a = (i * TAU) / 32;
      if (Math.abs(a - Math.PI) < 0.4) continue;
      const f = box(parent, m, len - 0.07, r * 0.16, 0.004, len / 2, Math.cos(a) * r * 1.06, Math.sin(a) * r * 1.06, { r: 0 });
      f.rotation.x = a;
    }
  turned(parent, mats.black(), [[0, len + 0.09], [r * 0.6, len + 0.09], [r * 1.08, len + 0.07], [r * 1.08, len - 0.01], [r * 1.04, len - 0.01], [r * 1.04, len + 0.06], [0, len + 0.08]], { axis: "x", seg: 40 });
  box(parent, m, len * 0.42, r * 0.7, r * 0.8, len * 0.5, r * 0.25, -r * 1.25, { r: 0.01 });
  for (const z of [-1, 1]) box(parent, m, len * 0.7, 0.03, r * 0.5, len / 2, -r * 1.08, z * r * 0.8, { r: 0.004 });
}

/** A ball-bearing swivel: two grooved rings with a grease nipple, along `dir`. */
function swivel(parent: THREE.Object3D, at: V3, dir: V3, r: number) {
  const n = standAlong(parent, at, dir);
  turned(n, metals.cast, [[r, -0.06], [r + 0.018, -0.06], [r + 0.03, -0.045], [r + 0.03, -0.004], [r + 0.024, -0.002], [r + 0.024, 0.002], [r + 0.03, 0.004], [r + 0.03, 0.045], [r + 0.018, 0.06], [r, 0.06]], { seg: 32 });
  if (isFine()) for (let i = 0; i < 8; i++) cyl(n, mats.galv(), 0.006, 0.108, Math.cos((i * TAU) / 8) * (r + 0.022), 0, Math.sin((i * TAU) / 8) * (r + 0.022), { seg: 6 });
}

export const makeLoadingRack = (o: { light?: boolean } = {}): LoadingRack => atOnce(racking(o));
/** The same in short steps, for `slowly`. */
export function* racking(o: { light?: boolean } = {}): Generator<void, LoadingRack> {
  return yield* detailing(!o.light, (function* (): Generator<void, LoadingRack> {
    const group = new THREE.Group();
    group.name = "loading-rack";
    const K = RACK;
    const g = new THREE.Group();
    const frame = plantMats.shell();
    const yellow = plantMats.handrail();
    const ss = plantMats.stainless();
    const galv = mats.galv();
    const grate = mats.grate();
    const con = mats.concrete();
    const [bx, bz] = K.base;

    /* Spill pad: a slab with a rolled curb and a grated trench down the wheel side. */
    const [px, pz0, pz1] = [6.5, 1.1, 5.0];
    prism(g, con, [[-px, pz0], [px, pz0], [px, pz1], [-px, pz1]], 0.24, "xz", -0.07, { bevel: 0.012 });
    for (const z of [pz0 + 0.1, pz1 - 0.1]) prism(g, con, [[z - 0.1, 0.03], [z + 0.1, 0.03], [z + 0.06, 0.15], [z - 0.06, 0.15]], 2 * px, "zy", 0, { bevel: 0.01 });
    box(g, mats.black(), 2 * px - 0.4, 0.004, 0.26, 0, 0.053, pz1 - 0.5, { r: 0 });
    if (isFine()) for (let x = -px + 0.25; x < px - 0.2; x += 0.045) box(g, galv, 0.006, 0.022, 0.27, x, 0.058, pz1 - 0.5, { r: 0 });
    prism(g, con, [[-2.5, -1.35], [2.4, -1.35], [2.4, pz0], [-2.5, pz0]], 0.2, "xz", -0.05, { bevel: 0.012 });

    /* Steel: four posts, deck, stairs, rails with a chain gap at the arm, and a roof. */
    yield;
    const [w, d] = [1.7, 0.72];
    const roofY = 6.1;
    for (const x of [-w, w])
      for (const z of [-d, d]) {
        box(g, frame, 0.14, roofY - 0.05, 0.14, x, roofY / 2 + 0.05, z, { r: 0.006 });
        box(g, frame, 0.3, 0.02, 0.3, x, 0.06, z, { r: 0.002 });
        if (isFine()) for (const a of [-1, 1]) for (const b of [-1, 1]) cyl(g, galv, 0.011, 0.06, x + a * 0.11, 0.09, z + b * 0.11, { seg: 6 });
      }
    for (const z of [-d, d]) {
      beam(g, frame, v3(-w, K.deck - 0.13, z), v3(w, K.deck - 0.13, z), 0.1, 0.2);
      beam(g, frame, v3(-w, roofY, z), v3(w, roofY, z), 0.1, 0.16);
    }
    for (const x of [-w, 0, w]) beam(g, frame, v3(x, K.deck - 0.12, -d), v3(x, K.deck - 0.12, d), 0.08, 0.16);
    beam(g, frame, v3(-w, 0.4, -d), v3(w, K.deck - 0.25, -d), 0.06, 0.06);
    beam(g, frame, v3(w, 0.4, -d), v3(-w, K.deck - 0.25, -d), 0.06, 0.06);
    box(g, grate, 2 * w + 0.14, 0.04, 2 * d + 0.14, 0, K.deck - 0.02, 0, { r: 0.002 });
    stairs(g, yellow, grate, yellow, v3(w + 4.1, 0.06, -0.3), v3(w + 0.08, K.deck, -0.3), 0.8, { rise: 0.205 });
    rail(g, yellow, [v3(w, K.deck, 0.14), v3(w, K.deck, d), v3(0.35, K.deck, d)], { h: 1.07, posts: 1.1, toe: yellow });
    rail(g, yellow, [v3(w, K.deck, -d), v3(-w, K.deck, -d), v3(-w, K.deck, d), v3(-0.35, K.deck, d)], { h: 1.07, posts: 1.2, toe: yellow });
    // Gate to the truck: two chains.
    for (const y of [0.5, 1.05]) tube(g, galv, [v3(-0.35, K.deck + y, d), v3(0, K.deck + y - 0.09, d), v3(0.35, K.deck + y, d)], 0.006, { seg: 14, radial: 5 });
    // Ribbed roof on two purlins, pitched to the back.
    yield;
    const tilt = 0.09;
    for (const x of [-w, 0, w]) beam(g, frame, v3(x, roofY + 0.2, d + 0.75), v3(x, roofY + 0.2 - (2 * d + 1.15) * tilt, -d - 0.4), 0.06, 0.12);
    if (isFine()) {
      const ribs: [number, number][] = [];
      for (let x = -w - 0.45; x < w + 0.44; x += 0.2) ribs.push([x, 0], [x + 0.03, 0.035], [x + 0.07, 0.035], [x + 0.1, 0]);
      const under = [...ribs].reverse().map(([x, y]): [number, number] => [x, y - 0.0016]);
      const roof = new THREE.Group();
      prism(roof, mats.white(), [...ribs, ...under], 2 * d + 1.2, "xy", 0, { bevel: 0 });
      roof.position.set(0, roofY + 0.275 - (d + 0.575) * tilt, 0.17);
      roof.rotation.x = -Math.atan(tilt);
      g.add(roof);
    } else sheet(g, mats.white(), 2 * w + 0.9, 2 * d + 1.2, 0.01, 0, roofY + 0.25, 0.17);
    lamp(g, mats.dark(), mats.reflector(), 0.9, roofY - 0.02, d + 0.55, { w: 0.42, h: 0.2, d: 0.14, pitch: 1.1 });

    /* Loading pump: end-suction casing, coupling under a guard, motor, all on a grouted base. */
    yield;
    const pump = node(g, -0.35, 0.05, -1.0 + 0.1);
    box(pump, frame, 1.25, 0.08, 0.42, 0.2, 0.05, 0, { r: 0.006 });
    const py = 0.34;
    const volute = plantMats.iron();
    turned(node(pump, -0.28, py, 0), volute, [[0.045, -0.07], [0.09, -0.07], [0.13, -0.045], [0.15, -0.03], [0.15, 0.03], [0.13, 0.045], [0.09, 0.05], [0.06, 0.09], [0.05, 0.16], [0.03, 0.16]], { axis: "x", seg: 44 });
    // The volute grows round the wheel and leaves upwards.
    const scroll = Array.from({ length: 31 }, (_, i) => {
      const a = -0.5 * Math.PI + (i / 30) * 1.75 * Math.PI;
      return v3(-0.28, py + Math.cos(a) * 0.125, Math.sin(a) * 0.125);
    });
    sweep(pump, volute, scroll, (_s, i) => 0.03 + (0.03 * i) / 30, 16);
    box(pump, volute, 0.05, 0.18, 0.2, -0.28, 0.17, 0, { r: 0.006 });
    const mot = node(pump, 0.22, py, 0);
    motor(mot, 0.13, 0.42);
    box(pump, frame, 0.36, 0.09, 0.3, 0.43, 0.13, 0, { r: 0.004 });
    turned(pump, plantMats.safety(), wall(0.075, 0.079, -0.1, 0.2), { axis: "x", from: -115 * DEG, sweep: 230 * DEG, at: v3(0, py, 0), seg: 32 });
    const r = K.pipe;
    const sx = -0.35 - 0.28;
    const zp = -0.9;
    const yp = 0.05 + py;
    const X = v3(1, 0, 0);
    // Suction from the tank's draw line, through a strainer.
    pipe(g, ss, [v3(-3.2, yp, zp), v3(sx - 0.14, yp, zp)], r + 0.012);
    flanges(g, ss, v3(sx - 0.1, yp, zp), X, r + 0.012);
    flanges(g, ss, v3(-3.17, yp, zp), X, r + 0.012, { single: true });
    turned(g, volute, wall(r + 0.012, r + 0.075, -0.1, 0.1), { axis: "x", at: v3(-1.25, yp, zp), seg: 32 });
    bar(g, volute, v3(-1.25, yp, zp), v3(-1.12, yp - 0.22, zp), 0.06, facets(22));
    for (const x of [-1.4, -1.1]) flanges(g, ss, v3(x, yp, zp), X, r + 0.012);
    butterfly(g, ss, v3(-2.3, yp, zp), X, r + 0.012, UP);
    box(g, mats.red(), 0.24, 0.012, 0.02, -2.22, yp + r + 0.19, zp, { r: 0.003 });
    // Discharge: up, through a bellows, batch meter and set-stop valve, then up a post to the arm.
    yield;
    const riserX = bx;
    pipe(g, ss, [v3(sx, yp + 0.13, zp + 0.125), v3(sx, 0.86, zp + 0.125)], r, { weld: false });
    bellows(g, ss, v3(sx, 0.98, zp + 0.125), UP, r);
    pipe(g, ss, [v3(sx, 1.1, zp + 0.125), v3(sx, 1.35, zp + 0.125), v3(1.05, 1.35, zp + 0.125), v3(1.05, 1.35, bz), v3(riserX, 1.35, bz), v3(riserX, K.arm - 0.06, bz)], r, { bend: 0.14 });
    const meter = v3(0.25, 1.35, zp + 0.125);
    flanges(g, ss, meter.clone().add(v3(-0.19, 0, 0)), X, r);
    flanges(g, ss, meter.clone().add(v3(0.19, 0, 0)), X, r);
    cyl(g, volute, 0.13, 0.22, meter.x, meter.y, meter.z, { axis: "z", seg: facets(32) });
    cyl(g, mats.white(), 0.1, 0.12, meter.x, meter.y + 0.2, meter.z - 0.02, { axis: "z", seg: facets(28) });
    cyl(g, plantMats.face(), 0.085, 0.004, meter.x, meter.y + 0.2, meter.z - 0.082, { axis: "z", seg: facets(28) });
    box(g, screenMat, 0.1, 0.035, 0.004, meter.x, meter.y + 0.21, meter.z - 0.086, { r: 0 });
    const gate = v3(0.35, 1.35, bz);
    flanges(g, ss, gate.clone().add(v3(-0.12, 0, 0)), X, r);
    flanges(g, ss, gate.clone().add(v3(0.12, 0, 0)), X, r);
    box(g, volute, 0.1, 0.24, 0.17, gate.x, gate.y + 0.04, gate.z, { r: 0.02 });
    bar(g, ss, gate.clone().add(v3(0, 0.15, 0)), gate.clone().add(v3(0, 0.34, 0)), 0.012, 10);
    handwheel(node(g, gate.x, gate.y + 0.33, gate.z), mats.red(), 0.1, 4);
    for (const y of [2.4, K.deck + 0.5]) {
      turned(g, galv, wall(r, r + 0.006, y - 0.025, y + 0.025), { at: v3(riserX, 0, bz), seg: 22 });
      beam(g, galv, v3(riserX, y, bz + r), v3(riserX, y, d), 0.05, 0.05);
    }
    // Ground reel, its clamp and lead, and a push-button station.
    turned(g, volute, [[0.03, -0.05], [0.14, -0.05], [0.14, -0.04], [0.1, -0.03], [0.1, 0.03], [0.14, 0.04], [0.14, 0.05], [0.03, 0.05]], { axis: "z", at: v3(w, 1.75, d + 0.13), seg: 32 });
    tube(g, plantMats.gasPipe(), [v3(w - 0.09, 1.72, d + 0.13), v3(w - 0.12, 1.2, d + 0.2), v3(w - 0.06, 0.95, d + 0.2), v3(w - 0.02, 1.2, d + 0.16)], 0.005, { seg: 18, radial: 6 });
    box(g, mats.red(), 0.03, 0.12, 0.025, w - 0.02, 1.24, d + 0.15, { r: 0.005 });
    const push = node(g, 0.95, K.deck + 1.1, d + 0.02);
    box(push, galv, 0.16, 0.26, 0.09, 0, 0, 0, { r: 0.008 });
    for (const [i, m] of [plantMats.gasPipe(), mats.red()].entries()) cyl(push, m, 0.02, 0.03, 0, 0.05 - i * 0.1, -0.055, { axis: "z", seg: facets(18) });

    yield;
    group.add(yield* finishing(g, { mudTop: 0.6, mudBottom: 0, mud: 0.5, dust: 0.45 }));
    yield;

    /* The pump's coupling, seen through the ends of its guard. */
    const hub = new THREE.Group();
    turned(hub, metals.machined, wall(0, 0.017, -0.14, 0.24), { axis: "x", seg: 18 });
    for (const x of [-0.015, 0.045]) turned(hub, metals.cast, wall(0.016, 0.055, x, x + 0.045), { axis: "x", seg: 28 });
    for (let i = 0; i < 6; i++) cyl(hub, mats.galv(), 0.006, 0.12, 0.037, Math.cos((i * TAU) / 6) * 0.04, Math.sin((i * TAU) / 6) * 0.04, { axis: "x", seg: 6 });
    const coupling = finish(hub);
    coupling.position.set(-0.35, 0.05 + py, zp);
    if (isFine()) group.add(coupling);

    /* The arm. Four swivels: one turns it about the post, one raises the outer link, two keep the drop tube hanging. */
    const wear: Wear = { mudTop: 100, mudBottom: 99, mud: 0, dust: 0.25 };
    const innerPart = new THREE.Group();
    swivel(innerPart, v3(0, 0, 0), UP, r);
    pipe(innerPart, ss, [v3(0, 0.06, 0), v3(0, 0.24, 0), v3(K.inner, 0.24, 0), v3(K.inner, 0.24, 0.13)], r, { bend: 0.12 });
    swivel(innerPart, v3(K.inner, 0.24, 0.17), v3(0, 0, 1), r);
    // The bracket the balance spring pulls from.
    const anchor = v3(K.inner - 0.5, 0.24 + 0.36, 0.2);
    beam(innerPart, galv, v3(K.inner - 0.5, 0.24, 0), anchor.clone().setZ(0.02), 0.05, 0.06);
    beam(innerPart, galv, anchor.clone().setZ(0), anchor, 0.05, 0.05);
    cyl(innerPart, mats.steel(), 0.014, 0.1, anchor.x, anchor.y, anchor.z, { axis: "z", seg: 12 });
    const outerPart = new THREE.Group();
    pipe(outerPart, ss, [v3(0, 0, 0.04), v3(0, 0, 0.2), v3(K.outer, 0, 0.2), v3(K.outer, 0, 0.06)], r, { bend: 0.12 });
    const lug = v3(0.42, 0.13, 0.2);
    beam(outerPart, galv, v3(lug.x, 0, 0.2), lug, 0.05, 0.05);
    cyl(outerPart, mats.steel(), 0.014, 0.1, lug.x, lug.y, lug.z, { axis: "z", seg: 12 });
    // A handle to steer it by.
    tube(outerPart, yellow, [v3(K.outer - 0.35, -r, 0.2), v3(K.outer - 0.35, -0.3, 0.2), v3(K.outer - 0.35, -0.32, 0.36)], 0.014, { seg: 12, radial: 8 });
    const dropPart = new THREE.Group();
    swivel(dropPart, v3(0, 0, 0.02), v3(0, 0, 1), r);
    pipe(dropPart, ss, [v3(0, 0, -0.03), v3(0, 0, -0.2), v3(0, -0.3, -0.2)], r, { bend: 0.12 });
    swivel(dropPart, v3(0, -0.34, -0.2), UP, r);
    cyl(dropPart, plantMats.stainless(), r, K.drop - 0.4, 0, -0.4 - (K.drop - 0.4) / 2, -0.2, { seg: facets(28), open: true });
    // The cone that closes the hatch round the tube, and a splash deflector at its end.
    turned(dropPart, mats.black(), [[r, -K.cone + 0.1], [r + 0.03, -K.cone + 0.1], [0.32, -K.cone + 0.02], [0.32, -K.cone], [r + 0.02, -K.cone + 0.06], [r, -K.cone + 0.06]], { at: v3(0, 0, -0.2), seg: 36 });
    turned(dropPart, plantMats.stainless(), [[r - 0.004, -K.drop - 0.02], [r + 0.02, -K.drop - 0.06], [r + 0.024, -K.drop - 0.05], [r, -K.drop + 0.01]], { at: v3(0, 0, -0.2), seg: 28 });
    ballValve(dropPart, v3(r + 0.03, -0.42, -0.2), X, 0.01, false);

    const inner = new THREE.Group();
    inner.position.set(riserX, K.arm, bz);
    inner.add(finish(innerPart, wear));
    const outer = new THREE.Group();
    outer.position.set(K.inner, 0.24, 0.17);
    outer.add(finish(outerPart, wear));
    const drop = new THREE.Group();
    drop.position.set(K.outer, 0, 0);
    drop.add(finish(dropPart, wear));
    outer.add(drop);
    inner.add(outer);
    group.add(inner);

    // The balance spring in its can: the can hangs from the bracket, the rod from the outer link.
    yield;
    const canPart = new THREE.Group();
    turned(canPart, plantMats.safety(), [[0, 0.05], [0.05, 0.05], [0.055, 0.06], [0.055, 0.5], [0.05, 0.51], [0.016, 0.51], [0.016, 0.5], [0, 0.5]], { seg: 28 });
    box(canPart, mats.steel(), 0.03, 0.08, 0.02, 0, 0.02, 0, { r: 0.004 });
    const can = finish(canPart, wear);
    const rodPart = new THREE.Group();
    cyl(rodPart, mats.chrome(), 0.011, 0.46, 0, -0.23, 0, { seg: 12 });
    box(rodPart, mats.steel(), 0.03, 0.05, 0.02, 0, -0.01, 0, { r: 0.004 });
    const rod = finish(rodPart, wear);
    inner.add(can, rod);

    // The tube hangs 30 mm behind the inner link's line once the swivels' offsets are added up.
    // Lowered, the cone comes to rest on the hatch.
    const lowered = Math.asin((K.hatch + K.cone - (K.arm + 0.24)) / K.outer);
    const reach = K.inner + K.outer * Math.cos(lowered);
    const aside = outer.position.z - 0.2;
    const swing = Math.asin((K.lane - bz) / Math.hypot(reach, aside)) - Math.atan2(aside, reach);
    const smooth = (a: number, b: number, v: number) => {
      const t = clamp01((v - a) / (b - a));
      return t * t * (3 - 2 * t);
    };
    const lugAt = new THREE.Vector3();
    const pull = new THREE.Vector3();
    const set = (s: { arm?: number; shaft?: number }) => {
      if (s.shaft !== undefined) coupling.rotation.x = s.shaft;
      if (s.arm === undefined) return;
      const a = clamp01(s.arm);
      const pitch = K.stowed + (lowered - K.stowed) * smooth(0.5, 1, a);
      inner.rotation.y = -swing * smooth(0, 0.62, a);
      outer.rotation.z = pitch;
      drop.rotation.z = -pitch;
      lugAt.copy(lug).applyAxisAngle(new THREE.Vector3(0, 0, 1), pitch).add(outer.position);
      lugAt.z = anchor.z;
      pull.copy(lugAt).sub(anchor).normalize();
      can.position.copy(anchor);
      can.quaternion.setFromUnitVectors(UP, pull);
      rod.position.copy(lugAt);
      rod.quaternion.copy(can.quaternion);
    };
    set({ arm: 1, shaft: 0 });
    group.updateMatrixWorld(true);
    const tip = drop.localToWorld(v3(0, -K.drop, -0.2));
    const hatch = drop.localToWorld(v3(0, -K.cone, -0.2));
    set({ arm: 0 });
    return { group, set, ports: { inlet: { at: v3(-3.2, yp, zp), dir: v3(1, 0, 0) }, hatch, tip } };
  })());
}

/* ════════════════════════ For src/studio.ts ════════════════════════ */

/** `option` names the assembly (`tank`, `riser`, `rack`) and may add `open`, `light`, `level=`, `arm=`. */
export function exhibit(option: string) {
  const light = option.includes("light");
  const num = (name: string, fallback: number) => Number(new RegExp(`${name}=(-?[\\d.]+)`).exec(option)?.[1] ?? fallback);
  if (option.includes("riser")) {
    const r = makeLeachateRiser({ light });
    if (light) return { object: r.group, reach: 6 };
    const stand = new THREE.Group();
    r.group.position.set(-9, RISER.depth + 1.7, 0);
    stand.add(r.group);
    return { object: stand, reach: 16, at: (t: number) => r.set({ level: num("level", 0.55), shaft: t }) };
  }
  if (option.includes("rack")) {
    const r = makeLoadingRack({ light });
    return { object: r.group, reach: 7, at: (t: number) => r.set({ arm: num("arm", 1), shaft: t }) };
  }
  const k = makeLeachateTank({ light });
  k.open(option.includes("open"));
  return { object: k.group, reach: 13, at: () => k.set({ level: num("level", 2.4) }) };
}
