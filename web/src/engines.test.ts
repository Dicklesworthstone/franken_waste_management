import { afterAll, expect, test } from "bun:test";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { engineSources, problems, recordEngine, recordLandfill, type EngineRecord } from "./engines";

const repo = resolve(import.meta.dir, "../..");
const made: string[] = [];
const scratch = () => {
  const dir = mkdtempSync(join(tmpdir(), "fw-engines-"));
  made.push(dir);
  return dir;
};
afterAll(() => {
  for (const dir of made) rmSync(dir, { recursive: true, force: true });
});
const say = (found: { what: string }[]) => found.map((p) => p.what).join(" | ");

test("the decision engine's sources are its crates and the files they pull in, and nothing else", () => {
  const files = engineSources(repo);
  for (const f of [
    "Cargo.lock",
    "Cargo.toml",
    "crates/fwaste-verify/examples/site_engine.rs",
    "crates/fwaste-verify/examples/site_engine/twin.rs",
    // By #[path] from another crate, which the engine does not otherwise build.
    "crates/fwaste-cli/src/special.rs",
    "crates/fwaste-cli/src/units.rs",
    "crates/fwaste-cli/src/wastedb_cmd.rs",
    // By include_str!.
    "registries/ka.toml",
    // Path dependencies, and theirs.
    "crates/fwaste-core/src/lib.rs",
    "crates/fwaste-wire/src/lib.rs",
  ])
    expect(files).toContain(f);
  expect(files).not.toContain("crates/fwaste-cli/src/main.rs");
  expect(files.some((f) => f.startsWith("crates/fwaste-runtime/"))).toBe(false);
  expect(files.some((f) => f.startsWith("web/"))).toBe(false);
});

test("a decision engine matches its record until it, or a source it was built from, changes", () => {
  const dir = scratch();
  writeFileSync(join(dir, "engine.wasm"), "not really an engine");
  const missing = problems(repo, dir, { machine: false });
  expect(say(missing)).toContain("no record");
  expect(missing[0]!.next).toContain("bun run wasm");

  recordEngine(repo, dir, "test");
  expect(problems(repo, dir, { machine: false })).toEqual([]);

  writeFileSync(join(dir, "engine.wasm"), "another engine");
  expect(say(problems(repo, dir, { machine: false }))).toContain("replaced after it was built");
  writeFileSync(join(dir, "engine.wasm"), "not really an engine");

  const record = JSON.parse(readFileSync(join(dir, "engine.json"), "utf8")) as EngineRecord;
  record.sources["crates/fwaste-cli/src/special.rs"] = "0".repeat(64);
  record.sources["crates/fwaste-cli/src/gone.rs"] = "0".repeat(64);
  writeFileSync(join(dir, "engine.json"), JSON.stringify(record));
  const stale = say(problems(repo, dir, { machine: false }));
  expect(stale).toContain("other sources than these");
  expect(stale).toContain("crates/fwaste-cli/src/special.rs");
  expect(stale).toContain("crates/fwaste-cli/src/gone.rs");
});

test("the machine's script and module must be the pair recorded together", () => {
  const dir = scratch();
  writeFileSync(join(dir, "engine.wasm"), "x");
  recordEngine(repo, dir, "test");
  expect(say(problems(repo, dir))).toContain("machine's engine (engine/landfill.js and landfill.wasm) is missing");
  writeFileSync(join(dir, "landfill.js"), "export default function init() {}");
  writeFileSync(join(dir, "landfill.wasm"), "module one");
  expect(say(problems(repo, dir))).toContain("no record");
  recordLandfill(dir, { revision: null, uncommitted: null, note: "test" }, {});
  expect(problems(repo, dir)).toEqual([]);
  writeFileSync(join(dir, "landfill.wasm"), "module two");
  const crossed = problems(repo, dir);
  expect(say(crossed)).toContain("landfill.wasm is not what landfill.json records");
  expect(crossed[0]!.next).toContain("bun run physics");
});

test("a release refuses sources with uncommitted changes; an ordinary build only compares them", () => {
  // A checkout of just the engine's sources, committed, with an engine recorded from it.
  const tree = scratch();
  for (const f of engineSources(repo)) {
    mkdirSync(dirname(join(tree, f)), { recursive: true });
    cpSync(join(repo, f), join(tree, f));
  }
  const git = (...a: string[]) => expect(Bun.spawnSync(["git", "-C", tree, ...a], { stderr: "ignore" }).exitCode).toBe(0);
  git("init", "-q");
  git("add", "-A");
  git("-c", "user.name=test", "-c", "user.email=test@invalid", "commit", "-qm", "sources");
  const dir = scratch();
  writeFileSync(join(dir, "engine.wasm"), "x");
  recordEngine(tree, dir, "test");
  expect(problems(tree, dir, { machine: false, release: true })).toEqual([]);

  // Changed after the engine was built: both builds say so, and only the release also names it uncommitted.
  const special = join(tree, "crates/fwaste-cli/src/special.rs");
  writeFileSync(special, readFileSync(special, "utf8") + "\n// changed\n");
  expect(say(problems(tree, dir, { machine: false }))).toContain("other sources than these");
  expect(say(problems(tree, dir, { machine: false }))).not.toContain("uncommitted");
  // Rebuilt from the change: the ordinary build is content, the release is not.
  recordEngine(tree, dir, "test");
  expect(problems(tree, dir, { machine: false })).toEqual([]);
  const release = say(problems(tree, dir, { machine: false, release: true }));
  expect(release).toContain("uncommitted changes: crates/fwaste-cli/src/special.rs");
});

test("an export without the workspace's manifest says what is missing instead of failing", () => {
  const tree = scratch();
  mkdirSync(join(tree, "crates"));
  const dir = scratch();
  writeFileSync(join(dir, "engine.wasm"), "x");
  writeFileSync(join(dir, "engine.json"), JSON.stringify({ engine: { file: "engine.wasm", sha256: new Bun.CryptoHasher("sha256").update("x").digest("hex") }, sources: {} }));
  const found = problems(tree, dir, { machine: false });
  expect(say(found)).toContain("can't be read here");
  expect(found[0]!.next).toContain("Cargo.toml and Cargo.lock");
});
