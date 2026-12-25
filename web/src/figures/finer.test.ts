import { expect, test } from "bun:test";
import { clamp } from "./lib";
import { finer } from "./stage";

/** The smoothing as it reads in the books: each point a sum of sixteen samples, weighted by Catmull-Rom in each direction. */
function plainly(z: ArrayLike<number>, side: number, times: number) {
  const n = (side - 1) * times + 1;
  const out = new Float32Array(n * n);
  const at = (x: number, y: number) => z[clamp(y, 0, side - 1) * side + clamp(x, 0, side - 1)]!;
  const w = (t: number) => [((2 - t) * t - 1) * t * 0.5, ((3 * t - 5) * t * t + 2) * 0.5, ((4 - 3 * t) * t + 1) * t * 0.5, (t - 1) * t * t * 0.5];
  for (let j = 0; j < n; j++) {
    const y = Math.min(side - 2, Math.floor(j / times));
    const wy = w(j / times - y);
    for (let i = 0; i < n; i++) {
      const x = Math.min(side - 2, Math.floor(i / times));
      const wx = w(i / times - x);
      let v = 0;
      for (let b = 0; b < 4; b++) for (let a = 0; a < 4; a++) v += wy[b]! * wx[a]! * at(x - 1 + a, y - 1 + b);
      out[j * n + i] = v;
    }
  }
  return out;
}

let seed = 11;
const rand = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;

test("the smoothed ground is the plain sum of its samples, to the bit, and passes through every one of them", () => {
  // The price map's surveys (100 samples a side, three times finer), Storm's grid (65, four times) and smaller squares.
  for (const [side, times] of [[100, 3], [65, 4], [2, 1], [3, 2], [17, 5]] as const) {
    const z = Array.from({ length: side * side }, () => 40 + (rand() - 0.5) * 60);
    const { z: out, side: n } = finer(z, side, times);
    expect(n).toBe((side - 1) * times + 1);
    const want = plainly(z, side, times);
    let differ = 0;
    for (let i = 0; i < want.length; i++) if (!Object.is(out[i], want[i])) differ++;
    expect(differ).toBe(0);
    // Catmull-Rom goes through what it smooths: at every sample, the sample itself.
    for (let j = 0; j < side; j++)
      for (let i = 0; i < side; i++) expect(out[j * times * n + i * times]).toBe(Math.fround(z[j * side + i]!));
  }
});
