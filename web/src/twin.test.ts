/**
 * The twins the page runs must be the project's own calculations. twin.reference.json holds answers from the Python in
 * tools/decision_checks for real sites; the compiled Rust has to give the same ones.
 */
import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { elsewhere, find, FLOWN, GROUND, LEDGER } from "./client/sites";
import { aerial, atlas, byId, drawn, flies, fleet, flown, ground, place, plainById } from "./data";
import { Engine } from "./engine";
import { closing, columns, LATEST, standing } from "./figures/atlas";
import { months, OPENING, PLAN as FILL, verdict } from "./figures/fill";
import { capture } from "./figures/gas";
import { around, credited, flewIn, MEASURED, onCells } from "./figures/flown";
import { amount, fmt, rng } from "./figures/lib";
import { flareFlow, heightOf, layers, MIDDLE, type Fill } from "./figures/mound";
import { date, OPENING as WET, opens, PLAN as STORM, type Storm } from "./figures/storm";
import { mapped } from "./geo";
import { counts, matched } from "./stages";
import { ACROSS, apart, CELL, decimetres, filedBetween, FINE, footing, gain, grewFrom, GRID, layered, levelling, measure, onFootprint, overlay, pack, predict, restore, RING, START, STUDIED, SURVEYED, surveysIn, touching, traceHash, TRACED, unpack, wettest, when, type Gain, type Plain, type Site } from "./twin";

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
  test("each twin on a gauge replays the newest whole year of rain at a gauge within 25 km, and a 2024 runs all 366 days", () => {
    const years = new Map<number, Site[]>();
    for (const s of fleet.sites.filter((x) => x.grid !== undefined)) {
      const p = place(s);
      if (p.ground!.grid) continue;
      expect([2024, 2025]).toContain(p.ground!.year);
      expect(ground(p).rain.length).toBe(p.ground!.year === 2024 ? 366 : 365);
      expect(p.ground!.km).toBeLessThanOrEqual(25);
      years.set(p.ground!.year, [...(years.get(p.ground!.year) ?? []), s]);
    }
    // 2025 wherever a gauge within 25 km has all of it; 2024 only where none does.
    expect([years.get(2025)?.length, years.get(2024)?.length]).toEqual([696, 75]);
    for (const s of years.get(2024)!.slice(0, 3)) {
      const g = ground(place(s));
      const r = engine.twin<Storm & { error: number }>("storm", { ...g, plan: { ...STORM, ...wettest(g.z, engine.twin("terrain", { z: g.z }).below) }, drain: null });
      expect([r.hours, r.tank_hourly.length, r.daily.short.length]).toEqual([366 * 24, 366 * 24, 366]);
      // The rain of December 31 is in the year, and every cubic metre is accounted for.
      same(r.rain_mm, g.rain.reduce((a, b) => a + b, 0) / 10);
      expect(Math.abs(r.error)).toBeLessThan(1e-6);
    }
  });
  test("where no gauge within 25 km has a whole year, the twin replays 2025 in the nClimGrid-Daily cell over the landfill", () => {
    const gridded = fleet.sites.filter((s) => s.grid !== undefined && place(s).ground!.grid === "nclimgrid");
    expect(gridded.length).toBe(120);
    for (const s of gridded) {
      const p = place(s);
      const g = ground(p);
      expect([p.ground!.year, g.rain.length, p.ground!.gauge]).toEqual([2025, 365, "nClimGrid-Daily"]);
      // The cell is 1/24 degree on a side and holds the filed point, so its middle is at most half its diagonal away.
      expect(p.ground!.km).toBeLessThanOrEqual(3.3);
      const mm = g.rain.reduce((a, b) => a + b, 0) / 10;
      expect(mm).toBeGreaterThan(50);
      expect(mm).toBeLessThan(3500);
    }
    for (const s of [gridded[0]!, gridded.at(-1)!]) {
      const g = ground(place(s));
      const r = engine.twin<Storm & { error: number }>("storm", { ...g, plan: { ...STORM, ...wettest(g.z, engine.twin("terrain", { z: g.z }).below) }, drain: null });
      expect([r.hours, r.daily.short.length]).toEqual([8760, 365]);
      same(r.rain_mm, g.rain.reduce((a, b) => a + b, 0) / 10);
      expect(Math.abs(r.error)).toBeLessThan(1e-6);
    }
  });
  test("outside nClimGrid-Daily, the twin replays 2025 in the Daymet cell under the landfill, so every landfill with a ledger has one", () => {
    expect(fleet.sites.every((s) => s.grid !== undefined && s.gauge !== undefined)).toBe(true);
    const daymet = drawn.filter((s) => place(s).ground!.grid === "daymet");
    expect(daymet.length).toBe(186);
    for (const s of daymet) {
      const p = place(s);
      const g = ground(p);
      expect([p.ground!.year, g.rain.length, p.ground!.gauge]).toEqual([2025, 365, "Daymet"]);
      // The cell is the one under the middle of the landfill's window, which is the landfill's point.
      expect(p.ground!.km).toBeLessThanOrEqual(0.1);
      const mm = g.rain.reduce((a, b) => a + b, 0) / 10;
      expect(mm).toBeGreaterThan(50);
      expect(mm).toBeLessThan(12000);
    }
    // Nearly all are where nClimGrid-Daily does not reach.
    expect(daymet.filter((s) => ["AK", "HI", "PR"].includes(s.state)).length).toBeGreaterThan(daymet.length * 0.9);
    for (const s of [daymet[0]!, daymet.at(-1)!]) {
      const g = ground(place(s));
      const r = engine.twin<Storm & { error: number }>("storm", { ...g, plan: { ...STORM, ...wettest(g.z, engine.twin("terrain", { z: g.z }).below) }, drain: null });
      expect([r.hours, r.daily.short.length]).toEqual([8760, 365]);
      same(r.rain_mm, g.rain.reduce((a, b) => a + b, 0) / 10);
      expect(Math.abs(r.error)).toBeLessThan(1e-6);
    }
  });
  test("a landfill with no ledger is drawn by its ground and rain alone, from what its record says", () => {
    const FROM = ["hh", "lmop", "tt", "rcra", "ddrt"] as const;
    expect(FROM.map((f) => fleet.plain.filter((s) => s.from === f).length)).toEqual([441, 968, 185, 27, 1815]);
    const ledger = new Set(fleet.sites.map((s) => s.id));
    // What its record says, what a look at its photograph found (`foot`, `unseen`; src/footprints.json), what its
    // traced footprint measures on its square (`measured`), and what it gained between two surveys (`grew`).
    const keys = ["at", "city", "foot", "from", "grew", "gauge", "grid", "id", "kind", "low", "measured", "name", "open", "state", "unseen"];
    const ID = { hh: /^\d+$/, lmop: /^L\d+$/, tt: /^T\d+$/, rcra: /^R[A-Z0-9]+$/, ddrt: /^D\d+$/ };
    for (const s of fleet.plain) {
      expect(ledger.has(s.id)).toBe(false);
      expect(mapped(...s.at)).toBe(true);
      expect(s.state).toMatch(/^[A-Z]{2}$/);
      expect(s.id).toMatch(ID[s.from]);
      // Only the lists that say what a landfill takes give it a kind.
      expect(s.kind === undefined).toBe(s.from === "hh" || s.from === "lmop");
      expect(Object.keys(s).every((k) => keys.includes(k))).toBe(true);
      const p = place(s);
      // No years of waste, design or gas are made up for it.
      expect(["tons", "start", "design", "area", "gas"].some((k) => k in p)).toBe(false);
      expect(ground(p).rain.length).toBe(p.ground.year === 2024 ? 366 : 365);
      expect(p.ground.km).toBeLessThanOrEqual(p.ground.grid === "daymet" ? 0.1 : p.ground.grid ? 3.3 : 25);
    }
    for (const s of FROM.map((f) => fleet.plain.find((x) => x.from === f)!)) {
      const g = ground(place(s));
      const r = engine.twin<Storm & { error: number }>("storm", { ...g, plan: { ...STORM, ...wettest(g.z, engine.twin("terrain", { z: g.z }).below) }, drain: null });
      expect(r.hours).toBe(g.rain.length * 24);
      same(r.rain_mm, g.rain.reduce((a, b) => a + b, 0) / 10);
      expect(Math.abs(r.error)).toBeLessThan(1e-6);
    }
  });
  test("a landfill moved off its filed point stands on its own ground, apart from every other landfill that files", () => {
    const located = JSON.parse(readFileSync(join(import.meta.dir, "located.json"), "utf8")) as Record<string, { lmop: string }>;
    const filers = [...fleet.sites.filter((s) => s.grid !== undefined), ...fleet.plain.filter((s) => s.from === "hh")];
    const km = (a: [number, number], b: [number, number]) => {
      const d = Math.PI / 180;
      return 6371 * Math.hypot((b[0] - a[0]) * d * Math.cos(((a[1] + b[1]) / 2) * d), (b[1] - a[1]) * d);
    };
    // 176 with a ledger and 49 without.
    expect(Object.keys(located).length).toBe(225);
    for (const [id, { lmop }] of Object.entries(located)) {
      const s = filers.find((f) => f.id === id)!;
      expect(ground(place(s)).rain.length).toBeGreaterThanOrEqual(365);
      // The LMOP record it now stands on is not drawn a second time as a landfill of its own.
      expect(drawn.some((d) => d.id === `L${lmop.slice(5)}`)).toBe(false);
      expect(Math.min(...filers.filter((f) => f !== s).map((f) => km(f.at, s.at)))).toBeGreaterThanOrEqual(0.5);
    }
    // Mayaguez PR was filed on Mona Island, 78 km out. It stands on Puerto Rico, and the states' list record of the
    // same landfill, which sits at its LMOP point, is not drawn beside it.
    expect(plainById("1007578").at[0]).toBeGreaterThan(-67.3);
    expect(drawn.some((d) => d.id === "D119574")).toBe(false);
    // Toro Energy of Ohio files for American LF. Moved to that LMOP point it goes by that name too, so the states' list
    // record of American Landfill Inc, 1.13 km away, is not drawn as a second landfill. Nor is Chaffee Landfill, 1.39 km
    // from the filing of Waste Management of New York, which LMOP names Chaffee LF.
    expect(located["1007722"]?.lmop).toBe("lmop:1195");
    expect(drawn.some((d) => d.id === "D111836" || d.id === "D111756")).toBe(false);
    // Altamont CA stays where it is filed, though its square shows hills and wind turbines: the study's answers above
    // were computed on that window, and they are not recomputed here.
    expect(located["1007699"]).toBeUndefined();
    // LMOP puts North Miramar at West Miramar's point, so it stays where it is filed.
    expect(located["1007558"]).toBeUndefined();
    expect(km(plainById("1007558").at, byId("1005061").at)).toBeGreaterThan(0.5);
  });
  test("a landfill that only the states' lists, subpart TT or RCRA name is drawn once, where no other landfill stands", () => {
    const listed = fleet.plain.filter((s) => s.from === "tt" || s.from === "rcra" || s.from === "ddrt");
    const all = [...fleet.sites, ...fleet.plain];
    const km = (a: [number, number], b: [number, number]) => {
      const d = Math.PI / 180;
      return 6371 * Math.hypot((b[0] - a[0]) * d * Math.cos(((a[1] + b[1]) / 2) * d), (b[1] - a[1]) * d);
    };
    for (const s of listed) {
      // The nearest other landfill with a twin, of any record, is at least half a kilometre off.
      const near = Math.min(...all.filter((o) => o !== s).map((o) => km(o.at, s.at)));
      expect(near).toBeGreaterThanOrEqual(0.5);
    }
    // Each kind the lists name has twins: landfills for household waste, for construction and demolition debris, for
    // industrial waste and for hazardous waste.
    for (const k of ["msw", "cd", "industrial", "hazardous"]) expect(listed.some((s) => s.kind === k)).toBe(true);
    expect(listed.filter((s) => s.from === "tt").every((s) => s.kind === "industrial")).toBe(true);
  });
  test("only landfills with a ledger stand as columns on the map or come up for the twins that run on one", () => {
    const rows = atlas().sites;
    expect(columns(rows).length).toBe(counts.sites);
    expect(rows.filter((r) => r[9] & LEDGER).length).toBe(counts.sites);
    const bare = rows.filter((r) => !(r[9] & LEDGER));
    expect(bare.length).toBe(counts.plain);
    // A plain landfill flown twice is flagged for the Lidar twin as well, which runs on its two surveys, not a ledger;
    // the test of that twin's list checks the FLOWN bit.
    for (const r of bare) expect([r[6], r[8], r[9] & ~FLOWN, r[10]]).toEqual([0, 0, GROUND, []]);
    expect(counts.ground).toBe(drawn.length);
    // One drawn by its ground alone, with a name of its own, is found by the Storm twin's search and by none that runs
    // on a ledger.
    const one = fleet.plain.find((s) => find(rows, s.name).length === 1)!;
    expect(find(rows, one.name, GROUND).map((r) => r[0])).toEqual([one.id]);
    expect(find(rows, one.name, LEDGER)).toEqual([]);
  });
  test("a year of rain has a February 29 only when it has 366 days", () => {
    expect([date(58, 365), date(59, 365), date(364, 365)]).toEqual(["Feb 28", "Mar 1", "Dec 31"]);
    expect([date(58, 366), date(59, 366), date(60, 366), date(364, 366), date(365, 366)]).toEqual(["Feb 28", "Feb 29", "Mar 1", "Dec 30", "Dec 31"]);
  });
  test("trying spots gives the same deficits as running each one", () => {
    const { id, spots } = known.sweep;
    const r = engine.twin("sweep", { ...ground(place(byId(id))), plan: STORM, north: [8, 0, -8], east: [-8, 0, 8] });
    expect(r.years).toBe(9);
    expect(r.hours).toBe(9 * 8760);
    expect(r.spots.map((s: number[]) => [s[0], s[1], s[2]! * CELL * CELL])).toEqual(spots.map(([e, n, m2]) => [e, n, m2]));
    r.spots.forEach((s: number[], i: number) => expect(Math.abs(s[3]! - spots[i]![3])).toBeLessThan(0.051));
  });
});

