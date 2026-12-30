/** What the page says must be what the engine answered, and what the copy around it claims. */
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { HOLES, LEVERS, truckCost } from "./art";
import { balance as weigh, LIFE, verdict } from "./balance";
import { chapterAlt } from "./cards";
import { cellBars, cellTiming, density, months, takeaway } from "./density";
import { Engine } from "./engine";
import { attempt, HONEST } from "./evidence";
import { counts, refusals, verbs } from "./facts";
import { CHAPTERS, skyline } from "./home";
import { E124, FIELDS, mid, pack, points, PRESETS, problems, profile, sweep, tone, unpack, type Key } from "./model";
import { APRIL_1, APRIL_2, balance, month } from "./month";
import { entries } from "./plan";
import { edges, PACK, PRICE, priceMap, sweepPack } from "./pricemap";
import { worth } from "./yard";

const root = resolve(import.meta.dir, "..");
const engine = new Engine(new WebAssembly.Module(readFileSync(join(root, "engine/engine.wasm"))));
const card = (o = E124) => engine.quote(profile(o)).result!;

test("the month is two tons out on April 1 and balances on April 2", () => {
  const { input, loads } = month(engine);
  expect(loads.length).toBe(200);
  const before = balance(engine, input, APRIL_1);
  expect([before.received, before.placed, before.gap, before.corrections]).toEqual([2013.75, 2015.75, -2, 0]);
  expect(before.days.filter((d) => d.gap).map((d) => d.day)).toEqual([14]);
  expect(before.flags.map((f) => f.day)).toEqual([5, 11, 16]);
  const after = balance(engine, input, APRIL_2);
  expect([after.received, after.placed, after.gap, after.corrections]).toEqual([2013.75, 2013.75, 0, 1]);
  expect(after.days.every((d) => d.gap === 0)).toBe(true);
  expect(after.flags).toEqual(before.flags);
});
test("the presets show all three answers", () => {
  expect(PRESETS.map((p) => tone(card(p.offer)))).toEqual(["maybe", "maybe", "yes", "no"]);
});
test("raising the price never turns an accept into anything else", () => {
  let seen = "no";
  const order = ["no", "maybe", "yes"];
  for (let price = 1; price <= 100; price += 4) {
    const t = tone(card({ ...E124, price: price.toFixed(2) }));
    expect(order.indexOf(t)).toBeGreaterThanOrEqual(order.indexOf(seen));
    seen = t;
  }
  expect(seen).toBe("yes");
});
test("the curve agrees with the card at both ends of the visitor's range", () => {
  const list = points(engine.quotes(sweep(E124)), E124);
  const c = card();
  const at = (years: number) => list.find((p) => Math.abs(p.t - years) < 1e-9)!;
  expect(at(8).worst).toBeCloseTo(Number(c.net_pv.worst.lo), 0);
  expect(at(20).best).toBeCloseTo(Number(c.net_pv.best.hi), 0);
});
test("a shared link brings back the same offer, and nonsense is ignored", () => {
  for (const { offer } of PRESETS) expect(unpack(pack(offer))).toEqual(offer);
  expect(unpack("#nothing-here")).toBeFalsy();
});
test("a bad field is named before anything reaches the engine", () => {
  expect(Object.keys(problems(E124))).toEqual([]);
  expect(Object.keys(problems({ ...E124, tons: "" }))).toContain("tons");
  expect(Object.keys(problems({ ...E124, aufLo: "-1" }))).toContain("aufLo");
  expect(Object.keys(problems({ ...E124, lifeLo: "30", lifeHi: "10" })).length).toBeGreaterThan(0);
});
test("every offer the form lets through gets an answer, at both ends of every field", () => {
  const other: Partial<Record<Key, Key>> = { aufLo: "aufHi", aufHi: "aufLo", lifeLo: "lifeHi", lifeHi: "lifeLo" };
  for (const [key, f] of Object.entries(FIELDS) as [Key, (typeof FIELDS)[Key]][])
    for (const v of [f.min, f.max]) {
      const o = { ...E124, [key]: String(v) };
      if (Object.keys(problems(o)).length) o[other[key]!] = String(v);
      expect(problems(o)).toEqual({});
      expect([key, v, engine.quote(profile(o)).exit]).toEqual([key, v, 0]);
    }
});
test("each cover-up gets the answer the copy describes", async () => {
  const states = [];
  for (const [net, done] of [[HONEST, 0], [14_500, 0], [14_500, 1], [14_500, 2], [14_500, 3]] as const) states.push((await attempt(engine, net, done)).state);
  expect(states).toEqual(["clean", "caught", "caught", "caught", "missed"]);
});
test("each weight on the slider yields the specific finding the page explains", async () => {
  for (let net = 10_500; net <= HONEST; net += 500) {
    for (const done of [0, 1, 2, 3]) {
      const { state, code } = await attempt(engine, net, done);
      expect(state).toBe(net === HONEST ? "clean" : done === 3 ? "missed" : "caught");
      expect(code).toBe(net === HONEST || done === 3 ? undefined : done === 2 ? "FWASTE-REF-531" : "FWASTE-REF-530");
    }
  }
}, 60_000);
test("the density and airspace examples are KA-WST-05 and KA-WST-43", () => {
  const list = density(0.65, 120, 90);
  expect(list.map((r) => r.life.toFixed(2))).toEqual(["11.25", "12.51", "13.00"]);
  expect(months(list)).toBe(21);
  expect([5, 40].map((t) => worth(32, 7, t).toFixed(2))).toEqual(["22.82", "2.14"]);
});
test("KA-WST-06 uses the constructed cell and unrounded annual volumes", () => {
  const list = density(0.65, 120, 90);
  expect(list.map((r) => r.auf.toFixed(4))).toEqual(["0.5623", "0.6256", "0.6500"]);
  const { rows, state } = cellTiming(list, 9);
  expect(state).toBe("indeterminate");
  expect(rows.map((r) => r.months.toFixed(2))).toEqual(["8.10", "9.01", "9.36"]);
  expect(rows.map((r) => r.slack)).toEqual([-261 / 289, 9 / 1039, 9 / 25]);
  // A 9.01-month project misses the net deadline even though both times
  // display as 9.01. The small gap must remain visible and signed.
  expect(cellBars(list, 9)).toContain("6.3 h spare");
  expect(cellBars(list, 9.01)).toContain("1.0 h short");
  expect(cellTiming(list, 8).state).toBe("covered");
  expect(cellTiming(list, 10).state).toBe("shortfall");
  const equal = density(0.5, 0, 0);
  expect(takeaway(equal)).toContain("all three readings agree");
  expect(cellTiming(equal, 7.2).state).toBe("boundary");
  expect(cellTiming(equal, 7.2).rows.map((r) => r.slack)).toEqual([0, 0, 0]);
  for (const lead of [0, NaN, 17, 9.00001]) expect(() => cellTiming(list, lead)).toThrow();
  for (const rho of [0, NaN, 0.9 + 0.01, 0.5623]) expect(() => density(rho, 120, 90)).toThrow();
});

