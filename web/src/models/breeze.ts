/**
 * Trees in the wind. FrankenSim blows gusts over a stand and bends each tree in them at its own pace, by its size, wood
 * and crown. A background worker does that a stretch at a time, ahead of what is shown, and the page plays it back.
 */
import { addresses, type Physics, type Trees } from "../client/physics";
import type { Forest, TreePhysics } from "./trees";

export interface Wind {
  /** Metres a second, ten metres up in the open. */
  speed: number;
  /** Where it blows to, along the scene's x and z. Of length one. */
  toward: readonly [x: number, z: number];
}

/** Moments a second that are kept, and how many make one stretch. */
export const RATE = 12;
export const STRETCH = 120;

/** What the engine asks to know of a tree: how far along and to the left of the wind it stands, then its make. */
export const inWind = (p: TreePhysics, [x, z]: readonly [number, number], [a, b]: Wind["toward"]) => [
  x * a + z * b, z * a - x * b,
  p.height, p.baseRadius, p.taper, p.modulus, p.density, p.crownMass, p.crownBase, p.crownCentre, p.crownArea, p.solidity, p.fold,
];

/** One stretch after another. Each opens with the last three moments of the one before, so that they join. */
export function reel(stand: Trees): () => Float32Array {
  // The engine moves half the trees at a time.
  const moment = () => {
    stand.step(0.5 / RATE);
    return Float32Array.from(stand.step(0.5 / RATE));
  };
  let last = [moment(), moment(), moment()];
  return () => {
    const n = last[0]!.length;
    const all = [...last, ...Array.from({ length: STRETCH }, moment)];
    last = all.slice(-3);
    const out = new Float32Array(n * all.length);
    all.forEach((m, i) => out.set(m, i * n));
    return out;
  };
}

/** Where every tip is, `at` moments into a stretch: a smooth curve through the moments on either side. */
export function between(stretch: Float32Array, at: number, out: Float32Array) {
  const n = out.length;
  const i = Math.min(STRETCH - 1, Math.floor(at));
  const t = Math.min(1, at - i);
  const [a, b, c, d] = [(-t * (1 - t) ** 2) / 2, (3 * t ** 3 - 5 * t * t + 2) / 2, (-3 * t ** 3 + 4 * t * t + t) / 2, (-t * t * (1 - t)) / 2];
  for (let k = 0, p = i * n; k < n; k++, p++) out[k] = a * stretch[p]! + b * stretch[p + n]! + c * stretch[p + 2 * n]! + d * stretch[p + 3 * n]!;
}

/** What the page asks of the worker, and what comes back. */
export type Ask = { stand: number; list?: number[][]; speed?: number; over?: boolean };
export type Told = { stand: number; stretch: Float32Array };
/** The worker's side: keeps the stands it was given and answers every further ask with the next stretch. */
export function keeper(tell: (told: Told) => void) {
  const stands = new Map<number, { trees: Trees; next: () => Float32Array }>();
  return (engine: Physics, ask: Ask) => {
    if (ask.over) {
      stands.get(ask.stand)?.trees.free();
      return void stands.delete(ask.stand);
    }
    if (ask.list) {
      const trees = engine.trees(ask.list, ask.speed!, 11);
      stands.set(ask.stand, { trees, next: reel(trees) });
    }
    const s = stands.get(ask.stand);
    if (s) tell({ stand: ask.stand, stretch: s.next() });
  };
}

let worker: Worker | undefined;
let count = 0;
const waiting = new Map<number, (stretch: Float32Array) => void>();

/** Sets a forest swaying. The trees stand still until the first stretch arrives, and for good where there is no engine. */
export function breeze(forest: Pick<Forest, "count" | "physics" | "place" | "sway" | "flush">, wind: Wind) {
  const at = typeof document === "undefined" ? undefined : addresses();
  if (!at || !forest.count) return;
  if (!worker) {
    worker = new Worker(at[2], { type: "module" });
    worker.onmessage = ({ data }: MessageEvent<Told & { error?: string }>) => (data.error ? console.warn(data.error) : waiting.get(data.stand)?.(data.stretch));
  }
  const stand = ++count;
  const ask = (more: Omit<Ask, "stand"> = {}) => worker!.postMessage({ script: at[0], wasm: at[1], wind: { stand, ...more } });
  const ready: Float32Array[] = [];
  waiting.set(stand, (stretch) => void ready.push(stretch));
  ask({ list: Array.from({ length: forest.count }, (_, i) => inWind(forest.physics(i), forest.place(i), wind.toward)), speed: wind.speed });
  ask();
  const tips = new Float32Array(forest.count * 2);
  const [a, b] = wind.toward;
  let [moment, risen] = [0, 0];
  return {
    step(dt: number) {
      if (!ready.length) return;
      moment += dt * RATE;
      if (moment >= STRETCH && ready.length > 1) {
        moment -= STRETCH;
        ready.shift();
        ask();
      }
      // Late stretches hold the trees where they are; the first one lets them lean into it.
      moment = Math.min(moment, STRETCH);
      risen = Math.min(1, risen + dt / 3);
      const k = risen * risen * (3 - 2 * risen);
      between(ready[0]!, moment, tips);
      for (let i = 0; i < forest.count; i++) {
        const [along, left] = [tips[2 * i]! * k, tips[2 * i + 1]! * k];
        forest.sway(i, along * a - left * b, along * b + left * a);
      }
      forest.flush();
    },
    free() {
      waiting.delete(stand);
      ask({ over: true });
    },
  };
}
