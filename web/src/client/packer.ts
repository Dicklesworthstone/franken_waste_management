/**
 * Runs the physics that takes long away from the page, so that the page never waits for it: whole compaction jobs, of
 * which the newest wins, woods in the wind, and a compactor a little ahead of the page (ahead.ts).
 */
import { work, type Lane } from "../figures/pack-job";
import { type Ask as Wind, keeper } from "../models/breeze";
import { leader, type Ask } from "./ahead";
import { open, type Physics } from "./physics";

type Said = { script: string; wasm: string; lane?: Lane; wind?: Wind; machine?: Ask };
const here = self as unknown as { onmessage: (e: MessageEvent<Said>) => void; postMessage(v: unknown, moved?: Transferable[]): void };
let physics: Promise<Physics> | undefined;
let newest = 0;
/** Lets waiting messages in. */
const breathe = () => new Promise<void>((done) => setTimeout(done, 0));
/** The same without a timer's least wait, which would idle the machine's worker for a share of its time. */
const port = new MessageChannel();
const queued: (() => void)[] = [];
port.port1.onmessage = () => queued.shift()?.();
const soon = () => new Promise<void>((go) => (queued.push(go), port.port2.postMessage(0)));

const blow = keeper((told) => here.postMessage(told, [told.stretch.buffer as ArrayBuffer]));
let lead: ((ask: Ask) => void) | undefined;

here.onmessage = async ({ data: { script, wasm, lane, wind, machine } }) => {
  const mine = lane ? ++newest : newest;
  try {
    const engine = await (physics ??= open(script, wasm));
    if (machine) return (lead ??= leader(engine, (told, moved) => here.postMessage(told, moved), soon))(machine);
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
    if (machine && "start" in machine) here.postMessage({ id: machine.start.id, error: String(error) });
    else here.postMessage({ lane, error: String(error) });
  }
};
