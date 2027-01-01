/**
 * The drawn ground has to be the real one: trees only where a photograph shows trees, water only where it shows water,
 * streams that follow the engine's own drainage, and rain with the sizes and speeds rain has.
 *
 * The photographs are fetched by `bun src/aerial.ts` and are not in the repository. Without them, or without `dwebp` to
 * read them, the tests that need them are reported as skipped.
 */
import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import * as THREE from "three";
import { aerial, byId, drawn, fleet, flown, ground as measured, place } from "../data";
import { Engine } from "../engine";
import { OPENING, opens, PLAN, type Storm } from "../figures/storm";
import { ACROSS, CELL, FINE, type Found, GRID, restore, START, SURVEY, SURVEYED, unpack, unpackTrees } from "../twin";
import { courses, cover, credit, crowns, dropsPerCubicMetre, fallSpeed, graded, heightAt, held, makeGround, meet, slope, strips, veil, type Cover, type Land } from "./ground";
import { SPECIES } from "./species";
import { kinds, needles, pick } from "./woods";

const engine = new Engine(new WebAssembly.Module(readFileSync(resolve(import.meta.dir, "../../engine/engine.wasm"))));
const has = (...files: string[]) => files.every((f) => existsSync(join(aerial, f)));
const reader = Bun.which("dwebp");

/* ---------- The photographs ---------- */
const survey = (file: string, side: number): number[] => restore(unpack(readFileSync(join(aerial, file))), side).map((v) => v / 10);
const landOf = (id: string): Land => {
  const [side, across] = id === "flown" ? [SURVEY, (flown.size - 1) * flown.step] : [FINE, ACROSS];
  const z = survey(id === "flown" ? "flown-before.ground" : `${id}.ground`, side);
  const low = Math.min(...z);
  return { side, across, z: Float32Array.from(z, (v) => v - low) };
};
const seen = new Map<string, Cover>();
const shots = new Map<string, { size: number; pixels: Uint8Array }>();
const coverOf = (id: string) => {
  let c = seen.get(id);
  if (!c) {
    const p = Bun.spawnSync([reader!, "-quiet", "-pam", "-o", "-", join(aerial, `${id}.webp`)]);
    if (!p.success) throw Error(`dwebp could not read ${id}.webp: ${p.stderr}`);
    const head = p.stdout.subarray(0, 200).toString("latin1");
    const size = Number(/WIDTH (\d+)/.exec(head)![1]);
    const pixels = p.stdout.subarray(head.indexOf("ENDHDR\n") + 7);
    shots.set(id, { size, pixels });
    seen.set(id, (c = cover(pixels, size, landOf(id), id === "flown")));
  }
  return c;
};
/** Share of the 40 m round a spot that was called trees, or water. */
const share = (c: Cover, of: "trees" | "water", x: number, y: number) => {
  let [n, sum] = [0, 0];
  for (let j = -6; j <= 6; j++)
    for (let i = -6; i <= 6; i++) {
      const [u, v] = [Math.round(x * c.side) + i, Math.round(y * c.side) + j];
      if (u < 0 || v < 0 || u >= c.side || v >= c.side) continue;
      n++;
      if (c[of][v * c.side + u]! > 127) sum++;
    }
  return sum / n;
};
/**
 * What a person sees at these spots in each photograph, as shares of the square from its north-west corner. `woods` and
 * `water` fill the 40 m round the spot; everything else there is open ground, buildings or waste.
 */
