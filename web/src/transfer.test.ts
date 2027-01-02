import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { Engine, fileJSON } from "./engine";
import { station, transferInput, transferView, type Station } from "./transfer";
import { run } from "./wasi";

const wasm = new WebAssembly.Module(readFileSync(join(import.meta.dir, "../engine/engine.wasm")));
const engine = new Engine(wasm);
function price(changes: Partial<Station> = {}, width = 60) {
  const s = { ...station, ...changes };
  const result = engine.transfer(transferInput(s, width));
  return { result, view: transferView(s, width, result) };
}

test("the same hourly count can change the cheaper path and keep a bay open after nine", () => {
  const { view, result } = price();
  expect(view.headline).toContain("disagree");
  expect(view.body).toContain("$63.63/st");
  expect(view.body).toContain("Transfer by $1.71");
  expect(view.body).toContain("Direct by $1.02");
  expect(view.body).toContain("29.00 minutes after 09:00");
  expect(view.chart).toContain("0, 0, 20.");
  expect(result.answer.result?.cash_saving_usd).toBeNull();
  expect(result.answer.result?.action).toBeNull();
  const finer = price({}, 5);
  expect(finer.view.headline).toContain("Direct costs less");
  expect(finer.view.body).toContain("12.50 min in line");
  expect(finer.view.body).toContain("14.25 min in line");
  expect(price({ spread: 60 }).view.headline).toContain("Transfer costs less");
  expect(price({ spread: 60, trailer: 200 }).view.body).toContain("Direct by $0.71");
  expect(price({ direct: 70, spread: 60 }).view.body).toContain("Transfer by $6.50");
  expect(price({ bays: 2 }).view.headline).toContain("Transfer costs less");
  const full = price({ intake: 9 });
  expect(full.result.answer.exit).toBe(7);
  expect(full.view.body).toContain("FWASTE-REF-845");
  expect(full.view.body).not.toContain("$");
  expect(full.view.chart).toBe("");
});

test("every window reconciles with an independent first-free-bay replay in seconds", () => {
  for (const width of [5, 60]) for (const bays of [1, 2, 3]) for (let spread = 0; spread <= 60; spread++) {
    const { input, answer } = price({ spread, bays }, width).result;
    const q = input.queue;
    const day = answer.result!.scenario.day;
    const free: number[] = Array(bays).fill(0);
    let total = 0, maximum = 0;
    expect(q.arrival_minutes).toHaveLength(20);
    expect(q.bands).toHaveLength(60 / width);
    for (const [i, band] of q.bands.entries()) {
      expect(band.arrivals).toBe(q.arrival_minutes.filter(t => Math.floor(Number(t) / width) === i).length);
    }
    for (let i = 0; i < 20; i++) {
      const at = spread ? 3600 - 3 * (20 - i) * spread : 3540;
      expect(Number(q.arrival_minutes[i]) * 60).toBeCloseTo(at, 9);
      const j = free.indexOf(Math.min(...free));
      const delay = Math.max(0, free[j]! - at);
      total += delay;
      maximum = Math.max(maximum, delay);
      free[j] = at + delay + 90;
    }
    const waits = day.waits.events;
    for (const [x, seconds] of [
      [waits.total_truck_min, total], [waits.average_min, total / 20],
      [waits.maximum_min, maximum], [waits.drain_min, Math.max(0, Math.max(...free) - 3600)],
    ] as const) expect(Number(x.num) * 60).toBeCloseTo(Number(x.den) * seconds, 8);
  }
});

