// Drive the real WASI entry point, including its raw envelope and exit status.
import { join } from "node:path";
import { run } from "../../../web/src/wasi";

const path = join(import.meta.dir, "../../../web/engine/engine.wasm");
const engine = new WebAssembly.Module(await Bun.file(path).bytes());
const args = Bun.argv.slice(2);
if (args.length && (args.length !== 1 || args[0] !== "quotes")) throw Error("Expected only the optional quotes verb");
const reply = run(engine, args.length ? args : ["quote"], await Bun.stdin.text());
if (reply.err) process.stderr.write(reply.err);
process.stdout.write(reply.out);
process.exitCode = reply.code;