const SPOTS: Record<string, [what: string, x: number, y: number][]> = {
  // Chautauqua County, New York: hardwood hills in summer.
  "1005488": [["woods", 0.3, 0.95], ["woods", 0.5, 0.029], ["woods", 0.85, 0.769], ["woods", 0.75, 0.634], ["woods", 0.69, 0.527], ["pasture", 0.06, 0.312], ["pasture", 0.55, 0.312], ["pasture", 0.38, 0.54], ["pasture", 0.72, 0.292], ["waste", 0.2, 0.5], ["soil", 0.55, 0.675]],
  // Roseburg, Oregon: Douglas-fir, dry grass and a river.
  "1005384": [["pasture", 0.2, 0.5], ["woods", 0.3, 0.268], ["woods", 0.3, 0.705], ["woods", 0.75, 0.227], ["woods", 0.03, 0.5], ["woods", 0.5, 0.72], ["woods", 0.42, 0.801], ["soil", 0.8, 0.022], ["waste", 0.53, 0.459], ["road", 0.9, 0.664]],
  // Woolworth Road, Louisiana: pine and oak, hayfields.
  "1002511": [["woods", 0.6, 0.288], ["woods", 0.87, 0.147], ["woods", 0.9, 0.582], ["woods", 0.2, 0.736], ["woods", 0.66, 0.052], ["woods", 0.33, 0.56], ["pasture", 0.72, 0.5], ["pasture", 0.82, 0.712], ["pasture", 0.7, 0.901], ["soil", 0.35, 0.205]],
  // Apex, Nevada: a desert suburb, all cars, roofs and asphalt.
  "1004352": [["cars", 0.55, 0.05], ["roofs", 0.9, 0.3], ["cars", 0.23, 0.871], ["road", 0.7, 0.871], ["road", 0.3, 0.129], ["roofs", 0.1, 0.871], ["roofs", 0.85, 0.315], ["desert", 0.12, 0.624]],
  // Pennsauken, New Jersey: warehouses, solar panels and a tidal creek.
  "1000429": [["roofs", 0.25, 0.76], ["roofs", 0.27, 0.37], ["panels", 0.55, 0.63], ["cars", 0.63, 0.331]],
  // Dubuque, Iowa: the landfill beside a four-lane highway, with hayfields, woods and a warehouse.
  "1000473": [["pasture", 0.05, 0.34], ["pasture", 0.435, 0.36], ["pasture", 0.25, 0.445], ["woods", 0.29, 0.64], ["roof", 0.53, 0.78], ["waste", 0.33, 0.1]],
  // Charlotte County, Florida: slash pine, scrub and borrow ponds.
  "1001909": [["woods", 0.8, 0.723], ["scrub", 0.2, 0.054], ["scrub", 0.7, 0.11], ["waste", 0.5, 0.389], ["water", 0.06, 0.366]],
  // Juniper Ridge, Maine, in October.
  flown: [["woods", 0.08, 0.2], ["woods", 0.1, 0.65], ["woods", 0.2, 0.15], ["woods", 0.9, 0.2], ["woods", 0.97, 0.5], ["liner", 0.5, 0.6], ["liner", 0.8, 0.7], ["waste", 0.6, 0.45]],
};
/**
 * What a person sees plainly that the reader still misses. When one is read right, move it to SPOTS or LEVEL.
 * - Woods at Dubuque: sunlit canopy whose lit part is only 0.09 greener than it is red, under the 0.10 to 0.36 the
 *   reader was set from.
 * - A green pond at Arrowhead, level in the survey: it is read as water in patches, the largest 1,300 square metres,
 *   and a green piece under 1,500 could be a level field. (The pale pond beside its cells is newer than the survey,
 *   whose ground rises 2.6 m there, so no reading of the photograph could keep that one.)
 */
const MISSED: [id: string, what: "trees" | "water", x: number, y: number][] = [["1000473", "trees", 0.66, 0.535], ["1001297", "water", 0.603, 0.13]];
/** Single points in open water narrower than 40 m. */
const POOLS: [id: string, what: string, x: number, y: number][] = [
  ["1005384", "the South Umpqua River", 0.97, 0.773],
  ["1000429", "a tidal creek", 0.1625, 0.142],
  ["1002511", "a farm pond", 0.811, 0.874],
  ["flown", "a stormwater pond, green with sediment", 0.33, 0.835],
];
/** Fields as dark, as smooth and nearly as level as a pond, and ponds as green as a field. */
const LEVEL: Record<string, [wet: boolean, what: string, x: number, y: number][]> = {
  "1002249": [[false, "beans", 0.1, 0.91], [false, "corn", 0.24, 0.89], [false, "beans", 0.09, 0.77], [true, "a lagoon", 0.92, 0.94]],
  "1002085": [[false, "ploughed soil", 0.5, 0.06]],
  "1003032": [[false, "corn", 0.89, 0.75]],
  "1002729": [[false, "a dark field", 0.25, 0.07]],
  "1002788": [[false, "a dark crop", 0.1, 0.72]],
  "1001884": [[true, "a green lagoon", 0.05, 0.29]],
  "1000176": [[true, "a lake", 0.1, 0.23]],
  "1002766": [[true, "a lake", 0.91, 0.5]],
  "1004328": [[true, "a quarry pond", 0.545, 0.735]],
};
/** Photographs whose darkest thing is a crop, or that have nothing dark in them at all. */
const PALE = ["1003102", "1004716", "1004745", "1007841"];
const spots = Object.entries(SPOTS);

