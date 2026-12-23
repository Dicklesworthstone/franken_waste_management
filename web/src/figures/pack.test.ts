/** Holds the compaction twin to the engine it runs on. Both files of `bun run physics` must be there. */
import { beforeAll, expect, test } from "bun:test";
import * as THREE from "three";
import { mirrored, type Physics } from "../client/physics";
import { BEVEL, GEARBOX } from "../models/powertrain";
import { COMPACTOR, FINAL, makeCompactor, stand } from "../models/compactor";
import { halfTooth, PRESSURE_20, type GearSpec } from "../models/gears";
import { physics } from "../physics-node";
import { day, MOST, OPENING, settled, verdict, work, type Lane, type Run } from "./pack-job";

const roll = (engine: Physics, lane: Lane): Run => {
  const job = work(engine, lane);
  for (;;) {
    const step = job.next();
    if (step.done) return step.value;
  }
};
let engine: Physics;
beforeAll(async () => {
  engine = await physics();
}, 120_000);

// Run a lane only when a test uses it. A focused gearbox or steering check need not
// roll 24 passes first. Finish each real simulation once, even with shuffled tests.
const lane = (spec: Lane) => {
  let completed: Run | undefined;
  return () => (completed ??= roll(engine, spec));
};
const lanes = {
  opening: lane(OPENING),
  level: lane({ lift: OPENING.lift, grade: 0 }),
  thick: lane({ lift: 0.9, grade: OPENING.grade }),
};
// Wall-clock allowance for a full lane on a shared host. work() separately bounds
// each pass at 90 simulated seconds, regardless of scheduling.
const laneTimeout = 900_000;

for (const [name, simulate] of Object.entries(lanes)) {
  test(`${name}: every pass packs the lane tighter, and the early ones do most of it`, () => {
    const run = simulate();
    const density = [run.loose, ...run.laps.map((l) => l.density)];
    const gain = density.slice(1).map((d, i) => d - density[i]!);
    console.log(`lift ${run.lift} m, grade ${run.grade}: ${density.map((d) => d.toFixed(0)).join(" ")} kg/m³`);
    expect(run.laps).toHaveLength(MOST);
    for (const g of gain) expect(g).toBeGreaterThanOrEqual(0);
    expect(gain[0]!).toBeGreaterThan(gain[1]!);
    expect(gain[0]! + gain[1]! + gain[2]! + gain[3]!).toBeGreaterThan(0.7 * (density.at(-1)! - run.loose));
  }, laneTimeout);
}

test("a thick lift packs less, and a slope burns more than level ground", () => {
  const opening = lanes.opening();
  const level = lanes.level();
  const thick = lanes.thick();
  const litres = (r: Run) => r.laps.reduce((a, l) => a + l.litres / l.metres, 0);
  expect(thick.laps[3]!.density).toBeLessThan(opening.laps[3]!.density);
  expect(litres(opening)).toBeGreaterThan(litres(level));
  // Climbing is the half that costs: forward passes go up.
  expect(opening.laps[2]!.litres).toBeGreaterThan(opening.laps[3]!.litres);
}, 3 * laneTimeout);

test("what the machine burns is what an engine of its size burns", () => {
  const opening = lanes.opening();
  const hours = opening.laps.reduce((a, l) => a + l.seconds, 0) / 3600;
  const perHour = opening.laps.reduce((a, l) => a + l.litres, 0) / hours;
  console.log(`${perHour.toFixed(0)} L/h`);
  // 419 kW gross at full load is about 105 L/h; idling is about 10.
  expect(perHour).toBeGreaterThan(15);
  expect(perHour).toBeLessThan(110);
}, laneTimeout);

test("it stands on the waste with its own weight, in the lane it was given", () => {
  const m = engine.machine({ lift: 0.6, grade: 0, passes: 4, cell: 0.1, seed: 7 });
  m.step(1.4);
  const load = (["loadRl", "loadRr", "loadFl", "loadFr"] as const).reduce((a, k) => a + m.get(k), 0);
  expect(load / 9.80665 / 55_927).toBeCloseTo(1, 1);
  for (let t = 0; t < 12; t += 0.1) {
    m.step(0.1);
    expect(Math.abs(m.get("y") + 1.5)).toBeLessThan(0.25);
  }
  m.free();
});

test("the drawn drums stand their tips in the dents the engine presses, on both sides and in the mirror", () => {
  const spot = new THREE.Vector3();
  for (const hand of [1, -1] as const) {
    const run = engine.machine({ lift: 0.6, grade: 0.1, passes: 4, cell: 0.1, seed: 7 });
    const m = hand > 0 ? run : mirrored(run);
    const { nx, ny, cell, x0, y0 } = m.grid;
    const c = makeCompactor({ hand });
    const meshes: [THREE.Mesh, THREE.BufferAttribute][] = [];
    c.group.traverse((o) => o instanceof THREE.Mesh && meshes.push([o, o.geometry.attributes.position]));
    // How deep the ground is under the drawn tips that point nearly straight down, and beside them where none is due.
    const depth = { left: [0, 0, 0], right: [0, 0, 0] };
    m.step(3);
    for (let n = 0; n < 6; n++) {
      m.step(0.21);
      stand(c, m);
      c.group.updateMatrixWorld(true);
      const h = m.heights();
      const at = (x: number, z: number) => h[Math.min(ny - 1, Math.max(0, Math.round((x - y0) / cell - 0.5))) * nx + Math.min(nx - 1, Math.max(0, Math.round((z - x0) / cell - 0.5)))]!;
      const hub = new THREE.Vector3(0, COMPACTOR.axleY, COMPACTOR.axleZ).applyAxisAngle(THREE.Object3D.DEFAULT_UP, m.get("steer")).applyMatrix4(c.group.matrix);
      for (const [mesh, position] of meshes)
        for (let i = 0; i < position.count; i++) {
          spot.fromBufferAttribute(position, i).applyMatrix4(mesh.matrixWorld);
          const [dy, dz] = [spot.y - hub.y, spot.z - hub.z];
          if (Math.abs(Math.hypot(dy, dz) - COMPACTOR.tipR) > 0.01 || dy > 0 || Math.abs(dz) > 0.13 || Math.abs(spot.x - hub.x) > 2.3) continue;
          const side = depth[spot.x > hub.x ? "left" : "right"];
          const beside = (at(spot.x, spot.z - 0.35) + at(spot.x, spot.z + 0.35)) / 2;
          side[0]! += beside - at(spot.x, spot.z);
          side[1]!++;
        }
    }
    m.free();
    for (const [side, [sum, count]] of Object.entries(depth)) {
      console.log(`hand ${hand}, ${side}: ${((1000 * sum!) / count!).toFixed(0)} mm deeper under ${count} points of the tips`);
      expect(count).toBeGreaterThan(40);
      expect(sum! / count!).toBeGreaterThan(0.08);
    }
  }
});

