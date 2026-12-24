/**
 * What the two engines in engine/ were built from, so that a build can tell the engines it was meant to publish from a
 * stale, crossed or unknown pair.
 *
 *   engine/engine.json    written by `bun run wasm`: the decision engine's digest, and the digest of every FrankenWaste
 *                         file it compiles (found from its crate's path dependencies, `#[path]` modules and include_str!s)
 *   engine/landfill.json  written by `bun run physics`: landfill.js and landfill.wasm, which wasm-bindgen made as a pair,
 *                         by digest, with the FrankenSim revision and the tools they came from
 *
 * The build reports what doesn't match (`problems`) and goes on. A release build (FWASTE_RELEASE=1, as in
 * `bun run deploy`) stops instead, and also refuses sources with uncommitted changes, which no one could rebuild.
 *
 *   bun src/engines.ts                       check, as the build does
 *   bun src/engines.ts admit-landfill NOTE   record the machine's engine as it stands, with a note of where it came from
 *   bun src/engines.ts machine-pin           inspect a proposed machine selection without executing JavaScript
 *   bun src/engines.ts restore-landfill DIR  restore a previously selected machine into a fresh checkout
 *   bun src/engines.ts check-landfill-source check the historical RCH snapshot without changing checkouts
 */
import { Buffer } from "node:buffer";
import { existsSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, normalize, relative, resolve } from "node:path";
import type { LandfillRecord, Machine, MachineReceipt } from "./machine";

export type { LandfillRecord };
export const sha256 = (bytes: Uint8Array | string) => new Bun.CryptoHasher("sha256").update(bytes).digest("hex");

// BD-238 admits only the decision engine and WASI adapter. A machine-free
// comparison must work without loading any of the website's other modules.
const machineChecks = () => require("./machine") as typeof import("./machine");

/** Leave the compiler its full budget after waiting for a worker. RCH reads the global setting first. */
export function buildTimeout(compileMs: number, env: Record<string, string | undefined> = process.env): number {
  for (const key of ["RCH_DAEMON_RESPONSE_TIMEOUT_SECS", "RCH_DAEMON_WAIT_RESPONSE_TIMEOUT_SECS"]) {
    const value = env[key]?.trim();
    if (!value || !/^\+?\d+$/.test(value) || Number(value) === 0) continue;
    const total = compileMs + Number(value) * 1000;
    if (!Number.isSafeInteger(total) || total > 2_147_483_647) throw Error(`Shorten ${key} to fit the build timer.`);
    return total;
  }
  return compileMs;
}

/** The build and the model comparison must consult the same checkout. */
export const frankensim = resolve(process.env.FRANKENSIM ?? resolve(import.meta.dir, "../../../frankensim"));
export const machineManifest = "apps/landfill/engine-landfill/Cargo.toml";
const machineLock = join(dirname(machineManifest), "Cargo.lock");
export function checkMachineSource() {
  if (!statSync(join(frankensim, machineManifest), { throwIfNoEntry: false })?.isFile())
    throw Error(`The machine source is missing. Set FRANKENSIM to a checkout containing ${machineManifest}.`);
}

