// Drive the real WASI entry point, including its raw envelope and exit status.
import { join, resolve } from "node:path";
import { buildDigest, checkModule, problems, sha256, type EngineRecord } from "../../../web/src/engines";
import { run } from "../../../web/src/wasi";

const repo = resolve(import.meta.dir, "../../..");
const dir = join(repo, "web/engine");
const args = Bun.argv.slice(2);
const checking = args.length === 1 && args[0] === "--check";
const pin = process.env.FWASTE_E2E_QUOTE_ENGINE_SHA256;
const bytes = await Bun.file(join(dir, "engine.wasm")).bytes();
const digest = sha256(bytes);

if (checking || pin === undefined) {
  const issues = problems(repo, dir, { machine: false });
  if (issues.length) throw Error(issues.map((p) => p.what).join("\n"));
  const record: EngineRecord = await Bun.file(join(dir, "engine.json")).json();
  const toolchain = "nightly-2026-08-31";
  const expected = buildDigest(record, toolchain);
  if (record.toolchain !== toolchain || record.engine.sha256 !== digest ||
      record.build?.target !== "wasm32-wasip1" || record.build.inputs !== expected)
    throw Error("Rebuild the decision module with the pinned WASI toolchain.");
  checkModule(bytes, expected);
  if (checking) {
    console.log(digest);
    process.exit(0);
  }
} else if (digest !== pin) {
  throw Error("The engine changed during the quote comparison. Restart the run.");
}

if (args.length && (args.length !== 1 || args[0] !== "quotes")) throw Error("Expected only the optional quotes verb");
const engine = new WebAssembly.Module(bytes);
const reply = run(engine, args.length ? args : ["quote"], await Bun.stdin.text());
if (reply.err) process.stderr.write(reply.err);
process.stdout.write(reply.out);
process.exitCode = reply.code;
