import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { bundle, chain, type Ticket } from "./bundle";
import { Engine, type Profile } from "./engine";
import { confirms } from "./evidence";
import { buildDigest, checkModule, decisionProfile, engineInputs, problems, sha256, type EngineRecord } from "./engines";
import { run } from "./wasi";

const root = resolve(import.meta.dir, "..");
const engine = new Engine(new WebAssembly.Module(readFileSync(join(root, "engine/engine.wasm"))));
const e124: Profile = JSON.parse(readFileSync(join(root, "../tests/e2e/gate-decide-01-m0-arm/e124.json"), "utf8"));

test("the compiled WASI module identifies these input bytes and rejects a changed pricing rule", () => {
  const dir = join(root, "engine");
  const repo = resolve(root, "..");
  const bytes = readFileSync(join(dir, "engine.wasm"));
  const record: EngineRecord = JSON.parse(readFileSync(join(dir, "engine.json"), "utf8"));
  const inputs = engineInputs(repo);
  const expected = buildDigest(inputs, record.toolchain);
  expect(record.build?.target).toBe("wasm32-wasip1");
  expect(record.build?.profile).toEqual(decisionProfile);
  expect(record.engine.sha256).toBe(sha256(bytes));
  expect(record.build?.inputs).toBe(expected);
  checkModule(bytes, expected);
  if (inputs.revision && !inputs.uncommitted.length && record.revision && !record.uncommitted.length)
    expect(problems(repo, dir, { release: true, machine: false })).toEqual([]);
  const file = "crates/fwaste-cli/src/special.rs";
  inputs.sources[file] = sha256(readFileSync(join(repo, file), "utf8") + "\n// altered\n");
  expect(() => checkModule(bytes, buildDigest(inputs, record.toolchain))).toThrow(/requested sources/);
}, 90_000);

test("a matching decision module cannot publish a worker path in a custom section", () => {
  const original = readFileSync(join(root, "engine/engine.wasm"));
  const { build }: EngineRecord = JSON.parse(readFileSync(join(root, "engine/engine.json"), "utf8"));
  const expected = build!.inputs;
  // A custom section changes the bytes without changing the program. Its
  // one-byte name and payload fit a one-byte unsigned LEB128 length.
  for (const path of [
    "/data/tmp/rch-cargo-cache-example/registry/src/example.rs",
    "/root/.rustup/toolchains/example/library/core/src/example.rs",
    "/opt/build/.cargo/registry/src/example.rs",
    "/Users/fixture/checkout/main.rs",
    "/home/fixture/checkout/main.rs",
  ]) {
    const section = new TextEncoder().encode(path);
    expect(section.length + 2).toBeLessThan(128);
    const changed = new Uint8Array(original.length + section.length + 4);
    changed.set(original);
    changed.set([0, section.length + 2, 1, 120], original.length);
    changed.set(section, original.length + 4);
    const reply = run(new WebAssembly.Module(changed), ["build-inputs"]);
    expect(reply.code).toBe(0);
    expect(reply.out).toBe(expected);
    expect(() => checkModule(changed, expected)).toThrow(/^The decision module contains a build path\. Run `bun run wasm` with the pinned nightly toolchain\.$/);
  }
}, 90_000);

test("the special-waste card gives E124's known answers (KA-WST-60, 61, 62)", () => {
  const { result: r, exit } = engine.quote(e124);
  expect(exit).toBe(0);
  expect(r!.verdict).toBe("indeterminate");
  expect(r!.robust_accept_price_per_st).toBe("61.78");
  expect(r!.flips[0]!.t_star_years).toBe("13.18");
  expect(r!.airspace_cy.lo).toBe("1250000.00");
  expect(Number(r!.offer_pv.lo)).toBeCloseTo(16_400_789.74, 2);
  const at = (auf: string) => engine.quote({ ...e124, auf_st_per_cy: { lo: auf, hi: auf } }).result!.robust_accept_price_per_st;
  expect(at("0.35")).toBe("69.89");
  expect(at("0.45")).toBe("55.47");
});
test("a load with no determination is refused with REF-808", () => {
  const { determination: _, ...rest } = e124;
  const e = engine.quote(rest as Profile);
  expect(e.exit).not.toBe(0);
  expect(e.refusals[0]!.code).toBe("FWASTE-REF-808");
  expect(e.refusals[0]!.next.kind).toBe("human");
  expect(e.refusals[0]!.next.why).toContain("authorized");
});
test("a batch answers each profile as a single quote would", () => {
  const one = { ...e124, life_years: { lo: "10", hi: "10" } };
  const [a, b] = engine.quotes([one, e124]);
  expect(a!.result).toEqual(engine.quote(one).result);
  expect(b!.result!.verdict).toBe("indeterminate");
});
test("units convert exactly, and a bare ton or a stateless yard is refused", () => {
  expect(engine.units("12.5 st", "t").result.representation.value.amount).toBe("11.33980925");
  expect(engine.units("12.5 ton", "t").refusals[0]!.code).toBe("FWASTE-REF-100");
  expect(engine.units("40 cy", "m3").refusals[0]!.code).toBe("FWASTE-REF-101");
});