describe("what a photograph shows", () => {
  for (const [id, list] of Object.entries(LEVEL))
    test.skipIf(!reader || !has(`${id}.webp`, `${id}.ground`))(`ponds are wet and fields are dry at ${byId(id).name}`, () => {
      const c = coverOf(id);
      for (const [wet, what, x, y] of list) {
        const water = share(c, "water", x, y);
        if (wet) expect(water, what).toBeGreaterThan(0.6);
        else expect(water, what).toBe(0);
      }
    });
  for (const [id, what, x, y] of MISSED)
    test.skipIf(!reader || !has(`${id}.webp`, `${id}.ground`))(`the ${what} at ${x}, ${y} of ${byId(id).name} are still missed`, () => {
      expect(share(coverOf(id), what, x, y)).toBeLessThan(0.5);
    });
  for (const [id, list] of spots) {
    const ready = !!reader && has(`${id}.webp`, id === "flown" ? "flown-before.ground" : `${id}.ground`);
    const name = id === "flown" ? "Juniper Ridge" : byId(id).name;
    test.skipIf(!ready)(`trees and water are where they are at ${name}`, () => {
      const c = coverOf(id);
      for (const [what, x, y] of list) {
        const [trees, water] = [share(c, "trees", x, y), share(c, "water", x, y)];
        const at = `${what} at ${x}, ${y}: ${trees.toFixed(2)} trees, ${water.toFixed(2)} water`;
        if (what === "woods") expect(trees, at).toBeGreaterThan(0.5);
        else expect(trees, at).toBeLessThan(0.1);
        if (what === "water") expect(water, at).toBeGreaterThan(0.9);
        else expect(water, at).toBeLessThan(0.06);
      }
    });
    test.skipIf(!ready)(`every tree at ${name} stands on canopy, at a height its kind grows to`, () => {
      const c = coverOf(id);
      const at = id === "flown" ? SURVEYED : place(byId(id)).at;
      const state = id === "flown" ? flown.state : byId(id).state;
      const across = landOf(id).across;
      const local = kinds(state, at);
      const trees = crowns(c, local, across, 30_000);
      expect(trees.length).toBeGreaterThan(200);
      expect(trees.length).toBeLessThanOrEqual(30_000);
      const inside = (of: Uint8Array, x: number, z: number) => of[Math.min(c.side - 1, Math.floor((z / across + 0.5) * c.side)) * c.side + Math.min(c.side - 1, Math.floor((x / across + 0.5) * c.side))]!;
      for (const t of trees) {
        expect(inside(c.trees, t.x, t.z)).toBeGreaterThan(118);
        expect(inside(c.water, t.x, t.z)).toBeLessThan(128);
        expect(local).toContain(t.kind);
        expect(t.height).toBeLessThan(t.kind.height * 1.35);
        expect(t.height).toBeGreaterThan(1.5);
      }
      // Trunks of a closed stand keep their distance: no two within a third of the smaller crown.
      const sorted = [...trees].sort((a, b) => a.x - b.x);
      let close = 0;
      sorted.forEach((a, i) => {
        for (let j = i + 1; j < sorted.length && sorted[j]!.x - a.x < 4; j++) if (Math.hypot(sorted[j]!.x - a.x, sorted[j]!.z - a.z) < Math.min(a.radius, sorted[j]!.radius) / 3) close++;
      });
      expect(close).toBe(0);
    });
  }
  for (const id of ["1005488", "1005384", "1002511"])
    test.skipIf(!reader || !has(`${id}.webp`))(`the woods in ${byId(id).state} are light and dark where the photograph is`, () => {
      const c = coverOf(id);
      const trees = crowns(c, kinds(byId(id).state, place(byId(id)).at), ACROSS, 30_000);
      // Squares of 50 m: how bright their canopy is in the photograph, against how bright their leafy trees are drawn.
      const wide = 16;
      const blocks = Math.floor(c.side / wide);
      const drawn = Array.from({ length: blocks * blocks }, () => [] as number[]);
      for (const t of trees) {
        const [i, j] = [t.x, t.z].map((v) => Math.floor(((v / ACROSS + 0.5) * c.side) / wide)) as [number, number];
        if (!needles(t.kind) && i < blocks && j < blocks) drawn[j * blocks + i]!.push(Math.log(t.shade));
      }
      const pairs: [photo: number, drawn: number][] = [];
      drawn.forEach((own, k) => {
        if (own.length < 6) return;
        let [sum, n] = [0, 0];
        for (let v = 0; v < wide; v++)
          for (let u = 0; u < wide; u++) {
            const at = (Math.floor(k / blocks) * wide + v) * c.side + (k % blocks) * wide + u;
            if (c.trees[at]! <= 118) continue;
            sum += c.rgb[at * 3 + 1]!;
            n++;
          }
        pairs.push([sum / n, own.reduce((x, y) => x + y, 0) / own.length]);
      });
      expect(pairs.length).toBeGreaterThan(100);
      const spread = (of: 0 | 1) => {
        const mean = pairs.reduce((x, y) => x + y[of], 0) / pairs.length;
        return { mean, sd: Math.sqrt(pairs.reduce((x, y) => x + (y[of] - mean) ** 2, 0) / pairs.length) };
      };
      const [photo, tree] = [spread(0), spread(1)];
      const together = pairs.reduce((x, [p, d]) => x + (p - photo.mean) * (d - tree.mean), 0) / pairs.length / photo.sd / tree.sd;
      expect(together).toBeGreaterThan(0.8);
      // Stands in these photographs differ by 0.28 to 0.35.
      expect(tree.sd).toBeGreaterThan(0.12);
      expect(tree.sd).toBeLessThan(0.35);
    });
  for (const id of PALE)
    test.skipIf(!reader || !has(`${id}.webp`, `${id}.ground`))(`no soil is mauve at ${byId(id).name}`, () => {
      const { black, white } = coverOf(id);
      const { pixels } = shots.get(id)!;
      let [n, mauve] = [0, 0];
      for (let i = 0; i < pixels.length; i += 4 * 7) {
        const [r, g, b] = [0, 1, 2].map((c) => (pixels[i + c]! - black[c]!) / (white[c]! - black[c]!)) as [number, number, number];
        const bright = (r + g + b) / 3;
        if (bright < 0.12) continue;
        n++;
        if ((Math.min(r, b) - g) / bright > 0.05) mauve++;
      }
      // Stretched from the darkest value of each channel, 40 to 96 parts in 100 were.
      expect(mauve / n).toBeLessThan(0.05);
    });
  for (const [id, what, x, y] of POOLS)
    test.skipIf(!reader || !has(`${id}.webp`))(`${what} is water`, () => {
      const c = coverOf(id);
      expect(c.water[Math.round(y * c.side) * c.side + Math.round(x * c.side)]).toBeGreaterThan(200);
    });
  test.skipIf(!reader || !has("1005384.webp", "1005488.webp"))("Oregon's woods are mostly needles and western New York's mostly leaves", () => {
    const part = (id: string) => {
      const trees = crowns(coverOf(id), kinds(byId(id).state, place(byId(id)).at), ACROSS, 30_000);
      return trees.filter((t) => needles(t.kind)).length / trees.length;
    };
    expect(part("1005384")).toBeGreaterThan(0.6);
    expect(part("1005488")).toBeLessThan(0.45);
  });
});

