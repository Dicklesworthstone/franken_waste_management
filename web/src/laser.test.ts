/**
 * A wood of known trees is scanned as a survey would scan it, and has to come back as those trees. Roofs, masts and wires
 * are scanned with them and must not come back.
 */
import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { aerial, byId, lasered, photographed, place } from "./data";
import { crownWidth, lonLat, mercator, sheet, treetops } from "./laser";
import { rng } from "./models/kit";
import { ACROSS, type Found, pack, packTrees, treesIn, unpack, unpackTrees } from "./twin";

/** A hillside that climbs a metre in ten. */
const hill = (x: number, y: number) => 400 + x * 0.1 - y * 0.04;
/** Domes on the hill, `pulses` to the square metre. What a crown lets through meets the ground, or a branch on the way. */
function scan(across: number, trees: Found[], pulses: number, seed = 3) {
  const s = sheet(across, 0.5);
  const roll = rng(seed);
  for (let n = 0; n < across * across * pulses; n++) {
    const [x, y] = [roll() * across, roll() * across];
    const floor = hill(x, y);
    let top = 0;
    for (const t of trees) {
      const out = Math.hypot(x - t.x, y - t.y) / t.radius;
      if (out < 1) top = Math.max(top, t.height * (1 - 0.45 * out * out));
    }
    if (!top) s.add(x, y, floor, 1, 1, 2);
    else if (roll() < 0.35) s.add(x, y, floor + top, 1, 1, 5);
    else {
      s.add(x, y, floor + top, 1, 2, 5);
      s.add(x, y, floor, 2, 2, 2);
    }
  }
  return s;
}
/** Trees that touch their neighbours but do not stand under them. */
function wood(across: number, seed: number): Found[] {
  const roll = rng(seed);
  const out: Found[] = [];
  for (let n = 0; n < 6000; n++) {
    const height = 9 + roll() * 17;
    const t = { x: 6 + roll() * (across - 12), y: 6 + roll() * (across - 12), height, radius: (crownWidth(height) / 2) * (1 + roll() * 0.35) };
    if (out.every((o) => Math.hypot(o.x - t.x, o.y - t.y) > 0.95 * (o.radius + t.radius))) out.push(t);
  }
  return out;
}

