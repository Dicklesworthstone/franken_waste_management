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
 */
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, normalize, relative, resolve } from "node:path";

export const sha256 = (bytes: Uint8Array | string) => new Bun.CryptoHasher("sha256").update(bytes).digest("hex");

/** The decision engine's record. */
export interface EngineRecord {
  engine: { file: "engine.wasm"; sha256: string };
  /** Every source file, from the repository's root, with its digest. */
  sources: Record<string, string>;
  toolchain: string;
  /** The commit checked out when it was built, and the sources that differed from it then. */
  revision: string | null;
  uncommitted: string[];
  built: string;
}
/** The machine engine's record. */
export interface LandfillRecord {
  files: { "landfill.js": string; "landfill.wasm": string };
  /** Where they came from: a FrankenSim revision, or a note when they were admitted as they stood. */
  source: { revision: string | null; uncommitted: boolean | null; note: string };
  tools: Record<string, string | null>;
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

/** The commit checked out, and which of `files` differ from it, or nulls where there is no git checkout. */
function gitState(repo: string, files: string[]): { revision: string | null; uncommitted: string[] | null } {
  const head = Bun.spawnSync(["git", "-C", repo, "rev-parse", "HEAD"], { stderr: "ignore" });
  if (head.exitCode !== 0) return { revision: null, uncommitted: null };
  const status = Bun.spawnSync(["git", "-C", repo, "status", "--porcelain", "--untracked-files=all", "--", ...files], { stderr: "ignore" });
  const uncommitted = status.stdout
    .toString()
    .split("\n")
    .filter(Boolean)
    .map((l) => l.slice(3));
  return { revision: head.stdout.toString().trim(), uncommitted };
}

/** Writes engine.json for an engine.wasm just built from the sources in `repo`. */
export function recordEngine(repo: string, engineDir: string, toolchain: string): EngineRecord {
  const files = engineSources(repo);
  const git = gitState(repo, files);
  const record: EngineRecord = {
    engine: { file: "engine.wasm", sha256: sha256(readFileSync(join(engineDir, "engine.wasm"))) },
    sources: Object.fromEntries(files.map((f) => [f, sha256(readFileSync(join(repo, f)))])),
    toolchain,
    revision: git.revision,
    uncommitted: git.uncommitted ?? [],
    built: new Date().toISOString(),
  };
  writeFileSync(join(engineDir, "engine.json"), JSON.stringify(record, null, 1) + "\n");
  return record;
}

/** Writes landfill.json for the machine engine's pair as it stands in `engineDir`. */
export function recordLandfill(engineDir: string, source: LandfillRecord["source"], tools: LandfillRecord["tools"]): LandfillRecord {
  const record: LandfillRecord = {
    files: { "landfill.js": sha256(readFileSync(join(engineDir, "landfill.js"))), "landfill.wasm": sha256(readFileSync(join(engineDir, "landfill.wasm"))) },
    source,
    tools,
    built: new Date().toISOString(),
  };
  writeFileSync(join(engineDir, "landfill.json"), JSON.stringify(record, null, 1) + "\n");
  return record;
}

/** A tool's version line, or null where it isn't installed. */
export function version(cmd: string[]): string | null {
  try {
    const p = Bun.spawnSync(cmd, { stderr: "pipe" });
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

/**
 * Compares the engines in `engineDir` with their records, and the decision engine's record with the sources in `repo`.
 * With `release`, sources that git says differ from the commit checked out are a problem too. `machine: false` leaves the
 * machine's engine out, as `bun run build --without-machine` does.
 */
export function problems(repo: string, engineDir: string, o: { release?: boolean; machine?: boolean } = {}): Problem[] {
  const found: Problem[] = [];
  const rebuild = "rebuild it with `bun run wasm`, which also writes engine/engine.json";
  const wasm = join(engineDir, "engine.wasm");
  if (!existsSync(wasm)) found.push({ what: "engine/engine.wasm is missing", next: rebuild });
  else if (!existsSync(join(engineDir, "engine.json")))
    found.push({ what: "engine/engine.wasm has no record of what it was built from (engine/engine.json)", next: rebuild });
  else {
    const record = JSON.parse(readFileSync(join(engineDir, "engine.json"), "utf8")) as EngineRecord;
    if (sha256(readFileSync(wasm)) !== record.engine.sha256)
      found.push({ what: "engine/engine.wasm is not the file its record describes: it was replaced after it was built", next: rebuild });
    let now: string[];
    try {
      now = engineSources(repo);
    } catch (error) {
      found.push({ what: `the decision engine's sources can't be read here (${(error as Error).message})`, next: "build from a checkout that has crates/, Cargo.toml and Cargo.lock" });
      return found;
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
    if (o.release) {
      const { uncommitted } = gitState(repo, now);
      if (uncommitted?.length)
        found.push({
          what: `the decision engine's sources have uncommitted changes: ${uncommitted.slice(0, 6).join(", ")}`,
          next: "commit them, or publish from a clean checkout of the commit wanted",
        });
    }
  }
  if (o.machine !== false) {
    const physics = "run `bun run physics` with FrankenSim beside this repository (or FRANKENSIM=<path>), which writes engine/landfill.json";
    const [js, solver] = [join(engineDir, "landfill.js"), join(engineDir, "landfill.wasm")];
    if (!existsSync(js) || !existsSync(solver)) found.push({ what: "the machine's engine (engine/landfill.js and landfill.wasm) is missing", next: physics });
    else if (!existsSync(join(engineDir, "landfill.json")))
      found.push({ what: "the machine's engine has no record of what it was built from (engine/landfill.json)", next: physics });
    else {
      const record = JSON.parse(readFileSync(join(engineDir, "landfill.json"), "utf8")) as LandfillRecord;
      const off = (["landfill.js", "landfill.wasm"] as const).filter((f) => sha256(readFileSync(join(engineDir, f))) !== record.files[f]);
      if (off.length)
        found.push({
          what: `${off.join(" and ")} ${off.length > 1 ? "are" : "is"} not what landfill.json records: the script and its module must come from one wasm-bindgen run`,
          next: physics,
        });
    }
  }
  return found;
}

if (import.meta.main) {
  const web = resolve(import.meta.dir, "..");
  const [repo, engineDir] = [resolve(web, ".."), join(web, "engine")];
  if (process.argv[2] === "admit-landfill") {
    const note = process.argv.slice(3).join(" ");
    if (!note) throw Error("Say where the files came from: bun src/engines.ts admit-landfill <note>");
    const r = recordLandfill(engineDir, { revision: null, uncommitted: null, note }, { "wasm-bindgen": null, "wasm-opt": null });
    console.log(`engine/landfill.json: landfill.js ${r.files["landfill.js"].slice(0, 12)}, landfill.wasm ${r.files["landfill.wasm"].slice(0, 12)}, admitted as they stand`);
  } else {
    const release = process.env.FWASTE_RELEASE === "1";
    const found = problems(repo, engineDir, { release });
    for (const p of found) console.log(`${p.what}. Next: ${p.next}.`);
    if (!found.length) console.log(`Both engines match their records${release ? ", and their sources are committed" : ""}.`);
    if (found.length && release) process.exit(1);
  }
}