/**
 * The engine's heights were read point by point from USGS tiles (tools/decision_checks/relief.py), and the finer ones the
 * scene is drawn from came from a map service as one picture of the same square. Every other sample is the same place.
 */
describe("the ground that is drawn is the ground the engine drains", () => {
  const sites = drawn.filter((s) => has(`${s.id}.ground`));
  test.skipIf(!sites.length)("at all but a few landfills that were dug or filled from end to end between the two surveys", () => {
    const off: string[] = [];
    for (const s of sites) {
      const [fine, coarse] = [survey(`${s.id}.ground`, FINE), measured(place(s)).z.map((v) => v / 10)];
      const step = (FINE - 1) / (GRID - 1);
      const gap = coarse.map((v, i) => fine[Math.floor(i / GRID) * step * FINE + (i % GRID) * step]! - v);
      // The mound itself grows by metres, so the land round it is what has to agree: the middle one of all the errors.
      const middle = (of: number[]) => of.sort((a, b) => a - b)[of.length >> 1]!;
      const level = middle([...gap]);
      const apart = middle(gap.map((v) => Math.abs(v - level)));
      // The older survey is on cells of 10 m or more, so on a steep hillside it is right about the height of a place a few
      // metres away.
      const steep: number[] = [];
      const rise = (at: number, by: number) => coarse[at + by]! - coarse[at - by]!;
      for (let j = 1; j < GRID - 1; j++) for (let i = 1; i < GRID - 1; i++) steep.push(Math.hypot(rise(j * GRID + i, 1), rise(j * GRID + i, GRID)) / ((2 * ACROSS) / (GRID - 1)));
      if (apart > 0.6 + 4 * middle(steep)) off.push(`${s.id} ${s.state} by ${apart.toFixed(1)} m`);
    }
    console.log(sites.length, "landfills,", off.length, "off:", off.join("; "));
    // Drawn from squares that were a third too tall, 541 of the 699 were off by more than this.
    expect(off.length / sites.length).toBeLessThan(0.02);
  }, 60_000);
});

