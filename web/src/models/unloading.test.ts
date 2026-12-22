/** Holds the trailers' floors to the engine that moves them. Both files of `bun run physics` must be there. */
import { beforeAll, expect, test } from "bun:test";
import { physics } from "../physics-node";
import { UNLOAD } from "./landfill-cell";
import { atOnce } from "./slowly";
import { FLOOR, LOAD } from "./trailer";
import { unload, type Unloading } from "./unloading";

const LENGTH = LOAD.z1 - LOAD.z0;
let run: Unloading;
beforeAll(async () => {
  run = atOnce(unload(await physics()));
}, 60_000);

test("the rigs' timetable leaves the floor the time it needs", () => {
  console.log(`empties in ${run.seconds.toFixed(1)} s, ${((60 * LENGTH) / run.seconds).toFixed(2)} m/min, at up to ${Math.max(...run.bar).toFixed(0)} bar`);
  expect(Math.abs(run.seconds - UNLOAD.seconds)).toBeLessThan(1);
  expect(run.carried(0)).toBe(0);
  expect(run.carried(run.seconds)).toBeCloseTo(LENGTH, 2);
  // The maker's manual: "recommended maximum speed of 2.6 m/min", and a relief valve at 210 bar.
  expect((60 * LENGTH) / run.seconds).toBeLessThan(2.6);
  expect(Math.max(...run.bar)).toBeLessThan(210);
});

test("groups draw back one at a time under a load that stays, then carry it together", () => {
  let [still, going] = [0, 0];
  for (let t = 20; t < 320; t += 0.1) {
    const [a, b] = [run.slats(t), run.slats(t + 0.1)];
    const back = a.filter((s, k) => b[k]! > s + 0.002).length;
    const forward = a.filter((s, k) => b[k]! < s - 0.002).length;
    const moved = run.carried(t + 0.1) - run.carried(t);
    for (const s of a) expect(s >= 0 && s <= FLOOR.stroke + 1e-6).toBe(true);
    if (back && !forward) {
      // Two groups at most: one stopping and the next starting inside the same tenth of a second.
      expect(back).toBeLessThanOrEqual(2);
      // The slats may have had the last of their way forward to go. The load goes that far too, and coasts under a millimeter.
      expect(moved).toBeLessThan(0.001 + Math.max(0, ...a.map((s, k) => s - b[k]!)));
      still++;
    }
    if (forward === 3 && !back) {
      expect(moved).toBeGreaterThan(0.001);
      going++;
    }
  }
  expect(still).toBeGreaterThan(1000);
  expect(going).toBeGreaterThan(1000);
});

test("loose pieces fall only as the load passes over the edge, once a stroke each", () => {
  for (const share of [0.1, 0.5, 0.9]) {
    expect(run.since(0, share)).toBe(Infinity);
    const falls: number[] = [];
    let was = Infinity;
    for (let t = 0; t < 60; t += 0.05) {
      const ago = run.since(t, share);
      if (ago < was - 0.06 || (was === Infinity && ago < Infinity)) falls.push(t - ago);
      was = ago;
    }
    expect(Math.abs(falls.length - run.carried(60) / FLOOR.stroke)).toBeLessThan(1.5);
    for (const t of falls) expect(run.carried(t + 0.1) - run.carried(Math.max(0, t - 0.1))).toBeGreaterThan(0.003);
  }
});
