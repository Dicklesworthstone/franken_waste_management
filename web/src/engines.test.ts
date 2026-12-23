import { afterAll, expect, test } from "bun:test";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { brotliCompressSync } from "node:zlib";
import { aerialFiles, checkExtract, fleet, readExtractTables } from "./data";
import { engineInputs, engineSources, problems, recordEngine, recordLandfill, type EngineRecord } from "./engines";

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
function sourceTree() {
  const tree = scratch();
  for (const f of engineSources(repo)) {
    mkdirSync(dirname(join(tree, f)), { recursive: true });
    cpSync(join(repo, f), join(tree, f));
  }
  return tree;
}

test("the build accepts exactly the four extract files, withholding unknown names from diagnostics", () => {
  const dir = scratch();
  for (const file of ["fleet.json.br", "rain.bin.br", "terrain.bin.br"]) writeFileSync(join(dir, file), "");
  expect(() => checkExtract(dir)).toThrow(/four/);
  writeFileSync(join(dir, "flown.json.br"), "");
  expect(() => checkExtract(dir)).not.toThrow();
  writeFileSync(join(dir, "unlisted-diagnostic.txt"), "");
  expect(() => checkExtract(dir)).toThrow(/four/);
  expect(() => checkExtract(dir)).not.toThrow(/unlisted-diagnostic/);
});

test("a malformed compressed table names the public file and remedy without quoting input", () => {
  const dir = scratch();
  for (const file of ["rain.bin.br", "terrain.bin.br"]) writeFileSync(join(dir, file), "");
  const tables = ["fleet.json.br", "flown.json.br"];
  const valid = brotliCompressSync(Buffer.from("{}"));
  for (const file of tables) writeFileSync(join(dir, file), valid);
  const malformed = brotliCompressSync(Buffer.from('{"sites":[PRIVATEEXTRACTMARKER]}'));
  for (const file of tables) {
    writeFileSync(join(dir, file), malformed);
    expect(() => readExtractTables(dir)).toThrow(`web/data/${file}`);
    expect(() => readExtractTables(dir)).toThrow("bun src/extract.ts");
    expect(() => readExtractTables(dir)).not.toThrow("PRIVATEEXTRACTMARKER");
    writeFileSync(join(dir, file), valid);
  }
});

test("only the national map, survey and mapped site files can enter the aerial output", () => {
  const dir = scratch();
  expect(aerialFiles(join(dir, "absent"))).toEqual([]);
  mkdirSync(join(dir, "nation"));
  writeFileSync(join(dir, "nation", "download.json"), "");
  const site = fleet.sites.find((s) => s.grid !== undefined)!;
  const allowed = ["nation.json", "flown.trees", "flown-before.ground", "flown-after.ground", site.id + ".ground", site.id + ".webp"];
  for (const file of allowed) writeFileSync(join(dir, file), "");
  expect(aerialFiles(dir)).toEqual(allowed.sort());
  for (const f of ["unlisted-diagnostic.json", "000000000.webp", site.id + ".json", "nation.trees"]) {
    const bad = scratch();
    writeFileSync(join(bad, f), "");
    expect(() => aerialFiles(bad)).toThrow(/aerial/);
    expect(() => aerialFiles(bad)).not.toThrow(new RegExp(f));
  }
  symlinkSync(join(dir, "nation.json"), join(dir, "nation.webp"));
  expect(() => aerialFiles(dir)).toThrow(/aerial/);
  const linked = join(scratch(), "linked");
  symlinkSync(dir, linked, "dir");
  expect(() => aerialFiles(linked)).toThrow(/aerial/);
});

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

  recordEngine(repo, dir, "test", engineInputs(repo));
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

test("the compactor comparison and the machine build honor an explicit missing checkout", () => {
  const absent = join(scratch(), "no-such-simulator");
  for (const args of [["test", "src/models/models.test.ts", "-t", "stands where FrankenSim"], ["src/landfill-engine.ts"]]) {
    const p = Bun.spawnSync([process.execPath, ...args], {
      cwd: join(repo, "web"),
      env: { ...process.env, FRANKENSIM: absent },
      timeout: 30_000,
    });
    expect(p.exitCode).toBe(1);
    const message = p.stderr.toString();
    expect(message).toContain("FRANKENSIM");
    expect(message).toContain("apps/landfill/engine-landfill/Cargo.toml");
    expect(message).not.toContain(absent);
  }
});

