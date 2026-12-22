/**
 * The physics behind the moving machines, trees and flame: FrankenSim's solvers, compiled to WebAssembly from
 * apps/landfill/engine-landfill in that repository. It is fetched once per page, by the first scene that needs it.
 * A page without it (an old build, a dropped connection) gets `undefined`, and its machines stand still.
 */

/** The numbers a machine reports, in the order the engine gives them. */
export type Reading =
  | "x" | "y" | "z" | "r00" | "r01" | "r02" | "r10" | "r11" | "r12" | "r20" | "r21" | "r22"
  | "rock" | "rl" | "rr" | "steer" | "fl" | "fr" | "blade" | "crank" | "shaft"
  | "engineRpm" | "engineTorque" | "turbineRpm" | "shaftTorque" | "fuel" | "speed" | "slip"
  | "loadRl" | "loadRr" | "loadFl" | "loadFr" | "peakStress" | "steerPressure" | "liftPressure" | "pass" | "lane" | "lift"
  | "engineWork" | "compactionWork" | "shearWork" | "fuelBurned" | "density0" | "density1" | "density2";

interface RawMachine {
  grid(): Float64Array;
  step(dt: number): number;
  heights(): number;
  densities(): number;
  free(): void;
}
interface RawTrees {
  blow(speed10m: number, gust: number, seed: number): void;
  hertz(tree: number): number;
  step(dt: number): number;
  free(): void;
}
interface RawBurner {
  hold(gas: number, kelvin: number): Float64Array;
  free(): void;
}
interface Glue {
  default(input: { module_or_path: string | Uint8Array }): Promise<{ memory: WebAssembly.Memory }>;
  Machine: { new (lift: number, grade: number, passes: number, cell: number, seed: number): RawMachine; names(): string };
  Trees: new (trees: Float64Array, speed10m: number, gust: number, seed: number) => RawTrees;
  Burner: new (inside: number, height: number, dampers: number, burners: number, burnerDiameter: number, methane: number, co2: number) => RawBurner;
  flank(teeth: number, module: number, pressure: number, internal: boolean, steps: number): Float64Array;
}

/** A landfill compactor and the waste it works. Lengths in metres; x forward, y left, z up. */
export interface Machine {
  readonly grid: { nx: number; ny: number; cell: number; x0: number; y0: number };
  /** Moves the machine's own time on. The engine works in 240ths of a second, and readings between two are blended. */
  step(dt: number): void;
  get(name: Reading): number;
  /** The surface and the density of every column, along x first. Read them at once: the next call moves them. */
  heights(): Float32Array;
  densities(): Float32Array;
  free(): void;
}
/** Trees swaying in a gusty wind that blows along +x. */
export interface Trees {
  blow(speed10m: number, gust: number, seed: number): void;
  hertz(tree: number): number;
  /** Each tree's tip, along and across the wind, in metres. */
  step(dt: number): Float32Array;
  free(): void;
}
export interface Burning {
  kelvin: number;
  /** Share of the dampers open. */
  opening: number;
  airRatio: number;
  megawatts: number;
  flame: number;
  speed: number;
  seconds: number;
  oxygen: number;
}
export interface Physics {
  machine(o: { lift: number; grade: number; passes: number; cell: number; seed: number }): Machine;
  /** Twelve numbers a tree: x, y, then treePhysics() in its own order. */
  trees(list: number[][], speed10m: number, gust: number, seed: number): Trees;
  burner(o: { inside: number; height: number; dampers: number; burners: number; burnerDiameter: number; methane: number; co2: number }): { hold(gas: number, kelvin: number): Burning; free(): void };
  /** One flank of a gear tooth from the root up, as x, y pairs. */
  flank(teeth: number, module: number, pressure: number, internal: boolean, steps: number): Float64Array;
}

/** Where the page says the engine is: its script, its module, and the worker that runs whole jobs on it. */
export const addresses = () => {
  const said = document.querySelector<HTMLMetaElement>('meta[name="fwaste-physics"]')?.content.split(" ");
  return said?.length === 3 ? (said as [script: string, wasm: string, worker: string]) : undefined;
};
let loaded: Promise<Physics | undefined> | undefined;
export const physics = () => {
  const at = addresses();
  if (!at) return Promise.resolve(undefined);
  return (loaded ??= open(at[0], at[1]).catch((error) => {
    console.warn("The physics did not load.", error);
    loaded = undefined;
    return undefined;
  }));
};

const TICK = 1 / 240;
/** Readings that count, which a blend would make nonsense of. */
const WHOLE: Reading[] = ["pass", "lane", "lift"];

/** `wasm` is the module's address, or its bytes. */
export async function open(script: string, wasm: string | Uint8Array): Promise<Physics> {
  const glue: Glue = await import(script);
  const { memory } = await glue.default({ module_or_path: wasm });
  const order = glue.Machine.names().split(",");
  const at = new Map(order.map((name, i) => [name as Reading, i]));
  // The memory can move whenever the engine grows it, so each view is made where it is read.
  const view = (pointer: number, length: number) => new Float32Array(memory.buffer, pointer, length);
  return {
    machine(o) {
      const raw = new glue.Machine(o.lift, o.grade, o.passes, o.cell, o.seed);
      const [nx, ny, cell, x0, y0] = raw.grid() as unknown as [number, number, number, number, number];
      const now = view(raw.step(0), order.length).slice();
      const before = now.slice();
      const whole = new Set(WHOLE.map((name) => at.get(name)!));
      const crank = at.get("crank")!;
      let owed = 0;
      // A hair over the tick, so that rounding never leaves the engine one short.
      const run = (ticks: number) => now.set(view(raw.step(ticks * TICK + 1e-9), order.length));
      return {
        grid: { nx, ny, cell, x0, y0 },
        step(dt) {
          owed += dt;
          let ticks = Math.floor(owed / TICK);
          owed -= ticks * TICK;
          // The engine takes at most a tenth of a second at a time.
          for (; ticks > 20; ticks -= 20) run(20);
          if (ticks > 1) run(ticks - 1);
          if (ticks < 1) return;
          before.set(now);
          run(1);
          // The crank starts again after two turns.
          if (now[crank]! < before[crank]!) before[crank]! -= 4 * Math.PI;
        },
        get(name) {
          const i = at.get(name)!;
          return whole.has(i) ? now[i]! : before[i]! + (now[i]! - before[i]!) * (owed / TICK);
        },
        heights: () => view(raw.heights(), nx * ny),
        densities: () => view(raw.densities(), nx * ny),
        free: () => raw.free(),
      };
    },
    trees(list, speed, gust, seed) {
      const raw = new glue.Trees(Float64Array.from(list.flat()), speed, gust, seed);
      return {
        blow: (s, g, n) => raw.blow(s, g, n),
        hertz: (i) => raw.hertz(i),
        step: (dt) => view(raw.step(dt), list.length * 2),
        free: () => raw.free(),
      };
    },
    burner(o) {
      const raw = new glue.Burner(o.inside, o.height, o.dampers, o.burners, o.burnerDiameter, o.methane, o.co2);
      return {
        hold(gas, k) {
          const [kelvin, opening, airRatio, megawatts, flame, speed, seconds, oxygen] = raw.hold(gas, k) as unknown as number[];
          return { kelvin: kelvin!, opening: opening!, airRatio: airRatio!, megawatts: megawatts!, flame: flame!, speed: speed!, seconds: seconds!, oxygen: oxygen! };
        },
        free: () => raw.free(),
      };
    },
    flank: (teeth, module, pressure, internal, steps) => glue.flank(teeth, module, pressure, internal, steps),
  };
}
