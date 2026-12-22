/**
 * The national map's projection and the relief on it.
 *
 * The relief is cut by `bun src/nation.ts` and is not in the repository. Without it, or without `dwebp` to read the
 * picture, those tests are skipped.
 */
import { expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { aerial, atlas } from "../data";
import { locate, NOWHERE, partOf, project, SHEET, upright } from "../geo";
import { pack, predict } from "../twin";
import { relief } from "./country";

const NX = Math.round(SHEET.wide / SHEET.step) + 1;
const NZ = Math.round(SHEET.deep / SHEET.step) + 1;

test("a point of the map leads back to its place on the ground, in every part of it", () => {
  for (const [lon, lat, state] of [
    [-79.3, 42.2, "NY"],
    [-124.2, 48.1, "WA"],
    [-81.2, 25.3, "FL"],
    [-149.9, 61.2, "AK"],
    [-179.1, 51.3, "AK"],
    [-157.9, 21.3, "HI"],
    [-66.1, 18.4, "PR"],
    [144.8, 13.5, "GU"],
  ] as const) {
    const [x, z] = project(lon, lat, state);
    const back = locate(partOf(lon, lat, state), x, z);
    expect(back[0]).toBeCloseTo(lon, 8);
    expect(back[1]).toBeCloseTo(lat, 8);
  }
});

test("every landfill on the map stands on the sheet the relief is cut from", () => {
  for (const s of atlas().sites) {
    const [x, z] = project(s[4], s[5], s[3]);
    expect(x > SHEET.x && x < SHEET.x + SHEET.wide && z > SHEET.z && z < SHEET.z + SHEET.deep).toBe(true);
  }
});

test("the relief is read at its samples, straight between them, and level where there is no land", () => {
  const z = Array.from({ length: NX * NZ }, (_, k) => (k % NX < 3 ? NOWHERE : (k % NX) * 4 + Math.floor(k / NX) * 6));
  const r = relief(pack(predict(z, NX)));
  const at = (i: number, j: number) => r.height(SHEET.x + i * SHEET.step, SHEET.z + j * SHEET.step);
  expect(at(10, 20)).toBeCloseTo((40 + 120) / 2000, 6);
  // A plane, so any point between samples is on it too.
  expect(at(10.3, 20.4)).toBeCloseTo((10.3 * 4 + 20.4 * 6) / 2000, 5);
  expect(at(10.8, 20.9)).toBeCloseTo((10.8 * 4 + 20.9 * 6) / 2000, 5);
  expect(at(1, 20)).toBe(0);
  expect(() => relief(pack([1, 2, 3]))).toThrow("samples");
});

const file = join(aerial, "nation.ground");
test.skipIf(!existsSync(file))("the relief stands at the heights these towns are known by", () => {
  const { height, land } = relief(readFileSync(file));
  // Published elevations, metres. A sample is the mean of some 10 km, so these towns stand on broad, even ground. Laramie
  // doesn't: the survey has it at its 2,184 m, but the mountains beside it lift the mean 75 m. Alaska is drawn smaller, so
  // a sample there is the mean of some 28 km, which rules out Fairbanks and its hills too.
  for (const [name, state, lon, lat, metres] of [
    ["Denver", "CO", -104.99, 39.74, 1609],
    ["Dodge City", "KS", -100.02, 37.75, 760],
    ["Amarillo", "TX", -101.83, 35.2, 1100],
    ["Alamosa", "CO", -105.87, 37.47, 2299],
    ["Bismarck", "ND", -100.78, 46.81, 514],
    ["Memphis", "TN", -90.05, 35.15, 80],
    ["Indianapolis", "IN", -86.16, 39.77, 218],
    ["New Orleans", "LA", -90.07, 29.95, 1],
    ["Orlando", "FL", -81.38, 28.54, 30],
    ["Fort Yukon", "AK", -145.27, 66.56, 132],
    ["Bethel", "AK", -161.76, 60.79, 3],
  ] as const) {
    const m = height(...project(lon, lat, state)) / upright(partOf(lon, lat, state));
    expect(`${name} ${Math.abs(m - metres) < 70 ? "is right" : `is at ${m.toFixed(0)} m, not ${metres}`}`).toBe(`${name} is right`);
  }
  // About half the sheet is land.
  const share = land.reduce((n, v) => n + v, 0) / land.length;
  expect(share).toBeGreaterThan(0.4);
  expect(share).toBeLessThan(0.65);
});

const picture = join(aerial, "nation-small.webp");
const reader = Bun.which("dwebp");
test.skipIf(!existsSync(picture) || !reader)("the picture shows land where there is land", () => {
  const p = Bun.spawnSync([reader!, "-quiet", "-pam", "-o", "-", picture]);
  const [, w, h] = new TextDecoder().decode(p.stdout.subarray(0, 80)).match(/WIDTH (\d+)\nHEIGHT (\d+)/)!.map(Number) as [number, number, number];
  const px = p.stdout.subarray(p.stdout.length - w * h * 4);
  const at = (lon: number, lat: number, state = "") => {
    const [x, z] = project(lon, lat, state);
    const k = (Math.floor(((z - SHEET.z) / SHEET.deep) * h) * w + Math.floor(((x - SHEET.x) / SHEET.wide) * w)) * 4;
    return [px[k]!, px[k + 1]!, px[k + 2]!, px[k + 3]!] as const;
  };
  for (const [lon, lat] of [[-87, 43.5], [-90, 27.5], [-74, 37], [-104, 50.2], [-108, 29]] as const) expect(at(lon, lat)[3]).toBeLessThan(8);
  for (const [lon, lat, s] of [[-98, 39, "KS"], [-79.3, 42.1, "NY"], [-155.5, 19.6, "HI"], [-150, 64, "AK"], [-66.4, 18.2, "PR"]] as const) expect(at(lon, lat, s)[3]).toBeGreaterThan(248);
  // The Appalachians are green in summer and the Bonneville flats are white.
  const [r, g] = at(-83.5, 35.6);
  expect(g).toBeGreaterThan(r);
  expect(Math.min(...at(-113.8, 40.8).slice(0, 3))).toBeGreaterThan(150);
});
