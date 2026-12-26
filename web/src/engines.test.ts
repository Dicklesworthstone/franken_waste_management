import { afterAll, expect, test } from "bun:test";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { brotliCompressSync } from "node:zlib";
import { aerialFiles, checkExtract, fleet, publicExtract, readExtractTables } from "./data";
import { aerialInputs, browserScripts, checkAerial, extractFiles, federal, fontAssets, newOutput, siteAssets, siteTools } from "./release";
import { checkAssets, checkIndex, checkScriptLinks } from "./site-proof";
import { buildDigest, buildTimeout, checkMachineSnapshot, decisionProfile, engineInputs, engineSources, inspectEngines, machineInputs, machineManifest, problems, recordEngine, recordLandfill, sha256, type EngineRecord } from "./engines";
import { compilerOf } from "./landfill-engine";
import { machineCandidate, restoreMachine, selectedMachine, type MachineBuild } from "./machine";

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
// These cases run Git or another Bun process. Their deadlines cover process startup on a busy builder.
const checkoutTest = (name: string, run: () => void) => test(name, run, 120_000);

test("an isolated build never clears or merges a previous destination", () => {
  const parent = scratch();
  const out = join(parent, "new");
  newOutput(out);
  writeFileSync(join(out, "previous"), "important");
  expect(() => newOutput(out)).toThrow(/OUT_DIR/);
  const link = join(parent, "link");
  symlinkSync(out, link);
  expect(() => newOutput(link)).toThrow(/OUT_DIR/);
  expect(readFileSync(join(out, "previous"), "utf8")).toBe("important");
});

test("only named site assets can be copied, even beside cached material", () => {
  const root = scratch();
  mkdirSync(join(root, "static"));
  mkdirSync(join(root, "media/share/plan"), { recursive: true });
  const regular = siteAssets(join(repo, "web"), ["quote"], []);
  for (const [name, bytes] of regular) {
    const dir = name.startsWith("/media/") ? root : join(root, "static");
    writeFileSync(join(dir, name), bytes);
  }
  const publicCard = readFileSync(join(root, "media/share/home.jpg"));
  writeFileSync(join(root, "media/share/plan/first.jpg"), publicCard);
  for (const file of ["static/note.json", "media/review.webp", "media/share/plan/unrelated.jpg", "media/share/plan/another-wide.jpg"]) {
    writeFileSync(join(root, file), "not part of this site");
  }
  const files = siteAssets(root, ["quote"], ["first"]);
  expect([...files.keys()].sort()).toEqual([...regular.keys(), "/media/share/plan/first.jpg"].sort());
  expect(files.get("/media/share/plan/first.jpg")!.equals(publicCard)).toBe(true);
  symlinkSync(join(root, "static/note.json"), join(root, "media/share/plan/second.jpg"));
  expect(() => siteAssets(root, [], ["second"])).toThrow(/regular site asset/);
  expect(() => siteAssets(root, [], ["second"])).not.toThrow("note.json");
  expect(() => siteAssets(root, ["../outside"], [])).toThrow(/Invalid public/);
});

test("the output must contain the original pictures, styles, font bytes and licenses", () => {
  const root = join(repo, "web");
  const assets = siteAssets(root, ["quote"], []);
  const fonts = fontAssets(root);
  expect(fonts.size).toBe(6);
  const names = ["/home.css", "/media/share/home.jpg", "/fonts/inter-latin.woff2", "/fonts/jetbrains-mono-license.txt"];
  const files = new Map(names.map((name) => [name, (assets.get(name) ?? fonts.get(name))!]));
  const out = scratch();
  expect(() => checkAssets(out, files)).toThrow(/Missing regular site asset/);
  for (const [name, bytes] of files) {
    const path = join(out, name);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, bytes);
  }
  const checked = checkAssets(out, files);
  expect(checked.count).toBe(names.length);
  expect(checkAssets(out, new Map([...files].reverse()))).toEqual(checked);
  for (const [name, bytes] of files) {
    writeFileSync(join(out, name), "private file contents");
    expect(() => checkAssets(out, files)).toThrow(`Site asset ${name} differs from its source. Rebuild into a new OUT_DIR.`);
    writeFileSync(join(out, name), bytes);
  }
  writeFileSync(join(out, "media/share/private.txt"), "unlisted");
  expect(() => checkAssets(out, files)).toThrow(/^Unlisted media or font file\. Rebuild into a new OUT_DIR\.$/);
  const linked = scratch();
  symlinkSync(join(out, "fonts"), join(linked, "fonts"));
  expect(() => checkAssets(linked, files)).toThrow(/Missing regular site asset \/fonts\//);
  expect(() => fontAssets(linked)).toThrow(/bun install --frozen-lockfile/);
});

