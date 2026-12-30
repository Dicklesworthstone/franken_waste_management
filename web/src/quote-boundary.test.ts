import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { replyPanel } from "./art";
import { Engine } from "./engine";
import { escape, keep } from "./html";
import { TURNS } from "./session";
import { advice, E124, flips, pack, problems, profile, sentence, unpack, type Offer } from "./model";
import { edges, sweepPack } from "./pricemap";
import { answer, dial, quoteCommand, workbench } from "./workbench";

// The module here is the same file shipped by the static build.
const engine = new Engine(new WebAssembly.Module(readFileSync(join(import.meta.dir, "../engine/engine.wasm"))));
const flat = { ...E124, rate: "0", price: "85.00" };
const quote = (o: Offer) => {
  const round = unpack(pack(o))!;
  expect(round).toEqual(o);
  expect(problems(round)).toEqual({});
  const p = profile(round);
  const e = engine.quote(p);
  expect(e.exit).toBe(0);
  expect(Object.values(e.no_claim)).toEqual(Array(8).fill(false));
  const batch = engine.quotes([p])[0]!;
  // The two invocations can straddle a UTC second.
  expect(batch.as_of).toMatch(/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/);
  expect({ ...batch, as_of: e.as_of }).toEqual(e);
  return e;
};

test("a shared offer and its static dial put the tie between two strict prices", () => {
  for (const [price, word, net] of [
    ["84.99", "Decline", "-5000.00"],
    ["85.00", "Break-even", "0.00"],
    ["85.01", "Accept", "5000.00"],
  ] as const) {
    const o = { ...flat, price };
    const e = quote(o);
    const c = e.result!;
    expect(c.net_pv.worst).toEqual({ lo: net, hi: net });
    expect(c.net_pv.best).toEqual(c.net_pv.worst);
    expect(c.robust_accept_price_per_st).toBe("85.00");
    expect(c.first_profitable_price_per_st).toBe("85.01");
    expect(c.never_accept_at_or_below_per_st).toBe("84.99");
    expect(answer(o, e).word).toBe(word);
    expect(answer(o, e).advice).toContain("$85.01");
    expect(dial(o, c)).toContain('step="0.01"');
    expect(dial(o, c)).toContain("to $84.99");
    expect(dial(o, c)).toContain("from $85.01");
    expect(c.flips).toEqual([]);
  }
});

test("a nonzero common discount still leaves the exact tie open", () => {
  const o = { ...flat, years: "1", lifeLo: "1", lifeHi: "1", rate: "7" };
  const e = quote(o);
  expect(answer(o, e).word).toBe("Break-even");
  expect(e.result!.net_pv.worst).toEqual({ lo: "0.00", hi: "0.00" });
  expect(e.result!.first_profitable_price_per_st).toBe("85.01");
  expect(flips(e.result!)).toEqual([]);
  const endpoint = { ...o, price: "90.60", lifeLo: "0", lifeHi: "10" };
  const c = quote(endpoint).result!;
  expect(flips(c)).toEqual([]);
  expect(c.first_profitable_price_per_st).toBe("90.61");
  expect(sentence(endpoint, c)).toContain("At worst the job breaks even");
  expect(advice(endpoint, c).join(" ")).not.toMatch(/rule out|more years|closing date/);
});

test("advice distinguishes density uncertainty from a rounded lifetime crossing", () => {
  const mixed = { ...flat, aufHi: "0.80", price: "70" };
  const c = quote(mixed).result!;
  expect(c.verdict).toBe("indeterminate");
  expect(c.never_accept_at_or_below_per_st).toBe("44.99");
  expect(advice(mixed, c).join(" ")).toContain("density");
  expect(sentence(mixed, c)).not.toMatch(/years|fills/);
  const standard = quote(E124).result!;
  expect(standard.first_profitable_price_per_st).toBe("61.78");
  expect(standard.never_accept_at_or_below_per_st).toBe("30.21");
  expect(flips(standard)).toEqual([13.18]);
  expect(sentence(E124, standard)).toContain("about 13.2 years");
  expect(advice(E124, standard).join(" ")).not.toMatch(/13\.2|rule out|cheapest/);
});