describe("trees a laser found", () => {
  const local = kinds("NY", [-79.31, 42.2]);
  /** A 400 m square, wooded on its west side, light in the north and dark in the south. The east is bare and pale. */
  const half: Cover = (() => {
    const side = 200;
    const [trees, water, rgb] = [new Uint8Array(side * side), new Uint8Array(side * side), new Float32Array(side * side * 3)];
    for (let i = 0; i < side * side; i++) {
      trees[i] = i % side < side / 2 ? 255 : 0;
      rgb.fill(i % side >= side / 2 ? 0.7 : i < (side * side) / 2 ? 0.4 : 0.2, i * 3, i * 3 + 3);
    }
    return { side, trees, water, smooth: new Uint8Array(side * side), rgb, black: [0, 0, 0], white: [255, 255, 255] };
  })();
  /** One to every 8 m, of heights from 4 to 28 m, on both sides. */
  const grid: Found[] = Array.from({ length: 2500 }, (_, i) => ({ x: (i % 50) * 8 + 4, y: Math.floor(i / 50) * 8 + 4, height: 4 + (i % 25), radius: 3 + (i % 7) / 4 }));
  const key = (x: number, z: number) => `${x.toFixed(1)} ${z.toFixed(1)}`;

  test("stand where it found them, as high and as wide, unless their place has gone pale since", () => {
    const trees = crowns(half, local, 400, 30_000, 5, grid);
    const at = new Map(grid.map((t) => [key(t.x - 200, t.y - 200), t]));
    expect(trees.length).toBeGreaterThanOrEqual(1250);
    expect(trees.length).toBeLessThanOrEqual(1300);
    for (const t of trees) {
      const was = at.get(key(t.x, t.z))!;
      expect([t.height, t.radius, t.found]).toEqual([was.height, was.radius, true]);
      expect(t.x).toBeLessThan(6);
      expect(t.height).toBeLessThanOrEqual(t.kind.height * 1.25);
    }
  });
  const lake = "1005891";
  test.skipIf(!reader || !has(`${lake}.webp`, `${lake}.trees`))("are gone where a pond has been dug since the survey", () => {
    const all = unpackTrees(readFileSync(join(aerial, `${lake}.trees`)), ACROSS);
    const site = place(byId(lake));
    const trees = crowns(coverOf(lake), kinds("TX", site.at), ACROSS, 40_000, 5, all).filter((t) => t.found);
    const inside = (x: number, y: number) => x > 0.955 && x < 0.985 && y > 0.3 && y < 0.44;
    const before = all.filter((t) => inside(t.x / ACROSS, t.y / ACROSS)).length;
    expect(before).toBeGreaterThan(20);
    expect(trees.filter((t) => inside(t.x / ACROSS + 0.5, t.z / ACROSS + 0.5)).length / before).toBeLessThan(0.2);
    expect(trees.length / all.length).toBeGreaterThan(0.85);
  });
  test("are fewer and wider where there are too many to draw, and cover as much", () => {
    const trees = crowns(half, local, 400, 400, 5, grid);
    const area = (of: { radius: number }[]) => of.reduce((a, t) => a + t.radius ** 2, 0);
    expect(trees).toHaveLength(400);
    expect(area(trees) / area(crowns(half, local, 400, 30_000, 5, grid))).toBeCloseTo(1, 0.6);
  });
  test("fill the available places without dropping the far end of a survey", () => {
    const sample = (most: number, seed: number) => crowns(half, local, 400, most, seed, grid);
    const full = sample(grid.length, 5);
    const spots = new Set(full.map((t) => key(t.x, t.z)));
    expect(sample(0, 5)).toHaveLength(0);
    expect(sample(1, 5)).toHaveLength(1);
    expect(sample(full.length - 1, 5)).toHaveLength(full.length - 1);
    expect(sample(full.length, 5)).toEqual(full);
    for (const seed of [5, 17, 91]) {
      const trees = sample(400, seed);
      expect(trees).toHaveLength(400);
      const chosen = new Set(trees.map((t) => key(t.x, t.z)));
      expect(chosen.size).toBe(400);
      for (const spot of chosen) expect(spots.has(spot)).toBe(true);
      expect(trees.some((t) => t.z < -150)).toBe(true);
      expect(trees.some((t) => t.z > 150)).toBe(true);
      expect(sample(400, seed)).toEqual(trees);
    }
  });
  test("never include a mast, or anything the survey did not find", () => {
    const mast = { x: 100, y: 100, height: 59, radius: 2 };
    expect(crowns(half, local, 400, 30_000, 5, [...grid, mast]).some((t) => t.height > 40)).toBe(false);
    // The survey found trees only in the north: 4 rows of 25. The photograph has canopy south of them, too.
    const planted = crowns(half, local, 400, 30_000, 5, grid.slice(0, 200));
    expect(planted.length).toBe(100);
    expect(planted.every((t) => t.found)).toBe(true);
    expect(crowns(half, local, 400, 30_000, 5, [])).toEqual([]);
    expect(crowns(half, local, 400, 30_000).length).toBeGreaterThan(500);
  });
  test("that few pulses got into stand only in canopy or on something green", () => {
    const shut = grid.map((t) => ({ ...t, shut: true as const }));
    const dark = { ...half, rgb: new Float32Array(half.rgb.length).fill(0.2) };
    expect(crowns(dark, local, 400, 30_000, 5, grid).length).toBe(2500);
    const trees = crowns(dark, local, 400, 30_000, 5, shut);
    expect(trees.length).toBe(1250);
    for (const t of trees) expect(t.x).toBeLessThan(0);
    // A lone oak on a dry hill is too small to be canopy, but it is green. A tiled roof is red.
    const all = (r: number, g: number, b: number) => ({ ...dark, rgb: dark.rgb.map((_, i) => [r, g, b][i % 3]!) });
    expect(crowns(all(0.18, 0.24, 0.14), local, 400, 30_000, 5, shut).length).toBe(2500);
    expect(crowns(all(0.4, 0.22, 0.16), local, 400, 30_000, 5, shut).length).toBe(1250);
  });
  /** A landfill's trees in part of its square, given as shares of it from the north-west corner. */
  const part = (id: string, state: string, x0: number, x1: number, y0: number, y1: number) =>
    crowns(coverOf(id), kinds(state, place(byId(id)).at as [number, number]), ACROSS, 40_000, 5, unpackTrees(readFileSync(join(aerial, `${id}.trees`)), ACROSS)).filter((t) => {
      const [x, y] = [t.x / ACROSS + 0.5, t.z / ACROSS + 0.5];
      return x > x0 && x < x1 && y > y0 && y < y1;
    });
  test.skipIf(!reader || !has("1002556.webp", "1002556.trees"))("don't stand on green grass, which the survey measured flat", () => {
    // At Conestoga, PA: the hayfield west of the railway, the grass on the landfill's cap, and the wood east of it.
    expect(part("1002556", "PA", 0.1, 0.15, 0.18, 0.27).length).toBe(0);
    expect(part("1002556", "PA", 0.42, 0.55, 0.15, 0.3).length).toBe(0);
    expect(part("1002556", "PA", 0.75, 0.95, 0.02, 0.3).length).toBeGreaterThan(300);
  });
  test.skipIf(!reader || !has("1002320.webp", "1002320.trees"))("stand on a dry hill one by one, and not among tanks", () => {
    // Live oaks north-west of Olinda Alpha, CA, and the tanks and engines of its power plant.
    expect(part("1002320", "CA", 0.02, 0.42, 0.02, 0.12).length).toBeGreaterThan(700);
    expect(part("1002320", "CA", 0.22, 0.3, 0.77, 0.84).length).toBeLessThan(8);
  });
  test.skipIf(!reader || !has("1004010.webp", "1004010.trees"))("are as low in an orchard as the survey measured them", () => {
    // The orchard rows south of Forward Landfill, CA, where the survey met 5,938 trees, half of them under 8.8 m. The
    // kinds that grow wild there reach 15 m and more.
    const grove = part("1004010", "CA", 0.4, 0.75, 0.72, 0.95).map((t) => t.height).sort((a, b) => a - b);
    expect(grove.length).toBeGreaterThan(300);
    expect(grove[grove.length >> 1]!).toBeGreaterThan(7.5);
    expect(grove[grove.length >> 1]!).toBeLessThan(10);
  });
  for (const [id, state, at, across] of [["flown", "ME", SURVEYED, (flown.size - 1) * flown.step], ["1005488", "NY", place(byId("1005488")).at, ACROSS]] as const)
    test.skipIf(!reader || !has(`${id}.webp`, `${id}.trees`))(`${id}: the survey and the photograph show the same woods`, () => {
      const c = coverOf(id);
      const found = unpackTrees(readFileSync(join(aerial, `${id}.trees`)), across);
      const trees = crowns(c, kinds(state, at as [number, number]), across, 30_000, 5, found);
      const known = trees.filter((t) => t.found);
      // Nearly every tree of the survey is in the photograph's woods, and hardly any of those woods is out of reach of one.
      expect(known.length / found.length).toBeGreaterThan(0.85);
      const patch = across / c.side;
      const near = new Uint8Array(c.side * c.side);
      for (const t of known) {
        const [i, j, r] = [(t.x + across / 2) / patch, (t.z + across / 2) / patch, (t.radius + 6) / patch];
        for (let v = Math.max(0, Math.ceil(j - r)); v <= Math.min(c.side - 1, j + r); v++)
          for (let u = Math.max(0, Math.ceil(i - r)); u <= Math.min(c.side - 1, i + r); u++) if ((u - i) ** 2 + (v - j) ** 2 < r * r) near[v * c.side + u] = 1;
      }
      let [woods, bald] = [0, 0];
      for (let i = 0; i < near.length; i++) if (c.trees[i]! > 118) (woods++, near[i] || bald++);
      console.log(id, found.length, known.length, trees.length, "bald", (bald / woods).toFixed(3));
      // Between Maine's photograph and its survey, two stands were felled. A photograph that is squashed by a quarter
      // leaves 13% of New York's woods bald.
      expect(bald / woods).toBeLessThan(id === "flown" ? 0.08 : 0.03);
      expect(known.length).toBe(trees.length);
    }, 60_000);
});

