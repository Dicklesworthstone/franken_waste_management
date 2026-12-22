/** Hands the painting of leaves and bark to a few workers, which stop when there is nothing left to paint. */
import type { Painted } from "../models/foliage";
import { painters } from "../models/painters";
import type { Species } from "../models/species";

interface Job {
  species: Species;
  fine: boolean;
  done: (made: Painted) => void;
  fail: (why: unknown) => void;
}
export function paintInWorkers() {
  const at = document.querySelector<HTMLMetaElement>('meta[name="fwaste-painter"]')?.content;
  if (!at) return;
  const most = Math.min(4, Math.max(1, (navigator.hardwareConcurrency || 2) - 1));
  const waiting: Job[] = [];
  let busy = 0;
  const start = () => {
    busy++;
    const worker = new Worker(at, { type: "module" });
    let job: Job | undefined;
    const next = () => {
      job = waiting.shift();
      if (job) return worker.postMessage({ species: job.species, fine: job.fine });
      worker.terminate();
      busy--;
    };
    worker.onmessage = ({ data }: MessageEvent<Painted>) => {
      job?.done(data);
      next();
    };
    worker.onerror = (e) => {
      job?.fail(e.message);
      next();
    };
    next();
  };
  painters.paint = (species, fine) =>
    new Promise((done, fail) => {
      waiting.push({ species, fine, done, fail });
      if (busy < most) start();
    });
}
