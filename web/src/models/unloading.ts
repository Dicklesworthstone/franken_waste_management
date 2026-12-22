/**
 * A walking-floor trailer emptying itself. FrankenSim's slat floor (`fs-mbd`) works out the slats, the oil and the load
 * together: three groups draw back under the load one after another, then carry it a stroke toward the doors. The whole
 * run takes the engine a moment, so it is worked once and kept as a film of ten frames a second.
 */
import type { Physics } from "../client/physics";
import { FLOOR, LOAD, TRAILER } from "./trailer";

const EVERY = 0.1;
/** Frames of film between two chances for the page to do something else. */
const BREATH = 40;
/** Household refuse, tipped once at a transfer station: kilograms in a cubic metre, and how deep it is loaded. */
const REFUSE = { density: 260, height: 2.4 };
/** What a full trailer carries, in short tons. */
export const LOAD_TONS = (REFUSE.density * (LOAD.z1 - LOAD.z0) * TRAILER.innerW * REFUSE.height) / 907.185;

export class Unloading {
  /** Seconds from the pump's start to the last of the load. */
  readonly seconds: number;
  /** `drawn` holds three numbers a frame, `out` one that never falls. */
  constructor(
    private readonly drawn: Float32Array,
    private readonly out: Float32Array,
    readonly bar: Float32Array,
  ) {
    this.seconds = (out.length - 1) * EVERY;
  }
  private frame(t: number): [i: number, f: number] {
    const s = Math.min(Math.max(t / EVERY, 0), this.out.length - 1);
    const i = Math.min(Math.floor(s), this.out.length - 2);
    return [i, s - i];
  }
  /** How far each slat group is drawn back toward the nose, metres. */
  slats(t: number): [number, number, number] {
    const [i, f] = this.frame(t);
    const at = (k: number) => this.drawn[i * 3 + k]! + (this.drawn[i * 3 + 3 + k]! - this.drawn[i * 3 + k]!) * f;
    return [at(0), at(1), at(2)];
  }
  /** Metres the load has moved toward the doors. */
  carried(t: number): number {
    const [i, f] = this.frame(t);
    return this.out[i]! + (this.out[i + 1]! - this.out[i]!) * f;
  }
  /** Short tons still aboard. */
  aboard(t: number): number {
    return LOAD_TONS * Math.max(0, 1 - this.carried(t) / (LOAD.z1 - LOAD.z0));
  }
  /**
   * Seconds since the load last went over the edge by this share of a stroke, or infinity if it has yet to. A loose
   * piece falls then, so nothing falls while the load stands still.
   */
  since(t: number, share: number): number {
    const edge = (Math.floor(this.carried(t) / FLOOR.stroke - share) + share) * FLOOR.stroke;
    if (edge <= 0) return Infinity;
    let [lo, hi] = [0, this.frame(t)[0] + 1];
    while (hi - lo > 1) {
      const m = (lo + hi) >> 1;
      if (this.out[m]! < edge) lo = m;
      else hi = m;
    }
    const step = this.out[hi]! - this.out[lo]!;
    return Math.max(0, t - (lo + (step > 0 ? (edge - this.out[lo]!) / step : 1)) * EVERY);
  }
}

/** Works the run. Written as a generator, so a page can take it a few milliseconds at a time. */
export function* unload(physics: Physics): Generator<void, Unloading> {
  const floor = physics.floor({
    bore: FLOOR.bore,
    rod: FLOOR.rod,
    stroke: FLOOR.stroke,
    // Eight aluminium slats, a cross-drive and a rod.
    group: 400,
    length: LOAD.z1 - LOAD.z0,
    width: TRAILER.innerW,
    ...REFUSE,
  });
  const [drawn, out, bar]: number[][] = [[], [], []];
  let furthest = 0;
  for (let r = floor.step(0); ; r = floor.step(EVERY)) {
    furthest = Math.max(furthest, r.carried);
    drawn!.push(...r.drawn);
    out!.push(furthest);
    bar!.push(r.pressure / 1e5);
    if (r.left <= 0) break;
    if (out!.length > 12_000) throw Error("The walking floor stalled under its load.");
    if (out!.length % BREATH === 0) yield;
  }
  floor.free();
  return new Unloading(Float32Array.from(drawn!), Float32Array.from(out!), Float32Array.from(bar!));
}