/** The decision engine's record. */
export interface EngineRecord {
  engine: { file: "engine.wasm"; sha256: string };
  build?: { target: "wasm32-wasip1"; profile: readonly string[]; inputs: string; optimizer: string; beforeOptimization: string };
  /** Every source file, from the repository's root, with its digest. */
  sources: Record<string, string>;
  toolchain: string;
  /** The commit checked out when it was built, and the sources that differed from it then. */
  revision: string | null;
  uncommitted: string[];
  built: string;
}
/** The files a crate brings into a build of it: its manifest and everything under src/. */
function crateFiles(repo: string, crate: string): string[] {
  const files = [`${crate}/Cargo.toml`];
  if (existsSync(join(repo, crate, "src"))) for (const f of new Bun.Glob("**/*").scanSync({ cwd: join(repo, crate, "src") })) files.push(`${crate}/src/${f}`);
  if (existsSync(join(repo, crate, "build.rs"))) files.push(`${crate}/build.rs`);
  return files;
}
/** Path dependencies in a manifest, as crate directories from the repository's root. */
function pathDependencies(repo: string, crate: string, workspace: Record<string, { path?: string }>): string[] {
  const manifest = Bun.TOML.parse(readFileSync(join(repo, crate, "Cargo.toml"), "utf8")) as Record<string, unknown>;
  const out: string[] = [];
  for (const table of ["dependencies", "dev-dependencies", "build-dependencies"]) {
    for (const [name, spec] of Object.entries((manifest[table] ?? {}) as Record<string, unknown>)) {
      if (typeof spec !== "object" || !spec) continue;
      const s = spec as { path?: string; workspace?: boolean };
      if (s.path) out.push(normalize(join(crate, s.path)));
      else if (s.workspace && workspace[name]?.path) out.push(normalize(workspace[name].path!));
    }
  }
  return out;
}
const pulledIn = /#\[path\s*=\s*"([^"]+)"\]|include_(?:str|bytes)!\s*\(\s*"([^"]+)"\s*\)|include!\s*\(\s*"([^"]+)"\s*\)/g;

/**
 * Every file the decision engine is compiled from, from the repository's root and sorted: the site_engine example, the
 * crates it depends on by path (with their own), the files they pull in by `#[path]` or include_str!, and the
 * workspace's manifest and lock file.
 */
export function engineSources(repo: string): string[] {
  const root = Bun.TOML.parse(readFileSync(join(repo, "Cargo.toml"), "utf8")) as { workspace?: { dependencies?: Record<string, { path?: string }> } };
  const workspace = root.workspace?.dependencies ?? {};
  const files = new Set<string>(["Cargo.toml", "Cargo.lock", "crates/fwaste-verify/examples/site_engine.rs"]);
  const crates = new Set<string>();
  const queue = ["crates/fwaste-verify"];
  while (queue.length) {
    const crate = queue.pop()!;
    if (crates.has(crate)) continue;
    crates.add(crate);
    for (const f of crateFiles(repo, crate)) files.add(f);
    queue.push(...pathDependencies(repo, crate, workspace));
  }
  // Modules and texts named by path, followed into the files they name.
  const read = new Set<string>();
  for (let more = true; more; ) {
    more = false;
    for (const f of [...files]) {
      if (!f.endsWith(".rs") || read.has(f)) continue;
      read.add(f);
      const text = readFileSync(join(repo, f), "utf8");
      for (const m of text.matchAll(pulledIn)) {
        const named = relative(repo, resolve(repo, dirname(f), (m[1] ?? m[2] ?? m[3])!));
        if (!files.has(named)) {
          files.add(named);
          more = true;
        }
      }
    }
  }
  return [...files].sort();
}

function git(repo: string, ...args: string[]): string | null {
  if (!Bun.which("git")) return null;
  const p = Bun.spawnSync(["git", "--no-optional-locks", "--no-replace-objects", "--literal-pathspecs", "-C", repo, ...args], {
    timeout: 30_000,
    stderr: "ignore",
    env: { ...process.env, GIT_NO_LAZY_FETCH: "1" },
  });
  return p.exitCode === 0 ? p.stdout.toString() : null;
}

/** An export inside a parent checkout must never inherit that parent's revision. */
function gitState(repo: string, files: string[]): { revision: string | null; uncommitted: string[] | null } {
  const head = git(repo, "rev-parse", "--show-prefix", "--verify", "HEAD^{commit}");
  if (!head?.startsWith("\n")) return { revision: null, uncommitted: null };
  const status = git(repo, "status", "--porcelain", "-z", "--no-renames", "--untracked-files=all", "--ignored", "--", ...files);
  if (status === null) return { revision: null, uncommitted: null };
  const uncommitted = status
    .split("\0")
    .filter(Boolean)
    .map((l) => l.slice(3));
  return { revision: head.trim(), uncommitted };
}

