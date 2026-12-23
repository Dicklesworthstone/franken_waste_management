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
import { mkdirSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { engineInputs, recordEngine } from "./engines";

const root = resolve(import.meta.dir, "..");
const repo = resolve(root, "..");
const toolchain = process.env.FWASTE_WASM_TOOLCHAIN ?? "nightly-2026-08-31";
const smaller = ["lto=true", "codegen-units=1", 'panic="abort"', "strip=true"].flatMap((o) => ["--config", `profile.release.${o}`]);

const inputs = engineInputs(repo);
const build = Bun.spawnSync(
  ["cargo", `+${toolchain}`, "build", "-j", "1", "--release", "--locked", "--target", "wasm32-wasip1", "-p", "fwaste-verify", "--example", "site_engine", ...smaller],
  { cwd: repo, env: { ...process.env, RCH_REQUIRE_REMOTE: "1" }, stdout: "inherit", stderr: "inherit", timeout: 600_000 },
);
if (build.exitCode !== 0) throw Error(`cargo exited ${build.exitCode}`);

const from = join(repo, "target/wasm32-wasip1/release/examples/site_engine.wasm");
const to = join(root, "engine/engine.wasm");
mkdirSync(join(root, "engine"), { recursive: true });
const features = ["bulk-memory", "sign-ext", "nontrapping-float-to-int", "mutable-globals", "multivalue", "reference-types"];
const shrink = Bun.spawnSync(["wasm-opt", "-Oz", ...features.map((f) => `--enable-${f}`), "--strip-debug", "--strip-producers", from, "-o", to], {
  stdout: "inherit",
  stderr: "inherit",
});
if (shrink.exitCode !== 0) throw Error(`wasm-opt exited ${shrink.exitCode}`);
console.log(`engine.wasm: ${(statSync(to).size / 1024).toFixed(0)} KB, ${(Bun.gzipSync(await Bun.file(to).bytes()).length / 1024).toFixed(0)} KB gzipped`);
// What it was built from, for the build to check it against (src/engines.ts).
const record = recordEngine(repo, join(root, "engine"), toolchain, inputs);
console.log(`engine.json: ${Object.keys(record.sources).length} source files at ${record.revision?.slice(0, 10) ?? "no commit"}${record.uncommitted.length ? `, ${record.uncommitted.length} of them uncommitted` : ""}`);
