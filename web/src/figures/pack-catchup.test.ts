/** The Machine's head start, caught up in short steps so the page gets a turn between them (pack.ts takes the engine's
 * own, 240ths), comes to the state the whole steps reach, bit for bit. Both files of `bun run physics` must be there. */
import { expect, test } from "bun:test";
import { physics } from "../physics-node";
import { OPENING, SEED } from "./pack-job";

/** As pack.ts catches up: tenths of a second up to `ahead`, each in `parts` calls. */
function caughtUp(engine: Awaited<ReturnType<typeof physics>>, ahead: number, parts: number) {
  const m = engine.machine({ lift: OPENING.lift, grade: OPENING.grade, passes: OPENING.passes, cell: 0.1, seed: SEED });
  let calls = 0;
  for (let t = 0; t < ahead; t += 0.1)
    for (let i = 0; i < parts; i++) {
      m.step(0.1 / parts);
      calls++;
    }
  const state = { heights: m.heights().slice(), densities: m.densities().slice(), speed: m.get("speed"), calls };
  m.free();
  return state;
}
const bits = (a: Float32Array) => Buffer.from(a.buffer, a.byteOffset, a.byteLength);

test("a head start in quarter steps or in 240ths reaches the same lift as in whole ones", async () => {
  const engine = await physics();
  const whole = caughtUp(engine, 8, 1);
  expect(whole.heights.length).toBeGreaterThan(1000);
  for (const parts of [4, 24]) {
    const short = caughtUp(engine, 8, parts);
    expect(short.calls).toBe(parts * whole.calls);
    expect(bits(short.heights).equals(bits(whole.heights))).toBe(true);
    expect(bits(short.densities).equals(bits(whole.densities))).toBe(true);
    expect(short.speed).toBe(whole.speed);
  }
  // And the comparison can fail: a head start a tenth longer is another lift.
  const longer = caughtUp(engine, 8.1, 1);
  expect(bits(longer.densities).equals(bits(whole.densities))).toBe(false);
}, 600_000);
