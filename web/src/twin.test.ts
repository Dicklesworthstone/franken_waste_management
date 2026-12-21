/**
 * The twins the page runs must be the project's own calculations. twin.reference.json holds answers from the Python in
 * tools/decision_checks for real sites; the compiled Rust has to give the same ones.
 */
import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { atlas, byId, fleet, flown, ground, place } from "./data";
import { Engine } from "./engine";
import { OPENING, PLAN as FILL } from "./figures/fill";
import { heightOf, layers, MIDDLE, type Fill } from "./figures/mound";
import { OPENING as WET, PLAN as STORM, type Storm } from "./figures/storm";
import { counts, matched } from "./stages";
import { CELL, GRID, pack, predict, restore, START, unpack, wettest, type Site } from "./twin";

const engine = new Engine(new WebAssembly.Module(readFileSync(resolve(import.meta.dir, "../engine/engine.wasm"))));
interface Case {
  id: string;
  change: Record<string, string | number>;
  k: number | null;
  cell_m2: number;
  upslope_m2: number;
  result: Record<string, number | null>;
  by_trucks: number[];
  layer: { peak: number; hours: number; over: number } | null;
  tank: number[];
}
const known: {
  storm: Case[];
  sweep: { id: string; spots: [east: number, north: number, m2: number, short: number][] };
  landfill: { id: string; occupied_m3: number; settlement_m3: number; tons: number[]; rebuilt: number; path: number[] | null }[];
} = JSON.parse(readFileSync(join(import.meta.dir, "twin.reference.json"), "utf8"));

/** Within a billionth, or a billionth of a unit near zero. */
const same = (got: number | null | undefined, want: number | null | undefined, within = 1e-9) => {
  if (want === null || want === undefined) return expect(got ?? null).toBeNull();
  expect(Math.abs(got! - want) / Math.max(1, Math.abs(want))).toBeLessThan(within);
};
/** The study names three covers; the engine takes the shares of the cell that are open and capped. */
const covers: Record<string, object> = { active: { open: 100, capped: 0 }, capped: { open: 0, capped: 100 }, mixed: { open: 50, capped: 20 } };
const planOf = ({ cover = "mixed", ...rest }: Case["change"]) => ({ ...STORM, ...covers[cover], ...rest });
const site = (s: Site, gas = false) => ({ start: s.start, tons: s.tons, design: s.design, open: s.open, ...(gas ? { gas: s.gas } : {}) });

describe("the storm twin gives the study's answers", () => {
  known.storm.forEach((c, i) =>
    test(`case ${i + 1}: ${byId(c.id).name}, ${JSON.stringify(c.change)}`, () => {
      const drain = c.k === null ? null : { k: c.k, length: 30, grade: 2, pores: 30, thickness: 60 };
      const r = engine.twin<Storm & Record<string, number>>("storm", { ...ground(place(byId(c.id))), plan: planOf(c.change), drain });
      expect([r.hours, r.cell_m2, r.uphill_m2]).toEqual([8760, c.cell_m2, c.upslope_m2]);
      const names: Record<string, string> = { rain: "rain_mm", deficit: "short", blocked_hours: "blocked", limited_hours: "limited" };
      for (const [name, want] of Object.entries(c.result)) same(r[names[name] ?? name], want);
      r.by_trucks.forEach((v, n) => same(v, c.by_trucks[n]));
      if (c.layer) {
        same(r.layer_peak, c.layer.peak);
        expect(r.layer_hours).toBe(c.layer.hours);
        same(r.layer_over, c.layer.over);
      }
      // The drawing carries the tank to a tenth of a cubic metre.
      c.tank.forEach((v, n) => expect(Math.abs(r.tank_hourly[n * 30 * 24 + 23]! - v)).toBeLessThan(0.051));
      // Every cubic metre is accounted for.
      expect(Math.abs(r.error!)).toBeLessThan(1e-6);
    }),
  );
  test("trying spots gives the same deficits as running each one", () => {
    const { id, spots } = known.sweep;
    const r = engine.twin("sweep", { ...ground(place(byId(id))), plan: STORM, north: [8, 0, -8], east: [-8, 0, 8] });
    expect(r.years).toBe(9);
    expect(r.hours).toBe(9 * 8760);
    expect(r.spots.map((s: number[]) => [s[0], s[1], s[2]! * CELL * CELL])).toEqual(spots.map(([e, n, m2]) => [e, n, m2]));
    r.spots.forEach((s: number[], i: number) => expect(Math.abs(s[3]! - spots[i]![3])).toBeLessThan(0.051));
  });
});