const loads: Ticket[] = [
  { id: "T-0071", vehicle: "VEH-01", net_lb: 18000 },
  { id: "T-0072", vehicle: "VEH-02", net_lb: 18500 },
  { id: "T-0073", vehicle: "VEH-03", net_lb: 19000 },
  { id: "T-0074", vehicle: "VEH-04", net_lb: 19500 },
];
test("the offline verifier accepts an honest bundle and catches each partial cover-up", async () => {
  const was = await chain(loads);
  expect(was.map((l) => JSON.parse(l.body).kind)).toEqual(loads.map(() => "custody_move"));
  const now = await chain(loads.map((l, i) => (i === 1 ? { ...l, net_lb: 14500 } : l)));
  const verify = async (n: typeof was, manifest: boolean, journal: boolean, receipts: boolean) =>
    engine.verify(await bundle(was, n, { manifest, journal, receipts }));
  const honest = await verify(was, false, false, false);
  expect(honest.ok).toBe(true);
  expect(honest.result).toMatchObject({ journal_entries: 4, payloads_verified: 4, receipts: 4, unattested: [] });
  expect((await verify(now, false, false, false)).refusals[0]!.code).toBe("FWASTE-REF-530");
  expect((await verify(now, true, false, false)).refusals[0]!.code).toBe("FWASTE-REF-530");
  // Everything rewritten except the copy the hauler holds.
  expect((await verify(now, true, true, false)).refusals[0]!.code).toBe("FWASTE-REF-531");
  expect((await verify(now, true, true, true)).ok).toBe(true);
});

test("a fresh manifest and matching receipts cannot legitimize a self-parent or unknown effect", async () => {
  const links = await chain(loads);
  const last = links.at(-1)!;
  const cover = { manifest: true, journal: true, receipts: true };
  const verify = async (change: object) => {
    const body = JSON.stringify({ ...JSON.parse(last.body), ...change });
    const root = "sha256:" + sha256("fwaste\0state-root\0v1\0" + body);
    const rows = [...links.slice(0, -1), { ...last, body, root }];
    return engine.verify(await bundle(rows, rows, cover));
  };
  const key = (i: number) => links[i]!.occurrence + ":" + links[i]!.digest;
  expect((await verify({ parents: [key(0), key(1)] })).ok).toBe(true);
  const self = await verify({ parents: [key(3)] });
  expect(self.ok).toBe(false);
  expect(self.refusals[0]?.code).toBe("FWASTE-REF-530");
  expect(self.refusals[0]!.evidence.join(" ")).toContain("not an earlier committed effect");
  const unknown = await verify({ kind: "ticket.weighed" });
  expect(unknown.ok).toBe(false);
  expect(unknown.refusals[0]?.code).toBe("FWASTE-REF-530");
  expect(unknown.refusals[0]!.evidence.join(" ")).toContain("unknown journal v1 effect kind");
});

test("the verifier counts UTF-8 bytes and rejects a wrong journal kind even with the right cover-up code", async () => {
  const was = await chain(loads.map((l) => ({ ...l, vehicle: "camión-" + l.vehicle })));
  const now = await chain(was.map((l, i) => (i === 2 ? { ...l.ticket, net_lb: 14500 } : l.ticket)));
  const cover = { manifest: true, journal: false, receipts: false };
  const intact = engine.verify(await bundle(was, was, cover));
  expect(intact.ok).toBe(true);
  expect(confirms(intact, was, was, cover)).toBe(true);
  expect(confirms(intact, was, now, cover)).toBe(false);
  const files = await bundle(was, now, cover);
  const altered = engine.verify(files);
  expect(altered.refusals[0]!.code).toBe("FWASTE-REF-530");
  expect(confirms(altered, was, now, cover)).toBe(true);
  const journal = new TextDecoder().decode(files.get("journal.jsonl")!);
  files.set("journal.jsonl", new TextEncoder().encode(journal.replace("effect-payload", "scale-ticket")));
  const wrong = engine.verify(files);
  expect(wrong.refusals[0]!.code).toBe("FWASTE-REF-530");
  expect(wrong.refusals[0]!.evidence.join(" ")).toContain("requires payload kind effect-payload");
  expect(confirms(wrong, was, now, cover)).toBe(false);
});
