/**
 * Builds the engine that moves the site's machines: FrankenSim's `apps/landfill/engine-landfill`, compiled for the
 * browser, given its JavaScript door by wasm-bindgen and shrunk with wasm-opt, into `engine/landfill.{js,wasm}`.
 *
 *   bun run physics                     # from a FrankenSim checkout beside this repository, or FRANKENSIM=<path>
 *   bun src/landfill-engine.ts <file>   # from a module cargo has already built
 *
 * FrankenWaste's own crates never link FrankenSim. The site loads this one compiled module, and nothing else of it.
 */
import { mkdirSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { recordLandfill, version } from "./engines";

const root = resolve(import.meta.dir, "..");
const frankensim = process.env.FRANKENSIM ?? resolve(root, "../../frankensim");
const crate = join(frankensim, "apps/landfill/engine-landfill");
const run = (cmd: string[], o: { cwd?: string; env?: Record<string, string | undefined> } = {}) => {
  const p = Bun.spawnSync(cmd, { stdout: "inherit", stderr: "inherit", timeout: 3_600_000, ...o });
  if (p.exitCode !== 0) throw Error(`${cmd[0]} exited ${p.exitCode}`);
};

const given = process.argv[2];
if (!given)
  run(["cargo", "build", "-j", "2", "--release", "--locked", "--target", "wasm32-unknown-unknown", "--manifest-path", "apps/landfill/engine-landfill/Cargo.toml"], {
    cwd: frankensim,
    env: { ...process.env, RCH_REQUIRE_REMOTE: "1" },
  });
const module = given ?? join(crate, "target/wasm32-unknown-unknown/release/fs_landfill.wasm");
const out = join(root, "engine");
mkdirSync(out, { recursive: true });
run(["wasm-bindgen", module, "--target", "web", "--no-typescript", "--out-dir", out, "--out-name", "landfill"]);
const wasm = join(out, "landfill.wasm");
run(["wasm-opt", "-O3", "--enable-bulk-memory", "--enable-sign-ext", "--enable-nontrapping-float-to-int", "--enable-mutable-globals", "--enable-reference-types", "--enable-multivalue", "--strip-debug", "--strip-producers", join(out, "landfill_bg.wasm"), "-o", wasm]);
console.log(`landfill.wasm: ${(statSync(wasm).size / 1024).toFixed(0)} KB, ${(Bun.gzipSync(await Bun.file(wasm).bytes()).length / 1024).toFixed(0)} KB gzipped`);
// What the pair came from, for the build to check it against (src/engines.ts).
const git = (...a: string[]) => {
  const p = Bun.spawnSync(["git", "-C", frankensim, ...a], { stderr: "ignore" });
  return p.exitCode === 0 ? p.stdout.toString().trim() : null;
};
const revision = given ? null : git("rev-parse", "HEAD");
recordLandfill(
  out,
  {
    revision,
    uncommitted: revision === null ? null : git("status", "--porcelain", "--", "apps/landfill", "crates") !== "",
    note: given ? `built by hand from ${given}` : `apps/landfill/engine-landfill in ${frankensim}`,
  },
  { "wasm-bindgen": version(["wasm-bindgen", "--version"]), "wasm-opt": version(["wasm-opt", "--version"]) },
);
