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
  hertz(tree: number): number;
  step(dt: number): number;
  free(): void;
}
interface RawBurner {
  hold(gas: number, kelvin: number): Float64Array;
  free(): void;
}
interface RawFloor {
  step(dt: number): Float64Array;
  free(): void;
}
interface Glue {
  default(input: { module_or_path: string | Uint8Array }): Promise<{ memory: WebAssembly.Memory }>;
  Machine: { new (lift: number, grade: number, passes: number, cell: number, seed: number): RawMachine; names(): string };
  Trees: new (trees: Float64Array, speed10m: number, seed: number) => RawTrees;
  Burner: new (inside: number, height: number, dampers: number, burners: number, burnerDiameter: number, methane: number, co2: number) => RawBurner;
  Floor: new (trailer: Float64Array) => RawFloor;
  gull(bird: Float64Array, outline: Float64Array, flight: Float64Array): Float64Array;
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
/** A trailer's walking floor with its pump running. Metres, kilograms, pascals. */
export interface Floor {
  step(dt: number): { drawn: [number, number, number]; carried: number; left: number; pressure: number };
  free(): void;
}
/** How a bird holds its speed: the beat that asks least of its muscles, and the glide between beats. */
export interface Flight {
  /** Half the angle the wing sweeps through, and the chord's angle to the flight at the shoulder. Radians. */
  stroke: number;
  incidence: number;
  /** Share of the beat's own wind that the wing twists out. */
  twist: number;
  watts: number;
  /** Height lost in a glide, metres a second. */
  sink: number;
  /** The body's height through one beat, which starts with the wings level on their way up. Metres. */
  bob: number[];
}
export type Plan = { lift: number; grade: number; passes: number; cell: number; seed: number };
export interface Physics {
  machine(o: Plan): Machine;
  /** The same machine in the engine's own steps, with nothing blended. */
  steps(o: Plan): Steps;
  /** Thirteen numbers a tree: x, y, then treePhysics() in its own order. The wind is in metres a second, ten metres up. */
  trees(list: number[][], speed10m: number, seed: number): Trees;
  burner(o: { inside: number; height: number; dampers: number; burners: number; burnerDiameter: number; methane: number; co2: number }): { hold(gas: number, kelvin: number): Burning; free(): void };
  floor(o: { bore: number; rod: number; stroke: number; group: number; length: number; width: number; height: number; density: number }): Floor;
  /** `kept` is the share of its span the bird keeps on the upstroke; `outline` its chords from shoulder to tip. */
  gull(bird: { mass: number; span: number; area: number; kept: number; outline: number[] }, flight: { airspeed: number; beats: number; load: number; climb: number }): Flight;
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

/** What changes sign when left and right change places, and what trades with the other side. */
const TURNS: Reading[] = ["y", "r01", "r10", "r12", "r21", "rock", "steer"];
const TRADES: Partial<Record<Reading, Reading>> = { rl: "rr", rr: "rl", fl: "fr", fr: "fl", loadRl: "loadRr", loadRr: "loadRl", loadFl: "loadFr", loadFr: "loadFl" };
/**
 * The same run with left and right exchanged, waste and all. Nothing in the engine tells one side from the other but
 * the order of the tips on a drum, so this is a run in its own right, of a machine whose tips are set the other way.
 */
export function mirrored(m: Machine): Machine {
  const { nx, ny, cell, x0, y0 } = m.grid;
  const flip = (from: Float32Array, into: Float32Array) => {
    for (let j = 0; j < ny; j++) into.set(from.subarray(j * nx, (j + 1) * nx), (ny - 1 - j) * nx);
    return into;
  };
  const [h, d] = [new Float32Array(nx * ny), new Float32Array(nx * ny)];
  return {
    grid: { nx, ny, cell, x0, y0: -y0 - ny * cell },
    step: (dt) => m.step(dt),
    get: (name) => (TURNS.includes(name) ? -m.get(name) : m.get(TRADES[name] ?? name)),
    heights: () => flip(m.heights(), h),
    densities: () => flip(m.densities(), d),
    free: () => m.free(),
  };
}

export const TICK = 1 / 240;
/** Readings that count, which a blend would make nonsense of. */
const WHOLE: Reading[] = ["pass", "lane", "lift"];

/** A machine as the engine moves it, a 240th of a second at a time. */
export interface Steps {
  readonly grid: Machine["grid"];
  /** Where each reading is in what `run` gives. */
  readonly at: ReadonlyMap<Reading, number>;
  /** The readings before the first step. */
  readonly first: Float32Array;
  /** Runs this many of the engine's steps, at most 20, and gives the readings after them. Read them at once. */
  run(ticks: number): Float32Array;
  heights(): Float32Array;
  densities(): Float32Array;
  free(): void;
}
/** Where a machine's time stands between two of the engine's steps: the time over, and the readings either side. */
export interface Between {
  owed: number;
  before: Float32Array;
  now: Float32Array;
}

/** Moves a machine on by any time at all, in whole steps; readings between two are blended. `from` carries on another's time. */
export function blended(s: Steps, from?: Between): Machine & { readonly between: Between } {
  const now = (from?.now ?? s.first).slice();
  const before = from ? from.before.slice() : now.slice();
  const between = { owed: from?.owed ?? 0, before, now };
  const whole = new Set(WHOLE.map((name) => s.at.get(name)!));
  const crank = s.at.get("crank")!;
  const run = (ticks: number) => now.set(s.run(ticks));
  return {
    grid: s.grid,
    between,
    step(dt) {
      between.owed += dt;
      let ticks = Math.floor(between.owed / TICK);
      between.owed -= ticks * TICK;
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
      const i = s.at.get(name)!;
      return whole.has(i) ? now[i]! : before[i]! + (now[i]! - before[i]!) * (between.owed / TICK);
    },
    heights: () => s.heights(),
    densities: () => s.densities(),
    free: () => s.free(),
  };
}

/** `wasm` is the module's address, or its bytes. */
export async function open(script: string, wasm: string | Uint8Array): Promise<Physics> {
  const glue: Glue = await import(script);
  const { memory } = await glue.default({ module_or_path: wasm });
  const order = glue.Machine.names().split(",");
  const at = new Map(order.map((name, i) => [name as Reading, i]));
  // The memory can move whenever the engine grows it, so each view is made where it is read.
  const view = (pointer: number, length: number) => new Float32Array(memory.buffer, pointer, length);
  const steps = (o: Plan): Steps => {
    const raw = new glue.Machine(o.lift, o.grade, o.passes, o.cell, o.seed);
    const [nx, ny, cell, x0, y0] = raw.grid() as unknown as [number, number, number, number, number];
    return {
      grid: { nx, ny, cell, x0, y0 },
      at,
      first: view(raw.step(0), order.length).slice(),
      // A hair over the steps, so that rounding never leaves the engine one short.
      run: (ticks) => view(raw.step(ticks * TICK + 1e-9), order.length),
      heights: () => view(raw.heights(), nx * ny),
      densities: () => view(raw.densities(), nx * ny),
      free: () => raw.free(),
    };
  };
  return {
    machine: (o) => blended(steps(o)),
    steps,
    trees(list, speed, seed) {
      const raw = new glue.Trees(Float64Array.from(list.flat()), speed, seed);
      return {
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
    floor(o) {
      const raw = new glue.Floor(Float64Array.of(o.bore, o.rod, o.stroke, o.group, o.length, o.width, o.height, o.density));
      return {
        step(dt) {
          const [a, b, c, carried, left, pressure] = raw.step(dt) as unknown as [number, number, number, number, number, number];
          return { drawn: [a, b, c], carried, left, pressure };
        },
        free: () => raw.free(),
      };
    },
    gull(bird, flight) {
      const [stroke, incidence, twist, watts, sink, ...bob] = glue.gull(
        Float64Array.of(bird.mass, bird.span, bird.area, bird.kept),
        Float64Array.from(bird.outline),
        Float64Array.of(flight.airspeed, flight.beats, flight.load, flight.climb),
      ) as unknown as [number, number, number, number, number, ...number[]];
      return { stroke, incidence, twist, watts, sink, bob };
    },
    flank: (teeth, module, pressure, internal, steps) => glue.flank(teeth, module, pressure, internal, steps),
  };
}