test("a second bundle checks the workers and lazy chunks and refuses extra data without printing its name", async () => {
  const root = join(repo, "web");
  const flight = readFileSync(join(root, "src/models/gull-flight.json"));
  const { scripts, files } = await browserScripts(root, flight);
  const out = scratch();
  const sites = "/assets/twin-0000000001/";
  mkdirSync(join(out, sites), { recursive: true });
  for (const [name, bytes] of files) writeFileSync(join(out, name), bytes);
  const second = await browserScripts(root, flight);
  expect(Object.keys(scripts).sort()).toEqual(["home", "packer", "painter", "quote", "warm"]);
  expect(second.scripts).toEqual(scripts);
  expect(checkAssets(out, second.files, [sites]).count).toBe(files.size);
  const chunk = [...files.keys()].find((name) => !Object.values(scripts).includes(name));
  expect(chunk).toBeDefined();
  for (const name of [...Object.values(scripts), chunk!]) {
    const changed = Buffer.from(files.get(name)!);
    changed[0] = changed[0]! ^ 1;
    writeFileSync(join(out, name), changed);
    expect(() => checkAssets(out, second.files, [sites])).toThrow(`Site asset ${name} differs from its source.`);
    writeFileSync(join(out, name), files.get(name)!);
  }
  writeFileSync(join(out, "assets/private-file.json"), "private bytes");
  expect(() => checkAssets(out, second.files, [sites])).toThrow(/^Unlisted browser asset\. Rebuild into a new OUT_DIR\.$/);
});

test("a crossed worker, catalog or entry point cannot hide behind valid files", async () => {
  const scripts = { home: "/assets/home-abcd.js", quote: "/assets/quote-bcde.js", painter: "/assets/painter-defg.js", warm: "/assets/warm-efgh.js" };
  const site = "/site.js?v=1234567890", catalog = "/assets/refusals-0123456789.json";
  const tags = (entry: string) =>
    `<meta name="fwaste-warm" content="${scripts.warm}"><link rel="modulepreload" href="${entry}"><script type="module" src="${entry}"></script><script type="module" src="${site}"></script>`;
  const home = `${tags(scripts.home)}<meta name="fwaste-painter" content="${scripts.painter}"><div data-wall="${catalog}"></div>`;
  const quote = tags(scripts.quote);
  await checkScriptLinks(home, quote, scripts, site, catalog);
  for (const address of [scripts.home, scripts.painter, scripts.warm, site, catalog]) {
    await expect(checkScriptLinks(home.replace(address, scripts.quote), quote, scripts, site, catalog)).rejects.toThrow(/home page/);
  }
  // A page that names no worker for the engine's first call, or two.
  const unwarmed = quote.replace(/<meta name="fwaste-warm"[^>]*>/, "");
  const twice = `<meta name="fwaste-warm" content="${scripts.warm}">${quote}`;
  for (const wrong of [tags(scripts.home), quote.replace("module", "other"), quote + '<script src="/another.js"></script>', "", unwarmed, twice, quote.replace(scripts.warm, scripts.painter)]) {
    await expect(checkScriptLinks(home, wrong, scripts, site, catalog)).rejects.toThrow(/quote page/);
  }
});