test("stepping in slow motion ends where full speed does", () => {
  const run = (dt: number) => {
    const m = engine.machine({ lift: 0.6, grade: 0.1, passes: 4, cell: 0.1, seed: 7 });
    for (let n = Math.round(3 / dt); n > 0; n--) m.step(dt);
    const at = [m.get("x"), m.get("z"), m.get("density0")];
    m.free();
    return at;
  };
  const [fast, slow] = [run(0.1), run(1 / 960)];
  fast.forEach((v, i) => expect(Math.abs(v - slow[i]!)).toBeLessThan(0.02 * Math.max(1, Math.abs(v))));
});

test("an answer given before every pass is worked is the one the whole job gives", () => {
  const opening = lanes.opening();
  for (const passes of [1, 2, 4, 6, 8])
    for (const hours of [1, 3, 6, 12]) {
      const plan = { ...OPENING, passes, hours };
      const first = opening.laps.findIndex((_, i) => settled({ ...opening, laps: opening.laps.slice(0, i + 1) }, plan)) + 1;
      expect(first).toBeGreaterThanOrEqual(passes);
      expect(verdict({ ...opening, laps: opening.laps.slice(0, first) }, plan)).toEqual(verdict(opening, plan));
    }
}, laneTimeout);

test("the answer never contradicts the hours it is given", () => {
  const opening = lanes.opening();
  for (const passes of [1, 2, 4, 6, 8])
    for (const hours of [1, 3, 6, 12]) {
      const plan = { ...OPENING, passes, hours };
      const days = day(opening, plan.tons);
      const { tone } = verdict(opening, plan);
      expect(tone === "no").toBe(days[passes - 1]!.hours > hours);
      if (tone === "maybe") expect(days[passes]!.hours).toBeLessThanOrEqual(hours);
    }
}, laneTimeout);

test("the teeth drawn are the involutes FrankenSim's gear crate cuts", () => {
  const all: GearSpec[] = [
    ...new Set([...GEARBOX.forward, ...GEARBOX.reverse, ...GEARBOX.low, ...GEARBOX.high]),
  ].map((teeth) => ({ teeth, module: GEARBOX.module, pressure: PRESSURE_20 }));
  for (const [teeth, internal] of [[FINAL.sun, false], [FINAL.planet, false], [FINAL.ring, true]] as const) all.push({ teeth, module: FINAL.module, pressure: PRESSURE_20, internal });
  for (const g of all) {
    const flat = engine.flank(g.teeth, g.module, g.pressure, !!g.internal, 24);
    const [first, polar] = [halfTooth(g, 0), [] as [number, number][]];
    for (let i = 0; i < flat.length; i += 2) polar.push([Math.hypot(flat[i]!, flat[i + 1]!), Math.atan2(flat[i + 1]!, flat[i]!)]);
    for (const [r, angle] of polar) {
      // Theirs winds off the base circle from angle zero; ours is measured from the middle of the tooth.
      expect(Math.abs(first - halfTooth(g, r) - Math.abs(angle)) * r).toBeLessThan(1e-9);
    }
    expect(polar.at(-1)![0]).toBeGreaterThan(polar[0]![0]);
  }
});

test("the drums, tips and ratios in the picture are the ones the engine rolls", () => {
  // One turn of a wheel for each 2πr rolled, less slip; the shaft turns the axle and hub ratios faster.
  const m = engine.machine({ lift: 0.6, grade: 0, passes: 4, cell: 0.1, seed: 7 });
  m.step(3);
  const from = { x: m.get("x"), fr: m.get("fr"), shaft: m.get("shaft"), rr: m.get("rr"), rl: m.get("rl") };
  m.step(2);
  const turned = m.get("fr") - from.fr;
  const travelled = m.get("x") - from.x;
  // A driven drum never goes farther than its tips would roll. At the other end it runs on its shell and slips a little.
  expect(travelled).toBeLessThan(turned * COMPACTOR.tipR);
  expect(travelled).toBeGreaterThan(0.85 * turned * COMPACTOR.drumR);
  const rear = (m.get("rr") - from.rr + (m.get("rl") - from.rl)) / 2;
  const front = turned;
  const ratio = (m.get("shaft") - from.shaft) / ((rear + front) / 2);
  console.log(`shaft to wheel ${ratio.toFixed(2)}`);
  expect(ratio / (FINAL.ratio * (BEVEL.crown / BEVEL.pinion))).toBeCloseTo(1, 1);
  m.free();
});