/** Compare the raw bytes with the blobs at the build commit. A later unrelated commit is fine. */
function matchesRevision(repo: string, files: string[], revision: string | null): boolean {
  if (typeof revision !== "string" || !/^(?:[a-f0-9]{40}|[a-f0-9]{64})$/.test(revision)) return false;
  const tree = git(repo, "ls-tree", "-z", revision + "^{commit}", "--", ...files);
  if (!tree) return false;
  const blobs = new Map<string, string>();
  for (const entry of tree.split("\0")) {
    const match = /^100[0-7]{3} blob ([a-f0-9]+)\t(.+)$/s.exec(entry);
    if (match) blobs.set(match[2]!, match[1]!);
  }
  // Without -w, hash-object reads each file and prints its id without writing to the repository.
  const ids = git(repo, "hash-object", "--no-filters", "--", ...files)?.trim().split("\n");
  return ids?.length === files.length && files.every((file, i) => blobs.get(file) === ids[i]);
}

type EngineInputs = Pick<EngineRecord, "sources" | "revision" | "uncommitted">;

// Keep the arguments in the input digest and the actual Cargo invocation together.
// Even stripped release binaries can retain absolute paths in panic locations.
export const decisionProfile = Object.freeze([
  "-Ztrim-paths",
  ...["lto=true", "codegen-units=1", 'panic="abort"', "strip=true", "trim-paths=true"].flatMap((setting) => ["--config", `profile.release.${setting}`]),
]);

/** Exclude commit metadata. Unrelated commits can land while the build is in the queue. */
export function buildDigest({ sources }: Pick<EngineInputs, "sources">, toolchain: string): string {
  const files = Object.keys(sources).sort().map((file) => [file, sources[file]]);
  return sha256(JSON.stringify(["fwaste.site_engine.v2", "wasm32-wasip1", toolchain, decisionProfile, files]));
}

// Check the bytes that would reach the browser, including any custom sections.
// Never print a machine path or the surrounding bytes in a diagnostic.
function containsBuildPath(bytes: Uint8Array): boolean {
  const data = Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  return ["rch-cargo-cache-", "/.rustup/toolchains/", "/.cargo/registry/", "/Users/", "/home/"].some((path) => data.includes(path));
}

/** Run the same WASI entry point as the site, with no files and a bounded lifetime. */
export function checkModule(bytes: Uint8Array, expected: string) {
  if (containsBuildPath(bytes)) throw Error("The decision module contains a build path. Run `bun run wasm` with the pinned nightly toolchain.");
  const p = Bun.spawnSync([process.execPath, import.meta.path, "read-inputs"], {
    stdin: bytes,
    stdout: "pipe",
    stderr: "pipe",
    timeout: 30_000,
  });
  if (p.exitCode !== 0 || p.stdout.toString() !== expected || !/^[a-f0-9]{64}$/.test(expected))
    throw Error("The returned module does not identify the requested sources and toolchain. Run `bun run wasm` with a worker that returns the compiled example.");
}

/** Capture these before submitting the build. An unrelated commit can land while it is queued. */
export function engineInputs(repo: string): EngineInputs {
  const files = engineSources(repo);
  const state = gitState(repo, files);
  return {
    sources: Object.fromEntries(files.map((f) => [f, sha256(readFileSync(join(repo, f)))])),
    revision: state.revision,
    uncommitted: state.uncommitted ?? [],
  };
}

/** Never stamp the output with a different checkout's inputs when the compiler returns. */
export function recordEngine(
  repo: string,
  engineDir: string,
  toolchain: string,
  inputs: EngineInputs,
  candidate?: { bytes: Uint8Array; optimizer: string; beforeOptimization: string },
): EngineRecord {
  const digest = buildDigest(inputs, toolchain);
  if (candidate) checkModule(candidate.bytes, digest);
  const now = engineSources(repo);
  if (now.length !== Object.keys(inputs.sources).length || now.some((f) => inputs.sources[f] !== sha256(readFileSync(join(repo, f)))))
    throw Error("The decision engine's sources changed during the build. Wait for a stable checkout and retry `bun run wasm`.");
  const file = join(engineDir, "engine.wasm");
  const record: EngineRecord = {
    engine: { file: "engine.wasm", sha256: sha256(candidate?.bytes ?? readFileSync(file)) },
    sources: inputs.sources,
    toolchain,
    revision: inputs.revision,
    uncommitted: inputs.uncommitted,
    built: new Date().toISOString(),
  };
  if (candidate) {
    record.build = { target: "wasm32-wasip1", profile: decisionProfile, inputs: digest, optimizer: candidate.optimizer, beforeOptimization: candidate.beforeOptimization };
    writeFileSync(file, candidate.bytes);
  }
  writeFileSync(join(engineDir, "engine.json"), JSON.stringify(record, null, 1) + "\n");
  return record;
}