test("every landfill with a twin has named trees of its own region", () => {
  for (const s of [...fleet.sites, ...fleet.plain]) {
    const local = kinds(s.state, s.at);
    expect(local.length).toBeGreaterThan(2);
    expect(new Set(local.map((k) => k.name)).size).toBe(local.length);
    // The tallest of them, a grown coast Douglas-fir, is about 42 m where these forests are cut over.
    for (const k of local) {
      expect(k.height > 5 && k.height < 43 && k.crown < k.height && k.share > 0, k.name).toBe(true);
      // The tree that is grown for it is one of its size.
      const s = SPECIES[k.species];
      expect(k.height / s.height, k.name).toBeGreaterThan(0.7);
      expect(k.height / s.height, k.name).toBeLessThan(1.35);
    }
  }
  const names = (state: string, at: [number, number]) => kinds(state, at).map((k) => k.name);
  expect(names("OR", [-123.4, 43.2])).toContain("Coast Douglas-fir");
  expect(names("FL", [-82, 26.9])).toContain("Slash pine");
  expect(names("NV", [-115, 36.4])).not.toContain("Sugar maple");
});
test("a wood drawn from the local kinds holds each at its share", () => {
  const local = kinds("NY", [-79.3, 42.3]);
  const drawn = Array.from({ length: 1000 }, (_, i) => pick(local, (i + 0.5) / 1000));
  const whole = local.reduce((a, k) => a + k.share, 0);
  for (const k of local) expect(drawn.filter((d) => d === k).length / 1000).toBeCloseTo(k.share / whole, 2);
});