test("the machine's script and module must be the pair recorded together", () => {
  const dir = scratch();
  writeFileSync(join(dir, "engine.wasm"), "x");
  recordEngine(repo, dir, "test", engineInputs(repo));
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

test("a source export with no Git history can be previewed but cannot prove a release", () => {
  const tree = sourceTree();
  const dir = scratch();
  writeFileSync(join(dir, "engine.wasm"), "test");
  const record = recordEngine(tree, dir, "test", engineInputs(tree));
  expect(record.revision).toBeNull();
  expect(problems(tree, dir, { machine: false })).toEqual([]);
  const release = say(problems(tree, dir, { machine: false, release: true }));
  expect(release).toContain("checkout");
  expect(release).toContain("build revision");
});

test("an unreadable build record names the remedy without printing the contents", () => {
  const dir = scratch();
  for (const file of ["engine.wasm", "landfill.js", "landfill.wasm"]) writeFileSync(join(dir, file), "test");
  for (const value of ['{"test-marker"', "null", "{}"]) {
    for (const file of ["engine.json", "landfill.json"]) writeFileSync(join(dir, file), value);
    const found = problems(repo, dir, { release: true });
    expect(say(found)).toContain("engine.json");
    expect(say(found)).toContain("landfill.json");
    expect(say(found)).not.toContain("test-marker");
    expect(found.map((p) => p.next).join(" ")).toContain("bun run wasm");
    expect(found.map((p) => p.next).join(" ")).toContain("bun run physics");
  }
});

function committedTree() {
  const tree = sourceTree();
  const git = (...a: string[]) => expect(Bun.spawnSync(["git", "-C", tree, ...a], { stderr: "ignore" }).exitCode).toBe(0);
  git("init", "-q");
  git("add", "-A");
  git("-c", "user.name=test", "-c", "user.email=test@invalid", "commit", "-qm", "sources");
  const dir = scratch();
  writeFileSync(join(dir, "engine.wasm"), "x");
  const clean = recordEngine(tree, dir, "test", engineInputs(tree));
  expect(problems(tree, dir, { machine: false, release: true })).toEqual([]);
  return { tree, git, dir, clean };
}

test("a pricing edit during compilation cannot be attributed to the returned module", () => {
  const { tree, git, dir, clean } = committedTree();
  const special = join(tree, "crates/fwaste-cli/src/special.rs");
  writeFileSync(special, readFileSync(special, "utf8") + "\n// changed during build\n");
  git("add", "-A");
  git("-c", "user.name=test", "-c", "user.email=test@invalid", "commit", "-qm", "other rule");
  expect(() => recordEngine(tree, dir, "test", clean)).toThrow(/changed during.*bun run wasm/);
  expect(JSON.parse(readFileSync(join(dir, "engine.json"), "utf8"))).toEqual(clean);
  expect(say(problems(tree, dir, { release: true, machine: false }))).toContain("other sources");
});

test("a later commit with identical decision inputs still passes", () => {
  const { tree, git, dir } = committedTree();
  const before = engineInputs(tree);
  // An unrelated commit leaves the recorded inputs reproducible.
  git("-c", "user.name=test", "-c", "user.email=test@invalid", "commit", "--allow-empty", "-qm", "unrelated");
  expect(recordEngine(tree, dir, "test", before).revision).toBe(before.revision);
  expect(problems(tree, dir, { machine: false, release: true })).toEqual([]);
});

test("a release requires the actual build commit, clean inputs and a named toolchain", () => {
  const { tree, dir, clean } = committedTree();
  for (const change of [{ revision: null }, { revision: "0".repeat(40) }, { uncommitted: ["Cargo.lock"] }, { toolchain: "" }]) {
    writeFileSync(join(dir, "engine.json"), JSON.stringify({ ...clean, ...change }));
    expect(problems(tree, dir, { machine: false, release: true }).length).toBeGreaterThan(0);
  }
  writeFileSync(join(dir, "engine.json"), JSON.stringify(clean));
  expect(problems(tree, dir, { machine: false, release: true })).toEqual([]);
});

test("a release refuses sources with uncommitted changes; an ordinary build only compares them", () => {
  const { tree, git, dir } = committedTree();
  // Changed after the engine was built: both builds say so, and only the release also names it uncommitted.
  const special = join(tree, "crates/fwaste-cli/src/special.rs");
  writeFileSync(special, readFileSync(special, "utf8") + "\n// changed\n");
  expect(say(problems(tree, dir, { machine: false }))).toContain("other sources than these");
  expect(say(problems(tree, dir, { machine: false }))).not.toContain("uncommitted");
  // Rebuilt from the change: the ordinary build is content, the release is not.
  const dirty = recordEngine(tree, dir, "test", engineInputs(tree));
  expect(problems(tree, dir, { machine: false })).toEqual([]);
  const release = say(problems(tree, dir, { machine: false, release: true }));
  expect(release).toContain("uncommitted changes: crates/fwaste-cli/src/special.rs");
  git("add", "-A");
  git("-c", "user.name=test", "-c", "user.email=test@invalid", "commit", "-qm", "changed rule");
  // The tree is now clean. The old revision still cannot supply the new bytes.
  expect(say(problems(tree, dir, { machine: false, release: true }))).toContain("uncommitted");
  writeFileSync(join(dir, "engine.json"), JSON.stringify({ ...dirty, uncommitted: [] }));
  expect(say(problems(tree, dir, { machine: false, release: true }))).toContain("build revision");
  recordEngine(tree, dir, "test", engineInputs(tree));
  expect(problems(tree, dir, { machine: false, release: true })).toEqual([]);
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
