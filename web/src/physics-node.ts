/** FrankenSim's landfill engine for the build and the tests: the same two files the page loads. */
import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { open } from "./client/physics";
import { OPENING, work } from "./figures/pack-job";

const home = resolve(import.meta.dir, "../engine");
export const files = { script: join(home, "landfill.js"), wasm: join(home, "landfill.wasm") };
export const built = () => existsSync(files.script) && existsSync(files.wasm);
export const physics = () => {
  if (!built()) throw Error("The machine's engine is not built: run `bun run physics` first.");
  return open(files.script, readFileSync(files.wasm));
};
/** The compaction twin's opening lane, worked to the end. */
export async function answer() {
  const job = work(await physics(), { lift: OPENING.lift, grade: OPENING.grade });
  for (;;) {
    const step = job.next();
    if (step.done) return step.value;
  }
}