/** Read objects directly. Today's checkout can have a different graph and lockfile. */
export function checkMachineSnapshot(repo: string, receipt: MachineReceipt = machineChecks().decemberSource) {
  const { revision, sourceTree, cargoLock, toolchain } = receipt;
  const tree = git(repo, "rev-parse", "--verify", revision + "^{tree}")?.trim();
  if (tree !== sourceTree)
    throw Error("Missing or different machine tree. Set FRANKENSIM to a repository with the archived December 22 snapshot.");
  const lock = git(repo, "cat-file", "blob", revision + ":" + machineLock);
  if (!lock || sha256(lock) !== cargoLock) throw Error("Machine lockfile mismatch. Restore the archived Cargo.lock object.");
  const spec = git(repo, "cat-file", "blob", revision + ":rust-toolchain.toml");
  if (!spec || (Bun.TOML.parse(spec) as { toolchain?: { channel?: string } }).toolchain?.channel !== toolchain)
    throw Error("Machine toolchain mismatch. Check the snapshot's rust-toolchain.toml.");
  return receipt;
}

/** An ignored manifest or lockfile cannot be supplied by the recorded tree. */
export function machineInputs(repo: string) {
  const cargoLock = sha256(machineChecks().regular(join(repo, machineLock), machineLock));
  const head = git(repo, "rev-parse", "--show-prefix", "--verify", "HEAD^{commit}");
  const revision = head?.startsWith("\n") ? head.trim() : null;
  const status = revision ? git(repo, "status", "--porcelain", "-z", "--untracked-files=normal") : null;
  const uncommitted = status === null ? null : status !== "" || !matchesRevision(repo, [machineManifest, machineLock], revision);
  const sourceTree = uncommitted === false ? git(repo, "rev-parse", "--verify", revision + "^{tree}")?.trim() ?? null : null;
  return { revision, uncommitted, sourceTree, cargoLock };
}

/** Writes landfill.json for the machine engine's pair as it stands in `engineDir`. */
export function recordLandfill(engineDir: string, source: LandfillRecord["source"], tools: LandfillRecord["tools"], build?: LandfillRecord["build"]): LandfillRecord {
  const record: LandfillRecord = {
    files: { "landfill.js": sha256(readFileSync(join(engineDir, "landfill.js"))), "landfill.wasm": sha256(readFileSync(join(engineDir, "landfill.wasm"))) },
    source,
    tools,
    build,
    built: new Date().toISOString(),
  };
  writeFileSync(join(engineDir, "landfill.json"), JSON.stringify(record, null, 1) + "\n");
  return record;
}

/** A tool's version line, or null where it isn't installed. */
export function version(cmd: string[]): string | null {
  try {
    const p = Bun.spawnSync(cmd, { stderr: "pipe", timeout: 30_000 });
    return p.exitCode === 0 ? (p.stdout.toString() + p.stderr.toString()).trim().split("\n")[0]! : null;
  } catch {
    return null;
  }
}

export interface Problem {
  /** What doesn't match. */
  what: string;
  /** What to do about it. */
  next: string;
}

function readRecord<T>(file: string): T | null {
  try {
    return JSON.parse(readFileSync(file, "utf8")) as T;
  } catch {
    // The caller names the fixed record path and the command to rebuild it.
    return null;
  }
}

