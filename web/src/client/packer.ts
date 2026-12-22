/** Runs whole compaction jobs away from the page, so that the page never waits for one. The newest job wins. */
import { work, type Lane } from "../figures/pack-job";
import { open, type Physics } from "./physics";

const here = self as unknown as { onmessage: (e: MessageEvent<{ script: string; wasm: string; lane: Lane }>) => void; postMessage(v: unknown): void };
let physics: Promise<Physics> | undefined;
let newest = 0;
/** Lets waiting messages in. */
const breathe = () => new Promise<void>((done) => setTimeout(done, 0));

here.onmessage = async ({ data: { script, wasm, lane } }) => {
  const mine = ++newest;
  try {
    const engine = await (physics ??= open(script, wasm));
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
