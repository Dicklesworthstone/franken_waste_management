import { expect, test } from "bun:test";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { Engine, fileJSON } from "./engine";
import { E124, profile } from "./model";
import { scenarios, volume } from "./timing";
import { quoteCommand } from "./workbench";
import { run } from "./wasi";

const date = "2026-03-31T23:59:59Z";
const clock = new Date(date);
const ten = { ...E124, lifeLo: "10", lifeHi: "10" };
const flow = "1000000";
let engine: Engine;
function rust() {
  return engine ??= new Engine(new WebAssembly.Module(readFileSync(join(import.meta.dir, "../engine/engine.wasm"))));
}

test("the annual volume is a separate, plain number and the original command stays intact", () => {
  expect(volume("1,000,000")).toBe(flow);
  expect(volume("0001.750")).toBe("1.750");
  for (const text of ["", "-3", "0", ".0000", "1,00", "1p", "$4", "1e6", "5.0000001", "1234567890123", "5;exit", "2\n3"]) {
    expect(volume(text)).toBeUndefined();
  }
  expect(quoteCommand(date)).toBe(`fwaste quote special --profile my-offer.json --as-of ${date} --json`);
  expect(quoteCommand(date, flow)).toBe(`fwaste quote special --profile my-offer.json --annual-cy 1000000 --as-of ${date} --json`);
  expect(() => quoteCommand(date, "5;exit")).toThrow();
  expect(() => quoteCommand(date + " --commit", "5")).toThrow();
  const bytes = fileJSON(profile(ten));
  expect(bytes.endsWith("}\n")).toBe(true);
  expect(JSON.parse(bytes)).toEqual(profile(ten));
  expect(bytes).not.toContain("annual");
});

test("the full offer file replays at the same cut with losses in years nine and ten", () => {
  const p = profile(ten);
  const result = rust().annual(p, flow, clock);
  expect(result.result?.profile_sha256).toBe(`sha256:${createHash("sha256").update(fileJSON(p)).digest("hex")}`);
  const rows = scenarios(result, p, flow, date);
  expect(rows.length).toBe(1);
  const c = rows[0]!;
  expect(c.stock).toBe("10,000,000");
  expect(c.offer.text).toBe("$16,400,789.74");
  expect(c.displaced.text).toBe("$20,618,647.29");
  expect(c.annual).toEqual({ text: "−$4,217,857.55", sign: "loss" });
  expect(c.last).toEqual({ text: "−$3,933,181.94", sign: "loss" });
  expect(c.years[0]).toEqual(["1", "1,000,000", "250,000", "1,000,000", "0", "8,750,000", "$4,000,000.00", "$0.00"]);
  expect(c.years[8]).toEqual(["9", "1,000,000", "0", "750,000", "250,000", "0", "$0.00", "$8,000,000.00"]);
  expect(c.years[9]).toEqual(["10", "1,000,000", "0", "0", "1,000,000", "0", "$0.00", "$32,000,000.00"]);
  expect(c.changed).toBe(false);
  expect(rust().quote(p, clock).result?.verdict).toBe("robust_reject");
});

test("the displayed 10.58% crossing still loses on annual timing", () => {
  for (const [rate, sign] of [["10.58", "loss"], ["10.5801", "loss"], ["10.5802", "gain"], ["0", "loss"]] as const) {
    const p = profile({ ...ten, rate });
    const c = scenarios(rust().annual(p, flow, clock), p, flow, date)[0]!;
    expect(c.annual.sign).toBe(sign);
    if (rate === "10.58") {
      expect(c.changed).toBe(true);
      expect(c.last.text).toBe("$309,442.36");
      expect(c.annual.text).toBe("−$163.95");
      expect(rust().quote(p, clock).result?.verdict).toBe("robust_accept");
    }
    if (rate === "0") expect(c.annual).toEqual(c.last);
  }
});

test("the annual reader refuses the whole schedule if one delivery cannot fit", () => {
  const p = profile({ ...E124, aufLo: "0.35", aufHi: "0.55" });
  const reply = rust().annual(p, flow, clock);
  expect(scenarios(reply, p, flow, date).map((c) => [c.life, c.auf, c.years.length])).toEqual([
    ["8", "0.35", 8], ["8", "0.55", 8], ["20", "0.35", 20], ["20", "0.55", 20],
  ]);
  const bad = rust().annual(p, "100000", clock);
  expect(bad.exit).toBe(6);
  expect(bad.refusals[0]?.code).toBe("FWASTE-REF-302");
  expect(bad.result).toBeNull();
  expect(() => scenarios(bad, p, "100000", date)).toThrow();
  expect(rust().annual(profile({ ...ten, approved: false }), flow, clock).refusals[0]?.code).toBe("FWASTE-REF-808");
  expect(rust().annual(p, "0", clock).exit).toBe(2);
  expect(() => rust().annual(p, "1\0--commit", clock)).toThrow();
});