test("the build uses installed packages at the versions selected by the lockfile", () => {
  const web = join(repo, "web");
  const { record, indexer } = siteTools(web);
  expect(record.lock).toBe(sha256(readFileSync(join(web, "bun.lock"))));
  expect(record.indexer).toBe(sha256(readFileSync(indexer)));
  const root = scratch();
  const version = record.versions.pagefind!;
  const entry = join(root, "pagefind/pagefind-entry.json");
  mkdirSync(dirname(entry));
  expect(() => checkIndex(root, version)).toThrow(/Pagefind index/);
  writeFileSync(entry, JSON.stringify({ version }));
  checkIndex(root, version);
  expect(() => checkIndex(root, "0.0.0")).toThrow(/Pagefind index/);
  writeFileSync(entry, "private malformed input");
  expect(() => checkIndex(root, version)).toThrow(/^Missing or mismatched Pagefind index\. Rebuild into a new OUT_DIR\.$/);
  const lock = readFileSync(join(web, "bun.lock"), "utf8");
  cpSync(join(web, "package.json"), join(root, "package.json"));
  writeFileSync(join(root, "bun.lock"), lock);
  expect(() => siteTools(root)).toThrow(/bun install --frozen-lockfile/);
  symlinkSync(join(web, "node_modules"), join(root, "node_modules"));
  expect(siteTools(root).record).toEqual(record);
  const manifest = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
  const versions = { ...manifest.dependencies, ...manifest.devDependencies, ...record.versions };
  for (const name of Object.keys(versions)) {
    const resolved = JSON.stringify(name + "@" + versions[name]);
    expect(lock).toContain(resolved);
    writeFileSync(join(root, "bun.lock"), lock.replace(resolved, JSON.stringify(name + "@0.0.0")));
    expect(() => siteTools(root)).toThrow(/bun install --frozen-lockfile/);
  }
  writeFileSync(join(root, "bun.lock"), "private malformed input");
  expect(() => siteTools(root)).not.toThrow("private malformed input");
  expect(() => siteTools(root)).toThrow(/bun install --frozen-lockfile/);
});

test("a bounded queue wait is added once, using the setting read by RCH", () => {
  const wait = { RCH_DAEMON_WAIT_RESPONSE_TIMEOUT_SECS: " 21000 " };
  expect(buildTimeout(600_000, {})).toBe(600_000);
  expect(buildTimeout(600_000, wait)).toBe(21_600_000);
  expect(buildTimeout(600_000, { ...wait, RCH_DAEMON_RESPONSE_TIMEOUT_SECS: "60" })).toBe(660_000);
  for (const bad of ["", "0", "-1", "100s", "1e6", "1.5", "0x40"]) {
    expect(buildTimeout(600_000, { ...wait, RCH_DAEMON_RESPONSE_TIMEOUT_SECS: bad })).toBe(21_600_000);
  }
  expect(() => buildTimeout(600_000, { RCH_DAEMON_RESPONSE_TIMEOUT_SECS: "2147483" })).toThrow(/Shorten RCH/);
});

test("the digest binds paths, source bytes and the toolchain in a stable order", () => {
  const key = (sources: Record<string, string>, compiler = "a") => buildDigest({ sources }, compiler);
  const base = key({ x: "1", y: "2" });
  expect(base).toMatch(/^[a-f0-9]{64}$/);
  expect(decisionProfile).toContain("-Ztrim-paths");
  expect(decisionProfile).toContain("profile.release.trim-paths=true");
  const files = [["x", "1"], ["y", "2"]];
  const identity = (profile: readonly string[]) => sha256(JSON.stringify(["fwaste.site_engine.v2", "wasm32-wasip1", "a", profile, files]));
  expect(base).toBe(identity(decisionProfile));
  expect(base).not.toBe(identity(decisionProfile.map((arg) => arg.replace("trim-paths=true", "trim-paths=false"))));
  expect(base).not.toBe(sha256(JSON.stringify(["fwaste.site_engine.v1", "wasm32-wasip1", "a", files])));
  expect(key({ y: "2", x: "1" })).toBe(base);
  expect(key({ x: "1", y: "2" }, "b")).not.toBe(base);
  expect(key({ x: "1", y: "3" })).not.toBe(base);
  expect(key({ x: "1", z: "2" })).not.toBe(base);
  expect(key({ y: "2" })).not.toBe(base);
});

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
  expect(() => checkExtract(dir, "write")).not.toThrow();
  writeFileSync(join(dir, "flown.json.br"), "");
  expect(() => checkExtract(dir)).not.toThrow();
  writeFileSync(join(dir, "unlisted-diagnostic.txt"), "");
  expect(() => checkExtract(dir)).toThrow(/four/);
  expect(() => checkExtract(dir)).not.toThrow(/unlisted-diagnostic/);
  expect(() => checkExtract(dir, "write")).toThrow(/four/);
  expect(() => checkExtract(dir, "write")).not.toThrow(/unlisted-diagnostic/);
  const crossed = scratch();
  symlinkSync(join(dir, "unlisted-diagnostic.txt"), join(crossed, "rain.bin.br"));
  expect(() => checkExtract(crossed, "write")).toThrow(/four/);
  expect(() => checkExtract(crossed, "write")).not.toThrow(/unlisted-diagnostic/);
});

