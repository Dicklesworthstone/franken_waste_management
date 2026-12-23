/**
 * Builds the site's engine: `crates/fwaste-verify/examples/site_engine.rs`, compiled for `wasm32-wasip1` and shrunk
 * with wasm-opt into `engine/engine.wasm`. The page runs FrankenWaste's own Rust, so a rule changed there changes the
 * answers here.
 *
 *   bun run wasm
 *
 * Cargo is the repository's rch shim, so the compile runs on a remote worker. The toolchain is a pinned nightly only
 * because that is the one a worker has the WASI target for; the code needs nothing from it. FWASTE_WASM_TOOLCHAIN
 * names another.
 */
import { mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { buildDigest, buildTimeout, engineInputs, recordEngine, sha256, version } from "./engines";

const root = resolve(import.meta.dir, "..");
const repo = resolve(root, "..");
const toolchain = process.env.FWASTE_WASM_TOOLCHAIN ?? "nightly-2026-08-31";
const smaller = ["lto=true", "codegen-units=1", 'panic="abort"', "strip=true"].flatMap((o) => ["--config", `profile.release.${o}`]);

const inputs = engineInputs(repo);
const optimizer = version(["wasm-opt", "--version"]);
if (!optimizer) throw Error("Install Binaryen's wasm-opt before building the site engine.");
const env = {
  ...process.env,
  RCH_REQUIRE_REMOTE: "1",
  RCH_ENV_ALLOWLIST: "FWASTE_ENGINE_INPUTS_SHA256",
  FWASTE_ENGINE_INPUTS_SHA256: buildDigest(inputs, toolchain),
};
const build = Bun.spawnSync(
  ["cargo", `+${toolchain}`, "build", "-j", "1", "--release", "--locked", "--target", "wasm32-wasip1", "-p", "fwaste-verify", "--example", "site_engine", ...smaller],
  { cwd: repo, env, stdout: "inherit", stderr: "inherit", timeout: buildTimeout(600_000) },
);
if (build.exitCode !== 0) throw Error(`cargo exited ${build.exitCode}`);

const raw = readFileSync(join(repo, "target/wasm32-wasip1/release/examples/site_engine.wasm"));
const features = ["bulk-memory", "sign-ext", "nontrapping-float-to-int", "mutable-globals", "multivalue", "reference-types"];
const shrink = Bun.spawnSync(["wasm-opt", "-Oz", ...features.map((f) => `--enable-${f}`), "--strip-debug", "--strip-producers", "-", "-o", "-"], {
  stdin: raw,
  stdout: "pipe",
  stderr: "inherit",
  timeout: 900_000,
});
if (shrink.exitCode !== 0) throw Error(`wasm-opt exited ${shrink.exitCode}`);
// Verify the actual optimized bytes before replacing either file of the last working pair.
const bytes = new Uint8Array(shrink.stdout);
mkdirSync(join(root, "engine"), { recursive: true });
const record = recordEngine(repo, join(root, "engine"), toolchain, inputs, { bytes, optimizer, beforeOptimization: sha256(raw) });
console.log(`engine.wasm: ${(bytes.length / 1024).toFixed(0)} KB, ${(Bun.gzipSync(bytes).length / 1024).toFixed(0)} KB gzipped`);
console.log(`engine.json: ${Object.keys(record.sources).length} source files at ${record.revision?.slice(0, 10) ?? "no commit"}${record.uncommitted.length ? `, ${record.uncommitted.length} of them uncommitted` : ""}`);
