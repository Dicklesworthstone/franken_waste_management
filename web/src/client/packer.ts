/**
 * Runs the physics that takes long away from the page, so that the page never waits for it: whole compaction jobs, of
 * which the newest wins, and woods in the wind.
 */
import { work, type Lane } from "../figures/pack-job";
import { type Ask, keeper } from "../models/breeze";
import { open, type Physics } from "./physics";

const here = self as unknown as { onmessage: (e: MessageEvent<{ script: string; wasm: string; lane?: Lane; wind?: Ask }>) => void; postMessage(v: unknown, moved?: Transferable[]): void };
let physics: Promise<Physics> | undefined;
let newest = 0;
/** Lets waiting messages in. */
const breathe = () => new Promise<void>((done) => setTimeout(done, 0));

const blow = keeper((told) => here.postMessage(told, [told.stretch.buffer as ArrayBuffer]));

here.onmessage = async ({ data: { script, wasm, lane, wind } }) => {
  const mine = lane ? ++newest : newest;
  try {
    const engine = await (physics ??= open(script, wasm));
    if (wind) blow(engine, wind);
    if (!lane) return;
    const from = performance.now();
    let last = from;
    const job = work(engine, lane);
    for (;;) {
      const step = job.next();
      if (step.done) return here.postMessage({ lane, run: step.value, ms: performance.now() - from });
      if (step.value) here.postMessage({ lane, run: step.value });
      if (performance.now() - last < 30) continue;
      await breathe();
      last = performance.now();
      if (mine !== newest) return void job.return(undefined as never);
    }
  } catch (error) {
    here.postMessage({ lane, error: String(error) });
  }
};