test("a malformed compressed table names the public file and remedy without quoting input", () => {
  const valid = brotliCompressSync(Buffer.from("{}"));
  const bytes = { "fleet.json.br": valid, "flown.json.br": valid };
  const malformed = brotliCompressSync(Buffer.from('{"sites":[PRIVATEEXTRACTMARKER]}'));
  for (const file of ["fleet.json.br", "flown.json.br"] as const) {
    const input = { ...bytes, [file]: malformed };
    expect(() => readExtractTables(input)).toThrow(`web/data/${file}`);
    expect(() => readExtractTables(input)).toThrow("bun src/extract.ts");
    expect(() => readExtractTables(input)).not.toThrow("PRIVATEEXTRACTMARKER");
  }
});

test("a regular, well-formed file under an allowed name still needs the reviewed bytes", () => {
  const dir = scratch();
  const good = publicExtract(join(repo, "web", "data"));
  for (const file of extractFiles) writeFileSync(join(dir, file), good[file]);
  const before = publicExtract(dir);
  for (const file of extractFiles) {
    expect(new Bun.CryptoHasher("sha256").update(before[file]).digest("hex")).toBe(federal[file]);
    const path = join(dir, file);
    const changed = Buffer.from(good[file]);
    for (const offset of [0, Math.floor(changed.length / 2), changed.length - 1]) {
      changed[offset] = changed[offset]! ^ 1;
      writeFileSync(path, changed);
      expect(() => publicExtract(dir)).toThrow(`Unreviewed bytes for web/data/${file}`);
      changed[offset] = changed[offset]! ^ 1;
    }
    writeFileSync(path, brotliCompressSync(Buffer.from('{"sites":[],"extra":"PRIVATEEXTRACTMARKER"}')));
    expect(() => checkExtract(dir)).not.toThrow();
    expect(() => publicExtract(dir)).toThrow("Unreviewed bytes");
    expect(() => publicExtract(dir)).not.toThrow("PRIVATEEXTRACTMARKER");
    writeFileSync(path, good[file]);
    expect(before[file].equals(good[file])).toBe(true);
  }
  expect(publicExtract(dir)["fleet.json.br"].equals(before["fleet.json.br"])).toBe(true);
});

test("a level map needs no photos, but an explicit aerial selection cannot silently fall back", () => {
  const empty = aerialInputs(scratch(), []);
  expect(empty.record).toBeNull();
  expect(empty.url).toBe("");
  checkAerial(empty.record);
  for (const pin of ["", "missing", "aa".repeat(32)]) expect(() => checkAerial(empty.record, pin)).toThrow(/--aerial/);
});

