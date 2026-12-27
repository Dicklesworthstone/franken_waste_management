/** The compactor's moving parts: what touches must touch, and what passes must clear. */
import { expect, test } from "bun:test";
import { existsSync } from "node:fs";
import { join } from "node:path";
import * as THREE from "three";
import { checkMachineSource, frankensim } from "../engines";
import { COMPACTOR, CROWN, FINAL, farCompactor } from "./compactor";
import { PRESSURE_20, outline, planetPhase, radii, ringPhase, type GearSpec } from "./gears";
import { racking, tanking } from "./leachate";
import { BEVEL, COUNTER, CRANK_Y, GEARBOX, IDLER, INPUT, OUTPUT, jointsAlone, makePowertrain } from "./powertrain";
import { FIRES, GEOMETRY, TIMING, lobe, mesh, open } from "./six";
import { atOnce, slowly } from "./slowly";
import type { XY } from "./solid";
import { rigging } from "./truck";

test("building Storm's compactor alongside the tank farm and truck preserves all four models", async () => {
  // The builders share scratch vectors. Yielding between parts must not change
  // any vertex, normal or transform that the next job will use.
  const jobs = (): Generator<void, { group: THREE.Object3D }>[] => [
    tanking({ light: true }), racking({ light: true }), rigging("tanker", "#c9822b", "light"), farCompactor(0.13),
  ];
  const meshes = ({ group }: { group: THREE.Object3D }) => {
    group.updateMatrixWorld(true);
    const parts: unknown[] = [];
    group.traverseVisible((part) => {
      if (!(part instanceof THREE.Mesh)) return;
      const g: THREE.BufferGeometry = part.geometry;
      const attributes = Object.entries(g.attributes).map(([name, a]) => [name, a.array.slice()]);
      parts.push([part.matrixWorld.toArray(), g.index?.array.slice(), attributes]);
    });
    expect(parts.length).toBeGreaterThan(0);
    return parts;
  };
  const apart = jobs().map((g) => meshes(atOnce(g)));
  const together = await Promise.all(jobs().map((g) => slowly(g)));
  expect(together.map(meshes)).toEqual(apart);
});

const TAU = Math.PI * 2;
const way = (a: XY, b: XY) => Math.atan2(b[1] - a[1], b[0] - a[0]);
const apart = (a: XY, b: XY) => Math.hypot(b[0] - a[0], b[1] - a[1]);
const placed = (g: GearSpec, [x, y]: XY, turn: number): XY[] =>
  outline(g).map((p) => [x + p.x * Math.cos(turn) - p.y * Math.sin(turn), y + p.x * Math.sin(turn) + p.y * Math.cos(turn)]);
