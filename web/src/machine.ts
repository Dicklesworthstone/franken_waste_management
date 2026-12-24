/** Machine files are normally ignored. The release selection must live outside that directory. */
import { lstatSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const sha256 = (bytes: Uint8Array | string) => Bun.SHA256.hash(bytes, "hex");

export interface MachineBuild {
  target: "wasm32-unknown-unknown";
  raw: string;
  beforeOptimization: string;
  compiler: string | null;
  sourceTree: string | null;
  cargoLock: string | null;
}

export interface LandfillRecord {
  files: { "landfill.js": string; "landfill.wasm": string };
  source: { revision: string | null; uncommitted: boolean | null; note: string };
  tools: Record<string, string | null>;
  build?: MachineBuild;
  built: string | null;
}

// The December 22 pair observed on the public site and the six flights it regenerates.
// No source revision or compiler was recorded in landfill.json. Replacing the adjacent
// landfill.json, even with matching file hashes, must not change this selection.
export const publishedMachinePin = "130ff32e5dd270069f2742bd24ea5bf8dae73e9a97ab26649d35a33bd4dbf07a";
// Replaying the retained rustc output gives the same pair, this time with a
// compiler, intermediate module and two tool versions.
export const replayedMachinePin = "b17263f65eabcc5ac14dd6196ea278f1e2fbe56a814ddd7f74111ed48c0103b0";
export const retainedModule = "b01a38c96018d08910ab86dfb3864f45c8d260b8abc90ac61cf34fb88b3f02a9";

// The RCH receipt for the December 22 --locked build recorded a clean Git
// snapshot. Its tree supplies this lockfile. It did not sign the returned
// module, so keep this evidence separate from a verified source-to-Wasm build.
export type MachineReceipt = Readonly<{ revision: string; sourceTree: string; cargoLock: string; toolchain: string }>;
export const decemberSource: MachineReceipt = Object.freeze({
  revision: "39fe6c8ee57dd11f5c7d851d95d173c110a8a9b5",
  sourceTree: "f839673147a0f64893847ffcf25832552024ece1",
  cargoLock: "ff337340c3f79e40cfed23762d7e9cb9ed7d60b7679b25e7938d9b8f2bdf66ae",
  toolchain: "nightly-2026-07-06",
});

const reviewed = [publishedMachinePin, replayedMachinePin];

export function regular(path: string, label: string) {
  try {
    if (lstatSync(path).isFile()) return readFileSync(path);
  } catch {
    // Paths, notes and malformed input may contain private information.
  }
  throw Error(`Missing or unreadable regular file for ${label}`);
}

const gitId = (id: unknown) => typeof id === "string" && /^(?:[0-9a-f]{40}|[0-9a-f]{64})$/.test(id) && !/^0+$/.test(id);
const digest = (id: unknown) => typeof id === "string" && /^[a-f0-9]{64}$/.test(id);
export const rustVersion = /^rustc \d+\.\d+\.\d+(?:-nightly|-beta(?:\.\d+)?)? \([a-f0-9]{7,40} \d{4}-\d{2}-\d{2}\)$/;

function recordOf(raw: Buffer) {
  const invalid = "missing fields or unreadable engine/landfill.json";
  let record: LandfillRecord;
  try {
    record = JSON.parse(raw.toString("utf8"));
  } catch {
    throw Error(invalid);
  }
  const source = record?.source;
  if (!record?.files || !source || !record.tools || typeof record.tools !== "object" || Array.isArray(record.tools)) throw Error(invalid);
  const { revision, uncommitted } = source;
  if (uncommitted !== null && typeof uncommitted !== "boolean") throw Error(invalid);
  if (revision === null ? uncommitted === false : !gitId(revision)) throw Error(invalid);
  const bindgen = record.tools["wasm-bindgen"] ?? null;
  const opt = record.tools["wasm-opt"] ?? null;
  if (bindgen !== null && (typeof bindgen !== "string" || !/^wasm-bindgen \d+\.\d+\.\d+$/.test(bindgen))) throw Error(invalid);
  if (opt !== null && (typeof opt !== "string" || !/^wasm-opt version \d+$/.test(opt))) throw Error(invalid);
  let build: MachineBuild | null = null;
  if (record.build !== undefined) {
    if (!record.build || !bindgen || !opt) throw Error(invalid);
    const { target, raw, beforeOptimization, compiler, sourceTree, cargoLock } = record.build;
    if (target !== "wasm32-unknown-unknown" || !digest(raw) || !digest(beforeOptimization) ||
      (compiler !== null && (typeof compiler !== "string" || !rustVersion.test(compiler))) ||
      (sourceTree !== null && (!gitId(sourceTree) || uncommitted !== false)) ||
      (cargoLock !== null && !digest(cargoLock))) throw Error(invalid);
    build = { target, raw, beforeOptimization, compiler, sourceTree, cargoLock };
  }
  return { files: record.files, source: { revision, uncommitted }, tools: { "wasm-bindgen": bindgen, "wasm-opt": opt }, build };
}

/** Inspect bytes without executing the script. A note or build timestamp is not an input. */
export function machineCandidate(engineDir: string, flightPath: string) {
  if (!lstatSync(engineDir, { throwIfNoEntry: false })?.isDirectory()) throw Error("Expected a regular machine engine directory");
  const script = regular(join(engineDir, "landfill.js"), "landfill.js");
  const wasm = regular(join(engineDir, "landfill.wasm"), "landfill.wasm");
  const record = recordOf(regular(join(engineDir, "landfill.json"), "landfill.json"));
  const files = { "landfill.js": sha256(script), "landfill.wasm": sha256(wasm) };
  const crossed = (Object.keys(files) as (keyof typeof files)[]).filter((name) => files[name] !== record.files[name]);
  if (crossed.length) throw Error(`${crossed.join(" and ")} ${crossed.length > 1 ? "are" : "is"} not what landfill.json records: the script and its module must come from one wasm-bindgen run`);
  const flight = regular(flightPath, "src/models/gull-flight.json");
  const flightTable = sha256(flight);
  const { source, tools, build } = record;
  const pin = sha256(JSON.stringify(["fwaste.landfill.v1", files["landfill.js"], files["landfill.wasm"], flightTable,
    source.revision, source.uncommitted, tools["wasm-bindgen"], tools["wasm-opt"],
    build && [build.target, build.raw, build.beforeOptimization, build.compiler, build.sourceTree, build.cargoLock]]));
  const sourceReceipt = reviewed.includes(pin) ? decemberSource : null;
  return { script, wasm, flight, selection: { pin, files, flightTable, source, tools, build, sourceReceipt } };
}

export type Machine = ReturnType<typeof machineCandidate>;

export function selectedMachine(engineDir: string, flightPath: string, pin = process.env.FWASTE_MACHINE_PIN) {
  const candidate = machineCandidate(engineDir, flightPath);
  const approved = pin === undefined ? reviewed : [pin];
  if (!approved.includes(candidate.selection.pin))
    throw Error("The script, module, flight table or build details differ from the machine release pin");
  if (candidate.selection.source.uncommitted)
    throw Error("The machine was built from uncommitted sources. Use a clean build or the reviewed artifact.");
  return candidate;
}

/** Restore only the selected bytes into an empty machine slot. Never import a source path or note. */
export function restoreMachine(from: string, engineDir: string, flightPath: string, pin?: string) {
  const { script, wasm, selection } = selectedMachine(from, flightPath, pin);
  const dir = lstatSync(engineDir, { throwIfNoEntry: false });
  if (dir && (!dir.isDirectory() || ["landfill.js", "landfill.wasm", "landfill.json"].some((f) => lstatSync(join(engineDir, f), { throwIfNoEntry: false }))))
    throw Error("Restore the machine into a checkout without existing machine files");
  const record: LandfillRecord = {
    files: selection.files,
    source: { ...selection.source, note: "Restored from a pinned machine artifact" },
    tools: selection.tools,
    ...(selection.build && { build: selection.build }),
    built: null,
  };
  if (!dir) mkdirSync(engineDir);
  const options = { flag: "wx" };
  writeFileSync(join(engineDir, "landfill.js"), script, options);
  writeFileSync(join(engineDir, "landfill.wasm"), wasm, options);
  writeFileSync(join(engineDir, "landfill.json"), JSON.stringify(record, null, 1) + "\n", options);
  return selection;
}