describe("the landfill twin gives the studies' answers", () => {
  for (const c of known.landfill)
    test(byId(c.id).name, () => {
      const s = byId(c.id);
      // The study's own tonnes: the extract rounds them to whole ones.
      const r = engine.twin<Fill & { volume_now: number }>("landfill", { site: { ...site(s, true), tons: c.tons }, plan: { ...FILL, keeps_filling: false } });
      expect(s.tons).toEqual(c.tons.map(Math.round));
      same(r.volume_now, c.occupied_m3, 1e-7);
      if (!c.rebuilt) return;
      same(r.gas!.at_filing, c.rebuilt);
      // The engine rounds a year's methane to the kilogram.
      c.path?.forEach((v, n) => expect(Math.abs(r.gas!.made[r.known + n]! - v)).toBeLessThan(0.00051));
    });
  test("the engine rebuilds every filed gas figure to within a hundredth", () => expect(matched(engine)).toBe(counts.gas));
  test("a landfill packed as usual fills on its filed date", () => {
    let dated = 0;
    for (const s of fleet.sites.filter((x) => x.open)) {
      const r = engine.twin<Fill & { filed_takes: number }>("landfill", { site: site(s), plan: FILL });
      if (!r.filed_closes) continue;
      dated++;
      same(r.closes, r.filed_closes, 1e-6);
      same(r.takes, r.filed_takes, 1e-6);
    }
    expect(dated).toBeGreaterThan(700);
  });
  test("the layers drawn add up to the volume the engine gives", () => {
    const s = byId(START);
    for (const plan of [FILL, OPENING, { ...FILL, density: 1, soil: 5, strain: 25 }]) {
      const f = engine.twin<Fill>("landfill", { site: site(s), plan });
      for (let y = 1; y <= f.tons.length; y += 3) {
        const drawn = layers(f, plan, y).reduce((a, b) => a + b, 0);
        // The page starts each layer's clock when its year ends, the engine at the middle of the year.
        expect(Math.abs(drawn / f.volume[y - 1]! - 1)).toBeLessThan(0.02);
      }
    }
    expect(heightOf(0)).toBeLessThan(0);
    expect(heightOf(1)).toBeGreaterThan(heightOf(0.5));
    expect(MIDDLE).toEqual({ density: FILL.density, soil: FILL.soil, strain: FILL.strain });
  });
});

test("the fleet closes on the same dates as the landfill twin", () => {
  const open = fleet.sites.filter((s) => s.open).slice(0, 40);
  const r = engine.twin("fleet", { growth: 0, to: 2140, sites: open.map((s) => [s.start + s.tons.length - 1, s.design, s.tons.reduce((a, b) => a + b, 0), s.tons.at(-1)]) });
  open.forEach((s, i) => {
    const f = engine.twin<Fill>("landfill", { site: site(s), plan: FILL });
    if (f.filed_closes && r.closes[i]) expect(Math.abs(r.closes[i] - f.filed_closes)).toBeLessThan(0.01);
  });
});
test("the two flights differ by what the lidar study measured", () => {
  const r = engine.twin("surveys", { size: flown.size, before: flown.mm[0], after: flown.mm[1], x0: 0, y0: 0, x1: flown.size - 1, y1: flown.size - 1 });
  // The study's total comes from unrounded heights; the extract keeps millimetres.
  expect(Math.abs(r.net_m3 - 1_276_477.4)).toBeLessThan(5);
  expect(r.rise_m3 - r.fall_m3).toBeCloseTo(r.net_m3, 3);
});
test("a bad request is refused, not answered", () => {
  const g = ground(place(byId(START)));
  expect(() => engine.twin("storm", { ...g, plan: { ...STORM, trucks: 40 }, drain: null })).toThrow();
  expect(() => engine.twin("storm", { ...g, z: g.z.slice(1), plan: STORM, drain: null })).toThrow();
  expect(() => engine.twin("no-such-twin", {})).toThrow();
});
test("the opening scenes have something to show", () => {
  const g = ground(place(byId(START)));
  const at = wettest(g.z, engine.twin("terrain", { z: g.z }).below);
  const r = engine.twin<Storm>("storm", { ...g, plan: { ...WET, ...at }, drain: null });
  expect(r.short).toBeGreaterThan(0);
  // Some number of tankers holds it.
  expect(r.by_trucks.some((v) => v < 0.5)).toBe(true);
  const f = engine.twin<Fill>("landfill", { site: site(byId(START)), plan: OPENING });
  expect(f.closes! - f.filed_closes!).toBeGreaterThan(1);
});

test("the extract unpacks to what went into it", () => {
  const { z } = ground(place(byId(START)));
  expect(z.length).toBe(GRID * GRID);
  expect(restore(unpack(pack(predict(z, GRID))), GRID)).toEqual(z);
  expect(unpack(pack([0, -1, 1, 300, -70_000, 2 ** 33]))).toEqual([0, -1, 1, 300, -70_000, 2 ** 33]);
  expect(atlas().sites.length).toBe(counts.sites);
});
test("only federal sources are in the extract", () => {
  // State registers, FOIA releases and licensed data stay out of what the site publishes.
  const text = JSON.stringify(fleet) + JSON.stringify({ ...flown, mm: [] });
  expect(text).not.toMatch(/massdep|swis|tceq|georgia epd|foia|licen[sc]ed/i);
});
