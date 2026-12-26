/**
 * A compactor run in a worker, a little ahead of the page. The machine's future depends on nothing the page does, only on
 * how fast the page moves its time on, so the worker can take the engine's steps before they are wanted and send each
 * one's readings and the columns of waste it changed. The page moves on through them in the same whole steps, with the
 * same blend between two, so it shows what the engine would have given it on its own thread, bit for bit
 * (ahead.test.ts), without the engine's time on that thread: 240 steps a second, and 1,920 for the scene's head start.
 */
import { blended, TICK, type Between, type Machine, type Physics, type Plan, type Reading, type Steps } from "./physics";

/** How far ahead of the page the worker goes: half a second of the machine's time. */
const LEAD = 120;
/** How often the page says how far it has come. */
const REPORT = 24;

/** What the page asks of the worker. A newer machine replaces the one before. */
export type Ask = { start: { id: number; plan: Plan; seconds: number } } | { used: { id: number; t: number } } | { stop: number };
type Grids = { h: Float32Array; d: Float32Array };
type Start = { grid: Machine["grid"]; order: Reading[]; first: Float32Array } & Grids;
/** Steps `from + 1` to `from + n`: each one's readings, and the columns it changed, those before `ends[k]` for step k. */
type Batch = { from: number; readings: Float32Array; ends: Int32Array; cells: Int32Array; h: Uint32Array; d: Uint32Array };
/** What the worker sends back, about one machine. */
export type Told = { id: number } & ({ start: Start } | { caught: { t: number } & Between & Grids } | { batch: Batch } | { error: string });

const buffers = (...arrays: ArrayBufferView[]) => arrays.map((a) => a.buffer as ArrayBuffer);
/** A height or a density as it is stored, so that a copy is the same to the bit. */
const bits = (a: Float32Array) => new Uint32Array(a.buffer, a.byteOffset, a.length);

/**
 * The worker's side: runs the newest machine asked for, its head start as pack.ts would have taken it, then up to LEAD
 * steps past where the page has come. `breathe` lets the page's messages in.
 */
export function leader(physics: Physics, post: (told: Told, transfer: ArrayBuffer[]) => void, breathe: () => Promise<void>) {
  let current = 0;
  let used = 0;
  let wake: (() => void) | undefined;
  const lead = async (id: number, plan: Plan, seconds: number) => {
    const s = physics.steps(plan);
    try {
      let t = 0;
      const counted: Steps = { ...s, run: (ticks) => ((t += ticks), s.run(ticks)) };
      const [h, d] = [s.heights().slice(), s.densities().slice()];
      const first = s.first.slice();
      post({ id, start: { grid: s.grid, order: [...s.at.keys()], first, h: h.slice(), d: d.slice() } }, []);
      // Tenths of a second in the engine's 240ths, a breath after each: the state whole tenths reach (pack-catchup.test.ts).
      const b = blended(counted);
      for (let x = 0; x < seconds; x += 0.1) {
        for (let i = 0; i < 24; i++) b.step(0.1 / 24);
        await breathe();
        if (current !== id) return;
      }
      h.set(s.heights());
      d.set(s.densities());
      const { owed, before, now } = b.between;
      const caught = { t, owed, before: before.slice(), now: now.slice(), h: h.slice(), d: d.slice() };
      post({ id, caught }, buffers(caught.before, caught.now, caught.h, caught.d));
      used = t;
      const n = first.length;
      const [hb, db] = [bits(h), bits(d)];
      for (;;) {
        while (t - used >= LEAD) {
          await new Promise<void>((go) => (wake = go));
          if (current !== id) return;
        }
        const from = t;
        const most = Math.min(24, used + LEAD - t);
        const readings = new Float32Array(most * n);
        const ends = new Int32Array(most);
        const [cells, hs, ds]: [number[], number[], number[]] = [[], [], []];
        const began = performance.now();
        let k = 0;
        // A batch is a few steps, or what the engine takes in 4 ms, so that a newer machine soon gets its turn.
        while (k < most && (k === 0 || performance.now() - began < 4)) {
          readings.set(s.run(1), k * n);
          t++;
          const [nh, nd] = [bits(s.heights()), bits(s.densities())];
          for (let c = 0; c < nh.length; c++)
            if (nh[c] !== hb[c] || nd[c] !== db[c]) {
              cells.push(c);
              hs.push((hb[c] = nh[c]!));
              ds.push((db[c] = nd[c]!));
            }
          ends[k++] = cells.length;
        }
        const batch = { from, readings: readings.slice(0, k * n), ends: ends.slice(0, k), cells: Int32Array.from(cells), h: Uint32Array.from(hs), d: Uint32Array.from(ds) };
        post({ id, batch }, buffers(batch.readings, batch.ends, batch.cells, batch.h, batch.d));
        await breathe();
        if (current !== id) return;
      }
    } catch (error) {
      if (current === id) post({ id, error: String(error) }, []);
    } finally {
      s.free();
    }
  };
  return (ask: Ask) => {
    if ("start" in ask) {
      current = ask.start.id;
      void lead(current, ask.start.plan, ask.start.seconds);
    } else if ("used" in ask) {
      if (ask.used.id === current) used = Math.max(used, ask.used.t);
    } else if (ask.stop === current) current = 0;
    wake?.();
    wake = undefined;
  };
}

