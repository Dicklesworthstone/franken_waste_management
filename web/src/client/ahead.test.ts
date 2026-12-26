/**
 * The compactor a worker runs ahead of the page (ahead.ts) is the one the page would run on its own thread, to the bit:
 * its waste before the head start, the state the head start reaches, and every reading and column after each frame,
 * through frames of every length a page gives it. Both files of `bun run physics` must be there.
 */
import { expect, test } from "bun:test";
import { OPENING, SEED } from "../figures/pack-job";
import { rng } from "../models/maths";
import { physics } from "../physics-node";
import { follower, leader, type Ask } from "./ahead";
import type { Machine, Physics } from "./physics";

const plan = { lift: OPENING.lift, grade: OPENING.grade, passes: OPENING.passes, cell: 0.1, seed: SEED };
/** pack.ts's head start, in seconds. */
const HEAD_START = 8;
const later = () => new Promise<void>((go) => setTimeout(go, 0));

/** A worker and a page in one thread. What each sends is copied, as postMessage copies it, and arrives a turn later. */
function pair(engine: Physics) {
  let quiet = false;
  const hear = leader(engine, (told) => {
    const copy = structuredClone(told);
    setTimeout(() => quiet || page.hear(copy), 0);
  }, later);
  const page = follower({
    postMessage: (ask: Ask) => {
      const copy = structuredClone(ask);
      setTimeout(() => hear(copy), 0);
    },
  });
  return { page, hush: () => (quiet = true) };
}

/** The machine as pack.ts runs it on the page: its head start in 240ths. */
function onPage(engine: Physics, seconds: number) {
  const m = engine.machine(plan);
  const first = [m.heights().slice(), m.densities().slice()] as const;
  for (let x = 0; x < seconds; x += 0.1) for (let i = 0; i < 24; i++) m.step(0.1 / 24);
  return { m, first };
}
const bits = (a: Float32Array) => Buffer.from(a.buffer, a.byteOffset, a.byteLength);
function differences(a: Machine, b: Machine) {
  return {
    readings: names.filter((name) => !Object.is(a.get(name), b.get(name))),
    heights: !bits(a.heights()).equals(bits(b.heights())),
    densities: !bits(a.densities()).equals(bits(b.densities())),
  };
}
const none = { readings: [], heights: false, densities: false };
const engine = await physics();
const names = (() => {
  const s = engine.steps(plan);
  s.free();
  return [...s.at.keys()];
})();

test("the worker's machine is the page's, frame for frame, from its head start on", async () => {
  const { page } = pair(engine);
  const asked = page.ask(plan, HEAD_START);
  const near = onPage(engine, HEAD_START);
  const far = await asked;
  expect(bits(far.machine.heights()).equals(bits(near.first[0]))).toBe(true);
  expect(bits(far.machine.densities()).equals(bits(near.first[1]))).toBe(true);
  expect(await far.caught).toBe(true);
  expect(differences(near.m, far.machine)).toEqual(none);
  // Frames as a page has them: 60 a second, uneven, slowed 25 times while the machine is open, a long one, and none.
  const r = rng(11);
  let frames = 0;
  for (let f = 0; f < 240; f++) {
    const dt = f % 60 === 59 ? 0.25 : f % 40 < 10 ? 1 / 60 / 25 : f % 17 === 0 ? 0 : (0.8 + 0.4 * r()) / 60;
    while (far.machine.room() < dt) await later();
    near.m.step(dt);
    far.machine.step(dt);
    const found = differences(near.m, far.machine);
    if (found.readings.length || found.heights || found.densities) throw Error(`frame ${f}: ${JSON.stringify(found)}`);
    frames++;
  }
  expect(frames).toBe(240);
  // The machine has gone somewhere.
  const parked = onPage(engine, 0).m;
  expect(Math.abs(near.m.get("x") - parked.get("x"))).toBeGreaterThan(1);
  parked.free();
  // And the comparison can fail: a 240th more is another state.
  while (far.machine.room() < 1 / 240) await later();
  far.machine.step(1 / 240);
  expect(differences(near.m, far.machine)).not.toEqual(none);
  near.m.free();
  far.machine.free();
}, 600_000);

test("short of the worker's steps the machine waits where it is, and stops once the worker is gone", async () => {
  const { page, hush } = pair(engine);
  const far = await page.ask(plan, 0);
  expect(await far.caught).toBe(true);
  hush();
  await later();
  far.machine.step(10);
  expect(far.machine.room()).toBeLessThan(1e-9);
  const x = far.machine.get("x");
  far.machine.step(1);
  expect(Math.abs(far.machine.get("x") - x)).toBeLessThan(1e-9);
  page.lost(Error("the worker stopped"));
  expect(() => far.machine.step(1 / 60)).toThrow("the worker stopped");
  far.machine.free();
}, 600_000);

test("a newer machine takes the place of one still on its way", async () => {
  const { page } = pair(engine);
  const older = page.ask(plan, HEAD_START);
  const newer = page.ask({ ...plan, lift: plan.lift * 1.5 }, 0);
  expect(await older.then(() => "made", (e: Error) => e.message)).toContain("newer machine");
  const far = await newer;
  expect(await far.caught).toBe(true);
  expect(far.machine.get("lift")).toBe(0);
  far.machine.free();
}, 600_000);
