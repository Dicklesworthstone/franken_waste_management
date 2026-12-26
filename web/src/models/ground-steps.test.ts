/** The ground's trees are placed a short step at a time, so a page doing it between frames never stalls on a survey. */
import { expect, test } from "bun:test";
import type { Found } from "../twin";
import { planting, type Cover } from "./ground";
import { kinds } from "./woods";

/** A photograph's cover with a round wood in the middle: dark green canopy, no water, nothing smooth. */
function wood(side: number): Cover {
  const n = side * side;
  const c: Cover = { side, trees: new Uint8Array(n), water: new Uint8Array(n), smooth: new Uint8Array(n), rgb: new Float32Array(n * 3), black: [0, 0, 0], white: [255, 255, 255] };
  for (let y = 0; y < side; y++)
    for (let x = 0; x < side; x++) {
      const at = y * side + x;
      const inside = (x - side / 2) ** 2 + (y - side / 2) ** 2 < (side * 0.4) ** 2;
      c.trees[at] = inside ? 230 : 0;
      c.rgb.set(inside ? [0.12, 0.22, 0.08] : [0.45, 0.42, 0.36], at * 3);
    }
  return c;
}

test("placing the trees a survey found looks at no more than 2,048 of them in a step", () => {
  const [side, across] = [257, 800];
  // Each surveyed tree tells which step looked at it.
  let seen = new Set<number>();
  const found: Found[] = Array.from({ length: 30_000 }, (_, i) => {
    const a = i * 2.399963;
    const r = Math.sqrt(i / 30_000) * across * 0.38;
    const [x, y] = [across / 2 + r * Math.cos(a), across / 2 + r * Math.sin(a)];
    return {
      get x() {
        seen.add(i);
        return x;
      },
      y,
      height: 14,
      radius: 3,
    };
  });
  const job = planting(wood(side), kinds("TX", [-94.5, 31.5]), across, 12_000, 5, found);
  let most = 0;
  for (;;) {
    seen = new Set();
    const r = job.next();
    most = Math.max(most, seen.size);
    if (r.done) {
      // Most of the survey stands: every tree of it is on canopy, in the shade a wood's crowns make.
      expect(r.value.filter((t) => t.found).length).toBeGreaterThan(10_000);
      break;
    }
  }
  expect(most).toBeLessThanOrEqual(2_048);
});