/** A machine the worker runs, as it is before its head start, and the head start, once it is taken. */
export interface Ahead {
  machine: Machine & {
    /** How much of the machine's time it can move on before it would wait for the worker. */
    room(): number;
  };
  /** False if the worker failed, or a newer machine took its place, first. */
  caught: Promise<boolean>;
}

/** The page's side, for machines run by `worker`, which `leader` answers. Pass it what the worker sends. */
export function follower(worker: { postMessage(ask: Ask): void }) {
  let newest = 0;
  let hear: ((told: Told) => void) | undefined;
  let fail: ((error: Error) => void) | undefined;
  const ask = (plan: Plan, seconds: number) =>
    new Promise<Ahead>((made, failed) => {
      fail?.(Error("a newer machine took its place"));
      const id = ++newest;
      fail = failed;
      hear = (told) => {
        if ("error" in told) return failed(Error(told.error));
        if (!("start" in told)) return;
        const { machine, take } = follow(id, told.start, worker);
        let caught!: (yes: boolean) => void;
        fail = () => caught(false);
        made({ machine, caught: new Promise<boolean>((go) => (caught = go)) });
        hear = (told) => {
          take(told);
          if ("caught" in told) caught(true);
          if ("error" in told) caught(false);
        };
      };
      worker.postMessage({ start: { id, plan, seconds } });
    });
  return {
    ask,
    hear: (told: Told) => void (told.id === newest && hear?.(told)),
    /** The worker is gone: a machine still on its way never comes, and one running stops where its steps run out. */
    lost: (error: Error) => {
      fail?.(error);
      hear?.({ id: newest, error: error.message });
    },
  };
}

function follow(id: number, start: Start, worker: { postMessage(ask: Ask): void }) {
  const at = new Map(start.order.map((name, i) => [name, i]));
  const n = start.order.length;
  const [h, d] = [start.h, start.d];
  const [hb, db] = [bits(h), bits(d)];
  const batches: Batch[] = [];
  let latest = start.first;
  let t = 0;
  let last = 0;
  let told = 0;
  let failure: string | undefined;
  let gone = false;
  const steps: Steps = {
    grid: start.grid,
    at,
    first: start.first,
    // As far as the worker has gone, and no further.
    run(ticks) {
      for (let k = 0; k < ticks && t < last; k++) {
        while (batches[0]!.from + batches[0]!.ends.length <= t) batches.shift();
        const b = batches[0]!;
        const j = t - b.from;
        for (let c = j ? b.ends[j - 1]! : 0; c < b.ends[j]!; c++) {
          hb[b.cells[c]!] = b.h[c]!;
          db[b.cells[c]!] = b.d[c]!;
        }
        latest = b.readings.subarray(j * n, (j + 1) * n);
        t++;
      }
      if (t - told >= REPORT) worker.postMessage({ used: { id, t: (told = t) } });
      return latest;
    },
    heights: () => h,
    densities: () => d,
    free: () => {
      gone = true;
      worker.postMessage({ stop: id });
    },
  };
  let b = blended(steps);
  const room = () => (last - t) * TICK - b.between.owed;
  const machine: Ahead["machine"] = {
    grid: start.grid,
    room,
    step(dt) {
      if (failure && dt > room()) throw Error(failure);
      // Short of the worker's steps, the machine slows rather than jumps.
      b.step(Math.min(dt, Math.max(0, room())));
    },
    get: (name) => b.get(name),
    heights: () => h,
    densities: () => d,
    free: () => steps.free(),
  };
  const take = (got: Told) => {
    if (gone) return;
    if ("caught" in got) {
      const c = got.caught;
      [t, last, told, latest] = [c.t, c.t, c.t, c.now];
      h.set(c.h);
      d.set(c.d);
      b = blended(steps, c);
    } else if ("batch" in got) {
      batches.push(got.batch);
      last = got.batch.from + got.batch.ends.length;
    } else if ("error" in got) failure = got.error;
  };
  return { machine, take };
}