test("the reader rejects incomplete tapes, out-of-domain formulas and stale or altered comparisons", () => {
  const initial = transferInput(station, 60);
  const steady = { kind: "stationary", arrivals_per_hour: "30", mean_service_min: "1.5", service_cv: "0.5", peak_factor: "1" };
  const check = (edits: Record<string, unknown>, exit: number, code?: string) => {
    const r = run(wasm, ["transfer"], JSON.stringify({ ...initial, ...edits }));
    const env = JSON.parse(r.out);
    expect(r.code).toBe(exit);
    expect(env.exit).toBe(exit);
    if (exit) expect(env.result).toBeNull();
    if (code) {
      expect(env.refusals[0].code).toBe(code);
      expect(env.next_actions[0].why.length).toBeGreaterThan(0);
    }
  };
  check({ basis: "ton" }, 3, "FWASTE-REF-100");
  check({ assumed_haul_usd_hour: null }, 3, "FWASTE-REF-154");
  check({ queue: steady }, 0);
  check({ queue: { ...steady, peak_factor: "1.2" } }, 4, "FWASTE-REF-152");
  check({ queue: { ...steady, arrivals_per_hour: "36" } }, 4, "FWASTE-REF-152");
  check({ queue: { ...initial.queue, arrival_minutes: [] } }, 2);
  check({ queue: { ...initial.queue, kind: "uniform" } }, 2);
  check({ commit: true }, 2);
  const ok = price().result;
  expect(() => transferView({ ...station, spread: 60 }, 60, ok)).toThrow();
  expect(() => transferView(station, 5, ok)).toThrow();
  for (const alter of [
    (r: typeof ok) => r.answer.no_claim.execution_authorized = true,
    (r: typeof ok) => r.answer.result!.scenario.day.ranking_changes = false,
    (r: typeof ok) => r.answer.result!.scenario.day.events.wait_usd.num = "0",
    (r: typeof ok) => r.answer.result!.scenario.day.fluid.comparison.per = "t",
    (r: typeof ok) => r.answer.result!.scenario.day.waits.events.maximum_min.den = "0",
  ]) {
    const copy = structuredClone(ok);
    alter(copy);
    expect(() => transferView(station, 60, copy)).toThrow();
  }
});

test("the offline reader replays saved station answers with no pricing after a refusal", () => {
  const checker = join(import.meta.dir, "../../tools/decision_checks/check.py");
  function offline(data: string, code: number, ...extra: string[]) {
    const p = Bun.spawnSync(["python3", "-I", "-B", checker, "transfer", "--report", "-", ...extra],
      { stdin: Buffer.from(data), timeout: 15000 });
    expect(p.exitCode).toBe(code);
    const report = JSON.parse(p.stdout.toString());
    expect(report.diagnostic_only).toBe(true);
    if (code) {
      expect(report.result).toBeNull();
      expect(report.next_actions[0].why.length).toBeGreaterThan(0);
    }
    return report;
  }
  const saved = price().result;
  const doc = fileJSON(saved);
  const replay = offline(doc, 0);
  expect(replay.result.seconds_after_0800[19]).toEqual(
    { truck: 20, bay: 1, arrived: 3540, began: 5250, finished: 5340, waited: 1710 });
  expect(replay.result.grouped.lower_cost).toBe("transfer");
  expect(replay.result.recorded.lower_cost).toBe("direct");
  expect(replay.result.cost_of_following_counts_cents_per_st).toEqual([102, 103]);
  expect(replay.result.same_arrivals_by_bay_count.map((b: { lower_cost: string }) => b.lower_cost))
    .toEqual(["direct", "transfer", "transfer"]);
  expect(replay.result.arrivals_every_three_minutes.mean_wait_seconds).toBe("0");
  expect(replay.result.cash_saving_usd).toBeNull();
  expect(replay.result.action).toBeNull();
  const fine = price({ spread: 18, trailer: 213, bays: 3 }, 5).result;
  expect(offline(fileJSON(fine), 0).result.band_minutes).toBe(5);
  const denied = price({ intake: 9 }).result;
  expect(offline(fileJSON(denied), 7).refusals[0].code).toBe("FWASTE-REF-845");
  for (const transform of [
    (a: typeof saved) => a.input.queue.arrival_minutes[19] = "60",
    (a: typeof saved) => a.input.queue.bands[0]!.arrivals = 19,
    (a: typeof saved) => a.answer = fine.answer,
    (a: typeof saved) => a.input = denied.input,
    (a: typeof saved) => a.answer.result!.scenario.day.events.wait_usd.num = "0",
    (a: typeof saved) => a.answer.result!.scenario.day.fluid.comparison.transfer_usd.den = "0",
    (a: typeof saved) => Object.assign(a.answer.result!, { action: "dispatch" }),
  ]) {
    const altered = structuredClone(saved);
    transform(altered);
    expect(offline(fileJSON(altered), 8).refusals[0].code).toBe("FWASTE-REF-531");
  }
  expect(offline(doc, 8, "--expected-sha256", "0".repeat(64)).refusals[0].code).toBe("FWASTE-REF-530");
}, 60000);