test("the aerial selection covers sorted names and bytes, including changes between preflight and copy", () => {
  const dir = scratch();
  const files = ["nation.json", "nation.ground", "nation.webp"];
  for (const name of files) writeFileSync(join(dir, name), name);
  const set = aerialInputs(dir, aerialFiles(dir));
  const pin = sha256(JSON.stringify([...files].sort().map((name) => [name, sha256(name)])));
  expect(set.record).toEqual({ count: 3, sha256: pin });
  expect(aerialInputs(dir, [...files].reverse()).url).toBe(set.url);
  expect(() => checkAerial(set.record)).toThrow(/FWASTE_AERIAL_SHA256/);
  checkAerial(set.record, pin);
  expect(() => checkAerial(aerialInputs(dir, files.slice(1)).record, pin)).toThrow(/aerial/);
  expect(() => set.bytes("unlisted")).toThrow(/^Unlisted aerial input/);
  for (const name of files) {
    expect(set.bytes(name).toString()).toBe(name);
    writeFileSync(join(dir, name), "PRIVATEINPUT");
    const changed = aerialInputs(dir, aerialFiles(dir));
    expect(changed.url).not.toBe(set.url);
    expect(() => checkAerial(changed.record, pin)).toThrow(/aerial/);
    expect(() => checkAerial(changed.record, pin)).not.toThrow("PRIVATEINPUT");
    expect(() => set.bytes(name)).toThrow(/^Aerial input changed/);
    writeFileSync(join(dir, name), name);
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

checkoutTest("a decision engine matches its record until it, or a source it was built from, changes", () => {
  const dir = scratch();
  writeFileSync(join(dir, "engine.wasm"), "not really an engine");
  const missing = problems(repo, dir, { machine: false });
  expect(say(missing)).toContain("no record");
  expect(missing[0]!.next).toContain("bun run wasm");

  recordEngine(repo, dir, "test", engineInputs(repo));
  expect(problems(repo, dir, { machine: false })).toEqual([]);

  const { decision } = inspectEngines(repo, dir, { machine: false });
  writeFileSync(join(dir, "engine.wasm"), "another engine");
  expect(decision?.bytes.toString()).toBe("not really an engine");
  expect(decision?.record.engine.sha256).toBe(sha256("not really an engine"));
  expect(inspectEngines(repo, dir, { machine: false }).decision).toBeUndefined();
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

checkoutTest("the compactor comparison and the machine build honor an explicit missing checkout", () => {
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

checkoutTest("the machine's script and module must be the pair recorded together", () => {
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

checkoutTest("replacing the machine and its local record cannot select a new release", () => {
  const dir = scratch();
  writeFileSync(join(dir, "engine.wasm"), "x");
  recordEngine(repo, dir, "test", engineInputs(repo));
  writeFileSync(join(dir, "landfill.js"), "throw Error('unreviewed script')");
  writeFileSync(join(dir, "landfill.wasm"), "unreviewed module");
  recordLandfill(dir, { revision: null, uncommitted: null, note: "private build note" }, {});
  expect(problems(repo, dir)).toEqual([]);
  const found = problems(repo, dir, { release: true });
  expect(say(found)).toContain("machine release pin");
  expect(say(found)).not.toContain("private build note");
});

checkoutTest("the quote preflight can run with only the web modules declared by BD-238", () => {
  const dir = scratch();
  for (const file of ["engines.ts", "wasm.ts", "wasi.ts"]) cpSync(join(import.meta.dir, file), join(dir, file));
  const p = Bun.spawnSync([process.execPath, "-e",
    'import { problems } from "./engines"; console.log(JSON.stringify(problems(".", ".", { machine: false })))'], {
    cwd: dir, timeout: 30_000,
  });
  expect(p.exitCode).toBe(0);
  expect(JSON.parse(p.stdout.toString())).toEqual([
    { what: "engine/engine.wasm is missing", next: "rebuild it with `bun run wasm`, which also writes engine/engine.json" },
  ]);
});

// Inert bytes exercise selection and restore without executing a candidate or
// needing ignored files in a fresh checkout. The release build runs all flights.
function localMachine() {
  const dir = scratch();
  const flight = join(dir, "flight.json");
  writeFileSync(flight, "[]");
  writeFileSync(join(dir, "landfill.js"), "throw Error('never run this')");
  writeFileSync(join(dir, "landfill.wasm"), "module");
  const source = { revision: "ab".repeat(20), uncommitted: false, note: "private build note" };
  const tools = { "wasm-bindgen": "wasm-bindgen 0.2.128", "wasm-opt": "wasm-opt version 125" };
  const build: MachineBuild = { target: "wasm32-unknown-unknown", raw: sha256("input"), beforeOptimization: sha256("middle"),
    compiler: "rustc 1.99.0-nightly (3659db0d3 2026-07-05)", sourceTree: "cd".repeat(20), cargoLock: sha256("lock") };
  const record = recordLandfill(dir, source, tools, build);
  const { selection } = machineCandidate(dir, flight);
  return { dir, record, flight, selection, source, tools, build };
}

test("a reviewed pin covers both files, the flight table and every reported build input", () => {
  const { dir, record, flight, selection, source, tools, build } = localMachine();
  const check = () => selectedMachine(dir, flight, selection.pin);
  expect(check().selection).toEqual(selection);
  expect(selection.sourceReceipt).toBeNull();
  expect(() => selectedMachine(dir, flight, "")).toThrow(/release pin/);
  for (const replacement of [
    { source: { ...source, revision: "ef".repeat(20) } },
    { tools: { ...tools, "wasm-bindgen": "wasm-bindgen 0.2.127" } },
    { tools: { ...tools, "wasm-opt": "wasm-opt version 124" } },
    ...["raw", "beforeOptimization", "compiler", "sourceTree", "cargoLock"].map((key) =>
      ({ build: { ...build, [key]: key === "compiler" ? null : sha256("other") } })),
  ]) {
    writeFileSync(join(dir, "landfill.json"), JSON.stringify({ ...record, ...replacement }));
    expect(check).toThrow(/release pin/);
  }
  for (const name of ["landfill.js", "landfill.wasm", "flight.json"]) {
    const file = join(dir, name);
    const original = readFileSync(file);
    writeFileSync(file, "replaced");
    recordLandfill(dir, source, tools, build);
    expect(check).toThrow(/release pin/);
    writeFileSync(file, original);
  }
  recordLandfill(dir, { ...source, uncommitted: true }, tools, { ...build, sourceTree: null });
  const dirty = machineCandidate(dir, flight);
  expect(() => selectedMachine(dir, flight, dirty.selection.pin)).toThrow(/uncommitted/);
});

test("restoring a reviewed pair leaves existing files alone and keeps local notes out of the record", () => {
  const { dir, record, flight, selection } = localMachine();
  const destination = scratch();
  writeFileSync(join(destination, "engine.wasm"), "decision");
  writeFileSync(join(dir, "landfill.json"), JSON.stringify({ ...record, workspace: "private checkout" }));
  expect(restoreMachine(dir, destination, flight, selection.pin)).toEqual(selection);
  expect(selectedMachine(destination, flight, selection.pin).selection).toEqual(selection);
  const restored = readFileSync(join(destination, "landfill.json"), "utf8");
  expect(restored).not.toContain("private");
  expect(JSON.parse(restored).built).toBeNull();
  expect(readFileSync(join(destination, "engine.wasm"), "utf8")).toBe("decision");
  expect(() => restoreMachine(dir, destination, flight, selection.pin)).toThrow(/existing/);
  const previous = scratch();
  symlinkSync(join(dir, "landfill.wasm"), join(previous, "landfill.wasm"));
  expect(() => restoreMachine(dir, previous, flight, selection.pin)).toThrow(/existing/);
  expect(existsSync(join(previous, "landfill.js"))).toBe(false);
  const missing = join(previous, "fresh");
  expect(() => restoreMachine(dir, missing, flight, sha256("unreviewed"))).toThrow(/release pin/);
  expect(existsSync(missing)).toBe(false);
  const linked = join(previous, "flight");
  symlinkSync(flight, linked);
  expect(() => restoreMachine(dir, missing, linked, selection.pin)).toThrow(/regular file/);
  expect(existsSync(missing)).toBe(false);
});

test("untrusted build details cannot become public machine metadata", () => {
  const { dir, record, flight, tools, build } = localMachine();
  for (const change of [
    { tools: { ...tools, "wasm-bindgen": "wasm-opt version 125" } },
    { tools: { ...tools, "wasm-opt": "private details" } },
    { source: { revision: null, uncommitted: false } },
    { build: { ...build, compiler: "rustc from private checkout" } },
    { build: { ...build, cargoLock: "private details" } },
    { build: { ...build, target: "wasm32-wasip1" } },
  ]) {
    writeFileSync(join(dir, "landfill.json"), JSON.stringify({ ...record, ...change }));
    expect(() => machineCandidate(dir, flight)).toThrow(/^missing fields or unreadable engine\/landfill\.json$/);
  }
});

test("read rustc only from the recognized producer section, never from module text", () => {
  const name = "1.99.0-nightly (3659db0d3 2026-07-05)";
  const module = (section: string, contents: string) => {
    const payload = Buffer.from(String.fromCharCode(section.length) + section + contents);
    expect(payload.length).toBeLessThan(128);
    return Buffer.concat([Buffer.from([0, 97, 115, 109, 1, 0, 0, 0, 0, payload.length]), payload]);
  };
  const data = "\x02\x08language\x01\x04Rust\x00\x0cprocessed-by\x01\x05rustc" + String.fromCharCode(name.length) + name;
  expect(compilerOf(module("producers", data))).toBe("rustc " + name);
  expect(compilerOf(module("unrelated", data))).toBeNull();
  expect(compilerOf(module("producers", data.slice(0, -1)))).toBeNull();
  expect(compilerOf(module("producers", data + "private details"))).toBeNull();
});

checkoutTest("a source export with no Git history can be previewed but cannot prove a release", () => {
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

// These tests use inert bytes to isolate the Git and file checks. The full release check
// must still reject them. engine.test.ts checks the compiled module itself.
function expectCleanRecord(tree: string, dir: string) {
  expect(problems(tree, dir, { machine: false, release: true })).toEqual([
    { what: "the decision engine lacks a matching WASI build record", next: "rebuild it with `bun run wasm`, which also writes engine/engine.json" },
  ]);
}

function committedTree() {
  const tree = sourceTree();
  const git = (...a: string[]) => expect(Bun.spawnSync(["git", "-C", tree, ...a], { stderr: "ignore", timeout: 30_000 }).exitCode).toBe(0);
  git("init", "-q");
  git("add", "-A");
  git("-c", "user.name=test", "-c", "user.email=test@invalid", "commit", "-qm", "sources");
  const dir = scratch();
  writeFileSync(join(dir, "engine.wasm"), "x");
  const clean = recordEngine(tree, dir, "test", engineInputs(tree));
  expectCleanRecord(tree, dir);
  return { tree, git, dir, clean };
}

checkoutTest("the machine tree must supply the manifest and locked graph, including ignored files", () => {
  const { tree, git } = committedTree();
  const dir = join(tree, dirname(machineManifest));
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(tree, machineManifest), "[workspace]\n");
  writeFileSync(join(tree, "rust-toolchain.toml"), '[toolchain]\nchannel = "nightly-2026-07-06"\n');
  writeFileSync(join(dir, "Cargo.lock"), "version = 4\n");
  writeFileSync(join(dir, ".gitignore"), "Cargo.lock\n");
  git("add", "-A");
  git("-c", "user.name=test", "-c", "user.email=test@invalid", "commit", "-qm", "manifest");
  expect(machineInputs(tree)).toMatchObject({ uncommitted: true, sourceTree: null, cargoLock: sha256("version = 4\n") });
  git("add", "-f", "--", join(dir, "Cargo.lock"));
  git("-c", "user.name=test", "-c", "user.email=test@invalid", "commit", "-qm", "locked");
  const tracked = machineInputs(tree);
  expect(tracked.uncommitted).toBe(false);
  expect(tracked.sourceTree).toMatch(/^(?:[0-9a-f]{40}|[0-9a-f]{64})$/);
  writeFileSync(join(dir, "Cargo.lock"), "version = 3\n");
  expect(machineInputs(tree)).toMatchObject({ revision: tracked.revision, uncommitted: true, sourceTree: null, cargoLock: sha256("version = 3\n") });
  const receipt = { revision: tracked.revision!, sourceTree: tracked.sourceTree!, cargoLock: tracked.cargoLock, toolchain: "nightly-2026-07-06" };
  expect(checkMachineSnapshot(tree, receipt)).toEqual(receipt);
  expect(() => checkMachineSnapshot(tree, { ...receipt, sourceTree: "ab".repeat(20) })).toThrow(/machine tree/);
  expect(() => checkMachineSnapshot(tree, { ...receipt, cargoLock: sha256("version = 3\n") })).toThrow(/lockfile/);
  expect(() => checkMachineSnapshot(tree, { ...receipt, toolchain: "stable" })).toThrow(/toolchain/);
  expect(readFileSync(join(dir, "Cargo.lock"), "utf8")).toBe("version = 3\n");
});

checkoutTest("a false build record cannot vouch for an unrelated module or replace a previous pair", () => {
  const { tree, dir, clean } = committedTree();
  const inputs = buildDigest(clean, clean.toolchain);
  const beforeOptimization = "9".repeat(64);
  const optimizer = "wasm-opt test fixture";
  const forged = { ...clean, build: { target: "wasm32-wasip1", profile: decisionProfile, inputs, optimizer, beforeOptimization } };
  for (const profile of [
    undefined,
    ["-Ztrim-paths"],
    [...decisionProfile, "--verbose"],
    [...decisionProfile].reverse(),
    decisionProfile.map((arg) => arg.replace("trim-paths=true", "trim-paths=false")),
  ]) {
    writeFileSync(join(dir, "engine.json"), JSON.stringify({ ...forged, build: { ...forged.build, profile } }));
    // The quote comparison uses this check without requiring Git metadata from the builder.
    expect(say(problems(tree, dir, { machine: false }))).toContain("lacks a matching WASI build record");
    expect(say(problems(tree, dir, { machine: false, release: true }))).toContain("lacks a matching WASI build record");
  }
  writeFileSync(join(dir, "engine.json"), JSON.stringify(forged));
  expect(problems(tree, dir, { machine: false })).toEqual([]);
  expect(say(problems(tree, dir, { machine: false, release: true }))).toContain("does not confirm");
  const bytes = Uint8Array.of(0, 97, 115, 109, 1, 0, 0, 0);
  expect(() => recordEngine(tree, dir, "test", clean, { bytes, optimizer, beforeOptimization })).toThrow(/returned module/);
  expect(readFileSync(join(dir, "engine.wasm"), "utf8")).toBe("x");
  expect(JSON.parse(readFileSync(join(dir, "engine.json"), "utf8"))).toEqual(forged);
});

checkoutTest("a pricing edit during compilation cannot be attributed to the returned module", () => {
  const { tree, git, dir, clean } = committedTree();
  const special = join(tree, "crates/fwaste-cli/src/special.rs");
  writeFileSync(special, readFileSync(special, "utf8") + "\n// changed during build\n");
  git("add", "-A");
  git("-c", "user.name=test", "-c", "user.email=test@invalid", "commit", "-qm", "other rule");
  expect(() => recordEngine(tree, dir, "test", clean)).toThrow(/changed during.*bun run wasm/);
  expect(JSON.parse(readFileSync(join(dir, "engine.json"), "utf8"))).toEqual(clean);
  expect(say(problems(tree, dir, { release: true, machine: false }))).toContain("other sources");
});

checkoutTest("a later commit with identical decision inputs still passes", () => {
  const { tree, git, dir } = committedTree();
  const before = engineInputs(tree);
  // An unrelated commit leaves the recorded inputs reproducible.
  git("-c", "user.name=test", "-c", "user.email=test@invalid", "commit", "--allow-empty", "-qm", "unrelated");
  expect(recordEngine(tree, dir, "test", before).revision).toBe(before.revision);
  expectCleanRecord(tree, dir);
});

checkoutTest("a release requires the actual build commit, clean inputs and a named toolchain", () => {
  const { tree, dir, clean } = committedTree();
  for (const change of [{ revision: null }, { revision: "0".repeat(40) }, { uncommitted: ["Cargo.lock"] }, { toolchain: "" }]) {
    writeFileSync(join(dir, "engine.json"), JSON.stringify({ ...clean, ...change }));
    const found = problems(tree, dir, { machine: false, release: true });
    expect(found.length).toBeGreaterThan(0);
    expect(say(found)).toContain("revision" in change ? "build revision" : "uncommitted" in change ? "uncommitted" : "toolchain");
  }
  writeFileSync(join(dir, "engine.json"), JSON.stringify(clean));
  expectCleanRecord(tree, dir);
});

checkoutTest("a release refuses sources with uncommitted changes; an ordinary build only compares them", () => {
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
  expectCleanRecord(tree, dir);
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
