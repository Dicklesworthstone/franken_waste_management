import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { Engine } from "./engine";
import { morning, stopView, type Day } from "./paid-stop";
import { run } from "./wasi";

const wasm = new WebAssembly.Module(readFileSync(join(import.meta.dir, "../engine/engine.wasm")));
const engine = new Engine(wasm);
const check = (changes: Partial<Day>) => {
  const day = { ...morning, ...changes };
  const env = engine.paidStop(day);
  return { env, r: env.result!, view: stopView(day, env) };
};

test("the last 0.001 st changes the paid-stop decision, with a separate volume limit", () => {
  for (const [changes, minutes, amount, selected, display] of [
    [{}, 5, "119/6", 1, "Gain $19.83"],
    [{ transfer_usd_st: 99 }, 5, "119/6", 1, "Gain $19.83"],
    [{ detour: 15 }, 20, "-23/3", 0, "loses $7.67"],
    [{ mandatory: 8851 }, 50, "-188/3", 0, "loses $62.67"],
    [{ body_milli_cy: 29999 }, 50, "-188/3", 0, "loses $62.67"],
    [{ crew_usd_hour: 348 }, 5, "0", 0, "Break-even"],
    [{ gate_opens: 530 }, 0, "29", 1, "Gain $29.00"],
  ] as const) {
    const { env, r, view } = check(changes);
    expect(env.exit).toBe(0);
    expect(Object.values(env.no_claim).some(Boolean)).toBe(false);
    expect(r).toMatchObject({ selected, delta_minutes: minutes, delta_usd: amount });
    expect(view.headline).toContain(display);
    expect(view.all.match(/Chosen/g)).toHaveLength(1);
    expect(view.detail).toContain(`${minutes} extra paid minutes`);
  }
  expect(check({}).view.detail).toContain("1 unload · 18.000 yd³");
  expect(check({ mandatory: 8851 }).view.detail).toContain("2 unloads · 18.002 yd³");
  expect(check({ mandatory: 8851 }).view.detail).toContain("2 lb over");
  expect(check({ gate_opens: 530 }).view.timeline).toContain("5 min waiting");
  expect(check({ body_milli_cy: 29999 }).view.detail).toContain("8.9997 st");
});

test("a missed window keeps the feasible baseline and withholds the lift price", () => {
  const heavy = { mandatory: 8851 };
  const { view, r, env } = check({ ...heavy, gate_closes: 579 });
  expect([env.exit, r.selected, r.best_insertion, r.delta_usd]).toEqual([7, 0, undefined, undefined]);
  expect(view.headline).toContain("No order fits");
  expect(view.detail).toContain("FWASTE-REF-815");
  expect(view.detail).toContain("reschedule the lift");
  expect(view.timeline).toContain("after closing at 09:40");
  expect(view.timeline).toContain("Unload (blocked)");
  expect(view.timeline).not.toContain("(blocked) → Yard");
  expect(() => stopView(r.day, { ...env, result: { ...r, selected: 2 } })).toThrow();
  expect(() => stopView(r.day, { ...env, result: { ...r, delta_minutes: 0 } })).toThrow();
  expect(view.headline + view.detail).not.toContain("$");
  expect(check({ ...heavy, crew_back: 599 }).env.exit).toBe(3);
  const refused = check({ legal: 8849 });
  expect(refused.env.exit).toBe(7);
  expect(refused.view.headline).toContain("Reschedule");
  expect(refused.view.all).not.toContain("Chosen");
  const attempt = { ...heavy, fee_usd: 120, detour: 15, gate_closes: 595, crew_back: 615 };
  expect(check({ ...attempt, gate_opens: 529 }).r.selected).toBe(0);
  expect(check({ ...attempt, gate_opens: 530 }).r).toMatchObject({ best_insertion: 4, selected: 4, delta_usd: "1" });
  expect(check({ ...attempt, gate_opens: 531 }).env.exit).toBe(7);
});

test("incomplete days and stale or conflicting answers cannot display a gain", () => {
  const input = JSON.stringify(morning);
  for (const raw of ["{}", input.replace("8850", "8850.5"), input.replace("8850", "0"),
    input.replace("{", '{"extra":1,'), input.replace("{", '{"gate_closes":579,')]) {
    const bad = run(wasm, ["paid-stop"], raw);
    expect(bad.code).toBe(2);
    expect(JSON.parse(bad.out).result).toBeNull();
  }
  const received = engine.paidStop(morning);
  expect(() => stopView({ ...morning, mandatory: 8851 }, received)).toThrow();
  expect(() => stopView(morning, { ...received, verb: "quote.special" })).toThrow();
  expect(() => stopView(morning, { ...received, exit: 7 })).toThrow();
  expect(() => stopView(morning, { ...received, no_claim: { execution_authorized: true } })).toThrow();
  for (const mutation of [{ selected: 0 }, { delta_usd: "38" }, { delta_usd: "119/6/2" },
    { best_insertion: 4 }, { delta_minutes: 6 }]) {
    expect(() => stopView(morning, { ...received, result: { ...received.result!, ...mutation } })).toThrow();
  }
  const wrongClock = structuredClone(received);
  wrongClock.result!.routes[1]!.legs[1]!.arrival += 1;
  expect(() => stopView(morning, wrongClock)).toThrow();
  const missingStop = structuredClone(received);
  missingStop.result!.routes[2]!.legs.pop();
  expect(() => stopView(morning, missingStop)).toThrow();
});