// Full-fleet correctness checks include hundreds of fresh WASI instances or searches.
const fleetTimeout = 90_000;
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
  test("the engine rebuilds every filed gas figure to within a hundredth", () => expect(matched(engine)).toBe(counts.gas), fleetTimeout);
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
  }, fleetTimeout);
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
  const open = fleet.sites.filter((s) => s.open);
  const r = engine.twin("fleet", { growth: 0, to: 2140, sites: open.map((s) => [s.start + s.tons.length - 1, s.design, s.tons.reduce((a, b) => a + b, 0), s.tons.at(-1)]) });
  let dated = 0;
  open.forEach((s, i) => {
    const f = engine.twin<Fill>("landfill", { site: site(s), plan: FILL });
    if (!f.filed_closes || !r.closes[i]) return;
    dated++;
    expect(Math.abs(r.closes[i] - f.filed_closes)).toBeLessThan(0.01);
  });
  expect(dated).toBeGreaterThan(700);
}, fleetTimeout);
describe("the map", () => {
  const sites = columns(atlas().sites);
  closing(engine, sites, 0);
  const between = (s: Site, from: number, to: number) => s.tons.reduce((sum, t, i) => sum + (s.start + i >= from && s.start + i < to ? t : 0), 0);
  test("counts the tonnes that were filed, and the landfills filing them", () => {
    for (const year of [1965, 1984, 2003]) {
      const now = standing(sites, year + 1, 0);
      const filed = fleet.sites.reduce((sum, s) => sum + between(s, 0, year + 1), 0);
      expect(Math.abs(now.mass / filed - 1)).toBeLessThan(1e-9);
      // Through the whole of its last year, a landfill still takes waste.
      const filing = fleet.sites.filter((s) => between(s, 0, year + 1) > 0 && between(s, year, 9999) > 0).length;
      expect(standing(sites, year + 0.5, 0).taking).toBeGreaterThanOrEqual(filing);
      expect(standing(sites, year + 0.999, 0).taking).toBe(standing(sites, year + 0.5, 0).taking);
    }
    expect(Math.floor(LATEST)).toBe(Math.max(...fleet.sites.map((s) => s.year)));
    // Those that go on filing no waste aren't taking any, and never fill.
    const idle = sites.filter((s) => s.row[7] && !s.row[10].at(-1));
    expect(idle.length).toBe(6);
    expect(standing(idle, LATEST, 0).taking).toBe(0);
    expect(idle.filter((s) => s.closes !== null)).toEqual([]);
  });
  test("has a place for every landfill and every dot it draws", () => {
    expect(fleet.sites.filter((s) => !mapped(...s.at))).toEqual([]);
    const a = atlas();
    const drawn = elsewhere(a);
    expect(drawn.filter(([lon, lat]) => !mapped(lon, lat))).toEqual([]);
    expect(drawn.length).toBeGreaterThan(fleet.dots.length / 2 - 20);
    const places = Array.from({ length: fleet.dots.length / 2 }, (_, i): [number, number] => [fleet.dots[2 * i]! / 20, fleet.dots[2 * i + 1]! / 20]);
    expect(places.length).toBe(17_009);
    expect(drawn.length).toBe(16_999);
    expect(drawn).toEqual(places.filter(([x, y]) => mapped(x, y)));
    for (const s of fleet.sites) expect(a.states[s.state] ?? s.state).toBeArray();
  });
});
test("the months gained are the months between the two dates named", () => {
  const names = "January February March April May June July August September October November December".split(" ");
  const nth = (text: string) => names.indexOf(text.split(" ")[0]!) + 12 * Number(text.split(" ")[1]);
  let named = 0;
  for (const s of fleet.sites.filter((x) => x.open)) {
    const f = engine.twin<Fill>("landfill", { site: site(s), plan: OPENING });
    const { word, why } = verdict(f, s, OPENING);
    const [, late, early] = /^Full in (\w+ \d+) instead of (\w+ \d+)\.$/.exec(why) ?? [];
    if (!late) continue;
    named++;
    const n = nth(late) - nth(early!);
    expect(n).toBe(months(f.filed_closes!, f.closes!));
    expect(word).toBe(`+${n < 24 ? `${n} month${n === 1 ? "" : "s"}` : `${(n / 12).toFixed(1)} years`}`);
  }
  expect(named).toBeGreaterThan(600);
}, fleetTimeout);
test("each way a landfill's closing date can go has its own words", () => {
  const s = { open: true, start: 2000, tons: [1, 1] };
  const run = (closes: number | null, filed_closes: number | null) => ({ closes, filed_closes, takes: 10, filed_takes: 10, worth: 0 }) as Fill;
  const say = (a: number | null, b: number | null, plan = OPENING) => { const v = verdict(run(a, b), s, plan); return [v.tone, v.word, v.why]; };
  expect(say(2041.5, 2040.5)).toEqual(["yes", "+12 months", "Full in July 2041 instead of July 2040."]);
  expect(say(2040.5, 2041.5)).toEqual(["no", "−12 months", "Full in July 2040 instead of July 2041."]);
  expect(say(2040.5, 2040.51)).toEqual(["maybe", "Full July 2040", "The same month as packed and covered as usual."]);
  expect(say(2040.5, 2040.5, FILL)).toEqual(["maybe", "Full July 2040", "At the last filed rate, packed and covered as usual."]);
  expect(say(2140.5, null)).toEqual(["no", "Full July 2140", "Packed and covered as usual, it has room for over a century."]);
  expect(say(null, 2140.5)).toEqual(["yes", "Room for over a century", "Instead of full in July 2140."]);
  expect(verdict(run(null, null), { ...s, open: false }, FILL).word).toBe("Closed in 2001");
  expect(verdict(run(null, null), { ...s, open: false, tons: [1, 1, 0] }, FILL).word).toBe("Closed in 2001");
  expect(verdict(run(null, null), { ...s, tons: [1, 1, 0] }, FILL).word).toBe("Idle since 2001");
});
test("the flare reaches the collection setting even when rounded readings repeat on the way", () => {
  const s = byId(START);
  const f = engine.twin<Fill>("landfill", { site: site(s, true), plan: { ...FILL, ...capture(s.gas!) } });
  if (!f.gas) throw Error("The opening site's run must supply its methane series");
  const perSecond = (f.gas.made[25]! * 1000) / 0.678 / 0.5 / 31_557_600;
  const low = perSecond * 0.3;
  const high = perSecond * 0.6;
  expect(high).toBeLessThan(1.18);
  expect(low).toBeGreaterThan(0.01);
  for (const dt of [0.05, 1 / 60]) {
    let flow = high;
    for (const target of [low, high, 0]) {
      const start = flow;
      let plateau = false;
      for (let i = 0; i < 600 && flow !== target; i++) {
        const next = flareFlow(flow, target, dt);
        if (next !== flow && next.toFixed(2) === flow.toFixed(2)) plateau = true;
        expect(Math.abs(next - target)).toBeLessThan(Math.abs(flow - target));
        if (i === 0) expect(next).toBeCloseTo(target + (start - target) * Math.exp(-dt / 1.2), 12);
        flow = next;
      }
      expect(plateau).toBe(true);
      expect(flow).toBe(target);
      expect(flareFlow(flow, target, dt)).toBe(target);
    }
  }
});
test("a filing that says nothing was recovered starts at nothing", () => {
  const g = byId(START).gas!;
  expect(capture({ ...g, recovered: 0 })).toEqual({ collect: 0, better: 90 });
  expect(capture({ ...g, recovered: null })).toEqual({ collect: 60, better: 90 });
  expect(capture({ ...g, model: 100, recovered: 94 })).toEqual({ collect: 94, better: 94 });
  expect(capture({ ...g, model: 100, recovered: 130 })).toEqual({ collect: 95, better: 95 });
});
test("a search finds each part of a name, however it is punctuated", () => {
  const { sites } = atlas();
  const names = (text: string) => find(sites, text).map((r) => r[1]);
  for (const text of ["salem", "Winston-Salem", "winston salem", "hanes mill rd".replace(" rd", "")]) expect(names(text)).toContain("Hanes Mill Road Landfill");
  expect(names("jed solid waste")).toEqual(names("J.E.D. Solid Waste"));
  expect(names("jed solid waste").length).toBe(1);
  // Layon files; Ordot, closed in 2011, is drawn from LMOP.
  expect(names("guam")).toEqual(["Layon Municipal Solid Waste Landfill", "Ordot Landfill"]);
  expect(names("no such landfill")).toEqual([]);
  // Typing any landfill's own name finds it, unless more than a list's worth share it.
  for (const s of sites) {
    const matches = find(sites, s[1]);
    if (matches.length < 7) expect(matches.map((r) => r[0])).toContain(s[0]);
  }
}, fleetTimeout);
test("an exact landfill name stays in reach ahead of larger prefix and city matches", () => {
  // The states' list names S & S Grading's landfill in West Virginia "S&S". Now that the filing stands on it, that record
  // is left out as the same landfill, so the short name goes on a copy of the filing's row, which then has to come first
  // ahead of the filing's own longer name.
  const { sites: map } = atlas();
  const grading = map.find((row) => row[1] === "S & S Grading Inc Landfill" && row[3] === "WV");
  if (!grading) throw Error("The Storm map lost S & S Grading in West Virginia.");
  const target = structuredClone(grading);
  target[1] = "S&S";
  const sites = [...map, target];
  expect(target[9] & GROUND).toBe(GROUND);
  for (const query of ["S&S", " S & S, WV ", "s s west virginia"]) {
    const hits = find(sites, query, GROUND);
    expect(hits).toHaveLength(7);
    expect(hits[0]).toBe(target);
    expect(find(sites, query, LEDGER)).not.toContain(target);
  }
  const tons = (row: typeof target) => row[10].reduce((a, b) => a + b, 0);
  const totals = find(sites, "WV", GROUND).map(tons);
  expect(totals).toEqual([...totals].sort((a, b) => b - a));
  const local = structuredClone(target);
  local[2] = "West";
  const rows = sites.map((row) => (row === target ? local : row));
  for (const query of ["S&S West", "S&S West WV", "S&S West Virginia", "S&S West, West Virginia"]) {
    expect(find(rows, query, GROUND)[0]).toBe(local);
  }
  // Other landfills list Utqiaġvik as their city. It is also the name of one of them.
  for (const query of ["Utqiaġvik Landfill", "Utqiagvik Landfill Utqiagvik AK", "Utqiagvik Landfill Alaska"]) {
    expect(find(sites, query, GROUND)[0]?.[1]).toBe("Utqiaġvik Landfill");
  }
});
test("site search follows changed names, data availability and filed amounts on the same rows", () => {
  const rows = structuredClone(atlas().sites.slice(0, 2));
  const [a, b] = [rows[0]!, rows[1]!];
  a[1] = "Old École";
  b[1] = "New École";
  a[2] = b[2] = "Tipton";
  a[3] = "TX";
  b[3] = "PA";
  a[9] = b[9] = 3;
  a[10] = [3];
  b[10] = [1, 2];
  expect(find(rows, "ecole tip", 3)).toEqual([a, b]);
  expect(find(rows, "old texas")).toEqual([a]);
  a[1] = "Renamed";
  a[2] = "Altoona";
  a[3] = "PA";
  expect(find(rows, "old texas")).toEqual([]);
  expect(find(rows, "altoona penn")).toEqual([a]);
  expect(find(rows, "tip")).toEqual([b]);
  b[10].push(1);
  expect(find(rows, "PA")).toEqual([b, a]);
  b[9] = 1;
  expect(find(rows, "", 2)).toEqual([a]);
  expect(find(rows, "", 1)).toEqual([b, a]);
});

