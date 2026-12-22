import { afterEach, expect, test } from "bun:test";
import { painting } from "./foliage";
import { painters } from "./painters";
import { atOnce } from "./slowly";
import type { Species } from "./species";
import { DISTANT } from "./distant";
import { makeForest, prepareTrees } from "./trees";

afterEach(() => {
  delete painters.paint;
});

test("half-size pictures are the full-size ones' own second size, down to one pixel", () => {
  for (const species of ["blackcherry", "whitepine", "westernredcedar"] as Species[]) {
    const [full, half] = [atOnce(painting(species, true)), atOnce(painting(species, false))];
    expect(full.spray!.length).toBe(full.clump.length);
    expect(half.spray).toBeUndefined();
    expect(half.clump.map((m) => m.width)).toEqual([512, 256, 128, 64, 32, 16, 8, 4, 2, 1]);
    half.clump.forEach((m, i) => expect(m.data, `${species} ${m.width}`).toEqual(full.clump[i + 1]!.data));
    // Bark is sampled more coarsely, not painted differently.
    full.bark.mean.forEach((v, k) => expect(Math.abs(half.bark.mean[k]! - v)).toBeLessThan(0.02));
  }
}, 60_000);

test("broad leaves stay as thick in the small sizes as in the large one", () => {
  const { clump } = atOnce(painting("redmaple", false));
  const cover = (data: Uint8Array) => data.reduce((n, v, i) => n + (i % 4 === 3 && v > 127 ? 1 : 0), 0) / (data.length / 4);
  const whole = cover(clump[0]!.data);
  expect(whole).toBeGreaterThan(0.25);
  for (const m of clump.slice(1, 5)) expect(Math.abs(cover(m.data) - whole), `${m.width}`).toBeLessThan(0.03);
}, 60_000);

test("forests that ask together have each species painted once, and paint for themselves when a worker fails", async () => {
  const asked: string[] = [];
  painters.paint = async (species, fine) => {
    asked.push(species);
    if (species === "aspen") throw new Error("the worker is gone");
    return atOnce(painting(species, fine));
  };
  await Promise.all([prepareTrees(["buroak", "aspen", "buroak"], DISTANT), prepareTrees(["aspen", "buroak"], { ...DISTANT, lod: "far" })]);
  expect(asked.sort()).toEqual(["aspen", "buroak"]);
  asked.length = 0;
  const forest = makeForest([{ species: "aspen", x: 0, z: 0 }, { species: "buroak", x: 20, z: 0 }], { ...DISTANT, lod: "far" });
  expect(forest.count).toBe(2);
  expect(asked).toEqual([]);
}, 60_000);