/* ---------- The surface ---------- */
/** Rolling ground with a gully down it. */
const hills: Land = {
  side: 101,
  across: 1000,
  z: Float32Array.from({ length: 101 * 101 }, (_, i) => {
    const [x, y] = [i % 101, Math.floor(i / 101)];
    return 30 + 12 * Math.sin(x / 9) * Math.cos(y / 13) + y * 0.2 - 6 * Math.exp(-(((x - 60) / 3) ** 2));
  }),
};
test("a ray meets the ground where the ground is", () => {
  let met = 0;
  for (let i = 0; i < 200; i++) {
    const from = new THREE.Vector3(Math.sin(i) * 900, 500 + (i % 7) * 60, Math.cos(i * 1.7) * 900);
    const along = new THREE.Vector3(Math.sin(i * 2.3) * 480, 20, Math.cos(i * 3.1) * 480).sub(from).normalize();
    const p = meet(hills, from, along);
    if (!p) continue;
    met++;
    expect(Math.abs(p.y - heightAt(hills, p.x, p.z))).toBeLessThan(0.02);
    expect(p.clone().sub(from).cross(along).length()).toBeLessThan(1e-3);
    // Nothing stood in the way before it.
    const d = p.distanceTo(from);
    for (let k = 1; k < 50; k++) {
      const q = from.clone().addScaledVector(along, (d * k) / 50.5);
      if (Math.max(Math.abs(q.x), Math.abs(q.z)) < 500) expect(q.y).toBeGreaterThan(heightAt(hills, q.x, q.z) - 0.02);
    }
  }
  expect(met).toBeGreaterThan(190);
  expect(meet(hills, new THREE.Vector3(0, 400, 0), new THREE.Vector3(0, 1, 0))).toBeUndefined();
  expect(meet(hills, new THREE.Vector3(2000, 400, 0), new THREE.Vector3(0, -1, 0))).toBeUndefined();
});
test("a graded pad is level, takes the ground's own height and leaves banks that would stand", () => {
  const pad = { x: 120, z: -80, radius: 40 };
  const { z, heights } = graded(hills, [pad]);
  const now = { ...hills, z };
  let [sum, n] = [0, 0];
  for (let i = 0; i < z.length; i++) {
    const [x, y] = [((i % 101) - 50) * 10, (Math.floor(i / 101) - 50) * 10];
    const away = Math.hypot(x - pad.x, y - pad.z);
    if (away <= pad.radius) {
      expect(z[i]).toBeCloseTo(heights[0]!, 4);
      sum += hills.z[i]!;
      n++;
    }
    if (away > pad.radius + 90) expect(z[i]).toBe(hills.z[i]!);
    else expect(Math.abs(z[i]! - heights[0]!)).toBeLessThanOrEqual(Math.max(0, away - pad.radius) / 2.5 + Math.abs(hills.z[i]! - z[i]!) + 1e-3 + (z[i] === hills.z[i] ? 1e9 : 0));
  }
  expect(heights[0]).toBeCloseTo(sum / n, 3);
  expect(heightAt(now, pad.x, pad.z)).toBeCloseTo(heights[0]!, 4);
});
test("the ground moves from one survey to the other, and everything standing on it is told where it is", () => {
  const later = hills.z.map((v, i) => v + (i % 101 > 50 ? 9 : 0));
  const g = makeGround({ span: 100, most: 10 });
  g.set(hills, "ME", later);
  const at = [23, -11] as const;
  const low = g.high(...at);
  g.morph(1);
  expect((g.high(...at) - low) / g.unit).toBeCloseTo(9, 3);
  g.morph(0.5);
  expect((g.high(...at) - low) / g.unit).toBeCloseTo(4.5, 3);
  const p = g.hit(new THREE.Ray(new THREE.Vector3(at[0], 60, at[1]), new THREE.Vector3(0, -1, 0)))!;
  expect(p.y).toBeCloseTo(g.high(...at), 3);
  g.morph(0);
  expect(g.high(...at)).toBeCloseTo(low, 5);
});
test("a road is level across and a stream lies on what is under it", () => {
  const run = { pts: Array.from({ length: 30 }, (_, i): [number, number] => [-200 + i * 14, 40 + 30 * Math.sin(i / 5)]), half: Array(30).fill(4) as number[] };
  for (const level of [true, false]) {
    const g = strips(hills, [run], 0.1, level);
    const p = g.attributes.position!;
    for (let i = 0; i < p.count; i++) expect(p.getY(i)).toBeGreaterThan(heightAt(hills, p.getX(i), p.getZ(i)) + 0.09);
    if (!level) for (let i = 0; i < p.count; i++) expect(p.getY(i)).toBeCloseTo(heightAt(hills, p.getX(i), p.getZ(i)) + 0.1, 3);
    expect(Math.max(...(g.attributes.aAlong!.array as Float32Array))).toBeGreaterThan(29 * 14);
  }
});

/* ---------- Drainage ---------- */
test.skipIf(!has(`${START}.ground`))("streams follow the engine's drainage, down the fine ground, to the cell", () => {
  const p = place(byId(START));
  const g = measured(p);
  const { below } = engine.twin<{ below: number[] }>("terrain", { z: g.z });
  // The cell where the page opens it: on the landfill as traced, on the spot that the most ground drains to.
  const out = engine.twin<Storm>("storm", { ...g, plan: { ...PLAN, ...OPENING, ...opens(g.z, below, p.foot) }, drain: null });
  const land = landOf(START);
  const lines = courses(land, below, out.uphill, GRID, 4);
  expect(lines.length).toBeGreaterThan(5);
  const nodes = out.uphill.map((i): [number, number] => [((i % GRID) - (GRID - 1) / 2) * CELL, (Math.floor(i / GRID) - (GRID - 1) / 2) * CELL]);
  let trunk = 0;
  let [down, all] = [0, 0];
  for (const { pts, area } of lines) {
    expect(pts.length).toBe(area.length);
    for (let i = 1; i < area.length; i++) expect(area[i]!).toBeGreaterThanOrEqual(area[i - 1]!);
    trunk = Math.max(trunk, ...area);
    // Never further from the path the engine took than the next sample of its grid.
    for (const [x, z] of pts) expect(Math.min(...nodes.map((n) => Math.hypot(n[0] - x, n[1] - z)))).toBeLessThan(CELL);
    down += heightAt(land, ...pts[0]!) - heightAt(land, ...pts[pts.length - 1]!) > -0.5 ? 1 : 0;
    all++;
  }
  expect(down / all).toBeGreaterThan(0.9);
  // Nothing carries more than all the ground that drains there.
  expect(trunk).toBeGreaterThan(out.uphill_m2 * 0.15);
  expect(trunk).toBeLessThanOrEqual(out.uphill_m2 * 1.001);
});