describe("a scanned wood", () => {
  const across = 120;
  const real = wood(across, 11);
  const found = treetops(scan(across, real, 8), across).filter((t) => !t.shut);
  const pairs = real.flatMap((t) => {
    const f = found.find((o) => Math.hypot(o.x - t.x, o.y - t.y) < 1.5);
    return f ? [[t, f] as const] : [];
  });
  test("comes back tree for tree", () => {
    expect(real.length).toBeGreaterThan(80);
    expect(pairs.length / real.length).toBeGreaterThan(0.95);
    expect(found.length / real.length).toBeLessThan(1.05);
  });
  test("comes back at its height, whatever the hill does under it", () => {
    for (const [t, f] of pairs) expect(Math.abs(f.height - t.height)).toBeLessThan(0.6);
  });
  test("comes back with its crowns as wide as they are", () => {
    const off = pairs.map(([t, f]) => f.radius / t.radius - 1);
    expect(Math.abs(off.reduce((a, b) => a + b, 0) / off.length)).toBeLessThan(0.02);
    expect(Math.sqrt(off.reduce((a, b) => a + b * b, 0) / off.length)).toBeLessThan(0.06);
    // Where two crowns touch, height alone can't always tell whose the rim is.
    expect(off.filter((v) => Math.abs(v) < 0.12).length / off.length).toBeGreaterThan(0.95);
  });
});
test("a roof, a mast and a wire are not trees", () => {
  const across = 100;
  const s = scan(across, [{ x: 20, y: 20, height: 15, radius: 3 }], 8);
  const roll = rng(9);
  // Every pulse that falls on a 24 m roof stops there.
  for (let n = 0; n < 24 * 24 * 8; n++) {
    const [x, y] = [55 + roll() * 24, 55 + roll() * 24];
    s.add(x, y, hill(x, y) + 9 + 2 * (1 - Math.abs(x - 67) / 12), 1, 1, 6);
  }
  // A wire 12 m up and a mast of 40 m each split the few pulses that touch them.
  for (let n = 0; n < 400; n++) {
    const x = roll() * across;
    s.add(x, 40, hill(x, 40) + 12, 1, 2, 1);
  }
  for (let n = 0; n < 12; n++) s.add(80, 20, hill(80, 20) + 40 - n, 1, 2, 1);
  const all = treetops(s, across);
  // The roof has the shape of trees, so it is kept, but marked for the photograph to judge.
  for (const t of all.filter((o) => o.x > 53 && o.y > 53)) expect(t.shut).toBe(true);
  const trees = all.filter((t) => !t.shut);
  expect(trees.length).toBe(1);
  expect(Math.hypot(trees[0]!.x - 20, trees[0]!.y - 20)).toBeLessThan(1);
});
test("a square without ground is refused", () => {
  const s = sheet(20, 0.5);
  s.add(5, 5, 100, 1, 1, 5);
  expect(() => s.heights()).toThrow("no ground");
});
test("map coordinates land where the maps say", () => {
  // The middle of a zone at 45° north lies 4,982,950.400 m along it (NIMA TM8358.2's meridian arc, times 0.9996).
  const [lon, lat] = lonLat(500_000, 4_982_950.4, 19);
  expect(lon).toBeCloseTo(-69, 9);
  expect(lat).toBeCloseTo(45, 7);
  // The world's edge in web Mercator, and its middle.
  expect(mercator(180, 0)[0]).toBeCloseTo(20_037_508.343, 2);
  expect(mercator(0, 85.0511287798)[1]).toBeCloseTo(20_037_508.343, 0);
});
test("trees survive the trip to the browser", () => {
  const trees = wood(300, 4).map((t, i): Found => (i % 3 ? t : { ...t, shut: true }));
  const back = unpackTrees(packTrees(trees, 300), 300);
  expect(back.length).toBe(trees.length);
  const key = (t: Found) => Math.floor(t.y * 2) * 1e4 + Math.floor(t.x * 2);
  for (const [i, t] of [...trees].sort((a, b) => key(a) - key(b)).entries()) {
    const b = back[i]!;
    expect(Math.hypot(b.x - t.x, b.y - t.y)).toBeLessThan(0.36);
    expect(Math.abs(b.height - t.height)).toBeLessThanOrEqual(0.126);
    expect(Math.abs(b.radius - t.radius)).toBeLessThanOrEqual(0.051);
    expect(b.shut).toBe(t.shut);
  }
  expect(unpackTrees(new Uint8Array(), 300)).toEqual([]);
});
test("a survey's trees are counted without unpacking them, to the same number", () => {
  const trees = wood(300, 4);
  const raw = packTrees(trees, 300);
  expect(treesIn(raw)).toBe(trees.length);
  // Cut short: inside a number, after a whole number, and after a whole tree.
  for (const end of [raw.length - 1, raw.length - 2, raw.length - 5, 1, 0]) {
    const cut = raw.subarray(0, end);
    expect(treesIn(cut)).toBe(Math.floor(unpack(cut).length / 3));
    expect(treesIn(cut)).toBe(unpackTrees(cut, 300).length);
  }
  // Large numbers take several bytes each.
  const numbers = [1_000_000, -70_000, 300, 5, 2 ** 40, -1, 7];
  const big = pack(numbers);
  expect(unpack(big)).toEqual(numbers);
  expect(big.length).toBeGreaterThan(numbers.length * 2);
  expect(treesIn(big)).toBe(2);
  // The first 60 surveys fetched, by name, as the browser will unpack them.
  const files = existsSync(aerial) ? readdirSync(aerial).filter((f) => f.endsWith(".trees")).sort() : [];
  for (const f of files.slice(0, 60)) {
    const file = readFileSync(join(aerial, f));
    expect(treesIn(file)).toBe(unpackTrees(file, f === "flown.trees" ? 990 : ACROSS).length);
  }
});
describe("a landfill's own trees", () => {
  test.skipIf(!lasered("1005488"))("reach the page only with the photograph they stand on", () => {
    // As many as the survey found, for the room the page keeps for their credit.
    expect(place(byId("1005488")).trees).toBe(unpackTrees(readFileSync(join(aerial, "1005488.trees")), ACROSS).length);
    expect(photographed("1005488")).toBe(true);
  });
  for (const [id, across, least] of [["flown", 990, 5000], ["1005488", ACROSS, 12_000]] as const) {
    const file = join(aerial, `${id}.trees`);
    test.skipIf(!existsSync(file))(`${id}: a whole wood of trees that could be real`, () => {
      const trees = unpackTrees(readFileSync(file), across);
      expect(trees.length).toBeGreaterThan(least);
      for (const t of trees) {
        expect(t.x >= 0 && t.x <= across && t.y >= 0 && t.y <= across).toBe(true);
        expect(t.height).toBeGreaterThanOrEqual(3);
        expect(t.radius).toBeGreaterThanOrEqual(1);
        expect(t.radius).toBeLessThan(12);
      }
    });
  }
});