function inspectDecision(repo: string, engineDir: string, release: boolean) {
  const found: Problem[] = [];
  const rebuild = "rebuild it with `bun run wasm`, which also writes engine/engine.json";
  const wasm = join(engineDir, "engine.wasm");
  if (!existsSync(wasm)) found.push({ what: "engine/engine.wasm is missing", next: rebuild });
  else if (!existsSync(join(engineDir, "engine.json")))
    found.push({ what: "engine/engine.wasm has no record of what it was built from (engine/engine.json)", next: rebuild });
  else {
    const record = readRecord<EngineRecord>(join(engineDir, "engine.json"));
    if (record?.engine?.file !== "engine.wasm" || !record.sources || typeof record.sources !== "object" || Array.isArray(record.sources))
      return { found: [{ what: "missing fields or unreadable engine/engine.json", next: rebuild }] };
    const bytes = readFileSync(wasm);
    if (containsBuildPath(bytes)) found.push({ what: "the decision module contains a build path", next: rebuild });
    if (sha256(bytes) !== record.engine.sha256)
      found.push({ what: "engine/engine.wasm is not the file its record describes: it was replaced after it was built", next: rebuild });
    let now: string[];
    try {
      now = engineSources(repo);
    } catch (error) {
      found.push({ what: `the decision engine's sources can't be read here (${(error as Error).message})`, next: "build from a checkout that has crates/, Cargo.toml and Cargo.lock" });
      return { found };
    }
    const changed = now.filter((f) => !existsSync(join(repo, f)) || record.sources[f] !== sha256(readFileSync(join(repo, f))));
    const gone = Object.keys(record.sources).filter((f) => !now.includes(f));
    if (changed.length || gone.length) {
      const list = [...changed, ...gone];
      found.push({
        what: `the decision engine was built from other sources than these: ${list.slice(0, 6).join(", ")}${list.length > 6 ? ` and ${list.length - 6} more` : ""}`,
        next: rebuild,
      });
    }
    if (release) {
      const { uncommitted } = gitState(repo, now);
      if (uncommitted === null)
        found.push({
          what: "cannot verify the decision engine's checkout",
          next: "check the release from the root of a Git checkout with the build commit available",
        });
      else if (uncommitted.length)
        found.push({
          what: `the decision engine's sources have uncommitted changes: ${uncommitted.slice(0, 6).join(", ")}`,
          next: "commit them, or publish from a clean checkout of the commit wanted",
        });
      if (!Array.isArray(record.uncommitted) || record.uncommitted.length)
        found.push({ what: "the build record cannot rule out uncommitted source changes at build time", next: rebuild });
      if (typeof record.toolchain !== "string" || !record.toolchain.trim())
        found.push({ what: "the decision engine's toolchain is missing", next: rebuild });
      if (!matchesRevision(repo, now, record.revision))
        found.push({
          what: "the recorded build revision is missing or cannot supply the decision engine's source bytes",
          next: "make the recorded commit available locally or " + rebuild,
        });
    }
    // A source export may omit the build record for preview. Where one is
    // present, check the same arguments for the quote comparison and release.
    const build = record.build;
    if (!found.length && (release || build !== undefined)) {
      if (
        build?.target !== "wasm32-wasip1" ||
        !Array.isArray(build.profile) ||
        build.profile.length !== decisionProfile.length ||
        !decisionProfile.every((arg, i) => build.profile[i] === arg) ||
        build.inputs !== buildDigest(record, record.toolchain) ||
        typeof build.optimizer !== "string" ||
        !build.optimizer.trim() ||
        typeof build.beforeOptimization !== "string" ||
        !/^[a-f0-9]{64}$/.test(build.beforeOptimization)
      ) {
        found.push({ what: "the decision engine lacks a matching WASI build record", next: rebuild });
      } else if (release) {
        try {
          checkModule(bytes, build.inputs);
        } catch {
          found.push({ what: "the decision module does not confirm its recorded inputs", next: rebuild });
        }
      }
    }
    if (!found.length) return { found, decision: { record, bytes } };
  }
  return { found };
}