/* ---------- Rain ---------- */
/** Drops to a cubic metre between two sizes in millimetres, times `of`, by adding up Marshall and Palmer's curve. */
const over = (rate: number, from: number, of: (mm: number) => number) => {
  let sum = 0;
  const step = 0.001;
  for (let d = from + step / 2; d < 9; d += step) sum += 8000 * Math.exp(-slope(rate) * d) * of(d) * step;
  return sum;
};
describe("rain", () => {
  test("there are as many drops as Marshall and Palmer counted", () => {
    for (const rate of [0.5, 2.55, 10]) expect(dropsPerCubicMetre(rate, 1) / over(rate, 1, () => 1)).toBeCloseTo(1, 2);
    expect(dropsPerCubicMetre(5, 1)).toBeGreaterThan(dropsPerCubicMetre(1, 1));
  });
  test("they fall as fast as Gunn and Kinzer timed them", () => {
    // Metres a second in still air at sea level: Journal of Meteorology 6 (1949), table 2.
    for (const [mm, speed] of [[1, 4.03], [2, 6.49], [3, 8.06], [4, 8.83], [5, 9.09]] as const) expect(Math.abs(fallSpeed(mm) / speed - 1)).toBeLessThan(0.03);
  });
  test("together they bring down the day's rain", () => {
    // Millimetres an hour: each drop's volume, times how fast it lands.
    for (const rate of [1, 2.55, 5, 10]) {
      const lands = over(rate, 0, (d) => ((Math.PI / 6) * d ** 3 * 1e-9) * Math.max(0, fallSpeed(d))) * 3600 * 1000;
      expect(Math.abs(lands / rate - 1)).toBeLessThan(0.2);
    }
  });
  test("they hide what is behind them by the area they cover, twice over", () => {
    // Light that passes near a drop is bent out of the way as well as light that hits it.
    for (const rate of [1, 5]) {
      const each = over(rate, 0, (d) => (Math.PI / 4) * (d / 1000) ** 2);
      expect(veil(rate, 1600)).toBeCloseTo(1 - Math.exp(-2 * each * 1600), 2);
    }
  });
});

/* ---------- The two surveys ---------- */
test.skipIf(!has("flown-before.ground", "flown-after.ground"))("the lidar ground is drawn from the surveys the cells were measured on", () => {
  const [before, after] = ["flown-before.ground", "flown-after.ground"].map((f) => survey(f, SURVEY)) as [number[], number[]];
  const side = SURVEY;
  let [sum, n, drawn, counted] = [0, 0, 0, 0];
  for (let j = 1; j < flown.size - 1; j++)
    for (let i = 1; i < flown.size - 1; i++) {
      const at = j * flown.size + i;
      const [a, b] = [flown.mm[0][at]!, flown.mm[1][at]!];
      if (a < 0 || b < 0) continue;
      // The mean of the 3 m samples in each 10 m cell.
      const [u, v] = [(i / (flown.size - 1)) * (side - 1), (j / (flown.size - 1)) * (side - 1)];
      let [d, k] = [0, 0];
      for (let y = Math.round(v) - 1; y <= Math.round(v) + 1; y++)
        for (let x = Math.round(u) - 1; x <= Math.round(u) + 1; x++) {
          d += after[y * side + x]! - before[y * side + x]!;
          k++;
        }
      sum += Math.abs(d / k - (b - a) / 1000);
      drawn += d / k;
      counted += (b - a) / 1000;
      n++;
    }
  // Both flights returned a height for about three cells in four.
  expect(n).toBeGreaterThan(7000);
  expect(sum / n).toBeLessThan(0.25);
  expect(Math.abs(drawn / counted - 1)).toBeLessThan(0.02);
});

test("the room a source line keeps for the trees' credit is the credit for all the trees the survey found", () => {
  for (const found of [6_014, 16_709, 123_456]) expect(held(found)).toBe(credit({ trees: found, found }));
  // As long as the credit of a scene that plants fewer, while the count has as many digits (its figures are all as wide).
  expect(held(17_496).length).toBe(credit({ trees: 12_008, found: 12_008 }).length);
  expect(held(17_496).replace(/\d/g, "0")).toBe(credit({ trees: 12_008, found: 12_008 }).replace(/\d/g, "0"));
  expect(credit({ trees: 4, found: 0 })).toBe("");
});
