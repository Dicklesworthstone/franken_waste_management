/** FrankenSim's landfill engine for the build and the tests: the same two files the page loads. */
import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { open } from "./client/physics";
import { OPENING, work } from "./figures/pack-job";
import type { Machine } from "./machine";

const home = resolve(import.meta.dir, "../engine");
export const files = { script: join(home, "landfill.js"), wasm: join(home, "landfill.wasm") };
export const built = () => existsSync(files.script) && existsSync(files.wasm);
export const physics = (candidate?: Pick<Machine, "script" | "wasm">) => {
  // A release must execute the very same script it checked and will serve. A path
  // import here would reopen a mutable file after the bundler finished.
  if (candidate) return open("data:text/javascript;base64," + candidate.script.toString("base64"), candidate.wasm);
  if (!built()) throw Error("The machine's engine is not built: run `bun run physics` first.");
  return open(files.script, readFileSync(files.wasm));
};
/** The compaction twin's opening lane, worked to the end. */
export async function answer(candidate?: Machine) {
  const job = work(await physics(candidate), { lift: OPENING.lift, grade: OPENING.grade });
  for (;;) {
    const step = job.next();
    if (step.done) return step.value;
  }
}
