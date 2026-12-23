// Drive the real WASI entry point, including its raw envelope and exit status.
import { join } from "node:path";
import { run } from "../../../web/src/wasi";

const path = join(import.meta.dir, "../../../web/engine/engine.wasm");
const engine = new WebAssembly.Module(await Bun.file(path).bytes());
const reply = run(engine, ["quote"], await Bun.stdin.text());
if (reply.err) process.stderr.write(reply.err);
process.stdout.write(reply.out);
process.exitCode = reply.code;