const inside = ([x, y]: XY, line: XY[]) => {
  let odd = false;
  for (let i = 0, j = line.length - 1; i < line.length; j = i++) {
    const [a, b] = [line[i]!, line[j]!];
    if (a[1] > y !== b[1] > y && x < ((b[0] - a[0]) * (y - a[1])) / (b[1] - a[1]) + a[0]) odd = !odd;
  }
  return odd;
};
const toLine = ([x, y]: XY, line: XY[]) => {
  let best = Infinity;
  for (let i = 0; i < line.length; i++) {
    const [a, b] = [line[i]!, line[(i + 1) % line.length]!];
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const t = Math.max(0, Math.min(1, ((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy)));
    best = Math.min(best, Math.hypot(x - a[0] - t * dx, y - a[1] - t * dy));
  }
  return best;
};
/** How deep two gears cut into each other, and how wide the gap between them is, at worst over a tooth's turn. */
function fit(m: number, backlash: number, n1: number, p1: XY, n2: number, p2: XY) {
  const spec = (teeth: number): GearSpec => ({ teeth, module: m, pressure: PRESSURE_20, backlash });
  // Only the teeth near the pitch point can touch.
  const pitch: XY = [p1[0] + ((p2[0] - p1[0]) * n1) / (n1 + n2), p1[1] + ((p2[1] - p1[1]) * n1) / (n1 + n2)];
  const near = (line: XY[], r: number) => line.filter((p) => apart(p, pitch) < r * m);
  let [deep, wide] = [0, 0];
  for (let k = 0; k < 12; k++) {
    const turn = 0.3 + (k / 12) * (TAU / n1);
    const a = placed(spec(n1), p1, turn);
    const b = placed(spec(n2), p2, mesh(turn, n1, n2, way(p1, p2)));
    let gap = Infinity;
    for (const [from, to] of [[a, b], [b, a]] as const)
      for (const p of near(from, 6)) {
        const d = toLine(p, near(to, 9));
        if (inside(p, to)) deep = Math.max(deep, d);
        else gap = Math.min(gap, d);
      }
    wide = Math.max(wide, gap);
  }
  return { deep, wide };
}

const M = GEARBOX.module;
const pairs: [string, number, number, number, XY, number, XY][] = [
  ["forward", M, 0.0003, GEARBOX.forward[0], INPUT, GEARBOX.forward[1], COUNTER],
  ["reverse in", M, 0.0003, GEARBOX.reverse[0], INPUT, GEARBOX.reverse[1], IDLER],
  ["reverse out", M, 0.0003, GEARBOX.reverse[1], IDLER, GEARBOX.reverse[2], COUNTER],
  ["low", M, 0.0003, GEARBOX.low[0], COUNTER, GEARBOX.low[1], OUTPUT],
  ["high", M, 0.0003, GEARBOX.high[0], COUNTER, GEARBOX.high[1], OUTPUT],
  ["crank to idler", GEOMETRY.M, 0.00012, TIMING.crank, [0, 0], TIMING.first, GEOMETRY.FIRST],
  ["idler to idler", GEOMETRY.M, 0.00012, TIMING.first, GEOMETRY.FIRST, TIMING.second, GEOMETRY.SECOND],
  ["idler to cam", GEOMETRY.M, 0.00012, TIMING.second, GEOMETRY.SECOND, TIMING.cam, GEOMETRY.CAM],
];
for (const [name, m, backlash, n1, p1, n2, p2] of pairs)
  test(`${name}: ${n1} teeth run with ${n2}, touching and not cutting in`, () => {
    expect(apart(p1, p2)).toBeCloseTo(((n1 + n2) * m) / 2, 9);
    const { deep, wide } = fit(m, backlash, n1, p1, n2, p2);
    console.log(`${name}: cuts in ${(deep * 1e6).toFixed(0)} um, gap ${(wide * 1e6).toFixed(0)} um`);
    expect(deep).toBeLessThan(0.00004);
    // Each tooth is thinned by the backlash, so half of it stands on each side; straight steps along the flanks add a few microns.
    expect(wide).toBeLessThan(backlash + 0.00002);
  });

test("gears that don't run together stay clear of each other", () => {
  const tip = (n: number) => ((n + 2) * M) / 2;
  // The input and countershaft gears of the reverse train share a plane and must pass.
  expect(apart(INPUT, COUNTER) - tip(GEARBOX.reverse[0]) - tip(GEARBOX.reverse[2])).toBeGreaterThan(0.004);
  // The clutch drums stand beside the big gears of the next shaft.
  expect(apart(INPUT, COUNTER) - 0.088 - tip(GEARBOX.forward[1])).toBeGreaterThan(0.004);
  expect(apart(COUNTER, OUTPUT) - 0.088 - tip(GEARBOX.low[1])).toBeGreaterThan(0.004);
});

test("the planets run with the sun and the ring", () => {
  const spec = (teeth: number, internal = false): GearSpec => ({ teeth, module: FINAL.module, pressure: PRESSURE_20, internal });
  const orbit = radii(spec(FINAL.sun)).pitch + radii(spec(FINAL.planet)).pitch;
  let deep = 0;
  for (const w of [0, 0.013, 0.4]) {
    const sun = w * FINAL.ratio;
    const rest = ringPhase(FINAL.planet, FINAL.ring, 0, planetPhase(FINAL.sun, FINAL.planet, 0, 0));
    const [s, r] = [placed(spec(FINAL.sun), [0, 0], sun), placed(spec(FINAL.ring, true), [0, 0], rest)];
    for (let i = 0; i < FINAL.planets; i++) {
      const at = w + (i * TAU) / FINAL.planets;
      const planet = placed(spec(FINAL.planet), [orbit * Math.cos(at), orbit * Math.sin(at)], planetPhase(FINAL.sun, FINAL.planet, at, sun));
      for (const p of planet) {
        if (inside(p, s)) deep = Math.max(deep, toLine(p, s));
        if (!inside(p, r)) deep = Math.max(deep, toLine(p, r));
      }
    }
  }
  console.log(`planets cut in ${(deep * 1e6).toFixed(0)} um`);
  expect(deep).toBeLessThan(0.0001);
});

test("the gearbox keeps the published steps between its speeds", () => {
  const into = GEARBOX.forward[1] / GEARBOX.forward[0];
  const low = (into * GEARBOX.low[1]) / GEARBOX.low[0];
  const high = (into * GEARBOX.high[1]) / GEARBOX.high[0];
  // The sheet's 6.2 and 10.9 km/h forward, and 6.5 in reverse.
  expect(Math.abs(low / high / (10.9 / 6.2) - 1)).toBeLessThan(0.02);
  expect(Math.abs((into * GEARBOX.reverse[0]) / GEARBOX.reverse[2] / (6.5 / 6.2) - 1)).toBeLessThan(0.002);
  expect([BEVEL.pinion, BEVEL.crown, BEVEL.module]).toEqual([CROWN.pinion, CROWN.crown, CROWN.module]);
});

test("each lobe rolls its follower through the lift with nothing between them", () => {
  const { CAM, PIVOT, ROLLER, ROLLER_R, CAM_BASE, KINDS, rock } = GEOMETRY;
  let worst = 0;
  for (const kind of KINDS) {
    const shape = lobe(kind, 720);
    for (let crank = 0; crank < 2 * TAU; crank += 0.21) {
      const a = rock(kind, crank);
      const roller: XY = [PIVOT[0] + ROLLER[0] * Math.cos(a), PIVOT[1] + ROLLER[0] * Math.sin(a)];
      const [c, s] = [Math.cos(-crank / 2), Math.sin(-crank / 2)];
      const turned = shape.map(([x, y]): XY => [CAM[0] + x * c - y * s, CAM[1] + x * s + y * c]);
      worst = Math.max(worst, Math.abs(toLine(roller, turned) - ROLLER_R));
    }
    expect(Math.min(...shape.map(([x, y]) => Math.hypot(x, y)))).toBeCloseTo(CAM_BASE, 4);
  }
  console.log(`a roller is never more than ${(worst * 1e6).toFixed(0)} um off its lobe`);
  expect(worst).toBeLessThan(0.00012);
});

test("no piston meets a valve", () => {
  const { THROW, CON_ROD, CROWN: crown, DECK, rock, pushed } = GEOMETRY;
  let least = Infinity;
  for (let crank = 0; crank < 2 * TAU; crank += 0.01) {
    const top = THROW * Math.cos(crank) + Math.sqrt(CON_ROD ** 2 - (THROW * Math.sin(crank)) ** 2) + crown;
    for (const kind of ["intake", "exhaust"] as const) least = Math.min(least, DECK + 0.001 - pushed(rock(kind, crank)) - top);
  }
  console.log(`closest a valve comes to a piston: ${(least * 1000).toFixed(1)} mm`);
  expect(least).toBeGreaterThan(0.0005);
  // One cylinder fires every third of a turn, and its valves are shut when it does.
  expect([...FIRES].sort((a, b) => a - b).map((f) => Math.round((f / TAU) * 3))).toEqual([0, 1, 2, 3, 4, 5]);
  for (const kind of ["intake", "exhaust"] as const) expect(open(kind, 0)).toBe(0);
});

test("the pair of joints passes the turn through the hitch without a wobble", () => {
  const joints = jointsAlone();
  for (const steer of [0, 0.3, -COMPACTOR.steerMax, COMPACTOR.steerMax])
    for (let a = 0; a < TAU; a += 0.37) {
      const off = joints.set(a, steer) - a;
      expect(Math.abs(Math.atan2(Math.sin(off), Math.cos(off)))).toBeLessThan(1e-9);
    }
});

test("the wheels turn the shafts and the converter as the ratios say", () => {
  const p = makePowertrain();
  const at = (w: number, reverse: boolean) => p.set({ crank: 0, wheels: [w, w, w, w], steer: 0, rock: 0, reverse });
  const input = () => p.rear.children.find((c) => c.position.y === CRANK_Y && c.position.x === 0 && c.position.z === 0)!.rotation.z;
  at(0, false);
  const start = input();
  at(0.5, false);
  const ratio = (57 / 23) * (71 / 25) * (37 / 11) * (1 + 67 / 17);
  expect(input() - start).toBeCloseTo(0.5 * ratio, 6);
  const turned = input();
  at(0.2, true);
  // Backing up in reverse still turns the converter the engine's way.
  expect(input() - turned).toBeCloseTo((0.3 * ratio * (52 / 22)) / (57 / 23), 6);
});

test.skipIf(process.env.FRANKENSIM === undefined && !existsSync(frankensim))("the model stands where FrankenSim's machine puts it", async () => {
  checkMachineSource();
  // The machine began in the landfill app and moved into FrankenSim's own crates. Wherever it is, it must be found.
  const places = ["crates/fs-system/src/landfill/compactor.rs", "apps/landfill/engine-landfill/src/compactor.rs"];
  const texts = await Promise.all(places.map(async (p) => {
    const file = Bun.file(join(frankensim, p));
    return (await file.exists()) ? file.text() : "";
  }));
  const code = texts.find((t) => t.includes("const LIFT_TOWER:"));
  if (code === undefined) throw Error(`FrankenSim's compactor constants are in none of ${places.join(", ")}`);
  console.log(`compared with ${places[texts.indexOf(code)]}`);
  /** The numbers a constant is made of, worked out where it is written as a sum. */
  const said = (name: string): number[] => {
    const text = new RegExp(`const ${name}: [^=]+=\\s*([^;]+);`).exec(code)![1]!.replaceAll("_", "").replace(/[[\]\s]/g, "");
    return text.split(",").filter(Boolean).map((sum) => sum.split("+").reduce((total, term) => {
      const [first, ...rest] = term.replace(/[()]/g, "").split(/(?=[*/])/);
      return total + rest.reduce((v, step) => (step[0] === "*" ? v * Number(step.slice(1)) : v / Number(step.slice(1))), Number(first));
    }, 0));
  };
  const { arm, liftArm, liftTower, steerRear, steerFront } = COMPACTOR;
  const same: [string, number[]][] = [
    ["AXLE_X", [COMPACTOR.axleZ]],
    ["AXLE_Z", [COMPACTOR.axleY]],
    ["TRACK_Y", [COMPACTOR.trackX]],
    ["DRUM_R", [COMPACTOR.drumR]],
    ["TIP_R", [COMPACTOR.tipR]],
    ["DRUM_W", [COMPACTOR.drumW]],
    ["ARM", [arm.z, arm.y]],
    ["LIFT_ARM", [liftArm.z, liftArm.y]],
    ["LIFT_TOWER", [liftTower.z, liftTower.y]],
    ["STEER_REAR", [steerRear.z, steerRear.x]],
    ["STEER_FRONT", [steerFront.z, steerFront.x]],
    ["FINAL_RATIO", [FINAL.ratio]],
    ["BEVEL_RATIO", [CROWN.crown / CROWN.pinion]],
  ];
  for (const [name, ours] of same) {
    const theirs = said(name);
    expect(theirs.length).toBe(ours.length);
    theirs.forEach((v, i) => expect(v).toBeCloseTo(ours[i]!, 9));
  }
  const into = GEARBOX.forward[1] / GEARBOX.forward[0];
  const [low, high] = said("GEAR_RATIO");
  expect(low).toBeCloseTo((into * GEARBOX.low[1]) / GEARBOX.low[0], 9);
  expect(high).toBeCloseTo((into * GEARBOX.high[1]) / GEARBOX.high[0], 9);
  // Written there as 52/22/(57/23).
  expect(code).toContain("REVERSE: f64 = 52.0 / 22.0 / (57.0 / 23.0)");
  expect([...GEARBOX.reverse, ...GEARBOX.forward]).toEqual([22, 24, 52, 23, 57]);
});

test("every point of the drive line has a place", () => {
  const p = makePowertrain();
  let points = 0;
  for (const g of [p.rear, p.front, p.rearAxle])
    g.traverse((o) => {
      if (!(o instanceof THREE.Mesh)) return;
      const at = o.geometry.getAttribute("position").array as Float32Array;
      points += at.length / 3;
      expect(at.every(Number.isFinite)).toBe(true);
    });
  expect(points).toBeGreaterThan(100_000);
});