test("the annual table rejects stale inputs, missing corners, mixed units and changed signs", () => {
  const p = profile(E124);
  const original = rust().annual(p, flow, clock);
  expect(scenarios(original, p, flow, date).length).toBe(2);
  expect(() => scenarios(original, profile({ ...E124, price: "46" }), flow, date)).toThrow();
  expect(() => scenarios(original, p, "1000001", date)).toThrow();
  expect(() => scenarios(original, p, flow, "2026-04-01T00:00:00Z")).toThrow();
  const mutations: ((r: NonNullable<typeof original.result>) => void)[] = [
    (r) => r.cases.pop(),
    (r) => r.cases.reverse(),
    (r) => r.cases[0]!.years.shift(),
    (r) => r.cases[0]!.annual_net_pv.sign = "gain",
    (r) => r.cases[0]!.years[0]!.offer = r.terms.offer,
    (r) => r.cases[1]!.stock = r.cases[0]!.stock,
    (r) => r.basis.volume = "bank",
    (r) => r.basis.valued_at = "2026-04-01",
    (r) => Object.assign(r, { verdict: "robust_accept" }),
    (r) => Object.assign(r, { lambda_certified: true }),
  ];
  for (const change of mutations) {
    const altered = structuredClone(original);
    change(altered.result!);
    expect(() => scenarios(altered, p, flow, date)).toThrow();
  }
});

test("the offline reader checks a real annual WASI answer and refuses changed evidence", () => {
  const repo = join(import.meta.dir, "../..");
  const source = join(repo, "tests/e2e/gate-decide-01-m0-arm/e124.json");
  const raw = readFileSync(source, "utf8");
  const module = new WebAssembly.Module(readFileSync(join(repo, "web/engine/engine.wasm")));
  const read = run(module, ["quote", "--annual-cy", flow], raw, undefined, clock);
  expect(read.code).toBe(0);
  function verify(json: string, volume = flow, cut = date, valid = false) {
    const cmd = ["python3", "-I", "-B", join(repo, "tools/decision_checks/check.py"), "measurement",
      "--profile", source, "--quote", "-", "--annual-cy", volume, "--as-of", cut];
    const call = Bun.spawnSync(cmd, { stdin: Buffer.from(json), timeout: 15000 });
    expect(call.exitCode).toBe(valid ? 0 : 8);
    const report = JSON.parse(call.stdout.toString());
    if (valid) {
      expect(report.result.profile_sha256).toBe(createHash("sha256").update(raw).digest("hex"));
      expect(report.result.timing.map((row: { loss_years: number[] }) => row.loss_years)).toEqual([[7, 8], [19, 20]]);
      expect(report.result.action).toBeNull();
    } else {
      expect(report.refusals[0].code).toBe("FWASTE-REF-531");
      expect(report.next_actions[0].why).toContain("--annual-cy");
    }
  }
  verify(read.out, flow, date, true);
  verify(fileJSON(JSON.parse(read.out)), flow, date, true);
  verify(read.out, "1000001");
  verify(read.out, flow, "2026-04-01T00:00:00Z");
  verify(read.out.replace("{", '{"ok":true,'));
  for (const alter of [
    (e: any) => e.no_claim.waste_acceptance_determination = 0,
    (e: any) => e.result.profile_sha256 = "sha256:" + "0".repeat(64),
    (e: any) => e.result.action = "accept",
    (e: any) => e.result.assumptions.pop(),
    (e: any) => e.result.cases.pop(),
    (e: any) => e.result.cases[0].years[0].baseline.value.unit = "st",
    (e: any) => e.result.cases[1].years[18].displaced.value.amount = "249999",
    (e: any) => e.result.cases[0].annual_net_pv.representation.lo.amount = "-9999999",
    (e: any) => e.result.cases[1].annual_net_pv = e.result.cases[1].one_date_net_pv,
  ]) {
    const altered = JSON.parse(read.out);
    alter(altered);
    verify(fileJSON(altered));
  }
}, 120000);