/**
 * Check both engines even if one record is broken. A release also checks the decision sources against the
 * build commit and requires a clean checkout. An explicit partial preview can omit the machine.
 */
export function inspectEngines(repo: string, engineDir: string, o: { release?: boolean; machine?: boolean } = {}) {
  const { found, decision } = inspectDecision(repo, engineDir, o.release === true);
  let machine: Machine | undefined;
  if (o.machine !== false) {
    const physics = "restore the selected files with `bun src/engines.ts restore-landfill DIR` in a fresh checkout, or review a new `bun run physics` build with FRANKENSIM=<path>";
    const [js, solver] = [join(engineDir, "landfill.js"), join(engineDir, "landfill.wasm")];
    if (!existsSync(js) || !existsSync(solver)) found.push({ what: "the machine's engine (engine/landfill.js and landfill.wasm) is missing", next: physics });
    else if (!existsSync(join(engineDir, "landfill.json")))
      found.push({ what: "the machine's engine has no record of what it was built from (engine/landfill.json)", next: physics });
    else {
      try {
        const flight = join(repo, "web/src/models/gull-flight.json");
        const { selectedMachine, machineCandidate } = machineChecks();
        machine = o.release ? selectedMachine(engineDir, flight) : machineCandidate(engineDir, flight);
      } catch (error) {
        found.push({ what: (error as Error).message, next: physics });
      }
    }
  }
  return { found, decision, machine };
}

export function problems(repo: string, engineDir: string, o: { release?: boolean; machine?: boolean } = {}): Problem[] {
  return inspectEngines(repo, engineDir, o).found;
}

if (import.meta.main) {
  if (process.argv[2] === "read-inputs") {
    const { run } = await import("./wasi");
    const result = run(new WebAssembly.Module(await Bun.stdin.arrayBuffer()), ["build-inputs"]);
    if (result.code !== 0 || result.err || !/^[0-9a-f]{64}$/.test(result.out)) process.exit(1);
    await Bun.write(Bun.stdout, result.out);
    process.exit(0);
  }
  const web = resolve(import.meta.dir, "..");
  const [repo, engineDir] = [resolve(web, ".."), join(web, "engine")];
  const flight = join(web, "src/models/gull-flight.json");
  if (process.argv[2] === "check-landfill-source") {
    if (process.argv.length !== 3) throw Error("Use `FRANKENSIM=<path> bun src/engines.ts check-landfill-source`.");
    console.log(JSON.stringify(checkMachineSnapshot(frankensim)));
  } else if (process.argv[2] === "machine-pin" || process.argv[2] === "restore-landfill") {
    const restoring = process.argv[2] === "restore-landfill";
    if (process.argv.length !== (restoring ? 4 : 3) || (restoring && !process.argv[3]?.trim()))
      throw Error("Use `bun src/engines.ts machine-pin` or `bun src/engines.ts restore-landfill DIR`.");
    const { restoreMachine, machineCandidate } = machineChecks();
    const selection = restoring ? restoreMachine(resolve(process.argv[3]!), engineDir, flight) : machineCandidate(engineDir, flight).selection;
    console.log(JSON.stringify(selection));
  } else if (process.argv[2] === "admit-landfill") {
    const note = process.argv.slice(3).join(" ");
    if (!note) throw Error("Say where the files came from: bun src/engines.ts admit-landfill <note>");
    const r = recordLandfill(engineDir, { revision: null, uncommitted: null, note }, { "wasm-bindgen": null, "wasm-opt": null });
    console.log(`engine/landfill.json: landfill.js ${r.files["landfill.js"].slice(0, 12)}, landfill.wasm ${r.files["landfill.wasm"].slice(0, 12)}, admitted as they stand`);
  } else {
    const release = process.env.FWASTE_RELEASE === "1";
    const found = problems(repo, engineDir, { release });
    for (const p of found) console.log(`${p.what}. Next: ${p.next}.`);
    if (!found.length) {
      console.log("Both engines match their file digests.");
      if (release) console.log("Decision sources match the build commit. Machine files and flight table match the release pin.");
    }
    if (found.length && release) process.exit(1);
  }
}