test("large quantities change units without passing through a thousand of the last", () => {
  expect([940, 19_999, 20_000, 999_499, 999_500, 9_994_999, 9_995_000, 999_949_999, 999_950_000, 8_396_000_000].map(amount)).toEqual(["940", "19,999", "20K", "999K", "1.00M", "9.99M", "10.0M", "999.9M", "1.00B", "8.40B"]);
  expect([-5e6, -0.3, -0.04].map((v) => amount(v))).toEqual(["−5.00M", "0", "0"]);
  expect([fmt(-0.04, 1), fmt(-0.05, 1), fmt(-1234.5, 1), fmt(-20), fmt(0)]).toEqual(["0.0", "−0.1", "−1,234.5", "−20", "0"]);
});
test("figures are written as toLocaleString writes them, from formatters kept for each number of digits", () => {
  const values = [0, -0, 0.5, -0.5, 1.5, 2.5, -2.5, 0.05, -0.05, 0.005, -0.004, 9.995, 99.95, 123_456_789.125, 1e21, -1e21, NaN, Infinity, -Infinity];
  const roll = rng(29);
  while (values.length < 4000) values.push((roll() - 0.5) * 10 ** Math.floor(roll() * 14 - 4));
  let checked = 0;
  for (const v of values)
    for (const digits of [0, 1, 2, 3]) {
      const made = v.toLocaleString("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits });
      expect(fmt(v, digits)).toBe(made.replace(/^-(?=[0.]*$)/, "").replace("-", "−"));
      checked++;
    }
  expect(checked).toBe(16_000);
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
  const p = place(byId(START));
  const g = ground(p);
  // Where the page opens the cell: on the landfill as traced on its photograph.
  expect(p.foot).toBeTruthy();
  const at = opens(g.z, engine.twin("terrain", { z: g.z }).below, p.foot);
  const r = engine.twin<Storm>("storm", { ...g, plan: { ...WET, ...at }, drain: null });
  expect(r.short).toBeGreaterThan(0);
  // Some number of tankers holds it.
  expect(r.by_trucks.some((v) => v < 0.5)).toBe(true);
  const f = engine.twin<Fill>("landfill", { site: site(byId(START)), plan: OPENING });
  expect(verdict(f, byId(START), OPENING).word).toBe("+19 months");
});

describe("a landfill's traced footprint", () => {
  test("reads cell by cell, a sample on it where half the cells it touches are marked", () => {
    const on = footing("1:1");
    const at = (i: number, j: number) => on[j * GRID + i];
    // The window's corner touches only the marked cell; the middle of that cell is on it; the edge it shares with the
    // next cell touches one marked of two; the corner it shares with three others, one of four.
    expect([at(0, 0), at(1, 1), at(2, 1), at(1, 2), at(2, 2), at(3, 1), at(1, 3)]).toEqual([1, 1, 1, 1, 0, 0, 0]);
    expect(on.reduce((n, v) => n + v, 0)).toBe(8);
    // The share it touches, which the page draws the edge from: one half on the edge, a quarter on the far corner.
    const share = touching("1:1");
    expect([share[1 * GRID + 1], share[1 * GRID + 2], share[2 * GRID + 2], share[1 * GRID + 3]]).toEqual([1, 0.5, 0.25, 0]);
    // A whole row of cells covers the two rows of samples through it and the edge row south of it.
    const row = footing(`2:1-${TRACED}`);
    for (let j = 0; j < GRID; j++) expect(row.slice(j * GRID, (j + 1) * GRID).every((v) => v === (j >= 2 && j <= 4 ? 1 : 0))).toBe(true);
    for (const bad of ["0:1", "33:1", "1:0", "1:33", "1:5-3", "1", "1:2:3", "1:a", "x:1", "1:1-2-3", ""]) expect(() => footing(bad)).toThrow();
  });
  /** Checks the cell opens on each traced landfill, and returns how many it opens at least half on. */
  const opensOnIt = (traced: (Site | Plain)[]) => {
    const whole = (2 * STORM.half + 1) ** 2;
    const middle = (GRID - 1) / 2;
    let half = 0;
    for (const s of traced) {
      const on = footing(s.foot!);
      // Counted another way than the page counts it: from running sums over the window.
      const sums = new Float64Array((GRID + 1) ** 2);
      for (let j = 0; j < GRID; j++)
        for (let i = 0; i < GRID; i++)
          sums[(j + 1) * (GRID + 1) + i + 1] = on[j * GRID + i]! + sums[j * (GRID + 1) + i + 1]! + sums[(j + 1) * (GRID + 1) + i]! - sums[j * (GRID + 1) + i]!;
      const cover = (east: number, north: number) => {
        const [top, left] = [middle - north - STORM.half, middle + east - STORM.half];
        const [bottom, right] = [top + 2 * STORM.half + 1, left + 2 * STORM.half + 1];
        return sums[bottom * (GRID + 1) + right]! - sums[top * (GRID + 1) + right]! - sums[bottom * (GRID + 1) + left]! + sums[top * (GRID + 1) + left]!;
      };
      const g = ground(place(s));
      const at = opens(g.z, engine.twin("terrain", { z: g.z }).below, s.foot);
      // Anywhere the cell may be moved to, the most of the footprint any spot covers.
      let most = 0;
      for (let north = -24; north <= 24; north++) for (let east = -24; east <= 24; east++) most = Math.max(most, cover(east, north));
      const got = cover(at.east, at.north);
      // At least half the cell on the landfill wherever some spot allows it, else as much of the landfill as any spot.
      if (most * 2 >= whole) expect(got * 2).toBeGreaterThanOrEqual(whole);
      else expect(got).toBe(most);
      if (got * 2 >= whole) half++;
    }
    return half;
  };
  test("is drawn for every landfill whose square shows it, and opens the cell on it", () => {
    const traced = fleet.sites.filter((s) => s.foot);
    expect(traced.length).toBe(809);
    expect(opensOnIt(traced)).toBeGreaterThan(traced.length * 0.9);
    // A landfill without a trace opens as before, on the busiest path near the middle.
    const plainOne = place(fleet.sites.find((s) => !s.foot && s.grid !== undefined)!);
    const g = ground(plainOne);
    const below = engine.twin("terrain", { z: g.z }).below;
    expect(opens(g.z, below, undefined)).toEqual(wettest(g.z, below));
    expect(wettest(g.z, below, 16, new Uint8Array(GRID * GRID))).toEqual(wettest(g.z, below));
  }, 90_000);
  test("is drawn too for the landfills drawn by their ground alone, and one the photograph does not show is marked", () => {
    const traced = fleet.plain.filter((p) => p.foot);
    expect(traced.length).toBe(1243);
    expect(opensOnIt(traced)).toBeGreaterThan(traced.length * 0.9);
    const unseen = fleet.plain.filter((p) => p.unseen);
    expect(unseen.length).toBe(1081);
    expect(unseen.some((p) => p.foot)).toBe(false);
    // Neither mark is set on a landfill that was never looked at: one without a photograph.
    expect(fleet.plain.filter((p) => (p.foot || p.unseen) && !place(p).aerial)).toEqual([]);
  }, 150_000);
});

describe("a traced landfill measured on its square", () => {
  const n = FINE;
  const square = (height: (x: number, y: number) => number) => Float64Array.from({ length: n * n }, (_, k) => height(k % n, Math.floor(k / n)));
  // Rows 10 to 20 of the 50 m cells, columns 8 to 22, with a notch: well inside the square.
  const foot = "10:8-22;11:8-22;12:8-22;13:8-22;14:8-15,19-22;15:8-22;16:8-22;17:8-22;18:8-22;19:8-22;20:8-22";
  test("stands nothing above flat or evenly sloping ground, and a block's whole volume where a block stands", () => {
    for (const z of [square(() => 120), square((x, y) => 300 + 0.04 * x - 0.025 * y)]) {
      const m = measure(z, foot)!;
      expect(m.above).toBeLessThan(5);
      expect(m.below).toBeLessThan(5);
      expect(m.edge).toBeUndefined();
    }
    // Ten metres more on every sample of the footprint: the ground around it stays at 120, so all of the block is above.
    const on = footing(foot, n);
    const block = measure(square((x, y) => (on[y * n + x] ? 130 : 120)), foot)!;
    expect(block.area).toBe(Math.round(on.reduce((a, b) => a + b, 0) * (1600 / (n - 1)) ** 2));
    expect(Math.abs(block.above - 10 * block.area)).toBeLessThan(block.area * 1e-4);
    expect(block.below).toBe(0);
    expect(block.top).toBe(10);
    // A pit ten metres deep is all below.
    const pit = measure(square((x, y) => (on[y * n + x] ? 110 : 120)), foot)!;
    expect(pit.above).toBe(0);
    expect(Math.abs(pit.below - 10 * pit.area)).toBeLessThan(pit.area * 1e-4);
  });
  test("knows a footprint that runs to the square's edge, and has nothing to say of one that is the whole square", () => {
    expect(measure(square(() => 50), "1:5-9;2:5-9")!.edge).toBe(true);
    const all = Array.from({ length: TRACED }, (_, r) => `${r + 1}:1-${TRACED}`).join(";");
    expect(measure(square(() => 50), all)).toBeUndefined();
  });
  const seen = JSON.parse(readFileSync(join(import.meta.dir, "footprints.json"), "utf8")) as Record<string, { seen: string }>;
  test("gives the reference answers at real landfills, and the extract carries what each landfill's ground gives", () => {
    const reference: { id: string; area: number; above: number; below: number; top: number; edge: boolean }[] = JSON.parse(
      readFileSync(join(import.meta.dir, "measured.reference.json"), "utf8"),
    );
    expect(reference.length).toBe(14);
    const of = (id: string): Site | Plain => fleet.sites.find((s) => s.id === id) ?? plainById(id);
    for (const r of reference) {
      const t = of(r.id);
      const m = t.measured!;
      expect(m.area).toBe(r.area);
      for (const k of ["above", "below"] as const) expect(Math.abs(m[k] - r[k])).toBeLessThan(Math.max(50, r[k] * 1e-3));
      expect(Math.abs(m.top - r.top)).toBeLessThanOrEqual(0.15);
      expect(m.edge ?? false).toBe(r.edge || seen[r.id]!.seen === "edge");
      // Where the ground is at hand, what the extract wrote is what it gives.
      const file = join(import.meta.dir, "../aerial", `${r.id}.ground`);
      if (existsSync(file)) {
        const again = measure(restore(unpack(new Uint8Array(readFileSync(file))), FINE).map((v) => v / 10), t.foot!)!;
        const { lidar: _lidar, edge: _edge, ...shape } = m;
        const { edge: _at, ...measured } = again;
        expect(measured).toEqual(shape);
      }
    }
    // Partly off its square wherever its footprint runs to the edge or the look at its photograph saw it run past.
    expect([...fleet.sites, ...fleet.plain].filter((t) => t.measured && seen[t.id]!.seen === "edge" && !t.measured.edge).map((t) => t.id)).toEqual([]);
    // Every traced landfill is measured, most on a lidar survey with a date, and no other landfill is.
    const traced = [...fleet.sites, ...fleet.plain].filter((t) => t.foot);
    expect(traced.filter((t) => !t.measured).map((t) => t.id)).toEqual([]);
    expect(traced.filter((t) => t.measured!.lidar).length).toBeGreaterThan(traced.length * 0.9);
    expect([...fleet.sites, ...fleet.plain].filter((t) => t.measured && !t.foot).map((t) => t.id)).toEqual([]);
  }, 120_000);
});

describe("a traced landfill between two surveys of its square", () => {
  const n = FINE;
  const square = (height: (x: number, y: number) => number) => Float64Array.from({ length: n * n }, (_, k) => height(k % n, Math.floor(k / n)));
  const foot = "10:8-22;11:8-22;12:8-22;13:8-22;14:8-15,19-22;15:8-22;16:8-22;17:8-22;18:8-22;19:8-22;20:8-22";
  const on = footing(foot, n);
  const area = on.reduce((a, b) => a + b, 0) * (1600 / (n - 1)) ** 2;
  const earlier = square((x, y) => 200 + 0.03 * x - 0.02 * y + Math.sin(x / 9) * Math.cos(y / 13));
  // The later survey stands 6 cm higher and tilts 4 cm across the square: nothing moved, the surveys differ.
  const skew = (x: number, y: number) => 0.06 + 0.04 * (x / (n - 1) - 0.5) - 0.03 * (y / (n - 1) - 0.5);
  test("measures from the footprint: a step of 1 along a row, √2 across", () => {
    const d = apart(on, n);
    for (let k = 0; k < n * n; k++) if (on[k]) expect(d[k]).toBe(0);
    // The sample just west of the footprint's first column, and one diagonally off its north-west corner.
    const west = footing("10:8", n).findIndex(Boolean) - 1;
    expect(d[west]).toBe(1);
    expect(d[west - n]).toBeCloseTo(Math.SQRT2, 6);
    expect(RING).toEqual([8, 32]);
  });
  test("finds no change where the surveys differ by an offset and a tilt, and the whole of ten metres placed", () => {
    const same = gain(earlier, earlier.map((z, k) => z + skew(k % n, Math.floor(k / n))), foot)!;
    expect(Math.abs(same.gained)).toBeLessThan(5);
    expect(same.rms).toBe(0);
    // The plane under the footprint, in millimetres: the footprint lies a little north-west of the middle.
    expect(same.bias).toBeGreaterThan(40);
    expect(same.bias).toBeLessThan(80);
    const placed = gain(earlier, earlier.map((z, k) => z + skew(k % n, Math.floor(k / n)) + (on[k] ? 10 : 0)), foot)!;
    // To the cubic metre it is rounded to.
    expect(Math.abs(placed.gained - 10 * area)).toBeLessThan(1);
    expect(placed.fall).toBe(0);
    // A pile moved and a pond filled in the ground around it change nothing.
    const piles = gain(earlier, earlier.map((z, k) => z + skew(k % n, Math.floor(k / n)) + (!on[k] && k % 11 === 0 ? 3 : 0)), foot)!;
    expect(Math.abs(piles.gained)).toBeLessThan(5);
    expect(piles.ring).toBeLessThan(same.ring);
  });
  test("levels the later survey as gain does, and keeps its change through decimetres", () => {
    // Ten metres placed on a survey that stands higher and tilts, a fiftieth of the footprint missing from it.
    const later = earlier.map((z, k) => z + skew(k % n, Math.floor(k / n)) + (on[k] ? 10 : 0) + (on[k] && k % 50 === 0 ? NaN : 0));
    const g = gain(earlier, later, foot)!;
    const { plane } = levelling(earlier, later, foot)!;
    // Under the footprint the plane is the skew, to the millimetre.
    for (let k = 0; k < n * n; k += 997) expect(Math.abs(plane(k) - skew(k % n, Math.floor(k / n)))).toBeLessThan(0.001);
    // Kept as flights.ts keeps them: levelled, in decimetres over the samples both have, a sample one lacks taking the other's.
    const flat = later.map((v, k) => v - plane(k));
    const kept = onFootprint(...keptAs(earlier, flat));
    // The missing fiftieth adds nothing, and the totals are kept: to 5 m³.
    expect(kept.within).toBe(5);
    expect(Math.abs(kept.gained - g.gained)).toBeLessThanOrEqual(kept.within);
    expect(Math.abs(g.gained - 10 * area * 0.98)).toBeLessThan(0.01 * area);
    // Unlevelled, the skew is in it: 6 cm and more over all the footprint.
    const dm = (z: ArrayLike<number>, o: ArrayLike<number>) => Array.from(z, (v, k) => Math.round((Number.isFinite(v) ? v : o[k]!) * 10));
    const raw = onFootprint(dm(earlier, later), dm(later, earlier), foot);
    expect(raw.gained - g.gained).toBeGreaterThan(0.04 * area);
  });
  // The two surveys as flights.ts keeps them, with the footprint onFootprint takes.
  const keptAs = (a: ArrayLike<number>, flat: ArrayLike<number>): [number[], number[], string] => {
    const both = (k: number) => !!on[k] && Number.isFinite(a[k]!) && Number.isFinite(flat[k]!);
    const [early, late] = [decimetres(a, both), decimetres(flat, both)];
    const fill = (z: number[], o: number[]) => z.map((v, k) => (Number.isFinite(v) ? v : o[k]!));
    return [fill(early, late), fill(late, early), foot];
  };
  test("keeps the change where the earlier survey flattened a pond on the footprint to one height", () => {
    // 1,000 of the footprint's samples under water flattened at 201.0437 m, filled in ten metres deep by the later survey.
    const pond = new Set([...Array(n * n).keys()].filter((k) => on[k]).slice(0, 1000));
    const wet = earlier.map((z, k) => (pond.has(k) ? 201.0437 : z));
    const later = earlier.map((z, k) => z + skew(k % n, Math.floor(k / n)) + (on[k] ? 10 : 0));
    const g = gain(wet, later, foot)!;
    const { plane } = levelling(wet, later, foot)!;
    const flat = later.map((v, k) => v - plane(k));
    // Each sample to its nearest decimetre alone, the pond's 4.4 cm go the same way 1,000 times: 1,700 m³.
    const alone = onFootprint(
      wet.map((v) => Math.round(v * 10)),
      flat.map((v) => Math.round(v * 10)),
      foot,
    );
    expect(Math.abs(alone.gained - g.gained)).toBeGreaterThan(1500);
    // Kept in decimetres with the totals held, the file's change is grew's to 5 m³.
    const kept = onFootprint(...keptAs(wet, flat));
    expect(Math.abs(kept.gained - g.gained)).toBeLessThanOrEqual(5);
  });
  test("keeps a total in decimetres within half of one by sending the fewest samples nearest a half the other way", () => {
    // 100 samples at 1.04 m, and two that are not counted: one without a height, one at 2.06 m.
    const z = [...Array(100).fill(1.04), NaN, 2.06];
    const got = decimetres(z, (k) => k < 100);
    // 104 m in all: 40 go up to 1.1 m and 60 stay at 1.0 m, scattered rather than the first forty.
    expect(got.slice(0, 100).reduce((a, b) => a + b, 0)).toBe(1040);
    expect(got.slice(0, 100).filter((v) => v === 11).length).toBe(40);
    expect(got.slice(0, 40).filter((v) => v === 11).length).toBeLessThan(40);
    for (let k = 0; k < 100; k++) expect(Math.abs(got[k]! - z[k]! * 10)).toBeLessThan(1);
    expect(got[100]).toBeNaN();
    expect(got[101]).toBe(21);
    // Only the samples nearest a half turn: 1.04 m stays at 1.0 m while 1.0499 m is there to go up instead.
    const mixed = decimetres([1.04, 1.04, 1.0499, 1.0499, 1.0499], () => true);
    expect(mixed.slice(0, 2)).toEqual([10, 10]);
    expect(mixed.slice(2).sort()).toEqual([10, 11, 11]);
    // Nothing to do where each to its nearest already holds the total.
    expect(decimetres([1.02, 1.08, 1.03], () => true)).toEqual([10, 11, 10]);
  });
  test("says nothing where a survey misses part of the footprint or the ground around it is too small", () => {
    const later = earlier.map((z, k) => z + skew(k % n, Math.floor(k / n)));
    expect(gain(earlier, later.map((z, k) => (on[k] && k % 20 === 0 ? NaN : z)), foot)).toBeUndefined();
    expect(gain(earlier, later.map((z, k) => (on[k] && k % 80 === 0 ? NaN : z)), foot)).toBeDefined();
    const all = Array.from({ length: TRACED }, (_, r) => `${r + 1}:1-${TRACED}`).join(";");
    expect(gain(earlier, later, all)).toBeUndefined();
  });
  test("lays one surface from the newest survey down, each older one shifted onto what is there", () => {
    const newest = earlier.map((z, k) => (k % n < n / 2 ? z + 5 : NaN));
    // The older survey stands 30 cm lower than the newest where both have a height.
    const older = earlier.map((z, k) => z + 5 - 0.3);
    const under = earlier.map((z) => z + 1);
    const { z, share, which } = layered([newest, older], under);
    for (let k = 0; k < n * n; k++) {
      const east = k % n >= n / 2;
      expect(which[k]).toBe(east ? 1 : 0);
      expect(z[k]).toBeCloseTo(east ? older[k]! + 0.3 : newest[k]!, 9);
    }
    expect(share[0]! + share[1]!).toBeCloseTo(1, 12);
    expect(share[2]).toBe(0);
    // Where no survey has a height, what was there before fills it, shifted too.
    const hole = layered([newest], under);
    for (let k = 0; k < n * n; k++) if (k % n >= n / 2) expect(hole.z[k]).toBeCloseTo(under[k]! + 4, 9);
  });
  test("lays one survey over a landfill, levelled on the ground further out", () => {
    const n = 64;
    const xy = (k: number) => [k % n, Math.floor(k / n)] as const;
    const pile = (k: number) => { const [i, j] = xy(k); return i >= 24 && i < 40 && j >= 24 && j < 40; };
    // The rest of the square: a slope, with the landfill 12 m up on its newer survey.
    const z = Float64Array.from({ length: n * n }, (_, k) => 50 + 0.02 * xy(k)[0] + (pile(k) ? 12 : 0));
    const which = new Uint8Array(n * n);
    // The older survey: 0.3 m low everywhere, the landfill only 7 m up then, and no height in one corner of it.
    const older = Float64Array.from({ length: n * n }, (_, k) => { const [i, j] = xy(k); return i === 24 && j === 24 ? NaN : 49.7 + 0.02 * i + (pile(k) ? 7 : 0); });
    const inside = Uint8Array.from({ length: n * n }, (_, k) => { const [i, j] = xy(k); return +(i >= 20 && i < 44 && j >= 20 && j < 44); });
    const level = Uint8Array.from(inside, (v) => 1 - v);
    expect(overlay(z, which, older, 1, inside, level)).toBeCloseTo(0.3, 9);
    for (let k = 0; k < n * n; k++) {
      const [i, j] = xy(k);
      if (i === 24 && j === 24) expect([z[k], which[k]]).toEqual([62 + 0.02 * 24, 0]);
      else if (inside[k]) {
        expect(z[k]).toBeCloseTo(50 + 0.02 * i + (pile(k) ? 7 : 0), 9);
        expect(which[k]).toBe(1);
      } else expect([z[k], which[k]]).toEqual([50 + 0.02 * i, 0]);
    }
    // With too little ground to level on, it is laid as it is.
    const few = Uint8Array.from({ length: n * n }, (_, k) => +(k < 400));
    expect(overlay(Float64Array.from(z), new Uint8Array(n * n), older, 1, inside, few)).toBe(0);
  });
  test("tells a day as a year and the share of it gone, and spreads a ledger's tonnes evenly through each year", () => {
    expect(when("2019-07-02")).toBeCloseTo(2019 + 182 / 365, 12);
    expect(when("2020-07-02")).toBeCloseTo(2020 + 183 / 366, 12);
    expect(when("2019-01-01")).toBe(2019);
    for (const partial of ["2019", "201907", "2019-07"]) expect(when(partial)).toBeUndefined();
    expect(filedBetween(2010, [100, 200, 300], 2010.5, 2012.25)).toBe(50 + 200 + 75);
    // Nothing is filed outside the ledger's years.
    expect(filedBetween(2010, [100, 200, 300], 2009, 2014)).toBe(600);
    expect(filedBetween(2010, [100, 200, 300], 2013, 2014)).toBe(0);
  });
  test("takes the surveys flown furthest apart, and for a ledger the furthest within its filings, with the tonnes filed between", () => {
    const flights: Record<string, [string, string]> = {
      a: ["2008", "2008"],
      b: ["2012-03-01", "2012-04-15"],
      c: ["2019-06-01", "2019-06-20"],
      d: ["2021-11-01", "2022-01-10"],
    };
    const flown = (name: string) => flights[name]!;
    const pair = (from: string, to: string, gained: number) => ({ from, to, gained, rise: gained, fall: 0, bias: 0, rms: 0, ring: 600 });
    const pairs = [pair("a", "b", 1), pair("a", "c", 2), pair("a", "d", 3), pair("b", "c", 4), pair("b", "d", 5), pair("c", "d", 6)];
    expect(grewFrom([], flown)).toBeUndefined();
    expect(grewFrom(pairs, flown)).toEqual({ ...pair("a", "d", 3), flown: [flights.a!, flights.d!] });
    // Two pairs as far apart, in either order: the later.
    const ties = { a: ["2010-05-01", "2010-05-02"], b: ["2011-05-01", "2011-05-02"], c: ["2015-05-01", "2015-05-02"], d: ["2016-05-01", "2016-05-02"] } as Record<string, [string, string]>;
    expect(grewFrom([pair("b", "d", 1), pair("a", "c", 2)], (n) => ties[n]!)!.from).toBe("b");
    expect(grewFrom([pair("a", "c", 2), pair("b", "d", 1)], (n) => ties[n]!)!.from).toBe("b");
    // Filed 2010 to 2021: the survey dated by its year alone and the one flown into 2022 are left out.
    const ledger = { start: 2010, tons: Array.from({ length: 12 }, () => 1000) };
    expect(grewFrom(pairs, flown, ledger)).toEqual({ ...pair("b", "c", 4), flown: [flights.b!, flights.c!], tonnes: [7127, 7302] });
    // With no pair inside its filings, the furthest of all, and no tonnes.
    expect(grewFrom(pairs, flown, { start: 2015, tons: [1000, 1000] })).toEqual({ ...pair("a", "d", 3), flown: [flights.a!, flights.d!] });
    // A survey the catalog gives no days for (as "metadata; OID=139457" over 1007754) is in no pair taken, though it
    // would seem flown in the year 0; alone it gives nothing.
    const blank = (n: string) => (n === "x" ? (["", ""] as [string, string]) : flights[n]!);
    expect(grewFrom([pair("x", "d", 9), pair("b", "c", 4)], blank)).toEqual({ ...pair("b", "c", 4), flown: [flights.b!, flights.c!] });
    expect(grewFrom([pair("x", "d", 9)], blank)).toBeUndefined();
    expect(grewFrom([pair("x", "d", 9)], blank, ledger)).toBeUndefined();
  });
  test("knows the footprint a survey was computed on", () => {
    const rows = "10:8-22;11:8-22;12:8-15,19-22";
    expect(traceHash(rows)).toMatch(/^[0-9a-f]{14}$/);
    expect(traceHash(rows)).toBe(traceHash(rows.slice()));
    expect(traceHash(rows)).not.toBe(traceHash(rows.replace("8-15", "8-16")));
    expect(traceHash(rows)).not.toBe(traceHash(rows + ";13:9"));
  });
  test("gives the reference answers at real landfills, and the extract carries one of the pairs recorded", () => {
    type Pair = { from: string; to: string } & Gain;
    const reference: ({ id: string } & Pair)[] = JSON.parse(readFileSync(join(import.meta.dir, "surveyed.reference.json"), "utf8"));
    type Listed = { survey: string; flown: [string, string] };
    const surveyed = JSON.parse(readFileSync(join(import.meta.dir, "surveyed.json"), "utf8")) as Record<string, { pairs: Pair[]; traced?: string; surveys: Listed[] }>;
    const rows = JSON.parse(readFileSync(join(import.meta.dir, "footprints.json"), "utf8")) as Record<string, { rows: string }>;
    expect(new Set(reference.map((r) => r.id)).size).toBe(6);
    for (const r of reference) {
      const p = surveyed[r.id]!.pairs.find((q) => q.from === r.from && q.to === r.to)!;
      // The same heights summed in another order, in another language.
      for (const k of ["gained", "rise", "fall"] as const) expect(Math.abs(p[k] - r[k])).toBeLessThanOrEqual(2);
      for (const k of ["bias", "rms"] as const) expect(Math.abs(p[k] - r[k])).toBeLessThanOrEqual(1);
      expect(p.ring).toBe(r.ring);
    }
    const traced = [...fleet.sites, ...fleet.plain].filter((t) => t.measured);
    for (const t of traced) {
      const pairs = surveyed[t.id]!.pairs;
      // Surveyed on the footprint the landfill is measured on.
      expect([t.id, surveyed[t.id]!.traced]).toEqual([t.id, traceHash(rows[t.id]!.rows)]);
      // A pair counts only where the catalog gives both surveys' days (grewFrom).
      const days = (name: string) => surveyed[t.id]!.surveys.find((v) => v.survey === name)?.flown ?? ["", ""];
      const dated = pairs.filter((p) => [...days(p.from), ...days(p.to)].every((d) => /^\d{4}/.test(d)));
      expect([t.id, !!t.grew]).toEqual([t.id, dated.length > 0]);
      if (!t.grew) continue;
      const { flown, tonnes, ...pair } = t.grew;
      expect(pairs).toContainEqual(pair);
      expect(flown[0][1] < flown[1][0]).toBe(true);
      expect(Math.abs(pair.gained - (pair.rise - pair.fall))).toBeLessThanOrEqual(1);
      if (tonnes) {
        expect("tons" in t).toBe(true);
        expect(tonnes[0]).toBeLessThanOrEqual(tonnes[1]);
      }
    }
    expect([...fleet.sites, ...fleet.plain].filter((t) => t.grew && !t.measured).map((t) => t.id)).toEqual([]);
  });
});

describe("the Lidar twin at a landfill flown twice", () => {
  test("measures a 6.25 m square on 10 m cells, between its samples", () => {
    expect(MEASURED).toBe(161);
    expect((MEASURED - 1) * 10).toBe(ACROSS);
    // A slope of a decimetre for each sample eastward: 1.6 samples to a cell, so 16 cm a cell.
    const slope = Array.from({ length: FINE * FINE }, (_, k) => 1000 + (k % FINE));
    const cells = onCells(slope, 1000);
    for (const j of [0, 80, 160]) for (const i of [0, 1, 80, 159, 160]) expect(cells[j * MEASURED + i]).toBe(Math.round(i * 1.6 * 100));
    // The first cell east of the middle stands 1.6 samples in: 0.4 of sample 1 and 0.6 of sample 2, by row and by column.
    const east = Array.from({ length: FINE * FINE }, (_, k) => (k % FINE >= 2 ? 20 : 10));
    expect([onCells(east, 10)[0], onCells(east, 10)[1], onCells(east, 10)[2]]).toEqual([0, 600, 1000]);
    const south = Array.from({ length: FINE * FINE }, (_, k) => (Math.floor(k / FINE) >= 2 ? 20 : 10));
    expect([onCells(south, 10)[0], onCells(south, 10)[MEASURED], onCells(south, 10)[2 * MEASURED]]).toEqual([0, 600, 1000]);
  });
  test("boxes the landfill in its footprint and 50 m round it", () => {
    const foot = Array.from({ length: 11 }, (_, r) => `${r + 10}:8-22`).join(";");
    const on = footing(foot, FINE);
    const [x0, y0, x1, y1] = around(foot).split(",").map((v) => Number(v) * (FINE - 1));
    // Every sample of the footprint is in it, 8 samples (50 m) in from its edge or more, and the edge is that close to one.
    const inside: number[][] = [];
    on.forEach((v, k) => v && inside.push([k % FINE, Math.floor(k / FINE)]));
    for (const [i, j] of inside) expect(i! - x0! >= 7.5 && x1! - i! >= 7.5 && j! - y0! >= 7.5 && y1! - j! >= 7.5).toBe(true);
    expect(Math.min(...inside.map(([i]) => i! - x0!))).toBeLessThan(8.5);
    expect(Math.min(...inside.map(([i]) => x1! - i!))).toBeLessThan(8.5);
    expect(Math.min(...inside.map(([, j]) => j! - y0!))).toBeLessThan(8.5);
    expect(Math.min(...inside.map(([, j]) => y1! - j!))).toBeLessThan(8.5);
    // Never past the square.
    expect(around("1:1-32;32:1-32")).toBe("0,0,1,1");
  });
  test("reads both surveys from one file, earlier first", () => {
    const a = Array.from({ length: FINE * FINE }, (_, k) => 1200 + (k % 7));
    const b = a.map((v, k) => v + (k % 13 === 0 ? 40 : 0));
    const [x, y] = surveysIn(pack([...predict(a, FINE), ...predict(b, FINE)]));
    expect(x).toEqual(a);
    expect(y).toEqual(b);
    expect(() => surveysIn(pack(predict(a, FINE)))).toThrow();
  });
  test("names the surveys and their years in its line", () => {
    expect(flewIn(["2021-11-02", "2022-04-20"])).toBe("2021–22");
    expect(flewIn(["2008", "2008"])).toBe("2008");
    // Across a century, the whole year.
    expect(flewIn(["1999-03-01", "2008-04-02"])).toBe("1999–2008");
    expect(credited("Cedar Hills", "WA", [["2016-03-01", "2016-04-02"], ["2021-01-03", "2021-02-01"]], "every 6.25 m")).toBe(
      "Two USGS 3DEP lidar surveys of Cedar Hills, WA, every 6.25 m: 2016 and 2021.",
    );
  });
  test("opens on the study of Juniper Ridge, which the filings number as STUDIED", () => {
    const j = byId(STUDIED);
    expect(j.name.toLowerCase()).toContain("juniper ridge");
    const [dx, dy] = [(j.at[0] - SURVEYED[0]) * 111_320 * Math.cos((SURVEYED[1] * Math.PI) / 180), (j.at[1] - SURVEYED[1]) * 110_574];
    expect(Math.hypot(dx, dy)).toBeLessThan(1000);
    expect(flown.name.toLowerCase()).toContain("juniper ridge");
  });
  test("lists each landfill it has both surveys of, and Juniper Ridge", () => {
    const listed = atlas().sites.filter((r) => r[9] & FLOWN).map((r) => r[0]).sort();
    const flying = [...fleet.sites, ...fleet.plain].filter((t) => flies(t.id)).map((t) => t.id);
    expect(listed).toEqual([...new Set([...flying, STUDIED])].sort());
    // Only a landfill with a pair the extract recorded has its two surveys drawn.
    expect([...fleet.sites, ...fleet.plain].filter((t) => flies(t.id) && !t.grew).map((t) => t.id)).toEqual([]);
    for (const t of [...fleet.sites, ...fleet.plain].filter((t) => flies(t.id)).slice(0, 5)) expect(place(t).flights).toBe(true);
  });
  test("draws the two surveys the extract measured the landfill's gain between", () => {
    const flying = [...fleet.sites, ...fleet.plain].filter((t) => flies(t.id));
    const recorded = existsSync(join(import.meta.dir, "flights.json")) ? JSON.parse(readFileSync(join(import.meta.dir, "flights.json"), "utf8")) : {};
    for (const t of flying) {
      const raw = new Uint8Array(readFileSync(join(aerial, `${t.id}.flights`)));
      expect([t.id, Bun.SHA256.hash(raw, "hex")]).toEqual([t.id, recorded[t.id]?.sha256]);
      expect([t.id, recorded[t.id].from, recorded[t.id].to]).toEqual([t.id, t.grew!.from, t.grew!.to]);
      // Drawn on the square and footprint the landfill has now.
      expect([t.id, recorded[t.id].at, recorded[t.id].traced]).toEqual([t.id, [...t.at], traceHash(t.foot!)]);
      // Levelled as `gain` levels it and kept in decimetres with its totals held: the footprint's change in the file is grew's to 5 m³.
      const kept = onFootprint(...surveysIn(raw), t.foot!);
      expect([t.id, Math.abs(kept.gained - t.grew!.gained) <= kept.within]).toEqual([t.id, true]);
    }
  }, 300_000);
});

test("the extract unpacks to what went into it", () => {
  const { z } = ground(place(byId(START)));
  expect(z.length).toBe(GRID * GRID);
  expect(restore(unpack(pack(predict(z, GRID))), GRID)).toEqual(z);
  expect(unpack(pack([0, -1, 1, 300, -70_000, 2 ** 33]))).toEqual([0, -1, 1, 300, -70_000, 2 ** 33]);
  expect(atlas().sites.length).toBe(counts.sites + counts.plain);
});
test("only federal sources are in the extract", () => {
  // State registers, FOIA releases and licensed data stay out of what the site publishes.
  const text = JSON.stringify(fleet) + JSON.stringify({ ...flown, mm: [] });
  // Whole words, so that a landfill's own name (Swisco Road Disposal, in Sulphur, Louisiana) is not taken for CalRecycle's SWIS.
  const state = /\b(massdep|swis|tceq|georgia epd|foia)\b|licen[sc]ed/i;
  for (const named of ["CalRecycle SWIS", "MassDEP", "TCEQ permit", "Georgia EPD", "a FOIA release", "licensed data", "SWIS:19-AA-0001"]) expect(named).toMatch(state);
  expect(text).not.toMatch(state);
});

describe("the 3DEP catalog's rasters", () => {
  test("a lidar survey's 1 m DEM is one under either title the catalog gives it", async () => {
    const { kindOf } = await import("./surveyed");
    // Real titles (December 2026). The catalog calls about a third of its 1 m DEMs "one meter"; read as "1 Meter" alone,
    // their surveys were missed and the squares under them drawn on older ground.
    expect(kindOf("USGS 1 Meter 16 x39y418 KY_2020Western_C22")).toBe("1 m");
    expect(kindOf("USGS one meter x48y376 CA SoCal Wildfires B1 2018")).toBe("1 m");
    expect(kindOf("USGS NED ned19_n43x00_w070x75_nh_lftne_lot5_2010 1/9 arc-second 2012 15 x 15 minute IMG")).toBe("1/9″");
    expect(kindOf("USGS 1/3 Arc Second n34w118 20260915")).toBe("1/3″");
    expect(kindOf("USGS 1 Arc Second n34w118 20260915")).toBe("1″");
  });
});