test("every slider combination brackets its own last safe hundredth of a month", () => {
  let checked = 0;
  for (let r = 50; r <= 90; r++) {
    for (let soil = 0; soil <= 300; soil += 10) {
      for (let settled = 0; settled <= 200; settled += 10) {
        const list = density(r / 100, soil, settled);
        for (const [i, extra] of [soil, soil - settled, 0].entries()) {
          // Independently count in thousands of cubic yards, indexed by
          // hundredths of a month. BigInt division rounds down.
          const limit = 720000n * BigInt(r);
          const annual = 50000n + BigInt(extra * r);
          const before = Math.min(1599, Number(limit / annual));
          for (const tick of [before, before + 1]) {
            const { slack } = cellTiming(list, tick / 100).rows[i]!;
            const residual = limit - BigInt(tick) * annual;
            if (Math.sign(slack) !== Math.sign(Number(residual))) {
              throw new Error(`Wrong deadline for ${r}, ${soil}, ${settled}, basis ${i}, tick ${tick}`);
            }
            checked++;
          }
        }
      }
    }
  }
  expect(checked).toBe(41 * 31 * 21 * 3 * 2);
});

test("the atlas count on the page is still in the committed docs", () => {
  const read = (f: string) => readFileSync(join(root, "..", f), "utf8");
  expect(["README.md", "docs/us-waste-twin.md"].map(read).join("\n")).toContain("34,267");
});
const repo = (f: string) => readFileSync(join(root, "..", f), "utf8");
test("the counts are the registries' own", () => {
  const rows = (f: string, table: string) => repo(`registries/${f}`).split(`[[${table}]]`).length - 1;
  expect(counts.verbs).toBe(rows("verbs.toml", "verb"));
  expect(counts.gates).toBe(rows("gates.toml", "gate"));
  expect(counts.refusals).toBe(refusals.length);
  expect(verbs.filter((v) => v.built).every((v) => v.milestone === "M0")).toBe(true);
  expect(refusals.every((r) => r.condition && r.next && r.exit >= 2 && r.exit <= 9)).toBe(true);
});
test("the levers are the plan's table, in order of size", () => {
  const table = [...repo("COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md").matchAll(/^\| L\d\S* .*?\| ([\d.]+)M \[([\d.]+)–([\d.]+)M\]/gm)].map((m) => [m[2], m[1], m[3]].map(Number).join(" "));
  const drawn = LEVERS.map(([, lo, mid, hi]) => [lo, mid, hi].join(" "));
  // Renewable-gas credits need a gas plant, so the page leaves them out and says so.
  expect(drawn.toSorted()).toEqual(table.filter((r) => r !== "0.67 1.6 4").toSorted());
  const mids = LEVERS.map((l) => l[2]);
  expect(mids).toEqual(mids.toSorted((a, b) => b - a));
});
test("the worked answers on the cards are the registry's", () => {
  const known = repo("registries/ka.toml");
  for (const n of ["$161,280", "$381,280", "21,236,075", "$431,250", "$133,651", "$118,448", "6,517,029", "2,172,343", "7.0 V / 11.2 V / 12.5 W", "+$45k/+$295k", "−$130k/+$120k", "$32.50/cy", "$14.00/cy", "−$4.0M"]) expect(known).toContain(n);
  const { best } = truckCost();
  expect([best(true).at, Math.round(best(true).usd), best(false).at, Math.round(best(false).usd)]).toEqual([7, 133_651, 12, 118_448]);
  expect(HOLES.map((h) => h.cy)).toEqual([26_465, 126_880, 370_370, 1_250_000]);
});
test("the weighbridge tips where the calculator breaks even", () => {
  const at = (t: number) => {
    const p = profile(E124);
    const r = engine.quote({ ...p, life_years: { lo: String(t), hi: String(t) } }).result!;
    const earns = mid(r.offer_pv);
    return { earns, space: earns - mid(r.net_pv.worst) };
  };
  expect(verdict(at(8), 8)).toMatch(/loses.*\$6\.9M/);
  expect(verdict(at(20), 20)).toMatch(/\$6\.1M/);
  expect(at(13).space).toBeGreaterThan(at(13).earns);
  expect(at(14).space).toBeLessThan(at(14).earns);
  expect(weigh(720, at(LIFE.start))).toStartWith("<svg");
});
test("the price map's edges are the engine's thresholds", () => {
  const list = edges(engine.quotes(sweepPack(["8", "20"], "32")));
  const near = list.reduce((a, b) => (Math.abs(b.pack - 0.4) < Math.abs(a.pack - 0.4) ? b : a));
  const c = card({ ...E124, aufLo: String(near.pack), aufHi: String(near.pack) });
  expect(near.no).toBeCloseTo(Number(c.never_accept_at_or_below_per_st), 6);
  expect(near.yes).toBeCloseTo(Number(c.robust_accept_price_per_st), 6);
  // A denser load never needs a higher price.
  for (let i = 1; i < list.length; i++) expect(list[i]!.yes <= list[i - 1]!.yes === list[i]!.pack >= list[i - 1]!.pack).toBe(true);
  const { frame } = priceMap(list, 720, 440, { price: 45, pack: 0.4 });
  expect(frame.price(-50)).toBeLessThanOrEqual(PRICE[0]);
  expect(frame.pack(-50)).toBeGreaterThanOrEqual(PACK[1]);
});
test("every chapter has a number, an address and a card to share", () => {
  expect(CHAPTERS.map((c) => c.number)).toEqual(["01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11"]);
  for (const c of CHAPTERS) {
    expect(c.share).toBe(`/${c.id}/`);
    expect(chapterAlt(c.id)).toMatch(/^FrankenWaste: .{60,}\.$/);
    for (const wide of ["", "-wide"]) expect(readFileSync(join(root, `media/share/${c.id}${wide}.jpg`)).length).toBeGreaterThan(40_000);
  }
  expect(skyline().split("<a ").length - 1).toBe(entries.length);
});