test("ambiguous links and invalid groupings cannot turn a different price into an acceptance", () => {
  for (const hash of ["#t=100000", "#t=100000&p=85.01&p=5", "#t=100000&p=0000000000085.019",
                      "#t=100000&p=8%2C5", "#t=100000&p=8+5", "#t=100000&p=8%245"]) {
    const o = unpack(hash)!;
    expect(problems(o).price).toBeDefined();
    expect(problems(unpack(pack(o))!).price).toBeDefined();
  }
  expect(problems(unpack("#p=85.01")!).tons).toBeDefined();
  for (const approval of ["a=1&a=0", "a=0&a=1", "a=", "a=maybe"]) {
    const offer = unpack(`${pack(flat)}&${approval}`)!;
    expect(offer.approved).toBeFalse();
    expect(engine.quote(profile(offer)).refusals[0]?.code).toBe("FWASTE-REF-808");
  }
  const offered = { ...flat, tons: "100,000", price: "$085.000001" };
  expect(problems(offered)).toEqual({});
  const clean = unpack(pack(offered))!;
  expect(clean.price).toBe("85.000001");
  expect(profile(clean)).toEqual(profile(offered));
  expect(engine.quote(profile(clean)).result?.verdict).toBe("robust_accept");
});

test("the printed quote command uses the downloaded filename and the displayed answer's time", () => {
  expect(() => quoteCommand("2026-12-23T09:00:00Z extra")).toThrow(/UTC/);
  for (const full of [true, false]) {
    const page = keep(workbench(engine, full));
    const stamp = /&quot;as_of&quot;:\s*&quot;([^&]+)&quot;/.exec(page)?.[1];
    expect(stamp).toBe("2026-01-01T00:00:00Z");
    expect(page.includes(`fwaste quote special --profile my-offer.json --as-of ${stamp} --json</code>`)).toBe(true);
    expect(page.includes("prints this same envelope")).toBe(false);
    expect(page).toContain('data-do="answer"');
    expect(page).toContain("tools/decision_checks/check.py measurement");
    expect(page).toContain("$HOME/Downloads/my-offer.json");
    expect(page).toContain("$HOME/Downloads/my-quote.json");
    const expected = engine.quote(profile(E124), new Date("2026-01-01T00:00:00Z"));
    expect(page).toContain(`<code data-json>${escape(JSON.stringify(expected, null, 2))}</code>`);
  }
});

test("line breaks keep units with numbers in prose and leave code alone", () => {
  const code = '<code data-command>42 kg</code><pre tabindex="0"><code>January 5\n3–4 tons</code></pre>';
  expect(keep(`<b>2 kg</b>${code}<span>3 yr</span>`)).toBe(`<b>2\u00a0kg</b>${code}<span>3\u00a0yr</span>`);
  expect(keep("<code>§ 1</code>5 tons")).toBe("<code>§ 1</code>5\u00a0tons");
});

test("the example's time applies to its own quote and leaves later edits live", () => {
  const offer = profile(E124);
  const at = new Date("2026-04-05T19:38:29Z");
  const fixed = engine.quote(offer, at);
  expect(fixed.as_of).toBe(at.toISOString().slice(0, 19) + "Z");
  const start = Math.floor((performance.timeOrigin + performance.now() - 1) / 1000) * 1000;
  const live = engine.quote(offer);
  expect(Date.parse(live.as_of)).toBeGreaterThanOrEqual(start);
  expect(Date.parse(live.as_of)).toBeLessThanOrEqual(performance.timeOrigin + performance.now() + 1);
  expect(live.result).toEqual(fixed.result);
  expect(engine.quote(offer, at)).toEqual(fixed);
  expect(engine.quote(offer, new Date(0)).as_of).toBe("1970-01-01T00:00:00Z");
  for (const time of [new Date(-1), new Date(NaN), new Date("2600-01-01T00:00:00Z")])
    expect(() => engine.quote(offer, time)).toThrow(RangeError);
});

test("the agent panel reads typed prices without parsing the wording of advice", () => {
  const e = quote(flat);
  const panel = replyPanel(e, 1);
  expect(panel.body).toContain("85.01");
  expect(panel.body).toContain("human");
  const turn = TURNS.find((t) => t.command.includes("quote special"))!;
  expect(turn.show(e)).toContain("$85.01/st");
  const accepted = quote({ ...flat, price: "85.01" });
  expect(replyPanel(accepted, 1).body).toContain("85.01");
});

test("the price map excludes equality on both sides and the dial can omit loss entirely", () => {
  const list = edges(engine.quotes(sweepPack(["8", "20"], "32", flat)));
  const row = list.find((e) => Math.abs(e.pack - 0.4) < 1e-9)!;
  expect([row.no, row.yes]).toEqual([84.99, 85.01]);
  const tiny = { ...flat, cost: "0", margin: "0.01", aufLo: "2", aufHi: "2", price: "0.01" };
  const c = quote(tiny).result!;
  expect(c.never_accept_at_or_below_per_st).toBeNull();
  expect(c.first_profitable_price_per_st).toBe("0.01");
  expect(dial(tiny, c)).toContain('class="no" hidden');
  expect(dial(tiny, c)).not.toContain("to $0.00");
});
