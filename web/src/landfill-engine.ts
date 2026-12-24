/**
 * Builds the engine that moves the site's machines: FrankenSim's `apps/landfill/engine-landfill`, compiled for the
 * browser, given its JavaScript door by wasm-bindgen and shrunk with wasm-opt, into `engine/landfill.{js,wasm}`.
 *
 *   bun run physics                     # from a FrankenSim checkout beside this repository, or FRANKENSIM=<path>
 *   bun src/landfill-engine.ts <file>   # from a module cargo has already built
 *   bun src/landfill-engine.ts --replay <retained module> <new directory>
 *
 * FrankenWaste's own crates never link FrankenSim. The site loads this one compiled module, and nothing else of it.
 */
import { mkdirSync, mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { checkMachineSource, frankensim, machineInputs, machineManifest, recordLandfill, sha256, version } from "./engines";
import { regular, replayedMachinePin, retainedModule, rustVersion, selectedMachine } from "./machine";

const root = resolve(import.meta.dir, "..");
const target = "wasm32-unknown-unknown";
const run = (cmd: string[], o: { cwd?: string; env?: Record<string, string | undefined>; timeout?: number } = {}) => {
  const p = Bun.spawnSync(cmd, { stdout: "inherit", stderr: "inherit", timeout: 900_000, ...o });
  if (p.exitCode !== 0) throw Error(`${cmd[0]} exited ${p.exitCode}`);
};

/** Only recognize the single Rust producer layout emitted by rustc. Do not infer
 * the remote compiler from a local toolchain or search arbitrary strings. */
export function compilerOf(bytes: Uint8Array) {
  const sections = WebAssembly.Module.customSections(new WebAssembly.Module(new Uint8Array(bytes)), "producers");
  if (sections.length !== 1) return null;
  const data = Buffer.from(sections[0]!);
  const prefix = Buffer.from("\x02\x08language\x01\x04Rust\x00\x0cprocessed-by\x01\x05rustc");
  if (!data.subarray(0, prefix.length).equals(prefix)) return null;
  const name = data.subarray(prefix.length + 1);
  if (name.length >= 128 || name.length !== data[prefix.length]) return null;
  const compiler = "rustc " + name.toString("utf8");
  return rustVersion.test(compiler) ? compiler : null;
}

async function build(args: string[]) {
  const replay = args[0] === "--replay";
  if ((replay ? args.length !== 3 : args.length > 1 || args[0]?.startsWith("-")) || args.some((a) => !a.trim()))
    throw Error("Use `bun run physics` or `bun src/landfill-engine.ts --replay FILE NEW_DIR`.");
  const given = args[replay ? 1 : 0];
  if (!given) checkMachineSource();
  const tools = { "wasm-bindgen": version(["wasm-bindgen", "--version"]), "wasm-opt": version(["wasm-opt", "--version"]) };
  if (!tools["wasm-bindgen"] || !tools["wasm-opt"]) throw Error("Install wasm-bindgen and Binaryen's wasm-opt before building the machine.");
  if (replay && (tools["wasm-bindgen"] !== "wasm-bindgen 0.2.128" || tools["wasm-opt"] !== "wasm-opt version 125"))
    throw Error("Replay needs wasm-bindgen 0.2.128 and Binaryen 125.");

  const inputs = given ? { revision: null, uncommitted: null, sourceTree: null, cargoLock: null } : machineInputs(frankensim);
  let module: string;
  if (!given) {
    // RCH returns artifacts to the invocation's target directory. Never
    // attribute an old file in either checkout's target/ to this invocation.
    const destination = mkdtempSync(join(process.env.RCH_TARGET_BASE || tmpdir(), "fwaste-landfill-"));
    run(["cargo", "build", "-j", "1", "--release", "--locked", "--target", target, "--manifest-path", machineManifest], {
      cwd: frankensim,
      env: { ...process.env, CARGO_TARGET_DIR: destination, RCH_REQUIRE_REMOTE: "1" },
      timeout: 3_600_000,
    });
    if (JSON.stringify(machineInputs(frankensim)) !== JSON.stringify(inputs))
      throw Error("The machine checkout changed during compilation. Use a stable checkout and retry.");
    module = join(destination, target, "release/fs_landfill.wasm");
  } else module = resolve(given);
  const bytes = regular(module, "the Cargo-built fs_landfill.wasm");
  const raw = sha256(bytes);
  if (replay && raw !== retainedModule) throw Error("Wrong raw module. Supply the retained fs_landfill.wasm from the December 22 build.");
  const compiler = compilerOf(bytes);
  const out = replay ? resolve(args[2]!) : join(root, "engine");
  if (replay) {
    try {
      mkdirSync(out);
    } catch {
      throw Error("Replay needs a new directory under an existing writable parent.");
    }
  } else mkdirSync(out, { recursive: true });
  run(["wasm-bindgen", module, "--target", "web", "--no-typescript", "--out-dir", out, "--out-name", "landfill"]);
  if (!regular(module, "fs_landfill.wasm").equals(bytes)) throw Error("The module changed while wasm-bindgen ran. Retry with a stable input.");
  const intermediate = join(out, "landfill_bg.wasm");
  const beforeOptimization = sha256(readFileSync(intermediate));
  const wasm = join(out, "landfill.wasm");
  run(["wasm-opt", "-O3", "--enable-bulk-memory", "--enable-sign-ext", "--enable-nontrapping-float-to-int", "--enable-mutable-globals",
    "--enable-reference-types", "--enable-multivalue", "--strip-debug", "--strip-producers", intermediate, "-o", wasm],
    { env: { ...process.env, BINARYEN_CORES: process.env.BINARYEN_CORES ?? "2" } });
  const { revision, uncommitted, sourceTree, cargoLock } = inputs;
  const note = given ? "From a precompiled fs_landfill.wasm" : machineManifest;
  recordLandfill(out, { revision, uncommitted, note }, tools, { target, raw, beforeOptimization, compiler, sourceTree, cargoLock });
  if (replay) {
    const machine = selectedMachine(out, join(root, "src/models/gull-flight.json"), replayedMachinePin);
    const { checkFlights } = await import("./gull-flight");
    console.log(JSON.stringify({ ...machine.selection, flights: await checkFlights(machine) }));
  } else {
    const final = readFileSync(wasm);
    console.log(`landfill.wasm: ${(final.length / 1024).toFixed(0)} KB, ${(Bun.gzipSync(final).length / 1024).toFixed(0)} KB gzipped`);
  }
}

if (import.meta.main) await build(process.argv.slice(2));
